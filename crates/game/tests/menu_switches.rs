// SPDX-License-Identifier: GPL-3.0-or-later
//! A game started from the main menu gets the player's switches. The menu runs before they are set, and one early
//! `fixes::global()` there locks them all off. The lock is per process, so this plays the menu in the real program.
#![cfg(not(feature = "mods"))]
use std::{path::Path, process::Command};

/// The first tutorial, picked with the mouse, and its organiser as a picture.
fn play(dir: &Path, name: &str, extra: &[&str]) -> Vec<u8> {
    let out = dir.join(name);
    let run = Command::new(env!("CARGO_BIN_EXE_game"))
        .current_dir(dir)
        .args(["--menu-click", "300,255;80,42;74,450", "--res", "800", "--organiser", "crew", "--mute", "--png"])
        .arg(&out)
        .args(extra)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{errors}");
    assert!(!errors.contains("switches were read before"), "{errors}");
    std::fs::read(&out).unwrap()
}

#[test]
fn a_menu_game_gets_the_players_switches() {
    if formats::test_game_dir().is_none() {
        eprintln!("skip: no local install");
        return;
    }
    let dir = std::env::temp_dir().join(format!("opengoc-menu-switches-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = play(&dir, "plain.png", &[]);
    assert!(plain == play(&dir, "again.png", &[]), "the picture repeats");
    // GU50 is off by default and puts a tab on the organiser.
    assert!(plain != play(&dir, "book.png", &["--fix-bug", "GU50"]), "GU50 had no effect");
    std::fs::remove_dir_all(dir).unwrap();
}
