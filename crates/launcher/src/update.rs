// SPDX-License-Identifier: GPL-3.0-or-later
//! A notification only: one bounded GitHub release query, with no installer or downloaded assets.

const RELEASES: &str = "https://github.com/stevenmiller/opengoc/releases/latest";

/// The fixed public page, never a URL supplied by the response.
pub fn release_page() -> &'static str {
    RELEASES
}

fn version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut result = [0; 3];
    for part in &mut result {
        let s = parts.next()?;
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *part = s.parse().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(result)
}

/// A valid newer numeric release tag from the API response, displayed in canonical form.
pub fn newer_from_response(response: &str, current: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(response).ok()?;
    let tag = json.get("tag_name")?.as_str()?;
    let latest = version(tag)?;
    if latest <= version(current)? {
        return None;
    }
    Some(format!("{}.{}.{}", latest[0], latest[1], latest[2]))
}

/// `fake` is passed only by the self-test; it bypasses the network entirely.
#[cfg(windows)]
pub fn check(enabled: bool, fake: Option<&str>) -> Option<String> {
    if !enabled {
        return None;
    }
    let response = match fake {
        Some(response) => response.to_owned(),
        None => winhttp::fetch()?,
    };
    newer_from_response(&response, env!("CARGO_PKG_VERSION"))
}

#[cfg(windows)]
mod winhttp {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;
    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> Handle;
        fn WinHttpConnect(session: Handle, server: *const u16, port: u16, reserved: u32) -> Handle;
        fn WinHttpOpenRequest(
            connect: Handle,
            verb: *const u16,
            object: *const u16,
            version: *const u16,
            referer: *const u16,
            accept: *const *const u16,
            flags: u32,
        ) -> Handle;
        fn WinHttpSetTimeouts(
            handle: Handle,
            resolve: i32,
            connect: i32,
            send: i32,
            receive: i32,
        ) -> i32;
        fn WinHttpSetOption(handle: Handle, option: u32, value: *mut c_void, len: u32) -> i32;
        fn WinHttpSendRequest(
            request: Handle,
            headers: *const u16,
            headers_len: u32,
            body: *const c_void,
            body_len: u32,
            total_len: u32,
            context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(request: Handle, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            request: Handle,
            info: u32,
            name: *const u16,
            buffer: *mut c_void,
            len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(request: Handle, buffer: *mut c_void, len: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(handle: Handle) -> i32;
    }
    struct Owned(Handle);
    impl Owned {
        fn new(h: Handle) -> Option<Self> {
            (!h.is_null()).then_some(Self(h))
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn fetch() -> Option<String> {
        // No proxy auto-discovery, cookies, authentication, redirects, or response-supplied URLs.
        // All handles are synchronous and owned by this background thread.
        unsafe {
            let agent = wide(&format!("OpenGOC-launcher/{}", env!("CARGO_PKG_VERSION")));
            let session = Owned::new(WinHttpOpen(agent.as_ptr(), 1, null(), null(), 0))?;
            if WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000) == 0 {
                return None;
            }
            let host = wide("api.github.com");
            let connection = Owned::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
            let path = wide("/repos/stevenmiller/opengoc/releases/latest");
            let request = Owned::new(WinHttpOpenRequest(
                connection.0,
                null(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                0x0080_0000,
            ))?;
            let mut disable: u32 = 1 | 2 | 4; // cookies, redirects, automatic authentication
            if WinHttpSetOption(request.0, 63, &mut disable as *mut _ as *mut c_void, 4) == 0 {
                return None;
            }
            if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(request.0, null_mut()) == 0
            {
                return None;
            }
            let mut status = 0u32;
            let mut len = 4u32;
            if WinHttpQueryHeaders(
                request.0,
                19 | 0x2000_0000,
                null(),
                &mut status as *mut _ as *mut c_void,
                &mut len,
                null_mut(),
            ) == 0
                || status != 200
            {
                return None;
            }
            let mut bytes = Vec::new();
            loop {
                let mut chunk = [0u8; 4096];
                let mut n = 0;
                if WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr() as *mut c_void,
                    chunk.len() as u32,
                    &mut n,
                ) == 0
                {
                    return None;
                }
                if n == 0 {
                    break;
                }
                if bytes.len() + n as usize > 1024 * 1024 {
                    return None;
                }
                bytes.extend_from_slice(&chunk[..n as usize]);
            }
            String::from_utf8(bytes).ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_versions_and_leading_v() {
        assert_eq!(
            newer_from_response(r#"{"tag_name":"v0.2.10"}"#, "0.2.9"),
            Some("0.2.10".into())
        );
        assert_eq!(
            newer_from_response(r#"{"tag_name":"0.2.9"}"#, "0.2.10"),
            None
        );
        assert_eq!(
            newer_from_response(r#"{"tag_name":"v0.2.9"}"#, "0.2.9"),
            None
        );
        for tag in ["0.2", "1.2.3-beta", "v1.2.3.4", "1.2.x", " 1.2.3"] {
            assert_eq!(
                newer_from_response(&format!("{{\"tag_name\":\"{tag}\"}}"), "0.2.9"),
                None
            );
        }
        assert_eq!(
            newer_from_response(r#"{"nested":{"tag_name":"v9.0.0"}}"#, "0.2.9"),
            None
        );
        assert_eq!(newer_from_response("not JSON", "0.2.9"), None);
    }
    #[cfg(windows)]
    #[test]
    fn disabled_check_ignores_fake() {
        assert_eq!(check(false, Some(r#"{"tag_name":"999.0.0"}"#)), None);
    }
}
