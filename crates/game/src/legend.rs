// SPDX-License-Identifier: GPL-3.0-or-later
//! The map legend (window type 0xC / 0x17, ctor 0x542E30, vtable 0x77FA10 / 0x780C70 for 0x17; run 32 H, Ghidra
//! copy 17): the business-type list beside the City Plan's (and the Rooftop view's) Controlled Businesses and
//! Building Types overlays, with its two child windows, a typed-search edit box (type 5) and a drop-down list
//! (type 4). docs/systems/ui.md "Map legend".
//!
//! - **Open**: the plan's overlay toggle 0x4EBF00 runs `Window_open(400, 0x46, 0x80, 0x80)` with type 0x17 for
//!   Controlled Businesses (flag 0x20; `Window_open` sets `+0x40` = 8: the All / Owned / Protected strip, then
//!   `LegendWindow_set_gang` 0x543580(the player's gang)) and type 0xC for Building Types (0x100, gang 0xFF). Frame
//!   style 2, sprite frame, draggable (`+0x2C`; slot 13 0x544E90 moves the children too), no title.
//! - **Slot 2** 0x543010: every type (economy records game `+0x9E0`, then the 15 illegal ones at `+0xA2C`) sorted
//!   by name with `_strcmpi` (an exchange sort, [`sort_types`]); the counts 0x543630; the edit box (type 5) at the
//!   client origin (0x738560: below the strip) with style 0x5FADD0 `{0x88, 3, 0xA8, 0xFB, 26, "", 0, 1}`; the list
//!   (type 4) 0x14 below it with style 0x6FFAA0 `{0x88, 3, 0xA8, 0xFB, 1, 6, 0x66, 0x66, 1, 0xFF, 0xE5}`; client =
//!   (max(list w, edit w) + 3, list h expanded + 0x17) (0x738520 adds the strip; slot 9 rounds a sprite-framed
//!   width down to 4s).
//! - **Counts** 0x543630 (+0x154 per type): gang 0xFF: record `+0x64` (NP) >> 6 for the legal types, then the lot
//!   record (`+0x9C4`) = every tile of kind 1 plus every kind-2 tile the local player does not know (vt `+0x90`,
//!   tile bit `+0x28`), and each gang's kind-2 list `+0x1FC` adds 1 to its illegal type (`+0x54`) when known; a
//!   gang: mode All (`+0x164`) the owned short (record `+0x78 + 2g`, illegal `+0x5E`), Owned (`+0x165`) the run
//!   short (`+0x70`, `+0x56`), Protected (`+0x166`) owned − run (the `Business_tally_week` counts, sim::week). Rows
//!   (`+0x150`, `+0x118` of them): gang 0xFF all types in sorted order, a gang only the types with owned or run ≠ 0
//!   (All), run ≠ 0 (Owned), owned − run > 0 (Protected). `+0x168` = game `+0xA1C + 4g` (run total), `+0x16C` =
//!   `+0xA0C + 4g` − that.
//! - **Rows** 0x544000: the style again, `"%s" + 10 × \x01 + "%i"` (name, count), `--------NONE--------` for no row,
//!   then row 0 selected (0x6FF110). [`Legend::selected_type`] (0x5445F0) / [`Legend::mode`] (0x544620) feed the
//!   overlays ([`crate::overlays::set_filter`] / [`crate::overlays::set_mode`]).
//! - **Update** 0x544700 (variant 0x17): Owned is disabled (2) while the gang runs nothing (`+0xA1C` = 0; shown in
//!   Owned → back to All), Protected while owned = run; a change of those totals recounts (All / Protected keep
//!   the selected type by name through the typed search 0x544350); presses 100 / 0x65 / 0x66 switch the mode (only
//!   from 0), 400 closes (event 1 to the plan: its overlay flag goes off).
//! - **Draw** 0x543440: frame, client below the strip filled 0xF0, the mode button lit (`WindowIcons` strip 8,
//!   0x737990), 0x68 / 0x69 over a disabled Owned / Protected. Hit test 0x544570: strip zones 100..0x66 request
//!   tooltip zone − 0x13 (not while captured); a disabled button answers 0xB. Help ids 0x544650.
//! - **Drop-down list** (type 4, ctor 0x6FE360, vtable 0x781CA0; the lieutenant list window's): collapsed it shows
//!   the selected row and the `Arrows.spr` frame 1 right of it; a press on it expands it to the shown rows (≤ 6) with
//!   the scroll bar (frames 0 / 1, 2 / 3 while held on them, track 0xA8, thumb 0x66) and the hover row (text 0xFB on
//!   0x88); a press on a row selects it (event 4) and collapses; a press anywhere else collapses it (update 0x6FF460,
//!   draw 0x6FE6C0, hit test 0x6FEAE0, rows 0x6FF290 / 0x6FEFA0: the text width only grows, set count 0x6FEE40).
//!   Rows are text 0x88 on 0xFB. Help id 0x1F8 (9, 0x193).
//! - **The legend's list** is a subclass of it (vtable 0x77F1D8, update 0x4F2B80, draw 0x4F3010, set count
//!   0x4F3280): **always open** (its update sets the expanded height every frame), six rows and the scroll bar;
//!   a press on a row selects it (event 4) without collapsing; the selected row is text 0xFF on 0xE5, the row under
//!   the mouse 0xFB on 0x88 (only while the mouse is over the list). Measured on the original's own drawing of the
//!   Building Types and Controlled Businesses legends (render oracle `window`, 2026-12-22).
//! - **Edit box** (type 5, ctor 0x5FA5A0, vtable 0x7805B8): a click focuses it (one focus for all edit boxes,
//!   0x7B3B80) and puts the caret at the clicked glyph; characters (0x5FB7A0: capital at the start / after a
//!   space, else small; only `a-z A-Z 0-9 space`, accented letters and `,.?!"£$%&*()[]+-#></`) are inserted at the
//!   caret (26 at most), Backspace / Delete remove one, Left / Right / Home / End move the caret, Enter drops the
//!   focus; every change sends event 9 with the text (0x5FAAF0) → the legend's typed search 0x544350 (trailing
//!   spaces cut but the first, binary search of the prefix with `strncmp`, then back while the row before matches —
//!   never back to row 0). Draw 0x5FA7B0: text 0x88 on 0xFB, caret 2 pixels wide in 0x88 blinking 500 ms. Help id
//!   0x1F7.
//!
//! While the edit box has the focus the views take no hot keys (`CityPlanView_update` 0x4EC770 reads its keys only
//! with `DAT_007B3B80` = 0); here the box gets every key.
//!
//! - **Close** (run 50 f, code-read): the view owns the window (`+0x1D0` / `+0x1D4` of the plan, `+0x208` / `+0x20C`
//!   of the Rooftop view) and closes it with its overlay flag (0x4F03E0 / 0x759DA0 command 0x800000; 0x20 and
//!   0x100 shut each other out) and when the view itself closes (slot 4 0x4EB160 / 0x7538D0: {0x800000, 0x128}).
//!   Plan <-> Rooftop hands the window ids over (0x4EB730 / 0x753DD0 pass the state, then set their own ids to
//!   -1), so the same legend stays; to the street view (0x4EB730 / 0x753FD0) only the flags go (0x70E7B0 keeps
//!   no window) and the closing view closes the legend; back from the street (0x707B80) the flags 8 / 0x20 /
//!   0x100 are re-toggled through 0x4EBF00 / 0x754960, i.e. a **new** legend (mode All, row 0). [`sync`] is that
//!   rule (shown with its overlay outside the street view, a new one after a street visit).

use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::tagged;
use crate::windrag::{self, Borders, Geom};
use crate::winframe;
use formats::save::city::TileBody;
use sim::world::World;

/// `Window_open(400, 0x46, 0x80, 0x80)`.
pub const X: i32 = 400;
pub const Y: i32 = 0x46;
const OPEN: (i32, i32) = (0x80, 0x80);
const STYLE: i32 = 2;
/// The strip `+0x40` of variant 0x17.
pub const STRIP: usize = 8;
const CLIENT_FILL: usize = 0xF0;
/// The list's style (0x6FFAA0 copies it to the window): text `+0x134`, border `+0x48`, frame / track `+0x4C`, the
/// rows' paper `+0x128`, rows shown at most `+0x164`, thumb `+0x17C`, and (the legend's list only) the selected
/// row's text `+0x138` on `+0x13C`. The rows routine 0x6FF290 paints three row pictures: every row (`+0x11C`: text
/// 0x88 on 0xFB), the hover row (`+0x118`: text 0xFB on 0x88) and the selected row (`+0x120`: text 0xFF on 0xE5).
/// Checked against the original's own drawing of the legend (render oracle, 2026-12-22): rows on 0xFB, the
/// selected row 0xE5 / 0xFF, the row under the mouse 0x88 / 0xFB.
const INK: usize = 0x88;
const BORDER: i32 = 3;
const FILL: usize = 0xA8;
const ROW_BG: usize = 0xFB;
const HOVER_INK: usize = 0xFB;
const HOVER_BG: usize = 0x88;
const SEL_INK: usize = 0xFF;
const SEL_BG: usize = 0xE5;
const MAX_SHOWN: usize = 6;
const THUMB: usize = 0x66;
/// The edit box (0x5FADD0): text background and characters at most.
const EDIT_BG: usize = 0xFB;
const EDIT_CAP: usize = 26;
static NONE: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| formats::tables::ui_text::exe(0x79D290));
/// 0x5FB7A0's character set (exe 0x7A59A0).
pub(crate) const ALLOWED: &[u8] = b"abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\xfd\xfe\xff,.?!\"\xa3$%&*()[]+-#></";

/// The window type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// 0xC: Building Types (gang 0xFF, no strip).
    Types,
    /// 0x17: Controlled Businesses (the player's gang, strip 8).
    Controlled,
}

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Not on the legend or its children (the list may have collapsed).
    Miss,
    /// Taken by the legend.
    Taken,
    /// The close box: the legend goes and its overlay flag with it.
    Closed,
}

/// The type-4 drop-down list (also the lieutenant list window's, organiser/mapwins.rs).
#[derive(Clone, Debug, Default)]
pub(crate) struct List {
    texts: Vec<String>,
    /// `+0x148` selected row, `+0x168` top row, `+0x164` rows shown, `+0x140` hover row.
    sel: usize,
    top: usize,
    shown: usize,
    hover: usize,
    /// `+0x150`: widest row + 4 (never shrinks).
    text_w: i32,
    /// `+0x5C` = `+0x130` (expanded) rather than `+0x12C` (one row).
    expanded: bool,
    /// The legend's list (vtable 0x77F1D8, a subclass of the drop-down): its update 0x4F2B80 sets `+0x5C` =
    /// `+0x130` every frame, so it is always open; a press on a row selects it (event 4) and nothing collapses; its
    /// draw 0x4F3010 adds the selected row's picture `+0x120` and shows the hover row only while the mouse is over
    /// the list (`+0xC`, style `+0x190`).
    always_open: bool,
    /// The mouse is over the list (`+0xC`, set by the window manager's hit test).
    over: bool,
    /// `DAT_0090087C`: the zone the held press is on; `+0x184..+0x18C` the thumb drag (mouse y, pos at its start).
    held: Option<u32>,
    drag: Option<(i32, i32)>,
    /// GU40 (an OpenGOC option, off by default): the rows and text width the player's resize of the window asks
    /// for ([`List::fit`]); None = the original's six rows and widest row.
    fitted: Option<(usize, i32)>,
}

/// The type-5 edit box.
#[derive(Clone, Debug, Default)]
struct Edit {
    /// `+0x124` (only the typed part; the original keeps it space-filled to 26).
    text: Vec<u8>,
    /// `+0x128`.
    caret: usize,
    /// `+0x110`.
    focus: bool,
    /// The time of the last key (ms; the caret shows at once and blinks every 500 ms).
    key_ms: u64,
}

/// The legend window.
pub struct Legend {
    pub variant: Variant,
    /// `+0x158`: the gang (0xFF = every type).
    pub gang: u8,
    /// `+0x164` All, `+0x165` Owned, `+0x166` Protected: 0 off, 1 on, 2 disabled.
    modes: [u8; 3],
    /// `+0x148`: the types sorted by name; `+0x154` their counts (by type index); `+0x150` / `+0x118` the rows.
    sorted: Vec<usize>,
    counts: Vec<i32>,
    rows: Vec<usize>,
    /// `+0x168` / `+0x16C`: the run total and owned − run when last counted.
    last_run: i32,
    last_diff: i32,
    /// Frame top-left, client size (strip included) and limits.
    pub geom: Geom,
    list: List,
    edit: Edit,
    /// `DAT_007C57EC`: the strip zone of the held press; `+0x94` the last hit-test zone.
    pressed: Option<u32>,
    /// GU40 (an OpenGOC option, off by default): the client size the player dragged the window's edges to; the list
    /// shows as many rows as fit. None = the original's size.
    user_size: Option<(i32, i32)>,
}

/// A type's name (economy record `+0x00`: the save's, else the text table's).
fn type_name(w: &World, i: usize) -> Vec<u8> {
    let e = &w.game.economy;
    let n = e.businesses.len();
    if i < n {
        e.businesses[i].name.clone().unwrap_or_else(|| w.tables.economics.businesses.get(i).map_or(Vec::new(), |b| latin1(&b.name)))
    } else {
        e.illegal.get(i - n).and_then(|b| b.name.clone()).unwrap_or_else(|| w.tables.illegal_economics.get(i - n).map_or(Vec::new(), |b| latin1(&b.name)))
    }
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

fn text_of(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// `_strcmpi`: bytes lowered (ASCII), compared unsigned.
fn strcmpi(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    let low = |c: u8| c.to_ascii_lowercase();
    a.iter().map(|&c| low(c)).cmp(b.iter().map(|&c| low(c)))
}

/// 0x543010's sort of the type indices `0..n`: for each place i, every later entry that compares below the
/// current one is swapped into place i (the current name follows the swapped one).
pub fn sort_types(names: &[Vec<u8>]) -> Vec<usize> {
    let n = names.len();
    let mut v: Vec<usize> = (0..n).collect();
    for i in 0..n.saturating_sub(1) {
        let mut cur = v[i];
        for j in i + 1..n {
            if strcmpi(&names[cur], &names[v[j]]) == std::cmp::Ordering::Greater {
                v.swap(i, j);
                cur = v[i];
            }
        }
    }
    v
}

/// 0x5FB7A0 on a typed character with the text before the caret (`prev` = the character before it, None at the
/// start): letters capital at the start or after a space, else small; None when not allowed.
pub fn edit_char(c: u8, prev: Option<u8>) -> Option<u8> {
    let upper = |c: u8| c.is_ascii_uppercase() || (0xC0..=0xD6).contains(&c) || (0xD8..=0xDE).contains(&c);
    let lower = |c: u8| c.is_ascii_lowercase() || (0xE0..=0xF6).contains(&c) || (0xF8 <= c && c != 0xFF);
    let c = if prev.is_none() || prev == Some(b' ') {
        if !upper(c) && lower(c) {
            c - 0x20
        } else {
            c
        }
    } else if upper(c) {
        c + 0x20
    } else {
        c
    };
    ALLOWED.contains(&c).then_some(c)
}

fn row_h(art: &Art) -> i32 {
    font_h(art) + 2
}

/// The font height (0x6A3260).
fn font_h(art: &Art) -> i32 {
    crate::msgbox::line_height(&art.font)
}

fn strip_size(art: &Art) -> (i32, i32) {
    art.icons.get(STRIP - 1).map_or((96, 24), |s| (i32::from(s.w), i32::from(s.h)))
}

impl List {
    /// The client width (+0x58: text + the scroll bar, which the style turns on for good).
    fn w(&self) -> i32 {
        self.col_w() + tagged::bar_size().0
    }

    fn h(&self, art: &Art) -> i32 {
        if self.expanded {
            self.shown as i32 * row_h(art)
        } else {
            row_h(art)
        }
    }

    /// 0x6FFBA0: the outer height expanded.
    fn outer_h_expanded(&self, art: &Art) -> i32 {
        self.shown as i32 * row_h(art) + 2 * BORDER
    }

    /// 0x6FFAA0 + vt `+0x98` (0x6FEE40) + 0x6FEFA0 per row + 0x6FF110(0): new rows, collapsed, row 0 selected.
    pub(crate) fn set_rows(&mut self, art: &Art, texts: Vec<String>) {
        for t in &texts {
            self.text_w = self.text_w.max(tagged::text_width(art, t) + 4);
        }
        self.texts = texts;
        self.shown = self.texts.len().min(self.max_shown());
        self.expanded = self.always_open;
        self.select(0);
    }

    /// The most rows shown: [`MAX_SHOWN`], or the rows of the player's resize (GU40).
    fn max_shown(&self) -> usize {
        self.fitted.map_or(MAX_SHOWN, |(rows, _)| rows.max(MAX_SHOWN))
    }

    /// GU40: show up to `rows` rows (never fewer than [`MAX_SHOWN`]) and a text column at least `text_w` wide; the
    /// top row stays inside the list.
    fn fit(&mut self, rows: usize, text_w: i32) {
        self.fitted = Some((rows, text_w));
        self.shown = self.texts.len().min(self.max_shown());
        self.top = self.top.min(self.max_top());
    }

    /// The text column's width: `+0x150` (the widest row + 4), or wider after the player's resize (GU40).
    fn col_w(&self) -> i32 {
        self.fitted.map_or(self.text_w, |(_, w)| self.text_w.max(w))
    }

    /// The legend's always-open list (vtable 0x77F1D8).
    pub(crate) fn open_list() -> List {
        List { always_open: true, expanded: true, ..List::default() }
    }

    /// 0x6FF110: the selection, the top row at most count − shown.
    pub(crate) fn select(&mut self, i: usize) {
        self.sel = i;
        self.top = i.min(self.texts.len().saturating_sub(self.shown));
    }

    /// The selected row (`+0x148`, 0x6FFB20).
    pub(crate) fn selected(&self) -> usize {
        self.sel
    }

    pub(crate) fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// The list's frame (x, y, w, h) at `at` as it is now (collapsed or expanded).
    pub(crate) fn rect(&self, art: &Art, at: (i32, i32)) -> (i32, i32, i32, i32) {
        (at.0, at.1, self.w() + 2 * BORDER, self.h(art) + 2 * BORDER)
    }

    /// The list's zone under (mx, my) for its frame at `at` (0x6FEAE0), None off it.
    pub(crate) fn hit(&self, art: &Art, at: (i32, i32), mx: i32, my: i32) -> Option<u32> {
        let r = self.rect(art, at);
        (mx >= r.0 && my >= r.1 && mx < r.0 + r.2 && my < r.1 + r.3).then(|| self.zone(art, mx - r.0 - BORDER, my - r.1 - BORDER))
    }

    /// The collapse of a press off the list (0x6FF460).
    pub(crate) fn collapse(&mut self) {
        if self.always_open {
            return;
        }
        self.expanded = false;
        self.top = self.sel.min(self.max_top());
    }

    /// 0x6FF460 on a new press over the list (`zone` 9 / 0x193..0x197) with its frame at `at`. Returns true when a
    /// row was chosen (event 4 to the owner).
    pub(crate) fn press_at(&mut self, art: &Art, at: (i32, i32), zone: u32, my: i32) -> bool {
        match zone {
            0x193 => self.top = self.top.saturating_sub(1),
            0x194 => self.top = (self.top + 1).min(self.max_top()),
            0x195 => self.top = self.top.saturating_sub(self.shown),
            0x196 => self.top = (self.top + self.shown).min(self.max_top()),
            0x197 => self.drag = Some((my, self.thumb(art).2)),
            _ => {}
        }
        self.held = Some(zone);
        if !matches!(zone, 9 | 0x193) || self.shown == 0 {
            return false;
        }
        // 0x4F2B80: a press on a row selects (mouse row + top, at most the last shown row), event 4; no collapse
        if self.always_open {
            if zone != 9 {
                return false;
            }
            let row = ((my - at.1 - BORDER) / row_h(art)).max(0) as usize + self.top;
            self.sel = row.min(self.top + self.shown - 1);
            return true;
        }
        if self.expanded {
            if zone == 0x193 {
                return false;
            }
            let row = (my - at.1 - BORDER) / row_h(art) + self.top as i32;
            let chosen = row >= 0 && (row as usize) < self.texts.len();
            if chosen {
                self.sel = row as usize;
            }
            self.expanded = false;
            chosen
        } else {
            self.expanded = true;
            self.top = self.sel.min(self.max_top());
            false
        }
    }

    /// The thumb drag while the left button is held at y `my` (0x6FF460, zone 0x197).
    pub(crate) fn held_at(&mut self, art: &Art, my: i32) {
        let Some((y0, p0)) = self.drag else { return };
        let (track, _, _) = self.thumb(art);
        let n = self.texts.len() as i32;
        let k = if n != 0 { (track << 8) / n } else { 0 };
        if k == 0 {
            return;
        }
        let top = (((p0 + my - y0) * 0x100) / k).clamp(0, self.max_top() as i32);
        self.top = top as usize;
    }

    /// The left button's release.
    pub(crate) fn release(&mut self) {
        self.held = None;
        self.drag = None;
    }

    /// The hover row of the expanded list (0x6FF460's end: only while the mouse is over it, kept otherwise).
    pub(crate) fn hover_at(&mut self, art: &Art, at: (i32, i32), mx: i32, my: i32) {
        let lr = self.rect(art, at);
        self.over = mx >= lr.0 && my >= lr.1 && mx < lr.0 + lr.2 && my < lr.1 + lr.3;
        if !self.expanded || !self.over {
            return;
        }
        let r = (my - lr.1 - BORDER) / row_h(art);
        self.hover = (r.max(0) as usize).min(self.shown.saturating_sub(1));
    }

    /// The draw 0x6FE6C0 with the frame at `at`: expanded the shown rows (the hover row in 0xFB) and the scroll bar,
    /// collapsed the selected row and the down arrow.
    pub(crate) fn draw_at(&self, f: &mut Frame, art: &Art, at: (i32, i32)) {
        let (x, y, w, h) = self.rect(art, at);
        let l = self;
        f.fill(x, y, w, h, art.rgb[FILL]);
        let (lx, ly) = (x + BORDER, y + BORDER);
        let rh = row_h(art);
        let ink = art.ink.get();
        let saved = f.clip;
        let (bw, ah) = tagged::bar_size();
        let arrows = tagged::arrows();
        // one row of a row picture (0x6FF290): its paper, then the text at x 2
        let draw_row = |f: &mut Frame, i: usize, at_y: i32, colour: usize, bg: usize| {
            f.fill(lx, at_y, l.col_w(), rh, art.rgb[bg]);
            if let Some(t) = l.texts.get(i) {
                art.ink.set(Some(art.rgb[colour]));
                for (ch, cx, _) in tagged::layout(art, t) {
                    if !matches!(ch, ' ' | '\t' | '\u{1}') {
                        f.text(art, lx + 2 + cx, at_y, &ch.to_string());
                    }
                }
            }
        };
        if l.expanded && (l.shown > 1 || l.always_open) {
            let ch = l.shown as i32 * rh;
            f.set_clip(lx, ly, lx + l.col_w(), ly + ch);
            // every row, then the hover row (the drop-down always; the legend's list while the mouse is over it,
            // 0x4F3010), then the legend's selected row
            for k in 0..l.shown {
                draw_row(f, l.top + k, ly + rh * k as i32, INK, ROW_BG);
            }
            // TODO(verify): 0x4F3010 also skips it while the global 0x7B3B7C is set (not decoded).
            if l.hover < l.shown && (!l.always_open || l.over) {
                draw_row(f, l.top + l.hover, ly + rh * l.hover as i32, HOVER_INK, HOVER_BG);
            }
            if l.always_open && l.sel >= l.top && l.sel < l.top + l.shown {
                draw_row(f, l.sel, ly + rh * (l.sel - l.top) as i32, SEL_INK, SEL_BG);
            }
            f.clip = saved;
            let bx = lx + l.col_w();
            let held = |z: u32| l.held == Some(z);
            if let Some(sp) = arrows.get(if held(0x193) { 2 } else { 0 }) {
                f.sprite(&art.rgb, sp, bx, ly);
            }
            if let Some(sp) = arrows.get(if held(0x194) { 3 } else { 1 }) {
                f.sprite(&art.rgb, sp, bx, ly + tagged::lower_arrow(art.print_ui, ch, rh, ah));
            }
            let (track, len, pos) = l.thumb(art);
            // TODO(verify): the original's legend list shows one lighter row across the scroll column just above
            // the lower arrow (13 px in the render-oracle frame); the track's exact end is not decoded.
            f.fill(bx, ly + ah, bw, track, art.rgb[FILL]);
            f.fill(bx + 1, ly + ah + pos, bw - 2, len, art.rgb[THUMB]);
        } else {
            // collapsed: the selected row (from the top row's surface) and the down arrow
            f.set_clip(lx, ly, lx + l.col_w(), ly + rh);
            if l.sel >= l.top && l.sel < l.top + l.shown.max(1) {
                draw_row(f, l.sel, ly, INK, ROW_BG);
            }
            f.clip = saved;
            if let Some(sp) = arrows.get(1) {
                f.sprite(&art.rgb, sp, lx + l.col_w(), ly);
            }
        }
        art.ink.set(ink);
    }

    fn max_top(&self) -> usize {
        self.texts.len().saturating_sub(self.shown)
    }

    /// The thumb (0x6FF460's step): (track, len, pos) for the expanded height.
    fn thumb(&self, art: &Art) -> (i32, i32, i32) {
        let ah = tagged::bar_size().1;
        let track = self.shown as i32 * row_h(art) - 2 * ah;
        let n = self.texts.len() as i32;
        let k = if n != 0 { (track << 8) / n } else { 0 };
        let len = k * self.shown as i32 >> 8;
        let mut pos = k * self.top as i32 >> 8;
        if self.top + self.shown == self.texts.len() {
            pos = track - len;
        }
        (track, len, pos)
    }

    /// 0x6FEAE0 on client coordinates (lx, ly) (border already taken off): 9 rows, the scroll bar 0x193..0x197.
    fn zone(&self, art: &Art, lx: i32, ly: i32) -> u32 {
        if lx < self.col_w() {
            return 9;
        }
        let ah = tagged::bar_size().1;
        let (_, len, pos) = self.thumb(art);
        if ly < ah {
            0x193
        } else if self.h(art) - ah < ly {
            0x194
        } else if ly < pos + ah {
            0x195
        } else if len + ah + pos < ly {
            0x196
        } else {
            0x197
        }
    }
}

impl Edit {
    /// The glyph offsets (+0x140): x of each character place.
    fn offsets(&self, art: &Art) -> Vec<i32> {
        let mut v = vec![0];
        let mut x = 0;
        for &c in &self.text {
            x += tagged::text_width(art, &(c as char).to_string());
            v.push(x);
        }
        v
    }

    /// A character into the box (0x5FAAF0's key loop). Returns whether the text changed (event 9).
    fn key(&mut self, c: u32, now: u64) -> bool {
        if !self.focus {
            return false;
        }
        self.key_ms = now;
        match c {
            0x0A | 0x0D => {
                self.focus = false;
                false
            }
            0x83 => {
                self.caret = self.caret.saturating_sub(1);
                false
            }
            0x84 => {
                if self.caret < self.text.len() && self.caret < EDIT_CAP {
                    self.caret += 1;
                }
                false
            }
            0x80 => {
                self.caret = 0;
                false
            }
            0x85 => {
                self.caret = self.text.len();
                false
            }
            // 0x5FB280: the character before the caret
            8 => {
                if self.caret > 0 {
                    self.caret -= 1;
                    self.text.remove(self.caret);
                }
                true
            }
            // 0x5FB400: the character at the caret
            0x89 => {
                if self.caret < self.text.len() {
                    self.text.remove(self.caret);
                }
                true
            }
            c if (0x20..0x100).contains(&c) => {
                let prev = self.caret.checked_sub(1).map(|i| self.text[i]);
                let Some(ch) = edit_char(c as u8, prev) else { return false };
                // 0x5FB110: nothing when full
                if self.text.len() < EDIT_CAP {
                    self.text.insert(self.caret, ch);
                    self.caret += 1;
                }
                true
            }
            _ => false,
        }
    }
}

impl Legend {
    /// `Window_open` + slot 2 0x543010 + 0x543580(gang).
    pub fn open(art: &Art, w: &World, variant: Variant, player: u8, screen: (i32, i32)) -> Legend {
        let n = w.game.economy.total as usize + 15;
        let names: Vec<Vec<u8>> = (0..n).map(|i| type_name(w, i)).collect();
        let gang = if variant == Variant::Controlled { player } else { 0xFF };
        let mut l = Legend {
            variant,
            gang,
            modes: [1, 0, 0],
            sorted: sort_types(&names),
            counts: vec![0; n],
            rows: Vec::new(),
            last_run: 0,
            last_diff: 0,
            geom: Geom::new(X, Y, OPEN.0, OPEN.1, screen),
            list: List::open_list(),
            edit: Edit::default(),
            pressed: None,
            user_size: None,
        };
        l.recount(art, w);
        l
    }

    fn names(&self, w: &World) -> Vec<Vec<u8>> {
        (0..self.counts.len()).map(|i| type_name(w, i)).collect()
    }

    /// 0x543630(0) + 0x544000 + the resize (0x738490 / 0x6FFBA0 / 0x738520).
    fn recount(&mut self, art: &Art, w: &World) {
        self.count(w);
        let names = self.names(w);
        let texts: Vec<String> = if self.rows.is_empty() {
            vec![NONE.to_string()]
        } else {
            self.rows.iter().map(|&i| format!("{}{}{}", text_of(&names[i]), "\u{1}".repeat(10), self.counts[i])).collect()
        };
        self.list.set_rows(art, texts);
        self.resize(art);
    }

    /// The client size: (max(list, edit) outer w + 3, list outer h expanded + 0x17) + the strip, the width rounded
    /// down to 4s (slot 9 of a sprite-framed window).
    fn resize(&mut self, art: &Art) {
        let lw = self.list.w() + 2 * BORDER;
        let ew = self.edit_w(art) + 2 * BORDER;
        let w = (lw.max(ew) + 3) & !3;
        let strip = if self.variant == Variant::Controlled { strip_size(art).1 } else { 0 };
        self.geom.w = w;
        self.geom.h = self.list.outer_h_expanded(art) + 0x17 + strip;
        if let Some((uw, uh)) = self.user_size {
            self.geom.w = self.geom.w.max(uw);
            self.geom.h = self.geom.h.max(uh);
        }
    }

    /// The client size of the original's layout with six rows (the smallest a resize may make the window).
    fn natural_size(&self, art: &Art) -> (i32, i32) {
        let strip = if self.variant == Variant::Controlled { strip_size(art).1 } else { 0 };
        let rows = self.list.texts.len().clamp(1, MAX_SHOWN) as i32;
        let lw = self.list.text_w + tagged::bar_size().0 + 2 * BORDER;
        let ew = self.edit_w(art) + 2 * BORDER;
        ((lw.max(ew) + 3) & !3, rows * row_h(art) + 2 * BORDER + 0x17 + strip)
    }

    /// Whether the player may resize the legend by its edges (GU40, an OpenGOC option, off by default).
    pub fn resizable() -> bool {
        crate::fixes::global().has("GU40")
    }

    /// A drag (or, with `resize`, a resize by the edges, GU40) put the window at `g`. A resize keeps at least the
    /// original's size (a left / top edge stops where that size is reached) and lets the list show as many rows
    /// and as wide a text column as the new client holds.
    pub fn set_geom(&mut self, art: &Art, g: Geom, resize: bool) {
        if !resize {
            self.geom = g;
            return;
        }
        let mut g = g;
        g.list_minimum((self.geom.x, self.geom.y), self.natural_size(art));
        self.geom = g;
        self.user_size = Some((g.w, g.h));
        let strip = if self.variant == Variant::Controlled { strip_size(art).1 } else { 0 };
        let rows = ((g.h - 0x17 - strip - 2 * BORDER) / row_h(art)).max(1) as usize;
        let text_w = g.w - 3 - 2 * BORDER - tagged::bar_size().0;
        self.list.fit(rows, text_w);
    }

    /// The edit box's client width: 0x6A31E0 of 26 places alternating ' ' and 'W'.
    fn edit_w(&self, art: &Art) -> i32 {
        let pattern: String = (0..EDIT_CAP).map(|i| if i % 2 == 0 { ' ' } else { 'W' }).collect();
        tagged::text_width(art, &pattern)
    }

    /// 0x543630(0): counts and rows.
    fn count(&mut self, w: &World) {
        let e = &w.game.economy;
        let total = e.businesses.len();
        let n = self.counts.len();
        self.counts = vec![0; n];
        let g = usize::from(self.gang);
        let short = |b: &[u8; 16], g: usize| i32::from(i16::from_le_bytes([b[2 * g], b[2 * g + 1]]));
        if self.gang == 0xFF {
            for (i, b) in e.businesses.iter().enumerate() {
                self.counts[i] = (b.i_58[3] as i32) >> 6;
            }
            // the tile scan: lots, and illegal businesses the local player does not know
            let local = w.values.g_505;
            // gangs 0..3: `+0x28` bit; a Fan gang 4..7: `sim::gang_bits` (run 82 ac)
            let known = |bi: usize, k: usize, bits: u8| local < 8 && sim::gang_bits::knows(w, bi, k, bits, usize::from(local));
            let known_xy = |x: i32, y: i32, bits: u8| {
                if local < 4 {
                    bits >> local & 1 != 0
                } else {
                    sim::gang_bits::knows_at(w, x, y, usize::from(local))
                }
            };
            let mut lots = 0;
            for (bi, b) in w.game.city.blocks.iter().enumerate() {
                for (k, t) in b.tiles.iter().enumerate() {
                    match (&t.body, t.kind) {
                        (_, 1) => lots += 1,
                        (TileBody::Kind2 { building, .. }, 2) if !known(bi, k, building.bits_28) => lots += 1,
                        _ => {}
                    }
                }
            }
            if let Some(c) = self.counts.get_mut(e.group_first[2] as usize) {
                *c = lots;
            }
            for gs in w.gangs.iter().take(w.gang_bytes()) {
                for p in &gs.tiles.tiles_1fc {
                    if let Some(t) = tile(w, i32::from(p[0]), i32::from(p[1])) {
                        if let TileBody::Kind2 { building, k2 } = &t.body {
                            if known_xy(i32::from(p[0]), i32::from(p[1]), building.bits_28) {
                                if let Some(c) = self.counts.get_mut(total + usize::from(k2.b_54)) {
                                    *c += 1;
                                }
                            }
                        }
                    }
                }
            }
            self.rows = self.sorted.clone();
        } else {
            let pair = |i: usize| -> (i32, i32) {
                if i < total {
                    (short(&e.businesses[i].b_78, g), short(&e.businesses[i].b_70, g))
                } else {
                    e.illegal.get(i - total).map_or((0, 0), |b| (short(&b.b_5e, g), short(&b.b_56, g)))
                }
            };
            for i in 0..n {
                let (owned, run) = pair(i);
                self.counts[i] = match self.modes {
                    [1, _, _] => owned,
                    [_, 1, _] => run,
                    [_, _, 1] => owned - run,
                    _ => 0,
                };
            }
            let modes = self.modes;
            self.rows = self
                .sorted
                .iter()
                .copied()
                .filter(|&i| {
                    let (owned, run) = pair(i);
                    match modes {
                        [1, _, _] => owned != 0 || run != 0,
                        [_, 1, _] => run != 0,
                        [_, _, 1] => owned - run > 0,
                        _ => false,
                    }
                })
                .collect();
        }
        let (run, owned) = totals(w, self.gang);
        self.last_run = run;
        self.last_diff = owned - run;
    }

    /// 0x5445F0: the type of the selected row (−1 with no rows).
    pub fn selected_type(&self) -> i32 {
        if self.rows.is_empty() {
            -1
        } else {
            self.rows.get(self.list.sel).map_or(-1, |&i| i as i32)
        }
    }

    /// Selects the row of type `t` (front end: `--biz-type`), if listed.
    pub fn select_type(&mut self, t: i32) {
        if let Some(i) = self.rows.iter().position(|&r| r as i32 == t) {
            self.list.select(i);
        }
    }

    /// 0x544620: 0 All, 1 Owned, 2 Protected (0 when none is on).
    pub fn mode(&self) -> u8 {
        if self.modes[0] == 1 {
            0
        } else if self.modes[1] == 1 {
            1
        } else if self.modes[2] == 1 {
            2
        } else {
            0
        }
    }

    /// The typed search 0x544350 on `text` (the edit box's).
    fn find_typed(&mut self, w: &World, text: &[u8]) {
        let mut t = text.to_vec();
        while t.len() > 1 && t.last() == Some(&b' ') {
            t.pop();
        }
        if t.is_empty() || self.rows.is_empty() {
            return;
        }
        let names = self.names(w);
        // strncmp over the typed length (the name's terminating 0 compares below any byte)
        let cmp = |i: usize| -> std::cmp::Ordering {
            let name = &names[self.rows[i]];
            for (j, &a) in t.iter().enumerate() {
                let b = name.get(j).copied().unwrap_or(0);
                if a != b {
                    return a.cmp(&b);
                }
            }
            std::cmp::Ordering::Equal
        };
        let (mut lo, mut hi) = (0i32, self.rows.len() as i32 - 1);
        let mut mid;
        loop {
            mid = ((hi - lo) >> 1) + lo;
            match cmp(mid as usize) {
                std::cmp::Ordering::Less => hi = mid - 1,
                std::cmp::Ordering::Greater => lo = mid + 1,
                std::cmp::Ordering::Equal => break,
            }
            if hi < lo {
                return;
            }
        }
        // back while the row before matches (the loop stops at row 1)
        let mut at = mid;
        loop {
            let prev = at - 1;
            if prev < 1 || cmp(prev as usize) != std::cmp::Ordering::Equal {
                break;
            }
            at = prev;
        }
        self.list.select(at as usize);
    }

    /// Slot 3 0x544700's count checks (variant 0x17), each frame.
    pub fn update(&mut self, art: &Art, w: &World) {
        if self.variant != Variant::Controlled {
            return;
        }
        let (run, owned) = totals(w, self.gang);
        let diff = owned - run;
        if run == 0 {
            if self.modes[1] == 1 {
                self.modes[0] = 1;
                self.recount(art, w);
            }
            self.modes[1] = 2;
        } else if self.modes[1] == 2 {
            self.modes[1] = 0;
        }
        if self.modes[1] == 1 && self.last_run != run {
            self.recount(art, w);
        }
        if owned == run {
            if self.modes[2] == 1 {
                self.modes[0] = 1;
                self.recount(art, w);
            }
            self.modes[2] = 2;
        } else if self.modes[2] == 2 {
            self.modes[2] = 0;
        }
        if self.modes[2] == 1 && self.last_diff != diff {
            self.recount_keep(art, w);
        }
        if self.modes[0] == 1 && (self.last_run != run || self.last_diff != diff) {
            self.recount_keep(art, w);
        }
    }

    /// A recount that keeps the selected type by name (0x544350 on its record's name).
    fn recount_keep(&mut self, art: &Art, w: &World) {
        let name = self.rows.get(self.list.sel).map(|&i| type_name(w, i));
        self.recount(art, w);
        if let Some(n) = name {
            self.find_typed(w, &n);
        }
    }

    /// A press on mode button 100 / 0x65 / 0x66 (0x544700: only from 0).
    fn press_mode(&mut self, art: &Art, w: &World, k: usize) {
        if self.modes[k] != 0 {
            return;
        }
        for (j, m) in self.modes.iter_mut().enumerate() {
            if j == k {
                *m = 1;
            } else if j == 0 {
                *m = 0;
            } else if *m == 1 {
                *m = 0;
            }
        }
        self.recount(art, w);
    }

    /// The client origin below the strip (0x738560).
    fn client(&self, art: &Art) -> (i32, i32) {
        let b = Borders::of(art);
        let strip = if self.variant == Variant::Controlled { strip_size(art).1 } else { 0 };
        (self.geom.x + b.left, self.geom.y + b.title + strip)
    }

    /// The edit box's frame (x, y, w, h).
    fn edit_rect(&self, art: &Art) -> (i32, i32, i32, i32) {
        let (cx, cy) = self.client(art);
        (cx, cy, self.edit_w(art) + 2 * BORDER, font_h(art) + 2 * BORDER)
    }

    /// The list's frame (x, y, w, h) as it is now (collapsed or expanded).
    fn list_rect(&self, art: &Art) -> (i32, i32, i32, i32) {
        let (cx, cy) = self.client(art);
        (cx, cy + 0x14, self.list.w() + 2 * BORDER, self.list.h(art) + 2 * BORDER)
    }

    /// The legend's own zone at (mx, my) (0x544570), None off it.
    fn own_zone(&self, art: &Art, mx: i32, my: i32) -> Option<u32> {
        let g = &self.geom;
        let r = (g.x, g.y, g.w, g.h);
        let z = if self.variant == Variant::Controlled {
            windrag::hit_test_strip(r, Borders::of(art), STYLE, strip_size(art), mx, my)
        } else {
            windrag::hit_test(r, Borders::of(art), STYLE, mx, my)
        };
        match z {
            0 => None,
            0x65 if self.modes[1] == 2 => Some(0xB),
            0x66 if self.modes[2] == 2 => Some(0xB),
            z => Some(z),
        }
    }

    /// The zone under (mx, my): the list's (+0x1000), the edit box's 9 (+0x2000) or the legend's; None off all.
    pub fn zone(&self, art: &Art, mx: i32, my: i32) -> Option<u32> {
        let inside = |r: (i32, i32, i32, i32)| mx >= r.0 && my >= r.1 && mx < r.0 + r.2 && my < r.1 + r.3;
        let lr = self.list_rect(art);
        if inside(lr) {
            return Some(0x1000 + self.list.zone(art, mx - lr.0 - BORDER, my - lr.1 - BORDER));
        }
        if inside(self.edit_rect(art)) {
            return Some(0x2000 + 9);
        }
        self.own_zone(art, mx, my)
    }

    /// The help id of a zone of [`Legend::zone`] (0x544650, the list 0x6FF430, the edit box 0x5FAA30).
    pub fn help(zone: u32) -> i32 {
        match zone {
            0x1009 | 0x1193 => 0x1F8,
            0x2009 => 0x1F7,
            100 => 0x1FC,
            0x65 => 0x1FD,
            0x66 => 0x1FE,
            0xB => 0x20B,
            _ => 0,
        }
    }

    /// The tooltip 0x544570 requests at (mx, my): strip zones 100..0x66 → zone − 0x13 at the strip place.
    pub fn tooltip(&self, art: &Art, mx: i32, my: i32) -> Option<(u16, (i32, i32))> {
        let z = self.own_zone(art, mx, my)?;
        (100..0x67).contains(&z).then(|| ((z - 0x13) as u16, windrag::strip_tip_pos(self.geom.x, self.geom.y, Borders::of(art), strip_size(art).1, z)))
    }

    /// A left press at (mx, my). The list collapses on a press anywhere off it (0x6FF460).
    pub fn press(&mut self, art: &Art, w: &World, mx: i32, my: i32, now: u64) -> Press {
        let z = self.zone(art, mx, my);
        if !matches!(z, Some(0x1000..=0x1FFF)) && self.list.expanded {
            self.collapse();
        }
        match z {
            None => Press::Miss,
            Some(z @ 0x1000..=0x1FFF) => {
                self.list_press(art, z - 0x1000, my);
                Press::Taken
            }
            Some(0x2009) => {
                self.edit_press(art, mx, now);
                Press::Taken
            }
            Some(400) => Press::Closed,
            // the title bar: the window drag (main.rs)
            Some(0x192) => Press::Miss,
            Some(z @ 100..=0x66) => {
                self.pressed = Some(z);
                self.press_mode(art, w, (z - 100) as usize);
                Press::Taken
            }
            Some(_) => Press::Taken,
        }
    }

    fn collapse(&mut self) {
        self.list.collapse();
    }

    /// The list's frame top-left (0x14 below the edit box).
    fn list_at(&self, art: &Art) -> (i32, i32) {
        let (cx, cy) = self.client(art);
        (cx, cy + 0x14)
    }

    /// 0x6FF460 on a new press over the list (`zone` 9 / 0x193..0x197).
    fn list_press(&mut self, art: &Art, zone: u32, my: i32) {
        let at = self.list_at(art);
        self.list.press_at(art, at, zone, my);
    }

    /// The thumb drag while the left button is held at (mx, my) (0x6FF460, zone 0x197).
    pub fn held(&mut self, art: &Art, _mx: i32, my: i32) {
        self.list.held_at(art, my);
    }

    /// The left button's release.
    pub fn release(&mut self) {
        self.list.release();
        self.pressed = None;
    }

    /// The hover row of the expanded list (0x6FF460's end: only while the mouse is over it, kept otherwise).
    pub fn hover(&mut self, art: &Art, mx: i32, my: i32) {
        let at = self.list_at(art);
        self.list.hover_at(art, at, mx, my);
    }

    /// 0x5FAAF0's press on the box: focus, caret at the clicked place.
    fn edit_press(&mut self, art: &Art, mx: i32, now: u64) {
        let (ex, _, _, _) = self.edit_rect(art);
        let x = mx - ex - BORDER;
        let e = &mut self.edit;
        e.focus = true;
        e.key_ms = now;
        let off = e.offsets(art);
        let mut i = 0;
        if off[0] < x {
            loop {
                if EDIT_CAP <= i {
                    break;
                }
                i += 1;
                if off.get(i).map_or(i32::MAX, |&v| v) >= x {
                    break;
                }
            }
        }
        e.caret = if i == EDIT_CAP { e.text.len().min(EDIT_CAP) } else { i.min(e.text.len()) };
    }

    /// A one-line state for the headless runs.
    pub fn summary(&self, w: &World) -> String {
        let t = self.selected_type();
        let name = if t >= 0 { text_of(&type_name(w, t as usize)) } else { String::new() };
        format!(
            "legend {:?} gang {}: frame {},{} client {}x{}, {} rows, list {} (top {}, shown {}, sel {}), selected type {t} {name:?}, mode {}, modes {:?}, edit {:?}{}",
            self.variant,
            self.gang,
            self.geom.x,
            self.geom.y,
            self.geom.w,
            self.geom.h,
            self.rows.len(),
            if self.list.expanded { "expanded" } else { "collapsed" },
            self.list.top,
            self.list.shown,
            self.list.sel,
            self.mode(),
            self.modes,
            text_of(&self.edit.text),
            if self.edit.focus { " (focus)" } else { "" }
        )
    }

    /// Whether the edit box takes the keys.
    pub fn has_focus(&self) -> bool {
        self.edit.focus
    }

    /// A key (`Input_read_char` code: characters, 8, 13, 0x80..0x89) for the edit box; a change runs the typed
    /// search (event 9).
    pub fn key(&mut self, w: &World, c: u32, now: u64) {
        if self.edit.key(c, now) {
            let t = self.edit.text.clone();
            self.find_typed(w, &t);
        }
    }

    /// The window and its children (0x543440, then the edit box 0x5FA7B0 and the list 0x6FE6C0).
    pub fn draw(&self, f: &mut Frame, art: &Art, now: u64) {
        let g = &self.geom;
        let saved = f.clip;
        if art.sprites.len() > 0x12 {
            winframe::draw(f, &art.rgb, &art.sprites, g.x, g.y, g.w, g.h, STYLE);
        }
        let (cx, cy) = self.client(art);
        let strip = if self.variant == Variant::Controlled { strip_size(art).1 } else { 0 };
        f.fill(cx, cy, g.w, g.h - strip, art.rgb[CLIENT_FILL]);
        if self.variant == Variant::Controlled {
            winframe::draw_strip(f, &art.rgb, &art.icons, STRIP, g.x, g.y, g.w, self.pressed);
            f.clip = (saved.0, saved.1, saved.2.min(g.x + winframe::LEFT + g.w), saved.3);
            let lit = match self.modes {
                [1, _, _] => Some(100),
                [_, 1, _] => Some(0x65),
                [_, _, 1] => Some(0x66),
                _ => None,
            };
            let off = [(self.modes[1] == 2).then_some(0x68), (self.modes[2] == 2).then_some(0x69)];
            for p in lit.into_iter().chain(off.into_iter().flatten()) {
                if let Some((fr, slot)) = winframe::strip_button(STRIP, p) {
                    if let Some(sp) = art.icons.get(fr) {
                        f.sprite(&art.rgb, sp, g.x + winframe::LEFT + 24 * slot, g.y + winframe::TOP);
                    }
                }
            }
            f.clip = saved;
        }
        self.draw_edit(f, art, now);
        self.draw_list(f, art);
        f.clip = saved;
    }

    fn draw_edit(&self, f: &mut Frame, art: &Art, now: u64) {
        let (x, y, w, h) = self.edit_rect(art);
        f.fill(x, y, w, h, art.rgb[FILL]);
        let (tx, ty) = (x + BORDER, y + BORDER);
        let fh = font_h(art);
        f.fill(tx, ty, w - 2 * BORDER, fh, art.rgb[EDIT_BG]);
        let ink = art.ink.replace(Some(art.rgb[INK]));
        let saved = f.clip;
        f.set_clip(tx, ty, tx + w - 2 * BORDER, ty + fh);
        let t = text_of(&self.edit.text);
        for (ch, cx, _) in tagged::layout(art, &t) {
            if ch != ' ' {
                f.text(art, tx + cx, ty, &ch.to_string());
            }
        }
        // the caret (0x5FA7B0): shown 500 ms of every 1000 from the last key
        if self.edit.focus && now.saturating_sub(self.edit.key_ms) / 500 % 2 == 0 {
            let off = self.edit.offsets(art);
            let cx = if self.edit.caret == 0 { tx } else { tx + off[self.edit.caret] - 2 };
            f.fill(cx, ty, 2, fh, art.rgb[INK]);
        }
        f.clip = saved;
        art.ink.set(ink);
    }

    fn draw_list(&self, f: &mut Frame, art: &Art) {
        self.list.draw_at(f, art, self.list_at(art));
    }
}

/// Game `+0xA1C + 4g` (run) and `+0xA0C + 4g` (owned) of gang g (0 for 0xFF).
fn totals(w: &World, g: u8) -> (i32, i32) {
    // gangs 4..7 of a game of more gangs (run 82 z; 0 past them)
    if usize::from(g) >= sim::gang_slots::MAX_GANGS {
        return (0, 0);
    }
    let e = &w.game.economy;
    let at = |b: &[u8; 32]| {
        let i = usize::from(g) * 4;
        i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    };
    (at(&e.e_84), at(&e.e_74))
}

/// The saved tile at map tile (x, y).
fn tile(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    c.blocks.get(((y / 5) * bw + x / 5) as usize)?.tiles.get(((y % 5) * 5 + x % 5) as usize)
}

/// The variant the overlay flags open (0x4EBF00 / 0x754960: Controlled Businesses and Building Types shut each
/// other out), None for the others.
pub fn variant_of(o: crate::plan::Overlays) -> Option<Variant> {
    if o.has(crate::plan::Overlay::ControlledBusinesses) {
        Some(Variant::Controlled)
    } else if o.has(crate::plan::Overlay::BuildingTypes) {
        Some(Variant::Types)
    } else {
        None
    }
}

/// Keeps the legend in step with the overlay (opened / closed with it) and hands its selection to the overlays.
pub fn sync(legend: &mut Option<Legend>, art: &Art, s: &Session, overlay: crate::plan::Overlays, shown: bool, screen: (i32, i32), pick: &mut Option<i32>) {
    let want = variant_of(overlay).filter(|_| shown);
    if legend.as_ref().map(|l| l.variant) != want {
        *legend = want.map(|v| Legend::open(art, &s.world, v, s.player() as u8, screen));
        if let (Some(l), Some(t)) = (legend.as_mut(), pick.take()) {
            l.select_type(t);
        }
    }
    if let Some(l) = legend {
        l.update(art, &s.world);
        crate::overlays::set_filter(l.selected_type());
        crate::overlays::set_mode(l.mode());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_and_chars() {
        let names: Vec<Vec<u8>> = ["Bar", "apple", "Cafe", "bakery"].iter().map(|s| s.as_bytes().to_vec()).collect();
        let v = sort_types(&names);
        assert_eq!(v.iter().map(|&i| std::str::from_utf8(&names[i]).unwrap()).collect::<Vec<_>>(), ["apple", "bakery", "Bar", "Cafe"]);
        assert_eq!(edit_char(b'b', None), Some(b'B'));
        assert_eq!(edit_char(b'B', Some(b'a')), Some(b'b'));
        assert_eq!(edit_char(b'x', Some(b' ')), Some(b'X'));
        assert_eq!(edit_char(b'@', None), None);
        assert_eq!(edit_char(b'3', Some(b'a')), Some(b'3'));
    }

    /// Week 25.011: the Controlled Businesses legend lists the types the player's gang has a count for (the tally
    /// shorts, mode by mode), the Building Types one every type; the list expands / selects / collapses, the edit
    /// box's typed search selects by prefix, the strip switches the mode.
    #[test]
    fn legend_on_week_25() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        tagged::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let w = &s.world;
        let p = s.player() as u8;
        let e = &w.game.economy;
        let total = e.businesses.len();
        let short = |b: &[u8; 16]| i16::from_le_bytes([b[2 * usize::from(p)], b[2 * usize::from(p) + 1]]);
        let mut l = Legend::open(&art, w, Variant::Controlled, p, (800, 600));
        let listed = |l: &Legend| l.rows.iter().copied().collect::<std::collections::BTreeSet<usize>>();
        let want: std::collections::BTreeSet<usize> = (0..total).filter(|&i| short(&e.businesses[i].b_70) != 0 || short(&e.businesses[i].b_78) != 0).chain((0..15).filter(|&i| short(&e.illegal[i].b_56) != 0 || short(&e.illegal[i].b_5e) != 0).map(|i| i + total)).collect();
        assert_eq!(listed(&l), want);
        assert_eq!((l.mode(), l.selected_type()), (0, l.rows[0] as i32));
        assert!(l.rows.iter().all(|&i| i >= total || l.counts[i] == i32::from(short(&e.businesses[i].b_78))));
        // Owned (0x65): the run shorts
        let (sx, sy) = (l.geom.x + winframe::LEFT + 24 + 5, l.geom.y + winframe::TOP + 5);
        assert_eq!(l.press(&art, w, sx, sy, 0), Press::Taken);
        assert_eq!(l.mode(), 1);
        assert!(l.rows.iter().all(|&i| i >= total || l.counts[i] == i32::from(short(&e.businesses[i].b_70))));
        // the list is always open (0x4F2B80): a press on the third shown row selects it and the list stays open
        let (lx, ly, _, _) = l.list_rect(&art);
        assert!(l.list.expanded);
        let rh = row_h(&art);
        assert_eq!(l.press(&art, w, lx + 10, ly + BORDER + 2 * rh + 1, 0), Press::Taken);
        assert!(l.list.expanded);
        assert_eq!(l.list.sel, 2.min(l.rows.len() - 1));
        // Building Types: every type, sorted; typed "art g" selects "Art Gallery"
        let mut t = Legend::open(&art, w, Variant::Types, p, (800, 600));
        assert_eq!(t.rows.len(), total + 15);
        let (ex, ey, _, _) = t.edit_rect(&art);
        assert_eq!(t.press(&art, w, ex + 5, ey + 5, 0), Press::Taken);
        assert!(t.has_focus());
        for c in "art g".bytes() {
            t.key(w, u32::from(c), 0);
        }
        // the selected type's own name from the economics table (read at run time)
        let i = t.selected_type() as usize;
        let want = w.tables.economics.businesses.get(i).map_or(Vec::new(), |b| latin1(&b.name));
        assert_eq!(type_name(w, i), want);
        assert_eq!(text_of(&t.edit.text), "Art G");
        // the close box
        assert_eq!(t.press(&art, w, t.geom.x + winframe::LEFT + 5, t.geom.y + 8, 0), Press::Closed);
    }

    /// Feedback 2026-12-22: the map legend's list (vtable 0x77F1D8) is always open with six rows, rows text 0x88 on
    /// 0xFB, the selected row 0xFF on 0xE5; a press selects without collapsing. The lieutenant list's drop-down
    /// (vtable 0x781CA0) still collapses, its rows also on 0xFB. Needs an install (OPENGOC_GAME_DIR), else skips.
    #[test]
    fn legend_list_is_always_open() {
        let Some((g, art)) = formats::GameDir::locate(&[]).ok().and_then(|g| Art::load(&g).ok().map(|a| (g, a))) else {
            eprintln!("skip: no game install");
            return;
        };
        tagged::init(&g);
        let rows: Vec<String> = (0..10).map(|i| format!("Row {i}\u{1}{i}")).collect();
        let mut l = List::open_list();
        l.set_rows(&art, rows.clone());
        assert!(l.is_expanded() && l.shown == MAX_SHOWN);
        let at = (10, 10);
        let rh = row_h(&art);
        // a press on the third row selects it; the list stays open; collapse() does nothing
        assert!(l.press_at(&art, at, 9, at.1 + BORDER + 2 * rh + 1));
        assert_eq!(l.selected(), 2);
        l.collapse();
        assert!(l.is_expanded());
        let mut f = Frame::new(300, 200);
        l.draw_at(&mut f, &art, at);
        let px = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
        let (lx, ly) = (at.0 + BORDER, at.1 + BORDER);
        assert_eq!(px(lx + l.text_w - 1, ly + rh / 2), art.rgb[ROW_BG], "row 0 paper");
        assert_eq!(px(lx + l.text_w - 1, ly + 2 * rh + rh / 2), art.rgb[SEL_BG], "selected row paper");
        assert_eq!(px(at.0 + 1, at.1 + 1), art.rgb[FILL], "the list's frame");
        // the drop-down: collapsed after a choice, its row on the same paper
        let mut d = List::default();
        d.set_rows(&art, rows);
        assert!(!d.is_expanded());
        assert!(!d.press_at(&art, at, 9, at.1 + 5));
        assert!(d.is_expanded());
        assert!(d.press_at(&art, at, 9, at.1 + BORDER + rh + 1));
        assert!(!d.is_expanded() && d.selected() == 1);
        let mut f = Frame::new(300, 200);
        d.draw_at(&mut f, &art, at);
        assert_eq!(f.px[((ly + rh / 2) * f.w + lx + d.text_w - 1) as usize], art.rgb[ROW_BG]);
    }

    /// GU40 (owner play-test 2026-12-23, an OpenGOC option, off by default): dragging the Building Types legend's
    /// bottom-right corner makes the window bigger and the list shows more rows and a wider text column; it never
    /// gets smaller than the original's six-row layout; a recount keeps the player's size. Needs an install
    /// (OPENGOC_GAME_DIR), else skips.
    #[test]
    fn gu40_a_resized_legend_shows_more_rows() {
        let gu40 = fix_registry::find("GU40").expect("GU40 registered");
        assert!(!gu40.on_by_default(), "GU40 is off by default");
        let Some((g, art)) = formats::GameDir::locate(&[]).ok().and_then(|g| Art::load(&g).ok().map(|a| (g, a))) else {
            eprintln!("skip: no game install");
            return;
        };
        tagged::init(&g);
        let Ok(s) = crate::session::Session::new_game(&g, "Scene1.dat") else {
            eprintln!("skip: no Scene1.dat");
            return;
        };
        let w = &s.world;
        let screen = (800, 600);
        let mut l = Legend::open(&art, w, Variant::Types, s.player() as u8, screen);
        assert!(l.rows.len() > MAX_SHOWN + 10, "a long list");
        let start = l.geom;
        assert_eq!(l.list.shown, MAX_SHOWN);
        // the bottom-right corner (zone 4), dragged 40 px right and 5 rows down
        let b = Borders::of(&art);
        let (cx, cy) = (start.x + b.left + b.right + start.w - 1, start.y + b.title + b.edge + start.h - 1);
        let z = l.zone(&art, cx, cy).unwrap();
        assert_eq!(z, 4, "bottom-right resize zone");
        assert!(windrag::Drag::begin(z, true, false, cx, cy).is_none(), "fixed by default");
        let mut d = windrag::Drag::begin(z, true, true, cx, cy).expect("a resize");
        let rh = row_h(&art);
        let mut gm = l.geom;
        d.track_list(gm, (0, 0, screen.0, screen.1));
        d.step(&mut gm, b, screen, cx + 40, cy + 5 * rh);
        l.set_geom(&art, gm, true);
        assert_eq!(l.list.shown, MAX_SHOWN + 5, "five more rows");
        assert!(l.geom.w == start.w + 40 && l.geom.h == start.h + 5 * rh, "{:?} from {start:?}", l.geom);
        assert!(l.list.col_w() > l.list.text_w, "a wider text column");
        let (lx, ly, lw, lh) = l.list_rect(&art);
        let (cx0, cy0) = l.client(&art);
        assert!(lx + lw <= cx0 + l.geom.w && ly + lh <= cy0 + l.geom.h, "the list fits the client");
        // the bottom row now takes a press
        assert_eq!(l.press(&art, w, lx + 10, ly + BORDER + (MAX_SHOWN as i32 + 4) * rh + 1, 0), Press::Taken);
        assert_eq!(l.list.sel, MAX_SHOWN + 4);
        // a recount (the overlay's update, a mode change) keeps the size
        l.recount(&art, w);
        assert_eq!((l.list.shown, l.geom.h), (MAX_SHOWN + 5, start.h + 5 * rh));
        // smaller than the original: held at the original's size
        let mut small = l.geom;
        small.x += small.w - 0x60;
        small.y += small.h - 0x60;
        small.w = 0x60;
        small.h = 0x60;
        let corner = (l.geom.x + l.geom.w, l.geom.y + l.geom.h);
        l.set_geom(&art, small, true);
        assert_eq!((l.geom.x + l.geom.w, l.geom.y + l.geom.h), corner);
        assert_eq!((l.geom.w, l.geom.h, l.list.shown), (start.w, start.h, MAX_SHOWN));
        // a plain drag only moves it
        let mut moved = l.geom;
        moved.x += 8;
        l.set_geom(&art, moved, false);
        assert_eq!((l.geom.x, l.geom.w, l.list.shown), (moved.x, start.w, MAX_SHOWN));
    }
}
