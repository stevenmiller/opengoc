// SPDX-License-Identifier: GPL-3.0-or-later
//! The unit-info mod: hovered and selected people and vehicles in the street view, drawn from the snapshot only.
//!
//! Which hoods: the act the street view's own code performs (docs/mods-person-data.md §2). The city's
//! person hit test (0x5C6010, `street_ui::Street::person_at`) finds the hood under the cursor; the `game`
//! crate copies his game id into the snapshot's `hover_id`. The selection is the street view's click
//! selection, which its `toggle` / `clear` keep in two places: the front-end id list
//! (`WorldSnapshot::selected_ids`) and bits 12..16 of each hood's `+0x84` flags word (carried in
//! `ActorSnapshot::flags`). This mod reads both; it never writes either.
//!
//! What it shows per hood (classes 0x1C, 0x1D, 0x1F): the game id, the gang index and the current weapon.
//! Other people and vehicles show their carried class, tile position and facing; vehicles also show their
//! carried train/rider markers. No names or derived simulation facts are invented. The weapon is the decoded
//! `Hood.weapon` `+0xC4` field (`sim::combat::kind`); its label is the install's own table text, read by
//! the `game` crate at run time (the comment line above the row the hood's shots use, from
//! `Data\Hit Table`). Without that text the mod shows the plain kind number as "weapon #n" (its own
//! wording).
//!
//! Health: the original has no persistent per-person health; the only health it keeps is the **fight
//! health** of a close fight, bits 10..13 of the fight goal's `+0x10` word (0..15, 15 when the fight goal is
//! created; `Melee_receive` 0x465C20 lowers it and clamps at 0). The street projection carries it (with the
//! stance in bits 14..15) when a kind-13 goal is at the person's head, and the mod shows it as
//! "health n / 15", with "down" for a knocked-down stance and "not in a fight" otherwise; the head goal's
//! kind is shown as "order #k". Evidence and the emulator run: docs/mods-person-data.md §5.

use crate::overlay::{
    is_selected, DrawContext, InputEvent, InputResult, Mod, Settings, ViewKind, WorldSnapshot,
};
use crate::registry::UNITINFO_SETTINGS;

// The panel's own colours (plain, layer-owned).
const PANEL: u32 = 0x202028;
const EDGE: u32 = 0x606068;
const RULE: u32 = 0x606068;
const HOVER: u32 = 0x404060;

/// Which corner the panel sits in (the `corner` setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corner {
    TopRight,
    BottomRight,
    TopLeft,
    BottomLeft,
}

impl Corner {
    fn panel_corner(self) -> crate::overlay::PanelCorner {
        match self {
            Corner::TopLeft => crate::overlay::PanelCorner::TopLeft,
            Corner::TopRight => crate::overlay::PanelCorner::TopRight,
            Corner::BottomLeft => crate::overlay::PanelCorner::BottomLeft,
            Corner::BottomRight => crate::overlay::PanelCorner::BottomRight,
        }
    }

    fn parse(v: &str) -> Corner {
        match v {
            "br" => Corner::BottomRight,
            "tl" => Corner::TopLeft,
            "bl" => Corner::BottomLeft,
            _ => Corner::TopRight,
        }
    }
}

/// The street-view unit-info overlay (read-only).
pub struct UnitInfo {
    corner: Corner,
}

impl UnitInfo {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(UnitInfo { corner: Corner::TopRight })
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        if snap.view != ViewKind::Street {
            return;
        }
        let hovered = snap.hovered().filter(|a| Self::is_target(a));
        // Hoods carry the original selection bits; other projected actors use the copied view selection ids.
        let selected: Vec<_> = snap
            .actors
            .iter()
            .filter(|a| Self::is_target(a) && (is_selected(a.flags) || snap.selected_ids.contains(&a.obj_id)))
            .collect();
        if hovered.is_none() && selected.is_empty() {
            return;
        }

        // A hood gets its weapon and fight/order state; other people and vehicles show only carried fields.
        let mut lines: Vec<(String, bool)> = Vec::new();
        if let Some(a) = hovered {
            let selected = Self::is_selected(a, snap);
            Self::append_actor_lines(&mut lines, a, snap, true, selected);
        }
        for a in &selected {
            Self::append_actor_lines(&mut lines, a, snap, false, Self::is_selected(a, snap));
        }

        let line_h = 16;
        let panel_w = 260;
        let panel_h = 8 + 14 + lines.len() as i32 * line_h + 6;
        let (w, h) = (ctx.width(), ctx.height());
        // the pack's stacking rule places the panel (the host's slot)
        let (px, py) = match snap.panel("unitinfo") {
            Some(r) => (r.x, r.y),
            None => match self.corner {
            Corner::TopRight => (w - panel_w - 8, 8),
            Corner::BottomRight => (w - panel_w - 8, h - snap.reserved_bottom - panel_h - 8),
            Corner::TopLeft => (8, 8),
                Corner::BottomLeft => (8, h - snap.reserved_bottom - panel_h - 8),
            },
        };
        ctx.fill(px, py, panel_w, panel_h, PANEL);
        ctx.rect(px, py, panel_w, panel_h, EDGE);
        ctx.text(px + 8, py + 5, "Hovered / selected");
        ctx.fill(px + 6, py + 19, panel_w - 12, 1, RULE);
        for (i, (l, is_hover)) in lines.iter().enumerate() {
            let y = py + 24 + i as i32 * line_h;
            if *is_hover {
                ctx.fill(px + 4, y - 2, panel_w - 8, line_h, HOVER);
            }
            ctx.text(px + 8, y, l);
        }
    }

    fn is_hood(a: &crate::overlay::ActorSnapshot) -> bool {
        matches!(a.class, 0x1C | 0x1D | 0x1F)
    }

    /// Actors accepted by the street hit-test: projected people and vehicles only.
    fn is_target(a: &crate::overlay::ActorSnapshot) -> bool {
        a.is_vehicle || (0x0F..=0x24).contains(&a.class)
    }

    fn is_selected(a: &crate::overlay::ActorSnapshot, snap: &WorldSnapshot) -> bool {
        if Self::is_hood(a) {
            is_selected(a.flags)
        } else {
            snap.selected_ids.contains(&a.obj_id)
        }
    }

    fn append_actor_lines(
        lines: &mut Vec<(String, bool)>,
        a: &crate::overlay::ActorSnapshot,
        snap: &WorldSnapshot,
        hovered: bool,
        selected: bool,
    ) {
        if Self::is_hood(a) {
            lines.push((Self::line(a, snap), hovered));
            lines.push((Self::position_line(a), hovered));
            lines.push((Self::state_line(a), hovered));
        } else {
            lines.push((Self::object_line(a, selected), hovered));
        }
    }

    /// One hood line: `#id g<gang> <weapon label>`, with the selection bits marked.
    fn line(a: &crate::overlay::ActorSnapshot, snap: &WorldSnapshot) -> String {
        let gang = a.flags & 0x1F;
        let mark = if is_selected(a.flags) { "*" } else { " " };
        format!("{mark}#{} g{} {}", a.id, gang, snap.weapon_label(a.weapon))
    }

    fn position_line(a: &crate::overlay::ActorSnapshot) -> String {
        format!("   tile {},{} facing {}", a.x, a.y, a.facing)
    }

    /// A concise view of carried fields; class, position and facing have no inferred meaning.
    fn object_line(a: &crate::overlay::ActorSnapshot, selected: bool) -> String {
        let kind = if a.is_vehicle { "vehicle" } else { "person" };
        let mark = if selected { "*" } else { " " };
        if a.is_vehicle {
            let train = if a.is_train { " train" } else { "" };
            let rider = a.rider_id.map(|id| format!(" rider #{}", id)).unwrap_or_default();
            format!("{mark}{kind} #{} class #{} tile {},{} facing {}{train}{rider}", a.id, a.class, a.x, a.y, a.facing)
        } else {
            format!("{mark}{kind} #{} class #{} tile {},{} facing {} life #{} action #{} anim #{}", a.id, a.class, a.x, a.y, a.facing, a.life, a.action, a.anim)
        }
    }

    /// The state line: the fight health (the only health the original has) and the head goal's kind.
    /// Wording is the mod's own; every number is a carried field.
    fn state_line(a: &crate::overlay::ActorSnapshot) -> String {
        let health = match a.fight_health {
            Some(h) => {
                let stance = match a.fight_stance {
                    0 => "",
                    1 => " hit",
                    2 | 3 => " down",
                    _ => "",
                };
                format!("health {h} / 15{stance}")
            }
            None => "not in a fight".to_string(),
        };
        match a.goal_kind {
            Some(k) => format!("   {health}, order #{k}"),
            None => format!("   {health}, no order"),
        }
    }
}

impl Mod for UnitInfo {
    /// The panel's size and its corner (the pack's stacking rule places it).
    fn panel(&self) -> Option<crate::overlay::PanelSpec> {
        // the worst case the panel grows to (a hovered actor plus a selected one, six lines): the stack reserves
        // that much so the panel below it never covers it whatever it shows
        Some(crate::overlay::PanelSpec { w: 260, h: 8 + 14 + 6 * 16 + 6, corner: self.corner.panel_corner() })
    }

    fn init(&mut self, settings: &Settings) {
        self.corner = Corner::parse(UNITINFO_SETTINGS[0].resolve(settings));
    }

    fn input(&mut self, _e: InputEvent) -> InputResult {
        InputResult::NONE // read-only
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.draw(ctx, snap);
    }
}

/// The selection bit mask this mod reads (for its tests).
#[cfg(test)]
const MARK: u32 = crate::overlay::SELECTION_BITS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::ActorSnapshot;
    use std::sync::Arc;

    fn actor(id: u32, class: u8, flags: u32, weapon: u8) -> ActorSnapshot {
        ActorSnapshot {
            id,
            obj_id: id,
            class,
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
            flags,
            seen: [0; 4],
            order_mark: false,
            weapon,
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            rider_id: None,
            height: 0,
            is_vehicle: false,
            is_train: false,
        }
    }

    fn snap() -> WorldSnapshot {
        WorldSnapshot {
            view: ViewKind::Street,
            player_gang: 1,
            hover_id: Some(7),
            actors: vec![
                actor(7, 0x1C, 0x0001, 1),
                actor(8, 0x1D, 0x1002 | MARK, 3),
                actor(9, 0x0D, 0, 0),
                actor(10, 0x1F, 0x0002 | MARK, 6),
            ],
            weapon_labels: Some(Arc::new(vec![None, Some("row one".into()), None, Some("row three".into())])),
            ..WorldSnapshot::default()
        }
    }

    #[test]
    fn lines_carry_id_gang_and_the_install_label() {
        let s = snap();
        assert_eq!(UnitInfo::line(&s.actors[0], &s), " #7 g1 row one");
        assert_eq!(UnitInfo::line(&s.actors[1], &s), "*#8 g2 row three");
        // A kind the install's text did not name: the plain number, never a guess.
        assert_eq!(UnitInfo::line(&s.actors[3], &s), "*#10 g2 weapon #6");
    }

    #[test]
    fn the_state_line_shows_the_fight_health_and_the_order_kind() {
        let mut a = actor(7, 0x1C, 0x0001, 9);
        assert_eq!(UnitInfo::state_line(&a), "   not in a fight, no order");
        a.goal_kind = Some(2);
        assert_eq!(UnitInfo::state_line(&a), "   not in a fight, order #2");
        a.goal_kind = Some(13);
        a.fight_health = Some(13);
        assert_eq!(UnitInfo::state_line(&a), "   health 13 / 15, order #13");
        a.fight_health = Some(0);
        a.fight_stance = 2;
        assert_eq!(UnitInfo::state_line(&a), "   health 0 / 15 down, order #13");
        a.fight_health = Some(4);
        a.fight_stance = 1;
        assert_eq!(UnitInfo::state_line(&a), "   health 4 / 15 hit, order #13");
        assert_eq!(WorldSnapshot::fight_health_text(&a).as_deref(), Some("4 / 15"));
    }

    #[test]
    fn draws_the_hovered_hood_and_the_selected_ones_only() {
        let s = snap();
        let mut m = UnitInfo::new_boxed();
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &s);
        let text: Vec<&String> = ctx.calls.iter().filter(|c| c.starts_with("text")).collect();
        assert!(text.iter().any(|c| c.contains("#7 g1 row one")), "hovered hood: {text:?}");
        assert!(text.iter().any(|c| c.contains("*#8 g2 row three")));
        assert!(text.iter().any(|c| c.contains("*#10 g2 weapon #6")));
        assert!(!text.iter().any(|c| c.contains("#9")), "a vehicle is not a hood");
        // The state lines: these fabricated actors are not in a fight (no goal carried in the fixture).
        assert!(text.iter().any(|c| c.contains("not in a fight")), "state line drawn: {text:?}");
    }

    #[test]
    fn hovered_vehicle_and_selected_person_show_only_carried_fields() {
        let mut s = snap();
        s.hover_id = Some(9);
        s.actors[2].is_vehicle = true;
        s.actors[2].is_train = true;
        s.actors[2].rider_id = Some(44);
        s.actors[2].x = 12;
        s.actors[2].y = 34;
        s.actors[2].facing = 5;
        s.selected_ids.push(9);

        let mut person = actor(11, 0x0F, 0, 0);
        person.obj_id = 11;
        person.x = 8;
        person.y = 19;
        person.facing = 2;
        person.life = 3;
        person.action = 4;
        person.anim = 5;
        s.actors.push(person);
        s.selected_ids.push(11);

        let mut m = UnitInfo::new_boxed();
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &s);
        let text: Vec<&String> = ctx.calls.iter().filter(|c| c.starts_with("text")).collect();
        assert!(text.iter().any(|c| c.contains("*vehicle #9 class #13 tile 12,34 facing 5 train rider #44")), "selected vehicle fields: {text:?}");
        assert!(text.iter().any(|c| c.contains("*person #11 class #15 tile 8,19 facing 2 life #3 action #4 anim #5")), "selected person fields: {text:?}");
        assert_eq!(m.input(InputEvent::Click { x: 200, y: 200, right: false }), InputResult::NONE, "the overlay is read-only");
    }

    #[test]
    fn nothing_outside_the_street_view_or_without_a_target() {
        let mut s = snap();
        s.view = ViewKind::Plan;
        let mut m = UnitInfo::new_boxed();
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &s);
        assert!(ctx.calls.is_empty());

        s.view = ViewKind::Street;
        s.hover_id = None;
        for a in &mut s.actors {
            a.flags &= !MARK;
        }
        m.draw(&mut ctx, &s);
        assert!(ctx.calls.is_empty(), "nothing hovered, nothing selected");
    }

    #[test]
    fn corner_setting_moves_the_panel() {
        let s = snap();
        let mut settings = Settings::new();
        settings.insert("corner".into(), "bl".into());
        let mut m = UnitInfo { corner: Corner::TopRight };
        m.init(&settings);
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &s);
        assert!(ctx.calls.iter().any(|c| c.starts_with("fill 8,")), "bottom-left: {:?}", &ctx.calls[..3]);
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
