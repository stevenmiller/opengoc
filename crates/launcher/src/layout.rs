// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher windows' layouts: a plain rectangle for every control, from the client size and the DPI.
//!
//! Every control lies on the sheet of paper of the desk picture ([`crate::desk`]). Pure (no Win32), so the sizes
//! are unit tested: nothing leaves the sheet and the lists keep a usable height at the smallest window sizes.

use crate::desk::{Desk, MAIN, MODS};

/// A control's place in the client area (physical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
}

/// The simple launcher: first and smallest client size (logical pixels at 96 dpi).
pub const SIMPLE_W: i32 = 860;
pub const SIMPLE_H: i32 = 600;
pub const SIMPLE_MIN_W: i32 = 700;
pub const SIMPLE_MIN_H: i32 = 480;
/// The mods window: first and smallest client size.
pub const START_W: i32 = 1000;
pub const START_H: i32 = 800;
pub const MIN_W: i32 = 820;
pub const MIN_H: i32 = 620;
/// How many setting rows exist as controls (the built-in mods declare at most three; more than this are not
/// reachable from the launcher and the in-game Ctrl+M screen still shows them).
pub const SETTING_ROWS: usize = 4;
/// The sheet widths the two launchers' controls need.
const SIMPLE_PAPER: i32 = 591;
const MODS_PAPER: i32 = 731;

/// Logical pixel to physical pixel.
fn scaler(dpi: u32) -> impl Fn(i32) -> i32 {
    move |n| ((i64::from(n) * i64::from(dpi.max(48)) + 48) / 96) as i32
}

/// The OpenGOC title, centred over the sheet (no width when a small window has no room for it).
fn title_over(desk: &Desk) -> Rect {
    let full = (99.0 * desk.scale()).round() as i32;
    let h = full.min(desk.paper.y * 7 / 10);
    if h * 3 < full {
        return Rect::default();
    }
    let w = h * 494 / 187;
    Rect { x: desk.paper.x + (desk.paper.w - w) / 2, y: (desk.paper.y - h) / 2, w, h }
}

/// The simple launcher's controls, with the drawn headings and the lines under them.
#[derive(Debug, Clone, PartialEq)]
pub struct SimpleLayout {
    pub desk: Desk,
    pub title: Rect,
    pub headings: [(&'static str, Rect); 3],
    pub rules: [Rect; 4],
    pub dir_label: Rect,
    pub dir_edit: Rect,
    pub dir_browse: Rect,
    pub save_label: Rect,
    pub save_edit: Rect,
    pub save_browse: Rect,
    pub save_reset: Rect,
    pub status: Rect,
    pub view_label: Rect,
    pub view_combo: Rect,
    pub ui_scale_label: Rect,
    pub ui_scale_combo: Rect,
    pub sharp_text: Rect,
    pub original_bugs: Rect,
    pub close_after: Rect,
    pub check_updates: Rect,
    pub debug_info: Rect,
    pub debug_warning: Rect,
    pub debug_help: Rect,
    pub update_line: Rect,
    pub update_button: Rect,
    pub advanced: Rect,
    pub fix_summary: Rect,
    pub play: Rect,
}

impl SimpleLayout {
    /// Every control (`name`, rect), for the tests.
    pub fn rects(&self) -> Vec<(&'static str, Rect)> {
        vec![
            ("dir_label", self.dir_label),
            ("dir_edit", self.dir_edit),
            ("dir_browse", self.dir_browse),
            ("save_label", self.save_label),
            ("save_edit", self.save_edit),
            ("save_browse", self.save_browse),
            ("save_reset", self.save_reset),
            ("status", self.status),
            ("view_label", self.view_label),
            ("view_combo", self.view_combo),
            ("ui_scale_label", self.ui_scale_label),
            ("ui_scale_combo", self.ui_scale_combo),
            ("sharp_text", self.sharp_text),
            ("original_bugs", self.original_bugs),
            ("close_after", self.close_after),
            ("check_updates", self.check_updates),
            ("debug_info", self.debug_info),
            ("debug_warning", self.debug_warning),
            ("debug_help", self.debug_help),
            ("update_line", self.update_line),
            ("update_button", self.update_button),
            ("advanced", self.advanced),
            ("fix_summary", self.fix_summary),
            ("play", self.play),
        ]
    }
}

/// Lays out the simple launcher for a client of `w` x `h` physical pixels at `dpi` (96 = 100 %). A client below the
/// minimum is laid out as the minimum, so nothing collapses while a window is being created.
pub fn simple_layout(w: i32, h: i32, dpi: u32) -> SimpleLayout {
    let s = scaler(dpi);
    let desk = Desk::new(MAIN, w.max(s(SIMPLE_MIN_W)), h.max(s(SIMPLE_MIN_H)), dpi, SIMPLE_PAPER, false);
    let paper = desk.paper;
    // One block of controls in the middle of the sheet, however large the window is.
    let (cw, ch) = ((paper.w - s(40)).min(s(720)), s(390));
    let (x, y) = (paper.x + (paper.w - cw) / 2, paper.y + (paper.h - ch) / 2);
    let right = x + cw;
    let at = |dx: i32, dy: i32, w: i32, h: i32| Rect { x: x + s(dx), y: y + s(dy), w: s(w), h: s(h) };
    let wide = |dy: i32, h: i32| Rect { x, y: y + s(dy), w: cw, h };
    let from_right = |dy: i32, w: i32, h: i32| Rect { x: right - s(w), y: y + s(dy), w: s(w), h: s(h) };
    let dir_browse = from_right(26, 90, 28);
    let save_reset = from_right(59, 128, 28);
    let save_browse = Rect { x: save_reset.x - s(96), ..from_right(59, 90, 28) };
    let view_combo = at(74, 156, 150, 28);
    let ui_scale_label = at(242, 160, 64, 20);
    let half = 226;
    let update_button = from_right(249, 108, 28);
    let update_line = at(half, 253, 0, 20);
    SimpleLayout {
        title: title_over(&desk),
        headings: [("Your game", wide(0, s(18))), ("Display", wide(128, s(18))), ("Options", wide(196, s(18)))],
        rules: [wide(20, 1.max(s(1))), wide(148, 1.max(s(1))), wide(216, 1.max(s(1))), wide(329, 1.max(s(1)))],
        dir_label: at(0, 30, 108, 20),
        dir_edit: Rect { w: dir_browse.x - s(120) - x, ..at(112, 26, 0, 28) },
        dir_browse,
        save_label: at(0, 63, 108, 20),
        save_edit: Rect { w: save_browse.x - s(120) - x, ..at(112, 59, 0, 28) },
        save_browse,
        save_reset,
        status: wide(90, s(36)),
        view_label: at(0, 160, 74, 20),
        view_combo,
        ui_scale_label,
        ui_scale_combo: at(308, 156, 80, 28),
        sharp_text: at(410, 159, 130, 22),
        original_bugs: at(0, 224, 220, 22),
        close_after: at(half, 224, 260, 22),
        check_updates: at(0, 252, 220, 22),
        debug_info: at(0, 280, 134, 22),
        debug_warning: Rect { w: cw - s(140), ..at(140, 282, 0, 20) },
        debug_help: wide(305, s(20)),
        update_line: Rect { w: update_button.x - s(6) - update_line.x, ..update_line },
        update_button,
        advanced: at(0, 347, 122, 34),
        fix_summary: Rect { w: right - s(196) - s(10) - x - s(134), ..at(134, 354, 0, 20) },
        play: from_right(338, 196, 52),
        desk,
    }
}

/// The mods window's controls.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub desk: Desk,
    pub title: Rect,
    pub profile_label: Rect,
    pub profile_combo: Rect,
    pub profile_name: Rect,
    pub profile_new: Rect,
    pub profile_rename: Rect,
    pub profile_delete: Rect,
    pub profile_reset: Rect,
    pub profile_export: Rect,
    pub profile_import: Rect,
    pub list: Rect,
    pub up: Rect,
    pub down: Rect,
    pub settings_label: Rect,
    pub setting_rows: Vec<Rect>,
    pub hint: Rect,
    pub view_label: Rect,
    pub view_combo: Rect,
    /// The hi-res view's UI scale (1x / 2x), beside the view size.
    pub ui_scale_combo: Rect,
    /// **Sharp text**, at the end of the view row.
    pub sharp_text: Rect,
    pub dir_label: Rect,
    pub dir_edit: Rect,
    pub dir_browse: Rect,
    pub save_label: Rect,
    pub save_edit: Rect,
    pub save_browse: Rect,
    pub save_reset: Rect,
    pub prog_label: Rect,
    pub prog_edit: Rect,
    pub prog_browse: Rect,
    pub status: Rect,
    pub check_updates: Rect,
    pub update_line: Rect,
    pub update_button: Rect,
    /// **Advanced...**: opens the Individual fixes page (right end of the update row).
    pub advanced: Rect,
    /// The fix selection in a few words ("Fixes: Custom (3 changed)"), left of Advanced.
    pub fix_summary: Rect,
    pub close_after: Rect,
    pub original_bugs: Rect,
    pub play_vanilla: Rect,
    pub play: Rect,
}

impl Layout {
    /// Every control in one list (`name`, rect), for the tests and for the Win32 sizing pass.
    pub fn rects(&self) -> Vec<(&'static str, Rect)> {
        let mut v = vec![
            ("profile_label", self.profile_label),
            ("profile_combo", self.profile_combo),
            ("profile_name", self.profile_name),
            ("profile_new", self.profile_new),
            ("profile_rename", self.profile_rename),
            ("profile_delete", self.profile_delete),
            ("profile_reset", self.profile_reset),
            ("profile_export", self.profile_export),
            ("profile_import", self.profile_import),
            ("list", self.list),
            ("up", self.up),
            ("down", self.down),
            ("settings_label", self.settings_label),
            ("hint", self.hint),
            ("view_label", self.view_label),
            ("view_combo", self.view_combo),
            ("ui_scale_combo", self.ui_scale_combo),
            ("sharp_text", self.sharp_text),
            ("dir_label", self.dir_label),
            ("dir_edit", self.dir_edit),
            ("dir_browse", self.dir_browse),
            ("save_label", self.save_label),
            ("save_edit", self.save_edit),
            ("save_browse", self.save_browse),
            ("save_reset", self.save_reset),
            ("prog_label", self.prog_label),
            ("prog_edit", self.prog_edit),
            ("prog_browse", self.prog_browse),
            ("status", self.status),
            ("check_updates", self.check_updates),
            ("update_line", self.update_line),
            ("update_button", self.update_button),
            ("advanced", self.advanced),
            ("fix_summary", self.fix_summary),
            ("close_after", self.close_after),
            ("original_bugs", self.original_bugs),
            ("play_vanilla", self.play_vanilla),
            ("play", self.play),
        ];
        for r in &self.setting_rows {
            v.push(("setting_row", *r));
        }
        v
    }
}

/// Lays out the mods window for a client of `w` x `h` physical pixels at `dpi` (below the minimum it is laid out as
/// the minimum).
pub fn layout(w: i32, h: i32, dpi: u32) -> Layout {
    let s = scaler(dpi);
    let desk = Desk::new(MODS, w.max(s(MIN_W)), h.max(s(MIN_H)), dpi, MODS_PAPER, false);
    let paper = desk.paper;
    let cw = paper.w - s(34);
    let (x, right) = (paper.x + s(17), paper.x + s(17) + cw);
    let (top, bottom) = (paper.y + s(12), paper.bottom() - s(13));
    let up_from = |dy: i32| bottom - s(dy);

    // The profile row.
    let mut at = x;
    let mut next = |w: i32, gap: i32| {
        let r = Rect { x: at, y: top, w: s(w), h: s(28) };
        at = r.right() + s(gap);
        r
    };
    let profile_label = next(52, 0);
    let profile_label = Rect { y: top + s(4), h: s(20), ..profile_label };
    let profile_combo = next(128, 6);
    let profile_name = next(104, 6);
    let profile_new = next(48, 5);
    let profile_rename = next(70, 5);
    let profile_delete = next(62, 5);
    let profile_reset = next(68, 5);
    let profile_export = next(64, 5);
    let profile_import = next(64, 0);

    // The bottom rows, from the bottom up.
    let play = Rect { x: right - s(196), y: up_from(48), w: s(196), h: s(48) };
    let play_vanilla = Rect { x: play.x - s(10) - s(176), y: up_from(41), w: s(176), h: s(34) };
    let close_after = Rect { x, y: up_from(49), w: s(230), h: s(22) };
    let original_bugs = Rect { x, y: up_from(23), w: s(200), h: s(22) };
    let status = Rect { x, y: up_from(85), w: cw, h: s(35) };
    let row = |dy: i32, dx: i32, w: i32| Rect { x: x + s(dx), y: up_from(dy), w: s(w), h: s(28) };
    let text = |dy: i32, dx: i32, w: i32| Rect { x: x + s(dx), y: up_from(dy) + s(4), w: s(w), h: s(20) };
    let update_line = text(114, 0, 214);
    let update_button = row(114, 220, 112);
    let advanced = Rect { x: right - s(120), ..row(114, 0, 120) };
    let fix_summary = Rect { x: advanced.x - s(10) - s(205), ..text(114, 0, 205) };
    let browse = |dy: i32| Rect { x: right - s(90), ..row(dy, 0, 90) };
    let field = |dy: i32| Rect { w: right - s(100) - x - s(148), ..row(dy, 148, 0) };
    let save_reset = Rect { x: right - s(128), ..row(148, 0, 128) };
    let save_browse = Rect { x: save_reset.x - s(96), ..browse(148) };
    let view_combo = row(250, 148, 130);
    let ui_scale_combo = row(250, 286, 76);
    let sharp_text = Rect { y: up_from(250) + s(3), h: s(22), ..row(250, 378, 100) };
    let check_updates = Rect { x: sharp_text.right() + s(6), w: s(212), ..sharp_text };
    let hint = Rect { x, y: up_from(293), w: cw, h: s(38) };
    let cell = (cw - s(12)) / 2;
    let setting_rows: Vec<Rect> = (0..SETTING_ROWS as i32)
        .map(|i| Rect { x: x + (i % 2) * (cell + s(12)), y: up_from(356) + (i / 2) * s(31), w: cell, h: s(28) })
        .collect();
    let settings_label = Rect { x, y: up_from(380), w: cw, h: s(20) };

    // The list fills what is left, with Move up / Move down beside it.
    let list_y = top + s(34);
    let up = Rect { x: right - s(92), y: list_y, w: s(92), h: s(30) };
    let down = Rect { y: up.bottom() + s(6), ..up };
    let list = Rect { x, y: list_y, w: up.x - s(8) - x, h: settings_label.y - s(6) - list_y };

    Layout {
        title: title_over(&desk),
        profile_label,
        profile_combo,
        profile_name,
        profile_new,
        profile_rename,
        profile_delete,
        profile_reset,
        profile_export,
        profile_import,
        list,
        up,
        down,
        settings_label,
        setting_rows,
        hint,
        view_label: text(250, 0, 144),
        view_combo,
        ui_scale_combo,
        sharp_text,
        dir_label: text(216, 0, 146),
        dir_edit: field(216),
        dir_browse: browse(216),
        prog_label: text(182, 0, 146),
        prog_edit: field(182),
        prog_browse: browse(182),
        save_label: text(148, 0, 146),
        save_edit: Rect { w: save_browse.x - s(8) - field(148).x, ..field(148) },
        save_browse,
        save_reset,
        status,
        check_updates,
        update_line,
        update_button,
        advanced,
        fix_summary,
        close_after,
        original_bugs,
        play_vanilla,
        play,
        desk,
    }
}

/// The three parts of one settings row: the label, the choice list (or number field) and the check box (one of the
/// last two is shown at a time).
pub fn setting_parts(band: Rect, dpi: u32) -> (Rect, Rect, Rect) {
    let s = scaler(dpi);
    let label = Rect { x: band.x + s(10), y: band.y + s(4), w: s(116), h: s(20) };
    let rest = band.right() - label.right() - s(6);
    let choice = Rect { x: label.right() + s(6), y: band.y, w: rest.min(s(150)), h: band.h };
    let check = Rect { x: choice.x, y: band.y + s(3), w: rest, h: s(22) };
    (label, choice, check)
}

/// The Individual fixes window: first and smallest client size (logical pixels at 96 dpi).
pub const FIXES_W: i32 = 980;
pub const FIXES_H: i32 = 700;
pub const FIXES_MIN_W: i32 = 820;
pub const FIXES_MIN_H: i32 = 560;

/// The Individual fixes window's controls.
#[derive(Debug, Clone, PartialEq)]
pub struct FixesLayout {
    pub desk: Desk,
    /// Whether the selection matches the recommended set, or how many fixes differ.
    pub summary: Rect,
    /// Two lines of help.
    pub help: Rect,
    pub original: Rect,
    pub only_changed: Rect,
    pub reset: Rect,
    pub list: Rect,
    pub close: Rect,
    pub fixes_tab: Rect,
    pub extras_tab: Rect,
    /// The list's column widths: fix (check box, id or area heading), what it changes, recommended.
    pub columns: [i32; 3],
}

impl FixesLayout {
    pub fn rects(&self) -> Vec<(&'static str, Rect)> {
        vec![
            ("summary", self.summary),
            ("help", self.help),
            ("original", self.original),
            ("only_changed", self.only_changed),
            ("reset", self.reset),
            ("list", self.list),
            ("close", self.close),
            ("fixes_tab", self.fixes_tab),
            ("extras_tab", self.extras_tab),
        ]
    }
}

/// Lays out the Individual fixes window for a client of `w` x `h` physical pixels at `dpi` (below the minimum it is
/// laid out as the minimum, like the main window).
pub fn fixes_layout(w: i32, h: i32, dpi: u32) -> FixesLayout {
    let s = scaler(dpi);
    let desk = Desk::new(MODS, w.max(s(FIXES_MIN_W)), h.max(s(FIXES_MIN_H)), dpi, MODS_PAPER, true);
    let paper = desk.paper;
    let (x, cw) = (paper.x + s(18), paper.w - s(36));
    let (top, bottom) = (paper.y + s(12), paper.bottom() - s(12));
    let fixes_tab = Rect { x, y: top, w: s(156), h: s(30) };
    let extras_tab = Rect { x: fixes_tab.right() + s(6), w: s(112), ..fixes_tab };
    let summary = Rect { x: extras_tab.right() + s(16), y: top + s(4), w: x + cw - extras_tab.right() - s(16), h: s(22) };
    let help = Rect { x, y: fixes_tab.bottom() + s(6), w: cw, h: s(38) };
    let reset = Rect { x: x + cw - s(190), y: help.bottom() + s(6), w: s(190), h: s(30) };
    let original = Rect { x, y: reset.y + s(4), w: s(190), h: s(22) };
    let only_changed = Rect { x: original.right() + s(16), ..original };
    let close = Rect { x: x + cw - s(110), y: bottom - s(32), w: s(110), h: s(32) };
    let list_y = reset.bottom() + s(8);
    let list = Rect { x, y: list_y, w: cw, h: close.y - s(10) - list_y };
    let (first, last) = (s(172), s(120));
    // the middle column takes the rest, less the vertical scroll bar and the borders
    let middle = (list.w - first - last - s(26)).max(s(300));
    FixesLayout { desk, summary, help, original, only_changed, reset, list, close, fixes_tab, extras_tab, columns: [first, middle, last] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DPIS: [u32; 5] = [96, 120, 144, 168, 192];

    fn physical(n: i32, dpi: u32) -> i32 {
        (i64::from(n) * i64::from(dpi) / 96) as i32
    }

    /// Every control has a size and lies on the sheet, and no two share a pixel.
    fn check(what: &str, paper: Rect, client: Rect, rects: &[(&'static str, Rect)]) {
        assert!(client.contains(&paper), "{what}: the sheet {paper:?} leaves {client:?}");
        for (i, (name, r)) in rects.iter().enumerate() {
            assert!(r.w > 0 && r.h > 0, "{what}: {name} has no size: {r:?}");
            assert!(paper.contains(r), "{what}: {name} is off the sheet: {r:?} on {paper:?}");
            for (other, o) in &rects[i + 1..] {
                let apart = r.right() <= o.x || o.right() <= r.x || r.bottom() <= o.y || o.bottom() <= r.y;
                assert!(apart, "{what}: {name} {r:?} covers {other} {o:?}");
            }
        }
    }

    #[test]
    fn the_simple_launcher_fits_its_sheet_at_every_size() {
        for dpi in DPIS {
            for (w, h) in [(SIMPLE_MIN_W, SIMPLE_MIN_H), (SIMPLE_W, SIMPLE_H), (SIMPLE_W, 500), (SIMPLE_MIN_W, 900), (1920, 1040), (2560, 700)] {
                let (d, e) = (physical(w, dpi), physical(h, dpi));
                let l = simple_layout(d, e, dpi);
                let what = format!("simple {w}x{h} at {dpi} dpi");
                check(&what, l.desk.paper, Rect { x: 0, y: 0, w: d, h: e }, &l.rects());
                for (name, r) in l.headings {
                    assert!(l.desk.paper.contains(&r), "{what}: heading {name}");
                }
                assert!(l.dir_edit.w >= physical(300, dpi) && l.fix_summary.w >= physical(190, dpi));
                assert!(l.update_line.w >= physical(207, dpi), "{what}: the update line keeps room for its text");
                assert!(l.title.bottom() <= l.desk.paper.y);
            }
        }
    }

    #[test]
    fn the_mods_window_fits_its_sheet_at_every_size() {
        for dpi in DPIS {
            for (w, h) in [(MIN_W, MIN_H), (START_W, START_H), (START_W, 650), (MIN_W, 900), (1200, 900), (1920, 1040), (2560, 700)] {
                let (d, e) = (physical(w, dpi), physical(h, dpi));
                let l = layout(d, e, dpi);
                let what = format!("mods {w}x{h} at {dpi} dpi");
                check(&what, l.desk.paper, Rect { x: 0, y: 0, w: d, h: e }, &l.rects());
                assert!(l.list.h >= physical(100, dpi), "{what}: the list keeps a usable height, {}", l.list.h);
                for r in &l.setting_rows {
                    let (label, choice, check) = setting_parts(*r, dpi);
                    assert!(label.right() <= choice.x && label.right() <= check.x);
                    assert!(r.contains(&choice) && r.contains(&check));
                    assert!(check.w >= physical(190, dpi), "{what}: a setting's check box keeps room for its text");
                }
            }
        }
    }

    #[test]
    fn a_too_small_client_is_laid_out_at_the_minimum() {
        assert_eq!(layout(200, 200, 96), layout(MIN_W, MIN_H, 96));
        assert_eq!(simple_layout(200, 200, 96), simple_layout(SIMPLE_MIN_W, SIMPLE_MIN_H, 96));
        assert_eq!(fixes_layout(100, 100, 96), fixes_layout(FIXES_MIN_W, FIXES_MIN_H, 96));
    }

    #[test]
    fn the_fixes_window_fits_and_its_list_is_usable() {
        for dpi in DPIS {
            for (w, h) in [(FIXES_MIN_W, FIXES_MIN_H), (FIXES_W, FIXES_H), (1200, 800), (1920, 1040)] {
                let (d, e) = (physical(w, dpi), physical(h, dpi));
                let l = fixes_layout(d, e, dpi);
                check(&format!("fixes {w}x{h} at {dpi} dpi"), l.desk.paper, Rect { x: 0, y: 0, w: d, h: e }, &l.rects());
                assert!(l.summary.w >= physical(350, dpi), "room for the change count");
                assert!(l.columns.iter().sum::<i32>() <= l.list.w, "the columns fit the list at {dpi} dpi");
                assert!(l.list.h >= physical(200, dpi), "the list keeps a usable height");
            }
        }
    }
}
