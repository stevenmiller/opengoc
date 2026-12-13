// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher window's layout: a plain rectangle for every control, from the client size and the DPI.
//!
//! Pure (no Win32), so the sizes are unit tested: nothing sits outside the client area and the list keeps
//! a usable height at the minimum window size. The window cannot be made smaller than [`MIN_W`] ×
//! [`MIN_H`] logical pixels.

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

/// The smallest client width the window allows (logical pixels at 96 dpi).
pub const MIN_W: i32 = 760;
/// The smallest client height the window allows.
pub const MIN_H: i32 = 670;
/// How many setting rows exist as controls (the built-in mods declare at most two; more than this are not
/// reachable from the launcher and the in-game Ctrl+M screen still shows them).
pub const SETTING_ROWS: usize = 4;

/// Every control's rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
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
    pub dir_label: Rect,
    pub dir_edit: Rect,
    pub dir_browse: Rect,
    pub prog_label: Rect,
    pub prog_edit: Rect,
    pub prog_browse: Rect,
    pub status: Rect,
    pub check_updates: Rect,
    pub update_line: Rect,
    pub update_button: Rect,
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
            ("dir_label", self.dir_label),
            ("dir_edit", self.dir_edit),
            ("dir_browse", self.dir_browse),
            ("prog_label", self.prog_label),
            ("prog_edit", self.prog_edit),
            ("prog_browse", self.prog_browse),
            ("status", self.status),
            ("check_updates", self.check_updates),
            ("update_line", self.update_line),
            ("update_button", self.update_button),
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

/// Lays the controls out for a client area of `w` × `h` physical pixels on a monitor with `dpi`
/// (96 = 100 %). Sizes below the minimum are laid out as if the window were the minimum, so nothing
/// collapses while a window is being created.
pub fn layout(w: i32, h: i32, dpi: u32) -> Layout {
    // Logical pixel → physical pixel.
    let s = |n: i32| -> i32 { ((i64::from(n) * i64::from(dpi.max(48)) + 48) / 96) as i32 };
    let (w, h) = (w.max(s(MIN_W)), h.max(s(MIN_H)));
    let (m, gap, row, btn) = (s(10), s(6), s(24), s(30));

    // Profile band: label, the profile list, the name field and the three profile buttons.
    let profile_label = Rect { x: m, y: m, w: s(52), h: row };
    let profile_combo = Rect { x: profile_label.right() + gap, y: m, w: s(140), h: row };
    let profile_name = Rect { x: profile_combo.right() + gap, y: m, w: s(110), h: row };
    let profile_new = Rect { x: profile_name.right() + gap, y: m, w: s(48), h: btn };
    let profile_rename = Rect { x: profile_new.right() + gap, y: m, w: s(58), h: btn };
    let profile_delete = Rect { x: profile_rename.right() + gap, y: m, w: s(58), h: btn };
    let profile_reset = Rect { x: profile_delete.right() + gap, y: m, w: s(78), h: btn };
    let profile_export = Rect { x: profile_reset.right() + gap, y: m, w: s(64), h: btn };
    let profile_import = Rect { x: profile_export.right() + gap, y: m, w: s(64), h: btn };

    // The bottom band, from the bottom up.
    let play = Rect { x: w - m - s(180), y: h - m - btn, w: s(180), h: btn };
    let play_vanilla = Rect { x: play.x - gap - s(170), y: play.y, w: s(170), h: btn };
    let close_after = Rect { x: m, y: play.y + (btn - row) / 2, w: s(204), h: row };
    let original_bugs = Rect {
        x: close_after.right() + gap,
        y: close_after.y,
        w: (play_vanilla.x - gap - close_after.right() - gap).max(s(110)),
        h: row,
    };
    let status = Rect { x: m, y: play.y - gap - s(20), w: w - 2 * m, h: s(20) };

    let update_line = Rect { x: m, y: status.y - gap - row, w: s(280), h: row };
    let update_button = Rect { x: update_line.right() + gap, y: update_line.y, w: s(120), h: row };
    let prog_label = Rect { x: m, y: update_line.y - gap - row, w: s(150), h: row };
    let prog_edit = Rect { x: prog_label.right() + gap, y: prog_label.y, w: 0, h: row };
    let prog_browse = Rect { x: w - m - s(90), y: prog_label.y, w: s(90), h: btn };
    let prog_edit = Rect { w: (prog_browse.x - gap - prog_edit.x).max(s(120)), ..prog_edit };

    let dir_label = Rect { x: m, y: prog_label.y - gap - row, w: s(150), h: row };
    let dir_edit = Rect { x: dir_label.right() + gap, y: dir_label.y, w: 0, h: row };
    let dir_browse = Rect { x: w - m - s(90), y: dir_label.y, w: s(90), h: btn };
    let dir_edit = Rect { w: (dir_browse.x - gap - dir_edit.x).max(s(120)), ..dir_edit };

    // The view-size choice, directly under the game folder it belongs with (label + combo; a custom size is
    // typed into the combo's edit field and validated by `settings::valid_view_size`).
    let view_label = Rect { x: m, y: dir_label.y - gap - row, w: s(150), h: row };
    let view_combo = Rect { x: view_label.right() + gap, y: view_label.y, w: s(170), h: row };
    let ui_scale_combo = Rect { x: view_combo.right() + gap, y: view_combo.y, w: s(70), h: row };
    let check_updates = Rect { x: ui_scale_combo.right() + gap, y: view_combo.y, w: s(230), h: row };

    let hint = Rect { x: m, y: view_label.y - gap - s(30), w: w - 2 * m, h: s(30) };

    // The settings band, above the hint.
    let rows_h = SETTING_ROWS as i32 * (row + gap);
    let settings_label = Rect { x: m, y: hint.y - gap - rows_h - s(18), w: w - 2 * m, h: s(18) };
    let setting_rows: Vec<Rect> = (0..SETTING_ROWS)
        .map(|i| Rect { x: m, y: settings_label.bottom() + gap + i as i32 * (row + gap), w: w - 2 * m, h: row })
        .collect();

    // The list fills what is left of the middle, with Up / Down beside it.
    let list_y = profile_combo.y + row + 2 * gap;
    let list_bottom = (settings_label.y - 2 * gap).max(list_y + s(60));
    let up = Rect { x: w - m - s(86), y: list_y, w: s(86), h: btn };
    let down = Rect { x: up.x, y: up.bottom() + gap, w: up.w, h: btn };
    let list = Rect { x: m, y: list_y, w: (up.x - gap - m).max(s(300)), h: (list_bottom - list_y).max(s(60)) };

    Layout {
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
        view_label,
        view_combo,
        ui_scale_combo,
        dir_label,
        dir_edit,
        dir_browse,
        prog_label,
        prog_edit,
        prog_browse,
        status,
        check_updates,
        update_line,
        update_button,
        close_after,
        original_bugs,
        play_vanilla,
        play,
    }
}

/// The three parts of one settings row: the label, the choice list and the check box (the two controls
/// are shown one at a time).
pub fn setting_parts(band: Rect, dpi: u32) -> (Rect, Rect, Rect) {
    let s = |n: i32| -> i32 { ((i64::from(n) * i64::from(dpi.max(48)) + 48) / 96) as i32 };
    let label = Rect { x: band.x + s(16), y: band.y, w: s(150), h: band.h };
    let choice = Rect { x: label.right() + s(6), y: band.y, w: band.w.min(s(240)), h: band.h };
    let check = Rect { x: label.right() + s(6), y: band.y, w: band.w.min(s(260)), h: band.h };
    (label, choice, check)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_fits_the_client_and_nothing_collides() {
        for dpi in [96u32, 120, 144, 192] {
            for (w, h) in [(760, 670), (900, 700), (1200, 900), (1920, 1080)] {
                let d = ((w as i64 * dpi as i64) / 96) as i32;
                let e = ((h as i64 * dpi as i64) / 96) as i32;
                let l = layout(d, e, dpi);
                let client = Rect { x: 0, y: 0, w: d, h: e };
                for (name, r) in l.rects() {
                    assert!(r.w > 0 && r.h > 0, "{name} at {dpi} dpi has no size: {r:?}");
                    assert!(client.contains(&r), "{name} at {dpi} dpi is outside the client: {r:?} in {client:?}");
                }
                // The list is between the profile band and the settings band, and Up / Down sit beside it.
                assert!(l.list.y > l.profile_combo.y);
                assert!(l.list.bottom() <= l.settings_label.y);
                assert!(l.up.x >= l.list.right());
                assert!(l.down.bottom() <= l.list.bottom() + 1);
                // The bottom buttons do not overlap each other or the checkbox.
                assert!(l.play_vanilla.right() <= l.play.x);
                assert!(l.close_after.right() <= l.original_bugs.x);
                assert!(l.original_bugs.right() <= l.play_vanilla.x);
                assert!(l.ui_scale_combo.right() <= l.check_updates.x);
                assert!(l.update_line.right() <= l.update_button.x);
                assert!(l.update_button.bottom() <= l.status.y);
                assert!(l.profile_delete.right() <= l.profile_reset.x);
                assert!(l.profile_reset.right() <= l.profile_export.x);
                assert!(l.profile_export.right() <= l.profile_import.x);
                // The settings rows are inside the band between label and hint.
                for r in &l.setting_rows {
                    assert!(r.y >= l.settings_label.bottom());
                    assert!(r.bottom() <= l.hint.y);
                }
                let (label, choice, check) = setting_parts(l.setting_rows[0], dpi);
                assert!(label.right() <= choice.x && label.right() <= check.x);
                assert!(choice.right() <= l.setting_rows[0].right());
                assert!(check.right() <= l.setting_rows[0].right());
            }
        }
    }

    #[test]
    fn a_too_small_client_is_laid_out_at_the_minimum() {
        let small = layout(200, 200, 96);
        let min = layout(MIN_W, MIN_H, 96);
        assert_eq!(small, min, "a window smaller than the minimum lays out like the minimum");
    }
}
