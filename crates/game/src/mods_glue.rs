// SPDX-License-Identifier: GPL-3.0-or-later
//! The bridge between the game loop and the mod layer (compiled only with the `mods` feature).
//!
//! This module is the only code that touches both `game` internals and `mods`. It:
//! - loads the profile (default `vanilla`; missing / invalid falls back to `vanilla`),
//! - owns the `mods::Manager`,
//! - builds the [`mods::WorldSnapshot`] from the session and the street projection (only when a mod is
//!   enabled): the street/plan cameras, the actor list, the copied tile grid, the hovered actor, and the
//!   install's own weapon labels,
//! - adapts the game's 32-bit frame buffer to the draw-only [`mods::DrawContext`],
//! - hands the loop the mods' input decisions: a key/click/wheel is dispatched to the enabled mods only
//!   when the manager screen is closed, and a mod's [`mods::Request`] is left here for the loop to run
//!   through its ordinary command path ([`take_requests`]).
//!
//! Environment overrides (for checks / tests; the user's real config is never touched by tests):
//! - `OPEN_GOC_MODS_DIR` = the profiles directory,
//! - `OPEN_GOC_MODS_PROFILE` = the selected profile name.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::Ui;
use mods::{
    DrawContext, HostEvent, Hotkey, InputEvent, Manager, PlanCam, Profile, Request, StreetCam, TileGrid, ViewKind, WorldSnapshot,
};

struct Glue {
    manager: Manager,
    /// The commands the mods asked for since the loop last ran them, in order: a fast wheel or a key burst
    /// can make several before one frame's dispatch (they must all run, not just the last).
    requests: std::collections::VecDeque<Request>,
}

thread_local! {
    static GLUE: RefCell<Option<Glue>> = const { RefCell::new(None) };
}

fn env_dir() -> PathBuf {
    std::env::var_os("OPEN_GOC_MODS_DIR").map(PathBuf::from).unwrap_or_else(mods::profiles_dir)
}

fn env_profile() -> String {
    std::env::var("OPEN_GOC_MODS_PROFILE").unwrap_or_else(|_| mods::VANILLA.to_string())
}

fn init() {
    GLUE.with(|g| {
        if g.borrow().is_some() {
            return;
        }
        let dir = env_dir();
        let name = env_profile();
        // Missing or invalid profile falls back to vanilla, never to anything enabled.
        let profile = mods::profile::load(&dir, &name).unwrap_or_else(Profile::vanilla);
        let manager = Manager::new(mods::default_registry(), profile, Some(dir));
        if std::env::var_os("OPEN_GOC_MODS_DEBUG").is_some() {
            eprintln!("mods: profile \"{}\" active {:?} missing {:?}", manager.profile_name(), manager.active_ids(), manager.missing_ids());
        }
        *g.borrow_mut() = Some(Glue { manager, requests: std::collections::VecDeque::new() });
    });
}

/// Called once from `main` after the edition is settled.
pub fn init_once() {
    init();
}

/// The install's own weapon labels, indexed by the hood's weapon kind.
///
/// The original's tables name each weapon in the comment line above its row (`Data\Hit Table`, the first
/// table line of every row: the tokenizer skips `#` lines, so the names are the install's text, not the
/// game's data). The game maps a carried kind to the row its shots use (`sim::combat::gun_row`), so the
/// label of `kind` is that row's comment. Missing text, a parse problem, a row the mapping does not name
/// or an unnamed row: `None` for that kind (the mod then shows the plain number). Read once, at run time,
/// from the player's install; nothing is copied into the repo.
fn weapon_labels() -> Option<Arc<Vec<Option<String>>>> {
    static LABELS: OnceLock<Option<Arc<Vec<Option<String>>>>> = OnceLock::new();
    LABELS
        .get_or_init(|| {
            let g = crate::org_art::game_dir()?;
            // the same source the simulation's table came from (the pack's file when the pack supplies one)
            let (text, _from_pack) = formats::tables::hit_table_text(g).ok()?;
            // The rows as the game parses them: the labels are aligned with this list.
            let table = formats::tables::combat::WeaponTable::parse(&text).ok()?;
            let names = hit_table_labels(&text)?;
            if names.len() != table.rows.len() {
                return None;
            }
            let mut by_kind: Vec<Option<String>> = vec![None; 13];
            for kind in 0..=12u8 {
                if let Some(row) = sim::combat::gun_row(kind) {
                    by_kind[usize::from(kind)] = names.get(row).cloned().flatten();
                }
            }
            Some(Arc::new(by_kind))
        })
        .clone()
}

/// The comment line above each row of a `Hit Table` text (blank and `#` lines are the game tokenizer's
/// comments), in row order. `None` when the text is not the expected shape (then no label is shown).
fn hit_table_labels(text: &[u8]) -> Option<Vec<Option<String>>> {
    enum Phase {
        Count,
        Len,
        Data { len: i32, got: i32 },
    }
    fn clean(b: &[u8]) -> Option<String> {
        let s: String = b.iter().map(|&c| if (0x20..=0x7E).contains(&c) { c as char } else { ' ' }).collect();
        let s = s.trim().to_string();
        (!s.is_empty() && s.len() <= 40).then_some(s)
    }
    let mut out: Vec<Option<String>> = Vec::new();
    let mut pending: Option<String> = None;
    let mut phase = Phase::Count;
    for raw in text.split(|&b| b == b'\n') {
        let line: Vec<u8> = raw.iter().copied().filter(|&c| c != b'\r').collect();
        let trimmed = line.strip_prefix(b"#".as_slice());
        if let Some(rest) = trimmed {
            if let Some(s) = clean(rest) {
                pending = Some(s);
            }
            continue;
        }
        let tokens: Vec<&[u8]> = line
            .split(|c| matches!(c, b' ' | b'\t'))
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        match phase {
            Phase::Count => {
                if tokens.len() != 1 {
                    return None;
                }
                std::str::from_utf8(tokens[0]).ok()?.parse::<i32>().ok()?;
                pending = None;
                phase = Phase::Len;
            }
            Phase::Len => {
                if tokens.len() != 1 {
                    return None;
                }
                let len = std::str::from_utf8(tokens[0]).ok()?.parse::<i32>().ok()?;
                if len < 0 {
                    return None;
                }
                out.push(pending.take());
                phase = if len == 0 { Phase::Len } else { Phase::Data { len, got: 0 } };
            }
            Phase::Data { len, got: mut have } => {
                let mut done = false;
                for t in tokens {
                    std::str::from_utf8(t).ok()?.parse::<i32>().ok()?;
                    have += 1;
                    if have >= len {
                        done = true;
                        break;
                    }
                }
                phase = if done { Phase::Len } else { Phase::Data { len, got: have } };
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Handles a key event. Returns true when the layer consumed it (manager screen open, Ctrl+M toggled, or
/// an enabled mod took it). A mod's requests are kept for [`take_requests`].
pub fn key(k: u32) -> bool {
    init();
    let vk = k & 0xFFFF;
    let ctrl = k & platform::KEY_CTRL != 0;
    let repeat = k & platform::KEY_REPEAT != 0;
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        if glue.manager.is_screen_open() {
            return glue.manager.screen_input(InputEvent::Key { vk, ctrl, repeat });
        }
        if ctrl && vk == 0x4D && !repeat {
            glue.manager.open_screen();
            return true;
        }
        let r = glue.manager.input(InputEvent::Key { vk, ctrl, repeat });
        if let Some(req) = r.request {
            glue.requests.push_back(req);
        }
        r.consumed
    })
}

/// A mouse-wheel turn at frame point (`fx`, `fy`): dispatched to the enabled mods (the Fan edition's own
/// street zoom is handled by the loop before this, so the two never run together). True when taken.
pub fn wheel(delta: i32, (fx, fy): (i32, i32)) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        if glue.manager.is_screen_open() {
            return true; // the open manager screen swallows wheel turns too
        }
        let r = glue.manager.input(InputEvent::Wheel { x: fx, y: fy, delta });
        if let Some(req) = r.request {
            glue.requests.push_back(req);
        }
        r.consumed
    })
}

/// A left press at frame point (`fx`, `fy`): a mod may take it — the minimap's panel grabs the drag, so the
/// street under it gets no selection and no order. True when a mod took the press (the loop must not run its
/// own click path, and must not set `ui.left_held`).
pub fn pointer_click((fx, fy): (i32, i32)) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        if glue.manager.is_screen_open() {
            return true; // the open manager screen swallows presses
        }
        let r = glue.manager.input(InputEvent::Click { x: fx, y: fy, right: false });
        if let Some(req) = r.request {
            glue.requests.push_back(req);
        }
        r.consumed
    })
}

/// A right press on an enabled mod panel (the HUD) must not clear the map selection behind it.
/// Original popup/right-button controls are tested by the game first; the clock is not in the panel.
pub fn pointer_right((fx, fy): (i32, i32)) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        let r = glue.manager.input(InputEvent::Click { x: fx, y: fy, right: true });
        if let Some(req) = r.request { glue.requests.push_back(req); }
        r.consumed
    })
}

/// The pointer moved (with whether the left button is held): a mod that owns the press follows it. True when
/// a mod took the move (the loop's own drags must not run then).
pub fn pointer_move((fx, fy): (i32, i32), left: bool) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        glue.manager.input(InputEvent::MouseMove { x: fx, y: fy, left }).consumed
    })
}

/// The middle button pressed (`held`) or released at frame point (`fx`, `fy`): the street-camera mod's drag.
/// True when a mod took it (the loop's own drags must not run then).
pub fn middle_button((fx, fy): (i32, i32), held: bool) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        if glue.manager.is_screen_open() {
            return true;
        }
        let r = glue.manager.input(InputEvent::MiddleDrag { x: fx, y: fy, held });
        if let Some(req) = r.request {
            glue.requests.push_back(req);
        }
        r.consumed
    })
}

/// The left button was released at frame point (`fx`, `fy`): a mod that owns the press takes it (the minimap
/// ends its drag and writes the place it was left at). True when a mod took the release.
pub fn pointer_release((fx, fy): (i32, i32)) -> bool {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return false };
        if glue.manager.is_screen_open() {
            return true;
        }
        let r = glue.manager.input(InputEvent::Release { x: fx, y: fy });
        if let Some(req) = r.request {
            glue.requests.push_back(req);
        }
        r.consumed
    })
}

/// Whether a layer overlay (manager screen or a modal mod) is up, so the loop swallows clicks and chars.
pub fn blocks_input() -> bool {
    GLUE.with(|g| {
        g.borrow_mut().as_mut().is_some_and(|glue| glue.manager.is_screen_open() || glue.manager.is_modal())
    })
}

/// Whether an enabled mod wants mouse-wheel events (the loop then asks the platform for them).
pub fn wants_wheel() -> bool {
    init();
    GLUE.with(|g| g.borrow_mut().as_mut().is_some_and(|glue| glue.manager.wants_wheel()))
}

/// Whether this profile docks the clock and shows the bottom HUD. The vanilla profile never does.
pub fn hud_active() -> bool {
    GLUE.with(|g| g.borrow().as_ref().is_some_and(|g| g.manager.is_active("bottomhud")))
}

/// The saved zoom for the enabled street-zoom mod, if this profile has used it before.
pub fn stored_street_zoom() -> Option<i32> {
    init();
    GLUE.with(|g| {
        let g = g.borrow();
        let manager = &g.as_ref()?.manager;
        if !manager.is_active("streetzoom") {
            return None;
        }
        let q = manager.setting("streetzoom", "zoom")?.parse::<i32>().ok()?;
        crate::street_ui::ZOOM_STEPS.contains(&q).then_some(q)
    })
}

/// The enabled street-zoom mod's fractional sampling preference. The default is smooth, matching the
/// normal display setting's smooth default; `None` means the mod is disabled and the renderer stays unchanged.
pub fn street_zoom_smooth() -> Option<bool> {
    init();
    GLUE.with(|g| {
        let g = g.borrow();
        let manager = &g.as_ref()?.manager;
        if !manager.is_active("streetzoom") {
            return None;
        }
        Some(manager.setting("streetzoom", "smooth_scale") != Some("sharp"))
    })
}

/// Persist the zoom requested through any mod command when Street zoom is active (including palette commands).
pub fn remember_street_zoom(q: i32) {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(manager) = g.as_mut().map(|glue| &mut glue.manager) else { return };
        if !manager.is_active("streetzoom") {
            return;
        }
        let value = q.to_string();
        if manager.setting("streetzoom", "zoom") == Some(value.as_str()) {
            return;
        }
        let _ = manager.set_setting("streetzoom", "zoom", &value);
    });
}

/// Ask enabled mods for save-time host operations. Disabled mods are never called.
pub fn before_save() -> Vec<Request> {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return Vec::new() };
        if !glue.manager.is_active("savebackup") { return Vec::new(); }
        glue.manager.event(HostEvent::BeforeSave)
    })
}

fn game_hotkeys() -> Vec<Hotkey> {
    [
        ("Arrows", "Scroll the current map"), ("H", "Centre on headquarters"),
        ("P", "Pause or resume"), ("+ / -", "Change game speed"), ("E", "Skip to week end"),
        ("Enter", "Close week-end box"), ("Insert", "Switch Street / City Plan"),
        ("O", "Open organiser"), ("D", "Toggle people dots"), ("T / L", "Territory / land overlay"),
        ("Esc", "Close / back"), ("F9 (Fan)", "Toggle Street / organiser zoom"),
        ("F11 / Alt+Enter", "Toggle fullscreen"), ("Ctrl+F11", "Display scaling"),
        ("Shift+F11", "Presentation filter"),
    ].into_iter().map(|(keys, description)| Hotkey { keys, description }).collect()
}

/// The commands the mods asked for since the last call, in order (run by the loop's command path).
pub fn take_requests() -> Vec<Request> {
    GLUE.with(|g| g.borrow_mut().as_mut().map(|glue| glue.requests.drain(..).collect()).unwrap_or_default())
}

/// The post-frame draw hook: builds the snapshot only when a mod is enabled, then draws the mods and
/// (when open) the manager screen, before presentation. Zero cost when no mod is enabled and the screen
/// is closed: no snapshot, no calls. `mouse` is the last frame point (the hovered actor comes from the
/// street view's own person hit test at that point).
pub fn draw(f: &mut Frame, art: &Art, s: &Session, ui: &mut Ui, mouse: (i32, i32)) {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return };
        let has_mods = !glue.manager.active_ids().is_empty();
        let screen = glue.manager.is_screen_open();
        let notice = glue.manager.notice().is_some();
        if !has_mods && !screen && !notice {
            return;
        }
        f.reset_clip();
        let (frame_w, frame_h) = (f.w, f.h);
        let mut ctx = GfxCtx { f, art };
        if has_mods {
            let mut snap = build_snapshot(
                s,
                ui,
                mouse,
                glue.manager.is_active("bottomhud"),
                glue.manager.is_active("minimap"),
                glue.manager.is_active("economy"),
                glue.manager.is_active("eventlog"),

            );
            let hud = if glue.manager.is_enabled("bottomhud") { mods::HUD_HEIGHT } else { 0 };
            snap.panels = glue.manager.panels((frame_w, frame_h), hud);
            snap.hotkeys = game_hotkeys();
            snap.hotkeys.extend(glue.manager.hotkeys());
            glue.manager.draw(&mut ctx, &snap);
            // the per-frame requests (the street-camera mod's edge scrolling): only enabled mods are asked
            if let Some(req) = glue.manager.frame_request(&snap) {
                glue.requests.push_back(req);
            }
        }
        glue.manager.draw_screen(&mut ctx);
        let reserved = if glue.manager.is_active("bottomhud") { mods::HUD_HEIGHT } else { 0 };
        glue.manager.draw_notice(&mut ctx, reserved);
    });
}

/// The headless `--png --view street` path draws its own street view, not the loop's `ui.street`: it hands
/// that view in here so the mods draw over the same picture (the manager screen is closed in a headless
/// run). Same snapshot shape as [`draw`]; nothing is built when no mod is enabled.
pub fn draw_over_street(
    f: &mut Frame,
    art: &Art,
    s: &Session,
    st: &crate::street_ui::Street,
    selected: &[sim::world::ObjId],
    mouse: (i32, i32),
) {
    draw_over_street_with_timing(f, art, s, st, selected, mouse, None);
}

#[cfg(test)]
pub(crate) fn draw_over_street_timed(
    f: &mut Frame,
    art: &Art,
    s: &Session,
    st: &crate::street_ui::Street,
    selected: &[sim::world::ObjId],
    mouse: (i32, i32),
    report: &mut dyn FnMut(&str, std::time::Duration),
) {
    draw_over_street_with_timing(f, art, s, st, selected, mouse, Some(report));
}

fn draw_over_street_with_timing(
    f: &mut Frame,
    art: &Art,
    s: &Session,
    st: &crate::street_ui::Street,
    selected: &[sim::world::ObjId],
    mouse: (i32, i32),
    mut report: Option<&mut dyn FnMut(&str, std::time::Duration)>,
) {
    init();
    GLUE.with(|g| {
        let mut g = g.borrow_mut();
        let Some(glue) = g.as_mut() else { return };
        let has_mods = !glue.manager.active_ids().is_empty();
        if !has_mods && !glue.manager.is_screen_open() && glue.manager.notice().is_none() {
            return;
        }
        let mut snap = if has_mods { snapshot_over_street(s, st, selected, mouse) } else { WorldSnapshot::default() };
        if has_mods && glue.manager.is_active("economy") {
            snap.economy = player_economy(s);
        }
        if has_mods && glue.manager.is_active("eventlog") {
            snap.events = recent_events(s);
        }
        // the pack's panel places (no overlaps, inside the frame)
        let hud = if glue.manager.is_active("bottomhud") { mods::HUD_HEIGHT } else { 0 };
        snap.panels = glue.manager.panels((f.w, f.h), hud);
        snap.hotkeys = game_hotkeys();
        snap.hotkeys.extend(glue.manager.hotkeys());
        if has_mods && glue.manager.is_active("bottomhud") {

            snap.reserved_bottom = mods::HUD_HEIGHT;
            fill_hud_focus(&mut snap, s, selected.first().map(|id| id.0));
            if let Some(id) = snap.focus_id {
                snap.focus_status = Some(crate::person_popup::status_text(s, &st.map.map, sim::world::ObjId(id)));
            }
        }
        if has_mods && std::env::var_os("OPEN_GOC_MODS_DEBUG").is_some() {
            eprintln!("mods: street snapshot actors {} hover {:?} labels {}", snap.actors.len(), snap.hover_id, snap.weapon_labels.is_some());
            // A headless test aid: hoods standing on street tiles and the client point of the first visible actor
            // (person or vehicle) that the Street hit test finds. This lets --cursor render UnitInfo on a real target.
            let outdoors: Vec<_> = snap
                .actors
                .iter()
                .filter(|a| matches!(a.class, 0x1C | 0x1D | 0x1F) && snap.tiles.classify(i32::from(a.x), i32::from(a.y)) == mods::TileClass::Street)
                .map(|a| (a.obj_id, a.x, a.y, a.fight_health, a.goal_kind))
                .take(5)
                .collect();
            let total = snap.actors.iter().filter(|a| matches!(a.class, 0x1C | 0x1D | 0x1F) && snap.tiles.classify(i32::from(a.x), i32::from(a.y)) == mods::TileClass::Street).count();
            let mut at = None;
            'scan: for y in (0..st.size.1).step_by(2) {
                for x in (0..st.size.0).step_by(2) {
                    if let Some(id) = st.person_at(x, y) {
                        if snap.actors.iter().any(|a| a.obj_id == id.0 && (a.is_vehicle || (0x0F..=0x24).contains(&a.class))) {
                            at = Some((id.0, x, y));
                            break 'scan;
                        }
                    }
                }
            }
            let on0: Vec<_> = snap.actors.iter().filter(|a| matches!(a.class, 0x1C | 0x1D | 0x1F) && snap.tiles.get(i32::from(a.x), i32::from(a.y)).is_some_and(|(k, _)| k == 0)).take(5).map(|a| (a.x, a.y, snap.tiles.get(i32::from(a.x), i32::from(a.y)), a.fight_health, a.goal_kind)).collect();
            let n0 = snap.actors.iter().filter(|a| matches!(a.class, 0x1C | 0x1D | 0x1F) && snap.tiles.get(i32::from(a.x), i32::from(a.y)).is_some_and(|(k, _)| k == 0)).count();
            let tiles = on0;
            eprintln!("mods: hoods outdoors {total} hoods on kind0 {n0} first {:?} first hit {:?} tiles {:?}", outdoors, at, tiles);
        }
        f.reset_clip();
        let mut ctx = GfxCtx { f, art };
        if has_mods {
            if let Some(report) = report.take() {
                glue.manager.draw_timed(&mut ctx, &snap, |id, elapsed| report(id, elapsed));
            } else {
                glue.manager.draw(&mut ctx, &snap);
            }
        }
        glue.manager.draw_screen(&mut ctx);
        let reserved = if glue.manager.is_active("bottomhud") { mods::HUD_HEIGHT } else { 0 };
        glue.manager.draw_notice(&mut ctx, reserved);
    });
}

#[cfg(test)]
pub(crate) fn install_test_profile(profile: Profile, dir: PathBuf) {
    let manager = Manager::new(mods::default_registry(), profile, Some(dir));
    GLUE.with(|slot| {
        let mut slot = slot.borrow_mut();
        assert!(slot.is_none(), "test thread already has a mod manager");
        *slot = Some(Glue { manager, requests: Default::default() });
    });
}

#[cfg(test)]
pub(crate) fn test_manager_state() -> (Vec<String>, Option<String>) {
    GLUE.with(|slot| {
        let slot = slot.borrow();
        let glue = slot.as_ref().expect("test mod manager installed");
        (glue.manager.active_ids(), glue.manager.notice().map(str::to_owned))
    })
}

#[cfg(test)]
pub(crate) fn clear_test_profile() {
    GLUE.with(|slot| {
        slot.borrow_mut().take();
    });
}

/// The snapshot the headless street path and its tests use: the fields that do not come from a view plus
/// [`fill_street`] (the street camera, the hovered actor, the tile grid and the actors).
pub(crate) fn snapshot_over_street(
    s: &Session,
    st: &crate::street_ui::Street,
    selected: &[sim::world::ObjId],
    mouse: (i32, i32),
) -> WorldSnapshot {
    let mut snap = base_snapshot(s, ViewKind::Street, None, selected.iter().map(|id| id.0).collect());
    fill_street(&mut snap, s, st, mouse, true, true);
    snap
}

/// Builds the immutable snapshot from the session and the street projection (mirrors
/// `game::street::Drawable`, docs/mods-person-data.md).
fn build_snapshot(s: &Session, ui: &Ui, mouse: (i32, i32), hud: bool, minimap: bool, economy: bool, events: bool) -> WorldSnapshot {
    let view = if ui.organiser.is_some() {
        ViewKind::Organiser
    } else if ui.in_street {
        ViewKind::Street
    } else if ui.roof.is_some() {
        ViewKind::Rooftop
    } else {
        ViewKind::Plan
    };
    // The City Plan's camera (copied from its own scroll rectangle: 32 plan pixels a block, 5 tiles a block).
    let plan = (view == ViewKind::Plan).then(|| plan_cam(&ui.view));
    let mut snap = base_snapshot(s, view, plan, ui.orders.sel.iter().map(|id| id.0).collect());
    if economy {
        snap.economy = player_economy(s);
    }
    if events {
        snap.events = recent_events(s);
    }
    if let Some(st) = &ui.street {
        // the snapshot's mouse is a UI-layer point (the mods draw there, [`crate::uiscale`]); the street's client is
        // in frame pixels
        fill_street(&mut snap, s, st, crate::uiscale::to_physical(mouse), view == ViewKind::Street, minimap);
    }
    if hud && matches!(view, ViewKind::Street | ViewKind::Plan) {
        snap.reserved_bottom = mods::HUD_HEIGHT;
        snap.follow_id = ui.hud_follow.map(|id| id.0);
        if view == ViewKind::Street && ui.orders.col.visible() {
            snap.order_buttons = Some(ui.orders.col.state);
        }
        match ui.sel {
            Some(crate::plan::Selection::Place { tx, ty, .. }) => {
                if let Some((bi, k)) = sim::building_window::tile_index(&s.world, tx as i16, ty as i16) {
                    let tile = &s.world.game.city.blocks[bi].tiles[k];
                    if matches!(tile.kind, 2..=7 | 9) {
                        let mut title = sim::news::tile_name(&s.world, tx, ty);
                        if title.is_empty() {
                            title = format!("Business at {tx},{ty}");
                        }
                        let b = sim::buildings::building_at(&s.world, tx as i16, ty as i16);
                        let mut status = match b {
                            Some(b) if b.bits_38_a & 7 != 0 => "Under construction".to_string(),
                            Some(_) if sim::buildings::flags_at(&s.world, tx as i16, ty as i16).is_some_and(|f| f & sim::buildings::OPEN != 0) => "Open".to_string(),
                            Some(_) => "Closed".to_string(),
                            None => "No business here".to_string(),
                        };
                        let (owner_bi, owner_k) = sim::tile_sale::virtual_tile(&s.world, bi, k);
                        if let (_, Some(gang), _, _) = sim::week::tile_controller(&s.world, owner_bi, owner_k) {
                            status.push_str(&format!(" | controlled by gang {gang}"));
                        }
                        snap.business = Some(mods::BusinessSnapshot { title, tile: (tx, ty), kind: tile.kind, status });
                    }
                }
            }
            Some(crate::plan::Selection::Object(id)) => fill_hud_focus(&mut snap, s, Some(id.0)),
            None => fill_hud_focus(&mut snap, s, ui.orders.sel.first().map(|id| id.0)),
        }
        if let (Some(id), Some(st)) = (snap.focus_id, ui.street.as_ref()) {
            if s.world.objects.get(id as usize).is_some_and(|o| o.class.type_id().is_some_and(|k| k > 0x0e)) {
                snap.focus_status = Some(crate::person_popup::status_text(s, &st.map.map, sim::world::ObjId(id)));
            }
        }
    }
    snap
}

/// The name and identity of the selection are copied read-only; the mod never receives a world pointer.
fn fill_hud_focus(snap: &mut WorldSnapshot, s: &Session, id: Option<u32>) {
    let Some(id) = id else { return };
    snap.focus_id = Some(id);
    let id = sim::world::ObjId(id);
    snap.focus_hood = s.world.objects.get(id.index()).is_some_and(|o| {
        o.data.life_state() == Some(0) && o.data.entity().is_some_and(|e| matches!(e.kind, 0x1C | 0x1D | 0x1F) && e.pos.x >= 0 && e.pos.y >= 0)
    });
    if snap.focus_hood && (crate::street_orders::f84(&s.world, id) & 0x1F) as u8 == snap.player_gang {
        snap.person_controls = Some(crate::person_popup::strip_states(s, id));
    }
    snap.focus_name = s.world.objects.get(id.index()).and_then(|_| crate::names::first_last(&s.world, id))
        .map(|(first, last)| format!("{first} {last}").trim().to_string());
}

/// The City Plan view's camera as the snapshot carries it: centre tile and visible size in tiles. One plan
/// pixel is 1/6.4 of a tile (a 5-tile block is 32 plan pixels), so tile = plan pixel * 5 / 32.
fn plan_cam(v: &crate::plan::View) -> PlanCam {
    let tile = |px: i32| px * 5 / 32;
    let tiles = |px: i32| (px * 5).div_euclid(32).max(1);
    PlanCam { centre_tile: (tile(v.sx + v.w / 2), tile(v.sy + v.h / 2)), view_tiles: (tiles(v.w), tiles(v.h)) }
}

/// Visible street viewport in map tiles, rounded out to include every partial tile. `q` is quarters, so
/// one client pixel spans `4/q` map-world pixels and a map tile is 0x60 pixels.
fn street_view_tiles((w, h): (i32, i32), q: i32) -> (i32, i32) {
    let d = q.clamp(1, 12) * 0x60;
    let tiles = |pixels: i32| ((4 * pixels.max(0) + d - 1) / d).max(1);
    (tiles(w), tiles(h))
}

/// The snapshot fields that do not come from the street projection.
fn base_snapshot(s: &Session, view: ViewKind, plan: Option<PlanCam>, selected_ids: Vec<u32>) -> WorldSnapshot {
    WorldSnapshot {
        week: s.world.week(),
        view,
        player_gang: s.player() as u8,
        selected_ids,
        plan,
        weapon_labels: weapon_labels(),
        ..WorldSnapshot::default()
    }
}

/// Copy the player's gang fields already held by the loaded world; no values are recomputed by the mod.
fn player_economy(s: &Session) -> Option<mods::EconomySnapshot> {
    let i = s.player();
    let gang = s.world.gangs.get(i)?;
    let data = match &s.world.obj(gang.boss).data {
        sim::world::ObjData::Gang(data) => data,
        _ => return None,
    };
    Some(mods::EconomySnapshot {
        cash: data.cash as i32,
        income: (data.legal_income as i32)
            .wrapping_add(data.illegal_income as i32)
            .wrapping_add(data.other_income as i32),
        territory_blocks: data.grid_b.data.iter().map(|b| b.count_ones()).sum(),
        heat: data.base.suspicion,
    })
}

/// The player's recent events for the event-log mod: the message log's lists, oldest first, one line each (the log's
/// own text with its line breaks flattened), at most [`EVENTS_MAX`]. Copied only when the mod is enabled.
pub const EVENTS_MAX: usize = 40;

fn recent_events(s: &Session) -> Vec<mods::EventLine> {
    let g = usize::from(s.world.values.g_505);
    let Some(log) = s.world.message_log.logs.get(g) else { return Vec::new() };
    let ctx = sim::news::Ctx::new(&s.world, crate::names::all());
    let week = s.world.week() as u32;
    let mut out: Vec<mods::EventLine> = Vec::new();
    for (list, msgs) in log.lists.iter().enumerate() {
        let _ = list;
        for m in msgs {
            let text = m.text(&ctx).replace(['\n', '\r'], " ");
            out.push(mods::EventLine { id: m.id, week, kind: m.kind, text });
        }
    }
    // the log keeps each list oldest first; the panel shows the newest last, so order by the running number
    out.sort_by_key(|e| e.id);
    if out.len() > EVENTS_MAX {
        out.drain(..out.len() - EVENTS_MAX);
    }
    out
}

/// The street projection's part of the snapshot: the camera, the hovered actor (when `hover`), the copied
/// tile grid and the actors (the same projection `street::objects_by_tile` builds).
fn fill_street(snap: &mut WorldSnapshot, s: &Session, st: &crate::street_ui::Street, mouse: (i32, i32), hover: bool, tiles: bool) {
    let (cx, cy) = st.view.centre();
    // the pointer in the street client's pixels (edge scrolling reads it; None when it is outside) and the
    // client's size
    let (mx, my) = mouse;
    let pointer = (mx >= st.at.0 && my >= st.at.1 && mx < st.at.0 + st.size.0 && my < st.at.1 + st.size.1)
        .then_some((mx - st.at.0, my - st.at.1));
    snap.street = Some(StreetCam { centre_tile: (cx / 0x60, cy / 0x60), zoom_quarters: st.q(), pointer, client: st.size });
    snap.street_view_tiles = Some(street_view_tiles(st.size, st.q()));
    // The hovered actor: the street view's own person hit test (0x5C6010) at the last mouse point.
    if hover {
        let (cxp, cyp) = crate::street_balloons::client(st, mouse.0, mouse.1);
        snap.hover_id = st.person_at(cxp, cyp).map(|id| id.0);
    }

    // Only the minimap consumes the full tile grid. Copying it for the HUD/zoom alone
    // used to add substantial work to every frame, especially at 0.25x.
    if tiles {
        let m = &st.map.map;
        let (w, h) = (m.tiles_w(), m.tiles_h());
        let n = (w * h) as usize;
        let mut kind = Vec::with_capacity(n);
        let mut street_kind = Vec::with_capacity(n);
        for y in 0..h {
            for x in 0..w {
                match m.tile(x, y) {
                    Some(t) => { kind.push(t.kind); street_kind.push(t.street_kind); }
                    None => { kind.push(0); street_kind.push(0); }
                }
            }
        }
        snap.tiles = TileGrid { w, h, kind, street_kind };
    }

    // The street renderer already projected the live actors for this very frame. Reuse that
    // immutable list; only the initial headless snapshot before a draw needs to build it.
    let projected;
    let objs = if let Some(objs) = st.drawn_objects() { objs } else {
        projected = crate::street::objects_by_tile(&s.world, &st.map.map);
        &projected
    };
    for d in &objs.all {
        let obj_id = match d.thing {
            crate::street::Thing::Obj(id) => id.0,
            _ => u32::MAX,
        };
        snap.actors.push(mods::ActorSnapshot {
            id: d.f40 as u32,
            obj_id,
            class: d.class,
            x: d.x,
            y: d.y,
            sub_x: d.sub_x,
            sub_y: d.sub_y,
            look: d.f0c,
            facing: d.dir,
            facing2: d.dir2,
            frame: d.frame,
            action: d.f11,
            anim: d.anim,
            life: d.life(),
            flags: d.f84,
            seen: d.seen,
            order_mark: d.order_mark,
            weapon: d.weapon,
            goal_kind: d.goal_kind,
            fight_health: d.fight_health,
            fight_stance: d.fight_stance,
            rider_id: d.rider.map(|r| r.id.0),
            height: d.height,
            is_vehicle: matches!(d.class, 0x08..=0x0E),
            is_train: matches!(d.class, 0x09 | 0x0A),
        });
    }
}

/// The draw-only context over the game's frame buffer.
struct GfxCtx<'a> {
    f: &'a mut Frame,
    art: &'a Art,
}

impl DrawContext for GfxCtx<'_> {
    fn width(&self) -> i32 {
        self.f.w
    }
    fn height(&self) -> i32 {
        self.f.h
    }
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, colour: u32) {
        self.f.fill(x, y, w, h, colour);
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, colour: u32) {
        self.f.rect(x, y, w, h, colour);
    }
    fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
        self.f.text(self.art, x, y, s)
    }
    fn text_colored(&mut self, x: i32, y: i32, s: &str, rgb: u32) -> i32 {
        let old = self.art.ink.replace(Some(rgb));
        let end = self.f.text(self.art, x, y, s);
        self.art.ink.set(old);
        end
    }
    fn text_width(&self, s: &str) -> i32 {
        Frame::text_width(self.art, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hud_button_press_reaches_the_games_request_queue() {
        struct Ctx;
        impl mods::DrawContext for Ctx {
            fn width(&self) -> i32 { 800 }
            fn height(&self) -> i32 { 600 }
            fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
            fn text(&mut self, x: i32, _: i32, s: &str) -> i32 { x + s.len() as i32 * 7 }
            fn text_width(&self, s: &str) -> i32 { s.len() as i32 * 7 }
        }
        let mut p = Profile::vanilla().renamed("hud-test");
        p.set_enabled("bottomhud", true);
        let mut manager = Manager::new(mods::default_registry(), p, None);
        manager.draw(&mut Ctx, &WorldSnapshot { view: ViewKind::Street, focus_id: Some(17), focus_hood: true,
            order_buttons: Some([0, 2, 0, 0, 0, 0]), person_controls: Some([0, 1, 2]), ..Default::default() });
        GLUE.with(|slot| {
            assert!(slot.borrow().is_none(), "test does not replace another session's manager");
            *slot.borrow_mut() = Some(Glue { manager, requests: Default::default() });
        });
        assert!(pointer_click((15, 580)), "the HUD button took the press");
        assert_eq!(take_requests(), vec![Request::ToggleFollow], "the app must see it");
        assert!(pointer_click((15, 560)));
        assert_eq!(take_requests(), vec![Request::PersonControl(0)], "original tagged-person control reaches the command path");
        assert!(pointer_click((250, 560)), "disabled Exit vehicle consumes the press");
        assert!(take_requests().is_empty());
        let (ox, oy) = mods::hud_order_origin(800, 600);
        assert!(pointer_click((ox + 10, oy + 10)));
        assert_eq!(take_requests(), vec![Request::OrderButton(0)], "original Kill button goes through game dispatch");
        assert!(pointer_click((ox + 32, oy + 10)), "disabled button takes input without an order");
        assert!(take_requests().is_empty());
        assert!(!pointer_click((400, 250)), "a street press must still reach the game");
        assert!(pointer_right((15, 585)), "a right press on the band must not deselect the street");
        assert!(!pointer_right((400, 250)), "the map's original right press must still work");
        assert!(take_requests().is_empty());
        if let Ok(g) = formats::GameDir::locate(&[]) {
            if let Ok(mut s) = Session::load(&g, "Week 10.012") {
                s.set_speed(1);
                let mut clock = crate::clock::ClockPanel::new(&g, 800, 600);
                clock.x = 800 - clock.w - 10;
                clock.y = 600 - clock.h - 10;
                let faster_pixels: Vec<_> = (clock.x..clock.x + clock.w)
                    .flat_map(|x| (clock.y..clock.y + clock.h).map(move |y| (x, y)))
                    .filter(|&(x, y)| clock.hit(&s, x, y) == crate::clock::FASTER).collect();
                let (min_x, max_x) = (faster_pixels.iter().map(|p| p.0).min().unwrap(), faster_pixels.iter().map(|p| p.0).max().unwrap());
                let (min_y, max_y) = (faster_pixels.iter().map(|p| p.1).min().unwrap(), faster_pixels.iter().map(|p| p.1).max().unwrap());
                let faster = *faster_pixels.iter().min_by_key(|&&(x, y)| (x - (min_x + max_x) / 2).abs() + (y - (min_y + max_y) / 2).abs()).unwrap();
                assert!(!pointer_click(faster), "a docked clock click must reach the original clock");
                assert!(clock.press(&s, faster.0, faster.1));
                assert!(clock.release(&mut s, faster.0, faster.1));
                assert_eq!(s.tick.clock.speed, 2, "the original speed control still works when docked");
            }
        }
        GLUE.with(|slot| { slot.borrow_mut().take(); });
    }

    #[test]
    fn hud_snapshot_reuses_the_drawn_actors_without_a_minimap_grid() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(s) = Session::load(&g, "Week 10.012") else { return };
        let Ok(art) = Art::load(&g) else { return };
        let Ok(mut st) = crate::street_ui::Street::new(&g, &s, 792, 551) else { return };
        let mut frame = Frame::new(800, 600);
        st.render(&mut frame, &art, &s, 4, 45);
        let projected = st.drawn_objects().expect("the street frame has its actor projection");
        let mut hud = base_snapshot(&s, ViewKind::Street, None, vec![]);
        fill_street(&mut hud, &s, &st, (0, 0), false, false);
        assert_eq!(hud.tiles.w, 0, "no 2D tile copy when only the HUD/zoom are active");
        assert_eq!(hud.actors.len(), projected.all.len());
        assert_eq!(hud.actors.iter().map(|a| a.obj_id).collect::<Vec<_>>(),
            projected.all.iter().map(|d| match d.thing { crate::street::Thing::Obj(id) => id.0, _ => u32::MAX }).collect::<Vec<_>>());
        let mut with_map = base_snapshot(&s, ViewKind::Street, None, vec![]);
        fill_street(&mut with_map, &s, &st, (0, 0), false, true);
        assert!(with_map.tiles.w > 0 && with_map.tiles.h > 0, "minimap still gets the grid");
        assert_eq!(with_map.actors, hud.actors);
    }

    /// The install's table text: the label above each row, in row order (a fabricated table, no game data).
    #[test]
    fn hit_table_labels_are_the_comment_above_each_row() {
        let text = b"# HIT TABLE\r\n#NUMBER OF WEAPON ENTRIES\r\n3\r\n# 1=Winded\r\n# row one\r\n2\r\n10 20\r\n# row two\r\n1\r\n5\r\n# row three\r\n3\r\n1 2 3\r\n";
        // The header comments belong to the count line, not to row one.
        assert_eq!(
            hit_table_labels(text).unwrap(),
            vec![Some("row one".to_string()), Some("row two".to_string()), Some("row three".to_string())]
        );
    }

    #[test]
    fn a_row_without_a_comment_has_no_label() {
        let text = b"2\n4\n1 2 3 4\n# named\n4\n5 6 7 8\n";
        assert_eq!(hit_table_labels(text).unwrap(), vec![None, Some("named".to_string())]);
    }

    #[test]
    fn a_broken_table_gives_no_labels() {
        assert_eq!(hit_table_labels(b"x\n"), None);
        assert_eq!(hit_table_labels(b"1\n2\n1 oops\n"), None);
        assert_eq!(hit_table_labels(b""), None);
    }

    #[test]
    fn labels_never_exceed_the_draw_width() {
        let long = format!("# {}\n1\n1\n", "x".repeat(128));
        assert_eq!(hit_table_labels(long.as_bytes()).unwrap(), vec![None]);
    }

    /// The fight health's arithmetic against the emulator (tools/mods_healthcase.py, `tools/pe_emu.py`).
    ///
    /// The routine is the defender's reaction `Melee_receive` 0x465C20 reached through the person's message
    /// handler 0x5D6B70 (code 0x11). With a fabricated CART (one attack type, one result in each list, damage
    /// 3) and the game seed 0x1234, the original took the health in the defender's fight goal `+0x10` (bits
    /// 10..13) from 15 / 14 / 5 / 3 / 2 / 1 to 13 / 12 / 3 / 1 / 0 / 0 — the damage drawn was 2 and the
    /// result clamps at 0. The port's reaction, with the same table, attack, hit/front and seed, must give the
    /// same health (and index 0, result id 0, damage 2).
    #[test]
    fn fight_health_matches_the_emulators_melee_reaction() {
        use formats::tables::combat::{AttackType, Cart, CartResult};
        let hit = vec![CartResult { id: 0, trigger_frame: 2, wait_time: 0, miss_turns: 0, damage: 3 }];
        let attack = AttackType { id: 0, miss_behind: hit.clone(), hit_behind: hit.clone(), miss_front: hit.clone(), hit_front: hit };
        let cart = Cart { attacks: vec![attack] };
        // (seed, health in, health out) as tools/mods_healthcase.py prints them: the damage drawn is 2, 3 and 1
        // for seeds 0x1234, 0x4321 and 0x777, and the result clamps at 0.
        for (seed, health, want) in [
            (0x1234u32, 15u8, 13u8),
            (0x1234, 2, 0),
            (0x4321, 15, 12),
            (0x4321, 2, 0),
            (0x777, 15, 14),
            (0x777, 2, 1),
        ] {
            let mut rng = sim::rng::GameRng::new(seed);
            let m = sim::combat::melee_result(&cart, 0, true, true, health, &mut rng);
            assert_eq!(m.index, 0, "seed {seed:#x}");
            assert_eq!(m.result.id, 0);
            assert_eq!(m.health, want, "seed {seed:#x}, health {health} (damage {})", m.damage);
        }
    }

    /// The unit-info panel's data end to end on a real street view: a hood of the player's gang is moved onto
    /// a street tile and given an order with a close fight at the head (health 9, stance 1), the view is
    /// centred on him and drawn, and the snapshot the mods read must carry him under the cursor with that
    /// health and goal kind on a street tile. Skipped without the install or the repo's saved game.
    #[test]
    fn a_hood_outdoors_carries_his_fight_health_in_the_snapshot() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let save = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Saved Games/Week 1.011");
        if !std::path::Path::new(save).is_file() {
            return;
        }
        let Ok(mut s) = crate::session::Session::load(&g, save) else { return };
        s.close_week_box();
        let Ok(mut st) = crate::street_ui::Street::new(&g, &s, 800, 600) else { return };
        // a hood of the player's gang, moved to a street tile a few tiles away, with an order and a fight goal
        let mut chosen = None;
        for id in s.world.id_search_order() {
            let Some(mut p) = sim::tick::people::Person::load(&s.world, id) else { continue };
            if !matches!(p.body.class, 0x1C | 0x1D | 0x1F) || p.body.life != 0 {
                continue;
            }
            let mut tile = None;
            'ring: for r in 1..=8 {
                for (dx, dy) in [(-r, 0), (r, 0), (0, -r), (0, r), (-r, -r), (r, r), (-r, r), (r, -r)] {
                    let (x, y) = (i32::from(p.body.pos.x) + dx, i32::from(p.body.pos.y) + dy);
                    if st.map.map.tile(x, y).is_some_and(|t| t.kind == 0 && t.street_kind < 0x38) {
                        tile = Some((x as i16, y as i16));
                        break 'ring;
                    }
                }
            }
            let Some((x, y)) = tile else { continue };
            p.body.pos = sim::behaviour::Pos { x, y, sx: 48, sy: 48 };
            if p.order.is_none() {
                let mut next = 0x100;
                p.order = Some(sim::tick::people::new_order(&mut next));
            }
            let mut gl = sim::tick::goals::Goal::new(13);
            gl.b[0xC] = 4;
            gl.set_u32(0x10, (9 << 10) | (1 << 14));
            p.goals.push_front(gl);
            p.store(&mut s.world);
            chosen = Some((id, x, y));
            break;
        }
        let Some((id, x, y)) = chosen else { return };
        st.centre_on_tile(&s, i32::from(x), i32::from(y));
        let Ok(art) = crate::gfx::Art::load(&g) else { return };
        let mut f = crate::gfx::Frame::new(800, 600);
        st.render(&mut f, &art, &s, 0, 0);
        // the client point under which the street view's own person hit test finds him
        let mut hit = None;
        'scan: for cy in (0..st.size.1).step_by(2) {
            for cx in (0..st.size.0).step_by(2) {
                if st.person_at(cx, cy) == Some(id) {
                    hit = Some((cx, cy));
                    break 'scan;
                }
            }
        }
        let Some((cx, cy)) = hit else { return };
        let snap = snapshot_over_street(&s, &st, &[], (cx, cy));
        let a = snap.hovered().expect("the hood under the cursor");
        // The unit-info mod on that snapshot: the panel's text must name the health and the order kind.
        type Rec = std::cell::RefCell<Vec<String>>;
        struct Ctx(std::rc::Rc<Rec>);
        impl mods::DrawContext for Ctx {
            fn width(&self) -> i32 {
                800
            }
            fn height(&self) -> i32 {
                600
            }
            fn fill(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
            fn rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
            fn text(&mut self, x: i32, _y: i32, t: &str) -> i32 {
                self.0.borrow_mut().push(t.to_string());
                x + t.len() as i32
            }
            fn text_width(&self, t: &str) -> i32 {
                t.len() as i32
            }
        }
        let rec = std::rc::Rc::new(Rec::default());
        let mut ctx = Ctx(rec.clone());
        let registry = mods::default_registry();
        let entry = registry.lookup("unitinfo").expect("the built-in unit info mod");
        let mut m = (entry.ctor)();
        m.init(&mods::Settings::new());
        m.draw(&mut ctx, &snap);
        let text = rec.borrow().join(" | ");
        assert!(text.contains(&format!("#{}", a.id)), "the hood's line: {text}");
        assert!(text.contains("health 9 / 15"), "the fight health: {text}");
        assert!(text.contains("order #13"), "the order kind: {text}");
        assert_eq!(a.obj_id, id.0);
        assert_eq!(a.class, (0x1C..=0x1F).contains(&a.class).then_some(a.class).unwrap_or(0));
        assert_eq!((a.goal_kind, a.fight_health, a.fight_stance), (Some(13), Some(9), 1));
        assert_eq!(snap.tiles.classify(i32::from(x), i32::from(y)), mods::TileClass::Street);
    }

    /// The wheel-zoom request's path on a real street view: the same three steps `dispatch_mod_requests`
    /// runs for `Request::ZoomIn` (the next zoom step, the zoom set, `Street::zoom_at` about the pointer) must
    /// leave the map point under the pointer where it was, within the 1x scroll's 4-pixel step.
    #[test]
    fn wheel_zoom_request_keeps_the_point_under_the_cursor() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(mut s) = crate::session::Session::load(&g, concat!(env!("CARGO_MANIFEST_DIR"), "/../../Saved Games/Week 1.011")) else { return };
        let Ok(art) = crate::gfx::Art::load(&g) else { return };
        let Ok(mut st) = crate::street_ui::Street::new(&g, &s, 800, 600) else { return };
        let (cw, ch) = st.size;
        st.set_zoom(4, &art.rgb, (cw, ch), &s);
        crate::edition::set_street_zoom(4);
        let at = (cw / 2 + 40, ch / 2 - 20);
        // the view pixel under the screen point (the street view's own client mapping), then the map point there
        let (cx, cy) = crate::street_balloons::client(&st, at.0, at.1);
        let before = st.view.map_at(cx, cy);
        // one wheel notch in, as the street-zoom mod's request does
        let q = crate::street_ui::zoom_step(crate::edition::street_zoom_now(), 1);
        crate::edition::set_street_zoom(q);
        st.zoom_at(q, &art.rgb, (cw, ch), (at.0, at.1), &s);
        assert_eq!(st.q(), 5, "one notch from 1x is 1.25x");
        let (cx, cy) = crate::street_balloons::client(&st, at.0, at.1);
        let after = st.view.map_at(cx, cy);
        assert!((before.0 - after.0).abs() <= 3 && (before.1 - after.1).abs() <= 3, "anchored: {before:?} -> {after:?}");
        // and back out
        let q = crate::street_ui::zoom_step(crate::edition::street_zoom_now(), -1);
        crate::edition::set_street_zoom(q);
        st.zoom_at(q, &art.rgb, (cw, ch), (at.0, at.1), &s);
        assert_eq!(st.q(), 4);
        let (cx, cy) = crate::street_balloons::client(&st, at.0, at.1);
        let back = st.view.map_at(cx, cy);
        assert!((before.0 - back.0).abs() <= 8 && (before.1 - back.1).abs() <= 8, "back at 1x: {before:?} -> {back:?}");

        // The owner-reported failure was that one in/out pair poisoned later turns. Exercise fifty full
        // cycles through the actual street view's zoom-step and zoom_at paths, then reach the 0.25x floor.
        for cycle in 0..50 {
            let q = crate::street_ui::zoom_step(st.q(), 1);
            st.zoom_at(q, &art.rgb, (cw, ch), at, &s);
            assert_eq!(st.q(), 5, "cycle {cycle}: repeated zoom in");
            let q = crate::street_ui::zoom_step(st.q(), -1);
            st.zoom_at(q, &art.rgb, (cw, ch), at, &s);
            assert_eq!(st.q(), 4, "cycle {cycle}: repeated zoom out");
        }
        for q in [3, 2, 1] {
            let next = crate::street_ui::zoom_step(st.q(), -1);
            st.zoom_at(next, &art.rgb, (cw, ch), at, &s);
            assert_eq!(st.q(), q, "zoom out continues below 1x");
        }
        assert_eq!(crate::street_ui::zoom_step(st.q(), -1), 1, "0.25x is the lower bound");
    }

    #[test]
    fn street_zoom_smooth_default_matches_the_display_default() {
        let registry = mods::default_registry();
        let entry = registry.lookup("streetzoom").unwrap();
        let setting = entry.info.settings.iter().find(|s| s.key == "smooth_scale").unwrap();
        let resolved_smooth = setting.resolve(&mods::Settings::new()) == "smooth";
        assert_eq!(resolved_smooth, platform::display::Settings::default().smooth);
    }

    /// The minimap's street viewport outline follows the zoomed client area, including partial map tiles.
    #[test]
    fn street_camera_reports_visible_tile_extent_at_each_zoom() {
        assert_eq!(street_view_tiles((792, 551), 4), (9, 6), "unzoomed street client");
        assert_eq!(street_view_tiles((792, 551), 1), (33, 23), "0.25x sees four times the world extent");
        assert_eq!(street_view_tiles((0, 0), 4), (1, 1), "a degenerate client remains drawable");
    }

    /// The City Plan camera: one plan pixel is 1/6.4 of a tile, so tile = plan pixel * 5 / 32 (a 5-tile
    /// block is `plan::BLOCK` = 32 plan pixels). Arithmetic only: a fabricated view rectangle.
    #[test]
    fn plan_camera_converts_plan_pixels_to_tiles() {
        let v = crate::plan::View { x: 0, y: 0, w: 800, h: 600, sx: 0, sy: 0 };
        let c = plan_cam(&v);
        assert_eq!(c.centre_tile, (62, 46), "400,300 plan pixels");
        assert_eq!(c.view_tiles, (125, 93), "800,600 plan pixels, rounded down, at least 1");
        // A scrolled view: the centre follows the scroll, and a tiny view still spans a tile.
        let v2 = crate::plan::View { x: 0, y: 0, w: 32, h: 5, sx: 320, sy: 320 };
        let c2 = plan_cam(&v2);
        assert_eq!(c2.centre_tile, (52, 50));
        assert_eq!(c2.view_tiles, (5, 1));
    }

    /// The install's own table: every kind the sim's gun mapping names gets a label, a kind with no row
    /// gets none. Prints a count only (no table text), so the check carries no game text.
    #[test]
    fn install_labels_resolve_for_the_mapped_kinds() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        crate::org_art::init(&g);
        let Some(labels) = weapon_labels() else {
            println!("weapon labels: install text not available");
            return;
        };
        let mut named = 0;
        for kind in 0..=12u8 {
            let want = sim::combat::gun_row(kind).is_some();
            let got = labels.get(usize::from(kind)).is_some_and(|l| l.is_some());
            assert_eq!(got, want, "kind {kind}: the mapped kinds carry a label and nothing else does");
            if let Some(Some(l)) = labels.get(usize::from(kind)) {
                assert!(!l.trim().is_empty() && l.len() <= 40 && l.is_ascii() && !l.contains('#'));
                named += 1;
            }
        }
        println!("weapon labels: {named} of 13 kinds named from the install's table text");
        assert!(named >= 8, "the shipped table names at least the gun and melee rows ({named})");
    }
}
