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
pub fn text(g: &formats::GameDir, id: i32) -> String {
    if let Some(text) = crate::order_skills::help(g, id) {
        return text;
    }
    let entry = g.optional_resource("Help/Help.idx").and_then(|i| formats::help::parse_index(&i).ok()).and_then(|idx| {
        let dat = g.optional_resource("Help/Help.dat")?;
        usize::try_from(id).ok().and_then(|id| formats::help::text(&idx, &dat, id))
    });
    entry.or_else(|| order_fallback(id).map(|(_, help)| help.to_owned())).unwrap_or_else(|| sorry(g))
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

/// The help text window.
pub struct HelpWin {
    text: String,
    /// Frame (x, y, w, h) of the last draw.
    pub rect: (i32, i32, i32, i32),
    close_box: (i32, i32, i32, i32),
    /// Frame top-left, client size (0x589D80's) and drag limits (windrag.rs), from the first draw on.
    pub geom: Option<crate::windrag::Geom>,
    borders: crate::windrag::Borders,
}

impl HelpWin {
    pub fn new(text: String) -> HelpWin {
        HelpWin { text, rect: (0, 0, 0, 0), close_box: (0, 0, 0, 0), geom: None, borders: crate::windrag::Borders::DEFAULT }
    }

    /// A new text in the open window (0x738F00 with a help window open).
    pub fn set_text(&mut self, text: String) {
        self.text = text;
    }

    /// 0x589D80: wrap width, client width and the lines.
    pub fn layout(&self, art: &Art) -> (i32, i32, Vec<String>) {
        let line = crate::msgbox::line_height(&art.font);
        let mut w = 0xB4;
        loop {
            let lines = crate::gfx::flow_lines(art, &self.text, w + 0x14);
            if line * lines.len() as i32 <= 6 * line || w > 2000 {
                return (w + 0x14, w + 0x1C, lines);
            }
            w += 0x14;
        }
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art) {
        let line = crate::msgbox::line_height(&art.font);
        let (_, cw, mut lines) = self.layout(art);
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        let ch = (line * lines.len() as i32).max(line);
        use crate::winframe::{LEFT, TOP};
        let g = self.geom.get_or_insert_with(|| crate::windrag::Geom::new(AT.0, AT.1, OPEN_SIZE.0, OPEN_SIZE.1, (f.w, f.h)));
        (g.w, g.h) = (cw, ch);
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
        for (i, l) in lines.iter().enumerate() {
            f.text(art, x + 4, y + line * i as i32, l);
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
