// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure detection and small file helpers for the launcher's mod safe mode.
//!
//! A marker is armed immediately before a mod-enabled launch. The game panic handler writes the profile
//! name into its generic `crash-*.log`; the launcher recommends vanilla only when a newer report names
//! the same profile. Caught mod panics are not game crashes and do not trigger this path.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MARKER_FILE: &str = ".last-mod-run";
const REPORT_HEADER_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeModeNotice {
    pub profile: String,
    pub crash_log: String,
}

pub fn marker_path(profiles_dir: &Path) -> PathBuf {
    profiles_dir.join(MARKER_FILE)
}

pub fn write_marker(profiles_dir: &Path, profile: &str) -> Result<(), String> {
    if !mods::profile::valid_name(profile) || profile == mods::VANILLA {
        return Err("safe-mode marker requires a named mod profile".into());
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    std::fs::create_dir_all(profiles_dir).map_err(|e| e.to_string())?;
    std::fs::write(
        marker_path(profiles_dir),
        format!("timestamp={timestamp}\nprofile={profile}\n"),
    )
    .map_err(|e| e.to_string())
}

pub fn clear_marker(profiles_dir: &Path) {
    let _ = std::fs::remove_file(marker_path(profiles_dir));
}

pub fn restore_marker(profiles_dir: &Path, previous: Option<&str>) {
    let path = marker_path(profiles_dir);
    match previous {
        Some(contents) => {
            let _ = std::fs::write(path, contents);
        }
        None => clear_marker(profiles_dir),
    }
}

fn parse_marker(text: &str) -> Option<(u128, &str)> {
    let mut timestamp = None;
    let mut profile = None;
    for line in text.lines() {
        let (key, value) = line.split_once('=')?;
        match key {
            "timestamp" if timestamp.is_none() => timestamp = value.parse::<u128>().ok(),
            "profile"
                if profile.is_none()
                    && mods::profile::valid_name(value)
                    && value != mods::VANILLA =>
            {
                profile = Some(value)
            }
            _ => return None,
        }
    }
    Some((timestamp?, profile?))
}

fn crash_timestamp(file_name: &str) -> Option<u128> {
    let rest = file_name.strip_prefix("crash-")?.strip_suffix(".log")?;
    let (timestamp, pid) = rest.split_once('-')?;
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    timestamp.parse().ok()
}

/// Pure predicate over a marker and `(file name, report text)` pairs. Only a later, generic game
/// panic report from the same mod profile counts; mod-boundary panic logs have a different prefix.
pub fn detect(marker_text: Option<&str>, reports: &[(String, String)]) -> Option<SafeModeNotice> {
    let (started, profile) = parse_marker(marker_text?)?;
    reports.iter().find_map(|(file, report)| {
        let at = crash_timestamp(file)?;
        (at >= started
            && report
                .lines()
                .any(|line| line == format!("Mods profile: {profile}")))
        .then(|| SafeModeNotice {
            profile: profile.to_string(),
            crash_log: file.clone(),
        })
    })
}

/// Reads the small marker and bounded generic panic reports from the config sibling directory.
pub fn inspect(profiles_dir: &Path, config_root: &Path) -> Option<SafeModeNotice> {
    let marker = std::fs::read_to_string(marker_path(profiles_dir)).ok()?;
    let crash_dir = config_root.join("crash-logs");
    let mut reports = Vec::new();
    for entry in std::fs::read_dir(crash_dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if crash_timestamp(&name).is_none() {
            continue;
        }
        let Ok(file) = std::fs::File::open(entry.path()) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file
            .take(REPORT_HEADER_BYTES as u64)
            .read_to_end(&mut bytes)
            .is_err()
        {
            continue;
        }
        if let Ok(text) = String::from_utf8(bytes) {
            reports.push((name, text));
        }
    }
    detect(Some(&marker), &reports)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(profile: &str) -> String {
        format!("OpenGOC panic report\nMods profile: {profile}\n")
    }

    #[test]
    fn only_a_new_crash_report_for_the_marked_mod_profile_recommends_vanilla() {
        let marker = "timestamp=100\nprofile=custom\n";
        let reports = vec![
            ("crash-99-7.log".into(), report("custom")),
            ("crash-101-8.log".into(), report("vanilla")),
            ("crash-102-9.log".into(), report("custom")),
            ("mod-custom-103-10.log".into(), report("custom")),
        ];
        assert_eq!(
            detect(Some(marker), &reports),
            Some(SafeModeNotice {
                profile: "custom".into(),
                crash_log: "crash-102-9.log".into(),
            })
        );
        assert!(detect(Some("timestamp=100\nprofile=other\n"), &reports).is_none());
        assert!(detect(Some("timestamp=100\nprofile=vanilla\n"), &reports).is_none());
        assert!(detect(Some("timestamp=nope\nprofile=custom\n"), &reports).is_none());
    }

    #[test]
    fn marker_helpers_stay_in_profiles_directory() {
        let path = marker_path(Path::new("config/mods/profiles"));
        assert_eq!(path, Path::new("config/mods/profiles/.last-mod-run"));
    }
}
