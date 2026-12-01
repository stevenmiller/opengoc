// SPDX-License-Identifier: GPL-3.0-or-later
use crate::overlay::{DrawContext, Hotkey, InputEvent, InputResult, Mod, WorldSnapshot};
pub const HOTKEYS: &[Hotkey] = &[Hotkey {
    keys: "Ctrl+H",
    description: "Toggle hotkey help",
}];

#[derive(Default)]
pub struct HotkeyHelp {
    open: bool,
}

impl Mod for HotkeyHelp {
    fn hotkeys(&self) -> &'static [Hotkey] {
        HOTKEYS
    }

    fn input(&mut self, event: InputEvent) -> InputResult {
        if let InputEvent::Key {
            vk,
            ctrl: true,
            repeat: false,
        } = event
        {
            if vk & 0xFFFF == b'H' as u32 {
                self.open = !self.open;
                return InputResult::CONSUMED;
            }
        }
        if self.open && matches!(event, InputEvent::Click { .. } | InputEvent::Wheel { .. }) {
            InputResult::CONSUMED
        } else {
            InputResult::NONE
        }
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        if !self.open {
            return;
        }
        let width = ctx.width().saturating_sub(24).clamp(1, 360);
        let height = (56 + snap.hotkeys.len() as i32 * 16)
            .min(ctx.height().saturating_sub(24))
            .max(1);
        let x = (ctx.width() - width) / 2;
        let y = (ctx.height() - height) / 2;
        ctx.fill(x, y, width, height, 0xD0BC8C);
        ctx.rect(x, y, width, height, 0x604020);
        ctx.text(x + 12, y + 10, "Hotkey help (Ctrl+H to close)");
        for (i, row) in snap
            .hotkeys
            .iter()
            .take(((height - 48) / 16) as usize)
            .enumerate()
        {
            ctx.text(
                x + 12,
                y + 30 + i as i32 * 16,
                &format!("{}  {}", row.keys, row.description),
            );
        }
    }

    fn is_modal(&self) -> bool {
        self.open
    }
}

impl HotkeyHelp {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(Self::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Texts(Vec<String>);
    impl DrawContext for Texts {
        fn width(&self) -> i32 {
            640
        }
        fn height(&self) -> i32 {
            480
        }
        fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
            self.0.push(format!("{x},{y}:{s}"));
            x + s.len() as i32
        }
        fn text_width(&self, s: &str) -> i32 {
            s.len() as i32
        }
    }

    #[test]
    fn declared_keys_toggle_a_modal_overlay_with_supplied_game_and_mod_rows() {
        let mut help = HotkeyHelp::default();
        assert!(!help.is_modal());
        let key = InputEvent::Key {
            vk: b'H' as u32,
            ctrl: true,
            repeat: false,
        };
        assert_eq!(help.input(key), InputResult::CONSUMED);
        assert!(help.is_modal());
        let snap = WorldSnapshot {
            hotkeys: vec![
                Hotkey {
                    keys: "P",
                    description: "Pause",
                },
                Hotkey {
                    keys: "Ctrl+P",
                    description: "Palette",
                },
            ],
            ..Default::default()
        };
        let mut ctx = Texts::default();
        help.draw(&mut ctx, &snap);
        assert!(ctx.0.iter().any(|line| line.contains("Pause")));
        assert!(ctx.0.iter().any(|line| line.contains("Palette")));
        assert_eq!(help.input(key), InputResult::CONSUMED);
        assert!(!help.is_modal());
    }
}
