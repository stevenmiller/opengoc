// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform layer: a raw-Win32 window that shows 32-bit frames ([`win32`]) and the pure scaling/letterbox
//! maths behind it ([`display`]); sound output ([`audio`]: software mixer, waveOut, MCI music); per-user settings ([`registry`]). Adapted from the sibling colonization-rs project.

pub mod audio;
pub mod clipboard;
pub mod display;
pub mod os_random;
pub mod pixel_filter;
pub mod png;
pub mod registry;
pub mod sharptext;
#[cfg(windows)]
pub mod gdifont;
#[cfg(unix)]
#[path = "unix_gdifont.rs"]
pub mod gdifont;
#[cfg(windows)]
pub mod win32;
#[cfg(unix)]
#[path = "unix_window.rs"]
pub mod win32;
/// Backend-neutral name for the window/event contract. Kept alongside `win32` for source compatibility.
pub use win32 as window;

/// The local date and time at a file's last write, including daylight saving.
pub struct LocalTime {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
}

pub fn local_time(unix_seconds: u64) -> Option<LocalTime> {
    let seconds = libc::time_t::try_from(unix_seconds).ok()?;
    let mut result = std::mem::MaybeUninit::<libc::tm>::uninit();
    // Both calls write to our own buffer. Only read it on success.
    #[cfg(windows)]
    let ok = unsafe { libc::localtime_s(result.as_mut_ptr(), &seconds) == 0 };
    #[cfg(unix)]
    let ok = unsafe { !libc::localtime_r(&seconds, result.as_mut_ptr()).is_null() };
    if !ok {
        return None;
    }
    let t = unsafe { result.assume_init() };
    Some(LocalTime {
        year: t.tm_year.checked_add(1900)?,
        month: t.tm_mon + 1,
        day: t.tm_mday,
        hour: t.tm_hour,
        minute: t.tm_min,
    })
}

/// Modifier bits or-ed into [`win32::Event::Key`] codes (virtual-key code in the low 16 bits).
pub const KEY_CTRL: u32 = 1 << 16;
pub const KEY_SHIFT: u32 = 1 << 17;
pub const KEY_ALT: u32 = 1 << 18;
/// An auto-repeated key-down (`WM_KEYDOWN` with bit 30 of `lParam`: the key was already down).
pub const KEY_REPEAT: u32 = 1 << 19;

/// The US-layout virtual-key code of the typing-block key at set-1 scan code `scan` (not extended), the keys the
/// original reads by position: its in-game keys are DirectInput key states (table 0x8FCC10 indexed by scan code,
/// docs/systems/ui.md "Keys"), so a letter, digit, punctuation key or Space acts by where it sits, whatever the
/// layout (e.g. AZERTY's `A` key is the original's Q). 0 for other scan codes.
pub fn us_key_at(scan: u32) -> u32 {
    match scan {
        0x02..=0x0B => u32::from(b"1234567890"[(scan - 0x02) as usize]),
        0x0C => 0xBD,
        0x0D => 0xBB,
        0x10..=0x19 => u32::from(b"QWERTYUIOP"[(scan - 0x10) as usize]),
        0x1A => 0xDB,
        0x1B => 0xDD,
        0x1E..=0x26 => u32::from(b"ASDFGHJKL"[(scan - 0x1E) as usize]),
        0x27 => 0xBA,
        0x28 => 0xDE,
        0x29 => 0xC0,
        0x2B => 0xDC,
        0x2C..=0x32 => u32::from(b"ZXCVBNM"[(scan - 0x2C) as usize]),
        0x33 => 0xBC,
        0x34 => 0xBE,
        0x35 => 0xBF,
        0x39 => 0x20,
        _ => 0,
    }
}

/// The key code a `WM_KEYDOWN` reports to the game: a typing-block key by its position ([`us_key_at`]); any other
/// key keeps its virtual-key code `vk`, except one that would pose as a typing-block key (e.g. the ISO key 0x56
/// reporting VK_OEM_5 on some layouts), which reports 0xFF (no use): the original reads that position, not the
/// character.
pub fn key_by_position(scan: u32, extended: bool, vk: u32) -> u32 {
    let at = if extended { 0 } else { us_key_at(scan) };
    if at != 0 {
        return at;
    }
    let typing = matches!(vk, 0x20 | 0x30..=0x39 | 0x41..=0x5A | 0xBA..=0xC0 | 0xDB..=0xDE);
    if typing {
        0xFF
    } else {
        vk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_by_position() {
        // US layout: unchanged
        assert_eq!(key_by_position(0x10, false, 0x51), 0x51);
        assert_eq!(key_by_position(0x39, false, 0x20), 0x20);
        assert_eq!(key_by_position(0x35, false, 0xBF), 0xBF);
        // AZERTY: the key at US Q reports VK A, the one at US A reports VK Q; M sits at US `;`
        assert_eq!(key_by_position(0x10, false, 0x41), 0x51);
        assert_eq!(key_by_position(0x1E, false, 0x51), 0x41);
        assert_eq!(key_by_position(0x27, false, 0x4D), 0xBA);
        // QWERTZ: Y and Z swapped
        assert_eq!(key_by_position(0x15, false, 0x5A), 0x59);
        assert_eq!(key_by_position(0x2C, false, 0x59), 0x5A);
        // the help key: scan 0x35 on any layout; numpad / (extended 0x35) keeps VK_DIVIDE
        assert_eq!(key_by_position(0x35, false, 0xBD), 0xBF);
        assert_eq!(key_by_position(0x35, true, 0x6F), 0x6F);
        // ISO key 0x56 posing as VK_OEM_2 / VK_OEM_5: no use; cursor / function / numpad keys keep their codes
        assert_eq!(key_by_position(0x56, false, 0xBF), 0xFF);
        assert_eq!(key_by_position(0x56, false, 0xE2), 0xE2);
        assert_eq!(key_by_position(0x48, true, 0x26), 0x26);
        assert_eq!(key_by_position(0x47, false, 0x24), 0x24);
        assert_eq!(key_by_position(0x3B, false, 0x70), 0x70);
        assert_eq!(key_by_position(0x01, false, 0x1B), 0x1B);
        assert_eq!(key_by_position(0x1C, false, 0x0D), 0x0D);
    }
}
