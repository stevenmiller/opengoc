// SPDX-License-Identifier: GPL-3.0-or-later
//! `launcher.exe`: the OpenGOC Launcher (see [`launcher`](crate)).
//!
//!     launcher.exe                       the window
//!     launcher.exe --self-test           build the window headlessly, check the state edits and exit
//!     launcher.exe --self-test --png <path>   also write one frame of that window as a PNG
//!     launcher.exe --self-test --report <path>  and write the report lines to a file
//!     launcher.exe --probe <game.exe>    read that game program's mod-support answer and exit (the
//!                                        program is not started)
//!
//! Nothing here reads or writes the game folder; the profile files and the launcher's own settings live
//! under the user's config folder (`%LOCALAPPDATA%/OpenGOC`), and `OPEN_GOC_MODS_DIR` moves the profiles
//! for a check (the same override the game's mod glue reads).

// A windowed app: no console window behind the launcher when it is double-clicked.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// Writing to stdout must never abort the program: a windowed app started from Explorer has no console.
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let png = arg(&args, "--png").map(PathBuf::from);
    let report = arg(&args, "--report").map(PathBuf::from);
    if let Some(path) = arg(&args, "--probe") {
        let program = PathBuf::from(path);
        let support = launcher::launch::detect_support(&program);
        say(&format!("probe: {}: {}", program.display(), support.message()));
        std::process::exit(if support.is_yes() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--self-test") {
        #[cfg(windows)]
        {
            let outcome = launcher::win32::self_test(png.as_deref());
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
                    say(&format!("self-test: could not write {}: {e}", path.display()));
                }
            }
            std::process::exit(if ok { 0 } else { 2 });
        }
        #[cfg(not(windows))]
        {
            say("self-test: the launcher is a Windows app");
            std::process::exit(2);
        }
    }
    #[cfg(windows)]
    {
        match launcher::win32::run() {
            Ok(()) => {}
            Err(e) => {
                say(&format!("launcher: {e}"));
                std::process::exit(1);
            }
        }
    }
    #[cfg(not(windows))]
    {
        say("OpenGOC Launcher is a Windows app");
        std::process::exit(1);
    }
}
