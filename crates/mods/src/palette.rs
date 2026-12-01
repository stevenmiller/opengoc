// SPDX-License-Identifier: GPL-3.0-or-later
//! The command palette: Ctrl+P (or F10) opens a list of commands the port already offers, and the chosen one is run
//! through the ordinary command path (the same code a key or button press reaches). It is a mod like any
//! other: off by default, read-only (it reads the snapshot to know which commands the current view can
//! take) and it never dispatches anything itself — it returns a [`Request`] and the app validates it.
//!
//! The commands are only the existing ones ([`Request`]): fit view (the street zoom's 1x), zoom in / out
//! (the same zoom path), open orders (the street view's order column), begin week (the organiser's
//! the streets button), confirm and cancel (the app's Enter / Esc). A command the current view cannot take
//! is not listed at all, so the palette never offers a No-Op: the list is built from the last snapshot's
//! view, the selected hoods and the hovered actor.
//!
//! Key: **Ctrl+P** opens it (**F10** remains an alias); Up / Down choose; Enter runs; Esc closes. While it is open it
//! takes the keys and (as a modal overlay) the game swallows clicks and characters.

use crate::overlay::{DrawContext, Hotkey, InputEvent, InputResult, Mod, Request, ViewKind, WorldSnapshot};

/// The palette's standard shortcut: Ctrl+P.
pub const KEY: u32 = 0x50;
/// The original shortcut remains as a compatibility alias.
pub const LEGACY_KEY: u32 = 0x79;

// The palette's own colours.
const PANEL: u32 = 0x2a2a30;
const EDGE: u32 = 0x606068;
const CURSOR: u32 = 0x404060;
const RULE: u32 = 0x606068;

/// One entry of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub label: &'static str,
    pub request: Request,
}

/// The commands the current view offers, from the snapshot's copied facts only.
pub fn commands(snap: &WorldSnapshot) -> Vec<Command> {
    let street = snap.view == ViewKind::Street;
    let organiser = snap.view == ViewKind::Organiser;
    let mut out = Vec::new();
    if street {
        out.push(Command { label: "Fit view (street zoom 1x)", request: Request::FitView });
        out.push(Command { label: "Zoom in", request: Request::ZoomIn });
        out.push(Command { label: "Zoom out", request: Request::ZoomOut });
    }
    // The order column needs a selection (or a hovered hood) to be about something.
    let has_hood = !snap.selected_ids.is_empty() || snap.hovered().is_some();
    if street && has_hood {
        out.push(Command { label: "Open orders for the selected hoods", request: Request::OpenOrders });
    }
    if organiser {
        out.push(Command { label: "Begin Week (Hit the streets!)", request: Request::BeginWeek });
    }
    out.push(Command { label: "Confirm", request: Request::Confirm });
    out.push(Command { label: "Cancel", request: Request::Cancel });
    out
}

/// The command palette.
pub struct Palette {
    open: bool,
    cursor: usize,
    /// The commands of the open palette (fixed while it is open, from the snapshot seen at the key).
    items: Vec<Command>,
    /// The last snapshot's facts the key needs: whether the street view was shown and whether it had a
    /// hood to act on. Copied values only.
    last_view: ViewKind,
    last: WorldSnapshot,
}

impl Palette {
    pub fn new() -> Palette {
        Palette { open: false, cursor: 0, items: Vec::new(), last_view: ViewKind::None, last: WorldSnapshot::default() }
    }

    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(Palette::new())
    }

    fn open(&mut self) {
        self.open = true;
        self.cursor = 0;
        self.items = commands(&self.last);
    }

    fn close(&mut self) {
        self.open = false;
        self.items.clear();
    }

    fn pick(&mut self) -> InputResult {
        let Some(c) = self.items.get(self.cursor).copied() else { return InputResult::CONSUMED };
        self.close();
        InputResult::request(c.request)
    }

    fn draw_panel(&self, ctx: &mut dyn DrawContext) {
        if !self.open {
            return;
        }
        let w = ctx.width();
        let h = ctx.height();
        if w <= 0 || h <= 0 {
            return;
        }
        let row_h = 18;
        let pw = 340;
        let ph = 34 + self.items.len().max(1) as i32 * row_h + 26;
        let (px, py) = ((w - pw) / 2, (h - ph) / 2);
        // A floating box: the game stays visible around it (unlike the manager screen, which owns the frame).
        ctx.fill(px, py, pw, ph, PANEL);
        ctx.rect(px, py, pw, ph, EDGE);
        ctx.text(px + 10, py + 8, "Commands (Ctrl+P)");
        ctx.fill(px + 8, py + 26, pw - 16, 1, RULE);
        if self.items.is_empty() {
            ctx.text(px + 12, py + 34, "(no command for this view)");
        }
        for (i, c) in self.items.iter().enumerate() {
            let y = py + 32 + i as i32 * row_h;
            if i == self.cursor {
                ctx.fill(px + 8, y - 3, pw - 16, row_h, CURSOR);
            }
            ctx.text(px + 14, y, c.label);
        }
        ctx.fill(px + 8, py + ph - 22, pw - 16, 1, RULE);
        ctx.text(px + 10, py + ph - 16, "Up / Down choose - Enter run - Esc close - F10 alias");
    }
}

impl Mod for Palette {
    fn hotkeys(&self) -> &'static [Hotkey] { &[
        Hotkey { keys: "Ctrl+P / F10", description: "Open command palette" },
    ] }

    fn input(&mut self, e: InputEvent) -> InputResult {
        let InputEvent::Key { vk, ctrl, repeat } = e else {
            // A modal overlay takes clicks and wheel turns while open.
            return if self.open { InputResult::CONSUMED } else { InputResult::NONE };
        };
        let vk = vk & 0xFFFF;
        if !self.open {
            if ((vk == KEY && ctrl) || (vk == LEGACY_KEY && !ctrl)) && !repeat {
                self.open();
                return InputResult::CONSUMED;
            }
            return InputResult::NONE;
        }
        if repeat {
            return InputResult::CONSUMED;
        }
        match vk {
            0x1B => {
                self.close();
                InputResult::CONSUMED
            }
            0x26 => {
                self.cursor = self.cursor.saturating_sub(1);
                InputResult::CONSUMED
            }
            0x28 => {
                if !self.items.is_empty() {
                    self.cursor = (self.cursor + 1).min(self.items.len() - 1);
                }
                InputResult::CONSUMED
            }
            0x0D | 0x20 => self.pick(),
            LEGACY_KEY if !ctrl => {
                self.close();
                InputResult::CONSUMED
            }
            KEY if ctrl => {
                self.close();
                InputResult::CONSUMED
            },
            _ => InputResult::CONSUMED,
        }
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        // Remember the copied facts the open key builds the list from (no world, no write).
        self.last_view = snap.view;
        self.last = WorldSnapshot {
            view: snap.view,
            selected_ids: snap.selected_ids.clone(),
            hover_id: snap.hover_id,
            ..WorldSnapshot::default()
        };
        self.draw_panel(ctx);
    }

    fn is_modal(&self) -> bool {
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::ActorSnapshot;

    fn actor(id: u32) -> ActorSnapshot {
        ActorSnapshot {
            id,
            obj_id: id,
            class: 0x1C,
            x: 0,
            y: 0,
            sub_x: 0,
            sub_y: 0,
            look: 0,
            facing: 0,
            facing2: 0,
            frame: 0,
            action: 0,
            anim: 0,
            life: 0,
            flags: 0x1_0001,
            seen: [0; 4],
            order_mark: false,
            weapon: 1,
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            rider_id: None,
            height: 0,
            is_vehicle: false,
            is_train: false,
        }
    }

    fn key(m: &mut Palette, vk: u32) -> InputResult {
        m.input(InputEvent::Key { vk, ctrl: false, repeat: false })
    }

    fn ctrl_key(m: &mut Palette, vk: u32) -> InputResult {
        m.input(InputEvent::Key { vk, ctrl: true, repeat: false })
    }

    #[test]
    fn the_list_follows_the_view_and_is_never_empty() {
        let mut street = WorldSnapshot { view: ViewKind::Street, ..WorldSnapshot::default() };
        let c = commands(&street);
        assert!(c.iter().any(|c| c.request == Request::FitView));
        assert!(!c.iter().any(|c| c.request == Request::OpenOrders), "no hood selected or hovered");
        assert!(c.iter().any(|c| c.request == Request::Confirm));
        street.selected_ids = vec![3];
        assert!(commands(&street).iter().any(|c| c.request == Request::OpenOrders));

        let plan = WorldSnapshot { view: ViewKind::Plan, ..WorldSnapshot::default() };
        let c = commands(&plan);
        assert_eq!(c.iter().map(|c| c.request).collect::<Vec<_>>(), vec![Request::Confirm, Request::Cancel]);

        let org = WorldSnapshot { view: ViewKind::Organiser, ..WorldSnapshot::default() };
        assert!(commands(&org).iter().any(|c| c.request == Request::BeginWeek));
    }

    #[test]
    fn ctrl_p_opens_takes_keys_and_returns_a_request() {
        let mut m = Palette::new();
        let snap = WorldSnapshot { view: ViewKind::Street, hover_id: Some(1), actors: vec![actor(1)], ..WorldSnapshot::default() };
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &snap);
        assert_eq!(key(&mut m, 0x41), InputResult::NONE, "nothing while closed");
        assert!(ctrl_key(&mut m, KEY).consumed);
        assert!(m.is_modal());
        // Down to "Zoom in", Enter: the request comes back and the palette closes.
        assert_eq!(key(&mut m, 0x28), InputResult::CONSUMED);
        let r = key(&mut m, 0x0D);
        assert_eq!(r, InputResult::request(Request::ZoomIn));
        assert!(!m.is_modal());

        // Esc closes without a request.
        ctrl_key(&mut m, KEY);
        assert_eq!(key(&mut m, 0x1B), InputResult::CONSUMED);
        assert!(!m.is_modal());
    }

    #[test]
    fn f10_remains_an_alias_for_ctrl_p() {
        let mut m = Palette::new();
        assert!(key(&mut m, LEGACY_KEY).consumed);
        assert!(m.is_modal());
        assert_eq!(key(&mut m, LEGACY_KEY), InputResult::CONSUMED);
        assert!(!m.is_modal());
    }

    #[test]
    fn a_plan_palette_offers_confirm_and_cancel_only() {
        let mut m = Palette::new();
        let snap = WorldSnapshot { view: ViewKind::Plan, ..WorldSnapshot::default() };
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &snap);
        ctrl_key(&mut m, KEY);
        let r = key(&mut m, 0x0D);
        assert_eq!(r, InputResult::request(Request::Confirm));
    }

    #[test]
    fn clicks_are_taken_only_while_open() {
        let mut m = Palette::new();
        let click = InputEvent::Click { x: 1, y: 2, right: false };
        assert_eq!(m.input(click), InputResult::NONE);
        m.open();
        assert_eq!(m.input(click), InputResult::CONSUMED);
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
