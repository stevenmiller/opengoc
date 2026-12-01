// SPDX-License-Identifier: GPL-3.0-or-later
//! The manager: holds the current profile, resolves the enabled mods in profile order, and dispatches
//! input and draw. A disabled mod is never constructed, initialised, sent input or drawn. Missing ids
//! are reported and skipped. Profile switching, creation, reordering and the per-mod settings are the
//! manager's (the Ctrl+M screen calls these) and only ever touch the profiles directory it was given.

use std::any::Any;
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::manager_screen::{ManagerScreen, ScreenAction};
use crate::overlay::{DrawContext, HostEvent, Hotkey, InputEvent, InputResult, Mod, Request, Settings, WorldSnapshot};
use crate::profile::{self, Profile, CUSTOM, VANILLA};
use crate::registry::Registry;

const NOTICE_LIFETIME: Duration = Duration::from_secs(8);

fn crash_log_dir(profiles_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = profiles_dir {
        if dir.file_name().is_some_and(|name| name == "profiles") {
            if let Some(root) = dir.parent().and_then(Path::parent) {
                return root.join("crash-logs");
            }
        }
        return dir.join("crash-logs");
    }
    crate::profile::config_dir().join("crash-logs")
}

fn panic_text(payload: &(dyn Any + Send)) -> String {
    let text = payload.downcast_ref::<String>().map(String::as_str)
        .or_else(|| payload.downcast_ref::<&'static str>().copied())
        .unwrap_or("non-string panic payload");
    let mut clean = String::new();
    for c in text.chars().take(1024) {
        clean.push(if c.is_control() { ' ' } else { c });
    }
    clean
}

fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(64).collect()
}

fn write_mod_crash(dir: &Path, id: &str, phase: &str, payload: &(dyn Any + Send)) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(dir);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis();
    let name = safe_id(id);
    for collision in 0..100u8 {
        let suffix = if collision == 0 { String::new() } else { format!("-{collision}") };
        let path = dir.join(format!("mod-{name}-{stamp}-{}{suffix}.log", std::process::id()));
        let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(&path) else { continue };
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!(
            "OpenGOC mod panic\nMod: {name}\nPhase: {phase}\nPanic: {}\n\nBacktrace:\n{backtrace}\n",
            panic_text(payload)
        );
        return file.write_all(report.as_bytes()).ok().map(|()| path);
    }
    None
}

/// The manager and its resolved active mods.
pub struct Manager {
    registry: Registry,
    profile: Profile,
    profiles_dir: Option<PathBuf>,
    /// The profile names offered by the screen ([`profile::list`] when a directory is set, else the current
    /// profile alone).
    profiles: Vec<String>,
    active: Vec<(String, Box<dyn Mod>)>,
    missing: Vec<String>,
    /// Mods that panicked are not reconstructed again until the game session ends.
    session_disabled: BTreeSet<String>,
    crash_log_dir: PathBuf,
    notice: Option<(String, Instant)>,
    screen: ManagerScreen,
}

impl Drop for Manager {
    fn drop(&mut self) {
        let log_dir = &self.crash_log_dir;
        for (id, instance) in self.active.drain(..) {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(instance))) {
                let _ = write_mod_crash(log_dir, &id, "drop", payload.as_ref());
            }
        }
    }
}

impl Manager {
    /// Builds the manager from a registry and a profile, constructing and initialising the enabled
    /// mods in profile order. `profiles_dir` is the profile directory to persist to (tests pass a temp
    /// dir; the game passes the user's real one).
    pub fn new(registry: Registry, profile: Profile, profiles_dir: Option<PathBuf>) -> Manager {
        let profile = profile::validate_for_registry(profile, &registry).unwrap_or_else(Profile::vanilla);
        let crash_log_dir = crash_log_dir(profiles_dir.as_deref());
        let mut m = Manager {
            registry,
            profile,
            profiles_dir,
            profiles: Vec::new(),
            active: Vec::new(),
            missing: Vec::new(),
            session_disabled: BTreeSet::new(),
            crash_log_dir,
            notice: None,
            screen: ManagerScreen::new(),
        };
        m.refresh_profiles();
        m.reload();
        m
    }

    /// Re-resolves the enabled mods from the profile and registry (construct + init with the entry's
    /// settings, in profile order).
    pub fn reload(&mut self) {
        self.clear_active_caught();
        self.missing.clear();
        let entries: Vec<(String, Settings)> = self.profile.entries.iter()
            .filter(|e| e.enabled && !self.session_disabled.contains(&e.id))
            .map(|e| (e.id.clone(), e.settings.clone())).collect();
        for (id, settings) in entries {
            let ctor = self.registry.lookup(&id).map(|entry| entry.ctor);
            let Some(ctor) = ctor else {
                self.missing.push(id);
                continue;
            };
            let made = catch_unwind(AssertUnwindSafe(ctor));
            let mut instance = match made {
                Ok(m) => m,
                Err(payload) => {
                    self.disable_after_panic(&id, "construct", payload.as_ref());
                    continue;
                }
            };
            match catch_unwind(AssertUnwindSafe(|| instance.init(&settings))) {
                Ok(()) => self.active.push((id, instance)),
                Err(payload) => {
                    self.disable_after_panic(&id, "init", payload.as_ref());
                    if let Err(drop_payload) = catch_unwind(AssertUnwindSafe(|| drop(instance))) {
                        self.disable_after_panic(&id, "drop", drop_payload.as_ref());
                    }
                }
            }
        }
    }

    fn clear_active_caught(&mut self) {
        let old = std::mem::take(&mut self.active);
        for (id, instance) in old {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(instance))) {
                self.disable_after_panic(&id, "drop", payload.as_ref());
            }
        }
    }

    fn disable_after_panic(&mut self, id: &str, phase: &str, payload: &(dyn Any + Send)) {
        self.session_disabled.insert(id.to_string());
        let old = std::mem::take(&mut self.active);
        let mut keep = Vec::with_capacity(old.len());
        let mut drop_panic = None;
        for (active_id, instance) in old {
            if active_id == id {
                if let Err(p) = catch_unwind(AssertUnwindSafe(|| drop(instance))) {
                    drop_panic = Some(p);
                }
            } else {
                keep.push((active_id, instance));
            }
        }
        self.active = keep;
        let log_path = write_mod_crash(&self.crash_log_dir, id, phase, payload);
        let short_id: String = id.chars().take(24).collect();
        let text = if let Some(path) = log_path {
            let file = path.file_name().and_then(|n| n.to_str()).unwrap_or("mod-crash.log");
            format!("Mod {short_id} panicked in {phase}; disabled this session. Log: crash-logs/{file}")
        } else {
            format!("Mod {short_id} panicked in {phase}; disabled this session. Crash log could not be written.")
        };
        self.notice = Some((text, Instant::now()));
        if let Some(drop_payload) = drop_panic {
            self.disable_after_panic(id, "drop", drop_payload.as_ref());
        }
    }

    /// A recent one-line failure notice, if one is still active.
    pub fn notice(&self) -> Option<&str> {
        let (text, at) = self.notice.as_ref()?;
        (at.elapsed() < NOTICE_LIFETIME).then_some(text.as_str())
    }

    /// Draws the recent failure notice above the bottom edge of the current view.
    pub fn draw_notice(&self, ctx: &mut dyn DrawContext, reserved_bottom: i32) {
        let Some(notice) = self.notice() else { return };
        let height = 18.min(ctx.height().max(0));
        if height == 0 || ctx.width() <= 0 { return; }
        let y = (ctx.height() - height - reserved_bottom.max(0)).max(0);
        ctx.fill(0, y, ctx.width(), height, 0x603030);
        let available = (ctx.width() - 12).max(0);
        let mut end = notice.len();
        while end > 0 && ctx.text_width(&notice[..end]) > available {
            end = notice[..end].char_indices().last().map_or(0, |(i, _)| i);
        }
        ctx.text_colored(6, y + 2, &notice[..end], 0xFFFFFF);
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn profile_name(&self) -> &str {
        &self.profile.name
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Ids of enabled mods whose registration is missing (shown in the manager UI, skipped in dispatch).
    pub fn missing_ids(&self) -> &[String] {
        &self.missing
    }

    /// The enabled mod ids in activation (profile) order.
    pub fn active_ids(&self) -> Vec<String> {
        self.active.iter().map(|(id, _)| id.clone()).collect()
    }

    /// Declared shortcuts from enabled mods; disabled mods are never queried.
    pub fn hotkeys(&mut self) -> Vec<Hotkey> {
        let mut out = Vec::new();
        let mut failed = Vec::new();
        for (id, m) in &self.active {
            match catch_unwind(AssertUnwindSafe(|| m.hotkeys())) {
                Ok(rows) => out.extend_from_slice(rows),
                Err(payload) => failed.push((id.clone(), payload)),
            }
        }
        for (id, payload) in failed { self.disable_after_panic(&id, "hotkeys", payload.as_ref()); }
        out
    }

    /// Ask enabled mods for host operations associated with a lifecycle event.
    pub fn event(&mut self, event: HostEvent) -> Vec<Request> {
        let mut out = Vec::new();
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            match catch_unwind(AssertUnwindSafe(|| m.event(event))) {
                Ok(Some(request)) => out.push(request),
                Ok(None) => {},
                Err(payload) => failed.push((id.clone(), payload)),
            }
        }
        for (id, payload) in failed { self.disable_after_panic(&id, "event", payload.as_ref()); }
        out
    }

    /// Whether the current profile has this mod checked (the saved preference, even if it faulted this session).
    pub fn is_enabled(&self, id: &str) -> bool {
        self.profile.entry(id).is_some_and(|e| e.enabled)
    }

    /// Whether this mod currently has a live instance (false after a panic for the rest of this session).
    pub fn is_active(&self, id: &str) -> bool {
        !self.session_disabled.contains(id) && self.active.iter().any(|(active_id, _)| active_id == id)
    }

    /// Enables or disables `id`. Enabling from `vanilla` renames the profile to `custom` first; the
    /// `vanilla` baseline file is never written. Persists when a profiles dir is set.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        if self.registry.lookup(id).is_none() {
            return Err(format!("unknown mod id: {id}"));
        }
        if enabled && self.profile.name == VANILLA {
            self.profile = self.profile.renamed(CUSTOM);
        }
        self.profile.set_enabled(id, enabled);
        self.persist()?;
        self.reload();
        Ok(())
    }

    /// Toggles `id`; returns the new enabled state.
    pub fn toggle(&mut self, id: &str) -> Result<bool, String> {
        let enabled = !self.is_enabled(id);
        self.set_enabled(id, enabled)?;
        Ok(enabled)
    }

    /// The current value of one setting of `id` (an absent or foreign value is not reported here; the
    /// mod resolves it through [`crate::registry::SettingSpec::resolve`]).
    pub fn setting(&self, id: &str, key: &str) -> Option<&str> {
        self.profile.entry(id).and_then(|e| e.settings.get(key)).map(String::as_str)
    }

    /// Sets one setting of `id` and persists (creating the working profile out of `vanilla` first, as
    /// enabling does), then re-initialises the enabled mods so the change takes effect.
    pub fn set_setting(&mut self, id: &str, key: &str, value: &str) -> Result<(), String> {
        if self.registry.lookup(id).is_none() {
            return Err(format!("unknown mod id: {id}"));
        }
        if self.profile.name == VANILLA {
            self.profile = self.profile.renamed(CUSTOM);
        }
        let mut candidate = self.profile.clone();
        candidate.set_setting(id, key, value);
        let Some(candidate) = profile::validate_for_registry(candidate, &self.registry) else {
            return Err("invalid profile setting".into());
        };
        if candidate.entry(id).and_then(|e| e.settings.get(key)).map(String::as_str) != Some(value) {
            return Err("invalid profile setting value".into());
        }
        self.profile = candidate;
        self.persist()?;
        self.reload();
        Ok(())
    }

    /// Moves `id`'s entry `delta` places in the profile order (the activation order) and persists.
    pub fn move_entry(&mut self, id: &str, delta: i32) -> Result<(), String> {
        if self.profile.name == VANILLA && self.is_enabled(id) {
            self.profile = self.profile.renamed(CUSTOM);
        }
        if !self.profile.move_entry(id, delta) {
            return Ok(());
        }
        self.persist()?;
        self.reload();
        Ok(())
    }

    /// The profile names the screen offers (the vanilla baseline first).
    pub fn profiles(&self) -> &[String] {
        &self.profiles
    }

    fn refresh_profiles(&mut self) {
        let mut names = match &self.profiles_dir {
            Some(dir) => profile::list(dir),
            None => vec![VANILLA.to_string()],
        };
        if !names.iter().any(|n| *n == self.profile.name) {
            names.push(self.profile.name.clone());
        }
        self.profiles = names;
    }

    /// Loads profile `name` and makes it current (constructing its enabled mods). A missing or invalid
    /// file falls back to `vanilla`, never to anything enabled; an empty name is refused.
    pub fn switch_profile(&mut self, name: &str) -> Result<(), String> {
        if !profile::valid_name(name) {
            return Err(format!("not a profile name: {name}"));
        }
        let dir = self.profiles_dir.clone();
        self.profile = match (&dir, name) {
            (Some(dir), _) => profile::load(dir, name)
                .and_then(|p| profile::validate_for_registry(p, &self.registry))
                .filter(|p| p.name == name)
                .unwrap_or_else(Profile::vanilla),
            (None, _) => Profile::vanilla(),
        };
        self.refresh_profiles();
        self.reload();
        Ok(())
    }

    /// Creates an empty profile `name` (refusing an existing one) and switches to it.
    pub fn create_profile(&mut self, name: &str) -> Result<(), String> {
        if !profile::valid_name(name) {
            return Err(format!("not a profile name: {name}"));
        }
        let Some(dir) = self.profiles_dir.clone() else { return Err("no profile directory".into()) };
        if dir.join(profile::file_name(name)).exists() || name == VANILLA {
            return Err(format!("profile exists: {name}"));
        }
        let p = Profile { name: name.to_string(), entries: Vec::new() };
        profile::save(&dir, &p)?;
        self.profile = p;
        self.refresh_profiles();
        self.reload();
        Ok(())
    }

    /// A free profile name for the screen's "create" key: `custom`, then `custom2`, `custom3`, ...
    pub fn next_profile_name(&self) -> String {
        if !self.profiles.iter().any(|n| n == CUSTOM) {
            return CUSTOM.to_string();
        }
        let mut i = 2;
        loop {
            let n = format!("{CUSTOM}{i}");
            if !self.profiles.iter().any(|p| *p == n) {
                return n;
            }
            i += 1;
        }
    }

    fn persist(&self) -> Result<(), String> {
        // The vanilla baseline is never written (its empty file need not exist).
        if self.profile.name == VANILLA {
            return Ok(());
        }
        match &self.profiles_dir {
            Some(dir) => profile::save(dir, &self.profile),
            None => Ok(()),
        }
    }

    /// Passes an input event to the enabled mods in registry order, independent of profile draw order. The
    /// first mod that consumes it wins; a mod's request is passed back to the game's command path (at most
    /// one per event). Settings a mod asks to have remembered are written to its profile entry after the
    /// dispatch (which re-initialises
    /// the mods, so the writes are collected first).
    pub fn input(&mut self, e: InputEvent) -> InputResult {
        let mut result = InputResult::NONE;
        let modal = self.is_modal();
        let mut failure = None;
        {
            let (registry, active) = (&self.registry, &mut self.active);
            for entry in registry.iter() {
                let Some((id, m)) = active.iter_mut().find(|(active_id, _)| active_id == entry.info.id) else { continue };
                if modal {
                    match catch_unwind(AssertUnwindSafe(|| m.is_modal())) {
                        Ok(false) => continue,
                        Ok(true) => {},
                        Err(payload) => { failure = Some((id.clone(), "is_modal", payload)); break; }
                    }
                }
                match catch_unwind(AssertUnwindSafe(|| m.input(e))) {
                    Ok(r) if r.consumed => { result = r; break; }
                    Ok(_) => {},
                    Err(payload) => { failure = Some((id.clone(), "input", payload)); break; }
                }
            }
        }
        if let Some((id, phase, payload)) = failure {
            self.disable_after_panic(&id, phase, payload.as_ref());
        }
        let mut writes: Vec<(String, Vec<(String, String)>)> = Vec::new();
        let mut write_failures = Vec::new();
        for (id, m) in &mut self.active {
            match catch_unwind(AssertUnwindSafe(|| m.settings_writes())) {
                Ok(w) if !w.is_empty() => writes.push((id.clone(), w)),
                Ok(_) => {},
                Err(payload) => write_failures.push((id.clone(), payload)),
            }
        }
        for (id, payload) in write_failures {
            self.disable_after_panic(&id, "settings_writes", payload.as_ref());
        }
        for (id, w) in writes {
            for (k, v) in w {
                let _ = self.set_setting(&id, &k, &v);
            }
        }
        result
    }

    /// Whether any enabled mod wants mouse-wheel events.
    pub fn wants_wheel(&mut self) -> bool {
        let mut wanted = false;
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            match catch_unwind(AssertUnwindSafe(|| m.wants_wheel())) {
                Ok(value) => wanted |= value,
                Err(payload) => failed.push((id.clone(), payload)),
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(&id, "wants_wheel", payload.as_ref());
        }
        wanted
    }

    /// Whether an enabled mod is showing a modal overlay (the game then swallows clicks and characters).
    pub fn is_modal(&mut self) -> bool {
        let mut modal = false;
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            match catch_unwind(AssertUnwindSafe(|| m.is_modal())) {
                Ok(value) => modal |= value,
                Err(payload) => failed.push((id.clone(), payload)),
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(&id, "is_modal", payload.as_ref());
        }
        modal
    }

    /// Draws each enabled mod in profile order after the regular game UI.
    pub fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| m.draw(ctx, snap))) {
                failed.push((id.clone(), payload));
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(&id, "draw", payload.as_ref());
        }
    }

    /// Draws enabled mods like [`Manager::draw`] and reports each callback's elapsed time. The timed path is for
    /// headless profiling only; the ordinary game loop uses [`Manager::draw`] and does not pay for clock reads.
    #[doc(hidden)]
    pub fn draw_timed(
        &mut self,
        ctx: &mut dyn DrawContext,
        snap: &WorldSnapshot,
        mut report: impl FnMut(&str, std::time::Duration),
    ) {
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            let start = std::time::Instant::now();
            let result = catch_unwind(AssertUnwindSafe(|| m.draw(ctx, snap)));
            report(id, start.elapsed());
            if let Err(payload) = result {
                failed.push((id.clone(), payload));
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(&id, "draw", payload.as_ref());
        }
    }


    /// The places of the enabled mods' panels for a `frame` x `hud` frame, by the pack's stacking rule
    /// ([`crate::layout::place_panels`], registry order): no two panels overlap and none leaves the frame.
    pub fn panels(&mut self, frame: (i32, i32), hud: i32) -> Vec<crate::overlay::PanelRect> {
        let mut specs = Vec::new();
        let mut failed = Vec::new();
        for entry in self.registry.iter() {
            let Some((_, m)) = self.active.iter_mut().find(|(id, _)| id == entry.info.id) else {
                continue;
            };
            match catch_unwind(AssertUnwindSafe(|| m.panel())) {
                Ok(Some(spec)) => specs.push((entry.info.id, spec)),
                Ok(None) => {}
                Err(payload) => failed.push((entry.info.id, payload)),
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(id, "panel", payload.as_ref());
        }
        crate::layout::place_panels(frame, hud, &specs)
    }


    /// At most one view-only request per frame, from the active mods in profile order (the first that answers
    /// wins; the street-camera mod's edge scrolling). Panics are logged and retire the mod like other callbacks.

    pub fn frame_request(&mut self, snap: &WorldSnapshot) -> Option<Request> {
        let mut request = None;
        let mut failed = Vec::new();
        for (id, m) in &mut self.active {
            match catch_unwind(AssertUnwindSafe(|| m.frame_request(snap))) {
                Ok(Some(r)) => { request = Some(r); break; }
                Ok(None) => {},
                Err(payload) => failed.push((id.clone(), payload)),
            }
        }
        for (id, payload) in failed {
            self.disable_after_panic(&id, "frame_request", payload.as_ref());
        }
        request
    }

    // -- manager screen (Ctrl+M) --

    pub fn is_screen_open(&self) -> bool {
        self.screen.open
    }

    pub fn open_screen(&mut self) {
        self.refresh_profiles();
        self.screen.open = true;
        self.screen.clamp(&self.registry);
        self.screen.focus_profile(&self.profile.name);
    }

    pub fn close_screen(&mut self) {
        self.screen.open = false;
    }

    pub fn toggle_screen(&mut self) {
        if self.screen.open {
            self.close_screen();
        } else {
            self.open_screen();
        }
    }

    /// Handles a key event for the screen. Returns true when the event was consumed (the screen is
    /// open and the game loop must not also process it).
    pub fn screen_input(&mut self, e: InputEvent) -> bool {
        if !self.screen.open {
            return false;
        }
        let InputEvent::Key { vk, ctrl, repeat } = e else {
            return true; // the open screen swallows clicks and wheel turns too
        };
        let action = self.screen.key(vk, ctrl, repeat, &self.registry, &self.profile, &self.profiles);
        match action {
            ScreenAction::None => {}
            ScreenAction::Toggle(i) => {
                if let Some(entry) = self.registry.get(i) {
                    let _ = self.toggle(entry.info.id);
                }
            }
            ScreenAction::MoveEntry(i, delta) => {
                if let Some(entry) = self.registry.get(i) {
                    let _ = self.move_entry(entry.info.id, delta);
                }
            }
            ScreenAction::CycleSetting(i, k, dir) => {
                if let Some(entry) = self.registry.get(i) {
                    if let Some(spec) = entry.info.settings.get(k) {
                        let cur = self.setting(entry.info.id, spec.key).unwrap_or("");
                        let next = spec.cycle(cur, dir);
                        let _ = self.set_setting(entry.info.id, spec.key, next);
                    }
                }
            }
            ScreenAction::SwitchProfile(i) => {
                if let Some(name) = self.profiles.get(i).cloned() {
                    let _ = self.switch_profile(&name);
                }
            }
            ScreenAction::CreateProfile => {
                let name = self.next_profile_name();
                let _ = self.create_profile(&name);
            }
            ScreenAction::Close => self.close_screen(),
        }
        self.screen.clamp(&self.registry);
        true
    }

    pub fn draw_screen(&mut self, ctx: &mut dyn DrawContext) {
        if self.screen.open {
            self.screen.draw(ctx, &self.registry, &self.profile, &self.profiles, &self.missing, &self.session_disabled);
        }
    }
}

/// The request a mod asked for during [`Manager::input`], for callers that only want the command.
pub fn take_request(r: InputResult) -> Option<Request> {
    r.request
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{ModInfo, SettingSpec};

    struct Noop;
    impl Mod for Noop {}

    static PANIC_POINT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
    fn panic_at(point: usize) {
        if PANIC_POINT.load(std::sync::atomic::Ordering::SeqCst) == point {
            panic!("intentional mod boundary panic");
        }
    }
    fn panic_ctor() -> Box<dyn Mod> {
        panic_at(0);
        Box::new(PanickingMod)
    }
    struct PanickingMod;
    impl Mod for PanickingMod {
        fn init(&mut self, _: &Settings) { panic_at(1); }
        fn input(&mut self, _: InputEvent) -> InputResult { panic_at(2); InputResult::NONE }
        fn draw(&mut self, _: &mut dyn DrawContext, _: &WorldSnapshot) { panic_at(3); }
        fn panel(&self) -> Option<crate::overlay::PanelSpec> { panic_at(9); None }
        fn frame_request(&mut self, _: &WorldSnapshot) -> Option<Request> { panic_at(8); None }
        fn settings_writes(&mut self) -> Vec<(String, String)> { panic_at(4); Vec::new() }
        fn wants_wheel(&self) -> bool { panic_at(5); false }
        fn is_modal(&self) -> bool { panic_at(6); false }
    }
    impl Drop for PanickingMod {
        fn drop(&mut self) { panic_at(7); }
    }

    fn noop_ctor() -> Box<dyn Mod> {
        Box::new(Noop)
    }

    fn reg(ids: &[&'static str]) -> Registry {
        let mut r = Registry::new();
        for id in ids {
            r.register(ModInfo { id, label: id, description: "", settings: &[] }, noop_ctor);
        }
        r
    }

    /// Settings reach a constructed mod only through its profile entry.
    #[test]
    fn panicking_mod_is_logged_not_rebuilt_and_disabled_for_the_session_at_every_boundary() {
        struct Ctx;
        impl DrawContext for Ctx {
            fn width(&self) -> i32 { 800 }
            fn height(&self) -> i32 { 600 }
            fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn text(&mut self, x: i32, _: i32, _: &str) -> i32 { x }
            fn text_width(&self, text: &str) -> i32 { text.len() as i32 }
        }
        let cases = [
            ("construct", 0usize), ("init", 1), ("input", 2), ("draw", 3),
            ("settings_writes", 4), ("wants_wheel", 5), ("is_modal", 6), ("drop", 7),
            ("frame_request", 8), ("panel", 9),
        ];
        for (phase, point) in cases {
            let dir = temp_dir();
            let mut registry = Registry::new();
            registry.register(ModInfo { id: "panic", label: "panic", description: "", settings: &[] }, panic_ctor);
            registry.register(ModInfo { id: "survivor", label: "survivor", description: "", settings: &[] }, noop_ctor);
            let mut profile = Profile::vanilla().renamed("panic-test");
            profile.set_enabled("panic", true);
            profile.set_enabled("survivor", true);
            PANIC_POINT.store(point, std::sync::atomic::Ordering::SeqCst);
            let mut manager = Manager::new(registry, profile, Some(dir.clone()));
            let mut ctx = Ctx;
            match phase {
                "input" | "settings_writes" => { manager.input(InputEvent::Key { vk: 65, ctrl: false, repeat: false }); }
                "draw" => manager.draw(&mut ctx, &WorldSnapshot::default()),
                "frame_request" => { manager.frame_request(&WorldSnapshot::default()); }
                "panel" => { manager.panels((800, 600), 0); }
                "wants_wheel" => { manager.wants_wheel(); }
                "is_modal" => { manager.is_modal(); }
                "drop" => { manager.reload(); }
                _ => {}
            }
            assert_eq!(manager.active_ids(), vec!["survivor".to_string()], "{phase} removes only the failing instance");
            assert!(manager.is_enabled("panic"), "{phase} leaves the saved profile preference unchanged");
            assert!(!manager.is_active("panic"), "{phase} is disabled for this session");
            assert!(manager.is_active("survivor"), "{phase} leaves other mods active");
            let notice = manager.notice().unwrap_or_else(|| panic!("{phase} has a visible notice"));
            assert!(!notice.contains('\n') && !notice.contains('\r'), "{phase} notice is one line");
            manager.reload();
            assert_eq!(manager.active_ids(), vec!["survivor".to_string()], "{phase} is not reconstructed after reload");
            assert!(manager.profile().entry("panic").unwrap().enabled, "the saved profile is not rewritten");
            let logs: Vec<_> = std::fs::read_dir(dir.join("crash-logs")).unwrap().filter_map(Result::ok).collect();
            assert_eq!(logs.len(), 1, "one crash log for {phase}");
            let report = std::fs::read_to_string(logs[0].path()).unwrap();
            assert!(report.contains("Mod: panic") && report.contains(&format!("Phase: {phase}")), "{report}");
            let _ = std::fs::remove_dir_all(dir);
        }
        PANIC_POINT.store(usize::MAX, std::sync::atomic::Ordering::SeqCst);
    }

    #[test]
    fn settings_are_handed_to_init() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static GOT: AtomicUsize = AtomicUsize::new(0);
        const SPECS: [SettingSpec; 1] = [SettingSpec { key: "slot", label: "slot", values: &["a", "b"], default: 0 }];
        struct S;
        impl Mod for S {
            fn init(&mut self, s: &Settings) {
                if s.get("slot").map(String::as_str) == Some("b") {
                    GOT.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
        let mut r = Registry::new();
        r.register(ModInfo { id: "probe", label: "probe", description: "", settings: &SPECS }, || Box::new(S));
        let mut p = Profile::vanilla().renamed("settings-test");
        p.set_enabled("probe", true);
        p.set_setting("probe", "slot", "b");
        let m = Manager::new(r, p, None);
        assert_eq!(m.active_ids(), vec!["probe".to_string()]);
        assert_eq!(GOT.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn reorder_is_explicit_and_stable() {
        let mut p = Profile::vanilla().renamed("order-test");
        for id in ["a", "b", "c"] {
            p.set_enabled(id, true);
        }
        let mut m = Manager::new(reg(&["a", "b", "c"]), p, None);
        assert_eq!(m.active_ids(), vec!["a", "b", "c"]);
        m.move_entry("c", -1).unwrap();
        assert_eq!(m.active_ids(), vec!["a", "c", "b"]);
        m.move_entry("a", 5).unwrap();
        assert_eq!(m.active_ids(), vec!["c", "b", "a"], "clamped to the end");
        m.move_entry("ghost", 1).unwrap();
        assert_eq!(m.active_ids(), vec!["c", "b", "a"], "an unknown id changes nothing");
    }

    #[test]
    fn setting_from_vanilla_creates_custom_and_persists() {
        let dir = temp_dir();
        let mut m = Manager::new(crate::default_registry(), Profile::vanilla(), Some(dir.clone()));
        m.set_setting("minimap", "scale", "3").unwrap();
        assert_eq!(m.profile_name(), CUSTOM);
        assert!(!dir.join("vanilla.toml").exists());
        let text = std::fs::read_to_string(dir.join("custom.toml")).unwrap();
        assert!(text.contains("[minimap]"));
        assert!(text.contains("scale = 3"));
        // A fresh manager from the same directory sees the setting.
        let p = profile::load(&dir, CUSTOM).unwrap();
        let m2 = Manager::new(crate::default_registry(), p, Some(dir.clone()));
        assert_eq!(m2.setting("minimap", "scale"), Some("3"));
        assert!(m2.is_enabled("minimap") == false, "a setting alone does not enable the mod");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn streetzoom_wheel_persists_per_profile_and_restores() {
        struct Ctx;
        impl crate::overlay::DrawContext for Ctx {
            fn width(&self) -> i32 { 800 }
            fn height(&self) -> i32 { 600 }
            fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn text(&mut self, x: i32, _: i32, _: &str) -> i32 { x }
            fn text_width(&self, _: &str) -> i32 { 0 }
        }

        let mut profile = Profile::vanilla().renamed("zoom-test");
        profile.set_enabled("streetzoom", true);
        profile.set_setting("streetzoom", "smooth_scale", "sharp");
        let mut manager = Manager::new(crate::default_registry(), profile, None);
        let mut snap = crate::overlay::WorldSnapshot::default();
        snap.view = crate::overlay::ViewKind::Street;
        snap.street = Some(crate::overlay::StreetCam { centre_tile: (40, 30), zoom_quarters: 4, pointer: None, client: (0, 0) });
        snap.street_view_tiles = Some((9, 6));
        manager.draw(&mut Ctx, &snap);
        assert_eq!(manager.input(InputEvent::Wheel { x: 200, y: 100, delta: 120 }).request, Some(Request::ZoomIn));
        assert_eq!(manager.setting("streetzoom", "zoom"), Some("5"));
        assert_eq!(manager.setting("streetzoom", "smooth_scale"), Some("sharp"));

        let mut resumed = Manager::new(crate::default_registry(), manager.profile().clone(), None);
        snap.street = Some(crate::overlay::StreetCam { centre_tile: (40, 30), zoom_quarters: 5, pointer: None, client: (0, 0) });
        snap.street_view_tiles = Some((7, 5));
        resumed.draw(&mut Ctx, &snap);
        assert_eq!(resumed.input(InputEvent::Key { vk: 0xBD, ctrl: false, repeat: false }).request, Some(Request::ZoomOut));
        assert_eq!(resumed.setting("streetzoom", "zoom"), Some("4"));
    }

    #[test]
    fn minimap_drag_place_is_clamped_and_persisted_through_manager_input() {
        struct Ctx;
        impl crate::overlay::DrawContext for Ctx {
            fn width(&self) -> i32 { 800 }
            fn height(&self) -> i32 { 600 }
            fn fill(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _colour: u32) {}
            fn rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _colour: u32) {}
            fn text(&mut self, x: i32, _y: i32, _text: &str) -> i32 { x }
            fn text_width(&self, _text: &str) -> i32 { 0 }
        }

        let dir = temp_dir();
        let mut manager = Manager::new(crate::default_registry(), Profile::vanilla(), Some(dir.clone()));
        manager.toggle("minimap").unwrap();
        let mut snap = crate::overlay::WorldSnapshot::default();
        snap.view = crate::overlay::ViewKind::Street;
        snap.street = Some(crate::overlay::StreetCam { centre_tile: (10, 10), zoom_quarters: 4, pointer: None, client: (0, 0) });
        snap.tiles = crate::overlay::TileGrid { w: 256, h: 256, kind: vec![0; 256 * 256], street_kind: vec![0; 256 * 256] };
        manager.draw(&mut Ctx, &snap);
        // The default panel is at (8,466), with a side of 126. Drag it past both frame edges.
        assert_eq!(manager.input(crate::overlay::InputEvent::Click { x: 20, y: 478, right: false }), crate::overlay::InputResult::CONSUMED);
        assert_eq!(manager.input(crate::overlay::InputEvent::MouseMove { x: 1000, y: -100, left: true }), crate::overlay::InputResult::CONSUMED);
        assert_eq!(manager.input(crate::overlay::InputEvent::Release { x: 1000, y: -100 }), crate::overlay::InputResult::CONSUMED);
        assert_eq!(manager.setting("minimap", "x"), Some("674"));
        assert_eq!(manager.setting("minimap", "y"), Some("0"));

        let saved = std::fs::read_to_string(dir.join("custom.toml")).unwrap();
        assert!(saved.contains("x = 674") && saved.contains("y = 0"), "drag writes clamped position: {saved}");
        let loaded = profile::load(&dir, CUSTOM).unwrap();
        let reopened = Manager::new(crate::default_registry(), loaded, Some(dir.clone()));
        assert_eq!(reopened.setting("minimap", "x"), Some("674"));
        assert_eq!(reopened.setting("minimap", "y"), Some("0"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_and_create_profiles() {
        let dir = temp_dir();
        let mut m = Manager::new(crate::default_registry(), Profile::vanilla(), Some(dir.clone()));
        assert_eq!(m.profiles(), &["vanilla".to_string()]);
        assert_eq!(m.next_profile_name(), CUSTOM);
        m.create_profile(CUSTOM).unwrap();
        assert_eq!(m.profile_name(), CUSTOM);
        assert!(dir.join("custom.toml").exists());
        assert_eq!(m.profiles(), &["vanilla".to_string(), CUSTOM.to_string()]);
        // Switching back to vanilla loads the empty baseline; a missing profile falls back to vanilla.
        m.switch_profile(VANILLA).unwrap();
        assert_eq!(m.profile_name(), VANILLA);
        m.switch_profile("nope").unwrap();
        assert_eq!(m.profile_name(), VANILLA);
        // A second creation gets the next free name, and an existing one is refused.
        m.switch_profile(CUSTOM).unwrap();
        assert_eq!(m.next_profile_name(), "custom2");
        assert!(m.create_profile(CUSTOM).is_err());
        assert!(m.create_profile("../evil").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir()
            .join(format!("opengoc-mods-manager-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
