// SPDX-License-Identifier: GPL-3.0-or-later
//! The built-in registry: a static list keyed by a stable unique id, each entry a constructor and
//! display metadata (including the settings its mod reads). Built-in mods only (no scripting, no dynamic
//! libraries). Only enabled mods are resolved, constructed and initialised, in profile order.

use crate::overlay::{Mod, Settings};

/// Builds one instance of a mod (called only when the mod is enabled).
pub type ModConstructor = fn() -> Box<dyn Mod>;

/// One setting a mod reads, with the values the manager screen offers. The setting lives in the
/// profile entry's map (`[id]` section of the profile file, key = [`SettingSpec::key`]); the mod reads it
/// from the map [`Mod::init`] receives. `values[0]` is the value used when the profile has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingSpec {
    pub key: &'static str,
    pub label: &'static str,
    /// The values the screen cycles through (in this order).
    pub values: &'static [&'static str],
    /// The index of the default value in [`Self::values`] (used when the profile has none, or a value it
    /// does not declare).
    pub default: usize,
}

impl SettingSpec {
    /// The value to use for a profile entry's settings map: the map's value when it is one of
    /// [`Self::values`], else the declared default (an unknown value is never guessed).
    pub fn resolve(&self, settings: &Settings) -> &'static str {
        let def = self.values.get(self.default).or_else(|| self.values.first()).copied().unwrap_or("");
        settings.get(self.key).and_then(|v| self.values.iter().copied().find(|c| c == v)).unwrap_or(def)
    }

    /// The value `dir` steps from `current` (cycled, wrapping).
    pub fn cycle(&self, current: &str, dir: i32) -> &'static str {
        let n = self.values.len() as i32;
        if n == 0 {
            return "";
        }
        let i = self.values.iter().position(|&v| v == current).unwrap_or(0) as i32;
        self.values[(i + dir).rem_euclid(n) as usize]
    }
}

/// Display metadata for the manager screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    /// The settings this mod reads (empty when it has none).
    pub settings: &'static [SettingSpec],
}

/// One registry entry.
#[derive(Debug, Clone, Copy)]
pub struct RegistryEntry {
    pub info: ModInfo,
    pub ctor: ModConstructor,
}

/// The registry (an ordered list; order is the manager screen's display order).
#[derive(Debug, Clone, Default)]
pub struct Registry {
    entries: Vec<RegistryEntry>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry { entries: Vec::new() }
    }

    pub fn register(&mut self, info: ModInfo, ctor: ModConstructor) {
        self.entries.push(RegistryEntry { info, ctor });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&RegistryEntry> {
        self.entries.get(index)
    }

    pub fn lookup(&self, id: &str) -> Option<&RegistryEntry> {
        self.entries.iter().find(|e| e.info.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &RegistryEntry> {
        self.entries.iter()
    }
}

/// The minimap's settings: pixels per tile and the panel's size (its presentation, not game data), and
/// the corner it sits in until it is dragged (the dragged place is written as the mod's own `x` / `y`
/// keys, see `crates/mods/src/minimap.rs`). All are the mod's presentation choices.
pub const MINIMAP_SETTINGS: [SettingSpec; 3] = [
    SettingSpec { key: "scale", label: "pixels per tile", values: &["1", "2", "3", "4"], default: 1 },
    SettingSpec { key: "size", label: "panel size", values: &["small", "medium", "large"], default: 1 },
    // Bottom-left by default: the toolbar is at the top of the street view, the clock at the bottom right.
    SettingSpec { key: "corner", label: "panel corner", values: &["bl", "br", "tl", "tr"], default: 0 },
];

/// The unit-info panel's corner.
pub const UNITINFO_SETTINGS: [SettingSpec; 1] =
    [SettingSpec { key: "corner", label: "panel corner", values: &["tr", "br", "tl", "bl"], default: 0 }];

/// The built-in registry. Every mod starts disabled; a profile must opt in.
pub fn builtin() -> Registry {
    let mut r = Registry::new();
    r.register(
        ModInfo {
            id: "minimap",
            label: "Minimap",
            description: "Small tile-and-actor map for Street or City Plan (read-only).",
            settings: &MINIMAP_SETTINGS,
        },
        crate::minimap::Minimap::new_boxed,
    );
    r.register(
        ModInfo {
            id: "unitinfo",
            label: "Unit info",
            description: "Shows carried details for hovered and selected people and vehicles (read-only).",
            settings: &UNITINFO_SETTINGS,
        },
        crate::unitinfo::UnitInfo::new_boxed,
    );
    r.register(
        ModInfo {
            id: "economy",
            label: "Gang overview",
            description: "Shows copied cash, weekly income, territory and FBI suspicion (read-only).",
            settings: &[],
        },
        crate::economy::Economy::new_boxed,
    );
    r.register(
        ModInfo {
            id: "streetzoom",
            label: "Street zoom",
            description: "Street zoom from 0.25x to 3x, with optional smooth fractional scaling.",
            settings: &crate::streetzoom::STREETZOOM_SETTINGS,
        },
        crate::streetzoom::StreetZoom::new_boxed,
    );
    r.register(
        ModInfo {
            id: "eventlog",
            label: "Event log",
            description: "Read-only recent events copied from the game log (off by default).",
            settings: &crate::eventlog::EVENTLOG_SETTINGS,
        },
        crate::eventlog::EventLog::new_boxed,
    );
    r.register(
        ModInfo {
            id: "streetcam",
            label: "Street camera",
            description: "Pan via edge scroll, WASD/arrows, middle drag or wheel (off by default).",
            settings: &crate::streetcam::CAMERA_SETTINGS,
        },
        crate::streetcam::StreetCam::new_boxed,
    );
    r.register(
        ModInfo {
            id: "palette",
            label: "Command palette",
            description: "Ctrl+P (F10 alias): existing commands only, run through the game's own path.",
            settings: &[],
        },
        crate::palette::Palette::new_boxed,
    );
    r.register(
        ModInfo {
            id: "bottomhud",
            label: "Bottom HUD",
            description: "Weekly clock and selected character/business details; follow or open Details.",
            settings: &[],
        },
        crate::bottomhud::BottomHud::new_boxed,
    );
    r.register(
        ModInfo { id: "savebackup", label: "Save backup", description: "Rotating copies of saves replaced in your Saved Games folder.", settings: &crate::savebackup::SETTINGS },
        crate::savebackup::SaveBackup::new_boxed,
    );
    r.register(
        ModInfo { id: "hotkeyhelp", label: "Hotkey help", description: "Ctrl+H overlay for game keys and enabled mods' declared shortcuts.", settings: &[] },
        crate::hotkeyhelp::HotkeyHelp::new_boxed,
    );
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_resolve_and_cycle() {
        let spec = MINIMAP_SETTINGS[0];
        let mut s = Settings::new();
        assert_eq!(spec.resolve(&s), "2", "the declared default is 2 px a tile");
        s.insert("scale".into(), "3".into());
        assert_eq!(spec.resolve(&s), "3");
        s.insert("scale".into(), "99".into());
        assert_eq!(spec.resolve(&s), "2", "an unknown value is not guessed");
        assert_eq!(spec.cycle("1", -1), "4", "wraps backwards");
        assert_eq!(spec.cycle("4", 1), "1", "wraps forwards");
        assert_eq!(spec.cycle("3", 1), "4");
    }

    #[test]
    fn unit_info_and_palette_are_registered_but_absent_from_vanilla() {
        let registry = builtin();
        let vanilla = crate::profile::Profile::vanilla();
        assert!(registry.lookup("unitinfo").is_some());
        assert!(vanilla.entry("unitinfo").is_none());
        assert!(registry.lookup("economy").is_some());
        assert!(vanilla.entry("economy").is_none());
        assert!(registry.lookup("palette").is_some());
        assert!(vanilla.entry("palette").is_none());
        assert!(registry.lookup("savebackup").is_some());
        assert!(vanilla.entry("savebackup").is_none());
        assert!(registry.lookup("hotkeyhelp").is_some());
        assert!(vanilla.entry("hotkeyhelp").is_none());
    }

    #[test]
    fn builtin_ids_and_settings_are_unique() {
        let r = builtin();
        assert_eq!(r.len(), 10);
        for (i, e) in r.iter().enumerate() {
            assert!(r.iter().skip(i + 1).all(|o| o.info.id != e.info.id), "id {} twice", e.info.id);
            assert!(!e.info.settings.is_empty() || matches!(e.info.id, "palette" | "bottomhud" | "economy" | "hotkeyhelp"));
        }
        for e in r.iter() {
            for spec in e.info.settings {
                assert!(!spec.values.is_empty(), "{} has no values", spec.key);
            }
        }
    }
}
