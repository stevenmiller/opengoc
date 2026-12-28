// SPDX-License-Identifier: GPL-3.0-or-later
//! Plain text on the system clipboard, for the multiplayer invitation (the host copies it, the other player pastes
//! it). Windows and macOS; elsewhere the player types the text.

/// The clipboard's text, if it holds any.
pub fn get() -> Result<String, String> {
    imp::get()
}

/// Puts `text` on the clipboard, replacing what was there.
pub fn set(text: &str) -> Result<(), String> {
    imp::set(text)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 2;
    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> *mut c_void;
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, data: *mut c_void) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }
    /// Opens the clipboard for one call and closes it again however the call ends.
    struct Open;
    impl Open {
        fn new(writing: bool) -> Result<Self, String> {
            // SAFETY: the menu runs on the window's thread. EmptyClipboard must
            // assign an owner before SetClipboardData, so do not write without one.
            let owner = unsafe { GetActiveWindow() };
            if writing && owner.is_null() {
                return Err("Select the game window before copying the invitation".into());
            }
            for _ in 0..10 {
                if unsafe { OpenClipboard(owner) } != 0 {
                    return Ok(Open);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err("The clipboard is in use by another program".into())
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this value exists only while the clipboard is open on this thread.
            unsafe { CloseClipboard() };
        }
    }
    pub fn get() -> Result<String, String> {
        let _open = Open::new(false)?;
        // SAFETY: the handle belongs to the clipboard while it is open; it is locked, read within its own size and
        // unlocked before the clipboard closes.
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT);
            if h.is_null() {
                return Err("The clipboard holds no text".into());
            }
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return Err("The clipboard holds no text".into());
            }
            // Invitations fit in 256 characters. Bound even an unrelated large paste.
            let max = (GlobalSize(h) / 2).min(512);
            let units = std::slice::from_raw_parts(p, max);
            let end = units.iter().position(|&u| u == 0).unwrap_or(max);
            let text = String::from_utf16_lossy(&units[..end]);
            GlobalUnlock(h);
            Ok(text)
        }
    }
    pub fn set(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _open = Open::new(true)?;
        // SAFETY: the memory is allocated for the whole text plus its terminator and filled while locked. After a
        // successful SetClipboardData the clipboard owns it; on failure it is freed here.
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if h.is_null() {
                return Err("Out of memory for the clipboard".into());
            }
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                GlobalFree(h);
                return Err("Out of memory for the clipboard".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(h);
            if EmptyClipboard() == 0 || SetClipboardData(CF_UNICODETEXT, h).is_null() {
                GlobalFree(h);
                return Err("Could not copy to the clipboard".into());
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub fn get() -> Result<String, String> {
        let out = Command::new("/usr/bin/pbpaste").env("LC_ALL", "en_US.UTF-8")
            .output().map_err(|e| e.to_string())?;
        if !out.status.success() { return Err("Could not read the clipboard".into()); }
        String::from_utf8(out.stdout).map_err(|e| e.to_string())
    }

    pub fn set(text: &str) -> Result<(), String> {
        // Invitations go only through stdin, never command arguments or shell text.
        let mut child = Command::new("/usr/bin/pbcopy").env("LC_ALL", "en_US.UTF-8")
            .stdin(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let written = child.stdin.take().unwrap().write_all(text.as_bytes());
        let status = child.wait().map_err(|e| e.to_string())?;
        written.map_err(|e| e.to_string())?;
        if !status.success() { return Err("Could not write to the clipboard".into()); }
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    pub fn get() -> Result<String, String> {
        Err("Pasting is not available on this system: type the text".into())
    }
    pub fn set(_: &str) -> Result<(), String> {
        Err("Copying is not available on this system: read the text from the screen".into())
    }
}
