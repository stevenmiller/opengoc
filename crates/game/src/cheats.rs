// SPDX-License-Identifier: GPL-3.0-or-later
//! The original's two cheats (docs/systems/ui.md "Keys"; run 73 j, docs/front_end_controls.md). Both act in single
//! player only, which is every game of this port.
//!
//! - **I LOVE HANSON** (`UI_frame` 0x62D850 step 2): while no edit box has the focus (`DAT_007B3B80` = 0), one typed
//!   character a frame (`Input_read_char` 0x765370) is compared with the next of the 13 characters at 0x7B3BC8
//!   ("I LOVE HANSON", capitals and spaces); a match steps the index `DAT_0080C3D4`, any other character sets it back
//!   to 0 (the mismatching character is not tried as a new first one). The thirteenth match sets the index to 0
//!   and the player's gang's cash (game `+0x210` -> `+0x514`) to 50 000.
//! - **D + A + R + T** (`Organiser_update` 0x5E4500, key states by scan code 0x20 / 0x1E / 0x13 / 0x14 of the key
//!   table 0x8FCC10): while D is held, the first frame that also has A, R and T held and the latch 0x7C5E50 clear
//!   adds 1000 to the cash of the gang whose index is game `+0x505` and 1100 (0x44C) to each other of the four gangs
//!   (`Game_gang_by_index` 0..3), and sets the latch; the latch clears only on a frame without D.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use sim::world::World;

/// 0x7B3BC8: the 13 characters of the typed cheat.
pub const HANSON: &[u8; 13] = b"I LOVE HANSON";

/// `DAT_0080C3D4`: how many characters of [`HANSON`] were typed in a row.
static HANSON_AT: AtomicUsize = AtomicUsize::new(0);
/// `DAT_007C5E50`: the D+A+R+T cheat ran during this press of D.
static DART_LATCH: AtomicBool = AtomicBool::new(false);

/// Do not intercept a letter with a new shortcut during the original typed sequence.
pub(crate) fn expects_letter(vk: u32) -> bool {
    let i = HANSON_AT.load(Ordering::Relaxed);
    i != 0 && HANSON.get(i).is_some_and(|&c| u32::from(c) == vk)
}

/// One typed character for the I LOVE HANSON matcher (only when no edit box has the focus). True when this
/// character completed it and the player's cash was set to 50 000.
pub fn hanson(w: &mut World, player: usize, c: u32) -> bool {
    let at = HANSON_AT.load(Ordering::Relaxed);
    if c != u32::from(HANSON[at]) {
        HANSON_AT.store(0, Ordering::Relaxed);
        return false;
    }
    if at + 1 < HANSON.len() {
        HANSON_AT.store(at + 1, Ordering::Relaxed);
        return false;
    }
    HANSON_AT.store(0, Ordering::Relaxed);
    if player < w.gangs.len() {
        sim::week::gang_data_mut(w, player).cash = 50_000;
    }
    true
}

/// One organiser frame of the D+A+R+T cheat with the held state of D, A, R and T. True when it paid out.
pub fn dart(w: &mut World, player: usize, held: [bool; 4]) -> bool {
    if !held[0] {
        DART_LATCH.store(false, Ordering::Relaxed);
        return false;
    }
    if !(held[1] && held[2] && held[3]) || DART_LATCH.load(Ordering::Relaxed) {
        return false;
    }
    for i in 0..w.gang_count() {
        let add: u32 = if i == player { 1000 } else { 0x44C };
        let c = &mut sim::week::gang_data_mut(w, i).cash;
        *c = c.wrapping_add(add);
    }
    DART_LATCH.store(true, Ordering::Relaxed);
    true
}

/// The held state of D, A, R and T by key position (scan codes 0x20, 0x1E, 0x13, 0x14, as the original's DirectInput
/// key table; the US-layout letters on any layout).
pub fn dart_keys() -> [bool; 4] {
    [0x20u32, 0x1E, 0x13, 0x14].map(scan_held)
}

fn scan_held(scan: u32) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
            fn GetKeyState(vk: i32) -> i16;
        }
        // SAFETY: both only read the keyboard layout / the thread's key state.
        unsafe {
            let vk = MapVirtualKeyW(scan, 1); // MAPVK_VSC_TO_VK
            vk != 0 && GetKeyState(vk as i32) < 0
        }
    }
    #[cfg(not(windows))]
    {
        // D, A, R, T by position: the scan codes' US letters
        let vk = match scan { 0x20 => b'D', 0x1E => b'A', 0x13 => b'R', 0x14 => b'T', _ => return false };
        platform::win32::key_held(u32::from(vk))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    fn session() -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::names::init(&g);
        crate::testdata::session(&g, "Week 25.011")
    }

    /// One test for both (they share no state, but each keeps a global like the original).
    #[test]
    fn hanson_and_dart() {
        let Some(mut s) = session() else { return };
        let p = s.player();
        let cash = |s: &Session, i: usize| sim::week::gang_data(&s.world, i).cash;
        // I LOVE HANSON: all thirteen in a row, capitals; a wrong character restarts and is not a new first one
        HANSON_AT.store(0, Ordering::Relaxed);
        for &c in b"I LOVX I LOVE HANSO" {
            assert!(!hanson(&mut s.world, p, u32::from(c)));
        }
        assert_eq!(HANSON_AT.load(Ordering::Relaxed), 12);
        assert_ne!(cash(&s, p), 50_000);
        assert!(hanson(&mut s.world, p, u32::from(b'N')));
        assert_eq!(cash(&s, p), 50_000);
        assert_eq!(HANSON_AT.load(Ordering::Relaxed), 0);
        assert!(!hanson(&mut s.world, p, u32::from(b'i')), "lower case is another character");
        // D+A+R+T: once per press of D; the player +1000, the others +1100
        DART_LATCH.store(false, Ordering::Relaxed);
        let before: Vec<u32> = (0..4).map(|i| cash(&s, i)).collect();
        assert!(!dart(&mut s.world, p, [true, true, true, false]));
        assert!(dart(&mut s.world, p, [true, true, true, true]));
        assert!(!dart(&mut s.world, p, [true, true, true, true]), "held: no second payment");
        assert!(!dart(&mut s.world, p, [true, false, false, false]), "A, R, T up but D held: still latched");
        assert!(!dart(&mut s.world, p, [true, true, true, true]));
        for i in 0..4 {
            assert_eq!(cash(&s, i), before[i] + if i == p { 1000 } else { 1100 }, "gang {i}");
        }
        assert!(!dart(&mut s.world, p, [false, true, true, true]), "D up clears the latch");
        assert!(dart(&mut s.world, p, [true, true, true, true]));
        assert_eq!(cash(&s, p), before[p] + 2000);
    }
}
