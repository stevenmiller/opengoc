// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimal third-party mod example. It only reads the copied view kind and draws text.

use mods::{DrawContext, Mod, ModInfo, Registry, Settings, ViewKind, WorldSnapshot};

/// Constructor handed to the host registry when this crate is linked into a game build.
pub fn new_boxed() -> Box<dyn Mod> {
    Box::new(HelloMod)
}

/// Add this mod to a host application's registry. This is static Rust registration, not runtime plugin loading.
pub fn register(registry: &mut Registry) {
    registry.register(
        ModInfo {
            id: "hello",
            label: "Hello",
            description: "A minimal example overlay (read-only).",
            settings: &[],
        },
        new_boxed,
    );
}

struct HelloMod;

impl Mod for HelloMod {
    fn init(&mut self, _settings: &Settings) {}

    fn draw(&mut self, ctx: &mut dyn DrawContext, snapshot: &WorldSnapshot) {
        if snapshot.view == ViewKind::Street {
            ctx.text(12, 12, "Hello, OpenGOC!");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TextOnly(Vec<String>);

    impl DrawContext for TextOnly {
        fn width(&self) -> i32 {
            640
        }

        fn height(&self) -> i32 {
            480
        }

        fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}

        fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}

        fn text(&mut self, x: i32, y: i32, value: &str) -> i32 {
            self.0.push(format!("{x},{y}:{value}"));
            x + value.len() as i32
        }

        fn text_width(&self, value: &str) -> i32 {
            value.len() as i32
        }
    }

    #[test]
    fn registers_and_draws_without_game_files() {
        assert_eq!(mods::MOD_API_VERSION, 3);
        let mut registry = Registry::new();
        register(&mut registry);
        assert_eq!(registry.lookup("hello").unwrap().info.label, "Hello");

        let mut profile = mods::Profile::vanilla().renamed("hello-test");
        profile.set_enabled("hello", true);
        let mut manager = mods::Manager::new(registry, profile, None);
        let mut ctx = TextOnly::default();
        manager.draw(
            &mut ctx,
            &WorldSnapshot {
                view: ViewKind::Street,
                ..WorldSnapshot::default()
            },
        );
        assert_eq!(ctx.0, ["12,12:Hello, OpenGOC!"]);

        ctx.0.clear();
        manager.draw(
            &mut ctx,
            &WorldSnapshot {
                view: ViewKind::Plan,
                ..WorldSnapshot::default()
            },
        );
        assert!(ctx.0.is_empty(), "example is street-only");
    }
}
