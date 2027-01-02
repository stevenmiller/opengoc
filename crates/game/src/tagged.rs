// SPDX-License-Identifier: GPL-3.0-or-later
//! The Tagged Characters window (window type 8, ctor 0x68C320, vtable 0x780F68; its list is a type-9 child, ctor
//! 0x4F2AB0 on the type-4 list 0x6FE360), opened and closed by the street view's toolbar button 0x6A (only while
//! the player's gang has a lieutenant, gang `+0x108`), run 26 piece K (Ghidra copy 17).
//!
//! - **Open** (`StreetView_update` zone 0x6A → `Window_open(400, 0x46, 0x60, 0x60)`, init 0x68DD00): frame at
//!   (400, 70), style 2 (`+0x44`), sprite frame; `graphics\TagButtons.spr`; the list child at the client origin;
//!   mode `+0x11C` = 1 (Gang Members, list 0x68C450). The client is resized to (list w + 3, list h + button h + 4)
//!   (0x738490 / 0x6FFBA0 / 0x738520) after every rebuild; the buttons (0x68E010) sit at
//!   ((w / 2 − bw) / 2, h − bh − 2) and that + w / 2.
//! - **Draw** 0x68DF50: frame, client filled with 0xF0 (0x5D06B0), button 0 (zone 0x198, the gang-member list, tooltip
//!   0x222) frame 0 when mode 1 else 1, button 1 (0x199, "Orders", 0x223) frame 2 when mode 0 else 3.
//! - **Lists** (the people of the player's gang; "on the map" is the order / route pointer `+0x54`, whose `+4` word
//!   is kept per row in `+0x144`; people without one go to the waiting list `+0x150`):
//!   - Gang Members (0x68C450): accountant `+0x488` `"%s %s"` + 10 × `\x01` + state glyph + 0x15; lawyer `+0x48C`
//!     the same with 0x16; every alive lieutenant (`+0xFC`) `"%s %s\x01…" ' ' weapon marker`, then (only when he
//!     has an order) his `+0x114` hoods `"\t%s %s\x01…" state weapon marker`; then his gangsters `+0x1C0` (alive
//!     or not) the same `"\t…"` row, each followed (when he has an order) by his `+0x114` hoods.
//!   - Orders (0x68D330): accountant / lawyer / alive lieutenants with an order: the name row, then
//!     `Person_order_text` 0x68E120(0x3D) as a second row of the same person; every gangster `+0x1C0` with an order:
//!     only the order row.
//!   - Glyphs: state = 0x14 when `+0x24 & 0x38000000` = 0x10000000, else ' '; weapon = 0x68EA80; marker = 0x8D when
//!     `+0x84 & 0x40` and not `& 0x80`, else ' '. the no-current-orders line when nothing is listed (0x6FEBD0).
//! - **Update** 0x68EB00: game `+0x16E8` (week over) closes it; a listed person dead (`+0x24 & 0x38000000` =
//!   0x18000000), without an order or with another order word than at the build, or a waiting person alive with an
//!   order → the list is rebuilt (same mode) and the window resized; zone 0x198 in mode 0 → mode 1, zone 0x199 in
//!   mode 1 → mode 0 (`Sound_click`), zone 400 → closed.
//! - **Row click** (slot +0x04, 0x68E7C0, event 4 from the list): `Popups_add_person` of the row's person.
//! - **List** (0x6FFAA0 style: text 0x88, plain frame border 2 colour 0xA8, at most 6 rows shown, row height =
//!   font height + 2 (0x4F3280), width = widest row + 4 (0x6FEFA0)); text layout of 0x6A31E0: ' ' = 4 pixels,
//!   `\t` → next (x | 15) (16 when already there), each `\x01` moves to the next multiple of 16 (column stop),
//!   other glyphs their width.
//!
//! - **List window** (type 9, run 29 piece C, Ghidra copy 17): the init 0x68DD00 opens it at the parent's client
//!   origin (0x738560) with size 0 (sized by the rows); plain frame `+0x48` = 2 filled with `+0x4C` = 0xA8, so its
//!   client is 2 pixels in. Rows are text surfaces blitted from the client's top-left (0x6FF290: each row's text at
//!   (2, row · row height) in 0x88, a copy in `+0x128` = 0xFB for the hover row); the text area is widest + 4 wide
//!   (`+0x150`), the client (`+0x58`) adds the scroll bar `+0x154` when `+0x15C` is set — and the style sets it
//!   (word 4 = 1) and nothing clears it for this list, so the **scroll bar is always there**. Draw 0x4F3010: rows,
//!   the hover row (`+0x140`, when style word 8 `+0x190` is set, the mouse is over the list and the row is shown),
//!   the selected row only with a third surface (`+0x138` ≠ `+0x13C`: not here), then the bar at x = `+0x150`:
//!   `Graphics\Arrows.spr` (loaded by 0x6FE510; bar width = frame 0 width, arrow height `+0x158` = frame 1 height)
//!   frame 0 at the top (2 while pressed), frame 1 at client h − row height (3 while pressed), the track (x, arrow h,
//!   bar w, h − 2 · arrow h) in 0xA8 and the thumb (x + 1, arrow h + pos, bar w − 2, len) in `+0x17C` = 0x66; len =
//!   shown · k >> 8, pos = top · k >> 8 with k = (track << 8) / count, pos = track − len at the end (0x6FFB30).
//!   Hit test 0x6FEAE0: x < `+0x150` → rows (zone 9), else up arrow 0x193 (y < arrow h), down arrow 0x194
//!   (y > h − arrow h), above the thumb 0x195, below it 0x196, the thumb 0x197; update 0x4F2B80 acts once per press:
//!   top − 1 / + 1 / − shown / + shown (clamped to 0..count − shown); dragging the thumb moves top by the mouse.
//!   The hover row (0x4F2B80) is (mouse y − list y − border) / row height clamped to the shown rows.
//! - **Title**: none. Window_draw_frame draws `+0xEC` only when the title setter 0x7389C0 ran, and none of its
//!   callers (the street view's, diplomacy's, building windows') touches window types 8 / 9.
//!
//! - **Press state** (run 29 piece F, `BarState`): the arrows are drawn pressed (frames 2 / 3) while the button is
//!   down with the mouse over them; a zone acts once when the held mouse enters it; the thumb drags from the
//!   press's reference (0x4F2B80 `+0x184..+0x18C`).
//!
//! - **Drag** (run 32 piece D): the ctor sets `+0x2C` = 1 (draggable, not resizable); the hit test 0x68E860 is
//!   `Window_hit_test` 0x735820 with the buttons on its client, so the title bar (0x192) drags the window (slot 13
//!   0x68E980, windrag.rs; the list child moves with it), limits of the 0x60 x 0x60 open; [`Tagged::at`].
//!
//! The glyph advance is the pen walk of 0x6A31E0 / 0x6A29A0 (gfx.rs `ctext_run`: per-glyph width + font `+0x24`).


use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::street_balloons::{names, weapon, weapon_glyph};
use formats::spr::Sprite;
use sim::person::PlaceMap;
use sim::world::{ObjId, World};

/// `Window_open(400, 0x46, …)`: the frame's top-left.
pub const X: i32 = 400;
pub const Y: i32 = 0x46;
/// Frame style `+0x44`.
const STYLE: i32 = 2;
/// Rows shown at most (style word 5 → `+0x164` / `+0x180`).
pub const VISIBLE: usize = 6;
/// Text colour (`+0x134`), the list's fill (`+0x4C`) and border (`+0x48`), the client fill of 0x68DF50.
const INK: usize = 0x88;
const LIST_FILL: usize = 0xA8;
const LIST_BORDER: i32 = 2;
const CLIENT_FILL: usize = 0xF0;
/// The thumb's colour (style word 7 → `+0x17C`).
const THUMB: usize = 0x66;
/// The hover row's text colour (style word 3 → `+0x128`).
const HOVER_INK: usize = 0xFB;

static BUTTONS: std::sync::OnceLock<Vec<Sprite>> = std::sync::OnceLock::new();
static ARROWS: std::sync::OnceLock<Vec<Sprite>> = std::sync::OnceLock::new();

/// Loads `graphics\TagButtons.spr` (0x68DD00 loads it per window; here once) and the list's `Graphics\Arrows.spr`
/// (0x6FE510, shared by every list).
pub fn init(g: &formats::GameDir) {
    let load = |n: &str| g.read_cat(formats::AssetCategory::UiArt, n).ok().and_then(|d| formats::spr::parse(&d).ok()).unwrap_or_default();
    let _ = BUTTONS.set(load("Graphics/TagButtons.spr"));
    let _ = ARROWS.set(load("Graphics/Arrows.spr"));
}

pub(crate) fn arrows() -> &'static [Sprite] {
    ARROWS.get().map_or(&[], |v| v.as_slice())
}

/// The scroll bar's width `+0x154` (Arrows.spr frame 0 width) and the arrows' height `+0x158` (frame 1 height).
pub(crate) fn bar_size() -> (i32, i32) {
    let a = arrows();
    (a.first().map_or(12, |s| i32::from(s.w)), a.get(1).map_or(12, |s| i32::from(s.h)))
}

/// The print kit has shorter arrows than the text row. Align the lower
/// face with its own slot, not the start of the final row under the track.
pub(crate) fn lower_arrow(print_ui: bool, height: i32, row: i32, arrow: i32) -> i32 {
    height - if print_ui { arrow } else { row }
}

/// A part of the list's scroll bar (zones of 0x6FEAE0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// 0x193
    Up,
    /// 0x194
    Down,
    /// 0x195
    PageUp,
    /// 0x196
    PageDown,
    /// 0x197
    Thumb,
}

fn buttons() -> &'static [Sprite] {
    BUTTONS.get().map_or(&[], |v| v.as_slice())
}

/// Size of TagButtons frame 0 (`Sprite_width(0)` / `Sprite_height(0)`).
fn button_size() -> (i32, i32) {
    buttons().first().map_or((40, 16), |s| (i32::from(s.w), i32::from(s.h)))
}

/// The window's list (`+0x11C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 0: Orders (0x68D330).
    Orders,
    /// 1: Gang Members (0x68C450).
    Members,
}

/// What a press on the window did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Miss,
    Inside,
    Closed,
    /// A mode button switched the list.
    Mode(Mode),
    /// A row: `Popups_add_person` of this person.
    Person(ObjId),
}

/// One built list (rows, the person of each row, the order word kept per row, the waiting people).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub text: Vec<String>,
    pub people: Vec<ObjId>,
    pub stamps: Vec<i16>,
    pub waiting: Vec<ObjId>,
}

pub struct Tagged {
    pub mode: Mode,
    pub rows: Rows,
    /// First row shown (`+0x168`).
    pub top: usize,
    /// The hover row (`+0x140`), shown-relative; None while the mouse is not over the list.
    pub hover: Option<usize>,
    /// The text area's width (`+0x150`: widest row + 4).
    pub text_w: i32,
    /// The list's outer width (widest row + 4, the scroll strip when scrolling) and the client size.
    pub list_w: i32,
    pub w: i32,
    pub h: i32,
    /// The scroll bar's press state (0x4F2B80).
    pub bar: BarState,
    /// The frame's top-left (`+0x60/+0x64`): (400, 0x46) at the open, moved by a title-bar drag (0x68E980).
    pub at: (i32, i32),
    /// GU40 (an OpenGOC option, off by default): the client size the player dragged the window's edges to; the list
    /// shows as many rows (at least six) and as wide a text column as it holds. None = the original's size.
    user_size: Option<(i32, i32)>,
    /// Number of whole rows that fit, six before resizing.
    max_rows: usize,
    /// GU52 partial wheel turn, kept separate from map zoom.
    wheel_delta: i32,
}

/// The press state of the list's scroll bar (0x4F2B80 / 0x4F3010): the zone the press acted on (`DAT_007C4784`:
/// a zone acts once when the held mouse enters it, the thumb drags while it stays the zone), the thumb drag's
/// reference (`+0x184` set once per press: the press y `+0x188` and the thumb position `+0x18C`), the mouse
/// button (`DAT_007B3B70`) and the zone under the mouse (`+0x94`, for the pressed arrow frames).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarState {
    pub down: bool,
    /// `Some(None)`: the press is on the rows (zone 9).
    pub zone: Option<Option<Bar>>,
    pub drag: Option<(i32, i32)>,
    pub over: Option<Bar>,
}

/// The order pointer `+0x54` (the route) and its word `+4`.
fn order_word(w: &World, id: ObjId) -> Option<i16> {
    if w.is_removed(id) {
        return None;
    }
    w.obj(id).data.civilian()?.base.route.as_ref().map(|r| r.head.f_04)
}

/// Life bits 27–29 of `+0x24`.
fn life(w: &World, id: ObjId) -> u8 {
    if w.is_removed(id) {
        return 3;
    }
    w.obj(id).data.life_state().unwrap_or(0)
}

fn f84(w: &World, id: ObjId) -> u32 {
    crate::street_orders::f84(w, id)
}

fn state_glyph(w: &World, id: ObjId) -> char {
    if life(w, id) == 2 {
        '\u{14}'
    } else {
        ' '
    }
}

fn marker(w: &World, id: ObjId) -> char {
    let f = f84(w, id);
    if f & 0x40 != 0 && f & 0x80 == 0 {
        '\u{8D}'
    } else {
        ' '
    }
}

/// `"%s %s"` + 10 × `\x01` (the glyphs follow).
fn name_cols(w: &World, id: ObjId, indent: bool) -> String {
    let (first, last) = names(w, id);
    format!("{}{first} {last}{}", if indent { "\t" } else { "" }, "\u{1}".repeat(10))
}

/// The children of `id` in list `field`.
fn kids(w: &World, id: ObjId, field: &str) -> Vec<ObjId> {
    w.obj(id).child_list(field).to_vec()
}

/// The player's gang's list `field`.
fn gang_kids(s: &Session, field: &str) -> Vec<ObjId> {
    s.world.gang(s.player()).child_list(field).to_vec()
}

impl Rows {
    fn push(&mut self, w: &World, id: ObjId, text: String) {
        self.text.push(text);
        self.people.push(id);
        self.stamps.push(order_word(w, id).unwrap_or(0));
    }

    /// 0x68C450 (Gang Members) or 0x68D330 (Orders) for the player's gang.
    pub fn build(s: &Session, map: &impl PlaceMap, mode: Mode) -> Rows {
        let w = &s.world;
        let mut r = Rows::default();
        let has = |id: ObjId| order_word(w, id).is_some();
        let order_row = |id: ObjId| format!("\t{}", crate::person_popup::status_text(s, map, id));
        // accountant (+0x488, glyph 0x15) and lawyer (+0x48C, 0x16)
        for (field, glyph) in [("t1a", '\u{15}'), ("t1b", '\u{16}')] {
            for id in gang_kids(s, field) {
                if !has(id) {
                    r.waiting.push(id);
                    continue;
                }
                r.push(w, id, format!("{}{}{glyph}", name_cols(w, id, false), state_glyph(w, id)));
                if mode == Mode::Orders {
                    r.push(w, id, order_row(id));
                }
            }
        }
        for lt in gang_kids(s, "t1f_a") {
            if life(w, lt) == 0 {
                if has(lt) {
                    r.push(w, lt, format!("{} {}{}", name_cols(w, lt, false), weapon_glyph(weapon(w, lt)), marker(w, lt)));
                    match mode {
                        Mode::Orders => r.push(w, lt, order_row(lt)),
                        Mode::Members => r.hoods(w, lt),
                    }
                } else {
                    r.waiting.push(lt);
                }
            }
            for c in kids(w, lt, "type1c") {
                if !has(c) {
                    r.waiting.push(c);
                    continue;
                }
                match mode {
                    Mode::Orders => r.push(w, c, order_row(c)),
                    Mode::Members => {
                        r.push(w, c, indented(w, c));
                        r.hoods(w, c);
                    }
                }
            }
        }
        r
    }

    /// The `+0x114` hoods of `id` as indented rows (waiting without an order).
    fn hoods(&mut self, w: &World, id: ObjId) {
        for h in kids(w, id, "hoods") {
            if order_word(w, h).is_some() {
                self.push(w, h, indented(w, h));
            } else {
                self.waiting.push(h);
            }
        }
    }
}

/// `"\t%s %s\x01…%c%c%c"`: state glyph, weapon glyph, marker.
fn indented(w: &World, id: ObjId) -> String {
    format!("{}{}{}{}", name_cols(w, id, true), state_glyph(w, id), weapon_glyph(weapon(w, id)), marker(w, id))
}

/// The width of a row (0x6A31E0).
pub fn text_width(art: &Art, t: &str) -> i32 {
    layout(art, t).last().map_or(0, |&(_, x, adv)| x + adv)
}

/// Each drawn glyph of a row with its x and advance (0x6A31E0's rules; glyph advance as gfx.rs).
pub(crate) fn layout(art: &Art, t: &str) -> Vec<(char, i32, i32)> {
    let (mut x, mut col, mut out) = (0i32, 0i32, Vec::new());
    for ch in t.chars() {
        let adv = match ch {
            ' ' => 4,
            '\t' => {
                let a = 0xF - (x & 0xF);
                if a == 0 {
                    0x10
                } else {
                    a
                }
            }
            '\u{1}' => {
                col += 0x10;
                (col - x).max(0)
            }
            _ => Frame::text_width(art, &ch.to_string()),
        };
        out.push((ch, x, adv));
        x += adv;
    }
    out
}

impl Tagged {
    fn empty() -> Self {
        Tagged { mode: Mode::Members, rows: Rows::default(), top: 0, hover: None, text_w: 0, list_w: 0, w: 0, h: 0, bar: BarState::default(), at: (X, Y), user_size: None, max_rows: VISIBLE, wheel_delta: 0 }
    }

    /// Zone 0x6A: the window opens when the player's gang has a lieutenant (`+0x108`), in mode Gang Members.
    pub fn open(art: &Art, s: &Session, map: &impl PlaceMap) -> Option<Tagged> {
        if gang_kids(s, "t1f_a").is_empty() {
            return None;
        }
        let mut t = Tagged::empty();
        t.rebuild(art, s, map);
        Some(t)
    }

    /// The list of the mode and the window's size.
    pub fn rebuild(&mut self, art: &Art, s: &Session, map: &impl PlaceMap) {
        self.rows = Rows::build(s, map, self.mode);
        self.resize(art);
    }

    /// Size required for the original layout (0x68DD00 after 0x4F3280 / 0x6FFBE0).
    fn natural_text_width(&self, art: &Art) -> i32 {
        let width = self.rows.text.iter().map(|t| text_width(art, t)).max()
            .unwrap_or_else(|| text_width(art, formats::tables::ui_text::exe(0x7BAAD4))) + 4;
        if art.print_ui {
            // A shorter empty-list caption must not push the two footer keys
            // through each other. Leave six pixels each side of each face.
            width.max(2 * (button_size().0 + 12) - bar_size().0 - 2 * LIST_BORDER)
        } else {
            width
        }
    }

    fn resize(&mut self, art: &Art) {
        let text_w = self.natural_text_width(art);
        self.layout(art, text_w);
    }

    fn layout(&mut self, art: &Art, text_w: i32) {
        let (uw, uh) = self.user_size.unwrap_or_default();
        let footer = button_size().1 + 4;
        let rows = (uh - footer - 2 * LIST_BORDER) / Self::row_h(art);
        self.max_rows = rows.max(VISIBLE as i32) as usize;
        self.top = self.top.min(self.rows.text.len().saturating_sub(self.max_rows));
        let extra = bar_size().0 + 2 * LIST_BORDER;
        self.text_w = text_w.max(uw - 3 - extra);
        self.list_w = self.text_w + extra;
        // 0x738520 rounds the sprite-framed client's width down to a multiple of four.
        self.w = ((self.list_w + 3) & !3).max(uw);
        self.h = (self.list_h(art) + footer).max(uh);
    }

    /// GU40: as the edges move, fit as many whole rows as possible above the buttons.
    pub fn set_geom_resized(&mut self, art: &Art, mut g: crate::windrag::Geom) {
        let text_w = self.natural_text_width(art);
        let min_w = (text_w + bar_size().0 + 2 * LIST_BORDER + 3) & !3;
        let min_h = self.rows.text.len().clamp(1, VISIBLE) as i32 * Self::row_h(art) + 2 * LIST_BORDER + button_size().1 + 4;
        g.list_minimum(self.at, (min_w, min_h));
        self.at = (g.x, g.y);
        self.user_size = Some((g.w, g.h));
        self.layout(art, text_w);
    }

    /// The window's geometry for a drag (windrag.rs): the frame top-left, the client size and the limits of the
    /// open's `Window_open(400, 0x46, 0x60, 0x60)` (`Window_base_ctor` 0x736DA0) on a screen of `screen`.
    pub fn geom(&self, screen: (i32, i32)) -> crate::windrag::Geom {
        crate::windrag::Geom { x: self.at.0, y: self.at.1, w: self.w, h: self.h, lim: crate::windrag::Limits::new(0x60, 0x60, screen) }
    }

    /// A drag step's result. `Tagged_drag_move` 0x68E980 runs the base move 0x736110 and then moves the list child
    /// `+0x114` by the same delta (its slot +0x68, 0x737D70) and adds the dirty rectangle; the list is drawn from
    /// the client here, so only the frame moves. The width is already a multiple of 4 (slot 9 keeps it).
    pub fn set_geom(&mut self, g: crate::windrag::Geom) {
        self.at = (g.x, g.y);
    }

    fn row_h(art: &Art) -> i32 {
        crate::msgbox::line_height(&art.font) + 2
    }

    /// The list's outer height: the rows shown (one for the no-current-orders line) + the border.
    fn list_h(&self, art: &Art) -> i32 {
        self.shown() as i32 * Self::row_h(art) + 2 * LIST_BORDER
    }

    /// The client's top-left (frame + (4, 21), winframe.rs).
    pub fn client(&self) -> (i32, i32) {
        (self.at.0 + crate::winframe::LEFT, self.at.1 + crate::winframe::TOP)
    }

    /// The two buttons' rectangles, client-relative (0x68E010; the hit test 0x68E860 is inclusive).
    fn button_rects(&self) -> [(i32, i32, i32, i32); 2] {
        let (bw, bh) = button_size();
        let x0 = (self.w / 2 - bw) / 2;
        let y0 = self.h - bh - 2;
        [(x0, y0, x0 + bw, y0 + bh), (x0 + self.w / 2, y0, x0 + self.w / 2 + bw, y0 + bh)]
    }

    /// 0x68EB00's checks: the list is rebuilt when a listed person died, lost or changed his order, or a waiting
    /// person is alive with an order. Returns whether it was rebuilt.
    pub fn update(&mut self, art: &Art, s: &Session, map: &impl PlaceMap) -> bool {
        let w = &s.world;
        let stale = self.rows.people.iter().zip(&self.rows.stamps).any(|(&id, &st)| life(w, id) == 3 || order_word(w, id) != Some(st))
            || self.rows.waiting.iter().any(|&id| life(w, id) == 0 && order_word(w, id).is_some());
        if stale {
            self.rebuild(art, s, map);
        }
        stale
    }

    /// The close box (zone 400 of 0x735820, as the person popup's and the building window's): below the top edge
    /// (height of `Sprites.spr` frame 7), above the client, 0x19 wide from the left border.
    fn close_box(&self, art: &Art) -> (i32, i32, i32, i32) {
        let edge = art.sprites.get(7).map_or(4, |sp| i32::from(sp.h));
        (self.at.0 + crate::winframe::LEFT, self.at.1 + edge, 0x19, crate::winframe::TOP - edge)
    }

    /// The zone under (fx, fy) for the cursor (cursor.rs), None off the window: the window's own (0x735820: close
    /// box 400, the TagButtons 0x198, the client 9) or, on the list (a type-9 child, base cursor 0x735F80 too), a
    /// scroll bar zone 0x193..0x197 or its client 9.
    pub fn zone(&self, art: &Art, fx: i32, fy: i32) -> Option<u32> {
        if self.in_list(art, fx, fy) {
            return Some(self.bar_at(art, fx, fy).map_or(9, |_| 0x193));
        }
        // 0x68E860: `Window_hit_test` 0x735820 (edges 1..8, close box 400, title bar 0x192, client 9), then on the
        // client the buttons (inclusive rectangles) 0x198 / 0x199
        match crate::windrag::hit_test((self.at.0, self.at.1, self.w, self.h), crate::windrag::Borders::of(art), STYLE, fx, fy) {
            0 => None,
            9 => {
                let (cx, cy) = self.client();
                let (mx, my) = (fx - cx, fy - cy);
                let b = self.button_rects().iter().position(|&(x0, y0, x1, y1)| mx >= x0 && mx <= x1 && my >= y0 && my <= y1);
                Some(b.map_or(9, |i| 0x198 + i as u32))
            }
            z => Some(z),
        }
    }

    /// GU52 uses the same bounds and one-row step as the scroll arrows.
    pub fn wheel(&mut self, delta: i32) {
        self.wheel_delta += delta;
        let rows = self.wheel_delta / 120;
        self.wheel_delta %= 120;
        self.top = self.top.saturating_add_signed(-(rows as isize)).min(self.count() - self.shown());
    }

    /// A left press at frame pixel (fx, fy).
    pub fn click(&mut self, art: &Art, s: &Session, map: &impl PlaceMap, fx: i32, fy: i32) -> Hit {
        let (fw, fh) = (self.w + 2 * crate::winframe::LEFT, self.h + crate::winframe::TOP + crate::winframe::LEFT);
        let (x, y) = self.at;
        if fx < x || fy < y || fx >= x + fw || fy >= y + fh {
            return Hit::Miss;
        }
        let (bx, by, bw, bh) = self.close_box(art);
        if fx >= bx && fy >= by && fx < bx + bw && fy < by + bh {
            return Hit::Closed;
        }
        let (cx, cy) = self.client();
        let (mx, my) = (fx - cx, fy - cy);
        for (i, &(x0, y0, x1, y1)) in self.button_rects().iter().enumerate() {
            if mx >= x0 && mx <= x1 && my >= y0 && my <= y1 {
                let m = if i == 0 { Mode::Members } else { Mode::Orders };
                if m != self.mode {
                    self.mode = m;
                    self.top = 0;
                    self.rebuild(art, s, map);
                    return Hit::Mode(m);
                }
                return Hit::Inside;
            }
        }
        // the list (0x6FEAE0, 0x4F2B80): the scroll bar acts once per press, a row opens its person
        if !self.in_list(art, fx, fy) {
            return Hit::Inside;
        }
        let zone = self.bar_at(art, fx, fy);
        self.bar.down = true;
        self.bar.over = zone;
        self.bar.zone = Some(zone);
        match zone {
            Some(b) => self.bar_step(art, b, fy),
            None => {
                let row = self.top + self.row_at(art, fy);
                if let Some(&id) = self.rows.people.get(row) {
                    return Hit::Person(id);
                }
            }
        }
        Hit::Inside
    }

    /// A scroll bar zone entered with the button down (0x4F2B80, once per entry): the arrows step by one, the track
    /// by the shown rows (clamped to 0..count − shown); the thumb starts its drag (once per press).
    fn bar_step(&mut self, art: &Art, b: Bar, fy: i32) {
        let (n, shown) = (self.count(), self.shown());
        let last = n - shown;
        match b {
            Bar::Up => self.top = self.top.saturating_sub(1),
            Bar::Down => self.top = (self.top + 1).min(last),
            Bar::PageUp => self.top = self.top.saturating_sub(shown),
            Bar::PageDown => self.top = (self.top + shown).min(last),
            Bar::Thumb => {
                if self.bar.drag.is_none() {
                    self.bar.drag = Some((fy, self.thumb(art).0));
                }
            }
        }
    }

    /// The mouse moved to (fx, fy) with the left button down (0x4F2B80 each frame): over the zone of the press the
    /// thumb drags, top = (thumb position at the press + mouse y − press y) · 256 / ((track << 8) / count),
    /// clamped to 0..count − shown; another scroll bar zone acts once and becomes the held zone (so leaving the
    /// thumb onto the track pages). Outside the list nothing happens.
    pub fn drag(&mut self, art: &Art, fx: i32, fy: i32) {
        if !self.bar.down || self.bar.zone.is_none() {
            return;
        }
        let zone = if self.in_list(art, fx, fy) { self.bar_at(art, fx, fy) } else { None };
        self.bar.over = zone;
        if !self.in_list(art, fx, fy) {
            return;
        }
        if Some(zone) == self.bar.zone {
            if let (Some(Bar::Thumb), Some((y0, pos0))) = (zone, self.bar.drag) {
                let (_, _, track) = self.thumb(art);
                let k = (track << 8) / self.count() as i32;
                if k > 0 {
                    let t = ((pos0 - y0 + fy) << 8) / k;
                    self.top = t.clamp(0, (self.count() - self.shown()) as i32) as usize;
                }
            }
            return;
        }
        if let Some(b) = zone {
            self.bar_step(art, b, fy);
        }
        self.bar.zone = Some(zone);
    }

    /// The left button released: the held zone and the drag end (`DAT_007C4784` = 0, `+0x184` = 0).
    pub fn release(&mut self) {
        self.bar = BarState { over: self.bar.over, ..Default::default() };
    }

    /// Rows shown (`+0x164`: normally up to six; one for the no-current-orders line).
    fn shown(&self) -> usize {
        self.rows.text.len().clamp(1, self.max_rows)
    }

    /// The list's row count `+0x114` (one row for the empty text).
    fn count(&self) -> usize {
        self.rows.text.len().max(1)
    }

    /// The list's client top-left (the frame at the window's client origin, border 2).
    fn list_client(&self) -> (i32, i32) {
        let (cx, cy) = self.client();
        (cx + LIST_BORDER, cy + LIST_BORDER)
    }

    /// Whether (fx, fy) is on the list window (its frame included).
    pub(crate) fn in_list(&self, art: &Art, fx: i32, fy: i32) -> bool {
        let (cx, cy) = self.client();
        fx >= cx && fy >= cy && fx < cx + self.list_w && fy < cy + self.list_h(art)
    }

    /// The shown row at frame y (0x4F2B80: (y − list y − border) / row height, clamped to the shown rows).
    fn row_at(&self, art: &Art, fy: i32) -> usize {
        let r = (fy - self.list_client().1).div_euclid(Self::row_h(art)).max(0) as usize;
        r.min(self.shown() - 1)
    }

    /// The thumb's position and length in the track (0x6FFB30) and the track's length.
    pub fn thumb(&self, art: &Art) -> (i32, i32, i32) {
        let (_, ah) = bar_size();
        let track = self.shown() as i32 * Self::row_h(art) - 2 * ah;
        let n = self.count() as i32;
        let k = (track << 8) / n;
        let len = self.shown() as i32 * k >> 8;
        let pos = if self.top + self.shown() == self.count() { track - len } else { self.top as i32 * k >> 8 };
        (pos, len, track)
    }

    /// The scroll bar zone at (fx, fy) (0x6FEAE0), None for the rows.
    pub fn bar_at(&self, art: &Art, fx: i32, fy: i32) -> Option<Bar> {
        let (lx, ly) = self.list_client();
        if fx - lx < self.text_w {
            return None;
        }
        let (_, ah) = bar_size();
        let y = fy - ly;
        let h = self.shown() as i32 * Self::row_h(art);
        let (pos, len, _) = self.thumb(art);
        Some(if y < ah {
            Bar::Up
        } else if h - ah < y {
            Bar::Down
        } else if y < pos + ah {
            Bar::PageUp
        } else if len + ah + pos < y {
            Bar::PageDown
        } else {
            Bar::Thumb
        })
    }

    /// The mouse at (fx, fy): the hover row while it is over the list (0x4F2B80 `+0x140`).
    pub fn hover(&mut self, art: &Art, fx: i32, fy: i32) {
        self.hover = self.in_list(art, fx, fy).then(|| self.row_at(art, fy));
        self.bar.over = if self.in_list(art, fx, fy) { self.bar_at(art, fx, fy) } else { None };
    }

    /// The tooltip of the button under (fx, fy): 0x222 the gang-member list / 0x223 "Orders" at the button's top-left.
    pub fn tooltip(&self, fx: i32, fy: i32) -> Option<(u16, (i32, i32))> {
        let (cx, cy) = self.client();
        let (mx, my) = (fx - cx, fy - cy);
        self.button_rects().iter().enumerate().find(|(_, &(x0, y0, x1, y1))| mx >= x0 && mx <= x1 && my >= y0 && my <= y1).map(|(i, &(x0, y0, _, _))| (0x222 + i as u16, (cx + x0, cy + y0)))
    }

    /// 0x68DF50 and the list's draw 0x4F3010.
    pub fn draw(&self, f: &mut Frame, art: &Art) {
        crate::winframe::draw(f, &art.rgb, &art.sprites, self.at.0, self.at.1, self.w, self.h, STYLE);
        let (cx, cy) = self.client();
        f.fill(cx, cy, self.w, self.h, art.rgb[CLIENT_FILL]);
        // the list window: plain frame (border 2, filled with 0xA8), the rows in 0x88 from (2, row · row height) of the
        // client, the hover row in 0xFB, then the scroll bar right of the text area (0x4F3010)
        let lh = self.list_h(art);
        f.fill(cx, cy, self.list_w, lh, art.rgb[LIST_FILL]);
        let rh = Self::row_h(art);
        let (lx, ly) = self.list_client();
        let ch = self.shown() as i32 * rh;
        let old = art.ink.get();
        f.set_clip(lx, ly, lx + self.text_w, ly + ch);
        let empty = [formats::tables::ui_text::exe(0x7BAAD4).to_string()];
        let rows = if self.rows.text.is_empty() { &empty[..] } else { &self.rows.text[..] };
        for (i, t) in rows.iter().skip(self.top).take(self.shown()).enumerate() {
            let ink = if self.hover == Some(i) { HOVER_INK } else { INK };
            art.ink.set(Some(art.rgb[ink]));
            let y = ly + rh * i as i32;
            if art.print_ui && ink == HOVER_INK {
                f.fill(lx, y, self.text_w, rh, art.rgb[INK]);
            }
            for (ch, x, _) in layout(art, t) {
                if !matches!(ch, ' ' | '\t' | '\u{1}') {
                    f.text(art, lx + 2 + x, y, &ch.to_string());
                }
            }
        }
        f.reset_clip();
        art.ink.set(old);
        let (bw, ah) = bar_size();
        let bx = lx + self.text_w;
        let a = arrows();
        // 0x4F3010: frame 2 / 3 while the button is down with the mouse over that arrow (`+0x94` = 0x193 / 0x194)
        let pressed = |b: Bar| self.bar.down && self.bar.over == Some(b);
        if let Some(sp) = a.get(if pressed(Bar::Up) { 2 } else { 0 }) {
            f.sprite(&art.rgb, sp, bx, ly);
        }
        if let Some(sp) = a.get(if pressed(Bar::Down) { 3 } else { 1 }) {
            f.sprite(&art.rgb, sp, bx, ly + lower_arrow(art.print_ui, ch, rh, ah));
        }
        let (pos, len, track) = self.thumb(art);
        f.fill(bx, ly + ah, bw, track, art.rgb[LIST_FILL]);
        f.fill(bx + 1, ly + ah + pos, bw - 2, len, art.rgb[THUMB]);
        let b = buttons();
        let [r0, r1] = self.button_rects();
        let (f0, f1) = if self.mode == Mode::Members { (0, 3) } else { (1, 2) };
        if let Some(sp) = b.get(f0) {
            f.sprite(&art.rgb, sp, cx + r0.0, cy + r0.1);
        }
        if let Some(sp) = b.get(f1) {
            f.sprite(&art.rgb, sp, cx + r1.0, cy + r1.1);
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

    /// 0x6A31E0's spacing: ' ' 4, `\t` to the next (x | 15), `\x01` column stops of 16.
    #[test]
    fn row_layout_rules() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let l = layout(&art, "\t\u{1}\u{1} ");
        assert_eq!(l.iter().map(|&(_, x, a)| (x, a)).collect::<Vec<_>>(), vec![(0, 15), (15, 1), (16, 16), (32, 4)]);
        assert_eq!(text_width(&art, &"\u{1}".repeat(10)), 160);
    }

    #[test]
    fn wheel_tracks_partial_turns_and_resized_list_bounds() {
        let mut t = Tagged::empty();
        t.wheel(-120);
        assert_eq!(t.top, 0);
        t.rows.text.resize(VISIBLE + 4, String::new());
        t.wheel(-60);
        assert_eq!(t.top, 0);
        t.wheel(-60);
        assert_eq!(t.top, 1);
        t.wheel(-600);
        assert_eq!(t.top, 4);
        t.wheel(240);
        assert_eq!(t.top, 2);
        t.max_rows += 2;
        t.wheel(-120);
        assert_eq!(t.top, 2);
        t.wheel(600);
        assert_eq!(t.top, 0);
    }

    #[test]
    fn short_printed_rows_leave_room_for_both_keys() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut art = Art::load(&g).unwrap();
        art.print_ui = true;
        init(&g);
        let mut t = Tagged::empty();
        t.rows.text.push("X".into());
        t.resize(&art);
        let mut geom = t.geom((640, 480));
        geom.w = 16;
        t.set_geom_resized(&art, geom);
        let [left, right] = t.button_rects();
        assert!(left.0 >= 0 && left.2 < right.0 && right.2 <= t.w);
    }

    #[test]
    fn compact_lower_arrow_clears_the_track() {
        for row in [14, 17] {
            let h = row * 6;
            assert_eq!(lower_arrow(true, h, row, 10), h - 10);
            assert_eq!(lower_arrow(false, h, row, 10), h - row);
        }
    }

    /// Week 25.011 + 300 ticks: both lists of the player's gang, the window's size and buttons, mode switches, a row
    /// click (its person), the rebuild when a listed person loses his order; renders `tagged.png` to the temp dir.
    #[test]
    fn tagged_lists_render() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        crate::names::init(&g);
        init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        // nobody of the gang has an order at the week's start: every lieutenant and gangster sends his crew
        // somewhere (Go to, street_orders.rs) so that the lists fill
        let lts = gang_kids(&s, "t1f_a");
        for &lt in &lts {
            let mut crew: Vec<ObjId> = kids(&s.world, lt, "type1c");
            crew.push(lt);
            for c in crew {
                let Some(p) = s.world.obj(c).data.entity().map(|e| e.pos.clone()) else { continue };
                if p.x < 0 {
                    continue;
                }
                let mut sel = vec![c];
                let to = formats::save::objects::Pos { x: p.x + 1, y: p.y, f_4: 0x30, f_5: 0x30 };
                crate::street_orders::give(&mut s.world, &mut s.tick, &mut sel, crate::street_orders::Mode::GoTo, None, Some(to));
            }
        }
        for _ in 0..5 {
            s.tick();
        }
        let st = crate::street_ui::Street::new(&g, &s, 800, 575).unwrap();
        let map = &st.map.map;
        let mut t = Tagged::open(&art, &s, map).expect("the gang has lieutenants");
        assert_eq!(t.mode, Mode::Members);
        let w = &s.world;
        assert!(t.rows.text.len() >= 2, "rows {:?} waiting {}", t.rows.text, t.rows.waiting.len());
        // every listed lieutenant row: name, 10 column stops, ' ', weapon, marker
        for (i, &id) in t.rows.people.iter().enumerate() {
            let text = &t.rows.text[i];
            assert!(text.contains(&"\u{1}".repeat(10)), "{text:?}");
            assert!(order_word(w, id).is_some(), "only people with an order are listed");
            if lts.contains(&id) {
                assert!(!text.starts_with('\t'));
                assert!(text.ends_with(&format!(" {}{}", weapon_glyph(weapon(w, id)), marker(w, id))));
            }
        }
        assert!(t.rows.text.len() + t.rows.waiting.len() > 0);
        let (bw, bh) = button_size();
        assert!(bw > 0 && bh > 0);
        assert_eq!(t.h, t.list_h(&art) + bh + 4);
        assert_eq!(t.w, (t.list_w + 3) & !3, "slot 9 rounds the client width");
        // the exact hit test (0x68E860 on 0x735820): title bar 0x192, close box 400, edges, then a title-bar drag
        // (0x68E980: the base move by whole 4s, limits of the 0x60 x 0x60 open)
        let b = crate::windrag::Borders::of(&art);
        assert_eq!(t.zone(&art, X + b.left + 0x30, Y + b.edge + 2), Some(0x192));
        assert_eq!(t.zone(&art, X + b.left + 2, Y + b.edge + 2), Some(400));
        assert_eq!(t.zone(&art, X + 1, Y + 40), Some(5));
        let mut g = t.geom((800, 600));
        assert_eq!(g.lim, crate::windrag::Limits { min_y: 0, max_y: 0x60 + 600, min_x: -0x60, max_x: 0x60 + 800 });
        let mut d = crate::windrag::Drag::begin(0x192, true, false, 450, 80).unwrap();
        d.step(&mut g, b, (800, 600), 151, 303);
        t.set_geom(g);
        assert_eq!(t.at, ((400 - 448 + 151) & !3, 70 - 80 + 303));
        assert_eq!(t.client(), (t.at.0 + crate::winframe::LEFT, t.at.1 + crate::winframe::TOP));
        d.step(&mut g, b, (800, 600), 2000, 2000);
        t.set_geom(g);
        assert_eq!(t.at, ((0x60 + 800 - t.w) & !3, 0x60 + 600 - t.h), "clamped to the limits");
        t.at = (X, Y);

        let mut f = Frame::new(800, 600);
        t.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("tagged.png"), platform::png::encode(&f.px, 800, 600));
        // client fill and the buttons' tooltips
        let (cx, cy) = t.client();
        let [r0, r1] = t.button_rects();
        assert_eq!(t.tooltip(cx + r0.0 + 1, cy + r0.1 + 1).map(|x| x.0), Some(0x222));
        assert_eq!(t.tooltip(cx + r1.0 + 1, cy + r1.1 + 1).map(|x| x.0), Some(0x223));
        // Orders: name + order row per lieutenant, order rows of gangsters
        assert_eq!(t.click(&art, &s, map, cx + r1.0 + 1, cy + r1.1 + 1), Hit::Mode(Mode::Orders));
        for (i, &id) in t.rows.people.iter().enumerate() {
            let text = &t.rows.text[i];
            if text.starts_with('\t') {
                assert_eq!(text, &format!("\t{}", crate::person_popup::status_text(&s, map, id)));
            }
        }
        let mut f = Frame::new(800, 600);
        t.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("tagged_orders.png"), platform::png::encode(&f.px, 800, 600));
        // the window was resized by the rebuild: the buttons moved with it
        let [r0, r1] = t.button_rects();
        assert_eq!(t.click(&art, &s, map, cx + r1.0 + 1, cy + r1.1 + 1), Hit::Inside, "already in Orders");
        assert_eq!(t.click(&art, &s, map, 10, 10), Hit::Miss);
        assert_eq!(t.click(&art, &s, map, cx + r0.0 + 1, cy + r0.1 + 1), Hit::Mode(Mode::Members));
        // a row: its person
        if let Some(&first) = t.rows.people.first() {
            let rh = Tagged::row_h(&art);
            assert_eq!(t.click(&art, &s, map, cx + LIST_BORDER + 5, cy + LIST_BORDER + rh / 2), Hit::Person(first));
            // the first listed person loses his order: rebuilt, he waits
            let mut s2 = s;
            if let Some(c) = s2.world.obj_mut(first).data.civilian_mut() {
                c.base.route = None;
            }
            assert!(t.update(&art, &s2, map));
            assert!(!t.rows.people.contains(&first) && t.rows.waiting.contains(&first));
            assert!(!t.update(&art, &s2, map), "stable afterwards");
        }
    }

    /// GU40 (owner play-test 2026-12-23, an OpenGOC option, off by default): a resize by the bottom-right corner
    /// shows more rows and a wider text column, never less than the original's six-row layout; a rebuild keeps the
    /// player's size. Needs an install, else skips.
    #[test]
    fn gu40_a_resized_tagged_window_shows_more_rows() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let art = Art::load(&g).unwrap();
        init(&g);
        let mut t = Tagged::empty();
        t.rows.text = (0..20).map(|i| format!("Row {i}")).collect();
        t.rows.people = (0..20).map(|i| ObjId(i as u32 + 1)).collect();
        t.resize(&art);
        let start = (t.w, t.h, t.text_w);
        assert_eq!(t.shown(), VISIBLE);
        let rh = Tagged::row_h(&art);
        let b = crate::windrag::Borders::of(&art);
        let (cx, cy) = (t.at.0 + b.left + b.right + t.w - 1, t.at.1 + b.title + b.edge + t.h - 1);
        let z = t.zone(&art, cx, cy).unwrap();
        assert_eq!(z, 4, "bottom-right resize zone");
        let mut d = crate::windrag::Drag::begin(z, true, true, cx, cy).unwrap();
        let mut gm = t.geom((800, 600));
        d.track_list(gm, (0, 0, 800, 600));
        d.step(&mut gm, b, (800, 600), cx + 40, cy + 4 * rh);
        t.set_geom_resized(&art, gm);
        assert_eq!(t.shown(), VISIBLE + 4);
        assert!(t.w == start.0 + 40 && t.h == start.1 + 4 * rh && t.text_w > start.2, "{:?} from {start:?}", (t.w, t.h, t.text_w));
        // the list and the buttons stay inside the client
        let (lx, ly) = t.list_client();
        let (wx, wy) = t.client();
        assert!(lx + t.text_w + bar_size().0 <= wx + t.w && ly + t.list_h(&art) <= wy + t.h);
        // a rebuild (the list changes) keeps the size
        t.resize(&art);
        assert_eq!((t.shown(), t.h), (VISIBLE + 4, start.1 + 4 * rh));
        // smaller than the original: held at the original's size
        let mut small = t.geom((800, 600));
        (small.w, small.h) = (start.0 - 4, start.1 - rh);
        t.set_geom_resized(&art, small);
        assert_eq!((t.w, t.h, t.shown(), t.text_w), (start.0, start.1, VISIBLE, start.2));
    }

    /// The list window (0x4F3010 / 0x6FEAE0 / 0x4F2B80 / 0x6FFB30): the scroll bar is always there (Arrows.spr,
    /// right of the widest row + 4), thumb length / position, the bar's zones and their steps, the hover row; writes
    /// `tagged_scroll.png` to the temp dir.
    #[test]
    fn tagged_scroll_bar() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        init(&g);
        let (bw, ah) = bar_size();
        assert!(bw > 2 && ah > 0, "Arrows.spr frames 0 / 1: {bw} x {ah}");
        let mk = |n: usize| {
            let mut t = Tagged::empty();
            t.rows.text = (0..n).map(|i| format!("Row {i}")).collect();
            t.rows.people = (0..n).map(|i| ObjId(i as u32 + 1)).collect();
            t.resize(&art);
            t
        };
        // 3 rows: no scrolling, but the bar is drawn and counted in the width; the thumb fills the track but for the
        // rounding of k = (track << 8) / count, and sits at its end (top + shown = count)
        let t = mk(3);
        let widest = (0..3).map(|i| text_width(&art, &format!("Row {i}"))).max().unwrap();
        assert_eq!((t.text_w, t.list_w), (widest + 4, widest + 4 + bw + 2 * LIST_BORDER));
        let (pos, len, track) = t.thumb(&art);
        assert_eq!(track, 3 * Tagged::row_h(&art) - 2 * ah);
        assert_eq!((pos, len), (track - (3 * ((track << 8) / 3) >> 8), 3 * ((track << 8) / 3) >> 8));
        // 20 rows: 6 shown
        let mut t = mk(20);
        let rh = Tagged::row_h(&art);
        let (_, len, track) = t.thumb(&art);
        let k = (track << 8) / 20;
        assert_eq!(len, 6 * k >> 8);
        let (lx, ly) = t.list_client();
        let bx = lx + t.text_w;
        assert_eq!(t.bar_at(&art, bx - 1, ly + 1), None);
        assert_eq!(t.bar_at(&art, bx + 1, ly + 1), Some(Bar::Up));
        assert_eq!(t.bar_at(&art, bx + 1, ly + 6 * rh - 1), Some(Bar::Down));
        assert_eq!(t.bar_at(&art, bx + 1, ly + ah + 1), Some(Bar::Thumb));
        assert_eq!(t.bar_at(&art, bx + 1, ly + ah + len + 2), Some(Bar::PageDown));
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let st = crate::street_ui::Street::new(&g, &s, 800, 575).unwrap();
        let map = &st.map.map;
        let mut press = |t: &mut Tagged, y: i32| t.click(&art, &s, map, bx + 1, ly + y);
        press(&mut t, 1);
        assert_eq!(t.top, 0, "up at the top");
        press(&mut t, 6 * rh - 1);
        assert_eq!(t.top, 1);
        let y = ah + t.thumb(&art).0 + len + 2;
        press(&mut t, y);
        assert_eq!(t.top, 7, "page down by the shown rows");
        let y = ah + t.thumb(&art).0 + len + 2;
        press(&mut t, y);
        assert_eq!(t.top, 13);
        let y = ah + t.thumb(&art).0 + len + 2;
        press(&mut t, y);
        assert_eq!(t.top, 14, "clamped to count - shown");
        let (pos, len, track) = t.thumb(&art);
        assert_eq!(pos, track - len, "the thumb ends at the track's end");
        press(&mut t, ah + 1);
        assert_eq!(t.top, 8, "page up");
        // a row: its person; the hover row (clamped to the shown rows)
        assert_eq!(t.click(&art, &s, map, lx + 3, ly + 2 * rh + 1), Hit::Person(ObjId(11)));
        t.hover(&art, lx + 3, ly + rh + 1);
        assert_eq!(t.hover, Some(1));
        t.hover(&art, bx + 2, ly + 6 * rh + 1);
        assert_eq!(t.hover, Some(5));
        t.hover(&art, lx - 10, ly);
        assert_eq!(t.hover, None);
        t.hover(&art, lx + 3, ly + 3 * rh + 1);
        // run 29 piece F: the thumb drags from the press (0x4F2B80): top = (pos0 + dy) · 256 / k
        t.release();
        t.top = 0;
        let (pos0, len, track) = t.thumb(&art);
        let k = (track << 8) / 20;
        let y0 = ly + ah + pos0 + 1;
        t.click(&art, &s, map, bx + 1, y0);
        assert_eq!((t.bar.down, t.bar.zone), (true, Some(Some(Bar::Thumb))));
        let dy = (len / 2).max(1);
        t.drag(&art, bx + 1, y0 + dy);
        assert_eq!(t.top as i32, (((pos0 + dy) << 8) / k).min(14));
        // the held mouse leaving the thumb onto the track pages once
        let top = t.top;
        let (p, l, _) = t.thumb(&art);
        t.drag(&art, bx + 1, ly + ah + p + l + 3);
        assert_eq!(t.top, (top + 6).min(14));
        t.drag(&art, bx + 1, ly + ah + p + l + 4);
        assert_eq!(t.top, (top + 6).min(14), "once per entry");
        t.release();
        assert_eq!(t.bar.zone, None);
        // the up arrow is drawn pressed while held over it
        t.click(&art, &s, map, bx + 1, ly + 1);
        assert!(t.bar.down && t.bar.over == Some(Bar::Up));
        let mut f = Frame::new(800, 600);
        t.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("tagged_scroll.png"), platform::png::encode(&f.px, 800, 600));
    }
}
