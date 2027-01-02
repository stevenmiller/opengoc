// SPDX-License-Identifier: GPL-3.0-or-later
//! GU45's reference page. 0x6EC950 indexes game +0x25F8 by legal type (anchor +0x44),
//! then illegal type (+0x54). Rate that branch for a sound shop, not the current crime
//! score: even a zero base score must not make all fronts look equally good.

use super::{Art, Btn, BuildingWin, Frame, LINE};
use crate::winframe::{self, LEFT, TOP};
use formats::tables::{crime::BusinessSuspicion, Tables};

const PAD: i32 = 6;
const PITCH: i32 = 17;
const NOTE: i32 = 24;
const HEAD: i32 = 36;
const FOOT: i32 = 34;
const BUTTON: i32 = 21;
const ARROW: i32 = 24;
const SHOP: &str = "Shop name (A-Z)";
const BACK: &str = "Back to shop";
const HINT: &str = "Ratings assume a working shop. Click an operation to see its best fronts first.";
const PAPER: u32 = 0xf3e8cc;
const INK: u32 = 0x2d231c;
const BRASS: u32 = 0xab9063;
const RULE: u32 = 0xd6c59f;
const GREEN: u32 = 0x24483f;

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
    // Keep the item, not the page number. Only the draw knows which items fit together.
    row: usize,
    column: usize,
}

impl Page {
    fn new(t: &Tables, shop: usize) -> Self {
        let order = shops(t).collect();
        // Open on the first pairing in the preview, even when it is on a later page.
        let column = t.business_suspicion.rows.get(shop).and_then(|row| {
            let best = best_class(row.iter().copied().take(t.illegal_economics.len()))?;
            row.iter().position(|&v| v == best)
        }).unwrap_or(0);
        let mut page = Self { shop, order, sort: None, row: 0, column };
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
        self.row = if let Some(c) = column {
            self.column = c;
            0
        } else {
            self.order.iter().position(|&id| id == self.shop).unwrap_or(0)
        };
    }
}

// Minimise the wider of the two lines without breaking a word.
fn heading(name: &str, width: impl Fn(&str) -> i32) -> (&str, &str) {
    name.match_indices(' ').map(|(i, _)| (&name[..i], &name[i + 1..]))
        .min_by_key(|(a, b)| width(a).max(width(b))).unwrap_or((name, ""))
}

struct Columns {
    first: usize,
    count: usize,
    step: usize,
    name: i32,
    // Left edge and width for both the heading's hit box and its grades.
    cells: Vec<(i32, i32)>,
}

impl Columns {
    fn fit(left: i32, width: i32, name: i32, mut widths: Vec<i32>, column: usize) -> Self {
        let name = name.min(width / 3);
        let room = width - name;
        // A single long word in a pack should not force every page down to one column.
        for w in &mut widths {
            *w = (*w).min(room / 3);
        }
        let count = widths.len();
        // Balance the columns across the fewest pages that fit. A common
        // step keeps the previous and next buttons reversible.
        let step = (1..=count).map(|pages| count.div_ceil(pages)).find(|&n| {
            widths.chunks(n).all(|page| page.iter().sum::<i32>() <= room)
        }).unwrap_or(1);
        let first = column.min(count.saturating_sub(1)) / step * step;
        let page = &widths[first..(first + step).min(count)];
        let mut spare = room - page.iter().sum::<i32>();
        let mut x = left + name;
        let mut cells = Vec::new();
        for (i, &w) in page.iter().enumerate() {
            let pad = spare / (page.len() - i) as i32;
            cells.push((x, w + pad));
            x += w + pad;
            spare -= pad;
        }
        Self { first, count, step, name, cells }
    }

    fn measure(art: &Art, t: &Tables, page: &Page, left: i32, width: i32) -> Self {
        let measure = |s: &str| Frame::text_width(art, s);
        // The shop column stays put when sorting or paging through the list.
        let name = page.order.iter().map(|&id| measure(&t.economics.businesses[id].name))
            .fold(measure(SHOP), i32::max) + 14;
        let grade = (0..=BusinessSuspicion::PACK_MAX).map(|v| measure(rating(v).0)).max().unwrap_or(0);
        let widths: Vec<_> = t.illegal_economics.iter().take(BusinessSuspicion::COLS).map(|b| {
            let (a, b) = heading(&b.name, measure);
            measure(a).max(measure(b)).max(grade) + 5
        }).collect();
        Self::fit(left, width, name, widths, page.column)
    }
}

impl BuildingWin {
    pub(crate) fn front_table_open(&self) -> bool {
        self.front_table.is_some()
    }

    pub(super) fn front_action(&mut self, t: &Tables, action: Action) {
        match (&mut self.front_table, action) {
            (slot, Action::Open(shop)) => *slot = Some(Page::new(t, shop)),
            (slot, Action::Back) => *slot = None,
            (Some(p), Action::Rows(i)) => p.row = i,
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

    // Leave the clock its corner in the city. In a zoomed organiser keep the
    // frame inside the book so the window does not trigger a change of zoom.
    fn table_area(&self, f: &Frame) -> (i32, i32, i32, i32) {
        if self.layer == 0 {
            #[cfg(feature = "mods")]
            if crate::mods_glue::hud_active() {
                return (0, 0, f.w, f.h - mods::HUD_HEIGHT);
            }
            return (0, 0, f.w - 100, f.h);
        }
        if self.fan && crate::edition::organiser_size_now() != crate::edition::OrganiserSize::Original {
            let (w, h) = (f.w.min(800), f.h.min(600));
            return ((f.w - w) / 2, (f.h - h) / 2, w, h);
        }
        (0, 0, f.w, f.h)
    }

    pub(super) fn draw_front_table(&mut self, f: &mut Frame, art: &Art, t: &Tables) {
        let Some(page) = &self.front_table else { return };
        // Keep the tabs or toolbar visible. Fit whole rows and leave the
        // underlying shop's position and resized bounds intact.
        let (ox, oy, sw, sh) = self.table_area(f);
        let margin = 8;
        let toolbar = 46;
        let width = (sw - 2 * (margin + LEFT)).min(1400);
        let space = sh - toolbar - margin - TOP - LEFT - NOTE - HEAD - FOOT;
        let rows = ((space / PITCH).max(1) as usize).min(page.order.len().max(1));
        let height = NOTE + HEAD + rows as i32 * PITCH + FOOT;
        let fx = ox + (sw - width) / 2 - LEFT;
        let fy = oy + (sh + toolbar - margin - height - TOP - LEFT) / 2;
        let (x, y) = (fx + LEFT, fy + TOP);
        self.rect = (fx, fy, width + 2 * LEFT, height + TOP + LEFT);
        self.close_box = (x, fy + LEFT, 25, TOP - LEFT);
        f.fill(x, y, width, height, PAPER);
        winframe::draw(f, &art.rgb, &art.sprites, fx, fy, width, height, 2);
        let title = t.economics.businesses.get(page.shop)
            .map_or_else(|| "Front table".into(), |b| format!("Front table - {}", b.name));
        winframe::draw_title(f, art, fx, fy, width, 2, &title, 3, 1);

        let (left, wide) = (x + PAD, width - 2 * PAD);
        let cols = Columns::measure(art, t, page, left, wide);
        let first = page.row / rows * rows;
        let top = y + NOTE;
        let body = top + HEAD;
        let bottom = body + rows as i32 * PITCH;
        label(f, art, INK, left + 2, y + 4, wide - 4, HINT, false);
        let mut header = |x, w, name: &str, col| {
            let active = page.sort == col;
            f.fill(x, top, w, HEAD, if active { GREEN } else { 0xe4d3ae });
            let ink = if active { PAPER } else { INK };
            if active {
                f.fill(x + 2, top + 2, w - 4, 1, BRASS);
                f.fill(x + 2, top + HEAD - 3, w - 4, 1, BRASS);
            } else {
                f.rect(x, top, w, HEAD, BRASS);
                f.fill(x + 1, top + 1, w - 2, 1, 0xfff6df);
            }
            let (a, b) = if Frame::text_width(art, name) <= w - 10 { (name, "") }
                else { heading(name, |s| Frame::text_width(art, s)) };
            let y = top + (HEAD - if b.is_empty() { LINE } else { 2 * LINE }) / 2;
            label(f, art, ink, x + 3, y, w - 5, a, true);
            if !b.is_empty() {
                label(f, art, ink, x + 3, y + LINE, w - 5, b, true);
            }
            self.hits.push((x, top, w, HEAD, Btn::Fronts(Action::Sort(col))));
        };
        header(left, cols.name, SHOP, None);
        for (i, &(x, w)) in cols.cells.iter().enumerate() {
            let c = cols.first + i;
            header(x, w, &t.illegal_economics[c].name, Some(c));
        }
        for (r, &id) in page.order.iter().skip(first).take(rows).enumerate() {
            let y = body + r as i32 * PITCH;
            let selected = id == page.shop;
            let bg = if selected { 0xf0cb7b } else if r % 2 == 0 { 0xfcf2d9 } else { 0xeee0c2 };
            f.fill(left, y, wide, PITCH, bg);
            if selected {
                f.fill(left, y, 4, PITCH, 0x8b251e);
            }
            label(f, art, INK, left + 7, y + 1, cols.name - 12, &t.economics.businesses[id].name, false);
            for (i, &(x, w)) in cols.cells.iter().enumerate() {
                let c = cols.first + i;
                let (grade, ink) = rating(t.business_suspicion.rows[id][c]);
                label(f, art, ink, x, y + 1, w, grade, true);
            }
        }
        for &(x, _) in &cols.cells {
            f.fill(x, body, 1, bottom - body, RULE);
        }
        if let Some(c) = page.sort {
            let (x, w) = cols.cells[c - cols.first];
            f.fill(x, body, 1, bottom - body, 0x83947a);
            f.fill((x + w).min(left + wide - 1), body, 1, bottom - body, 0x83947a);
        }
        f.fill(left, bottom, wide, 1, BRASS);
        f.fill(left, bottom + 2, wide, 1, BRASS);

        let by = bottom + 7;
        let back = Frame::text_width(art, BACK) + 24;
        let mut pager = |x, w, title, start: usize, count, step: usize, go: fn(usize) -> Action| {
            let end = (start + step).min(count);
            let range = if count <= step { format!("{count} {title}") }
                else { format!("{title} {}-{end} of {count}", start + 1) };
            label(f, art, INK, x + ARROW + 2, by + 3, w - 2 * (ARROW + 2), &range, true);
            if count <= step { return; }
            for (bx, dir, enabled, dest) in [
                (x, -1, start > 0, start.saturating_sub(step)),
                (x + w - ARROW, 1, end < count, end),
            ] {
                let colour = if enabled { INK } else { BRASS };
                bevel(f, art, bx, by, ARROW, enabled);
                for i in 0..6 {
                    f.fill(bx + ARROW / 2 + dir * (2 - i), by + BUTTON / 2 - i, 1, 2 * i + 1, colour);
                }
                if enabled {
                    self.hits.push((bx, by, ARROW, BUTTON, Btn::Fronts(go(dest))));
                }
            }
        };
        let group = ((wide - back - 24) / 2).min(228);
        pager(left, group, "Shops", first, page.order.len(), rows, Action::Rows);
        pager(left + (wide - back) / 2, group, "Operations", cols.first, cols.count, cols.step, Action::Columns);
        let bx = left + wide - back;
        bevel(f, art, bx, by, back, true);
        label(f, art, INK, bx, by + 3, back, BACK, true);
        self.hits.push((bx, by, back, BUTTON, Btn::Fronts(Action::Back)));
    }
}

fn bevel(f: &mut Frame, art: &Art, x: i32, y: i32, w: i32, enabled: bool) {
    f.fill(x, y, w, BUTTON, if enabled { 0xd7bc87 } else { PAPER });
    f.rect(x, y, w, BUTTON, if enabled { super::EDGE } else { RULE });
    if enabled {
        // The same strip tile as the shop window, clipped inside the bevel.
        if let Some(tile) = art.icons.get(8) {
            let saved = f.clip;
            f.set_clip(x + 1, y + 1, x + w - 1, y + BUTTON - 1);
            for dx in (0..w).step_by(tile.w.max(1) as usize) {
                f.sprite(&art.rgb, tile, x + dx, y - 1);
            }
            f.clip = saved;
        }
        f.fill(x + 1, y + 1, w - 2, 1, 0xfff6df);
        f.fill(x + 1, y + 2, 1, BUTTON - 4, 0xfff6df);
        f.fill(x + 2, y + BUTTON - 2, w - 3, 1, BRASS);
        f.fill(x + w - 2, y + 2, 1, BUTTON - 4, BRASS);
    }
}

fn label(f: &mut Frame, art: &Art, ink: u32, x: i32, y: i32, w: i32, text: &str, center: bool) {
    let mut s = text;
    let mut width = Frame::text_width(art, s);
    // A pack can have a shop name longer than a third of the screen.
    let shortened;
    if width > w {
        let limit = w - Frame::text_width(art, "...");
        while !s.is_empty() && Frame::text_width(art, s) > limit {
            s = &s[..s.char_indices().next_back().unwrap().0];
        }
        shortened = format!("{}...", s.trim_end());
        s = &shortened;
        width = Frame::text_width(art, s);
    }
    let dx = if center { (w - width) / 2 } else { 0 };
    f.ctext(art.glyphs(), ink, x + dx, y, s);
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
    fn gu45_fit_columns_and_keep_the_target_on_the_page() {
        let widths = vec![20, 30, 40, 30, 32, 40, 20];
        for (width, step) in [(180, 4), (262, 7)] {
            for target in 0..widths.len() {
                let cols = Columns::fit(7, width, 50, widths.clone(), target);
                assert_eq!(cols.step, step);
                assert!((cols.first..cols.first + cols.cells.len()).contains(&target));
                let mut right = 7 + cols.name;
                for (i, &(x, w)) in cols.cells.iter().enumerate() {
                    assert_eq!(x, right);
                    assert!(w >= widths[cols.first + i]);
                    right += w;
                }
                assert_eq!(right, 7 + width);
            }
        }
        let long = Columns::fit(0, 180, 200, vec![25, 900, 30, 25], 1);
        assert_eq!(long.name, 60);
        assert_eq!(long.cells.len(), 4);
        assert_eq!(heading("AB C D", |s| s.len() as i32), ("AB", "C D"));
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
        assert!(win.front_table_open());
        draw(&mut win, &s, &mut f, "table");
        let page = win.front_table.as_ref().unwrap();
        let table = &s.world.tables;
        assert_eq!(page.order.len(), table.business_suspicion.rows.len());
        assert_eq!(page.order[page.row], id);
        let headers = |win: &BuildingWin| win.hits.iter().filter_map(|b| match b.4 {
            Btn::Fronts(Action::Sort(Some(c))) => Some(c),
            _ => None,
        }).collect::<Vec<_>>();
        let first = headers(&win);
        assert!(first.len() > 5);
        assert!(first.contains(&page.column));
        assert_eq!(table.business_suspicion.rows[id][page.column], 2);
        if let Some(next) = win.hits.iter().find_map(|b| match b.4 {
            Btn::Fronts(Action::Columns(next)) => Some(next),
            _ => None,
        }) {
            click(&mut win, &mut s, Action::Columns(next));
            win.draw(&mut f, &art, &s);
            assert_eq!(headers(&win)[0], next);
        }
        let sort = *headers(&win).last().unwrap();
        click(&mut win, &mut s, Action::Sort(Some(sort)));
        draw(&mut win, &s, &mut f, "by-operation");
        let page = win.front_table.as_ref().unwrap();
        let rows = &s.world.tables.business_suspicion.rows;
        assert!(page.order.windows(2).all(|p| rows[p[0]][sort] >= rows[p[1]][sort]));
        let next = win.hits.iter().find_map(|b| match b.4 {
            Btn::Fronts(Action::Rows(next)) => Some(next),
            _ => None,
        }).unwrap();
        assert!(next > 15);
        click(&mut win, &mut s, Action::Rows(next));
        win.draw(&mut f, &art, &s);
        assert_eq!(win.front_table.as_ref().unwrap().row, next);
        click(&mut win, &mut s, Action::Rows(0));
        win.draw(&mut f, &art, &s);
        click(&mut win, &mut s, Action::Sort(None));
        win.draw(&mut f, &art, &s);
        let page = win.front_table.as_ref().unwrap();
        assert_eq!(page.order[page.row], id);
        // The smallest city view must leave the toolbar and clock clickable.
        win.draw(&mut Frame::new(640, 480), &art, &s);
        let (x, y, w, h) = win.rect;
        assert!(x >= 0 && y > 45 && x + w <= 640 - 100 && y + h <= 480);
        for &(x, y, w, h, btn) in &win.hits {
            assert_eq!(win.hit_at(x, y), Some(btn));
            assert_eq!(win.hit_at(x + w - 1, y + h - 1), Some(btn));
        }
        click(&mut win, &mut s, Action::Back);
        win.draw(&mut f, &art, &s);
        assert!(!win.front_table_open());
        assert_eq!(win.geom, before);
    }
}
