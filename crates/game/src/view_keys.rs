// SPDX-License-Identifier: GPL-3.0-or-later
//! Street-view keys found missing by the run 73 j control sweep (docs/front_end_controls.md section 11).
//!
//! - **F1..F4, End** (`StreetView_update` 0x709380, scan codes 0x3B..0x3E and 0xCF, each once per press through the
//!   latch `DAT_009008B0`): `0x739130` (the click sound once) and the order column's mode `+0x1E0` = 0..4, exactly
//!   as the column's buttons Kill / Assault / Tail / Go to / Flee (zones 0x19D..0x1A1); mode 4 (Flee) gives the
//!   order in the same frame (0x70D680, then 0x70DA90(0)). Not while an edit box has the focus (`DAT_007B3B80`).
//! - **Space** (scan 0x39, `DAT_008FCC49`): the street view opens the Rooftop view at its centre, the same code as its
//!   Rooftop View button (0x707B80 zone 0x67). The view acts once per press: its byte `+0x1C5` is set on every
//!   frame without Space and the press acts only while it is set (the street view closes then). The Rooftop view's
//!   own Space (0x754E30, byte `+0x86`, a street view at its centre) has the same latch, so holding Space does not
//!   switch back and forth. Here one latch serves both views ([`space_take`], armed by [`space_poll`] on every frame
//!   Space is up), as only one of them is up at a time.

use std::sync::atomic::{AtomicBool, Ordering};

/// The order column zone of an order-mode key (virtual-key codes of F1..F4 and End), or None.
pub fn order_zone(vk: u32) -> Option<i32> {
    match vk {
        0x70..=0x73 => Some(0x19D + (vk - 0x70) as i32),
        0x23 => Some(0x1A1),
        _ => None,
    }
}

/// The map direction (blocks in x, y) of a key that scrolls the street view (0x708190): Up, Down, Left and Right (scan
/// codes 0xC8, 0xD0, 0xCB, 0xCD) and the numeric pad's eight outer keys (0x47..0x51), or None.
pub fn scroll_dir(vk: u32) -> Option<(i32, i32)> {
    Some(match vk {
        0x26 | 0x67 => (0, -1),
        0x28 | 0x63 => (0, 1),
        0x25 | 0x61 => (-1, 0),
        0x27 | 0x69 => (1, 0),
        0x62 => (-1, 1),
        0x64 => (-1, -1),
        0x66 => (1, 1),
        0x68 => (1, -1),
        _ => return None,
    })
}

/// The scrolling keys in the order 0x708190 reads them (scan codes 0xC8, 0xD0, 0xCB, 0xCD, 0x4F, 0x50, 0x51, 0x4B, 0x4D,
/// 0x47, 0x48, 0x49).
const SCROLL_KEYS: [u32; 12] = [0x26, 0x28, 0x25, 0x27, 0x61, 0x62, 0x63, 0x64, 0x66, 0x67, 0x68, 0x69];

/// The direction of the scrolling keys that `held` says are down: the first in [`SCROLL_KEYS`], whichever was pressed
/// first. It takes the 400 ms, so the original skips the others in that frame.
pub fn scroll_held(held: impl Fn(u32) -> bool) -> Option<(i32, i32)> {
    SCROLL_KEYS.into_iter().find(|&k| held(k)).and_then(scroll_dir)
}

/// The views' Space latch (`+0x1C5` / `+0x86`): set on a frame without Space.
static SPACE_ARMED: AtomicBool = AtomicBool::new(false);

/// Each frame: arms the Space latch while Space is up.
pub fn space_poll() {
    if !space_down() {
        SPACE_ARMED.store(true, Ordering::Relaxed);
    }
}

/// A Space press: true when the view acts on it (the latch was armed), which disarms it.
pub fn space_take() -> bool {
    SPACE_ARMED.swap(false, Ordering::Relaxed)
}

fn space_down() -> bool {
    vk_held(0x20)
}

/// Virtual key `vk` is down (the thread's key state, as of the messages read so far).
pub fn vk_held(vk: i32) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetKeyState(vk: i32) -> i16;
        }
        // SAFETY: GetKeyState only reads the thread's key state.
        unsafe { GetKeyState(vk) < 0 }
    }
    #[cfg(not(windows))]
    {
        platform::win32::key_held(vk as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_keys_scroll_opposite_ways() {
        // Up / Down, Left / Right, pad 8 / 2, 4 / 6, 7 / 3, 9 / 1
        for (a, b) in [(0x26, 0x28), (0x25, 0x27), (0x68, 0x62), (0x64, 0x66), (0x67, 0x63), (0x69, 0x61)] {
            let (a, b) = (super::scroll_dir(a).unwrap(), super::scroll_dir(b).unwrap());
            assert_eq!((a.0 + b.0, a.1 + b.1), (0, 0));
        }
        assert_eq!(super::scroll_dir(0x65), None, "pad 5 stops");
    }

    /// Two scrolling keys held: the order of the original's key table decides, not the last press (0x7081AF..0x7083A2).
    #[test]
    fn the_first_scrolling_key_of_the_table_wins() {
        let dir = |down: &[u32]| scroll_held(|k| down.contains(&k));
        assert_eq!(dir(&[]), None);
        assert_eq!(dir(&[0x27, 0x26]), Some((0, -1)), "Up before Right");
        assert_eq!(dir(&[0x25, 0x28]), Some((0, 1)), "Down before Left");
        assert_eq!(dir(&[0x69, 0x64]), scroll_dir(0x64), "pad 4 before pad 9");
        assert_eq!(dir(&[0x67, 0x27]), scroll_dir(0x27), "the arrows before the pad");
        for k in 0..0x100 {
            assert_eq!(dir(&[k]), scroll_dir(k), "key {k:#x} alone");
        }
    }

    #[test]
    fn order_keys_are_the_column_zones() {
        assert_eq!([0x70, 0x71, 0x72, 0x73, 0x23].map(order_zone), [Some(0x19D), Some(0x19E), Some(0x19F), Some(0x1A0), Some(0x1A1)]);
        assert_eq!(order_zone(0x74), None, "F5 is the first message log");
        assert_eq!(order_zone(0x24), None, "Home is the Rooftop view");
    }

    #[test]
    fn space_acts_once_per_press() {
        SPACE_ARMED.store(true, Ordering::Relaxed);
        assert!(space_take());
        // auto-repeat while held: no new frame without Space in between
        assert!(!space_take());
        SPACE_ARMED.store(true, Ordering::Relaxed);
        assert!(space_take());
    }
}
