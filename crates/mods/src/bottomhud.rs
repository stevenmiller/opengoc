// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional compact bottom HUD. The existing weekly clock and street order sprites dock here.
//! Person order controls dispatch through the original tagged-window messages; the complete
//! original person/business windows remain available through an explicitly secondary button.

use crate::overlay::{BusinessSnapshot, DrawContext, InputEvent, InputResult, Mod, Request, ViewKind, WorldSnapshot};

pub const HEIGHT: i32 = 100; // the original clock starts at screen height - 100 and is 88 px tall
const EDGE: u32 = 0x604020;
const BTN: u32 = 0xe6d3a4;
const DISABLED: u32 = 0xd5c8ae;
const INK: u32 = 0x000000;
const DISABLED_INK: u32 = 0x61564c;
const ORDER_STEP: i32 = 22;

/// Shared with the game's live preview drawing. Its client is 72 x 76, with a 2 px frame.
pub fn portrait_origin(w: i32, h: i32) -> (i32, i32) {
    ((w - 100 - 82).max(0), h - HEIGHT + 7)
}

/// Shared with the original-icon drawing, so hot zones and artwork always coincide.
pub fn order_origin(w: i32, h: i32) -> (i32, i32) {
    let (portrait_x, _) = portrait_origin(w, h);
    ((portrait_x - 6 * ORDER_STEP - 12).max(0), h - HEIGHT + 74)
}

/// A rectangle in frame coordinates (left, top, width, height).
type Rect = (i32, i32, i32, i32);

fn contains((x, y, w, h): Rect, px: i32, py: i32) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

#[derive(Default)]
pub struct BottomHud {
    panel: Option<Rect>,
    follow: Option<Rect>,
    details: Option<Rect>,
    person_controls: [Option<Rect>; 3],
    person_states: Option<[u8; 3]>,
    orders: Option<(i32, i32, [u8; 6])>,
}

impl BottomHud {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::<BottomHud>::default()
    }

    /// The mod draws from a copied snapshot; its buttons request existing game commands only.
    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.panel = None;
        self.follow = None;
        self.details = None;
        self.person_controls = [None; 3];
        self.person_states = None;
        self.orders = None;
        if !matches!(snap.view, ViewKind::Street | ViewKind::Plan) {
            return;
        }
        let y = ctx.height() - HEIGHT;
        // The last 100 px belong to the game's interactive clock; not even a transparent mod
        // rectangle should intercept its speed controls. The panel and map have separate hit areas.
        let body_w = (ctx.width() - 100).max(0);
        self.panel = Some((0, y, body_w, HEIGHT));
        let (portrait_x, _) = portrait_origin(ctx.width(), ctx.height());
        let text_w = portrait_x - 20;
        if let Some(states) = snap.order_buttons {
            let (x, row) = order_origin(ctx.width(), ctx.height());
            self.orders = Some((x, row, states));
            ctx.text_colored(x, y + 54, "Street orders", INK);
        }
        if let Some(BusinessSnapshot { title, tile, kind, status }) = &snap.business {
            ctx.text_colored(10, y + 5, &fit(ctx, &format!("{title}  |  Week {}", snap.week.saturating_add(1)), body_w - 22), INK);
            ctx.text_colored(10, y + 27, &fit(ctx, &format!("{status}  |  building type {kind}  |  tile {},{}", tile.0, tile.1), body_w - 22), INK);
            self.details = Some(button(ctx, 10, y + 72, "Open original business window", true));
        } else if let Some(id) = snap.focus_id {
            let name = snap.focus_name.as_deref().filter(|s| !s.is_empty()).unwrap_or("Character");
            let focus = snap.actors.iter().find(|a| a.obj_id == id);
            ctx.text_colored(10, y + 5, &fit(ctx, &format!("{name}  |  Week {}", snap.week.saturating_add(1)), text_w), INK);
            let status = snap.focus_status.as_deref().filter(|s| !s.is_empty()).unwrap_or("No current status");
            ctx.text_colored(10, y + 23, &fit(ctx, status, text_w), INK);
            let detail = match focus {
                Some(a) => {
                    let life = if a.life == 0 { "active" } else { "inactive" };
                    let fight = a.fight_health.map(|n| format!("  |  fight {n}/15")).unwrap_or_default();
                    format!("{}  |  tile {},{}  |  {life}{fight}", snap.weapon_label(a.weapon), a.x, a.y)
                }
                None => "Not visible in the street projection".into(),
            };
            let controls_right = self.orders.map_or(portrait_x, |(x, _, _)| x) - 16;
            ctx.text_colored(10, y + 41, &fit(ctx, &detail, controls_right), INK);
            if let Some(states) = snap.person_controls {
                self.person_states = Some(states);
                let mut x = 10;
                for (i, label) in ["Cancel order", if states[1] == 1 { "Continue" } else { "Wait" }, "Exit vehicle"].into_iter().enumerate() {
                    let w = ctx.text_width(label) + 16;
                    if x + w > controls_right { break; }
                    self.person_controls[i] = Some(button(ctx, x, y + 54, label, states[i] != 2));
                    x += w + 7;
                }
            }
            let mut x = 10;
            if snap.focus_hood {
                let label = if snap.follow_id == Some(id) { "Stop follow" } else { "Follow" };
                self.follow = Some(button(ctx, x, y + 76, label, true));
                x += self.follow.unwrap().2 + 8;
            }
            self.details = Some(button(ctx, x, y + 76, "Open original window", true));
        } else {
            ctx.text_colored(10, y + 5, &format!("Week {}", snap.week.saturating_add(1)), INK);
            ctx.text_colored(10, y + 31, &fit(ctx, "Select a gangster or business to see its status and available actions.", body_w - 22), INK);
        }
    }
}

fn fit(ctx: &dyn DrawContext, line: &str, max: i32) -> String {
    if max <= 0 {
        return String::new();
    }
    if ctx.text_width(line) <= max {
        return line.to_string();
    }
    let mut out = String::new();
    for c in line.chars() {
        let next = format!("{out}{c}...");
        if ctx.text_width(&next) > max {
            break;
        }
        out.push(c);
    }
    out.push_str("...");
    out
}

fn button(ctx: &mut dyn DrawContext, x: i32, y: i32, label: &str, enabled: bool) -> Rect {
    let w = ctx.text_width(label) + 16;
    let r = (x, y, w, 19);
    ctx.fill(x, y, w, 19, if enabled { BTN } else { DISABLED });
    ctx.rect(x, y, w, 19, EDGE);
    ctx.text_colored(x + 8, y + 2, label, if enabled { INK } else { DISABLED_INK });
    r
}

impl Mod for BottomHud {
    fn input(&mut self, event: InputEvent) -> InputResult {
        match event {
            InputEvent::Click { x, y, right: false } if self.orders.is_some_and(|(ox, oy, _)| contains((ox, oy, 6 * ORDER_STEP, ORDER_STEP), x, y)) => {
                let (ox, _, states) = self.orders.unwrap();
                let i = ((x - ox) / ORDER_STEP) as usize;
                if states[i] == 2 { InputResult::CONSUMED } else { InputResult::request(Request::OrderButton(i as u8)) }
            }
            InputEvent::Click { x, y, right: false } if self.person_controls.iter().any(|r| r.is_some_and(|r| contains(r, x, y))) => {
                let i = self.person_controls.iter().position(|r| r.is_some_and(|r| contains(r, x, y))).unwrap();
                if self.person_states.is_some_and(|s| s[i] == 2) { InputResult::CONSUMED } else { InputResult::request(Request::PersonControl(i as u8)) }
            }
            InputEvent::Click { x, y, right: false } if self.follow.is_some_and(|r| contains(r, x, y)) => {
                InputResult::request(Request::ToggleFollow)
            }
            InputEvent::Click { x, y, right: false } if self.details.is_some_and(|r| contains(r, x, y)) => {
                InputResult::request(Request::OpenDetails)
            }
            // The band is not the street/plan. Do not let a click on empty space select or issue an
            // order to the hidden map beneath; leave the right edge to the real clock's input path.
            InputEvent::Click { x, y, .. } if self.panel.is_some_and(|r| contains(r, x, y)) => InputResult::CONSUMED,
            _ => InputResult::NONE,
        }
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.draw(ctx, snap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{ActorSnapshot, StreetCam};
    use std::cell::RefCell;

    struct Ctx(RefCell<Vec<String>>);
    impl DrawContext for Ctx {
        fn width(&self) -> i32 { 800 }
        fn height(&self) -> i32 { 600 }
        fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn text(&mut self, x: i32, _: i32, s: &str) -> i32 { self.0.borrow_mut().push(s.to_string()); x + s.len() as i32 * 7 }
        fn text_colored(&mut self, x: i32, _: i32, s: &str, rgb: u32) -> i32 {
            self.0.borrow_mut().push(format!("#{rgb:06x}:{s}")); x + s.len() as i32 * 7
        }
        fn text_width(&self, s: &str) -> i32 { s.len() as i32 * 7 }
    }
    fn ctx() -> Ctx { Ctx(RefCell::new(Vec::new())) }
    fn click(x: i32, y: i32) -> InputEvent { InputEvent::Click { x, y, right: false } }

    #[test]
    fn selection_business_and_buttons_take_only_the_band() {
        let mut hud = BottomHud::default();
        let mut snap = WorldSnapshot { view: ViewKind::Street, week: 25, street: Some(StreetCam { centre_tile: (100, 50), zoom_quarters: 4, pointer: None, client: (0, 0) }), ..Default::default() };
        let mut c = ctx();
        hud.draw(&mut c, &snap);
        assert_eq!(hud.input(click(100, 10)), InputResult::NONE, "the toolbar stays active");
        assert_eq!(hud.input(click(100, 590)), InputResult::CONSUMED, "no click-through to street");
        assert_eq!(hud.input(click(750, 590)), InputResult::NONE, "the game's own clock still gets the click");
        assert!(c.0.borrow().join("|").contains("Week 26"));

        snap.business = Some(BusinessSnapshot { title: "The Shop".into(), tile: (12, 34), kind: 3, status: "Open".into() });
        hud.draw(&mut c, &snap);
        assert!(c.0.borrow().join("|").contains("The Shop"));
        assert_eq!(hud.input(click(15, 580)), InputResult::request(Request::OpenDetails));
        assert!(c.0.borrow().iter().any(|t| t.starts_with("#000000:The Shop")), "HUD ink is black");
        snap.business = None;
        snap.focus_id = Some(12);
        snap.focus_name = Some("Jane Doe".into());
        snap.focus_status = Some("Recruiting a lawyer".into());
        snap.focus_hood = true;
        snap.person_controls = Some([0, 1, 2]);
        snap.follow_id = Some(12);
        snap.actors.push(ActorSnapshot {
            id: 55, obj_id: 12, class: 0x1C, x: 30, y: 40, sub_x: 0, sub_y: 0, look: 0,
            facing: 0, facing2: 0, frame: 0, action: 0, anim: 0, life: 0, flags: 0, seen: [0; 4],
            order_mark: false, weapon: 2, goal_kind: Some(7), fight_health: None, fight_stance: 0,
            rider_id: None, height: 0, is_vehicle: false, is_train: false,
        });
        hud.draw(&mut c, &snap);
        assert!(c.0.borrow().join("|").contains("Jane Doe"));
        assert!(c.0.borrow().join("|").contains("Recruiting a lawyer"));
        assert_eq!(hud.input(click(15, 580)), InputResult::request(Request::ToggleFollow));
        let (dx, dy, _, _) = hud.details.unwrap();
        assert_eq!(hud.input(click(dx + 5, dy + 5)), InputResult::request(Request::OpenDetails));
        for (i, expected) in [Request::PersonControl(0), Request::PersonControl(1)].into_iter().enumerate() {
            let (x, y, _, _) = hud.person_controls[i].unwrap();
            assert_eq!(hud.input(click(x + 5, y + 5)), InputResult::request(expected));
        }
        let (x, y, _, _) = hud.person_controls[2].unwrap();
        assert_eq!(hud.input(click(x + 5, y + 5)), InputResult::CONSUMED, "disabled Exit vehicle");
        assert_eq!(portrait_origin(800, 600).1 + 76, 583, "preview remains above HUD bottom");
        snap.order_buttons = Some([0, 2, 1, 0, 0, 0]);
        hud.draw(&mut c, &snap);
        let (ox, oy) = order_origin(800, 600);
        assert_eq!(hud.input(click(ox + 10, oy + 10)), InputResult::request(Request::OrderButton(0)));
        assert_eq!(hud.input(click(ox + 32, oy + 10)), InputResult::CONSUMED, "disabled original button");
        assert_eq!(hud.input(click(ox + 5 * ORDER_STEP + 10, oy + 10)), InputResult::request(Request::OrderButton(5)));
        snap.view = ViewKind::Organiser;
        hud.draw(&mut c, &snap);
        assert_eq!(hud.input(click(15, 580)), InputResult::NONE, "no HUD over organiser");
    }
}
