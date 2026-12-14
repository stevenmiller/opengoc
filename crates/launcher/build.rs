// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../tools/windows_icon.rs"]
mod windows_icon;

fn main() {
    windows_icon::embed("opengoc.ico");
}
