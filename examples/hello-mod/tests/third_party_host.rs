// SPDX-License-Identifier: GPL-3.0-or-later
use mods::{DrawContext, Manager, Profile, Registry, ViewKind, WorldSnapshot};

#[derive(Default)]
struct Capture(Vec<String>);
impl DrawContext for Capture {
    fn width(&self) -> i32 {
        640
    }
    fn height(&self) -> i32 {
        480
    }
    fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
    fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
    fn text(&mut self, x: i32, y: i32, text: &str) -> i32 {
        self.0.push(format!("{x},{y}:{text}"));
        x + text.len() as i32
    }
    fn text_width(&self, text: &str) -> i32 {
        text.len() as i32
    }
}

/// Compile and exercise the published integration shape from a separate integration-test crate.
#[test]
fn third_party_crate_registers_and_runs_against_the_public_api() {
    assert_eq!(mods::MOD_API_VERSION, 3);
    let mut registry = Registry::new();
    hello_mod_template::register(&mut registry);
    let mut profile = Profile::vanilla().renamed("external-test");
    profile.set_enabled("hello", true);
    let mut host = Manager::new(registry, profile, None);
    assert_eq!(host.active_ids(), ["hello"]);
    let mut frame = Capture::default();
    host.draw(
        &mut frame,
        &WorldSnapshot {
            view: ViewKind::Street,
            ..Default::default()
        },
    );
    assert_eq!(frame.0, ["12,12:Hello, OpenGOC!"]);
}
