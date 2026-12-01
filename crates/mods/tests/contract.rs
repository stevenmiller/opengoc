// SPDX-License-Identifier: GPL-3.0-or-later
//! The manager contract: a registered-but-disabled test mod is never constructed, initialised, sent
//! input or drawn; an enabled read-only probe cannot reach the world; missing or invalid profiles fall
//! back to vanilla; enabling from vanilla creates `custom` and never mutates vanilla; activation order
//! is the profile order and stable; input dispatch stops at the first mod that consumes an event and a
//! request travels back to the caller; settings reach a mod only through its profile entry. Runs fast,
//! needs no game data and never touches the user's real configuration (every profile directory is a temp
//! directory).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use mods::{
    empty_snapshot, profile, DrawContext, InputEvent, InputResult, Manager, Mod, ModInfo, Profile, Registry, Request,
    Settings, SettingSpec, WorldSnapshot, VANILLA,
};

// The disabled test mod's counters. Only one test touches these, so plain statics are fine.
static D_CONSTRUCTED: AtomicUsize = AtomicUsize::new(0);
static D_INIT: AtomicUsize = AtomicUsize::new(0);
static D_INPUT: AtomicUsize = AtomicUsize::new(0);
static D_DRAWN: AtomicUsize = AtomicUsize::new(0);
// The enabled read-only probe's counters (positive control).
static P_CONSTRUCTED: AtomicUsize = AtomicUsize::new(0);
static P_DRAWN: AtomicUsize = AtomicUsize::new(0);
static P_SAW_EMPTY: AtomicBool = AtomicBool::new(false);
static P_SETTING: AtomicBool = AtomicBool::new(false);

struct DisabledMod;
fn disabled_ctor() -> Box<dyn Mod> {
    D_CONSTRUCTED.fetch_add(1, Ordering::SeqCst);
    Box::new(DisabledMod)
}
impl Mod for DisabledMod {
    fn init(&mut self, _s: &Settings) {
        D_INIT.fetch_add(1, Ordering::SeqCst);
    }
    fn input(&mut self, _e: InputEvent) -> InputResult {
        D_INPUT.fetch_add(1, Ordering::SeqCst);
        InputResult::NONE
    }
    fn draw(&mut self, _ctx: &mut dyn DrawContext, _snap: &WorldSnapshot) {
        D_DRAWN.fetch_add(1, Ordering::SeqCst);
    }
}

/// The read-only probe: its `draw` receives only `&WorldSnapshot` and `&mut dyn DrawContext`. There is
/// no `World`, save, clock or random handle anywhere in the overlay API, so it cannot reach the world.
struct Probe;
fn probe_ctor() -> Box<dyn Mod> {
    P_CONSTRUCTED.fetch_add(1, Ordering::SeqCst);
    Box::new(Probe)
}
impl Mod for Probe {
    fn init(&mut self, s: &Settings) {
        P_SETTING.store(s.get("slot").map(String::as_str) == Some("b"), Ordering::SeqCst);
    }
    fn draw(&mut self, _ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        P_DRAWN.fetch_add(1, Ordering::SeqCst);
        // The snapshot is a plain copied value; compare it to the empty value to document that no
        // world handle travels with it.
        if snap.actors.is_empty() && snap.tiles.kind.is_empty() && snap.week == 0 {
            P_SAW_EMPTY.store(true, Ordering::SeqCst);
        }
    }
}

fn reset_counters() {
    for c in [&D_CONSTRUCTED, &D_INIT, &D_INPUT, &D_DRAWN, &P_CONSTRUCTED, &P_DRAWN] {
        c.store(0, Ordering::SeqCst);
    }
    P_SAW_EMPTY.store(false, Ordering::SeqCst);
    P_SETTING.store(false, Ordering::SeqCst);
}

fn noop_registry(ids: &[&'static str]) -> Registry {
    let mut r = Registry::new();
    for id in ids {
        r.register(ModInfo { id, label: id, description: "", settings: &[] }, || -> Box<dyn Mod> { Box::new(Noop) });
    }
    r
}

struct Noop;
impl Mod for Noop {}

/// One test owns the global counters (the probe and disabled-mod statics), so no other test can race
/// with it; the assertions below run sequentially within it.
#[test]
fn disabled_mod_is_never_constructed_or_called() {
    reset_counters();
    let mut registry = noop_registry(&[]);
    const PROBE_SETTINGS: [SettingSpec; 1] = [SettingSpec { key: "slot", label: "slot", values: &["a", "b"], default: 0 }];
    registry.register(ModInfo { id: "probe", label: "probe", description: "", settings: &PROBE_SETTINGS }, probe_ctor);
    registry.register(ModInfo { id: "disabled", label: "disabled", description: "", settings: &[] }, disabled_ctor);

    let mut profile = Profile::vanilla().renamed("disabled-test");
    profile.set_enabled("probe", true);
    profile.set_enabled("disabled", false); // registered but disabled
    profile.set_setting("probe", "slot", "b");

    let mut m = Manager::new(registry, profile, None);

    assert_eq!(D_CONSTRUCTED.load(Ordering::SeqCst), 0, "disabled mod must never be constructed");
    assert_eq!(D_INIT.load(Ordering::SeqCst), 0);
    assert_eq!(P_CONSTRUCTED.load(Ordering::SeqCst), 1, "enabled probe is constructed (control)");
    assert!(P_SETTING.load(Ordering::SeqCst), "the probe got its profile entry's settings");

    m.input(InputEvent::Key { vk: 0x41, ctrl: false, repeat: false });
    let mut ctx = MockCtx::default();
    m.draw(&mut ctx, &empty_snapshot());

    assert_eq!(D_CONSTRUCTED.load(Ordering::SeqCst), 0);
    assert_eq!(D_INIT.load(Ordering::SeqCst), 0);
    assert_eq!(D_INPUT.load(Ordering::SeqCst), 0, "disabled mod never receives input");
    assert_eq!(D_DRAWN.load(Ordering::SeqCst), 0, "disabled mod is never drawn");
    assert_eq!(P_DRAWN.load(Ordering::SeqCst), 1, "enabled probe is drawn (control)");

    // The enabled read-only probe cannot reach the world: its draw receives only &WorldSnapshot and
    // &mut dyn DrawContext. The overlay API contains no `World` type at all, so this is enforced by
    // the type system; the probe documents it by asserting it saw the plain copied value.
    assert!(P_SAW_EMPTY.load(Ordering::SeqCst));
}

/// Input dispatch: the first mod that consumes an event wins; its request travels back unchanged, and a
/// mod that declines lets the next one see the event.
#[test]
fn input_dispatch_stops_at_the_first_mod_that_consumes() {
    static ORDER: AtomicUsize = AtomicUsize::new(0);
    struct First;
    struct Second;
    impl Mod for First {
        fn input(&mut self, e: InputEvent) -> InputResult {
            ORDER.fetch_add(1, Ordering::SeqCst);
            if matches!(e, InputEvent::Key { vk: 0x42, .. }) {
                InputResult::request(Request::BeginWeek)
            } else {
                InputResult::NONE
            }
        }
    }
    impl Mod for Second {
        fn input(&mut self, _e: InputEvent) -> InputResult {
            ORDER.fetch_add(1, Ordering::SeqCst);
            InputResult::CONSUMED
        }
    }
    let mut r = Registry::new();
    r.register(ModInfo { id: "first", label: "first", description: "", settings: &[] }, || Box::new(First));
    r.register(ModInfo { id: "second", label: "second", description: "", settings: &[] }, || Box::new(Second));
    let mut p = Profile::vanilla().renamed("input-test");
    p.set_enabled("first", true);
    p.set_enabled("second", true);
    let mut m = Manager::new(r, p, None);

    ORDER.store(0, Ordering::SeqCst);
    let r = m.input(InputEvent::Key { vk: 0x42, ctrl: false, repeat: false });
    assert_eq!(r, InputResult::request(Request::BeginWeek));
    assert_eq!(ORDER.load(Ordering::SeqCst), 1, "the second mod never saw the consumed event");

    ORDER.store(0, Ordering::SeqCst);
    let r = m.input(InputEvent::Key { vk: 0x41, ctrl: false, repeat: false });
    assert_eq!(r, InputResult::CONSUMED, "the second mod takes what the first declined");
    assert_eq!(ORDER.load(Ordering::SeqCst), 2);
}

#[test]
fn missing_or_invalid_profile_falls_back_to_vanilla() {
    let dir = temp_dir();
    // Missing file -> None -> vanilla.
    let p = profile::load(&dir, "nope").unwrap_or_else(Profile::vanilla);
    assert_eq!(p.name, VANILLA);
    assert!(p.entries.is_empty());

    // Invalid file -> None -> vanilla.
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.toml"), "# mods profile \"bad\"\n[minimap]\nenabled = maybe\n").unwrap();
    let p = profile::load(&dir, "bad").unwrap_or_else(Profile::vanilla);
    assert_eq!(p.name, VANILLA);
    assert!(p.entries.is_empty());

    // A valid profile with an enabled mod loads and is not vanilla.
    std::fs::write(dir.join("good.toml"), "# mods profile \"good\"\n[minimap]\nenabled = true\n").unwrap();
    let p = profile::load(&dir, "good").unwrap();
    assert_eq!(p.name, "good");
    assert_eq!(p.entries.len(), 1);
    assert!(p.entries[0].enabled);
}

#[test]
fn enabling_from_vanilla_creates_custom_and_never_mutates_vanilla() {
    let dir = temp_dir();
    let registry = mods::default_registry();
    let mut m = Manager::new(registry, Profile::vanilla(), Some(dir.clone()));

    assert_eq!(m.profile_name(), VANILLA);
    let on = m.toggle("minimap").unwrap();
    assert!(on);

    assert_eq!(m.profile_name(), "custom", "enabling from vanilla renames to custom");
    assert!(dir.join("custom.toml").exists(), "custom profile is written");
    assert!(!dir.join("vanilla.toml").exists(), "the vanilla baseline file is never written");

    // Disabling again stays in custom and keeps the file.
    m.toggle("minimap").unwrap();
    assert_eq!(m.profile_name(), "custom");
    assert!(!m.is_enabled("minimap"));
    assert_eq!(m.active_ids(), Vec::<String>::new());
}

#[test]
fn activation_order_is_profile_order_and_stable() {
    let registry = noop_registry(&["a", "b", "c"]);
    let mut profile = Profile::vanilla().renamed("order-test");
    profile.set_enabled("c", true);
    profile.set_enabled("a", true);
    profile.set_enabled("b", false);
    let mut m = Manager::new(registry, profile, None);

    assert_eq!(m.active_ids(), vec!["c".to_string(), "a".to_string()], "profile order, not registry order");

    m.set_enabled("a", false).unwrap();
    assert_eq!(m.active_ids(), vec!["c".to_string()], "disabling keeps the rest stable");
}

#[test]
fn reordering_changes_overlay_stack_but_not_conflicting_input_priority_or_snapshot() {
    struct A;
    struct B;
    impl Mod for A {
        fn input(&mut self, _: InputEvent) -> InputResult { InputResult::request(Request::ZoomIn) }
        fn draw(&mut self, ctx: &mut dyn DrawContext, _: &WorldSnapshot) { ctx.text(0, 0, "A"); }
    }
    impl Mod for B {
        fn input(&mut self, _: InputEvent) -> InputResult { InputResult::request(Request::ZoomOut) }
        fn draw(&mut self, ctx: &mut dyn DrawContext, _: &WorldSnapshot) { ctx.text(0, 0, "B"); }
    }
    let mut registry = Registry::new();
    registry.register(ModInfo { id: "a", label: "A", description: "", settings: &[] }, || Box::new(A));
    registry.register(ModInfo { id: "b", label: "B", description: "", settings: &[] }, || Box::new(B));
    let mut profile = Profile::vanilla().renamed("draw-order-test");
    profile.set_enabled("a", true);
    profile.set_enabled("b", true);
    let mut manager = Manager::new(registry, profile, None);
    let snapshot = WorldSnapshot { week: 12, player_gang: 2, ..WorldSnapshot::default() };
    let original = snapshot.clone();
    let key = InputEvent::Key { vk: 0x41, ctrl: false, repeat: false };

    let first_input = manager.input(key);
    let mut before = MockCtx::default();
    manager.draw(&mut before, &snapshot);
    let before_stack: Vec<_> = before.calls.iter().filter_map(|s| s.strip_prefix("text 0,0 ")).collect();
    assert_eq!(before_stack, vec!["A", "B"]);

    manager.move_entry("a", 1).unwrap();
    let second_input = manager.input(key);
    let mut after = MockCtx::default();
    manager.draw(&mut after, &snapshot);
    let after_stack: Vec<_> = after.calls.iter().filter_map(|s| s.strip_prefix("text 0,0 ")).collect();
    assert_eq!(after_stack, vec!["B", "A"], "profile order controls only overlay stacking");
    assert_eq!(first_input, InputResult::request(Request::ZoomIn));
    assert_eq!(second_input, first_input, "input conflicts use stable registry priority");
    assert_eq!(snapshot, original, "drawing and input cannot mutate the copied world snapshot");
}

#[test]
fn unknown_id_invalidates_the_profile_and_falls_back_to_vanilla() {
    let registry = noop_registry(&["a"]);
    let mut profile = Profile::vanilla().renamed("unknown-test");
    profile.set_enabled("ghost", true); // not in the registry
    profile.set_enabled("a", true);
    let m = Manager::new(registry, profile, None);

    assert_eq!(m.profile_name(), VANILLA);
    assert!(m.profile().entries.is_empty());
    assert!(m.missing_ids().is_empty());
    assert!(m.active_ids().is_empty());
}

/// The two interactive mods are opt-in and never modal while closed; the read-only ones never ask for
/// input or the wheel.
#[test]
fn builtin_mods_only_ask_for_what_they_use() {
    let registry = mods::default_registry();
    for id in ["minimap", "unitinfo"] {
        let mut p = Profile::vanilla().renamed("builtin-test");
        p.set_enabled(id, true);
        let mut m = Manager::new(registry.clone(), p, None);
        assert!(!m.wants_wheel(), "{id} does not zoom");
        assert!(!m.is_modal(), "{id} is not modal");
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 120 }), InputResult::NONE);
    }
    // The street zoom wants the wheel; the palette is modal only while open.
    let mut p = Profile::vanilla().renamed("builtin-test");
    p.set_enabled("streetzoom", true);
    let mut m = Manager::new(registry.clone(), p, None);
    assert!(m.wants_wheel());
    assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 120 }), InputResult::request(Request::ZoomIn));

    let mut p = Profile::vanilla().renamed("builtin-test");
    p.set_enabled("palette", true);
    let mut m = Manager::new(registry, p, None);
    assert!(!m.is_modal(), "closed palette");
    assert_eq!(m.input(InputEvent::Key { vk: mods::PALETTE_KEY, ctrl: true, repeat: false }), InputResult::CONSUMED);
    assert!(m.is_modal(), "open palette");
}

fn temp_dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "opengoc-mods-contract-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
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
