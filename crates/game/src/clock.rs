// SPDX-License-Identifier: GPL-3.0-or-later
//! The clock panel of the city layer (object 0x7C0020; docs/systems/ui.md "Clock panel").
//!
//! `ClockPanel_ctor` 0x74DD30 / init 0x74DE10: `graphics\Clock.spr` (`+0x20`, the face) and
//! `graphics\ClockButtons.spr` (`+0x24`, the buttons), panel size = Clock.spr frame 0x30 (67 x 88), placed at
//! (screen w − 100, screen h − 100). Fields (u32 index): `[5]` sub-step 0..24, `[6]` hour 0..12, `[7]` day 0..4,
//! `[0xA]` = 0x285470 (one hand step of the 32-bit week phase), `[0xB]` the faster button's frame (3 up, 4 pressed,
//! 5 disabled), `[0xC]` the slower button's frame (0 up, 1 pressed, 2 disabled), `[0xD]` the zone under the mouse,
//! `[0xE]` the zone pressed last, `[0xF..0x13]` the speed table {1, 2, 4, 8, 10}, `[0x14]` the speed index,
//! `[0x16/0x17]` the drag offset, byte `+0x10` dragging.
//!
//! - Hands 0x74DF20: `v = !Game_week_phase()` (0x5C3BC0 = remaining week time x `0xFFFFFFFF / week length`
//!   `+0x120C`, the time clamped at week start + length − 60), `steps = v / 0x285470` (0..1626),
//!   sub = steps % 25, hour = steps / 25 % 13, day = min(steps / 325, 4).
//! - Draw 0x74DF90 (Clock.spr unless noted): speed byte game `+0x16D8` < 10: face 0x30, day 0x1A + day, hour
//!   0x1E + hour when hour ≠ 0, sub-step hand sub + 1; at speed 10 the face 0x31, day and hour only. Then
//!   (single player) the buttons of ClockButtons.spr (slower `[0xC]`, faster `[0xB]`) and the speed lamp
//!   Clock.spr 0x2B + index.
//! - Buttons (same function, single player): while the left button is down a new press on zone 1 (slower) shows
//!   frame 1, on zone 2 (faster) frame 4 (`Sound_click`); with the button up, zone 1 with frame 1 and index > 0
//!   steps down, zone 2 with frame 4 and index < 4 steps up (speed byte = table[index]); then slower = 2 at index
//!   0 else 0, faster = 5 at index 4 else 3.
//! - Hit test 0x74E1C0: 0 while the end-of-week flag game `+0x16E8` is set; pixel test (0x6A1420) of the
//!   ClockButtons.spr frame of the slower button unless disabled -> 1, of the faster one unless disabled -> 2,
//!   else of ClockButtons.spr frame 9 (the panel's shape) -> 9. 0x74E2C0 (called from it): keys `]` / `.` (scan
//!   0x1B / 0x34) step up, `[` / `,` (0x1A / 0x33) step down.
//! - Drag 0x74E4D0: a press on zone 9 drags the panel (offset to the mouse kept), clamped to the screen;
//!   0x74E5E0 ends it. Reset 0x74E470: index 0, speed 1.
//!
//! Not ported: the network branches (speed requests, message 0x11). The front end's speed `Session::set_speed`
//! follows the table (1..10).

use crate::gfx::Frame;
use crate::session::{Session, WEEK_LENGTH};
use formats::spr::Sprite;

/// `[0xF..0x13]`: the speeds of the five lamp positions.
pub const SPEEDS: [u8; 5] = [1, 2, 4, 8, 10];
/// `[0xA]`: one step of the hands in the 32-bit week phase.
const STEP: u32 = 0x285470;

/// Zones of the hit test.
pub const SLOWER: u8 = 1;
pub const FASTER: u8 = 2;
pub const BODY: u8 = 9;

pub struct ClockPanel {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// `[0x14]`: index into `SPEEDS`.
    pub index: usize,
    /// `[0xC]` / `[0xB]`: ClockButtons.spr frames of the slower / faster button.
    pub slower: usize,
    pub faster: usize,
    /// `[0xE]`: the zone a press is on (0 none).
    pressed: u8,
    /// `[0x16/0x17]`: panel minus mouse while dragging.
    drag: Option<(i32, i32)>,
    face: Vec<Sprite>,
    buttons: Vec<Sprite>,
    /// Screen size (the drag clamp).
    pub screen: (i32, i32),
}

/// (sub-step 0..24, hour 0..12, day 0..4) of 0x74DF20 for game time `time` in a week that started at `start`.
pub fn hands(time: u32, start: u32, length: u32) -> (u32, u32, u32) {
    let length = length.max(61);
    // 0x5C3BC0: the time +0x16DC is held at week start + length - 60
    let elapsed = time.wrapping_sub(start).min(length - 60);
    let scale = 0xFFFF_FFFFu32 / length;
    let phase = (length - elapsed).wrapping_mul(scale);
    let steps = !phase / STEP;
    (steps % 25, steps / 25 % 13, (steps / 325).min(4))
}

/// Sprite-pixel test of 0x6A1420: frame `fr` drawn at (x, y) has a non-transparent pixel at (mx, my).
fn pixel(spr: &[Sprite], fr: usize, x: i32, y: i32, mx: i32, my: i32) -> bool {
    let Some(s) = spr.get(fr) else { return false };
    let (cx, cy) = (mx - x - i32::from(s.x), my - y - i32::from(s.y));
    cx >= 0 && cy >= 0 && cx < i32::from(s.w) && cy < i32::from(s.h) && s.pixels[(cy * i32::from(s.w) + cx) as usize] != 0
}

impl ClockPanel {
    /// 0x74DD30 + 0x74DE10 for a screen of `sw` x `sh`; the art is empty when the files are missing (then
    /// nothing is drawn or hit).
    pub fn new(g: &formats::GameDir, sw: i32, sh: i32) -> ClockPanel {
        let load = |p: &str| g.read_cat(formats::AssetCategory::UiArt, p).ok().and_then(|d| formats::spr::parse(&d).ok()).unwrap_or_default();
        ClockPanel::with_art(load("Graphics/Clock.spr"), load("Graphics/ClockButtons.spr"), sw, sh)
    }

    pub fn with_art(face: Vec<Sprite>, buttons: Vec<Sprite>, sw: i32, sh: i32) -> ClockPanel {
        let (w, h) = face.get(0x30).map_or((67, 88), |s| (i32::from(s.w), i32::from(s.h)));
        ClockPanel { x: sw - 100, y: sh - 100, w, h, index: 0, slower: 2, faster: 3, pressed: 0, drag: None, face, buttons, screen: (sw, sh) }
    }

    /// A body drag is in progress (`[0x10]`; it sets the mouse-capture flag `DAT_007B3B7C`, `ClockPanel_drag`
    /// 0x74E4D0).
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The index of the session's speed (the front end's other speed setters, a loaded save's `+0x16D8`).
    pub fn sync(&mut self, s: &Session) {
        let sp = s.tick.clock.speed;
        self.index = SPEEDS.iter().rposition(|&v| v <= sp).unwrap_or(0);
        self.slower = if self.pressed == SLOWER { 1 } else if self.index == 0 { 2 } else { 0 };
        self.faster = if self.pressed == FASTER { 4 } else if self.index == 4 { 5 } else { 3 };
    }

    /// 0x74E1C0 without the keys: the zone at (mx, my).
    pub fn hit(&self, s: &Session, mx: i32, my: i32) -> u8 {
        if s.week_box.is_some() || s.tick.clock.end_of_week {
            return 0;
        }
        if self.slower != 2 && pixel(&self.buttons, self.slower, self.x, self.y, mx, my) {
            return SLOWER;
        }
        if self.faster != 5 && pixel(&self.buttons, self.faster, self.x, self.y, mx, my) {
            return FASTER;
        }
        if pixel(&self.buttons, 9, self.x, self.y, mx, my) {
            return BODY;
        }
        0
    }

    /// Step the speed index by `d` (the buttons' release, keys `[` `]` of 0x74E2C0).
    pub fn step(&mut self, s: &mut Session, d: i32) {
        self.sync(s);
        let i = (self.index as i32 + d).clamp(0, 4) as usize;
        if i != self.index {
            self.index = i;
            s.set_speed(SPEEDS[i]);
        }
        self.sync(s);
    }

    /// Fan edition key Backspace (owner play-test 2026-11-15 B4; the original has no such key: Space in the street
    /// view is the Rooftop view, P pauses, `[` / `,` step down): back to normal speed, as the clock's reset 0x74E470
    /// (index 0, speed 1).
    pub fn normal(&mut self, s: &mut Session) {
        if s.tick.clock.speed != SPEEDS[0] {
            s.set_speed(SPEEDS[0]);
        }
        self.sync(s);
    }

    /// Left press at (mx, my); returns whether the panel took it (zones 1, 2, 9).
    pub fn press(&mut self, s: &Session, mx: i32, my: i32) -> bool {
        self.sync(s);
        match self.hit(s, mx, my) {
            0 => return false,
            BODY => self.drag = Some((self.x - mx, self.y - my)),
            z => self.pressed = z,
        }
        self.sync(s);
        true
    }

    /// The mouse moved with the button held: the dragged panel follows (0x74E4D0), clamped to the screen.
    pub fn drag_to(&mut self, mx: i32, my: i32) {
        if let Some((ox, oy)) = self.drag {
            self.x = (mx + ox).max(0).min(self.screen.0 - self.w);
            self.y = (my + oy).max(0).min(self.screen.1 - self.h);
        }
    }

    /// Left release at (mx, my): a pressed button acts when the release is still on it. Returns whether the
    /// panel had the press.
    pub fn release(&mut self, s: &mut Session, mx: i32, my: i32) -> bool {
        if self.drag.is_some() {
            // the last position first (drag_to needs the grab offset), then the drag ends
            self.drag_to(mx, my);
            self.drag = None;
            return true;
        }
        let p = std::mem::take(&mut self.pressed);
        if p == 0 {
            return false;
        }
        let z = self.hit(s, mx, my);
        if z == SLOWER && p == SLOWER {
            self.step(s, -1);
        } else if z == FASTER && p == FASTER {
            self.step(s, 1);
        }
        self.sync(s);
        true
    }

    /// 0x74DF20 + 0x74DF90.
    pub fn draw(&mut self, f: &mut Frame, rgb: &[u32; 256], s: &Session) {
        if self.face.len() <= 0x31 || self.buttons.len() <= 9 {
            return;
        }
        self.sync(s);
        let (sub, hour, day) = hands(s.tick.clock.time, s.tick.clock.week_start, WEEK_LENGTH);
        let fast = s.tick.clock.speed >= 10;
        let (x, y) = (self.x, self.y);
        let mut put = |spr: &[Sprite], fr: usize| f.sprite(rgb, &spr[fr], x, y);
        put(&self.face, if fast { 0x31 } else { 0x30 });
        put(&self.face, 0x1A + day as usize);
        if hour != 0 {
            put(&self.face, 0x1E + hour as usize);
        }
        if !fast {
            put(&self.face, sub as usize + 1);
        }
        put(&self.buttons, self.slower);
        put(&self.buttons, self.faster);
        put(&self.face, 0x2B + self.index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Art;

    #[test]
    fn clock_art_follows_pack_policy() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("clock-art-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let pack = root.join("pack");
        for (folder, ink) in [(&root, 1), (&pack, 2)] {
            fs::create_dir_all(folder.join("Graphics")).unwrap();
            let sp = Sprite { w: 1, h: 1, x: 0, y: 0, frame_w: 1, frame_h: 1, pixels: vec![ink] };
            let data = formats::spr::write(&[sp]).unwrap();
            fs::write(folder.join("Graphics/Clock.spr"), &data).unwrap();
            if folder == &root {
                fs::write(folder.join("Graphics/ClockButtons.spr"), &data).unwrap();
            }
        }
        let game = formats::GameDir::new(&root);
        let inks = |g: &formats::GameDir| {
            let panel = ClockPanel::new(g, 640, 480);
            (panel.face[0].pixels[0], panel.buttons.first().map(|s| s.pixels[0]))
        };
        assert_eq!(inks(&game), (1, Some(1)));
        assert_eq!(inks(&game.clone().with_pack(&pack, false)), (2, Some(1)));
        let strict = game.with_pack(&pack, true);
        assert_eq!(inks(&strict), (2, None));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hands_split_the_week() {
        let l = WEEK_LENGTH;
        assert_eq!(hands(1000, 1000, l), (0, 0, 0));
        // one hand step = 1/1625 of the week
        let step = l / 1625 + 1;
        assert_eq!(hands(step, 0, l), (1, 0, 0));
        assert_eq!(hands(l / 5 + 10, 0, l).2, 1);
        assert_eq!(hands(l / 65 + 10, 0, l).1, 1);
        // held at week start + length - 60: the last step 1624 (day 4, hour 12, sub-step 24)
        assert_eq!(hands(l * 2, 0, l), (24, 12, 4));
    }

    /// Panel at (w − 100, h − 100), the buttons' hit test and the speed steps on a loaded save, and a render of
    /// the panel (`clock_panel.png` in the temp dir).
    #[test]
    fn clock_panel_buttons_and_render() {
        let args = ["--game-dir".to_string(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string()];
        let Ok(g) = formats::GameDir::locate(&args) else { return };
        let (Some(art), Some(mut s)) = (Art::load(&g).ok(), crate::testdata::session(&g, "Week 25.011")) else { return };
        let mut c = ClockPanel::new(&g, 800, 600);
        assert_eq!((c.x, c.y, c.w, c.h), (700, 500, 67, 88));
        s.set_speed(1);
        c.sync(&s);
        assert_eq!((c.index, c.slower, c.faster), (0, 2, 3));
        // ClockButtons.spr frame 3 (faster) is 20 x 16 at (47, 3), frame 0 (slower) 19 x 16 at (3, 4)
        let (fx, fy) = (c.x + 47 + 10, c.y + 3 + 8);
        assert_eq!(c.hit(&s, fx, fy), FASTER);
        assert_eq!(c.hit(&s, c.x + 3 + 9, c.y + 4 + 8), BODY, "slower disabled at index 0 -> the panel under it");
        assert_eq!(c.hit(&s, c.x + 30, c.y + 50), BODY);
        assert_eq!(c.hit(&s, c.x - 5, c.y - 5), 0);
        assert!(c.press(&s, fx, fy));
        assert_eq!(c.faster, 4);
        assert!(c.release(&mut s, fx, fy));
        assert_eq!((c.index, s.tick.clock.speed, c.slower, c.faster), (1, 2, 0, 3));
        // a release away from the button does nothing
        c.press(&s, fx, fy);
        c.release(&mut s, 0, 0);
        assert_eq!(s.tick.clock.speed, 2);
        for _ in 0..5 {
            c.step(&mut s, 1);
        }
        assert_eq!((c.index, s.tick.clock.speed, c.faster), (4, 10, 5));
        assert_eq!(c.hit(&s, fx, fy), BODY, "the disabled faster button falls through to the panel");
        c.press(&s, c.x + 3 + 9, c.y + 4 + 8);
        c.release(&mut s, c.x + 3 + 9, c.y + 4 + 8);
        assert_eq!(s.tick.clock.speed, 8);
        // the Fan edition's Backspace: normal speed at once
        c.normal(&mut s);
        assert_eq!((c.index, s.tick.clock.speed, c.slower), (0, 1, 2));

        // drag the panel by its body, clamped to the screen
        assert!(c.press(&s, c.x + 30, c.y + 50));
        c.drag_to(790, 590);
        c.release(&mut s, 790, 590);
        assert_eq!((c.x, c.y), (800 - 67, 600 - 88));
        // render (speed 8: face 0x30 with the sub-step hand)
        let mut f = Frame::new(800, 600);
        c.draw(&mut f, &art.rgb, &s);
        let lit = (c.y..c.y + c.h).flat_map(|y| (c.x..c.x + c.w).map(move |x| (x, y))).filter(|&(x, y)| f.px[(y * 800 + x) as usize] != 0).count();
        assert!(lit > 67 * 88 / 2, "the face covers the panel ({lit} pixels)");
        let out = std::env::temp_dir().join("clock_panel.png");
        let _ = std::fs::write(out, platform::png::encode(&f.px, 800, 600));
        // no hit while the week-end box is open
        s.end_week();
        assert_eq!(c.hit(&s, c.x + 30, c.y + 50), 0);
    }
}
