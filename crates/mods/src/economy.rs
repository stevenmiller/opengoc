// SPDX-License-Identifier: GPL-3.0-or-later
//! Compact read-only overview of the player's gang's carried economy, territory and FBI suspicion.
//!
//! Values come only from `EconomySnapshot`, copied by the game bridge from the loaded world. Income is
//! the current week's legal + illegal + other income accumulator; heat is the gang suspicion field,
//! not a separately inferred police response.

use crate::overlay::{DrawContext, Mod, Settings, ViewKind, WorldSnapshot};

const PANEL: u32 = 0x202028;
const EDGE: u32 = 0x606068;

pub struct Economy;

impl Economy {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(Economy)
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        if !matches!(snap.view, ViewKind::Street | ViewKind::Plan) {
            return;
        }
        let Some(data) = snap.economy else { return };
        let x = 8;
        let y = 8;
        let lines = [
            format!("Cash: {}", data.cash),
            format!("Income: {} / week", data.income),
            format!("Territory: {} blocks", data.territory_blocks),
            format!("Heat: {}", data.heat),
        ];
        let width = lines.iter().map(|line| ctx.text_width(line)).max().unwrap_or(100) + 16;
        let height = 78;
        ctx.fill(x, y, width, height, PANEL);
        ctx.rect(x, y, width, height, EDGE);
        ctx.text(x + 8, y + 6, "Gang overview");
        for (i, line) in lines.iter().enumerate() {
            ctx.text(x + 8, y + 22 + i as i32 * 13, line);
        }
    }
}

impl Mod for Economy {
    fn init(&mut self, _settings: &Settings) {}

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        Economy::draw(self, ctx, snap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Texts(Vec<String>);
    impl DrawContext for Texts {
        fn width(&self) -> i32 { 800 }
        fn height(&self) -> i32 { 600 }
        fn fill(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn rect(&mut self, _: i32, _: i32, _: i32, _: i32, _: u32) {}
        fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
            self.0.push(format!("{x},{y}:{s}"));
            x + s.len() as i32
        }
        fn text_width(&self, s: &str) -> i32 { s.len() as i32 }
    }

    #[test]
    fn overview_displays_only_the_copied_values_in_map_views() {
        let mut ctx = Texts::default();
        let mut m = Economy;
        let snap = WorldSnapshot {
            view: ViewKind::Street,
            economy: Some(crate::overlay::EconomySnapshot {
                cash: -1250, income: 375, territory_blocks: 9, heat: 42,
            }),
            ..WorldSnapshot::default()
        };
        m.draw(&mut ctx, &snap);
        assert_eq!(ctx.0.iter().map(|line| line.split_once(':').unwrap().1).collect::<Vec<_>>(),
            ["Gang overview", "Cash: -1250", "Income: 375 / week", "Territory: 9 blocks", "Heat: 42"]);

        ctx.0.clear();
        m.draw(&mut ctx, &WorldSnapshot { view: ViewKind::Organiser, ..snap });
        assert!(ctx.0.is_empty(), "the panel is limited to Street and City Plan");
    }
}
