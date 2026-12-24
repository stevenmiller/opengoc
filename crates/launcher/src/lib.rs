// SPDX-License-Identifier: GPL-3.0-or-later
//! OpenGOC Launcher: the mod manager app the owner asked for — pick and order the mods in a window of its
//! own, then start the game with them (or start vanilla).
//!
//! It is a separate program (`launcher.exe`), Windows only, no external crates. It depends on the `mods`
//! crate for the registry and the profile files (the same files the in-game Ctrl+M screen edits) and on
//! `platform` for the PNG writer the headless self-test uses; nothing from the game links into it.
//!
//! - [`state`] — the mods in profile order, the profile list, every edit, and the launch plan (pure,
//!   unit tested);
//! - [`launch`] — the command line, the environment override the game already reads, the `--mods-supported`
//!   probe and `CreateProcess`;
//! - [`settings`] — the launcher's own small settings file (game folder, program, last profile);
//! - [`fixes`] — the bug-fix choice (Use original behavior and the Advanced → Individual fixes page), from the
//!   shared `fix_registry` list;
//! - [`desk`] and [`layout`] — where the desk picture, its sheet of paper and the controls sit (pure, unit tested);
//! - [`canvas`] — smooth shapes and picture scaling (pure, unit tested);
//! - [`skin`] — the look: the desk behind standard Win32 controls, and how those controls are painted;
//! - [`win32`] — the windows themselves and the off-screen self-test frame.
//! - [`entry`] — the entry point both executables share.

pub mod canvas;
pub mod desk;
pub mod entry;
pub mod fixes;
pub mod layout;
pub mod launch;
pub mod safe_mode;
pub mod settings;
pub mod update;
pub mod state;
#[cfg(windows)]
pub mod skin;
#[cfg(windows)]
pub mod win32;

pub use layout::{layout, Layout, Rect, MIN_H, MIN_W, SETTING_ROWS};
pub use fixes::{FixChoice, Selection};
pub use launch::{LaunchMode, LaunchPlan, ModSupport};
pub use safe_mode::SafeModeNotice;
pub use settings::LauncherSettings;
pub use state::{LauncherState, ModRow, SettingKind, SettingRow};
