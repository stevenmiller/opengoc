// SPDX-License-Identifier: GPL-3.0-or-later
//! OpenGOC Mods.exe, the full profile and mod manager; the code both launcher executables run is in
//! [`launcher::entry`] (the executable's own name selects the mode).

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    launcher::entry::main();
}
