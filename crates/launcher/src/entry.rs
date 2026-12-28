// SPDX-License-Identifier: GPL-3.0-or-later
//! The entry point both launcher executables share (OpenGOC.exe, the simple vanilla launcher, and
//! OpenGOC Mods.exe, the full profile and mod manager): the mode comes from the executable's own name, so the two
//! builds run the same code. `--self-test` checks the selected window headlessly; `--fixes-screens <dir>` captures
//! the launcher and both Advanced pages (`--dpi <n>`: at that DPI, 96 without it); `--probe <path>` reads the
//! selected program's mod-support answer and exits without running it.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LauncherMode {
    Vanilla,
    Mods,
}

fn mode_for_executable(name: &str) -> LauncherMode {
    if name.to_ascii_lowercase().contains("mods") {
        LauncherMode::Mods
    } else {
        LauncherMode::Vanilla
    }
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// Runs the launcher the calling executable's name selects.
pub fn main() {
    let mode = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .map(|n| mode_for_executable(&n))
        .unwrap_or(LauncherMode::Vanilla);
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(windows))]
    let _ = mode;
    #[cfg(windows)]
    let png = arg(&args, "--png").map(PathBuf::from);
    #[cfg(windows)]
    let report = arg(&args, "--report").map(PathBuf::from);
    if let Some(path) = arg(&args, "--probe") {
        let program = PathBuf::from(path);
        let support = crate::launch::detect_support(&program);
        say(&format!(
            "probe: {}: {}",
            program.display(),
            support.message()
        ));
        std::process::exit(if support.is_yes() { 0 } else { 1 });
    }
    if let Some(dir) = arg(&args, "--fixes-screens") {
        // the Individual fixes page in three states, as PNGs (headless, temporary settings)
        #[cfg(windows)]
        {
            let dpi = arg(&args, "--dpi").and_then(|v| v.parse().ok()).filter(|d| (96..=480).contains(d)).unwrap_or(96);
            let (lines, ok) = match crate::win32::fixes_screens(std::path::Path::new(dir), dpi) {
                Ok(lines) => (lines, true),
                Err(text) => (text.lines().map(str::to_string).collect::<Vec<_>>(), false),
            };
            for line in &lines {
                say(line);
            }
            std::process::exit(if ok { 0 } else { 2 });
        }
        #[cfg(not(windows))]
        {
            let _ = dir;
            say("the launcher is a Windows app");
            std::process::exit(2);
        }
    }
    if args.iter().any(|a| a == "--self-test") {
        #[cfg(windows)]
        {
            let outcome = crate::win32::self_test(mode == LauncherMode::Mods, png.as_deref());
            let (lines, ok) = match outcome {
                Ok(lines) => (lines, true),
                Err(text) => (text.lines().map(str::to_string).collect::<Vec<_>>(), false),
            };
            for line in &lines {
                say(line);
            }
            if let Some(path) = &report {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Err(e) = std::fs::write(path, lines.join("\n") + "\n") {
                    say(&format!(
                        "self-test: could not write {}: {e}",
                        path.display()
                    ));
                }
            }
            std::process::exit(if ok { 0 } else { 2 });
        }
        #[cfg(not(windows))]
        {
            say("the launcher is a Windows app");
            std::process::exit(2);
        }
    }
    #[cfg(windows)]
    if let Err(e) = crate::win32::run(mode == LauncherMode::Mods) {
        say(&format!("launcher: {e}"));
        std::process::exit(1);
    }
    // The .app has the picker built into the game. A workspace launch uses the
    // same code by replacing this process with the sibling game binary.
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::process::CommandExt;
        let error = match std::env::current_exe() {
            Ok(exe) => std::process::Command::new(exe.with_file_name("game")).args(&args[1..]).exec(),
            Err(error) => error,
        };
        eprintln!("Cannot start the game next to the launcher: {error}");
        std::process::exit(1);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        say("OpenGOC Launcher is a Windows app");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_name_selects_distinct_launcher_modes() {
        assert_eq!(mode_for_executable("OpenGOC.exe"), LauncherMode::Vanilla);
        assert_eq!(mode_for_executable("OpenGOC Mods.exe"), LauncherMode::Mods);
        assert_eq!(mode_for_executable("opengoc-mods.exe"), LauncherMode::Mods);
    }
}
