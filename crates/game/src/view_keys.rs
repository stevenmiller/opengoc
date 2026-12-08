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
