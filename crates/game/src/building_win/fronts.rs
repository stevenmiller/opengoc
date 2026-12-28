// SPDX-License-Identifier: GPL-3.0-or-later
//! GU45's reference page. 0x6EC950 indexes game +0x25F8 by legal type (anchor +0x44),
//! then illegal type (+0x54). Rate that branch for a sound shop, not the current crime
//! score: even a zero base score must not make all fronts look equally good.

use super::{Art, Btn, BuildingWin, Frame};
use crate::winframe::{self, LEFT, TOP};
use formats::tables::{crime::BusinessSuspicion, Tables};

const ROWS: usize = 15;
const COLS: usize = 5;
const WIDTH: i32 = 620;
const HEIGHT: i32 = 400;
const PITCH: i32 = 19;
const NAME: i32 = 160;
const CELL: i32 = (WIDTH - 10 - NAME) / COLS as i32;

// The classes correspond to progressively smaller suspicion multipliers in
// sim::illegal_suspicion::reset_value. Unknown install bytes leave the score alone.
fn rating(value: u8) -> (&'static str, u32) {
    match value {
        2 => ("Good", 0x105334),
        1 => ("Fair", 0x674016),
        0 => ("Poor", 0x853126),
        _ => ("?", 0x483c32),
    }
}

/// The legal businesses that can be a front, by record number.
pub(crate) fn shops(t: &Tables) -> impl Iterator<Item = usize> + '_ {
    t.economics.businesses.iter().enumerate().take(t.business_suspicion.rows.len()).filter_map(|(id, b)| (b.group <= 1).then_some(id))
}

pub(super) fn summary(t: &Tables, id: usize) -> String {
    let Some(row) = t.business_suspicion.rows.get(id) else { return String::new() };
    preview(row, t.illegal_economics.iter().map(|b| b.name.as_str()))
}

fn best_class(values: impl Iterator<Item = u8>) -> Option<u8> {
    values.filter(|&v| v <= BusinessSuspicion::PACK_MAX).max()
}

fn preview<'a>(row: &[u8], names: impl Iterator<Item = &'a str> + Clone) -> String {
    let pairs = row.iter().copied().zip(names);
    let Some(best) = best_class(pairs.clone().map(|(v, _)| v)) else {
        return String::new();
    };
    let mut names = pairs.filter(|&(v, _)| v == best).map(|(_, name)| name);
    // Leave room for the shop's own accounts and inventory. The table lists all matches.
    let preview = names.by_ref().take(2).collect::<Vec<_>>().join(", ");
    let more = names.count();
    let suffix = if more == 0 { String::new() } else { format!(" +{more} more") };
    format!("{} front for: {preview}{suffix}\n", rating(best).0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Open(usize),
    Back,
    Rows(usize),
    Columns(usize),
    Sort(Option<usize>),
}

pub(super) struct Page {
    shop: usize,
    order: Vec<usize>,
    sort: Option<usize>,
    first: usize,
    column: usize,
}

impl Page {
    fn new(t: &Tables, shop: usize) -> Self {
        let order = shops(t).collect();
        // Open on the first pairing in the preview, even when it is on a later page.
        let column = t.business_suspicion.rows.get(shop).and_then(|row| {
            let best = best_class(row.iter().copied().take(t.illegal_economics.len()))?;
            row.iter().position(|&v| v == best)
        }).unwrap_or(0) / COLS * COLS;
        let mut page = Self { shop, order, sort: None, first: 0, column };
        page.sort_by(t, None);
        page
    }

    fn sort_by(&mut self, t: &Tables, column: Option<usize>) {
        self.sort = column;
        self.order.sort_by_cached_key(|&id| {
            let value = column.map(|c| t.business_suspicion.rows[id][c]).unwrap_or(0);
            let rank = BusinessSuspicion::PACK_MAX.checked_sub(value).unwrap_or(u8::MAX);
            (rank, t.economics.businesses[id].name.to_lowercase())
        });
        self.first = if column.is_some() { 0 } else {
            self.order.iter().position(|&id| id == self.shop).unwrap_or(0) / ROWS * ROWS
        };
    }
}

impl BuildingWin {
    pub(super) fn front_action(&mut self, t: &Tables, action: Action) {
        match (&mut self.front_table, action) {
            (slot, Action::Open(shop)) => *slot = Some(Page::new(t, shop)),
            (slot, Action::Back) => *slot = None,
            (Some(p), Action::Rows(i)) => p.first = i,
            (Some(p), Action::Columns(i)) => {
                p.column = i;
                if p.sort.is_some() {
                    p.sort_by(t, None);
                }
            }
            (Some(p), Action::Sort(col)) => p.sort_by(t, col),
            (None, _) => return,
        }
        self.hits.clear();
    }

    pub(super) fn draw_front_table(&mut self, f: &mut Frame, art: &Art, t: &Tables) {
        let Some(page) = &self.front_table else { return };
        // A separate, centred page leaves the shop's position and resized bounds intact.
        let (x, y) = ((f.w - WIDTH) / 2, (f.h - HEIGHT + TOP - LEFT) / 2);
        let (fx, fy) = (x - LEFT, y - TOP);
        self.rect = (fx, fy, WIDTH + 2 * LEFT, HEIGHT + TOP + LEFT);
        self.close_box = (x, fy + LEFT, 25, TOP - LEFT);
        f.fill(x, y, WIDTH, HEIGHT, 0xf4e8cb);
        winframe::draw(f, &art.rgb, &art.sprites, fx, fy, WIDTH, HEIGHT, 2);
        winframe::draw_title(f, art, fx, fy, WIDTH, 2, "Front table", 3, 1);
        let ink = art.ink.replace(Some(0x38291d));
        f.text(art, x + 9, y + 6, "Ratings assume a working shop. Click an operation to see its best fronts first.");
        let left = x + 5;
        let top = y + 25;
        let columns = t.illegal_economics.len().min(BusinessSuspicion::COLS);
        let end = (page.column + COLS).min(columns);
        let col_x = |c| left + NAME + (c - page.column) as i32 * CELL;
        let mut header = |x, w, name: &str, col| {
            let bg = if page.sort == col { 0x316054 } else { 0x60452d };
            f.fill(x, top, w - 1, 48, bg);
            art.ink.set(Some(0xfff4d7));
            let clip = f.clip;
            f.set_clip(x + 2, top, x + w - 2, top + 48);
            let lines = super::wrap(art, name, &[], w - 6);
            let y = top + 24 - 7 * lines.len().min(3) as i32;
            for (i, line) in lines.iter().take(3).enumerate() {
                centered(f, art, x, y + 14 * i as i32, w, line);
            }
            f.clip = clip;
            self.hits.push((x, top, w - 1, 48, Btn::Fronts(Action::Sort(col))));
        };
        header(left, NAME, "Shop name (A-Z)", None);
        for c in page.column..end {
            header(col_x(c), CELL, &t.illegal_economics[c].name, Some(c));
        }
        let rows = page.order.len();
        for (r, &id) in page.order.iter().skip(page.first).take(ROWS).enumerate() {
            let y = top + 49 + r as i32 * PITCH;
            let bg = if id == page.shop { 0xf0cb7b } else if r % 2 == 0 { 0xfff5dd } else { 0xe9d9b9 };
            f.fill(left, y, WIDTH - 10, PITCH, bg);
            art.ink.set(Some(0x30261f));
            let name = &t.economics.businesses[id].name;
            let clip = f.clip;
            f.set_clip(left, y, left + NAME - 2, y + PITCH);
            f.text(art, left + 5, y + 3, name);
            f.clip = clip;
            for c in page.column..end {
                let (label, colour) = rating(t.business_suspicion.rows[id][c]);
                art.ink.set(Some(colour));
                centered(f, art, col_x(c), y + 3, CELL, label);
            }
        }
        art.ink.set(Some(0x24180e));
        let by = y + HEIGHT - 29;
        let (r, c) = (page.first, page.column);
        let mut pager = |x, label, start: usize, count, size, go: fn(usize) -> Action| {
            self.button(f, art, x, by, "<", start > 0, Btn::Fronts(go(start.saturating_sub(size))));
            let end = (start + size).min(count);
            centered(f, art, x + 24, by + 3, 165, &format!("{label} {}-{end} of {count}", start + 1));
            self.button(f, art, x + 192, by, ">", end < count, Btn::Fronts(go(end)));
        };
        pager(left, "Shops", r, rows, ROWS, Action::Rows);
        pager(left + 230, "Operations", c, columns, COLS, Action::Columns);
        self.button(f, art, x + WIDTH - 104, by, "Back to shop", true, Btn::Fronts(Action::Back));
        art.ink.set(ink);
    }
}

fn centered(f: &mut Frame, art: &Art, x: i32, y: i32, w: i32, text: &str) {
    f.text(art, x + (w - Frame::text_width(art, text)) / 2, y, text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan;
    use formats::save::city::TileBody;

    #[test]
    fn gu45_preview_follows_the_loaded_columns() {
        let names = ["A", "B", "C", "D"].into_iter();
        assert_eq!(preview(&[1, 2, 0, 2], names.clone()), "Good front for: B, D\n");
        assert_eq!(preview(&[1, 0, 1, 1], names.clone()), "Fair front for: A, C +1 more\n");
        assert_eq!(preview(&[0, u8::MAX], names.clone()), "Poor front for: A\n");
        assert!(preview(&[u8::MAX], names).is_empty());
    }

    #[test]
    fn gu45_front_table() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        if !g.has_executable() { return }
        let Some(mut s) = crate::testdata::session(&g, "Week 11.011") else { return };
        crate::names::init(&g);
        crate::portrait::init(&g);
        let art = Art::load(&g).unwrap();
        // Prefer a shop we run. A save with only residential fronts needs a
        // temporary controller for one shop, never a change to the save on disk.
        let player = s.player();
        let w = &s.world;
        let (borrowed, bi, k, id) = w.game.city.blocks.iter().enumerate()
            .flat_map(|(bi, b)| b.tiles.iter().enumerate().map(move |(k, t)| (bi, k, t)))
            .filter_map(|(bi, k, t)| {
                let TileBody::Kind3 { k3, building } = &t.body else { return None };
                let id = usize::from(k3.b_44);
                if t.a != -1 || t.kind != 3 || building.b_34 != 0 || building.bits_28 & 0x10 != 0
                    || w.tile_links.find(bi, k).is_none() || !w.tables.business_suspicion.rows.get(id)?.contains(&2) {
                    return None;
                }
                Some((sim::week::tile_controller(w, bi, k).1 != Some(player), bi, k, id))
            }).min().unwrap();
        let bw = w.game.city.blocks_w as usize;
        let (x, y) = ((bi % bw * 5 + k % 5) as i16, (bi / bw * 5 + k / 5) as i16);
        if borrowed {
            s.world.tile_links.find_mut(bi, k).unwrap().f_2c = sim::world::Ref::To(s.world.gangs[player].boss);
            let TileBody::Kind3 { building, .. } = &mut s.world.game.city.blocks[bi].tiles[k].body else { unreachable!() };
            building.bits_28 |= 1 << player;
        }
        let mut win = BuildingWin::open(&mut s, x, y).unwrap();
        let mut f = Frame::new(800, 600);
        win.show_accounts = false;
        win.draw(&mut f, &art, &s);
        assert!(!win.hits.iter().any(|h| matches!(h.4, Btn::Fronts(_))));
        assert!(!win.body(&s).contains("front for:"));
        win.show_accounts = true;
        let summary = summary(&s.world.tables, id);
        assert!(summary.starts_with("Good front for:") && win.body(&s).contains(&summary));
        let mut view = plan::View { x: 0, y: 0, w: f.w, h: f.h, sx: 0, sy: 0 };
        view.centre(plan::plan_px(x, 0), plan::plan_px(y, 0), &s.world);
        let draw = |win: &mut BuildingWin, s: &crate::session::Session, f: &mut Frame, name: &str| {
            plan::draw(f, &art, &s.world, &view, plan::Overlay::None, None, None);
            win.draw(f, &art, s);
            if let Some(path) = std::env::var_os("OPENGOC_FRONT_PNG") {
                let file = std::path::PathBuf::from(path).with_file_name(format!("{name}.png"));
                std::fs::write(file, platform::png::encode(&f.px, f.w as usize, f.h as usize)).unwrap();
            }
        };
        draw(&mut win, &s, &mut f, if borrowed { "shop-synthetic" } else { "shop" });
        let before = win.geom;
        let click = |win: &mut BuildingWin, s: &mut crate::session::Session, action| {
            let &(x, y, w, h, _) = win.hits.iter().find(|b| b.4 == Btn::Fronts(action)).unwrap();
            assert_eq!(win.zone(x + w / 2, y + h / 2), Some(0x198));
            assert!(win.click(s, x + w / 2, y + h / 2));
        };
        click(&mut win, &mut s, Action::Open(id));
        draw(&mut win, &s, &mut f, "table");
        let page = win.front_table.as_ref().unwrap();
        assert_eq!(page.order.len(), s.world.tables.business_suspicion.rows.len());
        assert!(page.order.iter().skip(page.first).take(ROWS).any(|&i| i == id));
        let start = page.column;
        assert!(s.world.tables.business_suspicion.rows[id][start..start + COLS].contains(&2));
        let next = if start == 0 { COLS } else { start - COLS };
        click(&mut win, &mut s, Action::Columns(next));
        win.draw(&mut f, &art, &s);
        let sort = next + 1;
        click(&mut win, &mut s, Action::Sort(Some(sort)));
        draw(&mut win, &s, &mut f, "by-operation");
        let page = win.front_table.as_ref().unwrap();
        let rows = &s.world.tables.business_suspicion.rows;
        assert!(page.order.windows(2).all(|p| rows[p[0]][sort] >= rows[p[1]][sort]));
        click(&mut win, &mut s, Action::Rows(ROWS));
        win.draw(&mut f, &art, &s);
        assert_eq!(win.front_table.as_ref().unwrap().first, ROWS);
        click(&mut win, &mut s, Action::Back);
        win.draw(&mut f, &art, &s);
        assert!(win.front_table.is_none());
        assert_eq!(win.geom, before);
    }
}
