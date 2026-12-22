// SPDX-License-Identifier: GPL-3.0-or-later
//! Help mode and the help text window (window type 0xB, ctor 0x589AA0, vtable 0x77FEA8; docs/systems/ui.md
//! "Window classes").
//!
//! - **Help mode** (`DAT_007C0BD8`): the street view's / City Plan's strip button Help (zone 0x65,
//!   `StreetView_update` 0x709380 / the City Plan's) and the organiser's Help button (zone 0x1B6, 0x5E4500) toggle
//!   it; the strips light Help while it is on (0x4EE5B0 / 0x7074E0 -> 0x737990(0x65)). While it is on every window
//!   reports no hovered zone (`Window_update` 0x7368C0 / 0x5E4500 clear `+0x94`, so no button reacts) and the
//!   cursor is the "?" (0x14, `Window_cursor` 0x735F80 and the organiser's 0x5FF080).
//! - **The click**: the next left press on the active window turns help mode off and opens the help text of the
//!   zone under the mouse (`UI_open_help` 0x738F00 with `DAT_0080C3D0`, the hovered window's slot 30 (+0x78) of its
//!   zone): street view 0x709220, City Plan 0x4EBDA0, building window 0x6B0FA0, person popup 0x4A9780, the
//!   organiser 0x5FDEF0 (the help id `+0x13BE` that the record hit tests set), every other window 0x738EF0 (0).
//! - **The window**: `Window_open` (0x62CC00) at (100, 100) 300 x 200 or, when one is open in this layer
//!   (0x62ED40), the same window with the new text brought to the front. 0x589F90 loads entry `id` of
//!   `Help\Help.dat` (`~` -> line break), or the exe's the no-help line (0x79D738) for an
//!   id past the index or an empty entry; 0x589D80 lays it out: wrap widths 0xB4 + 0x14 k (from x 4, k = 0, 1, ..)
//!   until the text is at most 6 lines high, client = (that width + 8) x the text height, the text flowed in the
//!   window font with colour 0 (`Text_flow` 0x6A3380(text, 0, 0)). Frame style 2 with the close box (zone 400:
//!   0x58A160 closes the window on the press). The ctor sets `+0x2C` = 1: the title bar drags it (windrag.rs, base
//!   slots 12..14; limits of the 300 x 200 ctor size); a new text keeps the window where it is.
//!
//! - **Client and title** (run 32): 0x589D80 makes the client's surface (0x62E610 / 0x5CE720, client size) and
//!   colour-fills it with palette **0xFF** (0x738650: a `DDBLT_COLORFILL` Blt), then flows the text on it from x 4
//!   (0x6A32A0(4, wrap + 0x18)) in colour 0; the draw 0x589CE0 blits that surface at the client origin. The open
//!   0x589BB0 sets the title "Help" (0x79D708) with `Window_set_title` 0x7389C0(text, 0xFF, 1): alignment 1 = left,
//!   drawn by 0x736FA0 at frame x + width(corner) − 0x29, y + ((title h − text h) >> 1) + 2 (the person popup's
//!   title, centred, uses the same colour argument and is drawn in palette 1 here).
//! - **Key** `DAT_008FCC45` = key table 0x8FCC10 + scan code 0x35 (the `/` key): held, it turns help mode **on**
//!   (no toggle) in the street view 0x709380, the City Plan 0x4EC770 and the Rooftop view 0x754E30; the organiser's
//!   key list 0x593080 maps it to its Help zone 0x1B6. The front end gets virtual keys; the platform layer reports
//!   the key at scan code 0x35 (not extended: not the keypad's `/`) as VK_OEM_2 (0xBF) on every layout and another
//!   key's VK_OEM_2 as 0xFF (run 50 f4), so help follows the key position as in the original.


use crate::gfx::{Art, Frame};

/// The client fill: palette 0xFF (0x589D80 -> 0x738650).
const FILL: usize = 0xFF;
/// The title (0x589BB0: "Help" at 0x79D708, left-aligned).
const TITLE: &str = "Help";
/// Frame top-left and client size of `UI_open_help` 0x738F00 (`Window_open(100, 100, 300, 200)`).
const AT: (i32, i32) = (100, 100);
const OPEN_SIZE: (i32, i32) = (300, 200);
/// The exe's text for a missing entry (0x79D738).
const SORRY_VA: u32 = 0x79D738;

/// Our short labels and explanations when the help files lack the card entry.
/// Zone 189 uses two different records. ID 320 also serves the retry action.
pub(crate) fn order_fallback(id: i32) -> Option<(&'static str, &'static str)> {
    match id {
        314 => Some(("Private approach", "Switch on to act inside the building. Switch off to act publicly from the street.")),
        320 => Some(("Repeat", "Keep this plan for next week. On a failed job, try it again.")),
        _ => None,
    }
}

/// The text of help entry `id` (0x589F90).
#[cfg_attr(not(test), allow(dead_code))]
pub fn text(g: &formats::GameDir, id: i32) -> String {
    short(g, id).unwrap_or_else(|| sorry(g))
}

/// The original-side text of entry `id`: the GU31 guide row, the install's entry or our card fallbacks.
fn short(g: &formats::GameDir, id: i32) -> Option<String> {
    if let Some(text) = crate::order_skills::help(g, id) {
        return Some(text);
    }
    let entry = g.optional_resource("Help/Help.idx").and_then(|i| formats::help::parse_index(&i).ok()).and_then(|idx| {
        let dat = g.optional_resource("Help/Help.dat")?;
        usize::try_from(id).ok().and_then(|id| formats::help::text(&idx, &dat, id))
    });
    entry.or_else(|| order_fallback(id).map(|(_, help)| help.to_owned()))
}

/// What the window shows for entry `id`: the short line (the original's, as [`text`]) and GU36's longer OpenGOC text
/// (help_more.rs). An entry the install leaves empty but that has our text shows our text alone (no "no help" line).
pub fn content(g: &formats::GameDir, id: i32) -> (String, Option<String>) {
    let more = crate::help_more::more(g, id);
    match (short(g, id), more) {
        (Some(s), m) => (s, m),
        (None, Some(m)) => (String::new(), Some(m)),
        (None, None) => (sorry(g), None),
    }
}

/// the no-help line read from the exe (0x79D738, up to the NUL).
fn sorry(g: &formats::GameDir) -> String {
    if g.is_independent() {
        return formats::tables::ui_text::exe(SORRY_VA).into();
    }
    let exe = g.read_executable().unwrap_or_default();
    let b = crate::org_art::pe_slice(&exe, SORRY_VA, 0x40).unwrap_or(&[]);
    b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>().trim_end().to_string()
}

/// GU36: the reading width of the longer text (the flow width; the client is 8 more), and the least room kept
/// between the window and the frame's edges when it is placed or grows.
pub const MORE_WRAP: i32 = 340;
const MARGIN: i32 = 4;

/// One row of the laid-out window: a line of text, a list item's continuation (drawn under the item's text, past
/// its "- "), or the rule between the original line and ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Text(String),
    Cont(String),
    Rule,
}

/// The indent of a list item's continuation rows: the width of its "- ".
fn item_indent(art: &Art) -> i32 {
    Frame::text_width(art, "- ")
}

/// The layout of a help window: flow width, client width, the rows, the rows that fit (the client height in rows)
/// and the largest scroll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub wrap: i32,
    pub cw: i32,
    pub rows: Vec<Row>,
    pub shown: usize,
    pub max_scroll: usize,
}

/// The help text window.
pub struct HelpWin {
    text: String,
    /// GU36: OpenGOC's longer text under the original line.
    more: Option<String>,
    /// GU36: the first row shown when the text is taller than the screen (mouse wheel).
    scroll: usize,
    /// GU36: place the window on the screen at the next draw (a new text).
    refit: bool,
    /// Frame (x, y, w, h) of the last draw.
    pub rect: (i32, i32, i32, i32),
    close_box: (i32, i32, i32, i32),
    /// Frame top-left, client size (0x589D80's) and drag limits (windrag.rs), from the first draw on.
    pub geom: Option<crate::windrag::Geom>,
    borders: crate::windrag::Borders,
    /// The largest scroll of the last draw.
    max_scroll: usize,
}

impl HelpWin {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(text: String) -> HelpWin {
        HelpWin::with_more(text, None)
    }

    /// A window with GU36's longer text (`None`: the original window).
    pub fn with_more(text: String, more: Option<String>) -> HelpWin {
        HelpWin {
            text,
            more,
            scroll: 0,
            refit: true,
            rect: (0, 0, 0, 0),
            close_box: (0, 0, 0, 0),
            geom: None,
            borders: crate::windrag::Borders::DEFAULT,
            max_scroll: 0,
        }
    }

    /// A new text in the open window (0x738F00 with a help window open).
    #[allow(dead_code)]
    pub fn set_text(&mut self, text: String) {
        self.set_content(text, None);
    }

    /// A new text and longer text in the open window; it stays where it is unless it would now leave the screen.
    pub fn set_content(&mut self, text: String, more: Option<String>) {
        (self.text, self.more, self.scroll, self.refit) = (text, more, 0, true);
    }

    /// GU36: the mouse wheel over the window, `n` notches (> 0 up): scrolls a text taller than the screen.
    pub fn wheel(&mut self, n: i32) -> bool {
        let old = self.scroll;
        self.scroll = (self.scroll as i32 - n * 3).clamp(0, self.max_scroll as i32) as usize;
        self.scroll != old
    }

    /// 0x589D80: wrap width, client width and the lines (the original window, no longer text).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn layout(&self, art: &Art) -> (i32, i32, Vec<String>) {
        short_layout(art, &self.text)
    }

    /// The window's layout on a frame of `screen` (w, h) pixels. Without longer text: the original's (0x589D80),
    /// all rows shown. With it (GU36): the flow width is the original's or [`MORE_WRAP`], whichever is wider, but no
    /// wider than the screen allows; the original line, a rule, then our text; the client is as tall as the rows
    /// or as the screen allows (then the rest scrolls).
    pub fn layout_on(&self, art: &Art, screen: (i32, i32)) -> Layout {
        let line = crate::msgbox::line_height(&art.font);
        let Some(more) = self.more.as_deref() else {
            let (wrap, cw, mut lines) = short_layout(art, &self.text);
            while lines.last().is_some_and(String::is_empty) {
                lines.pop();
            }
            let shown = lines.len();
            return Layout { wrap, cw, rows: lines.into_iter().map(Row::Text).collect(), shown, max_scroll: 0 };
        };
        use crate::winframe::{LEFT, TOP};
        let room_w = screen.0 - 2 * LEFT - 2 * MARGIN - 8;
        let base = if self.text.is_empty() { 0 } else { short_layout(art, &self.text).0 };
        let wrap = base.max(MORE_WRAP).min(room_w).max(0x50);
        let flow = |t: &str| {
            let mut v = crate::gfx::flow_lines(art, t, wrap);
            while v.last().is_some_and(String::is_empty) {
                v.pop();
            }
            v
        };
        let mut rows: Vec<Row> = Vec::new();
        if !self.text.is_empty() {
            rows.extend(flow(&self.text).into_iter().map(Row::Text));
            rows.push(Row::Rule);
        }
                // our text: list items ("- ") wrap with a hanging indent
        let ind = item_indent(art);
        for src in more.split('\n') {
            match src.strip_prefix("- ") {
                Some(item) => {
                    let mut v = crate::gfx::flow_lines(art, item, wrap - ind);
                    while v.last().is_some_and(String::is_empty) {
                        v.pop();
                    }
                    for (k, l) in v.into_iter().enumerate() {
                        rows.push(if k == 0 { Row::Text(format!("- {l}")) } else { Row::Cont(l) });
                    }
                }
                None if src.is_empty() => rows.push(Row::Text(String::new())),
                None => rows.extend(flow(src).into_iter().map(Row::Text)),
            }
        }
        let room_rows = ((screen.1 - TOP - LEFT - 2 * MARGIN) / line.max(1)).max(1) as usize;
        let shown = rows.len().min(room_rows);
        let max_scroll = rows.len() - shown;
        Layout { wrap, cw: wrap + 8, rows, shown, max_scroll }
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art) {
        // The help window is an ordinary window in frame pixels; in the organiser's 640 mode (whose drawing calls
        // take 800 x 600 coordinates) it is drawn unmapped, so its text and hit test agree with its box.
        let small = std::mem::replace(&mut f.small, false);
        self.draw_frame(f, art);
        f.small = small;
    }

    fn draw_frame(&mut self, f: &mut Frame, art: &Art) {
        let line = crate::msgbox::line_height(&art.font);
        let lay = self.layout_on(art, (f.w, f.h));
        let (cw, shown) = (lay.cw, lay.shown);
        self.max_scroll = lay.max_scroll;
        self.scroll = self.scroll.min(self.max_scroll);
        let ch = (line * shown as i32).max(line);
        use crate::winframe::{LEFT, TOP};
        let g = self.geom.get_or_insert_with(|| crate::windrag::Geom::new(AT.0, AT.1, OPEN_SIZE.0, OPEN_SIZE.1, (f.w, f.h)));
        (g.w, g.h) = (cw, ch);
        if self.more.is_some() && std::mem::take(&mut self.refit) {
            // GU36: a longer text keeps the window on the screen (left / up as far as needed, never past 0)
            let (fw, fh) = (cw + 2 * LEFT, ch + TOP + LEFT);
            g.x = g.x.min(f.w - fw - MARGIN).max(0);
            g.y = g.y.min(f.h - fh - MARGIN).max(0);
        }
        let (fx, fy) = (g.x, g.y);
        self.borders = crate::windrag::Borders::of(art);
        self.rect = (fx, fy, cw + 2 * LEFT, ch + TOP + LEFT);
        let edge = art.sprites.get(7).map_or(4, |sp| i32::from(sp.h));
        self.close_box = (fx + LEFT, fy + edge, 0x19, TOP - edge);
        let (x, y) = (fx + LEFT, fy + TOP);
        f.fill(x, y, cw, ch, art.rgb[FILL]);
        if art.sprites.len() > 0x12 {
            crate::winframe::draw(f, &art.rgb, &art.sprites, fx, fy, cw, ch, 2);
        }
        // the title, left-aligned (0x736FA0 with `+0xF4` = 1): from x + width(corner) − 0x29, clipped to the title
        // bar up to the client's right edge
        let corner = art.sprites.get(crate::winframe::corner(2)).map_or(68, |sp| i32::from(sp.w));
        let (l, r) = (fx + corner - 0x29, fx + cw + LEFT);
        let ink = art.ink.replace(Some(art.rgb[1]));
        f.set_clip(l.max(0), fy, r, fy + TOP);
        f.text(art, l, ((TOP - line) >> 1) + 2 + fy, TITLE);
        f.reset_clip();
        art.ink.set(Some(art.rgb[0]));

        f.set_clip(x, y, x + cw, y + ch);
        for (i, row) in lay.rows.iter().skip(self.scroll).take(shown).enumerate() {
            let ry = y + line * i as i32;
            match row {
                                Row::Text(l) => {
                    f.text(art, x + 4, ry, l);
                }
                Row::Cont(l) => {
                    f.text(art, x + 4 + item_indent(art), ry, l);
                }
                // a thin rule across the text, in the middle of its row
                Row::Rule => f.fill(x + 4, ry + line / 2, lay.wrap - 4, 1, art.rgb[0]),
            }
        }
        if lay.max_scroll > 0 {
            // where the shown rows are: a 2-pixel bar on the client's right edge
            let total = lay.rows.len() as i32;
            let th = (ch * shown as i32 / total).max(6);
            let ty = y + (ch - th) * self.scroll as i32 / lay.max_scroll as i32;
            f.fill(x + cw - 3, y, 1, ch, art.rgb[0]);
            f.fill(x + cw - 4, ty, 3, th, art.rgb[0]);
        }
        f.reset_clip();
        art.ink.set(ink);
    }

    /// The zone of `Window_hit_test` 0x735820 at frame (fx, fy) (cursor.rs, windrag.rs), None off the window.
    pub fn zone(&self, fx: i32, fy: i32) -> Option<u32> {
        match self.geom?.hit(self.borders, 2, fx, fy) {
            0 => None,
            z => Some(z),
        }
    }
}

/// 0x589D80: wrap widths 0xB4 + 0x14 k until the text is at most 6 lines high.
fn short_layout(art: &Art, text: &str) -> (i32, i32, Vec<String>) {
    let line = crate::msgbox::line_height(&art.font);
    let mut w = 0xB4;
    loop {
        let lines = crate::gfx::flow_lines(art, text, w + 0x14);
        if line * lines.len() as i32 <= 6 * line || w > 2000 {
            return (w + 0x14, w + 0x1C, lines);
        }
        w += 0x14;
    }
}

/// The help id of a building window zone (`BuildingWindow_help` 0x6B0FA0).
pub fn building_help(zone: u32) -> i32 {
    match zone {
        100 => 0x1FF,
        9 | 0x192 => 0x1FB,
        0xB => 0x20B,
        0x65 => 0x200,
        0x66 => 0x201,
        0x67 => 0x202,
        0x198 => 0x203,
        0x199 => 0x204,
        0x19A => 0x205,
        _ => 0,
    }
}

/// The help id of a person popup zone (0x4A9780).
pub fn person_help(zone: u32) -> i32 {
    match zone {
        100 => 0x216,
        9 | 0x192 => 0x1FA,
        0x65..=0x68 => 0x217 + (zone as i32 - 0x65),
        _ => 0,
    }
}

/// The help id of a street view zone (`StreetView_tooltip` 0x709220).
pub fn street_help(zone: u32) -> i32 {
    match zone {
        100 => 1,
        9 => 0x1F6,
        0x65 => 2,
        0x66 => 3,
        0x67 => 4,
        0x69 => 6,
        0x6A => 7,
        0x6B => 8,
        0x6C => 0x2F,
        0x6D => 0x30,
        0x198..=0x19C => 0x54 + (zone as i32 - 0x198),
        0x19D..=0x1A2 => 0x32 + (zone as i32 - 0x19D),
        _ => 0,
    }
}

/// The help id of a City Plan zone (`CityPlanView_tooltip` 0x4EBDA0).
pub fn plan_help(zone: u32) -> i32 {
    match zone {
        100 => 1,
        9 => 500,
        0x65 => 2,
        0x67..=0x75 => 4 + (zone as i32 - 0x67),
        0x198..=0x19C => 0x54 + (zone as i32 - 0x198),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_card_text_distinguishes_private_from_repeat() {
        let g = formats::GameDir::new("missing-card-text-fixture");
        let tips = crate::tooltip::Tooltips::load(&g);
        assert_eq!(tips.text(314).as_deref(), Some("Private approach"));
        assert!(text(&g, 314).contains("inside"));
        assert_eq!(tips.text(320).as_deref(), Some("Repeat"));
        assert!(text(&g, 320).contains("next week"));
        assert_eq!(tips.text(0), None);
    }

    /// GU36: every help number the city layer's windows can give (their zone tables over every zone) and every
    /// order-guide row has an entry in docs/player/help-more.md (text or a deliberate `(none: ...)`).
    #[test]
    fn every_window_help_number_has_an_entry() {
        let t = crate::help_more::default_table();
        let mut ids: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
        for z in 0..0x2200u32 {
            for id in [
                street_help(z),
                plan_help(z),
                building_help(z),
                person_help(z),
                crate::rooftop::help(z),
                crate::msglog::help(z),
                crate::legend::Legend::help(z),
                crate::organiser::LtList::help(z),
            ] {
                if id > 0 {
                    ids.insert(id);
                }
            }
        }
        ids.extend((0..72).map(|k| 0xE000 + k));
        let missing: Vec<i32> = ids.iter().copied().filter(|id| !t.by_id.contains_key(id)).collect();
        assert!(missing.is_empty(), "help numbers without an entry: {missing:?}");
    }

    /// GU36 with the install: every entry the install's help file has text for also has an OpenGOC entry, and the
    /// window shows both (original line, then ours) or ours alone where the install has none.
    #[test]
    fn every_install_help_entry_has_an_entry() {
        let Some(g) = install() else { return };
        let (Some(i), Some(d)) = (g.optional_resource("Help/Help.idx"), g.optional_resource("Help/Help.dat")) else { return };
        let idx = formats::help::parse_index(&i).unwrap();
        let t = crate::help_more::default_table();
        let missing: Vec<usize> = (1..idx.len()).filter(|&id| formats::help::text(&idx, &d, id).is_some() && !t.by_id.contains_key(&(id as i32))).collect();
        assert!(missing.is_empty(), "install help entries without an OpenGOC entry: {missing:?}");
        if crate::fixes::global().has("GU36") {
            let (short, more) = content(&g, 100);
            assert!(!short.is_empty() && more.is_some());
            let (short, more) = content(&g, 217);
            assert!(short.is_empty() && more.is_some(), "an empty install entry shows our text alone");
        }
    }

    fn install() -> Option<formats::GameDir> {
        let g = formats::GameDir::locate(&[]).ok()?;
        g.has_executable().then_some(g)
    }

    /// The frames the help window is drawn on: the three native sizes (the 640 one is also the small organiser book)
    /// and the UI layers of Auto at 1920 x 1080 and 2560 x 1440 (GU32).
    fn screens() -> Vec<(i32, i32)> {
        let mut v = vec![(640, 480), (800, 600), (1024, 768)];
        for f in [(1920, 1080), (2560, 1440)] {
            v.push(crate::uiscale::Scale::choose(f, Some(crate::uiscale::Request::Auto), true).logical);
        }
        v
    }

    /// GU36: every entry, under the longest original line of the install (or a three-line stand-in), fits every
    /// frame without scrolling, no row is wider than the flow width, and the window lies on the frame.
    #[test]
    fn every_entry_fits_the_window_at_every_scale() {
        let Some(g) = install() else { return };
        let Ok(art) = Art::load(&g) else { return };
        let t = crate::help_more::default_table();
        let longest = g
            .optional_resource("Help/Help.idx")
            .and_then(|i| formats::help::parse_index(&i).ok())
            .zip(g.optional_resource("Help/Help.dat"))
            .and_then(|(idx, d)| (0..idx.len()).filter_map(|id| formats::help::text(&idx, &d, id)).max_by_key(|s| s.len()))
            .unwrap_or_else(|| "A stand-in line. ".repeat(12));
        for screen in screens() {
            for e in t.entries.iter().filter(|e| !e.text.is_empty()) {
                let mut h = HelpWin::with_more(longest.clone(), Some(e.text.clone()));
                let lay = h.layout_on(&art, screen);
                assert_eq!(lay.max_scroll, 0, "`{}` needs scrolling at {screen:?} ({} rows, {} fit)", e.label, lay.rows.len(), lay.shown);
                for r in &lay.rows {
                                        let w = match r {
                        Row::Text(l) => Frame::text_width(&art, l),
                        Row::Cont(l) => item_indent(&art) + Frame::text_width(&art, l),
                        Row::Rule => 0,
                    };
                    assert!(w <= lay.wrap, "`{}`: a row overflows at {screen:?}: {r:?}", e.label);
                }
                let mut f = Frame::new(screen.0, screen.1);
                h.draw(&mut f, &art);
                let (x, y, w, hh) = h.rect;
                assert!(x >= 0 && y >= 0 && x + w <= screen.0 && y + hh <= screen.1, "`{}` off the frame at {screen:?}: {:?}", e.label, h.rect);
            }
        }
    }

    /// GU36: a text taller than the frame scrolls with the wheel and stays on the frame; without longer text the
    /// window is the original's.
    #[test]
    fn a_tall_text_scrolls_and_the_original_window_is_unchanged() {
        let Some(g) = install() else { return };
        let Ok(art) = Art::load(&g) else { return };
        let long = "A paragraph of help text that goes on. ".repeat(200);
        let mut h = HelpWin::with_more("Short.".into(), Some(long));
        let mut f = Frame::new(640, 480);
        h.draw(&mut f, &art);
        let lay = h.layout_on(&art, (640, 480));
        assert!(lay.max_scroll > 0 && lay.rows[1] == Row::Rule);
        assert!(h.rect.1 + h.rect.3 <= 480 && h.rect.0 + h.rect.2 <= 640, "{:?}", h.rect);
        assert!(h.wheel(-1) && h.scroll == 3);
        assert!(h.wheel(1000) && h.scroll == 0);
        assert!(!h.wheel(1));
        let plain = HelpWin::new(text(&g, 2));
        let (ww, cw, lines) = plain.layout(&art);
        let lay = plain.layout_on(&art, (640, 480));
        let n = lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
        assert_eq!((lay.wrap, lay.cw, lay.shown, lay.rows.len(), lay.max_scroll), (ww, cw, n, n, 0));
        assert!(lay.rows.iter().all(|r| matches!(r, Row::Text(_))));
    }

    /// The help ids of the strips (0x709220 / 0x4EBDA0) and a help text window laid out by 0x589D80; writes
    /// `help_window.png` to the temp dir.
    #[test]
    fn help_ids_and_window() {
        assert_eq!((street_help(0x65), street_help(0x68), street_help(0x6D), street_help(0x1A2)), (2, 0, 0x30, 0x37));
        assert_eq!((plan_help(0x66), plan_help(0x68), plan_help(0x75), plan_help(9)), (0, 5, 0x12, 500));
        assert_eq!((building_help(0x19A), building_help(0x192), person_help(0x68)), (0x205, 0x1FB, 0x21A));
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let art = Art::load(&g).unwrap();
        let exe = g.read_executable().unwrap();
        // `sorry()`'s own read (pe_slice up to the NUL, trailing blanks trimmed: the exe's line ends in a newline,
        // which `pe_text_at`'s printable-only rule rejects)
        let expected: String =
            crate::org_art::pe_slice(&exe, SORRY_VA, 0x40).unwrap().iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
        let expected = expected.trim_end().to_string();
        assert_eq!(text(&g, 99_999), expected);
        let t = text(&g, 2);
        assert!(!t.is_empty(), "{t}");
        let mut h = HelpWin::new(t);
        let (ww, cw, lines) = h.layout(&art);
        assert_eq!(cw, ww + 8);
        assert!(lines.len() <= 6 && (ww - 0xC8) % 0x14 == 0, "{ww} {lines:?}");
        let mut f = Frame::new(800, 600);
        h.draw(&mut f, &art);
        assert_eq!((h.rect.0, h.rect.1), (100, 100));
        assert_eq!(h.zone(h.close_box.0 + 2, h.close_box.1 + 2), Some(400));
        assert_eq!(h.zone(110, 130), Some(9));
        let _ = std::fs::write(std::env::temp_dir().join("help_window.png"), platform::png::encode(&f.px, 800, 600));
    }
}
