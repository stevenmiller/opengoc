// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's state and every edit it can make: the registered mods in profile order, the enable
//! flags, the ordering, the profile list (switch / create / rename / delete) and the per-mod settings.
//!
//! All file access goes through `mods::profile` — the same files and the same format the in-game Ctrl+M
//! screen uses — and `vanilla` is never written, exactly as the layer promises. A missing or invalid
//! profile file falls back to `vanilla`, never to anything enabled. Nothing here opens a window or starts
//! a process, so the whole of it is unit tested (`cargo test -p launcher`).

use std::path::PathBuf;

use mods::profile::{self, ModEntry, Profile};
use mods::{Registry, SettingSpec, VANILLA};

use crate::fixes::FixChoice;
use crate::launch::{self, LaunchMode, LaunchPlan, ModSupport};
use crate::safe_mode::{self, SafeModeNotice};
use crate::settings::LauncherSettings;

/// How the launcher shows one setting: a check box for booleans, a number field for declared integer
/// choices, and a choice list for other declared values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Check,
    Number,
    Choice,
}

/// One setting row of the selected mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingRow {
    pub key: &'static str,
    pub label: &'static str,
    /// The values the mod declares (its registry entry); the launcher offers exactly these.
    pub values: &'static [&'static str],
    /// The value the mod will really use (`SettingSpec::resolve`: a declared value, else the default).
    pub value: String,
    pub kind: SettingKind,
}

/// One row of the mod list: a registered mod (or an id the profile names that has no registration).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModRow {
    pub id: String,
    pub label: String,
    pub description: String,
    pub enabled: bool,
    /// False for a profile entry whose mod is not in this build's registry (shown, skipped by the game).
    pub known: bool,
    pub settings: Vec<SettingRow>,
}

fn kind_of(values: &[&str]) -> SettingKind {
    let is_bool = values.len() == 2
        && values
            .iter()
            .all(|v| v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false"));
    if is_bool {
        SettingKind::Check
    } else if values.len() >= 2 && values.iter().all(|v| v.parse::<u32>().is_ok()) {
        SettingKind::Number
    } else {
        SettingKind::Choice
    }
}

fn setting_rows(specs: &'static [SettingSpec], settings: Option<&mods::Settings>) -> Vec<SettingRow> {
    let empty = mods::Settings::new();
    let map = settings.unwrap_or(&empty);
    specs
        .iter()
        .map(|s| SettingRow {
            key: s.key,
            label: s.label,
            values: s.values,
            value: s.resolve(map).to_string(),
            kind: kind_of(s.values),
        })
        .collect()
}

/// The launcher's state (see the module comment).
pub struct LauncherState {
    pub registry: Registry,
    /// The profiles directory (the game's own default, or its override for a check).
    pub dir: PathBuf,
    /// The folder the launcher runs from: where `game.exe` is looked for first.
    pub exe_dir: PathBuf,
    /// The profile being edited (its file is the one saved).
    pub profile: Profile,
    /// The names the profile list offers (`vanilla` first).
    pub profiles: Vec<String>,
    /// The line under the fields (a warning or the last action's result).
    pub message: String,
    pub game_exe: String,
    pub game_program: String,
    pub save_dir: String,
    pub close_after_start: bool,
    pub check_updates: bool,
    /// The bug-fix choice: **Use original behavior** and the Individual fixes page (Recommended, Original or Custom).
    pub fixes: FixChoice,
    /// The launcher's view-size choice (`""` = the game's own frame; else passed as `--view-size`).
    pub view_size: String,
    /// The hi-res view's UI scale (`""` = Auto, `"1"` = 1x, `"2"` = 2x; `settings::UI_SCALES`).
    pub ui_scale: String,
    skill_labels: bool,
    rival_raids: bool,
    legacy_rules: Vec<String>,
    /// Sharp text (off by default; the game reads it from its own stored settings).
    pub sharp_text: bool,
    /// Opt in for one successful launch only. Never saved to the profile.
    pub debug_info: bool,
    detectives: u8,
    ai_expansion: u8,
    witnesses: u8,
    top_hoods: u8,
    businessmen: u8,
    /// What the game program said about its mod layer (the `--mods-supported` probe).
    pub support: ModSupport,
    /// Set when the most recent recorded mod run has a matching game crash report.
    pub safe_mode: Option<SafeModeNotice>,
    marker_backup: Option<Option<String>>,
    /// The launcher's settings file (written on every change, read at start).
    pub settings_path: PathBuf,
    /// The program the last support check read (so it is not re-read while the field is unchanged).
    pub detected_path: Option<PathBuf>,
    cursor: usize,
}

impl LauncherState {
    pub fn new(
        registry: Registry,
        dir: PathBuf,
        exe_dir: PathBuf,
        settings: &LauncherSettings,
        settings_path: PathBuf,
    ) -> LauncherState {
        let name = if profile::valid_name(&settings.profile) {
            settings.profile.clone()
        } else {
            VANILLA.to_string()
        };
        // Missing or invalid: the vanilla baseline runs (never a half profile).
        let profile = profile::load(&dir, &name)
            .and_then(|p| profile::validate_for_registry(p, &registry))
            .filter(|p| p.name == name)
            .unwrap_or_else(Profile::vanilla);
        let config_root = settings_path.parent().and_then(std::path::Path::parent).unwrap_or_else(|| dir.as_path());
        let safe_mode = safe_mode::inspect(&dir, config_root);
        let mut s = LauncherState {
            registry,
            dir,
            exe_dir,
            profile,
            profiles: Vec::new(),
            message: String::new(),
            game_exe: settings.game_exe.clone(),
            game_program: settings.game_program.clone(),
            save_dir: settings.save_dir.clone(),
            close_after_start: settings.close_after_start,
            check_updates: settings.check_updates,
            fixes: FixChoice::from_settings(settings.original_bugs, &settings.fixes_off, &settings.fixes_on, settings.wheel_zoom),
            view_size: settings.view_size.clone(),
            ui_scale: settings.ui_scale.clone(),
            skill_labels: settings.skill_labels,
            rival_raids: settings.rival_raids,
            legacy_rules: settings.legacy_rules.clone(),
            sharp_text: settings.sharp_text,
            debug_info: false,
            detectives: settings.detectives,
            ai_expansion: settings.ai_expansion,
            witnesses: settings.witnesses,
            top_hoods: settings.top_hoods,
            businessmen: settings.businessmen,
            support: ModSupport::Unknown("not checked yet".into()),
            safe_mode,
            marker_backup: None,
            settings_path,
            detected_path: None,
            cursor: 0,
        };
        s.refresh_profiles();
        s
    }

    pub fn profile_name(&self) -> &str {
        &self.profile.name
    }

    /// The rows in profile order: every entry of the profile first (in the file's order), then the
    /// registered mods the profile does not name yet (in registry order). The activation order is the
    /// profile order, so this list is what Up / Down moves through.
    pub fn rows(&self) -> Vec<ModRow> {
        let mut out = Vec::new();
        for e in &self.profile.entries {
            match self.registry.lookup(&e.id) {
                Some(entry) => out.push(ModRow {
                    id: e.id.clone(),
                    label: entry.info.label.to_string(),
                    description: entry.info.description.to_string(),
                    enabled: e.enabled,
                    known: true,
                    settings: setting_rows(entry.info.settings, Some(&e.settings)),
                }),
                None => out.push(ModRow {
                    id: e.id.clone(),
                    label: format!("{} (not registered)", e.id),
                    description: "Kept in the profile; this build has no such mod, so the game skips it.".to_string(),
                    enabled: e.enabled,
                    known: false,
                    settings: Vec::new(),
                }),
            }
        }
        for entry in self.registry.iter() {
            if self.profile.entry(entry.info.id).is_none() {
                out.push(ModRow {
                    id: entry.info.id.to_string(),
                    label: entry.info.label.to_string(),
                    description: entry.info.description.to_string(),
                    enabled: false,
                    known: true,
                    settings: setting_rows(entry.info.settings, None),
                });
            }
        }
        out
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Moves the cursor and returns the row it lands on (clamped to the list).
    pub fn select(&mut self, index: usize) -> usize {
        let n = self.rows().len();
        self.cursor = if n == 0 { 0 } else { index.min(n - 1) };
        self.cursor
    }

    /// The profile names the launcher offers.
    pub fn next_profile_name(&self) -> String {
        if !self.profiles.iter().any(|n| n == mods::CUSTOM) {
            return mods::CUSTOM.to_string();
        }
        let mut i = 2;
        loop {
            let n = format!("{}{i}", mods::CUSTOM);
            if !self.profiles.iter().any(|p| *p == n) {
                return n;
            }
            i += 1;
        }
    }

    /// The profile the first edit of a `vanilla` session works in: `custom` when that name is free, else
    /// the next free `custom…`. Unlike the in-game screen, the launcher never overwrites an existing
    /// profile file (docs/mods-launcher.md).
    pub fn working_profile_name(&self) -> String {
        if self.profile.name != VANILLA {
            return self.profile.name.clone();
        }
        self.next_profile_name()
    }

    /// Makes the profile being edited complete and out of `vanilla`: every registered mod gets an entry
    /// (disabled unless it already was enabled) in the profile's current order, so ticking a box or
    /// moving a row never makes the list jump and the file order is the activation order. `vanilla`
    /// itself keeps its empty file-less baseline: the edit moves into the working profile first.
    fn ensure_complete(&mut self) {
        if self.profile.name == VANILLA {
            let name = self.working_profile_name();
            self.profile = Profile { name, entries: Vec::new() };
        }
        for entry in self.registry.iter() {
            if self.profile.entry(entry.info.id).is_none() {
                self.profile.entries.push(ModEntry {
                    id: entry.info.id.to_string(),
                    enabled: false,
                    settings: Default::default(),
                });
            }
        }
    }

    fn save_profile(&self) -> Result<(), String> {
        // The vanilla baseline is never written.
        if self.profile.name == VANILLA {
            return Ok(());
        }
        profile::save(&self.dir, &self.profile)
    }

    /// The settings as the launcher would save them now.
    pub fn settings(&self) -> LauncherSettings {
        LauncherSettings {
            game_exe: self.game_exe.clone(),
            game_program: self.game_program.clone(),
            save_dir: self.save_dir.clone(),
            profile: self.profile.name.clone(),
            close_after_start: self.close_after_start,
            check_updates: self.check_updates,
            original_bugs: self.fixes.original_bugs(),
            fixes_off: self.fixes.off_ids(),
            fixes_on: self.fixes.on_ids(),
            view_size: self.view_size.clone(),
            ui_scale: self.ui_scale.clone(),
            wheel_zoom: self.fixes.is_on(crate::fixes::WHEEL.id),
            skill_labels: self.skill_labels,
            rival_raids: self.rival_raids,
            legacy_rules: self.legacy_rules.clone(),
            sharp_text: self.sharp_text,
            detectives: self.detectives,
            ai_expansion: self.ai_expansion,
            witnesses: self.witnesses,
            top_hoods: self.top_hoods,
            businessmen: self.businessmen,
        }
    }

    /// Writes the profile being edited (unless it is the `vanilla` baseline) and the launcher's own
    /// settings. Called before a start, so the game reads exactly what the window shows.
    pub fn flush(&mut self) {
        if let Err(e) = self.save_profile() {
            self.message = format!("Could not save the profile: {e}");
        }
        self.save_settings();
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings().save(&self.settings_path) {
            self.message = e;
        }
    }

    pub fn refresh_profiles(&mut self) {
        let mut names = profile::list(&self.dir);
        if !names.iter().any(|n| *n == self.profile.name) {
            names.push(self.profile.name.clone());
        }
        self.profiles = names;
        let n = self.rows().len();
        if self.cursor >= n {
            self.cursor = n.saturating_sub(1);
        }
    }

    /// Enables or disables row `index`. The first change out of `vanilla` moves the edit into a working
    /// profile (never into `vanilla`'s file, which is never written).
    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> Result<(), String> {
        let Some(row) = self.rows().get(index).cloned() else { return Ok(()) };
        if !row.known {
            return Err(format!("{} is not a mod of this build", row.id));
        }
        self.ensure_complete();
        self.profile.set_enabled(&row.id, enabled);
        self.save_profile()?;
        self.refresh_profiles();
        Ok(())
    }

    /// Enables or disables the row under the cursor and returns the new state.
    pub fn toggle_cursor(&mut self) -> Result<bool, String> {
        let index = self.cursor;
        let Some(row) = self.rows().get(index).cloned() else { return Ok(false) };
        let enabled = !row.enabled;
        self.set_enabled(index, enabled)?;
        Ok(enabled)
    }

    /// Moves the row under the cursor `delta` places in the profile order (order matters only between
    /// mods that draw over each other; the hint under the list says so).
    pub fn move_cursor(&mut self, delta: i32) -> Result<(), String> {
        let rows = self.rows();
        if rows.is_empty() {
            return Ok(());
        }
        let from = self.cursor;
        let to = (from as i32 + delta).clamp(0, rows.len() as i32 - 1) as usize;
        if from == to {
            return Ok(());
        }
        let id = rows[from].id.clone();
        self.ensure_complete();
        if !self.profile.move_entry(&id, delta) {
            return Ok(());
        }
        self.save_profile()?;
        self.refresh_profiles();
        self.cursor = to;
        Ok(())
    }

    /// Sets one setting of the row under the cursor (creating the working profile out of `vanilla`), then
    /// saves and re-reads so the row shows the value the mod will really use.
    pub fn set_setting(&mut self, index: usize, key: &str, value: &str) -> Result<(), String> {
        let Some(row) = self.rows().get(index).cloned() else { return Ok(()) };
        if !row.known {
            return Err(format!("{} is not a mod of this build", row.id));
        }
        let Some(setting) = row.settings.iter().find(|setting| setting.key == key) else {
            return Err(format!("{key} is not a setting of {}", row.id));
        };
        if !setting.values.iter().any(|candidate| *candidate == value) {
            return Err(format!("{value} is not an allowed value for {}", setting.label));
        }
        self.ensure_complete();
        self.profile.set_setting(&row.id, key, value);
        self.save_profile()?;
        self.refresh_profiles();
        Ok(())
    }

    /// The setting rows of the row under the cursor (empty when the row has none or is unknown).
    pub fn cursor_settings(&self) -> Vec<SettingRow> {
        self.rows().get(self.cursor).map(|r| r.settings.clone()).unwrap_or_default()
    }

    /// Loads profile `name` and makes it current. A missing or invalid file falls back to `vanilla`.
    pub fn switch_profile(&mut self, name: &str) -> Result<(), String> {
        if !profile::valid_name(name) {
            return Err(format!("Not a profile name: {name}"));
        }
        let loaded = profile::load(&self.dir, name);
        let (profile, note) = match loaded {
            Some(p) if p.name == name => (p, None),
            _ => (
                Profile::vanilla(),
                Some(format!("Profile '{name}' is missing or invalid: using vanilla (no mods).")),
            ),
        };
        self.profile = profile;
        self.message = note.unwrap_or_default();
        self.cursor = 0;
        self.refresh_profiles();
        self.save_settings();
        Ok(())
    }

    /// Selects the empty built-in profile without modifying or deleting any custom profile.
    pub fn reset_to_vanilla(&mut self) -> Result<(), String> {
        self.switch_profile(VANILLA)?;
        self.message = "Using the vanilla profile; your custom profiles are unchanged.".into();
        Ok(())
    }

    /// Creates an empty profile and switches to it. `vanilla` is refused (it is the built-in baseline)
    /// and so is an existing name.
    pub fn create_profile(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if !profile::valid_name(name) {
            return Err("A profile name has letters, digits, '-' and '_' only.".into());
        }
        if name == VANILLA {
            return Err("'vanilla' is the built-in profile and cannot be created or changed.".into());
        }
        if self.profiles.iter().any(|p| p == name) || self.dir.join(profile::file_name(name)).exists() {
            return Err(format!("A profile named '{name}' already exists."));
        }
        let p = Profile { name: name.to_string(), entries: Vec::new() };
        profile::save(&self.dir, &p)?;
        self.switch_profile(name)?;
        self.message = format!("Created profile '{name}'.");
        Ok(())
    }

    /// Renames the current profile: the file, the entries and the launcher's remembered choice move.
    /// `vanilla` can neither be renamed nor be a target.
    pub fn rename_profile(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        if from == VANILLA {
            return Err("'vanilla' is the built-in profile and cannot be renamed.".into());
        }
        if !profile::valid_name(to) {
            return Err("A profile name has letters, digits, '-' and '_' only.".into());
        }
        if to == VANILLA {
            return Err("'vanilla' is the built-in profile and cannot be replaced.".into());
        }
        if to == from {
            return Ok(());
        }
        if self.profiles.iter().any(|p| p == to) || self.dir.join(profile::file_name(to)).exists() {
            return Err(format!("A profile named '{to}' already exists."));
        }
        let mut p = profile::load(&self.dir, from).ok_or_else(|| format!("Profile '{from}' could not be read."))?;
        p.name = to.to_string();
        profile::save(&self.dir, &p)?;
        std::fs::remove_file(self.dir.join(profile::file_name(from)))
            .map_err(|e| format!("Could not remove the old profile file: {e}"))?;
        if self.profile.name == from {
            self.profile = p;
        }
        self.refresh_profiles();
        self.message = format!("Renamed profile '{from}' to '{to}'.");
        self.save_settings();
        Ok(())
    }

    /// Deletes a custom profile's file. `vanilla` is refused; deleting the profile that is open switches
    /// back to `vanilla`.
    pub fn delete_profile(&mut self, name: &str) -> Result<(), String> {
        if name == VANILLA {
            return Err("'vanilla' is the built-in profile and can never be deleted.".into());
        }
        if !profile::valid_name(name) {
            return Err(format!("Not a profile name: {name}"));
        }
        let path = self.dir.join(profile::file_name(name));
        if !path.is_file() {
            return Err(format!("There is no profile file for '{name}'."));
        }
        std::fs::remove_file(&path).map_err(|e| format!("Could not delete the profile file: {e}"))?;
        self.refresh_profiles();
        if self.profile.name == name {
            self.profile = Profile::vanilla();
            self.save_settings();
        }
        self.message = format!("Deleted profile '{name}'.");
        Ok(())
    }

    /// Whether "Play (with these mods)" can start: a selected executable, a program and a build with the layer.
    pub fn can_play(&self) -> bool {
        self.support.is_yes() && self.selected_game_exe().is_some() && self.program().is_ok()
    }

    /// Whether "Play vanilla" can start: only a selected executable and a program are needed (a plain build is
    /// the point of that button).
    pub fn can_play_vanilla(&self) -> bool {
        self.selected_game_exe().is_some() && self.program().is_ok()
    }

    pub fn selected_game_exe(&self) -> Option<PathBuf> {
        let p = PathBuf::from(launch::clean_path(&self.game_exe));
        (p.is_file() && !launch::clean_path(&self.game_exe).is_empty()).then_some(p)
    }

    pub fn program(&self) -> Result<PathBuf, String> {
        launch::resolve_program(&self.game_program, &self.exe_dir)
    }

    /// Builds the launch plan for a start, refusing what cannot work with a message that says why.
    pub fn launch_plan(&self, mode: LaunchMode) -> Result<LaunchPlan, String> {
        let game_exe = self.selected_game_exe().ok_or_else(|| {
            if launch::clean_path(&self.game_exe).is_empty() {
                "Select the player's game executable first.".to_string()
            } else {
                format!("The selected game executable is not a file: {}", launch::clean_path(&self.game_exe))
            }
        })?;
        let program = self.program()?;
        if mode == LaunchMode::Mods && !self.support.is_yes() {
            return Err(match &self.support {
                ModSupport::No => {
                    "No mod support — select the mods-enabled build. Vanilla Play still works.".to_string()
                }
                other => format!("Mod support was not confirmed. {}", other.message()),
            });
        }
        let profiles_dir = Some(self.dir.as_path());
        let mut plan = launch::plan_scaled(
            &program,
            &game_exe,
            mode,
            self.profile_name(),
            profiles_dir,
            &self.view_size,
            &self.ui_scale,
        );
        if !self.save_dir.is_empty() {
            let dir = std::path::Path::new(&self.save_dir);
            if !dir.is_absolute() || !dir.is_dir() {
                return Err("Select an existing save folder or reset to default.".into());
            }
            let resolved = dir.canonicalize().map_err(|e| format!("Save folder: {e}"))?;
            let install = game_exe.canonicalize().map_err(|e| format!("Game executable: {e}"))?;
            if install.parent().is_some_and(|root| resolved.starts_with(root)) {
                return Err("Choose a save folder outside the original game folder.".into());
            }
            plan.args.extend(["--save-dir".into(), self.save_dir.clone()]);
        }
        if !self.fixes.original_bugs() && !self.legacy_rules.is_empty() {
            plan.args.extend(["--legacy-rules".to_string(), self.legacy_rules.join(",")]);
        }
        plan.args.extend(launch::wheel_zoom_args(self.fixes.is_on(crate::fixes::WHEEL.id)));
        plan.args.extend(self.fixes.args());
        if self.debug_info && mode == LaunchMode::Vanilla {
            plan.args.push("--debug-info".into());
        }
        Ok(plan)
    }

    /// Arms crash correlation before a mod-enabled launch. Profiles with no known enabled mods do not
    /// create a marker, and vanilla launches clear an old marker only after the process starts.
    pub fn before_launch(&mut self, mode: LaunchMode) -> Result<(), String> {
        let has_enabled_mod = self.profile.entries.iter().any(|entry| {
            entry.enabled && self.registry.lookup(&entry.id).is_some()
        });
        if mode == LaunchMode::Mods && has_enabled_mod {
            let previous = std::fs::read_to_string(safe_mode::marker_path(&self.dir)).ok();
            self.marker_backup = Some(previous);
            if let Err(error) = safe_mode::write_marker(&self.dir, self.profile_name()) {
                self.marker_backup = None;
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn launch_succeeded(&mut self, mode: LaunchMode) {
        self.debug_info = false;
        if mode == LaunchMode::Vanilla || !self.profile.entries.iter().any(|entry| {
            entry.enabled && self.registry.lookup(&entry.id).is_some()
        }) {
            safe_mode::clear_marker(&self.dir);
        }
        self.marker_backup = None;
        self.safe_mode = None;
    }

    pub fn launch_failed(&mut self, mode: LaunchMode) {
        if mode == LaunchMode::Mods {
            if let Some(previous) = self.marker_backup.take() {
                safe_mode::restore_marker(&self.dir, previous.as_deref());
            }
        }
    }

    /// Exports this profile as a single portable TOML-like file.
    pub fn export_profile(&mut self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(path, profile::render(&self.profile)).map_err(|e| format!("could not export profile: {e}"))?;
        self.message = format!("Exported profile to {}.", path.file_name().unwrap_or_default().to_string_lossy());
        Ok(())
    }

    /// Imports data into a new, disabled-until-explicitly-played profile. Import validates against this
    /// build's static registry and never constructs or executes a mod.
    pub fn import_profile(&mut self, path: &std::path::Path) -> Result<(), String> {
        use std::io::Read;
        let file = std::fs::File::open(path).map_err(|e| format!("could not open profile: {e}"))?;
        let mut bytes = Vec::new();
        file.take((profile::MAX_PROFILE_BYTES + 1) as u64).read_to_end(&mut bytes)
            .map_err(|e| format!("could not read profile: {e}"))?;
        if bytes.len() > profile::MAX_PROFILE_BYTES {
            return Err("profile file is too large".into());
        }
        let text = String::from_utf8(bytes).map_err(|_| "profile file is not UTF-8".to_string())?;
        let mut name = "imported".to_string();
        let mut suffix = 2;
        while self.profiles.iter().any(|p| p == &name) || self.dir.join(profile::file_name(&name)).exists() {
            name = format!("imported{suffix}");
            suffix += 1;
        }
        let (imported, ignored) = profile::import_text(&text, &self.registry, &name)?;
        profile::save(&self.dir, &imported).map_err(|e| format!("could not save imported profile: {e}"))?;
        self.profile = imported;
        self.cursor = 0;
        self.refresh_profiles();
        self.save_settings();
        self.message = if ignored.is_empty() {
            format!("Imported as '{name}'. Review the profile, then choose Play to activate it.")
        } else {
            format!("Imported as '{name}'. Ignored unavailable mod ids: {}. Review before Play.", ignored.join(", "))
        };
        Ok(())
    }

    /// Reads the current program's mod-support answer out of its file (unless it is already known for that
    /// exact program). The program is never run here: every start goes through the Play buttons.
    pub fn detect_support(&mut self, force: bool) -> &ModSupport {
        let program = match self.program() {
            Ok(p) => p,
            Err(e) => {
                self.support = ModSupport::Unknown(e);
                return &self.support;
            }
        };
        if !force && self.detected_path.as_ref() == Some(&program) {
            return &self.support;
        }
        self.support = launch::detect_support(&program);
        self.detected_path = Some(program);
        &self.support
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mods::builtin;
    use std::path::Path;

    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "opengoc-launcher-state-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn state_with(dir: &Path, exe_dir: &Path) -> LauncherState {
        state_on(dir, exe_dir, mods::VANILLA)
    }

    fn state_on(dir: &Path, exe_dir: &Path, profile: &str) -> LauncherState {
        let settings = LauncherSettings { profile: profile.to_string(), ..Default::default() };
        let path = crate::settings::settings_path(dir);
        LauncherState::new(builtin(), dir.join("mods").join("profiles"), exe_dir.to_path_buf(), &settings, path)
    }

    #[test]
    fn rows_are_profile_order_then_the_rest_and_vanilla_is_never_written() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        let ids: Vec<String> = s.rows().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec!["minimap", "unitinfo", "economy", "streetzoom", "eventlog", "streetcam", "palette", "bottomhud", "savebackup", "hotkeyhelp"]);
        assert!(s.rows().iter().all(|r| !r.enabled));

        // Enabling from vanilla moves the edit into a working profile and writes only that file.
        let streetzoom = s.rows().iter().position(|row| row.id == "streetzoom").unwrap();
        s.set_enabled(streetzoom, true).unwrap();
        assert_eq!(s.profile_name(), mods::CUSTOM);
        assert!(!s.dir.join("vanilla.toml").exists(), "the baseline file is never written");
        assert!(s.dir.join("custom.toml").is_file());
        let streetzoom = s.rows().iter().position(|row| row.id == "streetzoom").unwrap();
        assert!(s.rows()[streetzoom].enabled, "the row does not jump when it is ticked");
        assert!(s.rows().iter().filter(|row| row.id != "streetzoom").all(|row| !row.enabled));

        // Reordering is explicit and stable (the rows come back in the profile's order).
        s.select(streetzoom);
        s.move_cursor(-2).unwrap();
        let ids: Vec<String> = s.rows().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec!["minimap", "streetzoom", "unitinfo", "economy", "eventlog", "streetcam", "palette", "bottomhud", "savebackup", "hotkeyhelp"]);
        s.select(0);
        s.move_cursor(1).unwrap();
        let ids: Vec<String> = s.rows().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec!["streetzoom", "minimap", "unitinfo", "economy", "eventlog", "streetcam", "palette", "bottomhud", "savebackup", "hotkeyhelp"], "a second move");
        s.select(0);
        s.move_cursor(-1).unwrap();
        let ids: Vec<String> = s.rows().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec!["streetzoom", "minimap", "unitinfo", "economy", "eventlog", "streetcam", "palette", "bottomhud", "savebackup", "hotkeyhelp"], "clamped at the top");
        let text = std::fs::read_to_string(s.dir.join("custom.toml")).unwrap();
        let idx = |id: &str| text.find(&format!("[{id}]")).unwrap();
        assert!(idx("streetzoom") < idx("unitinfo"), "the file order changed too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn never_overwrites_an_existing_profile_from_vanilla() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        s.create_profile(mods::CUSTOM).unwrap();
        s.set_enabled(0, true).unwrap();
        s.switch_profile(VANILLA).unwrap();
        // `custom` already exists, so the next edit works in `custom2` instead of clobbering it.
        assert_eq!(s.working_profile_name(), "custom2");
        s.set_enabled(0, true).unwrap();
        assert_eq!(s.profile_name(), "custom2");
        assert!(s.dir.join("custom.toml").is_file(), "the existing profile is untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_and_order_survive_a_reload() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        s.set_setting(0, "scale", "3").unwrap();
        s.set_setting(0, "corner", "br").unwrap();
        assert!(s.set_setting(0, "scale", "99").is_err(), "numeric input must be a declared value");
        assert!(s.set_setting(0, "missing", "1").is_err(), "unknown settings are refused");
        let rows = s.rows();
        let scale = rows[0].settings.iter().find(|r| r.key == "scale").unwrap();
        assert_eq!(scale.value, "3");
        // A fresh launcher from the same profile directory sees both (it opens on that profile).
        let again = state_on(&dir, &dir, mods::CUSTOM);
        let rows = again.rows();
        let minimap = rows.iter().find(|r| r.id == "minimap").unwrap();
        assert_eq!(minimap.settings.iter().find(|r| r.key == "scale").unwrap().value, "3");
        assert_eq!(minimap.settings.iter().find(|r| r.key == "corner").unwrap().value, "br");
        assert_eq!(minimap.settings.iter().find(|r| r.key == "corner").unwrap().kind, SettingKind::Choice);
        assert_eq!(minimap.settings.iter().find(|r| r.key == "scale").unwrap().kind, SettingKind::Number);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_undeclared_setting_value_is_not_guessed() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        s.create_profile(mods::CUSTOM).unwrap();
        // Write an undeclared value through the launcher's own save path, then edit another setting.
        s.profile.set_setting("minimap", "scale", "99");
        s.save_profile().unwrap();
        s.set_setting(0, "corner", "bl").unwrap();
        let scale = s.rows()[0].settings.iter().find(|r| r.key == "scale").unwrap().value.clone();
        assert_eq!(scale, "2", "an unknown value shows the declared default");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_lifecycle_and_fallback() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        assert_eq!(s.profiles, vec!["vanilla".to_string()]);
        s.create_profile("work").unwrap();
        assert_eq!(s.profile_name(), "work");
        assert_eq!(s.profiles, vec!["vanilla".to_string(), "work".to_string()]);
        assert!(s.create_profile("work").is_err(), "an existing name is refused");
        assert!(s.create_profile(VANILLA).is_err(), "vanilla is refused");
        assert!(s.create_profile("../escape").is_err(), "a path is not a profile name");

        s.rename_profile("work", "work2").unwrap();
        assert_eq!(s.profile_name(), "work2");
        assert!(!s.dir.join("work.toml").exists());
        assert!(s.dir.join("work2.toml").is_file());
        assert!(s.rename_profile(VANILLA, "x").is_err());
        assert!(s.rename_profile("work2", VANILLA).is_err());

        s.delete_profile("work2").unwrap();
        assert_eq!(s.profile_name(), VANILLA, "deleting the open profile falls back to vanilla");
        assert!(s.delete_profile(VANILLA).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_folder_is_optional_persistent_and_separate_from_the_install() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        let original = dir.join("install");
        let saves = dir.join("another version");
        std::fs::create_dir_all(&original).unwrap();
        std::fs::create_dir_all(&saves).unwrap();
        let selected = original.join("selected.exe");
        std::fs::write(&selected, b"x").unwrap();
        std::fs::write(dir.join("game.exe"), b"x").unwrap();
        s.game_exe = selected.to_string_lossy().into_owned();
        let default = s.launch_plan(LaunchMode::Vanilla).unwrap().args;
        assert!(!default.iter().any(|a| a == "--save-dir"));
        s.save_dir = original.to_string_lossy().into_owned();
        assert!(s.launch_plan(LaunchMode::Vanilla).is_err());
        s.save_dir = saves.to_string_lossy().into_owned();
        s.save_settings();
        assert_eq!(LauncherSettings::load(&s.settings_path).save_dir, s.save_dir);
        assert!(s.launch_plan(LaunchMode::Vanilla).unwrap().args.windows(2).any(|a| a == ["--save-dir", &s.save_dir]));
        s.save_dir.clear();
        assert_eq!(s.launch_plan(LaunchMode::Vanilla).unwrap().args, default);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saved_game_executable_and_last_profile_are_restored_together() {
        let dir = temp_dir();
        let game_exe = dir.join("selected.exe");
        std::fs::write(&game_exe, b"test executable").unwrap();
        let mut state = state_with(&dir, &dir);
        state.create_profile("preferred").unwrap();
        state.game_exe = game_exe.to_string_lossy().into_owned();
        state.save_settings();

        let settings = LauncherSettings::load(&state.settings_path);
        let reopened = LauncherState::new(
            builtin(),
            state.dir.clone(),
            dir.clone(),
            &settings,
            state.settings_path.clone(),
        );
        assert_eq!(reopened.profile_name(), "preferred");
        assert_eq!(reopened.game_exe, game_exe.to_string_lossy().into_owned());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_builtin_mod_has_a_single_line_description_for_the_launcher_list_and_tooltip() {
        let dir = temp_dir();
        let exe = dir.join("bin");
        std::fs::create_dir_all(&exe).unwrap();
        let state = state_with(&dir, &exe);
        let rows = state.rows();
        assert_eq!(rows.len(), state.registry.len());
        for row in rows {
            assert!(row.known, "{} should be registered", row.id);
            assert!(!row.description.trim().is_empty(), "{} needs explanatory text", row.id);
            assert!(!row.description.contains(['\n', '\r']), "{} description must stay one line", row.id);
            assert!(row.description.encode_utf16().count() <= 79, "{} description must fit the native infotip buffer", row.id);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reset_to_vanilla_switches_without_changing_custom_profiles() {
        let dir = temp_dir();
        let exe = dir.join("bin");
        std::fs::create_dir_all(&exe).unwrap();
        let mut s = state_with(&dir, &exe);
        s.create_profile("work").unwrap();
        s.set_enabled(0, true).unwrap();
        let saved = std::fs::read(s.dir.join("work.toml")).unwrap();

        s.reset_to_vanilla().unwrap();

        assert_eq!(s.profile_name(), VANILLA);
        assert!(s.profile.entries.is_empty());
        assert_eq!(std::fs::read(s.dir.join("work.toml")).unwrap(), saved);
        assert_eq!(LauncherSettings::load(&s.settings_path).profile, VANILLA);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_invalid_profile_falls_back_to_vanilla() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        s.create_profile("broken").unwrap();
        s.set_enabled(0, true).unwrap();
        assert_eq!(s.profile_name(), "broken");
        std::fs::write(s.dir.join("broken.toml"), "# mods profile \"broken\"\n[minimap]\nenabled = maybe\n").unwrap();
        s.switch_profile("broken").unwrap();
        assert_eq!(s.profile_name(), VANILLA, "an invalid file never runs anything enabled");
        assert!(s.rows().iter().all(|r| !r.enabled));
        assert!(s.message.contains("missing or invalid"));

        // A settings file naming a profile that is gone opens on vanilla too.
        let settings = LauncherSettings { profile: "gone".into(), ..Default::default() };
        let path = crate::settings::settings_path(&dir.join("other"));
        let s = LauncherState::new(builtin(), dir.join("mods").join("profiles"), dir.clone(), &settings, path);
        assert_eq!(s.profile_name(), VANILLA);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_import_skips_unknown_ids_and_export_is_a_single_validated_file() {
        let dir = temp_dir();
        let mut state = state_with(&dir, &dir);
        let share = dir.join("share.toml");
        std::fs::write(&share, "# mods profile \"friend\"\n[minimap]\nenabled = true\nscale = 3\n[not-installed]\nenabled = true\n").unwrap();
        state.import_profile(&share).unwrap();
        assert_eq!(state.profile_name(), "imported");
        assert_eq!(state.profile.entries.len(), 1);
        assert_eq!(state.profile.entries[0].id, "minimap");
        assert!(state.profile.entries[0].enabled);
        assert!(state.message.contains("not-installed"), "the player is told which ids were skipped");

        let export = dir.join("portable.toml");
        state.export_profile(&export).unwrap();
        let text = std::fs::read_to_string(export).unwrap();
        assert!(text.starts_with("# mods profile \"imported\""));
        assert!(mods::profile::parse(&text, "imported").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn mod_launch_marker_is_armed_only_for_enabled_mods_and_vanilla_clears_it() {
        let dir = temp_dir();
        let mut state = state_with(&dir, &dir);
        state.before_launch(LaunchMode::Mods).unwrap();
        assert!(!crate::safe_mode::marker_path(&state.dir).exists(), "vanilla profile is not marked as modded");
        state.set_enabled(0, true).unwrap();
        let marker_path = crate::safe_mode::marker_path(&state.dir);
        std::fs::write(&marker_path, "timestamp=1\nprofile=custom\n").unwrap();
        state.before_launch(LaunchMode::Mods).unwrap();
        let marker = std::fs::read_to_string(&marker_path).unwrap();
        assert!(marker.contains("profile=custom"));
        assert_ne!(marker, "timestamp=1\nprofile=custom\n");
        state.launch_failed(LaunchMode::Mods);
        assert_eq!(std::fs::read_to_string(&marker_path).unwrap(), "timestamp=1\nprofile=custom\n");
        state.before_launch(LaunchMode::Mods).unwrap();
        state.launch_succeeded(LaunchMode::Vanilla);
        assert!(!crate::safe_mode::marker_path(&state.dir).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn debug_is_an_explicit_one_launch_choice() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        let selected = dir.join("selected.exe");
        std::fs::write(&selected, b"test executable").unwrap();
        std::fs::write(dir.join("game.exe"), b"test game").unwrap();
        s.game_exe = selected.to_string_lossy().into_owned();
        let plain = s.launch_plan(LaunchMode::Vanilla).unwrap().args;
        assert!(!plain.iter().any(|a| a == "--debug-info"));
        s.debug_info = true;
        s.save_settings();
        let mut debug = s.launch_plan(LaunchMode::Vanilla).unwrap().args;
        assert_eq!(debug.pop().as_deref(), Some("--debug-info"));
        assert_eq!(debug, plain);
        s.launch_succeeded(LaunchMode::Vanilla);
        assert_eq!(s.launch_plan(LaunchMode::Vanilla).unwrap().args, plain);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launch_plan_refuses_without_a_selected_executable_or_mod_support() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        assert!(s.launch_plan(LaunchMode::Vanilla).is_err(), "no selected executable");
        let selected = dir.join("selected.exe");
        std::fs::write(&selected, b"test executable").unwrap();
        s.game_exe = selected.to_string_lossy().into_owned();
        assert!(!s.can_play_vanilla(), "no game program");
        let exe = dir.join("game.exe");
        std::fs::write(&exe, b"x").unwrap();
        // Next to the launcher: found; mod support is still unknown, so only vanilla starts.
        assert!(s.can_play_vanilla());
        assert!(!s.can_play());
        assert!(s.launch_plan(LaunchMode::Mods).is_err());
        let vanilla = s.launch_plan(LaunchMode::Vanilla).unwrap();
        assert_eq!(vanilla.program, exe);
        assert_eq!(vanilla.profile, None);
        assert!(vanilla.env.is_empty());
        assert!(!vanilla.args.iter().any(|arg| arg == "--original-bugs"));
        s.fixes.set_original(true);
        assert!(s.launch_plan(LaunchMode::Vanilla).unwrap().args.iter().any(|arg| arg == "--original-bugs"));
        s.save_settings();
        assert!(LauncherSettings::load(&s.settings_path).original_bugs);
        s.support = ModSupport::Yes;
        let mods = s.launch_plan(LaunchMode::Mods).unwrap();
        assert_eq!(mods.profile.as_deref(), Some(VANILLA));
        assert!(mods.args.iter().any(|arg| arg == "--original-bugs"));
        assert!(mods.args.iter().any(|arg| arg == launch::NO_WHEEL_ZOOM));
        assert!(!LauncherSettings::load(&s.settings_path).wheel_zoom);
        s.fixes.reset();
        assert!(!s.launch_plan(LaunchMode::Vanilla).unwrap().args.iter().any(|arg| arg == launch::NO_WHEEL_ZOOM));
        s.save_settings();
        assert!(s.can_play());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_launcher_file_separates_extras_from_saved_rule_defaults() {
        let dir = temp_dir();
        let path = dir.join("old-settings.txt");
        std::fs::write(&path, "fixes_on = GU40,G1,GA16\n").unwrap();
        let mut old = LauncherSettings::load(&path);
        let mut written = Vec::new();
        old.sync_city_rules(|_| None, |k, v| written.push((k.to_owned(), v)));
        assert_eq!(written, [("SKILL_LABELS".into(), 1), ("RIVAL_RAIDS".into(), 1)]);
        assert_eq!(old.fixes_on, ["GU40"]);
        let mut s = LauncherState::new(builtin(), dir.clone(), dir.clone(), &old, path.clone());
        let selected = dir.join("selected.exe");
        std::fs::write(&selected, b"test executable").unwrap();
        std::fs::write(dir.join("game.exe"), b"x").unwrap();
        s.game_exe = selected.to_string_lossy().into_owned();
        let args = s.launch_plan(LaunchMode::Vanilla).unwrap().args;
        assert!(args.windows(2).any(|a| a == ["--legacy-rules", "G1,GA16"]));
        assert!(args.windows(2).any(|a| a == ["--fix-bug", "GU40"]));
        assert_eq!(s.fixes.changed(), 1);
        s.save_settings();
        let mut back = LauncherSettings::load(&path);
        back.sync_city_rules(|_| Some(0), |_, _| panic!("a menu choice wins"));
        assert!(!back.skill_labels && !back.rival_raids);
        assert_eq!(back.legacy_rules, ["G1", "GA16"]);
        assert_eq!(LauncherSettings::parse(&back.render()), back);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Individual fixes choice survives the settings file, and the game gets exactly the chosen set: nothing for
    /// Recommended, `--original-bugs` for Original behavior, the turned-off ids as one `--keep-bug` list for Custom.
    #[test]
    fn fix_choice_round_trips_and_reaches_the_launch_command() {
        let dir = temp_dir();
        let mut s = state_with(&dir, &dir);
        let selected = dir.join("selected.exe");
        std::fs::write(&selected, b"test executable").unwrap();
        std::fs::write(dir.join("game.exe"), b"x").unwrap();
        s.game_exe = selected.to_string_lossy().into_owned();
        let fix_args = |s: &LauncherState| {
            let args = s.launch_plan(LaunchMode::Vanilla).unwrap().args;
            let at = args.iter().position(|a| a.starts_with("--keep-bug") || a.starts_with("--fix-bug") || a == "--original-bugs");
            at.map(|i| args[i..].to_vec()).unwrap_or_default()
        };
        assert!(fix_args(&s).is_empty(), "Recommended sends no fix argument");

        s.fixes.set("GU32", false);
        s.fixes.set("GA1", false);
        s.save_settings();
        assert_eq!(fix_args(&s), ["--keep-bug", "GA1,GU32"]);
        let reopened = LauncherState::new(builtin(), s.dir.clone(), dir.clone(), &LauncherSettings::load(&s.settings_path), s.settings_path.clone());
        assert_eq!(reopened.fixes, s.fixes, "the custom choice is read back");
        assert_eq!(reopened.fixes.selection(), crate::fixes::Selection::Custom);

        s.fixes.set_original(true);
        s.save_settings();
        assert_eq!(fix_args(&s), ["--original-bugs"]);
        let text = std::fs::read_to_string(&s.settings_path).unwrap();
        assert!(text.contains("original_bugs = true") && text.contains("fixes_off = \n"), "{text}");
        let reopened = LauncherState::new(builtin(), s.dir.clone(), dir.clone(), &LauncherSettings::load(&s.settings_path), s.settings_path.clone());
        assert_eq!(reopened.fixes.selection(), crate::fixes::Selection::Original);

        // a row ticked under Original behavior: Custom, with every other recommended fix kept off
        s.fixes.set("GU35", true);
        let args = fix_args(&s);
        assert_eq!(args.len(), 2);
        let off: Vec<&str> = args[1].split(',').collect();
        let expected: Vec<&str> = crate::fixes::player_fixes().filter(|f| f.on_by_default() && f.id != "GU35").map(|f| f.id).collect();
        assert_eq!(off, expected);
        s.fixes.reset();
        assert!(fix_args(&s).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
