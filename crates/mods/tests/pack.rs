// SPDX-License-Identifier: GPL-3.0-or-later
//! The mod pack integration test: every built-in mod enabled together, at the sizes the owner plays (800x600,
//! 1920x1080, 2560x1440). Two properties, both from the pack's stacking rule (`mods::layout`):
//!
//! - no panel overlaps another (the corners stack inwards; two panels that ask for the same corner line up), and
//! - nothing leaves the frame (every panel's rectangle and every pixel a mod draws is inside it, and the optional
//!   bottom HUD's strip stays clear).
//!
//! The test needs no window, no install and no save: it drives the manager with an empty snapshot and a recording
//! draw context.

use mods::profile::Profile;
use mods::{default_registry, DrawContext, Manager, PanelRect, WorldSnapshot};

/// Every built-in mod, enabled with its defaults.
fn all_enabled() -> Profile {
    let mut p = Profile::vanilla();
    p.name = "all".to_string();
    for entry in default_registry().iter() {
        p.entries.push(mods::ModEntry { id: entry.info.id.to_string(), enabled: true, settings: Default::default() });
    }
    p
}

/// A draw context that records every rectangle and text call, and refuses nothing.
#[derive(Default)]
struct Recorder {
    w: i32,
    h: i32,
    rects: Vec<(i32, i32, i32, i32)>,
    texts: Vec<(i32, i32)>,
}

impl DrawContext for Recorder {
    fn width(&self) -> i32 {
        self.w
    }
    fn height(&self) -> i32 {
        self.h
    }
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
        self.rects.push((x, y, w, h));
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
        self.rects.push((x, y, w, h));
    }
    fn text(&mut self, x: i32, y: i32, _s: &str) -> i32 {
        self.texts.push((x, y));
        x
    }
    fn text_width(&self, s: &str) -> i32 {
        6 * s.chars().count() as i32
    }
}

fn overlaps(a: &PanelRect, b: &PanelRect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

#[test]
fn the_whole_pack_draws_without_panels_overlapping_or_leaving_the_frame() {
    let registry = default_registry();
    let mut manager = Manager::new(registry, all_enabled(), None);
    for &(w, h) in &[(800, 600), (1920, 1080), (2560, 1440)] {
        // the bottom HUD's strip, when that mod is on, is out of bounds for every panel
        let hud = mods::HUD_HEIGHT;
        let panels = manager.panels((w, h), hud);
        let named: Vec<&str> = panels.iter().map(|p| p.id.as_str()).collect();
        assert!(named.contains(&"minimap") && named.contains(&"unitinfo") && named.contains(&"eventlog"), "{named:?}");
        for p in &panels {
            assert!(p.x >= 0 && p.y >= 0, "{p:?} at {w}x{h}");
            assert!(p.x + p.w <= w && p.y + p.h <= h, "{p:?} leaves the {w}x{h} frame");
            assert!(p.y + p.h <= h - hud, "{p:?} sits on the bottom HUD's strip at {w}x{h}");
        }
        for (i, a) in panels.iter().enumerate() {
            for b in panels.iter().skip(i + 1) {
                assert!(!overlaps(a, b), "{} and {} overlap at {w}x{h}: {a:?} {b:?}", a.id, b.id);
            }
        }
        // the draw pass: everything a mod paints stays inside the frame
        let snap = WorldSnapshot { week: 10, ..Default::default() };
        let mut ctx = Recorder { w, h, ..Default::default() };
        manager.draw(&mut ctx, &snap);
        for &(x, y, rw, rh) in &ctx.rects {
            assert!(x >= 0 && y >= 0 && x + rw <= w && y + rh <= h, "a mod drew ({x}, {y}) {rw}x{rh} outside {w}x{h}");
        }
        for &(x, y) in &ctx.texts {
            assert!((0..w).contains(&x) && (0..h).contains(&y), "a mod drew text at ({x}, {y}) outside {w}x{h}");
        }
    }
}

#[test]
fn the_default_corners_put_the_minimap_bottom_left_and_stack_the_two_top_right_panels() {
    let mut manager = Manager::new(default_registry(), all_enabled(), None);
    let panels = manager.panels((800, 600), mods::HUD_HEIGHT);
    let at = |id: &str| panels.iter().find(|p| p.id == id).unwrap().clone();
    let (mm, ui, ev) = (at("minimap"), at("unitinfo"), at("eventlog"));
    assert_eq!((mm.x, mm.y + mm.h), (6, 600 - mods::HUD_HEIGHT - 6), "the minimap keeps the bottom-left corner");
    assert_eq!(ui.y, 6, "the unit info keeps the top-right corner");
    assert_eq!(ev.y, ui.y + ui.h + 4, "the event log stacks under the unit info");
    assert_eq!(ui.x + ui.w, 800 - 6, "the unit info is right-aligned to the edge");
    assert_eq!(ev.x + ev.w, 800 - 6, "and so is the event log (the same column, right-aligned)");
}
