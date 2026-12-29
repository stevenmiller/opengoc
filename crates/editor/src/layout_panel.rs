// SPDX-License-Identifier: GPL-3.0-or-later
//! The start list's layout panel (docs/map_editor.md section 20, run 72 j): the new city's seed and its layout slots
//! (railway, railway column, station row, tram avenue columns / rows, river, the river's course draws), each either
//! the seed's own draw or a chosen value of the original generator's draw range for that slot. Every change builds
//! the city again (`source::preview`, the generator under `sim::new_city::with_layout_edit`), so the panel shows the
//! values the city got, the generator's refusals live, and the generated city drawn as the editor draws cities.
//! Enter opens that city (`Source::NewCity` with the chosen layout, as `new:<seed>:...` on the command line).
//! Run 78 a: rows for the real-map inputs of run 76 e (the city centre's column / row inside the original's draw
//! window, the three land-value growth values, the chosen park blocks); a click on the preview sets the centre (a
//! centre row selected) or adds / removes a park block (the parks row selected).
//! Run 82 q: key H switches the city size (original / huge; shown in the panel's head line); a Huge city's
//! panel has its 6 + 6 tram avenues (`sim::new_city::large::avenue_window`), its own river band and the three
//! secondary business centres (chosen by clicking the preview, `LayoutEdit::large`).

use crate::gfx::{Art, Frame};
use crate::plan::BLOCK;
use crate::source::{self, Source};
use crate::view::{self, Camera, TileMasks, Toggles};
use formats::GameDir;
use sim::map_size::MapSize;
use sim::new_city::{large, rail_ranges, station_range, tram_range, LayoutEdit, LayoutReport};

/// One row of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Seed,
    Rail,
    RailCol,
    Station,
    Col(usize),
    Row(usize),
    River,
    /// The river's course draw `k` (`LayoutEdit::river`).
    RiverDraw(usize),
    /// Run 78 a: the city centre's column / row (`LayoutEdit::centre`).
    CentreCol,
    CentreRow,
    /// The land-value growth value `i` (`LayoutEdit::growth`: A, B, V).
    Growth(usize),
    /// The chosen park blocks (`LayoutEdit::parks`).
    Parks,
    /// Run 82 q: secondary business centre `k` of a large city (`LayoutEdit::large.secondary`).
    Secondary(usize),
}

/// The growth values' ranges (`a % 0x33`, `b % 0x29`, the centre seed's value - 195).
const GROWTH_MAX: [i32; 3] = [50, 40, 10];
/// Refused parks shown one per line; the rest are counted.
const PARK_REFUSALS_SHOWN: usize = 3;

pub struct LayoutPanel {
    pub seed: u32,
    pub edit: LayoutEdit,
    pub sel: usize,
    /// What the last build did with the layout, and its error (the city did not build).
    pub report: LayoutReport,
    pub error: Option<String>,
    /// The preview: the city's plan picture (border in plan pixels) and its overlay masks.
    preview: Option<(Frame, i32, TileMasks)>,
    /// The layout changed since the last build.
    pub dirty: bool,
    /// The first text line shown (run 78 a: a long river course and the real-map rows make more lines than fit).
    pub top: usize,
}

/// Panel geometry (the list screen, 1024 x 768).
pub const SLOT_Y: i32 = 60;
pub const SLOT_ROW: i32 = 14;
pub const PREVIEW: (i32, i32, i32, i32) = (476, 60, 532, 430);
/// Text lines shown at once (the rest scroll with the selection).
pub const VISIBLE: usize = ((736 - SLOT_Y) / SLOT_ROW) as usize;

impl LayoutPanel {
    pub fn new(seed: u32, edit: LayoutEdit) -> LayoutPanel {
        LayoutPanel { seed, edit, sel: 0, report: LayoutReport::default(), error: None, preview: None, dirty: true, top: 0 }
    }

    /// The map size of the city (blocks).
    fn dims(&self) -> (i32, i32) {
        (self.edit.size.blocks_w as i32, self.edit.size.blocks_h as i32)
    }

    fn is_large(&self) -> bool {
        self.edit.size.is_large()
    }

    /// Tram avenue columns (and rows): 4, or [`large::AVENUES`] on a large city.
    fn avenues(&self) -> usize {
        if self.is_large() {
            large::AVENUES
        } else {
            4
        }
    }

    /// The avenue columns / rows the last build gave the city.
    fn got_avenues(&self) -> (Vec<i32>, Vec<i32>) {
        let r = &self.report;
        if self.is_large() {
            (r.large_cols.clone(), r.large_rows.clone())
        } else {
            (r.tram_cols.to_vec(), r.tram_rows.to_vec())
        }
    }

    /// The rows: seed, railway, its column and station, the 4 (6) avenue columns and rows, the river and its course
    /// draws (as many as the last build made, or chosen), the centre and growth rows, a large city's secondary
    /// centres, the parks (the last row).
    pub fn slots(&self) -> Vec<Slot> {
        let mut v = vec![Slot::Seed, Slot::Rail, Slot::RailCol, Slot::Station];
        v.extend((0..self.avenues()).map(Slot::Col));
        v.extend((0..self.avenues()).map(Slot::Row));
        v.push(Slot::River);
        let n = self.report.river.len().max(self.edit.river.iter().rposition(Option::is_some).map_or(0, |k| k + 1));
        v.extend((0..n).map(Slot::RiverDraw));
        v.extend([Slot::CentreCol, Slot::CentreRow]);
        v.extend((0..3).map(Slot::Growth));
        // run 82 q: a large city's secondary centres before the parks (the parks stay the last row)
        if self.is_large() {
            v.extend((0..large::SECONDARY).map(Slot::Secondary));
        }
        v.push(Slot::Parks);
        v
    }

    /// The centre's draw window `((c1+c2)/2 +- 2, (r1+r2)/2 +- 2)` of the avenues the city got (the generator's rule).
    /// Run 82 q: the middle avenues are 2 and 3 of a large city's 6.
    pub fn centre_window(&self) -> (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) {
        let (c, r) = self.got_avenues();
        let i = self.avenues() / 2 - 1;
        let at = |v: &[i32], k: usize| v.get(k).copied().unwrap_or(0);
        let (mx, my) = ((at(&c, i) + at(&c, i + 1)) >> 1, (at(&r, i + 1) + at(&r, i)) >> 1);
        (mx - 2..=mx + 2, my - 2..=my + 2)
    }

    /// Builds the city of the current layout again (the preview, the reported values and refusals).
    pub fn build(&mut self, g: &GameDir, art: &Art) {
        self.dirty = false;
        let (city, report) = source::preview(g, self.seed, &self.edit);
        self.report = report;
        match city {
            Ok(c) => {
                let (pic, border) = view::plan_picture(art, &c, Toggles::default());
                self.preview = Some((pic, border, TileMasks::new(&c)));
                self.error = None;
            }
            Err(e) => {
                self.preview = None;
                self.error = Some(e);
            }
        }
        self.scroll();
    }

    /// Scrolls the text lines so that the selected slot's lines are shown.
    pub fn scroll(&mut self) {
        let sel = self.slots().get(self.sel).copied();
        let lines = self.lines();
        let Some(first) = lines.iter().position(|l| Some(l.0) == sel) else { return };
        let last = lines.iter().rposition(|l| Some(l.0) == sel).unwrap_or(first);
        if last >= self.top + VISIBLE {
            self.top = last + 1 - VISIBLE;
        }
        if first < self.top {
            self.top = first;
        }
        self.top = self.top.min(lines.len().saturating_sub(VISIBLE));
    }

    /// The source Enter opens.
    pub fn source(&self) -> Source {
        Source::NewCity(self.seed, self.edit.clone())
    }

    /// The allowed values of a value slot (the original generator's draw range), with the river draw's mask.
    fn allowed(&self, s: Slot) -> Vec<i32> {
        let (w, h) = self.dims();
        match s {
            Slot::RailCol => rail_ranges(w).into_iter().flatten().collect(),
            Slot::Station => station_range(h).collect(),
            Slot::Col(i) if self.is_large() => large::avenue_window(true, i, w, h).collect(),
            Slot::Row(i) if self.is_large() => large::avenue_window(false, i, w, h).collect(),
            Slot::Col(i) => tram_range(true, i, w, h).collect(),
            Slot::Row(i) => tram_range(false, i, w, h).collect(),
            Slot::RiverDraw(k) => (0..=i32::from(self.river_mask(k))).collect(),
            Slot::CentreCol => self.centre_window().0.collect(),
            Slot::CentreRow => self.centre_window().1.collect(),
            Slot::Growth(i) => (0..=GROWTH_MAX[i]).collect(),
            _ => Vec::new(),
        }
    }

    fn river_mask(&self, k: usize) -> u8 {
        self.report.river_masks.get(k).copied().unwrap_or(if k == 0 || k % 2 == 1 { 3 } else { 7 })
    }

    /// The chosen value of a slot (`None`: the seed's draw).
    fn chosen(&self, s: Slot) -> Option<i32> {
        match s {
            Slot::RailCol => self.edit.rail_col,
            Slot::Station => self.edit.station_row,
            Slot::Col(i) if self.is_large() => self.edit.large.cols[i],
            Slot::Row(i) if self.is_large() => self.edit.large.rows[i],
            Slot::Col(i) => self.edit.tram_cols[i],
            Slot::Row(i) => self.edit.tram_rows[i],
            Slot::RiverDraw(k) => self.edit.river.get(k).copied().flatten().map(i32::from),
            Slot::CentreCol => self.edit.centre.map(|c| c.0),
            Slot::CentreRow => self.edit.centre.map(|c| c.1),
            Slot::Growth(i) => self.edit.growth[i],
            _ => None,
        }
    }

    /// The value the last build gave a slot.
    fn got(&self, s: Slot) -> Option<i32> {
        let r = &self.report;
        match s {
            Slot::RailCol => r.has_rail.then_some(r.rail_col),
            Slot::Station => r.station_row,
            Slot::Col(i) => self.got_avenues().0.get(i).copied(),
            Slot::Row(i) => self.got_avenues().1.get(i).copied(),
            Slot::RiverDraw(k) => r.river.get(k).map(|&v| i32::from(v)),
            Slot::CentreCol => Some(r.centre.0),
            Slot::CentreRow => Some(r.centre.1),
            Slot::Growth(i) => Some(r.growth[i]),
            _ => None,
        }
    }

    fn set(&mut self, s: Slot, v: Option<i32>) {
        match s {
            Slot::RailCol => self.edit.rail_col = v,
            Slot::Station => self.edit.station_row = v,
            Slot::Col(i) if self.is_large() => self.edit.large.cols[i] = v,
            Slot::Row(i) if self.is_large() => self.edit.large.rows[i] = v,
            Slot::Col(i) => self.edit.tram_cols[i] = v,
            Slot::Row(i) => self.edit.tram_rows[i] = v,
            Slot::Secondary(k) if v.is_none() => self.edit.large.secondary[k] = None,
            Slot::RiverDraw(k) => {
                if self.edit.river.len() <= k {
                    self.edit.river.resize(k + 1, None);
                }
                self.edit.river[k] = v.map(|v| v as u8);
                while self.edit.river.last() == Some(&None) {
                    self.edit.river.pop();
                }
            }
            // one coordinate chosen: the other is the one the city got (a centre is a block)
            Slot::CentreCol | Slot::CentreRow => {
                let (x, y) = self.edit.centre.unwrap_or(self.report.centre);
                self.edit.centre = v.map(|v| if s == Slot::CentreCol { (v, y) } else { (x, v) });
            }
            Slot::Growth(i) => self.edit.growth[i] = v,
            Slot::Parks if v.is_none() => self.edit.parks.clear(),
            _ => {}
        }
    }

    /// Left / Right (`d` = -1 / +1) on the selected slot: the next allowed value (from the value the city got), the
    /// seed, or the railway / river choice (the draw, yes, no).
    pub fn step(&mut self, d: i32) {
        let slots = self.slots();
        let Some(&s) = slots.get(self.sel) else { return };
        match s {
            Slot::Seed => self.seed = if d > 0 { self.seed.wrapping_add(1) } else { self.seed.saturating_sub(1).max(1) },
            // parks and secondary centres are chosen by clicking the preview
            Slot::Parks | Slot::Secondary(_) => return,

            Slot::Rail | Slot::River => {
                let o = if s == Slot::Rail { &mut self.edit.has_rail } else { &mut self.edit.has_river };
                let order = [None, Some(true), Some(false)];
                let i = order.iter().position(|x| x == o).unwrap_or(0) as i32;
                *o = order[(i + d).rem_euclid(3) as usize];
            }
            _ => {
                let vals = self.allowed(s);
                let cur = self.chosen(s).or(self.got(s)).unwrap_or(vals[0]);
                let i = vals.iter().position(|&v| v == cur).map_or(0, |i| (i as i32 + d).rem_euclid(vals.len() as i32) as usize);
                self.set(s, Some(vals[i]));
            }
        }
        self.dirty = true;
    }

    /// Del / Backspace: the selected slot back to the seed's draw.
    pub fn use_draw(&mut self) {
        let slots = self.slots();
        match slots.get(self.sel) {
            Some(Slot::Rail) => self.edit.has_rail = None,
            Some(Slot::River) => self.edit.has_river = None,
            Some(&s) => self.set(s, None),
            None => {}
        }
        self.dirty = true;
    }

    /// H (run 82 q): the other city size (original 40 x 32 / Fan Huge 80 x 64), from the seed's draws (every slot's
    /// range changes with the size).
    #[cfg(feature = "fan-edition")]
    pub fn toggle_size(&mut self) {
        let size = if self.is_large() { MapSize::ORIGINAL } else { MapSize::HUGE };
        self.edit = LayoutEdit { size, ..LayoutEdit::default() };
        self.sel = self.sel.min(self.slots().len() - 1);
        self.dirty = true;
    }

    /// The city size as the head line shows it.
    pub fn size_text(&self) -> String {
        let s = self.edit.size;
        let what = if s == MapSize::HUGE { "huge" } else if s.is_large() { "large" } else { "original" };
        format!("{what} ({} x {} blocks)", s.blocks_w, s.blocks_h)
    }

    /// R: every slot back to the seed's draws (the city size stays).
    pub fn reset(&mut self) {
        self.edit = LayoutEdit { size: self.edit.size, ..LayoutEdit::default() };
        self.dirty = true;
    }

    fn name(&self, s: Slot) -> String {
        match s {
            Slot::Seed => "Seed".into(),
            Slot::Rail => "Railway".into(),
            Slot::RailCol => "Railway column".into(),
            Slot::Station => "Station row".into(),
            Slot::Col(i) => format!("Tram avenue column {}", i + 1),
            Slot::Row(i) => format!("Tram avenue row {}", i + 1),
            Slot::River => "River".into(),
            Slot::RiverDraw(0) => "  river start".into(),
            Slot::RiverDraw(k) if self.river_mask(k) == 7 => "  river bend".into(),
            Slot::RiverDraw(_) => "  river run".into(),
            Slot::CentreCol => "City centre column".into(),
            Slot::CentreRow => "City centre row".into(),
            Slot::Growth(0) => "Land value growth A".into(),
            Slot::Growth(1) => "Land value growth B".into(),
            Slot::Growth(_) => "Land value centre V".into(),
            Slot::Parks => "Parks".into(),
            Slot::Secondary(k) => format!("Secondary centre {}", k + 1),
        }
    }

    /// What a value means (river course draws).
    fn meaning(&self, s: Slot, v: i32) -> String {
        match s {
            Slot::RiverDraw(0) => format!("{v} (block row {})", self.river_start() + v),
            Slot::RiverDraw(k) if self.river_mask(k) == 7 => {
                let m = match v {
                    0 => "up 2",
                    1 | 2 => "up 1",
                    3 | 4 => "straight",
                    5 | 6 => "down 1",
                    _ => "down 2",
                };
                format!("{v} ({m})")
            }
            Slot::RiverDraw(_) => format!("{v} ({} blocks)", v + 5),
            Slot::Growth(0) => format!("{v} (top value {})", v + 200),
            Slot::Growth(1) => format!("{v} (outer areas {} blocks each)", (64 - v) >> 2),
            Slot::Growth(_) => format!("{v} (centre value {})", v + 195),
            _ => v.to_string(),
        }
    }

    fn ranges_text(&self, s: Slot) -> String {
        match s {
            Slot::Seed => "+ / -".into(),
            Slot::Rail | Slot::River => "draw / yes / no".into(),
            Slot::Parks | Slot::Secondary(_) => "click a preview block".into(),
            Slot::RailCol => {
                let [a, b] = rail_ranges(self.dims().0);
                format!("{}..{}, {}..{}", a.start(), a.end(), b.start(), b.end())
            }
            _ => {
                let v = self.allowed(s);
                format!("{}..{}", v[0], v[v.len() - 1])
            }
        }
    }

    /// The generator's refusal of a slot's chosen value (from the last build).
    pub fn refusal(&self, s: Slot) -> Option<&str> {
        let r = &self.report.refused;
        let hit = |p: &str| r.iter().find(|x| x.starts_with(p)).map(String::as_str);
        match s {
            Slot::Col(i) => hit(&format!("tram avenue column {i} =")),
            Slot::Row(i) => hit(&format!("tram avenue row {i} =")),
            Slot::RailCol => hit("railway column "),
            Slot::Station => hit("station row "),
            Slot::Rail => hit("no railway and no river").or_else(|| hit("railway column / station row chosen")),
            Slot::River => hit("no railway and no river"),
            Slot::CentreCol => hit("centre "),
            Slot::Growth(i) => hit(&format!("growth value {i} =")),
            Slot::Secondary(k) => hit(&format!("secondary centre {k} ")),
            _ => None,
        }
    }

    /// The river's first row: the original's 16, a large city's band start (`large::band`).
    fn river_start(&self) -> i32 {
        if self.is_large() {
            large::band(self.dims().1).start_row
        } else {
            16
        }
    }

    /// The panel's text lines (colour, text) per slot row, as drawn and dumped: `name: value | allowed`, a chosen
    /// value in yellow, the seed's draw in grey (`draw: <value the city got>`), a refused choice in red with the reason.
    pub fn lines(&self) -> Vec<(Slot, u32, String)> {
        let mut out = Vec::new();
        for s in self.slots() {
            let value = match s {
                Slot::Seed => (self.seed.to_string(), true),
                Slot::Parks => match self.edit.parks.len() {
                    0 => ("none chosen (the border ring's own parks)".to_string(), false),
                    n => (format!("{n} chosen, {} laid", self.report.parks.len()), true),
                },
                Slot::Secondary(k) => match (self.edit.large.secondary[k], self.report.secondary.get(k)) {
                    (Some((x, y)), _) => (format!("{x}/{y}"), true),
                    (None, Some((x, y))) => (format!("draw: {x}/{y}"), false),
                    (None, None) => ("none".to_string(), false),
                },
                Slot::Rail | Slot::River => {
                    let (o, got) = if s == Slot::Rail { (self.edit.has_rail, self.report.has_rail) } else { (self.edit.has_river, self.report.has_river) };
                    let yn = |b: bool| if b { "yes" } else { "no" };
                    match o {
                        Some(b) => (yn(b).to_string(), true),
                        None => (format!("draw: {}", yn(got)), false),
                    }
                }
                _ => match (self.chosen(s), self.got(s)) {
                    (Some(v), _) => (self.meaning(s, v), true),
                    (None, Some(v)) => (format!("draw: {}", self.meaning(s, v)), false),
                    (None, None) => ("none".to_string(), false),
                },
            };
            let refused = self.refusal(s);
            let ink = if refused.is_some() { 0xFF6060 } else if value.1 { 0xFFE080 } else { 0x909090 };
            out.push((s, ink, format!("{}: {}  [{}]", self.name(s), value.0, self.ranges_text(s))));
            if let Some(r) = refused {
                out.push((s, 0xFF6060, format!("    refused: {}", r.split_once(": ").map_or(r, |x| x.1))));
            }
            if s == Slot::Parks {
                // the chosen blocks, 8 to a line, then the refused ones with the generator's reason
                for chunk in self.edit.parks.chunks(8) {
                    out.push((s, 0xFFE080, format!("    {}", chunk.iter().map(|(x, y)| format!("{x}/{y}")).collect::<Vec<_>>().join(" "))));
                }
                let refused: Vec<&String> = self.report.refused.iter().filter(|r| r.starts_with("park ")).collect();
                for r in refused.iter().take(PARK_REFUSALS_SHOWN) {
                    out.push((s, 0xFF6060, format!("    refused: {}", &r[5..])));
                }
                if refused.len() > PARK_REFUSALS_SHOWN {
                    out.push((s, 0xFF6060, format!("    refused: {} more", refused.len() - PARK_REFUSALS_SHOWN)));
                }
            }
        }
        out
    }

    /// The layout line of the city the panel shows (`new:<seed>:...`, the command-line form).
    pub fn spec(&self) -> String {
        format!("new:{}:{}", self.seed, self.report.spec())
    }

    /// Up / Down.
    pub fn move_sel(&mut self, d: i32) {
        let n = self.slots().len() as i32;
        self.sel = (self.sel as i32 + d).clamp(0, n - 1) as usize;
        self.scroll();
    }

    /// The preview's camera: the whole plan picture fitted into [`PREVIEW`].
    fn camera(pic: &Frame, border: i32) -> Camera {
        let (_, _, pw, ph) = PREVIEW;
        let zoom = (pw as f32 / pic.w as f32).min(ph as f32 / pic.h as f32);
        Camera { sx: -border as f32, sy: -border as f32, zoom }
    }

    /// The block under frame pixel (x, y) of the preview, if any.
    pub fn preview_block(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (px, py, pw, ph) = PREVIEW;
        let (pic, border, _) = self.preview.as_ref()?;
        if x < px || y < py || x >= px + pw || y >= py + ph {
            return None;
        }
        let (fx, fy) = Self::camera(pic, *border).to_plan(x - px, y - py);
        let (bx, by) = ((fx / BLOCK as f32).floor() as i32, (fy / BLOCK as f32).floor() as i32);
        let (w, h) = self.dims();
        ((0..w).contains(&bx) && (0..h).contains(&by)).then_some((bx, by))
    }

    /// Frame pixel rectangle of block (x, y) in the preview.
    pub fn block_rect(&self, x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
        let (pic, border, _) = self.preview.as_ref()?;
        let cam = Self::camera(pic, *border);
        let at = |v: i32, s: f32| ((v * BLOCK) as f32 - s) * cam.zoom;
        let (x0, y0) = (at(x, cam.sx) as i32 + PREVIEW.0, at(y, cam.sy) as i32 + PREVIEW.1);
        let (x1, y1) = (at(x + 1, cam.sx) as i32 + PREVIEW.0, at(y + 1, cam.sy) as i32 + PREVIEW.1);
        Some((x0, y0, x1 - x0, y1 - y0))
    }

    /// A click on the preview: with a centre row selected the centre goes there; with the parks row selected the
    /// block becomes a chosen park (or is no longer one).
    fn click_preview(&mut self, b: (i32, i32)) {
        match self.slots().get(self.sel) {
            Some(Slot::CentreCol | Slot::CentreRow) => self.edit.centre = Some(b),
            Some(&Slot::Secondary(k)) => self.edit.large.secondary[k] = Some(b),
            Some(Slot::Parks) => match self.edit.parks.iter().position(|&p| p == b) {
                Some(i) => {
                    self.edit.parks.remove(i);
                }
                None => self.edit.parks.push(b),
            },
            _ => return,
        }
        self.dirty = true;
    }

    /// A click at frame pixel (x, y): on a slot row it selects it, on the preview see [`LayoutPanel::click_preview`].
    pub fn click(&mut self, x: i32, y: i32) {
        if let Some(b) = self.preview_block(x, y) {
            return self.click_preview(b);
        }
        if x >= PREVIEW.0 || y < SLOT_Y {
            return;
        }
        let row = self.top + ((y - SLOT_Y) / SLOT_ROW) as usize;
        let lines = self.lines();
        if let Some((s, _, _)) = lines.get(row) {
            if let Some(i) = self.slots().iter().position(|x| x == s) {
                self.sel = i;
            }
        }
    }

    pub fn draw(&self, f: &mut Frame, art: &Art, log: &mut Vec<(u32, i32, i32, String)>) {
        let mut text = |f: &mut Frame, ink: u32, x: i32, y: i32, s: String| {
            f.ctext(&art.font, ink, x, y, &s);
            log.push((ink, x, y, s));
        };
        text(f, 0xE8E8E8, 20, 30, "New city layout: Up / Down a slot, Left / Right its value, Del the seed's draw, R all draws, H the city size, Enter opens the city, Esc the list.".into());
        #[cfg(not(feature = "fan-edition"))]
        text(f, 0xB0B0B0, 20, 44, format!("City size: {}", self.size_text()));
        #[cfg(feature = "fan-edition")]
        text(f, 0xB0B0B0, 20, 44, format!("City size: {} (H: {})", self.size_text(), if self.is_large() { "original" } else { "huge" }));
        text(f, 0xB0B0B0, 20, 744, "City centre, parks, secondary centres: select the row, then click a block of the preview (a chosen park again: no longer a park).".into());
        let slots = self.slots();
        let sel = slots.get(self.sel).copied();
        let lines = self.lines();
        if self.top > 0 {
            text(f, 0x909090, PREVIEW.0 - 110, SLOT_Y - 14, "(more above)".into());
        }
        if lines.len() > self.top + VISIBLE {
            text(f, 0x909090, PREVIEW.0 - 110, SLOT_Y + VISIBLE as i32 * SLOT_ROW, "(more below)".into());
        }
        for (row, (s, ink, line)) in lines.into_iter().skip(self.top).take(VISIBLE).enumerate() {
            let y = SLOT_Y + row as i32 * SLOT_ROW;
            if Some(s) == sel && !line.starts_with("    ") {
                f.fill(16, y - 1, PREVIEW.0 - 28, SLOT_ROW, 0x304860);
            }
            text(f, ink, 24, y, line);
        }
        let (px, py, pw, ph) = PREVIEW;
        f.rect(px - 1, py - 1, pw + 2, ph + 2, 0x606870);
        match &self.preview {
            Some((pic, border, masks)) => {
                let cam = Self::camera(pic, *border);
                let t = Toggles { river: true, ..Toggles::default() };
                view::draw_map(f, PREVIEW, pic, *border, &cam, t, masks);
                // the selected real-map row's blocks: the centre's draw window and the centre, or the chosen parks
                let mark = |f: &mut Frame, x: i32, y: i32, c: u32| {
                    if let Some((rx, ry, rw, rh)) = self.block_rect(x, y) {
                        f.rect(rx, ry, rw, rh, c);
                    }
                };
                match sel {
                    Some(Slot::CentreCol | Slot::CentreRow) => {
                        let (wx, wy) = self.centre_window();
                        for y in wy.clone() {
                            for x in wx.clone() {
                                mark(f, x, y, 0x808080);
                            }
                        }
                        mark(f, self.report.centre.0, self.report.centre.1, 0xFFE080);
                    }
                    Some(Slot::Secondary(k)) => {
                        for (j, &(x, y)) in self.report.secondary.iter().enumerate() {
                            mark(f, x, y, if j == k { 0xFFE080 } else { 0x808080 });
                        }
                    }
                    Some(Slot::Parks) => {
                        for &(x, y) in &self.edit.parks {
                            mark(f, x, y, if self.report.parks.contains(&(x, y)) { 0xFFE080 } else { 0xFF6060 });
                        }
                    }
                    _ => {}
                }
            }
            None => text(f, 0xFF6060, px + 8, py + 8, self.error.clone().unwrap_or_else(|| "building...".into())),
        }
        let state = if self.report.refused.is_empty() { (0xE8E8E8, "The city:".to_string()) } else { (0xFF6060, format!("{} choice(s) refused (Enter will not open it); the city with the draw kept there:", self.report.refused.len())) };
        text(f, state.0, px, py + ph + 10, state.1);
        // the command-line form, broken into lines that fit under the preview
        let mut y = py + ph + 24;
        for l in wrap_spec(art, &self.spec(), pw) {
            text(f, 0xB0C0D0, px, y, l);
            y += SLOT_ROW;
        }
    }
}

/// A `new:` spec in lines at most `width` pixels wide, broken after a `:` or `,` (the lines joined give the spec
/// back; a long river course breaks too).
pub fn wrap_spec(art: &Art, spec: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for part in spec.split_inclusive([':', ',']) {
        if !cur.is_empty() && Frame::ctext_width(&art.font, &format!("{cur}{part}")) > width {
            out.push(std::mem::take(&mut cur));
        }
        cur.push_str(part);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
