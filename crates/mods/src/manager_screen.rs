// SPDX-License-Identifier: GPL-3.0-or-later
//! The Ctrl+M manager screen. Owned and drawn by the layer (not a gameplay mod, not in the registry).
//! First slice: list the registered mods and enable / disable them. This slice adds the profile pane
//! (list / switch / create), explicit entry reordering and the per-mod settings rows (the values come
//! from the profile entry, so the screen edits the same file the layer reads).

use std::collections::BTreeSet;

use crate::overlay::DrawContext;
use crate::profile::{Profile, VANILLA};
use crate::registry::Registry;

// The screen's own colours (plain, layer-owned; no game palette values). Text is drawn in the
// context's own ink (the layer does not pick per-run text colours in this slice).
const BG: u32 = 0x1c1c20;
const PANEL: u32 = 0x2a2a30;
const EDGE: u32 = 0x606068;
const CURSOR: u32 = 0x404060;
const RULE: u32 = 0x606068;

/// Which pane has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Profiles,
    Mods,
}

/// One row of the mods pane: a mod, or one of its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Mod(usize),
    Setting(usize, usize),
}

/// The mods pane's rows in registry order: each mod, then its settings rows.
pub fn rows(registry: &Registry) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, e) in registry.iter().enumerate() {
        out.push(Row::Mod(i));
        for k in 0..e.info.settings.len() {
            out.push(Row::Setting(i, k));
        }
    }
    out
}

/// What a key on the open screen decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenAction {
    None,
    /// Enable / disable registry entry `i`.
    Toggle(usize),
    /// Move registry entry `i`'s profile entry `delta` places in the activation order.
    MoveEntry(usize, i32),
    /// Cycle setting `k` of registry entry `i` by `dir`.
    CycleSetting(usize, usize, i32),
    /// Switch to the profile at this index of the list the screen was drawn with.
    SwitchProfile(usize),
    /// Create a profile under the manager's next free name and switch to it.
    CreateProfile,
    Close,
}

/// The manager screen state.
#[derive(Debug, Clone, Default)]
pub struct ManagerScreen {
    pub open: bool,
    pane: Pane,
    /// The mods pane's row cursor (an index into [`rows`]).
    cursor: usize,
    /// The profiles pane's cursor.
    profile_cursor: usize,
}

impl Default for Pane {
    fn default() -> Self {
        Pane::Mods
    }
}

impl ManagerScreen {
    pub fn new() -> ManagerScreen {
        ManagerScreen { open: false, pane: Pane::Mods, cursor: 0, profile_cursor: 0 }
    }

    #[cfg(test)]
    pub fn pane(&self) -> Pane {
        self.pane
    }

    #[cfg(test)]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    #[cfg(test)]
    pub fn profile_cursor(&self) -> usize {
        self.profile_cursor
    }

    /// Keeps the mods cursor within its rows (call when the list size changes). The profiles cursor is
    /// clamped where the screen is drawn, against the list the manager holds.
    pub fn clamp(&mut self, registry: &Registry) {
        let n = rows(registry).len();
        self.cursor = if n == 0 { 0 } else { self.cursor.min(n - 1) };
    }

    /// Puts the profiles cursor on the current profile's row.
    pub fn focus_profile(&mut self, name: &str) {
        self.profile_cursor = usize::from(name != VANILLA);
    }

    /// Clamps the profiles cursor to a list of `n` names, keeping it on `current` when possible.
    fn clamp_profiles(&mut self, names: &[String], current: &str) {
        if names.is_empty() {
            self.profile_cursor = 0;
            return;
        }
        if let Some(i) = names.iter().position(|n| n == current) {
            if self.profile_cursor >= names.len() {
                self.profile_cursor = i;
            }
        }
        self.profile_cursor = self.profile_cursor.min(names.len() - 1);
    }

    /// Handles a key while the screen is open. Returns the action; the caller performs it (the screen
    /// itself only moves its cursors).
    pub fn key(
        &mut self,
        vk: u32,
        ctrl: bool,
        repeat: bool,
        registry: &Registry,
        profile: &Profile,
        profiles: &[String],
    ) -> ScreenAction {
        if repeat {
            return ScreenAction::None;
        }
        // Ctrl+M closes it again (vk 0x4D with Ctrl).
        if ctrl && (vk & 0xFFFF) == 0x4D {
            return ScreenAction::Close;
        }
        self.clamp_profiles(profiles, &profile.name);
        match vk & 0xFFFF {
            0x1B => ScreenAction::Close,
            0x09 => {
                self.pane = match self.pane {
                    Pane::Mods => Pane::Profiles,
                    Pane::Profiles => Pane::Mods,
                };
                ScreenAction::None
            }
            _ => match self.pane {
                Pane::Profiles => self.key_profiles(vk & 0xFFFF, profiles),
                Pane::Mods => self.key_mods(vk & 0xFFFF, registry),
            },
        }
    }

    fn key_profiles(&mut self, vk: u32, profiles: &[String]) -> ScreenAction {
        match vk {
            0x26 => {
                self.profile_cursor = self.profile_cursor.saturating_sub(1);
                ScreenAction::None
            }
            0x28 => {
                if !profiles.is_empty() {
                    self.profile_cursor = (self.profile_cursor + 1).min(profiles.len() - 1);
                }
                ScreenAction::None
            }
            0x0D | 0x20 => ScreenAction::SwitchProfile(self.profile_cursor),
            0x4E => ScreenAction::CreateProfile,
            _ => ScreenAction::None,
        }
    }

    fn key_mods(&mut self, vk: u32, registry: &Registry) -> ScreenAction {
        let rows = rows(registry);
        let row = rows.get(self.cursor).copied();
        match vk {
            0x26 => {
                self.cursor = self.cursor.saturating_sub(1);
                ScreenAction::None
            }
            0x28 => {
                if !rows.is_empty() {
                    self.cursor = (self.cursor + 1).min(rows.len() - 1);
                }
                ScreenAction::None
            }
            // PgUp / PgDn: move the selected mod's entry in the activation order (explicit reordering).
            0x21 => match row {
                Some(Row::Mod(i)) => ScreenAction::MoveEntry(i, -1),
                _ => ScreenAction::None,
            },
            0x22 => match row {
                Some(Row::Mod(i)) => ScreenAction::MoveEntry(i, 1),
                _ => ScreenAction::None,
            },
            // Enter / Space: toggle a mod; advance a setting.
            0x0D | 0x20 => match row {
                Some(Row::Mod(i)) => ScreenAction::Toggle(i),
                Some(Row::Setting(i, k)) => ScreenAction::CycleSetting(i, k, 1),
                None => ScreenAction::None,
            },
            // Left / Right: cycle the setting under the cursor (no function on a mod row).
            0x25 => match row {
                Some(Row::Setting(i, k)) => ScreenAction::CycleSetting(i, k, -1),
                _ => ScreenAction::None,
            },
            0x27 => match row {
                Some(Row::Setting(i, k)) => ScreenAction::CycleSetting(i, k, 1),
                _ => ScreenAction::None,
            },
            _ => ScreenAction::None,
        }
    }

    /// `[x]` / `[ ]` of a registry entry's profile state.
    fn mark(profile: &Profile, id: &str) -> &'static str {
        if profile.entry(id).map_or(false, |e| e.enabled) {
            "[x]"
        } else {
            "[ ]"
        }
    }

    pub fn draw(
        &self,
        ctx: &mut dyn DrawContext,
        registry: &Registry,
        profile: &Profile,
        profiles: &[String],
        missing: &[String],
        session_disabled: &BTreeSet<String>,
    ) {
        let w = ctx.width();
        let h = ctx.height();
        if w <= 0 || h <= 0 {
            return;
        }
        let (pw, ph) = (560, 340);
        let (px, py) = ((w - pw) / 2, (h - ph) / 2);
        ctx.fill(0, 0, w, h, BG);
        ctx.fill(px, py, pw, ph, PANEL);
        ctx.rect(px, py, pw, ph, EDGE);

        let title = format!("Mod manager - profile \"{}\"", profile.name);
        ctx.text(px + 12, py + 10, &title);
        ctx.fill(px + 8, py + 30, pw - 16, 1, RULE);

        // Left pane: the profiles that have a file (vanilla first).
        let lx = px + 10;
        let ly = py + 40;
        let lw = 150;
        let pane_title = if self.pane == Pane::Profiles { "Profiles *" } else { "Profiles" };
        ctx.text(lx, ly, pane_title);
        for (i, name) in profiles.iter().enumerate() {
            let y = ly + 18 + i as i32 * 16;
            if y > py + ph - 60 {
                break;
            }
            if i == self.profile_cursor && self.pane == Pane::Profiles {
                ctx.fill(lx - 4, y - 2, lw, 16, CURSOR);
            }
            let cur = if *name == profile.name { "*" } else { " " };
            ctx.text(lx, y, &format!("{cur} {name}"));
        }
        ctx.fill(px + 164, py + 38, 1, ph - 76, RULE);

        // Right pane: the mods, each followed by its settings rows.
        let rx = px + 172;
        let ry = py + 40;
        let pane_title = if self.pane == Pane::Mods { "Mods *" } else { "Mods" };
        ctx.text(rx, ry, pane_title);
        let rows = rows(registry);
        for (n, row) in rows.iter().enumerate() {
            let y = ry + 18 + n as i32 * 16;
            if y > py + ph - 40 {
                break;
            }
            if n == self.cursor && self.pane == Pane::Mods {
                ctx.fill(rx - 4, y - 2, pw - 180, 16, CURSOR);
            }
            match *row {
                Row::Mod(i) => {
                    let Some(e) = registry.get(i) else { continue };
                    let sx = ctx.text(rx, y, Self::mark(profile, e.info.id));
                    let order = profile.entries.iter().filter(|x| x.enabled).position(|x| x.id == e.info.id);
                    let order = order.map(|o| format!("{}. ", o + 1)).unwrap_or_default();
                    let panic_note = if session_disabled.contains(e.info.id) { " [disabled: panic]" } else { "" };
                    ctx.text(sx + 6, y, &format!("{order}{}{panic_note}", e.info.label));
                }
                Row::Setting(i, k) => {
                    let Some(e) = registry.get(i) else { continue };
                    let Some(spec) = e.info.settings.get(k) else { continue };
                    let cur = spec.resolve(profile.entry(e.info.id).map(|x| &x.settings).unwrap_or(&Default::default()));
                    ctx.text(rx + 18, y, &format!("{}: {}", spec.label, cur));
                }
            }
        }
        for (i, id) in missing.iter().enumerate() {
            let y = py + ph - 56 - i as i32 * 14;
            ctx.text(rx, y, &format!("(missing mod: {id})"));
        }

        ctx.fill(px + 8, py + ph - 32, pw - 16, 1, RULE);
        let help = if self.pane == Pane::Profiles {
            "Tab pane - Up / Down profile - Enter switch - N new profile - Esc close"
        } else {
            "Tab pane - Up / Down - Enter toggle/next - </> setting - PgUp/PgDn reorder - Esc close"
        };
        ctx.text(px + 12, py + ph - 24, help);
        ctx.text(px + 12, py + ph - 12, DIM_TEXT);
    }
}

/// The one dim line at the panel's bottom edge (the layer's own note).
const DIM_TEXT: &str = "Settings are saved in the profile file; a disabled mod is never constructed or drawn.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{DrawContext, Settings};
    use crate::registry::{ModInfo, SettingSpec};

    const SPECS: [SettingSpec; 1] =
        [SettingSpec { key: "scale", label: "scale", values: &["1", "2"], default: 0 }];

    fn registry() -> Registry {
        let mut r = Registry::new();
        r.register(ModInfo { id: "a", label: "A", description: "", settings: &SPECS }, || Box::new(Nop));
        r.register(ModInfo { id: "b", label: "B", description: "", settings: &[] }, || Box::new(Nop));
        r
    }

    struct Nop;
    impl crate::overlay::Mod for Nop {}

    fn profiles() -> Vec<String> {
        vec!["vanilla".to_string(), "custom".to_string()]
    }

    fn key(s: &mut ManagerScreen, vk: u32) -> ScreenAction {
        s.key(vk, false, false, &registry(), &Profile::vanilla(), &profiles())
    }

    #[test]
    fn rows_are_mods_then_their_settings() {
        let r = registry();
        assert_eq!(rows(&r), vec![Row::Mod(0), Row::Setting(0, 0), Row::Mod(1)]);
    }

    #[test]
    fn mods_pane_toggles_and_cycles() {
        let mut s = ManagerScreen::new();
        s.open = true;
        assert_eq!(key(&mut s, 0x0D), ScreenAction::Toggle(0), "Enter on the first mod");
        assert_eq!(key(&mut s, 0x28), ScreenAction::None, "Down to its setting");
        assert_eq!(s.cursor(), 1);
        assert_eq!(key(&mut s, 0x27), ScreenAction::CycleSetting(0, 0, 1));
        assert_eq!(key(&mut s, 0x25), ScreenAction::CycleSetting(0, 0, -1));
        assert_eq!(key(&mut s, 0x28), ScreenAction::None, "Down to the second mod");
        assert_eq!(key(&mut s, 0x0D), ScreenAction::Toggle(1));
        assert_eq!(key(&mut s, 0x28), ScreenAction::None, "clamped at the last row");
        assert_eq!(key(&mut s, 0x21), ScreenAction::MoveEntry(1, -1), "PgUp reorders the entry");
    }

    #[test]
    fn profiles_pane_switches_and_creates() {
        let mut s = ManagerScreen::new();
        s.open = true;
        assert_eq!(key(&mut s, 0x09), ScreenAction::None, "Tab to the profiles pane");
        assert_eq!(s.pane(), Pane::Profiles);
        assert_eq!(key(&mut s, 0x28), ScreenAction::None, "Down to \"custom\"");
        assert_eq!(key(&mut s, 0x0D), ScreenAction::SwitchProfile(1));
        assert_eq!(key(&mut s, 0x4E), ScreenAction::CreateProfile);
        assert_eq!(key(&mut s, 0x1B), ScreenAction::Close);
    }

    #[test]
    fn cursor_focus_follows_the_current_profile() {
        let mut s = ManagerScreen::new();
        s.focus_profile("custom");
        assert_eq!(s.profile_cursor(), 1);
        s.focus_profile("vanilla");
        assert_eq!(s.profile_cursor(), 0);
    }

    #[test]
    fn draws_without_a_window() {
        let mut s = ManagerScreen::new();
        s.open = true;
        let mut p = Profile::vanilla();
        p.set_enabled("a", true);
        p.set_setting("a", "scale", "2");
        let mut ctx = MockCtx::default();
        let mut disabled = BTreeSet::new();
        disabled.insert("a".to_string());
        s.draw(&mut ctx, &registry(), &p, &profiles(), &["ghost".to_string()], &disabled);
        assert!(ctx.calls.iter().any(|c| c.ends_with("[x]")), "enabled mark: {:?}", ctx.calls);
        assert!(ctx.calls.iter().any(|c| c.contains("1. A [disabled: panic]")), "activation order and panic state: {:?}", ctx.calls);
        assert!(ctx.calls.iter().any(|c| c.contains("scale: 2")));
        assert!(ctx.calls.iter().any(|c| c.contains("missing mod: ghost")));
        let _ = Settings::new();
    }

    #[derive(Default)]
    struct MockCtx {
        calls: Vec<String>,
    }
    impl DrawContext for MockCtx {
        fn width(&self) -> i32 {
            800
        }
        fn height(&self) -> i32 {
            600
        }
        fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
            self.calls.push(format!("fill {x},{y} {w}x{h}"));
        }
        fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
            self.calls.push(format!("rect {x},{y} {w}x{h}"));
        }
        fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
            self.calls.push(format!("text {x},{y} {s}"));
            x + s.len() as i32
        }
        fn text_width(&self, s: &str) -> i32 {
            s.len() as i32
        }
    }
}
