// SPDX-License-Identifier: GPL-3.0-or-later
//! OpenGOC.exe, the simple vanilla launcher; the code both launcher executables run is in [`launcher::entry`].

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    launcher::entry::main();
}
