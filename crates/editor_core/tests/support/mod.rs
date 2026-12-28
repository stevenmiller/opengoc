// SPDX-License-Identifier: GPL-3.0-or-later
//! Inputs for the editor's checks of every installed city. Scenarios and tutorials
//! are part of the game. The number of played saves varies, including zero.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn state_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let game = formats::GameDir::new(root.to_path_buf());
    for dir in ["Scenarios", "Tutorials", "Multiplayer Scenarios", "Saved Games"] {
        let folder = game.path(dir);
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound && matches!(dir, "Saved Games" | "Multiplayer Scenarios") => continue,
            Err(e) => panic!("{}: {e}", folder.display()),
        };
        let before = files.len();
        for entry in entries {
            let path = entry.unwrap().path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().unwrap_or_default();
            if dir == "Saved Games" {
                if ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("xtx") {
                    continue;
                }
            } else if !ext.eq_ignore_ascii_case("dat") {
                continue;
            }
            files.push(path);
        }
        // Extra saves must not mask a missing set of shipped maps.
        let count = files.len() - before;
        match dir {
            "Scenarios" => assert!(count >= 10, "found {count} scenarios"),
            "Tutorials" => assert!(count >= 4, "found {count} tutorials"),
            _ => {}
        }
    }
    files.sort();
    files
}
