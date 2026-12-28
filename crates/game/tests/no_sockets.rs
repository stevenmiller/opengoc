// SPDX-License-Identifier: GPL-3.0-or-later
//! Single-player opens no socket. Network code lives only in the multiplayer files below, and those
//! open a socket only after the player presses Host, Join or Find LAN games (or in the
//! loopback-only `--lan-check` test mode). The encryption (multiplayer/secure.rs) has no sockets of its own.
//! A new use of `std::net` elsewhere fails here.
use std::path::Path;

const ALLOWED: &[&str] = &[
    "game/src/mainmenu/lan.rs",
    "game/src/multiplayer/transport.rs",
    "game/src/multiplayer/headless.rs",
    // Smoke now uses Gate and Dial instead of opening its own sockets. Only the test-only
    // delay proxy (`#[cfg(test)] mod netem` and `#[path]` in tests/lan.rs) needs loopback.
    "game/src/multiplayer/netem.rs",
];
const MARKERS: &[&str] = &[
    "std::net",
    "TcpListener",
    "TcpStream",
    "UdpSocket",
    "socket2",
    "tokio::net",
    "mio::net",
];

fn walk(dir: &Path, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            walk(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if MARKERS.iter().any(|m| text.contains(m)) {
                found.push(path.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

#[test]
fn only_the_lan_files_use_sockets() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = vec![];
    for entry in std::fs::read_dir(&crates).unwrap().flatten() {
        walk(&entry.path().join("src"), &mut found);
    }
    let unexpected: Vec<_> = found
        .iter()
        .filter(|f| !ALLOWED.iter().any(|a| f.ends_with(a)))
        .collect();
    assert!(
        unexpected.is_empty(),
        "socket code outside the LAN files: {unexpected:?}"
    );
    // The scan must have seen the LAN files, or it is not looking in the right place.
    assert!(
        ALLOWED.iter().all(|a| found.iter().any(|f| f.ends_with(a))),
        "{found:?}"
    );
}
