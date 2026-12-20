// SPDX-License-Identifier: GPL-3.0-or-later
//! The software cursor: `UI_frame` 0x62D850 step 7 picks a cursor id each frame and 0x6A0820 draws that sprite of
//! `Sprites.spr` at the mouse position plus the sprite's own (x, y) (the hotspot: the arrow's tip, the cross's
//! centre). The game shows no Windows cursor over its window (`WM_SETCURSOR`, ui.md).
//!
//! Ids (`Sprites.spr` frames): 8 arrow, 9 arrow in a "no" circle, 10 cross, 0xB four-way arrow (move), 0xC..0xF
//! the resize arrows, 0x13 the street view's `+0x148` arrow, 0x14 help "?", 0x15..0x18 the street view's order
//! cursors (arrow with gun / bat / footprints / red arrow), −1 none.
//!
//! The id comes from the hovered window's `Cursor(zone)` (vtable slot 6):
//! - `Window_cursor` 0x735F80 (most windows): help mode 0x14; zone 0 → 9; edges 1..8 → the resize arrows when the
//!   window is resizable (`+0x30`), else 9; the client 9 → 10; 0xB (a disabled button) → 9; the title bar's drag
//!   zone 0x192 → 0xB when the window can be dragged (`+0x2C`), else 9; every other zone (title 0x190 / 0x191,
//!   buttons 100 + k, close box 400, 0x198..) → 8.
//! - City Plan 0x4EE570: 9 while `+0x1FC`, none over the map (zone 9) while `+0x128`, else 0x735F80.
//! - Street View 0x707860: 0x735F80, 10 → 0x13 while `+0x148`; over the map (hovered zone `+0x94` = 9) the order
//!   mode `+0x1E0` 0 / 1 / 2 / 3 (Kill / Assault / Tail / Go to) gives 0x15 / 0x16 / 0x17 / 0x18.
//! - Person popup 0x4A91A0: 9 while `+0x160`, else 0x735F80. Building window 0x6B1040: 9 while the window found by
//!   0x62ED80 has its byte `+0x110` set or while `+0x1CC`, else 0x735F80.
//! - Organiser 0x5FF080: 9 while its byte `+0x110` is set or `+0x3C70` is clear; help 0x14; zones 0x1A2..0x1B5,
//!   100..298, 400, 0x1B6, 10 and 700..818 → 8; any other zone → 9.
//!
//! `UI_frame` then: no hovered window → 9 (while the mouse is captured, `DAT_007B3B7C`, the last id stays); the
//! clock panel's zone (`ClockPanel_hit_test` 0x74E1C0) wins: its body 9 → 0xB, a button → 8; in the city layer
//! with game speed `+0x16D8` > 4 and the game not paused (`+0x14E4`) no cursor is drawn.
//!
//! Help mode (help_win.rs): 0x14 for every window and the organiser (not over the clock panel, whose zone wins).
//!
//! The street view's `+0x148` is Flip Screen's first step (zone 0x6C toggles it; the next press on the map picks
//! the block, street_ui.rs `Street::flip_click`; 0x708470's building label press also clears it).
//!
//! Window drags and resizes (windrag.rs): the building window, the person popups, the week-end box and the help
//! window show [`window`] for their zones (title bar 0xB, edges the resize arrows where resizable); while one is
//! dragged the mouse is captured and the id of the zone `DAT_0080CA10` stays (a resize's corner promotion changes it).
//!
//! Not ported (no such state in this front end): the City Plan's `+0x1FC` / `+0x128`, the person popup's `+0x160`,
//! the building window's `+0x1CC` / `+0x110` tests, `DAT_007B3B68` / `DAT_007B3BA4` (no cursor drawn while set);
//! the Tagged Characters window's and the quit box's title bars still show [`base`] (no drag of them here).

use crate::gfx::{Art, Frame};

pub const ARROW: i32 = 8;
pub const NOT: i32 = 9;
pub const CROSS: i32 = 10;
pub const MOVE: i32 = 0xB;
/// The street view's order cursor for mode 0 (Kill); + mode for Assault / Tail / Go to.
pub const ORDER: i32 = 0x15;
/// No cursor.
pub const NONE: i32 = -1;
/// Help mode's "?" (`DAT_007C0BD8`, help_win.rs).
pub const HELP: i32 = 0x14;
/// The street view's client while Flip Screen waits for its block (`+0x148`, 0x707860).
pub const FLIP: i32 = 0x13;

/// `Window_cursor` 0x735F80 for a window that cannot be resized or dragged (none can in this front end), outside
/// help mode.
pub fn base(zone: u32) -> i32 {
    match zone {
        9 => CROSS,
        0..=8 | 0xB | 0x192 => NOT,
        _ => ARROW,
    }
}

/// `Window_cursor` 0x735F80 outside help mode for a window that can be dragged (`+0x2C`) / resized (`+0x30`): the
/// edges 1 / 4 → 0xE, 2 / 3 → 0xF, 5 / 6 → 0xC, 7 / 8 → 0xD when resizable; the title bar 0x192 → 0xB when draggable;
/// else as [`base`].
pub fn window(zone: u32, drag: bool, resize: bool) -> i32 {
    match zone {
        1 | 4 if resize => 0xE,
        2 | 3 if resize => 0xF,
        5 | 6 if resize => 0xC,
        7 | 8 if resize => 0xD,
        0x192 if drag => MOVE,
        _ => base(zone),
    }
}

/// The organiser's cursor 0x5FF080 for the button under the mouse (the Rust organiser's buttons stand for the
/// original's zones; every one of them is drawn with the arrow).
pub fn organiser(on_button: bool) -> i32 {
    if on_button {
        ARROW
    } else {
        NOT
    }
}

/// 0x6A0820: sprite `id` of `Sprites.spr` at (x, y) + its offset; nothing for −1 or a missing frame.
pub fn draw(f: &mut Frame, art: &Art, id: i32, x: i32, y: i32) {
    let Some(sp) = usize::try_from(id).ok().and_then(|i| art.sprites.get(i)) else { return };
    let small = std::mem::replace(&mut f.small, false);
    f.sprite(&art.cursor_rgb, sp, x, y);
    f.small = small;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_cursor_ids() {
        // 0x735F80 without help mode, a fixed window: nothing / edges 9, client the cross, buttons the arrow
        assert_eq!([0, 1, 8, 9, 0xB, 0x190, 0x191, 0x192, 100, 400, 0x198, 0x1A2].map(base), [9, 9, 9, 10, 9, 8, 8, 9, 8, 8, 8, 8]);
        // draggable / resizable windows (0x735F80 with `+0x2C` / `+0x30`)
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8, 9, 0x192, 400].map(|z| window(z, true, true)), [0xE, 0xF, 0xF, 0xE, 0xC, 0xC, 0xD, 0xD, 10, 0xB, 8]);
        assert_eq!([1, 6, 0x192].map(|z| window(z, true, false)), [9, 9, 0xB]);
    }
}
