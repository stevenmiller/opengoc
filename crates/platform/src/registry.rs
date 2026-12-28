// SPDX-License-Identifier: GPL-3.0-or-later
//! DWORD and string values under an application-owned `HKEY_CURRENT_USER\<key>` (the game's settings,
//! docs/systems/audio.md "Settings"). OpenGOC reads and writes only its own per-user key; no other application's
//! registry values are accessed unless the user explicitly opts into a one-time import.
//! Linux uses the XDG config directory; macOS shares Application Support with the launcher and saves.

#[cfg(target_os = "macos")]
pub fn application_support() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|home| home.join("Library/Application Support"))
        .unwrap_or_else(std::env::temp_dir)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    type Hkey = *mut c_void;
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const KEY_READ: u32 = 0x2_0019;
    const KEY_WRITE: u32 = 0x2_0006;
    const REG_DWORD: u32 = 4;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Hkey, sub: *const u16, opts: u32, sam: u32, out: *mut Hkey) -> i32;
        fn RegCreateKeyExW(key: Hkey, sub: *const u16, res: u32, class: *const u16, opts: u32, sam: u32, sec: *const c_void, out: *mut Hkey, disp: *mut u32) -> i32;
        fn RegQueryValueExW(key: Hkey, name: *const u16, res: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegSetValueExW(key: Hkey, name: *const u16, res: u32, ty: u32, data: *const u8, len: u32) -> i32;
        fn RegCloseKey(key: Hkey) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn read_dword(key: &str, name: &str) -> Option<u32> {
        let (k, n) = (wide(key), wide(name));
        // SAFETY: NUL-terminated strings, out-pointers to locals; the key is closed before returning.
        unsafe {
            let mut h: Hkey = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER as Hkey, k.as_ptr(), 0, KEY_READ, &mut h) != 0 {
                return None;
            }
            let (mut ty, mut v, mut len) = (0u32, 0u32, 4u32);
            let r = RegQueryValueExW(h, n.as_ptr(), std::ptr::null_mut(), &mut ty, &mut v as *mut u32 as *mut u8, &mut len);
            RegCloseKey(h);
            (r == 0 && ty == REG_DWORD && len == 4).then_some(v)
        }
    }

    pub fn read_string(key: &str, name: &str, max: usize) -> Option<String> {
        let (k, n) = (wide(key), wide(name));
        // SAFETY: NUL-terminated strings, a buffer of `max` UTF-16 units and its byte length; the key is closed.
        unsafe {
            let mut h: Hkey = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER as Hkey, k.as_ptr(), 0, KEY_READ, &mut h) != 0 {
                return None;
            }
            let mut buf = vec![0u16; max.max(1)];
            let (mut ty, mut len) = (0u32, (buf.len() * 2) as u32);
            let r = RegQueryValueExW(h, n.as_ptr(), std::ptr::null_mut(), &mut ty, buf.as_mut_ptr() as *mut u8, &mut len);
            RegCloseKey(h);
            if r != 0 || ty != REG_SZ {
                return None;
            }
            let units = &buf[..(len as usize / 2).min(buf.len())];
            let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
            Some(String::from_utf16_lossy(&units[..end]))
        }
    }

    pub fn write_strings(key: &str, values: &[(&str, &str)]) -> bool {
        let k = wide(key);
        // SAFETY: as in `write_dwords`; each value is a NUL-terminated UTF-16 string with its byte length.
        unsafe {
            let mut h: Hkey = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER as Hkey, k.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut h, std::ptr::null_mut()) != 0 {
                return false;
            }
            let mut ok = true;
            for (name, v) in values {
                let (n, d) = (wide(name), wide(v));
                ok &= RegSetValueExW(h, n.as_ptr(), 0, REG_SZ, d.as_ptr() as *const u8, (d.len() * 2) as u32) == 0;
            }
            RegCloseKey(h);
            ok
        }
    }

    pub fn write_dwords(key: &str, values: &[(&str, u32)]) -> bool {
        let k = wide(key);
        // SAFETY: as above; the key is created (or opened) for writing and closed after the values.
        unsafe {
            let mut h: Hkey = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER as Hkey, k.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut h, std::ptr::null_mut()) != 0 {
                return false;
            }
            let mut ok = true;
            for (name, v) in values {
                let n = wide(name);
                ok &= RegSetValueExW(h, n.as_ptr(), 0, REG_DWORD, v as *const u32 as *const u8, 4) == 0;
            }
            RegCloseKey(h);
            ok
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    #[cfg(target_os = "macos")]
    fn config_root() -> Option<PathBuf> {
        Some(super::application_support().join("OpenGOC"))
    }

    #[cfg(not(target_os = "macos"))]
    fn config_root() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|root| root.join("opengoc"))
    }

    fn value_path(root: &Path, key: &str, name: &str) -> PathBuf {
        let mut path = root.to_path_buf();
        for part in key.split(['\\', '/']).filter(|part| !part.is_empty()) { path.push(part); }
        path.push(name);
        path
    }

    fn read(root: &Path, key: &str, name: &str) -> Option<Vec<u8>> {
        std::fs::read(value_path(root, key, name)).ok()
    }

    fn write(root: &Path, key: &str, name: &str, value: &[u8]) -> bool {
        let path = value_path(root, key, name);
        let Some(parent) = path.parent() else { return false };
        std::fs::create_dir_all(parent).is_ok() && std::fs::write(path, value).is_ok()
    }

    pub fn read_dword(key: &str, name: &str) -> Option<u32> {
        let root = config_root()?;
        std::str::from_utf8(&read(&root, key, name)?).ok()?.parse().ok()
    }

    pub fn write_dwords(key: &str, values: &[(&str, u32)]) -> bool {
        let Some(root) = config_root() else { return false };
        values.iter().fold(true, |ok, (name, value)| write(&root, key, name, value.to_string().as_bytes()) && ok)
    }

    pub fn read_string(key: &str, name: &str, max: usize) -> Option<String> {
        let root = config_root()?;
        let bytes = read(&root, key, name)?;
        Some(String::from_utf8_lossy(&bytes[..bytes.len().min(max.saturating_sub(1))]).into_owned())
    }

    pub fn write_strings(key: &str, values: &[(&str, &str)]) -> bool {
        let Some(root) = config_root() else { return false };
        values.iter().fold(true, |ok, (name, value)| write(&root, key, name, value.as_bytes()) && ok)
    }

    #[cfg(test)]
    pub(super) fn test_round_trip(root: &Path) {
        assert!(write(root, r"SOFTWARE\OpenGOC", "NUMBER", b"42"));
        assert_eq!(read(&root, r"SOFTWARE\OpenGOC", "NUMBER").unwrap(), b"42");
        assert!(write(root, r"SOFTWARE\OpenGOC", "TEXT", b"portable"));
        assert_eq!(read(&root, r"SOFTWARE\OpenGOC", "TEXT").unwrap(), b"portable");
    }
}

/// The DWORD `name` under `HKEY_CURRENT_USER\key` (None: no key, no value or not a DWORD).
pub fn read_dword(key: &str, name: &str) -> Option<u32> {
    imp::read_dword(key, name)
}

/// Writes the DWORDs under `HKEY_CURRENT_USER\key`, creating the key; false if any write failed.
pub fn write_dwords(key: &str, values: &[(&str, u32)]) -> bool {
    imp::write_dwords(key, values)
}

/// The string (`REG_SZ`) `name` under `HKEY_CURRENT_USER\key`, at most `max` - 1 characters (the original reads
/// its names with 0x69EAA0 into 14-byte buffers); None: no key, no value or not a string.
pub fn read_string(key: &str, name: &str, max: usize) -> Option<String> {
    imp::read_string(key, name, max)
}

/// Writes the strings (`REG_SZ`, as 0x69E8E0) under `HKEY_CURRENT_USER\key`, creating the key; false if any failed.
pub fn write_strings(key: &str, values: &[(&str, &str)]) -> bool {
    imp::write_strings(key, values)
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(not(windows))]
    fn non_windows_values_round_trip_in_a_private_config_folder() {
        let root = std::env::temp_dir().join(format!("opengoc-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        super::imp::test_round_trip(&root);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Writes and reads back a value under `HKEY_CURRENT_USER\SOFTWARE\gangsters-rs-test` (left behind: remove it
    /// with `reg delete HKCU\SOFTWARE\gangsters-rs-test /f`). `cargo test -p platform -- --ignored`
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn round_trip() {
        let key = "SOFTWARE\\gangsters-rs-test";
        assert!(super::write_dwords(key, &[("A", 200), ("B", 0xDEAD_BEEF)]));
        assert_eq!(super::read_dword(key, "A"), Some(200));
        assert_eq!(super::read_dword(key, "B"), Some(0xDEAD_BEEF));
        assert_eq!(super::read_dword(key, "missing"), None);
        assert!(super::write_strings(key, &[("S", "Sample")]));
        assert_eq!(super::read_string(key, "S", 14).as_deref(), Some("Sample"));
        assert_eq!(super::read_string(key, "A", 14), None, "a DWORD is not a string");
        assert_eq!(super::read_dword("SOFTWARE\\gangsters-rs-no-such-key", "A"), None);
    }
}
