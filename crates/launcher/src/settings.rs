// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's own small settings file: the selected game executable and explicit game program, the last profile and
//! whether to close the launcher once the game has started. Plain `key = value` lines (no external
//! crates), written next to the profiles under the user's config folder — never into the selected game install and
//! never into a save.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use mods::profile::valid_name;

/// The first line of the file (a file without it is still read: this is the launcher's own file, not a
/// game file, so a missing header is not a reason to throw the user's choices away).
pub const HEADER: &str = "# OpenGOC Launcher settings";
/// The file's name (under `<config>/launcher/`).
pub const FILE_NAME: &str = "settings.ini";
const MAX_SETTINGS_BYTES: usize = 16 * 1024;
const MAX_SETTINGS_LINES: usize = 64;
const MAX_PATH_VALUE_BYTES: usize = 4096;

/// The launcher's choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherSettings {
    /// The player's selected executable; the game reads its adjacent data from this file's parent folder.
    pub game_exe: String,
    /// An explicit game program; empty: `game.exe` next to the launcher, then `mods/game.exe`.
    pub game_program: String,
    /// An empty value keeps the game's platform default. The selected directory itself holds the files.
    pub save_dir: String,
    /// The profile the launcher opens on (and the one "Play (with these mods)" uses).
    pub profile: String,
    /// Close the launcher once the game has started.
    pub close_after_start: bool,
    /// Query the public release API once at launcher startup.
    pub check_updates: bool,
    /// Pass `--original-bugs` instead of the game's default corrected behavior (the **Use original behavior** box).
    pub original_bugs: bool,
    /// The Individual fixes page: recommended fixes turned off (passed as `--keep-bug`), registry ids.
    pub fixes_off: Vec<String>,
    /// The Individual fixes page: experimental fixes turned on (passed as `--fix-bug`), registry ids.
    pub fixes_on: Vec<String>,
    /// The game's view size: empty (the game's own frame), or a `WxH` the launcher passes as `--view-size`
    /// (a larger street view with the UI at 1:1, docs/design/hires-street.md).
    pub view_size: String,
    /// The hi-res view's UI scale: empty (Auto, the default: the game's fractional scale, BUGS.md GU32), `1`
    /// (`--ui-scale 1`) or `2` (`--ui-scale 2`); only meaningful with a
    /// `--view-size`; the toolbar, windows and organiser drawn twice as large).
    pub ui_scale: String,
    /// The Extras page's **Mouse wheel zoom** (on by default): the wheel zooms between the street view, the Rooftop
    /// view and the City Plan. A setting, not a bug fix; off is passed as `--no-wheel-zoom`.
    pub wheel_zoom: bool,
    /// **Sharp text** (off by default): text drawn at the window's own resolution. The game keeps it too (its Game
    /// Options page has the same switch), so the game's stored value wins at start ([`LauncherSettings::sync_sharp_text`]).
    pub sharp_text: bool,
    /// Last new-game selections from the game's Game Rules page (codes 0/1/2; 0 = Standard).
    pub detectives: u8,
    pub ai_expansion: u8,
    pub witnesses: u8,
    pub top_hoods: u8,
    pub businessmen: u8,
    pub skill_labels: bool,
    pub rival_raids: bool,
    /// Old opt-ins also serve as defaults for saves predating the two Game Rules.
    pub legacy_rules: Vec<String>,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        LauncherSettings {
            game_exe: String::new(),
            game_program: String::new(),
            save_dir: String::new(),
            profile: mods::VANILLA.to_string(),
            close_after_start: true,
            check_updates: true,
            original_bugs: false,
            fixes_off: Vec::new(),
            fixes_on: Vec::new(),
            view_size: String::new(),
            ui_scale: String::new(),
            wheel_zoom: true,
            sharp_text: false,
            detectives: 0,
            ai_expansion: 0,
            witnesses: 0,
            top_hoods: 0,
            businessmen: 0,
            skill_labels: false,
            rival_raids: false,
            legacy_rules: Vec::new(),
        }
    }
}

/// `<config base>/launcher/settings.ini` (production: `%LOCALAPPDATA%/OpenGOC/launcher/settings.ini`).
pub fn settings_path(config_base: &Path) -> PathBuf {
    config_base.join("launcher").join(FILE_NAME)
}

/// The production settings path, from the mods crate's config directory (the same root as the profiles).
pub fn default_path() -> PathBuf {
    settings_path(&mods::config_dir())
}

fn clean(value: &str) -> String {
    value.trim().trim_matches('\r').to_string()
}

impl LauncherSettings {
    /// Reads the file's text; unknown keys are ignored. Malformed known entries, duplicates or unsafe values
    /// reject the entire file to defaults so startup choices are never partially applied.
    pub fn parse(text: &str) -> LauncherSettings {
        if text.len() > MAX_SETTINGS_BYTES {
            return LauncherSettings::default();
        }
        let mut s = LauncherSettings::default();
        let mut seen = BTreeSet::new();
        for (line_no, raw) in text.lines().enumerate() {
            if line_no >= MAX_SETTINGS_LINES {
                return LauncherSettings::default();
            }
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { return LauncherSettings::default() };
            let key = key.trim();
            let value = clean(value);
            if value.chars().any(char::is_control) {
                return LauncherSettings::default();
            }
            match key {
                "game_exe" | "game_program" | "save_dir" => {
                    if value.len() > MAX_PATH_VALUE_BYTES || !seen.insert(key) {
                        return LauncherSettings::default();
                    }
                    match key {
                        "game_exe" => s.game_exe = value,
                        "save_dir" => s.save_dir = value,
                        _ => s.game_program = value,
                    }
                }
                "profile" => {
                    if !seen.insert(key) || !valid_name(&value) {
                        return LauncherSettings::default();
                    }
                    s.profile = value;
                }
                "close_after_start" | "original_bugs" | "check_updates" | "wheel_zoom" | "sharp_text" | "skill_labels" | "rival_raids" => {
                    if !seen.insert(key) {
                        return LauncherSettings::default();
                    }
                    let Some(v) = parse_bool(&value) else { return LauncherSettings::default() };
                    match key {
                        "close_after_start" => s.close_after_start = v,
                        "original_bugs" => s.original_bugs = v,
                        "wheel_zoom" => s.wheel_zoom = v,
                        "sharp_text" => s.sharp_text = v,
                        "skill_labels" => s.skill_labels = v,
                        "rival_raids" => s.rival_raids = v,
                        _ => s.check_updates = v,
                    }
                }
                "fixes_off" | "fixes_on" => {
                    // a list of fix ids; which ones this build knows is decided by `fixes::FixChoice::from_settings`
                    if !seen.insert(key) || !crate::fixes::valid_id_list(&value) {
                        return LauncherSettings::default();
                    }
                    let ids = crate::fixes::split_ids(&value).collect();
                    if key == "fixes_off" { s.fixes_off = ids } else { s.fixes_on = ids }
                }
                "detectives" | "ai_expansion" | "witnesses" | "top_hoods" | "businessmen" => {
                    let Some(code) = value.parse::<u8>().ok().filter(|&v| v <= 2) else { return Self::default() };
                    if !seen.insert(key) {
                        return Self::default();
                    }
                    match key {
                        "detectives" => s.detectives = code,
                        "ai_expansion" => s.ai_expansion = code,
                        "top_hoods" => s.top_hoods = code,
                        "businessmen" => s.businessmen = code,
                        _ => s.witnesses = code,
                    }
                }
                "ui_scale" => {
                    // empty is Auto; only the offered factors are accepted (the game refuses anything else)
                    if !seen.insert(key) || !(value.is_empty() || value == "1" || value == "2") {
                        return LauncherSettings::default();
                    }
                    s.ui_scale = value;
                }
                "view_size" => {
                    // empty is "native"; anything else must be a size the game accepts
                    if !seen.insert(key) || !(value.is_empty() || valid_view_size(&value)) {
                        return LauncherSettings::default();
                    }
                    s.view_size = value;
                }
                _ => {}
            }
        }
        // Keep the old IDs on disk so an older launcher and untagged saves still see them.
        for (id, key, value) in [("G1", "skill_labels", &mut s.skill_labels), ("GA16", "rival_raids", &mut s.rival_raids)] {
            if s.fixes_on.iter().any(|v| v == id) {
                s.fixes_on.retain(|v| v != id);
                s.legacy_rules.push(id.to_owned());
                if !seen.contains(key) {
                    *value = true;
                }
            }
        }
        s
    }

    pub fn render(&self) -> String {
        let one_line = |v: &str| v.replace(['\r', '\n'], " ");
        let mut out = String::new();
        out.push_str(HEADER);
        out.push('\n');
        out.push_str(&format!("game_exe = {}\n", one_line(&self.game_exe)));
        out.push_str(&format!("game_program = {}\n", one_line(&self.game_program)));
        out.push_str(&format!("save_dir = {}\n", one_line(&self.save_dir)));
        out.push_str(&format!("profile = {}\n", one_line(&self.profile)));
        out.push_str(&format!("close_after_start = {}\n", self.close_after_start));
        out.push_str(&format!("check_updates = {}\n", self.check_updates));
        out.push_str(&format!("original_bugs = {}\n", self.original_bugs));
        out.push_str(&format!("wheel_zoom = {}\n", self.wheel_zoom));
        out.push_str(&format!("sharp_text = {}\n", self.sharp_text));
        let on = self.fixes_on.iter().chain(&self.legacy_rules).map(String::as_str).collect::<Vec<_>>();
        out.push_str(&format!("fixes_off = {}\nfixes_on = {}\n", self.fixes_off.join(","), on.join(",")));
        out.push_str(&format!("skill_labels = {}\nrival_raids = {}\n", self.skill_labels, self.rival_raids));
        out.push_str(&format!("detectives = {}\nai_expansion = {}\nwitnesses = {}\n", self.detectives, self.ai_expansion, self.witnesses));
        out.push_str(&format!("top_hoods = {}\nbusinessmen = {}\n", self.top_hoods, self.businessmen));
        out.push_str(&format!("view_size = {}
", one_line(&self.view_size)));
        out.push_str(&format!("ui_scale = {}
", one_line(&self.ui_scale)));
        out
    }

    /// The game is the editor for these choices. Keep the launcher copy in
    /// sync on startup; only restore it when a registry value is absent.
    pub fn sync_city_rules(&mut self, read: impl Fn(&str) -> Option<u32>, mut restore: impl FnMut(&str, u32)) {
        for (key, value) in [("SKILL_LABELS", &mut self.skill_labels), ("RIVAL_RAIDS", &mut self.rival_raids)] {
            match read(key) {
                Some(v) => *value = v == 1,
                None if *value => restore(key, 1),
                None => {}
            }
        }
        for (key, value) in [("DETECTIVES", &mut self.detectives), ("AI_EXPANSION", &mut self.ai_expansion), ("WITNESSES", &mut self.witnesses),
            ("TOP_HOODS", &mut self.top_hoods), ("BUSINESSMEN", &mut self.businessmen)] {
            match read(key) {
                Some(v @ 0..=2) => *value = v as u8,
                Some(_) => *value = 0,
                None if *value != 0 => restore(key, u32::from(*value)),
                None => {}
            }
        }
    }

    /// The Sharp text switch is the game's own stored value (`platform::sharptext::VALUE`): take it over at start; a
    /// choice the game does not know yet is handed to it.
    pub fn sync_sharp_text(&mut self, stored: Option<u32>, restore: impl FnOnce(u32)) {
        match stored {
            Some(v) => self.sharp_text = v == 1,
            None if self.sharp_text => restore(1),
            None => {}
        }
    }

    /// The View size is also the game's stored value (`platform::display::VALUE_VIEW_SIZE`), which the player can change
    /// during a game: take it over at start; a choice the game does not know yet is handed to it.
    pub fn sync_view_size(&mut self, stored: Option<u32>, restore: impl FnOnce(u32)) {
        match stored {
            Some(v) => self.view_size = view_size_of_code(v),
            None if !self.view_size.trim().is_empty() => restore(view_size_to_code(&self.view_size)),
            None => {}
        }
    }

    /// A missing file (or one that cannot be read) is the defaults: never an error the player must clear.
    pub fn load(path: &Path) -> LauncherSettings {
        let Ok(file) = std::fs::File::open(path) else { return LauncherSettings::default() };
        let mut bytes = Vec::new();
        if file.take((MAX_SETTINGS_BYTES + 1) as u64).read_to_end(&mut bytes).is_err() || bytes.len() > MAX_SETTINGS_BYTES {
            return LauncherSettings::default();
        }
        match String::from_utf8(bytes) {
            Ok(text) => LauncherSettings::parse(&text),
            Err(_) => LauncherSettings::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        }
        std::fs::write(path, self.render()).map_err(|e| format!("could not write {}: {e}", path.display()))
    }
}

/// The view sizes the launcher's combo lists (label, the value stored in `view_size`): the game's own frame
/// ("Native", empty) and common sizes accepted by `game::hires::parse`. 800x600 and 1024x768 are deliberately
/// omitted: they are native game modes, but `--view-size` rejects sizes no larger than 1024x768. Any other `WxH` is
/// a *custom* size: the combo's field is editable, so the player can type it - there is no separate "Custom" row.
pub const VIEW_SIZES: [(&str, &str); 13] = [
    ("Native", ""),
    ("1280 x 720", "1280x720"),
    ("1280 x 800", "1280x800"),
    ("1366 x 768", "1366x768"),
    ("1440 x 900", "1440x900"),
    ("1600 x 900", "1600x900"),
    ("1680 x 1050", "1680x1050"),
    ("1920 x 1080", "1920x1080"),
    ("1920 x 1200", "1920x1200"),
    ("2560 x 1080", "2560x1080"),
    ("2560 x 1440", "2560x1440"),
    ("3440 x 1440", "3440x1440"),
    ("3840 x 2160", "3840x2160"),
];

/// The UI scale choices (label, the value stored in `ui_scale`): Auto (the default, no argument: the game's
/// fractional scale that fills the screen's height, BUGS.md GU32), 1x and 2x.
pub const UI_SCALES: [(&str, &str); 3] = [("Auto", ""), ("1x", "1"), ("2x", "2")];

/// Logical frame required by fixed-size 800-set organiser art and windows.
pub const UI_MIN_LOGICAL: (i32, i32) = (800, 600);
/// The launcher's concise status message when a stored 2x request cannot fit.
pub const UI_SCALE_FALLBACK_NOTE: &str = "2x needs a view of at least 1600 x 1200; using Auto";

/// Whether 2x would be reduced by the game's minimum logical-frame rule (the game then uses Auto, GU32).
pub fn ui_scale_needs_fallback(view_size: &str, ui_scale: &str) -> bool {
    if ui_scale.trim() != "2" {
        return false;
    }
    let Some((w, h)) = view_dimensions(view_size) else { return false };
    w / 2 < UI_MIN_LOGICAL.0 || h / 2 < UI_MIN_LOGICAL.1
}

/// The `view_size` text of the game's stored value (empty: Native).
pub fn view_size_of_code(v: u32) -> String {
    platform::display::view_size_from_code(v).map_or(String::new(), |(w, h)| format!("{w}x{h}"))
}

/// The game's stored value for a `view_size` text.
pub fn view_size_to_code(view_size: &str) -> u32 {
    platform::display::view_size_code(view_dimensions(view_size))
}

fn view_dimensions(view_size: &str) -> Option<(i32, i32)> {
    let s = view_size.trim().to_ascii_lowercase();
    let (w, h) = s.split_once('x')?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

/// The label of a stored `ui_scale` value ("Auto" for empty or unknown, "1x" for 1, "2x" for 2).
pub fn ui_scale_label(value: &str) -> &str {
    UI_SCALES.iter().find(|(_, v)| *v == value.trim()).map_or("Auto", |(label, _)| label)
}

/// The value a UI scale choice label stands for: a row of [`UI_SCALES`] by label or value; `None` for anything else
/// (the caller keeps the old choice and says why).
pub fn ui_scale_from_label(text: &str) -> Option<String> {
    let t = text.trim().to_ascii_lowercase();
    UI_SCALES.iter().find(|(label, v)| label.eq_ignore_ascii_case(&t) || *v == t).map(|(_, v)| (*v).to_string())
}

/// The label of the choice a stored `view_size` value shows (its own value for a custom size, "Native" for empty).
/// The inverse of [`view_size_from_label`].
pub fn view_size_label(value: &str) -> &str {
    VIEW_SIZES.iter().find(|(_, v)| *v == value).map_or(value, |(label, _)| label)
}

/// The value a choice label stands for: a value of [`VIEW_SIZES`] by its label or its value text, a `WxH` typed by
/// the player (validated), else `None` (the caller keeps the old choice and says why).
pub fn view_size_from_label(text: &str) -> Option<String> {
    let t = text.trim();
    if let Some((_, v)) = VIEW_SIZES.iter().find(|(label, _)| label.eq_ignore_ascii_case(t)) {
        return Some((*v).to_string());
    }
    let candidate = if t.eq_ignore_ascii_case("native") { String::new() } else { t.to_ascii_lowercase() };
    valid_view_size(&candidate).then_some(candidate)
}

/// Whether `v` is a view size the game will accept: a `WxH` larger than the game's own biggest frame (1024x768)
/// and within the game's prototype bounds (640..=7680 x 480..=4320; the same rule as `game::hires::parse`, kept
/// here because the launcher does not link the game crate). Empty is "native" and always valid.
pub fn valid_view_size(v: &str) -> bool {
    if v.trim().is_empty() {
        return true;
    }
    let s = v.trim().to_ascii_lowercase();
    let Some((a, b)) = s.split_once('x') else { return false };
    let (Ok(w), Ok(h)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) else { return false };
    w > 0 && h > 0 && (w > 1024 || h > 768) && (640..=7680).contains(&w) && (480..=4320).contains(&h)
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "opengoc-launcher-settings-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn round_trips_the_choices() {
        let s = LauncherSettings {
            game_exe: r"D:\Games\selected.exe".into(),
            game_program: r"D:\Build\game.exe".into(),
            save_dir: "test saves".into(),
            profile: "custom2".into(),
            close_after_start: false,
            check_updates: false,
            original_bugs: true,
            fixes_off: vec!["GA1".into(), "GU32".into()],
            fixes_on: vec!["GX1".into()],
            view_size: "1920x1080".into(),
            ui_scale: "2".into(),
            wheel_zoom: false,
            sharp_text: true,
            detectives: 2,
            ai_expansion: 1,
            witnesses: 2,
            top_hoods: 1,
            businessmen: 2,
            skill_labels: true,
            rival_raids: true,
            legacy_rules: Vec::new(),
        };
        let text = s.render();
        assert_eq!(LauncherSettings::parse(&text), s);
        // Comments, blank lines and unknown keys do not hurt.
        assert_eq!(LauncherSettings::parse(&format!("# note\n\n{text}")), s);
        let with_unknown = format!("{text}mystery = 1\n");
        assert_eq!(LauncherSettings::parse(&with_unknown), s);
    }

    /// Sharp text: off by default, kept in the file, and the game's own stored value wins at start.
    #[test]
    fn sharp_text_round_trips_and_follows_the_game() {
        assert!(!LauncherSettings::default().sharp_text);
        assert!(!LauncherSettings::parse("game_exe = C:\\G\\g.exe\n").sharp_text, "an older file keeps it off");
        let mut s = LauncherSettings { sharp_text: true, ..Default::default() };
        assert!(LauncherSettings::parse(&s.render()).sharp_text);
        assert_eq!(LauncherSettings::parse("sharp_text = maybe"), LauncherSettings::default());
        let mut sent = None;
        s.sync_sharp_text(Some(0), |v| sent = Some(v));
        assert!(!s.sharp_text && sent.is_none(), "turned off in the game");
        s.sync_sharp_text(None, |v| sent = Some(v));
        assert!(!s.sharp_text && sent.is_none());
        s.sync_sharp_text(Some(1), |v| sent = Some(v));
        assert!(s.sharp_text && sent.is_none(), "turned on in the game");
        s.sync_sharp_text(None, |v| sent = Some(v));
        assert!(s.sharp_text && sent == Some(1), "the game does not know it yet");
    }

    /// The View size follows the size chosen during a game, Native included.
    #[test]
    fn view_size_follows_the_game() {
        let mut sent = None;
        let mut s = LauncherSettings { view_size: "1920x1080".into(), ..Default::default() };
        s.sync_view_size(None, |v| sent = Some(v));
        assert_eq!((s.view_size.as_str(), sent), ("1920x1080", Some(1920 << 16 | 1080)), "the game does not know it yet");
        s.sync_view_size(Some(2560 << 16 | 1440), |_| panic!("the game's value wins"));
        assert_eq!(s.view_size, "2560x1440");
        s.sync_view_size(Some(0), |_| panic!("the game's value wins"));
        assert_eq!(s.view_size, "");
        s.sync_view_size(None, |_| panic!("nothing chosen"));
        for (_, v) in VIEW_SIZES {
            assert_eq!(view_size_of_code(view_size_to_code(v)), v);
        }
    }

    /// The Advanced page's Mouse wheel zoom: on by default (also in a file written before the setting existed),
    /// stored as `wheel_zoom`, and a bad or doubled value resets the file like the other flags.
    #[test]
    fn wheel_zoom_round_trips_and_defaults_on() {
        assert!(LauncherSettings::default().wheel_zoom);
        assert!(LauncherSettings::parse("game_exe = C:\\G\\g.exe\n").wheel_zoom, "an older file keeps it on");
        let mut s = LauncherSettings { wheel_zoom: false, ..Default::default() };
        assert!(s.render().contains("wheel_zoom = false"));
        assert!(!LauncherSettings::parse(&s.render()).wheel_zoom);
        s.wheel_zoom = true;
        assert!(LauncherSettings::parse(&s.render()).wheel_zoom);
        assert!(!LauncherSettings::parse("wheel_zoom = off").wheel_zoom);
        assert_eq!(LauncherSettings::parse("wheel_zoom = maybe"), LauncherSettings::default());
        assert_eq!(LauncherSettings::parse("wheel_zoom = false\nwheel_zoom = true"), LauncherSettings::default());
    }

    #[test]
    fn defaults_and_bad_values() {
        assert!(LauncherSettings::default().check_updates);
        assert!(!LauncherSettings::parse("check_updates = false").check_updates);
        assert!(!LauncherSettings::default().original_bugs, "the launcher's original-behavior checkbox is off by default");
        assert_eq!(LauncherSettings::parse(""), LauncherSettings::default());
        let s = LauncherSettings::parse("close_after_start = maybe\nprofile = ../escape\nprofile = x y\n");
        assert!(s.close_after_start, "a malformed flag keeps the default");
        assert_eq!(s.profile, "vanilla", "a name that is not a profile name is refused");
        // A value may contain '=' and spaces (a folder path); surrounding quotes are kept, the launcher
        // strips them where it builds the command line.
        let s = LauncherSettings::parse("game_exe = C:\\My Games\\selected.exe\n");
        assert_eq!(s.game_exe, r"C:\My Games\selected.exe");
        assert_eq!(LauncherSettings::parse("game_dir = C:\\Old Install").game_exe, "", "a previous folder choice is not auto-migrated");
    }

    /// The view-size choice: the offered sizes, the accepted values and what a bad one does.
    #[test]
    fn city_rules_follow_menu_and_restore_missing_choices() {
        let mut settings = LauncherSettings::parse("detectives = 1\nai_expansion = 2\nwitnesses = 1");
        let mut restored = Vec::new();
        settings.sync_city_rules(|key| (key == "DETECTIVES").then_some(0), |key, v| restored.push((key.to_owned(), v)));
        assert_eq!(restored, [("AI_EXPANSION".to_owned(), 2), ("WITNESSES".to_owned(), 1)]);
        assert_eq!((settings.detectives, settings.ai_expansion, settings.witnesses), (0, 2, 1));
        assert_eq!(LauncherSettings::parse("witnesses = 3"), LauncherSettings::default());
        assert_eq!(LauncherSettings::parse(&settings.render()), settings);
        assert_eq!(LauncherSettings::parse("detectives = 5"), LauncherSettings::default());
    }

    #[test]
    fn ui_scale_choices_are_stored_and_validated() {
        // Auto is the default and is stored empty; 1x is "1", 2x is "2"
        assert_eq!(LauncherSettings::default().ui_scale, "");
        assert_eq!(ui_scale_label(""), "Auto");
        assert_eq!(ui_scale_label("1"), "1x");
        assert_eq!(ui_scale_label("2"), "2x");
        assert_eq!(ui_scale_label("7"), "Auto");
        assert_eq!(ui_scale_from_label("Auto"), Some(String::new()));
        assert_eq!(ui_scale_from_label("auto"), Some(String::new()));
        assert_eq!(ui_scale_from_label("1x"), Some("1".to_string()));
        assert_eq!(ui_scale_from_label("1"), Some("1".to_string()));
        assert_eq!(ui_scale_from_label("2x"), Some("2".to_string()));
        assert_eq!(ui_scale_from_label("2"), Some("2".to_string()));
        assert_eq!(ui_scale_from_label("3"), None);
        // round trip through the file
        let mut s = LauncherSettings { ui_scale: "2".into(), ..Default::default() };
        assert_eq!(LauncherSettings::parse(&s.render()).ui_scale, "2");
        s.ui_scale = "1".into();
        assert_eq!(LauncherSettings::parse(&s.render()).ui_scale, "1");
        s.ui_scale = String::new();
        assert_eq!(LauncherSettings::parse(&s.render()).ui_scale, "");
        // a value the game would not take resets the file to the defaults (like the other fields)
        assert_eq!(LauncherSettings::parse("ui_scale = 3
").ui_scale, "");
    }

    #[test]
    fn two_x_is_only_offered_when_the_logical_frame_fits_800_by_600() {
        assert!(!ui_scale_needs_fallback("", "2"), "native mode does not activate hi-res UI scale");
        assert!(!ui_scale_needs_fallback("1920x1200", "2"));
        assert!(!ui_scale_needs_fallback("2560x1440", "2"));
        assert!(!ui_scale_needs_fallback("1280x720", ""));
        for (_, view) in VIEW_SIZES.iter().skip(1) {
            let fallback = ui_scale_needs_fallback(view, "2");
            let (w, h) = view_dimensions(view).unwrap();
            assert_eq!(fallback, (w / 2 < 800 || h / 2 < 600), "{view}");
        }
        assert!(ui_scale_needs_fallback("1280x720", "2"));
        assert!(ui_scale_needs_fallback("1366x768", "2"));
        assert!(ui_scale_needs_fallback("1440x900", "2"));
        assert!(ui_scale_needs_fallback("1600x900", "2"));
        assert!(ui_scale_needs_fallback("1920x1080", "2"));
        assert!(ui_scale_needs_fallback("2560x1080", "2"));
    }

    #[test]
    fn view_size_choices_and_validation() {
        assert_eq!(VIEW_SIZES[0], ("Native", ""));
        for (_, value) in VIEW_SIZES {
            assert!(valid_view_size(value), "the offered size {value:?} is accepted");
        }
        // a native frame is the default and round-trips as an empty value
        assert_eq!(LauncherSettings::default().view_size, "");
        assert_eq!(LauncherSettings::parse("view_size = 2560x1440
").view_size, "2560x1440");
        assert_eq!(LauncherSettings::parse("view_size = 1920X1080
").view_size, "1920X1080");
        // --view-size requires at least one dimension larger than its own 1024x768 frame.
        assert!(valid_view_size("1280x720") && valid_view_size("1920x1080") && valid_view_size("2560x1440"));
        assert!(!valid_view_size("1024x768") && !valid_view_size("800x600") && !valid_view_size("640x480"));
        assert!(!valid_view_size("1920") && !valid_view_size("1920x") && !valid_view_size("axb"));
        assert!(!valid_view_size("-1920x1080") && !valid_view_size("100000x100000"));
        // a bad value in the file keeps the default rather than breaking the start
        assert_eq!(LauncherSettings::parse("view_size = nonsense
").view_size, "");
        // a custom value beyond the offered list is kept when the game accepts it
        assert_eq!(LauncherSettings::parse("view_size = 3440x1440
").view_size, "3440x1440");
    }

    /// The launcher's choice labels: what a stored value shows, and what a typed label or size means (a custom size
    /// is typed into the editable combo and validated; there is no "Custom" row).
    #[test]
    fn view_size_labels_round_trip() {
        for (label, value) in VIEW_SIZES {
            assert!(valid_view_size(value), "listed size {value:?} must be valid");
            assert_eq!(view_size_label(value), label);
            assert_eq!(view_size_from_label(label).as_deref(), Some(value));
            assert_eq!(view_size_from_label(value).as_deref(), Some(value));
        }
        assert_eq!(view_size_from_label("1920x1080").as_deref(), Some("1920x1080"));
        assert_eq!(view_size_from_label(" 3440X1440 ").as_deref(), Some("3440x1440"));
        assert_eq!(view_size_from_label("Native").as_deref(), Some(""));
        assert_eq!(view_size_label("3000x1400"), "3000x1400", "a custom size shows itself");
        assert_eq!(view_size_from_label("800x600"), None);
        assert_eq!(view_size_from_label("1024x768"), None);
        assert_eq!(view_size_from_label("garbage"), None);
        assert_eq!(view_size_from_label("Custom"), None, "a typed word is not a size");
    }

    #[test]
    fn malformed_settings_table_falls_back_to_defaults() {
        let huge = format!("game_exe = {}", "x".repeat(MAX_SETTINGS_BYTES));
        let cases = [
            ("garbage", "this is not a setting"),
            ("wrong boolean type", "game_exe = C:\\Games\\G\nclose_after_start = perhaps"),
            ("wrong original-bugs type", "original_bugs = perhaps"),
            ("duplicate original-bugs setting", "original_bugs = true\noriginal_bugs = false"),
            ("duplicate fixes-off setting", "fixes_off = GA1\nfixes_off = GP2"),
            ("fix list that is not ids", "fixes_off = GA1;../x"),
            ("unsafe profile type", "game_exe = C:\\Games\\G\nprofile = ../escape"),
            ("duplicate setting", "game_exe = C:\\Games\\A\ngame_exe = C:\\Games\\B"),
            ("oversized file/value", huge.as_str()),
            ("invalid view size", "game_exe = C:\\Games\\G\nview_size = nonsense"),
            ("duplicate view size", "view_size = 1920x1080\nview_size = 2560x1440"),
        ];
        for (label, text) in cases {
            assert_eq!(LauncherSettings::parse(text), LauncherSettings::default(), "{label}");
        }
    }

    #[test]
    fn missing_file_is_the_defaults_and_save_creates_the_folder() {
        let dir = temp_dir();
        let path = settings_path(&dir);
        assert_eq!(LauncherSettings::load(&path), LauncherSettings::default());
        let s = LauncherSettings { game_exe: "x".into(), ..Default::default() };
        s.save(&path).unwrap();
        assert!(dir.join("launcher").join(FILE_NAME).is_file());
        assert_eq!(LauncherSettings::load(&path), s);
        std::fs::write(&path, vec![b'x'; MAX_SETTINGS_BYTES + 1]).unwrap();
        assert_eq!(LauncherSettings::load(&path), LauncherSettings::default(), "oversized files use defaults");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
