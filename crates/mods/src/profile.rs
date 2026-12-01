// SPDX-License-Identifier: GPL-3.0-or-later
//! Profiles: named, ordered lists of mod ids with enabled flags and a settings map per id. The default
//! profile is [`VANILLA`] (empty, no settings). Missing or invalid configuration falls back to
//! [`VANILLA`], never to anything enabled. Files are ordinary user configuration, written by hand in a
//! small ini/toml-like format (no external crates). The reader/writer take a base directory so tests
//! never touch the user's real config.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::overlay::Settings;
use crate::registry::Registry;

/// The default profile name.
pub const VANILLA: &str = "vanilla";
/// The working profile a mod is enabled into from `vanilla` (the vanilla baseline is never mutated).
pub const CUSTOM: &str = "custom";
pub const MAX_PROFILE_BYTES: usize = 64 * 1024;
const MAX_PROFILE_LINES: usize = 2048;
const MAX_ENTRIES: usize = 64;
const MAX_PROFILES: usize = 64;
const MAX_SETTINGS_PER_ENTRY: usize = 32;
const MAX_SETTING_VALUE_BYTES: usize = 256;
const MAX_SAVED_POSITION: i32 = 32_768;

/// One entry of a profile: a mod id, its enabled flag and its settings map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEntry {
    pub id: String,
    pub enabled: bool,
    pub settings: Settings,
}

/// A named profile: an ordered list of [`ModEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub entries: Vec<ModEntry>,
}

impl Profile {
    pub fn vanilla() -> Profile {
        Profile { name: VANILLA.to_string(), entries: Vec::new() }
    }

    /// A copy of this profile under another name (used to make `custom` out of `vanilla`).
    pub fn renamed(&self, name: &str) -> Profile {
        Profile { name: name.to_string(), entries: self.entries.clone() }
    }

    pub fn entry(&self, id: &str) -> Option<&ModEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Sets `id`'s enabled flag in place; appends a new entry at the end when it is absent.
    /// Call `renamed` before editing [`VANILLA`]; managers reject a non-empty vanilla profile.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.enabled = enabled;
        } else {
            self.entries.push(ModEntry { id: id.to_string(), enabled, settings: Settings::new() });
        }
    }

    /// A mutable settings map for `id`, adding the entry when it is absent.
    pub fn settings_mut(&mut self, id: &str) -> &mut Settings {
        if !self.entries.iter().any(|e| e.id == id) {
            self.set_enabled(id, false);
        }
        &mut self.entries.iter_mut().find(|e| e.id == id).unwrap().settings
    }

    /// Moves `id`'s entry `delta` places in the profile order (clamped to the ends). Returns whether the
    /// order changed; the activation order is the profile order, so this is the only reordering path.
    pub fn move_entry(&mut self, id: &str, delta: i32) -> bool {
        let Some(i) = self.entries.iter().position(|e| e.id == id) else { return false };
        let j = (i as i32 + delta).clamp(0, self.entries.len() as i32 - 1) as usize;
        if i == j {
            return false;
        }
        let e = self.entries.remove(i);
        self.entries.insert(j, e);
        true
    }

    /// Sets one setting for `id` (adding the entry, disabled, when it is absent).
    pub fn set_setting(&mut self, id: &str, key: &str, value: &str) {
        self.settings_mut(id).insert(key.to_string(), value.to_string());
    }
}

/// The user's config directory:
/// `%LOCALAPPDATA%/OpenGOC` on Windows, `$XDG_CONFIG_HOME/opengoc` (else `$HOME/.config/opengoc`)
/// elsewhere.
pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(appdata) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(appdata).join("OpenGOC");
        }
    } else if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("opengoc");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("opengoc")
}

/// `<config_dir>/mods/profiles`.
pub fn profiles_dir() -> PathBuf {
    config_dir().join("mods").join("profiles")
}

/// A profile file name (`<name>.toml`).
pub fn file_name(name: &str) -> String {
    format!("{name}.toml")
}

/// Whether `name` is a safe profile file stem (letters, digits, `-`, `_`; no path part). A screen-typed or
/// generated name outside this set is refused, so no profile operation can write outside the directory.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The profile names that have a file in `dir`, sorted, with [`VANILLA`] first (the baseline always exists
/// even when its file does not). An unreadable directory lists [`VANILLA`] alone.
pub fn list(dir: &Path) -> Vec<String> {
    let mut out = vec![VANILLA.to_string()];
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut names: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let stem = name.strip_suffix(".toml")?.to_string();
                (valid_name(&stem) && stem != VANILLA).then_some(stem)
            })
            .collect();
        names.sort();
        names.truncate(MAX_PROFILES);
        out.extend(names);
    }
    out
}

/// Loads profile `name` from `dir`. Invalid names, oversized files, unreadable text and malformed content all
/// return `None`; callers use the empty vanilla baseline rather than partially applying a damaged file.
pub fn load(dir: &Path, name: &str) -> Option<Profile> {
    if name == VANILLA {
        return Some(Profile::vanilla());
    }
    if !valid_name(name) {
        return None;
    }
    let file = std::fs::File::open(dir.join(file_name(name))).ok()?;
    let mut bytes = Vec::new();
    file.take((MAX_PROFILE_BYTES + 1) as u64).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_PROFILE_BYTES {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    parse(&text, name)
}

/// Saves `profile` to `dir` (`<name>.toml`). `Ok(())` only if the directory could be created and the
/// file written.
pub fn save(dir: &Path, profile: &Profile) -> Result<(), String> {
    if profile.name == VANILLA {
        return Err("the vanilla baseline is never written".into());
    }
    if !valid_name(&profile.name) {
        return Err("not a profile name".into());
    }
    let rendered = render(profile);
    if rendered.len() > MAX_PROFILE_BYTES {
        return Err("profile is too large".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(file_name(&profile.name)), rendered).map_err(|e| e.to_string())
}

/// Parses the hand-written format (see `render`). `None` on any structural error.
pub fn parse(text: &str, expected_name: &str) -> Option<Profile> {
    if text.len() > MAX_PROFILE_BYTES || !valid_name(expected_name) {
        return None;
    }
    let mut lines = text.lines().enumerate();
    let mut count = 0usize;
    let (_, header) = lines.find(|(_, l)| !l.trim().is_empty())?;
    count += 1;
    let name = header.trim().strip_prefix("# mods profile \"")?.strip_suffix('\"')?.to_string();
    if !valid_name(&name) || name != expected_name {
        return None;
    }

    let mut profile = Profile { name, entries: Vec::new() };
    let mut cur: Option<usize> = None;
    let mut enabled_seen = Vec::new();
    let mut seen_keys: BTreeSet<(usize, String)> = BTreeSet::new();
    for (_, raw) in lines {
        count += 1;
        if count > MAX_PROFILE_LINES || raw.len() > MAX_SETTING_VALUE_BYTES + 80 {
            return None;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let id = rest.strip_suffix(']')?.trim();
            if !valid_name(id) || profile.entries.len() >= MAX_ENTRIES || profile.entries.iter().any(|e| e.id == id) {
                return None;
            }
            profile.entries.push(ModEntry { id: id.to_string(), enabled: false, settings: Settings::new() });
            enabled_seen.push(false);
            cur = Some(profile.entries.len() - 1);
            continue;
        }
        let (key, raw_value) = line.split_once('=')?;
        let key = key.trim();
        let value = raw_value.trim();
        let index = cur?;
        if !valid_key(key) || value.is_empty() || value.len() > MAX_SETTING_VALUE_BYTES
            || value.chars().any(char::is_control) || value.contains(['\"', '\''])
            || !seen_keys.insert((index, key.to_string()))
        {
            return None;
        }
        let entry = profile.entries.get_mut(index)?;
        if key == "enabled" {
            entry.enabled = match value {
                "true" => true,
                "false" => false,
                _ => return None,
            };
            enabled_seen[index] = true;
        } else {
            if entry.settings.len() >= MAX_SETTINGS_PER_ENTRY {
                return None;
            }
            entry.settings.insert(key.to_string(), value.to_string());
        }
    }
    if enabled_seen.iter().any(|seen| !seen) || (profile.name == VANILLA && !profile.entries.is_empty()) {
        return None;
    }
    Some(profile)
}

/// Validate ids against the current static registry and replace malformed/unknown settings with the
/// mod's declared defaults. Unknown or duplicated ids invalidate the whole profile; an invalid optional
/// setting is dropped so its existing `SettingSpec` default is used.
pub fn validate_for_registry(mut profile: Profile, registry: &Registry) -> Option<Profile> {
    if !valid_name(&profile.name) || profile.entries.len() > MAX_ENTRIES
        || (profile.name == VANILLA && !profile.entries.is_empty())
    {
        return None;
    }
    let mut ids = BTreeSet::new();
    for entry in &mut profile.entries {
        if !valid_name(&entry.id) || !ids.insert(entry.id.clone()) {
            return None;
        }
        let info = &registry.lookup(&entry.id)?.info;
        if entry.settings.len() > MAX_SETTINGS_PER_ENTRY {
            return None;
        }
        entry.settings.retain(|key, value| {
            if let Some(spec) = info.settings.iter().find(|s| s.key == key) {
                return spec.values.contains(&value.as_str());
            }
            match (entry.id.as_str(), key.as_str()) {
                ("minimap", "x" | "y") => value
                    .parse::<i32>()
                    .is_ok_and(|v| (0..=MAX_SAVED_POSITION).contains(&v)),
                ("streetzoom", "zoom") => value.parse::<i32>().is_ok_and(|v| (1..=12).contains(&v)),
                _ => false,
            }
        });
    }
    Some(profile)
}

/// Validates an exported profile against this build and assigns it a fresh local name.
///
/// The input is data only: unknown mod ids are returned for a user-facing notice and removed before
/// validation. No mod is constructed or run while importing.
pub fn import_text(text: &str, registry: &Registry, name: &str) -> Result<(Profile, Vec<String>), String> {
    if !valid_name(name) || name == VANILLA {
        return Err("choose a valid new profile name".into());
    }
    let header = text.lines().find(|line| !line.trim().is_empty()).ok_or("profile file is empty")?.trim();
    let source_name = header.strip_prefix("# mods profile ").and_then(|s| s.strip_prefix('\"'))
        .and_then(|s| s.strip_suffix('\"')).ok_or("profile header is invalid")?;
    if !valid_name(source_name) {
        return Err("profile header has an invalid name".into());
    }
    let mut profile = parse(text, source_name).ok_or("profile file is malformed")?;
    profile.name = name.to_string();
    let ignored: Vec<String> = profile.entries.iter()
        .filter(|entry| registry.lookup(&entry.id).is_none())
        .map(|entry| entry.id.clone())
        .collect();
    profile.entries.retain(|entry| registry.lookup(&entry.id).is_some());
    let profile = validate_for_registry(profile, registry).ok_or("profile contains invalid mod data")?;
    Ok((profile, ignored))
}

/// Renders a profile in the hand-written format.
pub fn render(profile: &Profile) -> String {
    let mut out = String::new();
    out.push_str(&format!("# mods profile \"{}\"\n", profile.name));
    for e in &profile.entries {
        out.push_str(&format!("\n[{}]\n", e.id));
        out.push_str(&format!("enabled = {}\n", e.enabled));
        for (k, v) in &e.settings {
            out.push_str(&format!("{k} = {v}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_profile() {
        let mut p = Profile::vanilla().renamed("custom");
        p.set_enabled("minimap", true);
        p.settings_mut("minimap").insert("scale".to_string(), "3".to_string());
        let text = render(&p);
        let q = parse(&text, "custom").unwrap();
        assert_eq!(q.name, "custom");
        assert_eq!(q.entries.len(), 1);
        assert_eq!(q.entries[0].id, "minimap");
        assert!(q.entries[0].enabled);
        assert_eq!(q.entries[0].settings.get("scale"), Some(&"3".to_string()));
    }

    #[test]
    fn malformed_profile_table_falls_back_without_panicking() {
        let huge = format!("# mods profile \"bad\"\n[minimap]\nenabled = true\nscale = {}\n", "9".repeat(MAX_SETTING_VALUE_BYTES + 1));
        let cases = [
            ("garbage", "not a profile"),
            ("header mismatch", "# mods profile \"other\"\n[minimap]\nenabled = true\n"),
            ("wrong enabled type", "# mods profile \"bad\"\n[minimap]\nenabled = yes\n"),
            ("missing enabled", "# mods profile \"bad\"\n[minimap]\nscale = 3\n"),
            ("duplicate id", "# mods profile \"bad\"\n[minimap]\nenabled = true\n[minimap]\nenabled = false\n"),
            ("duplicate key", "# mods profile \"bad\"\n[minimap]\nenabled = true\nscale = 2\nscale = 3\n"),
            ("oversized value", huge.as_str()),
        ];
        for (label, text) in cases {
            let loaded = parse(text, "bad").unwrap_or_else(Profile::vanilla);
            assert_eq!(loaded, Profile::vanilla(), "{label}");
        }
        assert!(load(Path::new("."), "../escape").is_none(), "unsafe names never reach the filesystem");
        assert!(parse("# mods profile \"vanilla\"\n[minimap]\nenabled = true\n", VANILLA).is_none());
        let dir = std::env::temp_dir().join(format!("opengoc-vanilla-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vanilla.toml"), "# mods profile \"vanilla\"\n[minimap]\nenabled = true\n").unwrap();
        assert_eq!(load(&dir, VANILLA), Some(Profile::vanilla()), "a file can never redefine vanilla");
        let _ = std::fs::remove_dir_all(&dir);
        let dir = std::env::temp_dir().join(format!("opengoc-profile-bound-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("huge.toml"), vec![b'x'; MAX_PROFILE_BYTES + 1]).unwrap();
        assert!(load(&dir, "huge").is_none(), "oversized profile files are rejected before parsing");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn registry_validation_rejects_unknown_or_duplicate_ids_and_drops_bad_settings() {
        let registry = crate::default_registry();
        for (label, p) in [
            ("enabled vanilla file", { let mut p = Profile::vanilla(); p.set_enabled("minimap", true); p }),
            ("unknown id", { let mut p = Profile::vanilla().renamed("bad"); p.set_enabled("ghost", true); p }),
            ("duplicate id", { let mut p = Profile::vanilla().renamed("bad"); p.set_enabled("minimap", true); p.entries.push(p.entries[0].clone()); p }),
        ] {
            assert!(validate_for_registry(p, &registry).is_none(), "{label}");
        }
        let mut p = Profile::vanilla().renamed("settings-test");
        p.set_enabled("minimap", true);
        p.set_setting("minimap", "scale", "999999999999999999999999");
        p.set_setting("minimap", "x", "2147483647");
        p.set_setting("minimap", "unknown", "1");
        let p = validate_for_registry(p, &registry).unwrap();
        assert!(p.entry("minimap").unwrap().settings.is_empty(), "bad/unknown settings resolve to defaults");
    }

    #[test]
    fn import_ignores_unknown_ids_and_only_returns_validated_data() {
        let registry = crate::default_registry();
        let text = "# mods profile \"friend\"\n[minimap]\nenabled = true\nscale = 99\n[not-installed]\nenabled = true\n";
        let (profile, ignored) = import_text(text, &registry, "shared").unwrap();
        assert_eq!(profile.name, "shared");
        assert_eq!(profile.entries.len(), 1);
        assert_eq!(profile.entries[0].id, "minimap");
        assert_eq!(profile.entries[0].settings.get("scale"), None, "invalid values fall back to the declared default");
        assert_eq!(ignored, vec!["not-installed"]);

        assert!(import_text(text, &registry, "../escape").is_err());
        assert!(import_text("not toml", &registry, "shared").is_err());
    }

    #[test]
    fn vanilla_profile_renders_empty() {
        assert_eq!(render(&Profile::vanilla()), "# mods profile \"vanilla\"\n");
    }

    #[test]
    fn list_names_has_vanilla_first_and_refuses_odd_names() {
        let dir = std::env::temp_dir().join(format!("opengoc-mods-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("custom.toml"), "# mods profile \"custom\"\n").unwrap();
        std::fs::write(dir.join("b.toml"), "# mods profile \"b\"\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::write(dir.join("vanilla.toml"), "# mods profile \"vanilla\"\n").unwrap();
        std::fs::write(dir.join("odd name.toml"), "# mods profile \"odd name\"\n").unwrap();
        assert_eq!(list(&dir), vec!["vanilla".to_string(), "b".to_string(), "custom".to_string()]);
        assert!(valid_name("custom2"));
        assert!(!valid_name("../escape"));
        assert!(!valid_name(""));
        assert!(!valid_name("odd name"));
        assert_eq!(list(&dir.join("missing")), vec![VANILLA.to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
