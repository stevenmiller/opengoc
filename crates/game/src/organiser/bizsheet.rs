// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan edition: the accountant's weekly business sheet (docs/fan_business_sheet.md; owner idea 2026-11-14). Not in
//! the original and never shown in the Legacy edition.
//!
//! The finance sheet (right page 7, accountant.rs) gets a "BUSINESS SHEET" button right of its week heading (greyed without
//! an accountant, or while he is arrested). It opens the sheet on the same right page: one entry per business the
//! gang runs, owns or gets protection from ([`sim::business_sheet`], read only), two lines each (name / who runs it /
//! status, then Income, Illegal, Protection, Wages, Costs, Profit), a totals band, the column headers sort (a second
//! click turns the order round), the title's filter cycles All / Run / Protection, the clipboard's page arrows (file 26
//! #240 / #241) scroll a page. Drawn with the book's font and the finance sheet's colours and inks.

use super::accountant::{self, AccBtn};
use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::session::Session;
use sim::business_sheet::{self as bs, Relation, Row, SortBy};
use std::sync::OnceLock;

/// A click on the sheet or its button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BizBtn {
    Open,
    /// The greyed button (no accountant): takes the click, does nothing.
    Off,
    Close,
    Filter,
    /// Column 0 = business (map order), 1..6 = the money columns, 7 = status.
    Sort(u8),
    Up,
    Down,
}

/// One entry: the figures, the business name and who runs it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub row: Row,
    pub name: String,
    pub who: String,
}

#[derive(Debug, Clone, Default)]
pub struct BizUi {
    pub open: bool,
    /// Every business of the gang (made when the sheet opens).
    pub all: Vec<Entry>,
    /// Sort column (0..7, see [`BizBtn::Sort`]) and direction flip.
    pub sort: u8,
    pub flip: bool,
    /// 0 all, 1 run by the gang / its gangsters, 2 protection.
    pub filter: u8,
    /// First shown entry.
    pub top: usize,
}

/// Columns: x of the right edge (virtual, relative to the organiser origin) of the six money columns.
const X0: i32 = 418;
const X1: i32 = 740;
const COLW: i32 = 53;
const Y0: i32 = 62;
const LINE: i32 = 16;
const ROW_H: i32 = 2 * LINE + 2;
const HEAD: [&str; 6] = ["Income", "Illegal", "Protect", "Wages", "Costs", "Profit"];
/// The headers on the 640 x 480 book (glyphs keep their size there).
const HEAD640: [&str; 6] = ["Inc.", "Ill.", "Prot.", "Wage", "Cost", "Profit"];
const FILTERS: [&str; 3] = ["All businesses", "Run by the gang", "Protection"];
/// Rows per page.
pub const PAGE: usize = 11;
/// The finance sheet's colours (frame sprite `+0x11C`): header band, label cell, value cell, light cell, line.
const COLOURS: [u32; 5] = [0xCFBD9F, 0x9AB8A4, 0xC5BEC1, 0xFBF4E0, 0x98A083];

fn sort_key(c: u8) -> SortBy {
    match c {
        1 => SortBy::Income,
        2 => SortBy::Illegal,
        3 => SortBy::Protection,
        4 => SortBy::Wages,
        5 => SortBy::Costs,
        6 => SortBy::Profit,
        7 => SortBy::Status,
        _ => SortBy::Map,
    }
}

/// The book palette's entries nearest to [`COLOURS`] (the frame shows palette colours only).
fn colours(oa: &org_art::OrgArt) -> [u32; 5] {
    static C: OnceLock<[u32; 5]> = OnceLock::new();
    *C.get_or_init(|| {
        COLOURS.map(|want| {
            let d = |c: u32| {
                let p = |s: u32| ((c >> s & 0xFF) as i32 - (want >> s & 0xFF) as i32).pow(2);
                p(16) + p(8) + p(0)
            };
            oa.rgb.iter().copied().min_by_key(|&c| d(c)).unwrap_or(want)
        })
    })
}

/// `$1,234`, or shorter when it does not fit `w` pixels (`$123k`, `$12m`).
pub fn fit_money(v: i32, w: i32, width: impl Fn(&str) -> i32) -> String {
    let full = sim::building_window::text::money(v);
    if width(&full) <= w {
        return full;
    }
    let (n, u) = if v.unsigned_abs() >= 10_000_000 { (v / 1_000_000, "m") } else { (v / 1000, "k") };
    format!("{}{u}", sim::building_window::text::money(n))
}

/// The entries of the player's gang with their names (`Ctx::building_name`, vt `+0xF8`) and who runs them.
pub fn entries(s: &Session) -> Vec<Entry> {
    let w = &s.world;
    let c = super::clipboard::Ctx::new(w, s.player());
    bs::rows(w, s.player())
        .into_iter()
        .map(|row| {
            let name = c.building_name(i32::from(row.x), i32::from(row.y));
            let who = match row.relation {
                Relation::Gang if row.hq() => "Headquarters".to_string(),
                Relation::Gang => "Gang".to_string(),
                Relation::Protected => "Protection".to_string(),
                Relation::Hood => row.manager.and_then(|m| crate::names::parts(w, m)).map_or_else(String::new, |(_, _, last)| last.to_string()),
            };
            Entry { row, name, who }
        })
        .collect()
}

impl BizUi {
    /// The shown entries in order.
    pub fn shown(&self) -> Vec<&Entry> {
        let mut rows: Vec<Row> = Vec::new();
        let mut keep: Vec<&Entry> = self
            .all
            .iter()
            .filter(|e| match self.filter {
                1 => e.row.relation != Relation::Protected,
                2 => e.row.relation == Relation::Protected,
                _ => true,
            })
            .collect();
        // sort a copy of the rows, then follow it (rows are unique by map position)
        rows.extend(keep.iter().map(|e| e.row.clone()));
        bs::sort(&mut rows, sort_key(self.sort), self.flip);
        let at: std::collections::HashMap<(i16, i16), usize> = rows.iter().enumerate().map(|(i, r)| ((r.x, r.y), i)).collect();
        keep.sort_by_key(|e| at.get(&(e.row.x, e.row.y)).copied().unwrap_or(usize::MAX));
        keep
    }

    pub fn click(&mut self, b: BizBtn) {
        match b {
            BizBtn::Close => self.open = false,
            BizBtn::Filter => {
                self.filter = (self.filter + 1) % 3;
                self.top = 0;
            }
            BizBtn::Sort(c) => {
                if self.sort == c {
                    self.flip = !self.flip;
                } else {
                    self.sort = c;
                    self.flip = false;
                }
                self.top = 0;
            }
            BizBtn::Up => self.top = self.top.saturating_sub(PAGE),
            BizBtn::Down => {
                let n = self.shown().len();
                if self.top + PAGE < n {
                    self.top += PAGE;
                }
            }
            BizBtn::Open | BizBtn::Off => {}
        }
    }
}

impl Organiser {
    /// The sheet may open: Fan edition, an accountant who is not arrested.
    fn bsheet_usable(&self, s: &Session) -> bool {
        self.fan && accountant::accountant(s).is_some_and(|a| !accountant::acc_out(&s.world, a))
    }

    pub(super) fn bsheet_btn(&mut self, s: &Session, b: BizBtn) {
        match b {
            BizBtn::Open if self.bsheet_usable(s) => {
                self.acc.biz = BizUi { open: true, all: entries(s), sort: 6, ..Default::default() };
            }
            _ => self.acc.biz.click(b),
        }
    }

    fn bsheet_text(&self, f: &mut Frame, art: &Art, ink: u32, x: i32, y: i32, t: &str) -> i32 {
        let prev = art.ink.get();
        art.ink.set(Some(ink));
        let e = f.text(art, self.ox + x, self.oy + y, t);
        art.ink.set(prev);
        e
    }

    /// Text right-aligned at `x1`.
    fn bsheet_text_r(&self, f: &mut Frame, art: &Art, ink: u32, x1: i32, y: i32, t: &str) {
        let w = Frame::text_width(art, t);
        let w = if f.small { Frame::unmap(w, 0).0 } else { w };
        self.bsheet_text(f, art, ink, x1 - w, y, t);
    }

    fn bsheet_fill(&self, f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: u32) {
        f.fill(self.ox + x, self.oy + y, w, h, c);
    }

    fn bsheet_push(&mut self, x: i32, y: i32, w: i32, h: i32, b: BizBtn) {
        self.buttons.push((self.ox + x, self.oy + y, w, h, Btn::Acc(AccBtn::Biz(b))));
    }

    /// A 7 x 4 triangle at (x, y): pointing down or up.
    fn bsheet_tri(&self, f: &mut Frame, x: i32, y: i32, down: bool, c: u32) {
        for i in 0..4 {
            let r = if down { i } else { 3 - i };
            self.bsheet_fill(f, x + r, y + i, 7 - 2 * r, 1, c);
        }
    }

    /// The finance sheet's button (Fan edition): right of the week heading.
    pub(super) fn bsheet_open_button(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if !self.fan {
            return;
        }
        let (Some(oa), Some(r)) = (org_art::get(), accountant::page_recs()) else { return };
        let c = colours(oa);
        let on = self.bsheet_usable(s);
        let ink = oa.ink(r.fin_labels[0].0.r800.ink[0].0);
        let grey = c[4];
        let (x, y, w, h) = (584, 60, 140, 17);
        self.bsheet_fill(f, x, y, w, h, c[4]);
        self.bsheet_fill(f, x + 1, y + 1, w - 2, h - 2, if on { c[0] } else { c[2] });
        let t = "BUSINESS SHEET";
        let tw = Frame::text_width(art, t);
        let tw = if f.small { Frame::unmap(tw, 0).0 } else { tw };
        self.bsheet_text(f, art, if on { ink } else { grey }, x + (w - tw) / 2, y + 3, t);
        self.bsheet_push(x, y, w, h, if on { BizBtn::Open } else { BizBtn::Off });
    }

    /// The sheet over right page 7 (instead of the finance sheet).
    pub(super) fn bsheet_draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), accountant::page_recs()) else { return };
        let c = colours(oa);
        let ink = oa.ink(r.fin_labels[0].0.r800.ink[0].0);
        let red = oa.ink(r.fin_vals[5].r800.ink[2].0);
        let small = f.small;
        let width = |t: &str| {
            let w = Frame::text_width(art, t);
            if small { Frame::unmap(w, 0).0 } else { w }
        };
        let wd = X1 - X0;
        // title band: the filter (click cycles), the week, Back
        let shown: Vec<Entry> = self.acc.biz.shown().into_iter().cloned().collect();
        let n = shown.len();
        self.bsheet_fill(f, X0, Y0, wd, 18, c[4]);
        self.bsheet_fill(f, X0 + 1, Y0 + 1, wd - 2, 16, c[0]);
        let title = format!("{} ({n})", FILTERS[usize::from(self.acc.biz.filter.min(2))]);
        let e = self.bsheet_text(f, art, ink, X0 + 4, Y0 + 1, &title);
        self.bsheet_push(X0, Y0, e - self.ox - X0 + 4, 18, BizBtn::Filter);
        let week = format!("Week {}", s.world.week() + 1);
        self.bsheet_text_r(f, art, ink, X1 - 64, Y0 + 1, &week);
        self.bsheet_fill(f, X1 - 58, Y0 + 1, 1, 16, c[4]);
        self.bsheet_text_r(f, art, ink, X1 - 6, Y0 + 1, "Back");
        self.bsheet_push(X1 - 58, Y0, 58, 18, BizBtn::Close);
        // column headers (two lines as the entries), the sorted one in red
        let hy = Y0 + 20;
        self.bsheet_fill(f, X0, hy, wd, ROW_H, c[4]);
        self.bsheet_fill(f, X0 + 1, hy + 1, wd - 2, ROW_H - 2, c[1]);
        let sort = self.acc.biz.sort;
        let hi = |k: u8| if sort == k { red } else { ink };
        // the sorted column: a small triangle (down = biggest / first at the top)
        let down = !self.acc.biz.flip;
        let e0 = self.bsheet_text(f, art, hi(0), X0 + 4, hy + 1, formats::tables::ui_text::exe(0x79C00C));
        if sort == 0 {
            self.bsheet_tri(f, e0 - self.ox + 4, hy + 6, !down, red);
        }
        self.bsheet_push(X0, hy, 160, LINE + 1, BizBtn::Sort(0));
        self.bsheet_text_r(f, art, hi(7), X1 - 4, hy + 1, "Status");
        if sort == 7 {
            self.bsheet_tri(f, X1 - 4 - width("Status") - 10, hy + 6, !down, red);
        }
        self.bsheet_push(X1 - 100, hy, 100, LINE + 1, BizBtn::Sort(7));
        let fitw = if small { COLW - 10 } else { COLW - 3 };
        for (i, h) in (if small { HEAD640 } else { HEAD }).iter().enumerate() {
            let k = i as u8 + 1;
            let x1 = X0 + COLW * (i as i32 + 1) + 2;
            self.bsheet_text_r(f, art, hi(k), x1, hy + LINE + 1, h);
            if sort == k {
                self.bsheet_tri(f, x1 - width(h) - 10, hy + LINE + 6, down, red);
            }
            self.bsheet_push(x1 - COLW, hy + LINE, COLW, LINE + 2, BizBtn::Sort(k));
        }
        // the entries of this page
        let top = self.acc.biz.top.min(n.saturating_sub(1));
        let mut y = hy + ROW_H + 1;
        for (j, e) in shown.iter().skip(top).take(PAGE).enumerate() {
            self.bsheet_fill(f, X0, y, wd, ROW_H, c[4]);
            self.bsheet_fill(f, X0 + 1, y, wd - 2, ROW_H - 1, if j % 2 == 0 { c[3] } else { c[2] });
            let st = e.row.status;
            let mut status = st.text();
            if e.row.owed > 0 {
                status = format!("Owes {}", sim::building_window::text::money(e.row.owed));
            }
            let bad = st.bad() || e.row.owed > 0;
            let sw = width(&status);
            self.bsheet_text_r(f, art, if bad { red } else { ink }, X1 - 4, y + 1, &status);
            let mut name = if e.who.is_empty() { e.name.clone() } else { format!("{} - {}", e.name, e.who) };
            while width(&name) > wd - sw - 14 && name.pop().is_some() {}
            self.bsheet_text(f, art, ink, X0 + 4, y + 1, &name);
            let v = [e.row.income, e.row.illegal, e.row.protection, -e.row.wages, -e.row.costs, e.row.profit()];
            for (i, &x) in v.iter().enumerate() {
                let x1 = X0 + COLW * (i as i32 + 1) + 2;
                let t = if x == 0 && i < 5 { "-".to_string() } else { fit_money(x, fitw, width) };
                self.bsheet_text_r(f, art, if x < 0 && i == 5 { red } else { ink }, x1, y + LINE + 1, &t);
            }
            y += ROW_H;
        }
        // totals of the filter (every page)
        let ty = hy + ROW_H + 1 + ROW_H * PAGE as i32 + 3;
        let rows: Vec<Row> = shown.iter().map(|e| e.row.clone()).collect();
        let t = bs::totals(&rows);
        self.bsheet_fill(f, X0, ty, wd, ROW_H + 1, c[4]);
        self.bsheet_fill(f, X0 + 1, ty + 1, wd - 2, ROW_H - 1, c[0]);
        self.bsheet_text(f, art, ink, X0 + 4, ty + 2, "TOTAL");
        let owed: i32 = rows.iter().map(|r| r.owed.max(0)).sum();
        if owed > 0 {
            self.bsheet_text_r(f, art, red, X1 - 4, ty + 2, &format!("Owed {}", sim::building_window::text::money(owed)));
        }
        let v = [t.income, t.illegal, t.protection, -t.wages, -t.costs, t.profit];
        for (i, &x) in v.iter().enumerate() {
            let x1 = X0 + COLW * (i as i32 + 1) + 2;
            self.bsheet_text_r(f, art, if x < 0 && i == 5 { red } else { ink }, x1, ty + LINE + 2, &fit_money(x, fitw, width));
        }
        // the page: "a-b of n" and the clipboard's page arrows (file 26 #240 / #241, not drawn when disabled)
        let py = ty + ROW_H + 6;
        let range = if n == 0 { "No businesses".to_string() } else { format!("{}-{} of {n}", top + 1, (top + PAGE).min(n)) };
        self.bsheet_text(f, art, ink, X0 + 30, py + 4, &range);
        if t.skimmed > 0 {
            self.bsheet_text(f, art, red, X0 + 140, py + 4, &format!("Skimmed {}", sim::building_window::text::money(t.skimmed)));
        }
        // the clipboard's page-up / page-down records (`+0x1DA` / `+0x1E8`, each with its 640 twin), moved here
        let mut arrow = |f: &mut Frame, up: bool, x: i32, b: BizBtn| {
            let Some(cr) = super::clipboard::recs() else { return };
            let mut rec = if up { cr.up } else { cr.down };
            (rec.r800.x, rec.r800.y) = (x, py);
            (rec.r640.x, rec.r640.y) = ((x * 4).div_euclid(5), (py * 4).div_euclid(5));
            if f.small {
                // the 640 sprites carry their own offset: measure it on a scratch frame and take it out
                let mut tmp = Frame::new(f.w, f.h);
                tmp.small = true;
                let m = crate::org_rec::draw_btn(&mut tmp, oa, rec, 0, self.ox, self.oy);
                rec.r640.x -= (m.0 - x).div_euclid(5) * 4;
                rec.r640.y -= (m.1 - py).div_euclid(5) * 4;
            }
            let bx = crate::org_rec::draw_btn(f, oa, rec, 0, self.ox, self.oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(AccBtn::Biz(b))));
        };
        if top > 0 {
            arrow(f, true, X1 - 60, BizBtn::Up);
        }
        if top + PAGE < n {
            arrow(f, false, X1 - 28, BizBtn::Down);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Option<formats::GameDir> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        g.has_executable().then_some(g)
    }

    /// Week 25.011 (accountant Sidney Bartholomew): the sheet opens only in the Fan edition, sorted by profit; its
    /// figures are the saved tiles' (sim::business_sheet), and opening it changes nothing in the World.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn week25_sheet() {
        let Some(g) = game() else { return };
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let before = format!("{:?}", s.world.game.city);
        let mut o = Organiser::new();
        assert!(!o.fan, "tests run as Legacy");
        o.bsheet_btn(&s, BizBtn::Open);
        assert!(!o.acc.biz.open, "no sheet in the Legacy edition");
        o.fan = true;
        o.bsheet_btn(&s, BizBtn::Open);
        assert!(o.acc.biz.open);
        assert_eq!(o.acc.biz.all.len(), 1025);
        let shown = o.acc.biz.shown();
        // The names are the install's economics table rows of each business's type (legal `+0x44` by kind 3 / 5 / 9,
        // illegal `+0x54` by kind 2 / 4); the top three rows are the two most profitable types of this save.
        for e in shown.iter().take(3) {
            let want = if matches!(e.row.kind, 2 | 4) {
                s.world.tables.illegal_economics.get(usize::from(e.row.sub)).map_or("", |b| b.name.as_str())
            } else {
                s.world.tables.economics.businesses.get(usize::from(e.row.sub)).map_or("", |b| b.name.as_str())
            };
            assert_eq!(e.name, want, "the row's name is the install table's name");
        }
        let top: Vec<i32> = shown.iter().take(3).map(|e| e.row.profit()).collect();
        assert_eq!(top, [8838, 8655, 8308]);
        assert!(shown.windows(2).all(|p| p[0].row.profit() >= p[1].row.profit()));
        o.bsheet_btn(&s, BizBtn::Filter);
        o.bsheet_btn(&s, BizBtn::Filter);
        assert_eq!(o.acc.biz.shown().len(), 967);
        assert!(o.acc.biz.shown().iter().all(|e| e.who == "Protection"));
        assert_eq!(format!("{:?}", s.world.game.city), before);
    }

    /// The owner's save 2026-11-13 (orange gang, no accountant): the button stays greyed, the sheet does not open.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn no_accountant_no_sheet() {
        let Some(g) = game() else { return };
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../owner_saves/2026-11-13_orange_001.01");
        if !std::path::Path::new(p).exists() {
            return;
        }
        let s = Session::load(&g, p).unwrap();
        assert!(accountant::accountant(&s).is_none());
        let mut o = Organiser::new();
        o.fan = true;
        o.bsheet_btn(&s, BizBtn::Open);
        assert!(!o.acc.biz.open);
        // the figures exist anyway (sim::business_sheet), the sheet is only gated
        assert!(!entries(&s).is_empty());
    }

    #[test]
    fn money_fits() {
        let w = |t: &str| t.len() as i32 * 6;
        assert_eq!(fit_money(1234, 50, w), "$1,234");
        assert_eq!(fit_money(-108_645, 50, w), "-$108k");
        assert_eq!(fit_money(12_345_678, 50, w), "$12m");
    }

    fn entry(x: i16, income: i32, relation: Relation) -> Entry {
        let row = Row {
            x,
            y: 0,
            kind: 3,
            sub: 0,
            relation,
            manager: None,
            income,
            illegal: 0,
            protection: 0,
            owed: 0,
            wages: 0,
            costs: 0,
            skimmed: 0,
            status: bs::Status::Trading,
        };
        Entry { row, name: String::new(), who: String::new() }
    }

    #[test]
    fn sort_filter_scroll() {
        let mut u = BizUi { open: true, all: (0..40).map(|i| entry(i, i32::from(i) * 10, if i % 2 == 0 { Relation::Hood } else { Relation::Protected })).collect(), ..Default::default() };
        assert_eq!(u.shown()[0].row.x, 0);
        u.click(BizBtn::Sort(1));
        assert_eq!(u.shown()[0].row.x, 39);
        u.click(BizBtn::Sort(1));
        assert_eq!(u.shown()[0].row.x, 0);
        u.click(BizBtn::Filter);
        assert!(u.shown().iter().all(|e| e.row.relation == Relation::Hood));
        assert_eq!(u.shown().len(), 20);
        u.click(BizBtn::Down);
        assert_eq!(u.top, PAGE);
        u.click(BizBtn::Down);
        assert_eq!(u.top, PAGE);
        u.click(BizBtn::Up);
        assert_eq!(u.top, 0);
        u.click(BizBtn::Close);
        assert!(!u.open);
    }
}
