// SPDX-License-Identifier: GPL-3.0-or-later
//! The Finder launcher lives in the game binary. Keep one process and bundle identity
//! for AppKit, and let the usual install selector inspect the copied Windows files.
use formats::GameDir;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn data_dir() -> PathBuf {
    platform::registry::application_support().join("OpenGOC")
}

pub fn alert(message: &str) {
    // Arguments are data, never interpolated into the script.
    let _ = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv\ndisplay alert \"OpenGOC\" message (item 1 of argv)\nend run",
            message,
        ])
        .status();
}

pub fn interactive(args: &[String]) -> bool {
    crate::diagnostics::show_missing_install_dialog(args)
        && !args
            .iter()
            .any(|s| matches!(s.as_str(), "--game-dir" | "--game-exe" | "--plans-out"))
        && std::env::var_os("OPENGOC_GAME_DIR").is_none()
        && std::env::var_os("OPENGOC_GAME_EXE").is_none()
}

fn remembered(file: &Path) -> Option<GameDir> {
    let folder = std::fs::read_to_string(file).ok()?;
    if !Path::new(&folder).is_absolute() {
        return None;
    }
    GameDir::locate(&["--game-dir".into(), folder]).ok()
}

pub fn select() -> Result<Option<GameDir>, String> {
    if let Some(g) = remembered(&data_dir().join("game-dir")) {
        return Ok(Some(g));
    }
    let output = Command::new("/usr/bin/osascript").args(["-e", r#"
        try
            activate
            return POSIX path of (choose folder with prompt "OpenGOC: choose the copied Windows game folder containing the original executable and data")
        on error number -128
            return ""
        end try"#]).output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Could not open the folder chooser.".into());
    }
    let folder = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let folder = folder.trim_end_matches(['\r', '\n']);
    if folder.is_empty() {
        return Ok(None);
    }
    GameDir::locate(&["--game-dir".into(), folder.into()]).map(Some).map_err(|_| {
        "Could not identify the original executable. Choose the complete copied game folder. For multiple copies use --game-exe in Terminal.".into()
    })
}

pub fn remember(folder: &Path) {
    let dir = data_dir();
    let file = dir.join("game-dir");
    if std::fs::read(&file).as_deref().ok() == Some(folder.as_os_str().as_encoded_bytes()) {
        return;
    }
    if let Err(e) =
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(file, folder.as_os_str().as_encoded_bytes()))
    {
        alert(&format!("Could not remember the game folder: {e}"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stale_or_relative_selection_is_not_reused() {
        let file = std::env::temp_dir().join(format!("opengoc-choice-{}", std::process::id()));
        std::fs::write(&file, "relative").unwrap();
        assert!(super::remembered(&file).is_none());
        std::fs::write(&file, "/nonexistent/opengoc-missing").unwrap();
        assert!(super::remembered(&file).is_none());
        std::fs::remove_file(file).unwrap();
    }
}
