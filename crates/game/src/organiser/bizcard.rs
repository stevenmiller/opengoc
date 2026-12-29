// SPDX-License-Identifier: GPL-3.0-or-later
//! Set up business, job card class 2 (run 34 piece W; docs/systems/ui.md the set-up-business action). The card has no target
//! list: `Org_jobcard_open` 0x5B1D70 case 2 clears the selection (0x5B6F20 a location prompt), sets `+0x314D` (no
//! location yet) and opens the **business type panel** (organiser `+0x33F0`, drawn on the clipboard's records):
//!
//! - 0x541260 / 0x541280: five category lists of 12-byte entries (record, type, group byte `+8`, size byte `+9`;
//!   0x541400 counts, 0x541510 fills, then a `strcmp` qsort by name, 0x541860): 0 the legal types `0..game +0x99C`
//!   (group 3), 1 the types from `+0x9C0` (`+0x9A0` of them, not 0x7C / 0x8B; group 3) and the record `+0x9C8`
//!   (type 0, group 6), 2 the records from `+0x9D8` (`+0x9B8`, group 9), 3 the record `+0x9D0` (type 0, group 7),
//!   each with Size `+0x40` <= `+0x3148`; 4 (only with `+0x314C`) the 15 illegal types (group 2, size byte 1).
//!   `+0x3148` / `+0x314C` come from 0x5AB220: the largest lot grid with a tile, a centre lot (targets.rs
//!   [`Lots::max_size`](super::targets::Lots::max_size)).
//! - 0x5419A0 disables the empty categories, 0x5419F0 with category −1 takes the first enabled one (none: the panel
//!   closes); a tab press (zones 0x318..0x31C, 0x5423C0) another one; rows (0x541FA0): 11 names from the top
//!   `+0x347C`, page up / down (zones 0xAE / 0xAF, ±11 on the release, 0x5420B0) disabled at the ends, the chosen
//!   row (state 2) and the row under the mouse (1).
//! - A row press (zones 0xB0..0xBA) → 0x542540: the selectable grid `+0x2E08` = the lot grid of the entry's size
//!   (0x5AAE30: 1 / 3 / 8 / 9; an illegal business the centre lots; other sizes every tile, 0x411F60), then with a
//!   location already chosen the selection AND that grid and 0x5B82F0, and the map windows' select mode 6 with the
//!   entry's size as the sub-kind (command 0x2000, `param[10]`); the front panel closes.
//! - **Select mode 6**: the Rooftop window's hover rectangle 0x756790 (the flash rectangle `+0x140..+0x14C`, shown
//!   while the hovered tile fits; for size 8, the window's sub-kind `+0x1BC`, the draw 0x756FE0 adds a second one
//!   20 pixels inside, `Roof::sub_kind`) and press 0x756A60 (the selection = the hovered footprint), the City Plan's block
//!   press (0x4ED9B0 mode 6: a block whose selectable tile count is not the size zooms the Rooftop View onto it,
//!   sizes 8 / 9 never; else 0x4EDEE0 / 0x4EE080 select the footprint), then message 0x12 → **0x5B82F0**: no
//!   selection → the set-up-business action / a location prompt, `+0x314D` set; else row 2 the entry's name (0x541D20 by
//!   group / type), the price of the selection's mean cell vt `+0xD4(group, type)` "Cost $%i", the cost panel, and for
//!   an illegal business **its front** (0x69DAB0 on that cell): our buildings among the eight neighbours; none →
//!   0x5B8B90(0) (the selection goes again); one (or only one unlinked kind-3 / 9 among several) → that one
//!   (the lowest set direction bit), "Behind %s"; else the **front panel** (`+0x34D8`, `+0x3160` until chosen: rows =
//!   the candidates' names, 8 direction buttons (zones 201..208), OK 199 / Cancel 200, a size-3 building's three
//!   directions go together, 0x69E110 / 0x69DF70).
//! - Confirm 0x5B8DC0 case 2: order type 9 at the mean cell, report `+0x44` group, `+0x45` type, `+0x46` / `+0x48`
//!   the front, `+0x1C` the price (sim `OrderCard::f_48` / `f_49` / `pos_4a`).
//!
//! - The panel's **edit box** (run 73 l): 0x5424B0(1) makes it (`+0x3488`, 0x62A1D0 from the clipboard's record
//!   `+0x1F6`: the clipboard's box place, 24 characters) and gives it the focus when no other edit box has it
//!   (0x5FBB70, `DAT_007B3B80`); a tab change empties it (0x5419F0: 0x5FB5F0("")). Its event 9 (a changed text, the
//!   organiser's message handler 0x5FF120 case 9) runs **0x541B90**: the text with its trailing spaces cut (never the first
//!   character); empty: nothing chosen (`+0x348C` = 0); else 0x5418D0, the clipboard's binary search with
//!   `strncmp(typed, name, strlen(typed))` (case-sensitive) and the same walk back that stops at index 1 (GU18);
//!   found: top = chosen = the entry, top at most count - 11, the entry chosen, then 0x541FA0 and **0x542540** as a
//!   row press; not found: nothing chosen. Enter drops the focus (0x5FAAF0), a click on the box gives it back.
//! - Its keys (0x5420B0, key table 0x8FCC10 while the organiser is hovered, `+0xC`): Down 0xD0 chosen + 1 (the top
//!   + 1 once it passes the last row, top at most count - 11), PgDn 0xD1 top = chosen = top + 11 (clamped to
//!   count - 11, else top 0 / chosen count - 1), Up 0xC8 chosen - 1 (not below 0; the top - 1 when it passes the
//!   first row), PgUp 0xC9 top = chosen = top - 11 (not below 0). Each marks the row chosen (`+0x348C` = 1) but
//!   does **not** run 0x542540: the selectable grid stays the last pressed / typed entry's, only the entry
//!   0x541F70 reads (the card at the next location change) follows. On a list shorter than 11 rows the original's
//!   top / chosen leave the list (BUGS.md GU21); here they stay inside it.

use super::cardsel::{kind, CardSel, Mode, PlanPress};
use super::clipboard::{self, tile_ref, Ctx};
use super::targets::{self, TargetLists};
use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec, TextRec, Xy};
use crate::session::Session;
use sim::plans::{self, gbit, gset};
use sim::world::World;
use std::sync::OnceLock;

// The panel's rows are the clipboard's row records (`+0x202 + 0x14 i`, i < [`ROWS`]); GU33's rows a page
// ([`page_rows`]) are shared with the clipboard's own lists (clipboard.rs).
use super::clipboard::page_rows;
#[cfg(test)]
use super::clipboard::{rows_on_page, ROWS};

/// One entry of a category list (0x541510: record, type, group, size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BizEntry {
    pub name: String,
    /// `+4`: the type (legal: the record index for group 3, the index within the group for 6 / 7 / 9; illegal 0..14).
    pub ty: i32,
    /// `+8`: 2 illegal, 3 legal, 6 / 7 / 9 the other groups (vt `+0xD4`'s mode, 0x541D20's group).
    pub group: u8,
    /// `+9`: the record's Size `+0x40` (1 for the illegal types): select mode 6's sub-kind.
    pub size: u8,
}

/// The business type panel (organiser `+0x33F0`).
#[derive(Debug, Clone)]
pub struct BizPanel {
    /// `+0x342C`.
    pub open: bool,
    /// `+0x3434..`: the category tabs (0, 1 chosen, 2 empty).
    pub tabs: [u8; 5],
    /// `+0x3430`: the category (−1 none yet).
    pub cat: i32,
    pub lists: [Vec<BizEntry>; 5],
    /// `+0x347C`.
    pub top: usize,
    /// `+0x3480` / `+0x348C`: the chosen row and whether one is chosen.
    pub sel: usize,
    pub sel_on: bool,
    /// The row under the mouse (state 1, 0x5420B0).
    pub hover: Option<usize>,
    /// The edit box `+0x3488`'s text (typed search 0x541B90).
    pub typed: String,
    /// The edit box has the focus (0x5FBB70).
    pub focus: bool,
    /// The time (ms) of the last key: the caret blinks from it (as the clipboard's, 0x5FA7B0).
    pub key_ms: u64,
    /// The rows of one page ([`page_rows`]: [`ROWS`] in the original, the rows wholly on the page with GU33).
    pub rows: usize,
}

/// 0x541D20: the name of business `ty` of `group` (2 illegal, 3 legal by index, 6 / 7 / 8 / 9 / 10 by the group's
/// first record `+0x9C8` / `+0x9D0` / `+0x9D4` / `+0x9D8` / `+0x9CC`; others "").
pub fn type_name(w: &World, ty: i32, group: u8) -> String {
    let e = &w.game.economy;
    let legal = |i: i64| -> String {
        if i < 0 {
            return String::new();
        }
        let i = i as usize;
        match e.businesses.get(i).and_then(|b| b.name.clone()) {
            Some(n) => String::from_utf8_lossy(&n).into_owned(),
            None => w.tables.economics.businesses.get(i).map_or(String::new(), |b| b.name.clone()),
        }
    };
    let first = |k: usize| i64::from(e.group_first[k]);
    match group {
        2 => {
            let i = ty.max(0) as usize;
            match e.illegal.get(i).and_then(|b| b.name.clone()) {
                Some(n) => String::from_utf8_lossy(&n).into_owned(),
                None => w.tables.illegal_economics.get(i).map_or(String::new(), |b| b.name.clone()),
            }
        }
        3 => legal(i64::from(ty)),
        6 => legal(first(3) + i64::from(ty)),
        7 => legal(first(5) + i64::from(ty)),
        8 => legal(first(6) + i64::from(ty)),
        9 => legal(first(7) + i64::from(ty)),
        10 => legal(first(4) + i64::from(ty)),
        _ => String::new(),
    }
}

/// 0x5B3F59: the size of a viewed Set up business order (0x541E60), even when that
/// footprint is no longer available in the picker.
pub(super) fn plan_size(w: &World, group: u8, ty: u8) -> u8 {
    let e = &w.game.economy;
    let base = match group {
        2 => return 1,
        3 => 0,
        6 => e.group_first[3],
        7 => e.group_first[5],
        8 => e.group_first[6],
        9 => e.group_first[7],
        _ => return 0,
    };
    e.businesses.get(base as usize + usize::from(ty)).map_or(0, |b| b.b_3c[4])
}

/// 0x541280 (0x541400 + 0x541510 + the qsorts): the five category lists for the largest size `max` and the illegal
/// flag.
pub fn entries(w: &World, max: i32, illegal: bool) -> [Vec<BizEntry>; 5] {
    let e = &w.game.economy;
    let size = |i: usize| e.businesses.get(i).map_or(0, |r| r.b_3c[4]);
    let fits = |i: usize| i32::from(size(i)) <= max;
    let entry = |ty: i32, group: u8, sz: u8| BizEntry { name: type_name(w, ty, group), ty, group, size: sz };
    let mut l: [Vec<BizEntry>; 5] = Default::default();
    for i in 0..e.group_counts[0] as usize {
        if fits(i) {
            l[0].push(entry(i as i32, 3, size(i)));
        }
    }
    let base = e.group_first[1] as usize;
    for j in 0..e.group_counts[1] as usize {
        let i = base + j;
        if fits(i) && i != 0x7C && i != 0x8B {
            l[1].push(entry(i as i32, 3, size(i)));
        }
    }
    let k = e.group_first[3] as usize;
    if fits(k) {
        l[1].push(entry(0, 6, size(k)));
    }
    let base = e.group_first[7] as usize;
    for j in 0..e.group_counts[7] as usize {
        if fits(base + j) {
            l[2].push(entry(j as i32, 9, size(base + j)));
        }
    }
    let k = e.group_first[5] as usize;
    if fits(k) {
        l[3].push(entry(0, 7, size(k)));
    }
    if illegal {
        for i in 0..15 {
            l[4].push(entry(i, 2, 1));
        }
    }
    // the qsorts with 0x541860 (strcmp of the record names): the C runtime's qsort, so equal names keep its order
    for v in &mut l {
        crate::street::msvc_qsort(v, |a, b| latin1(&a.name).cmp(&latin1(&b.name)) as i32);
    }
    l
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

impl BizPanel {
    /// 0x541260 + 0x5424B0(1) + 0x5419A0 + `+0x3430` = −1 + 0x5419F0 (none: 0x5424B0(0)).
    pub fn open(w: &World, max: i32, illegal: bool) -> BizPanel {
        let lists = entries(w, max, illegal);
        let tabs = std::array::from_fn(|i| if lists[i].is_empty() { 2 } else { 0 });
        let mut p = BizPanel { open: true, tabs, cat: -1, lists, top: 0, sel: 0, sel_on: false, hover: None, typed: String::new(), focus: true, key_ms: 0, rows: page_rows() };
        if !p.choose() {
            p.open = false;
        }
        p
    }

    /// 0x5419F0: the category `cat` (−1: the first whose tab is 0): its list, top and row 0, nothing chosen, its tab
    /// pressed. False when every tab is disabled.
    pub fn choose(&mut self) -> bool {
        if self.cat < 0 {
            match self.tabs.iter().position(|&t| t == 0) {
                Some(i) => self.cat = i as i32,
                None => return false,
            }
        }
        let c = self.cat as usize;
        // the edit box emptied (0x5FB5F0(""))
        self.typed.clear();
        self.top = 0;
        self.sel = 0;
        self.sel_on = false;
        if let Some(t) = self.tabs.get_mut(c) {
            *t = 1;
        }
        true
    }

    /// The shown list.
    pub fn list(&self) -> &[BizEntry] {
        usize::try_from(self.cat).ok().and_then(|c| self.lists.get(c)).map_or(&[], |v| v.as_slice())
    }

    /// 0x541F70: the chosen entry (`+0x3480` of the shown list).
    pub fn current(&self) -> Option<&BizEntry> {
        self.list().get(self.sel)
    }

    /// 0x541FA0: page up `+0x343F` (2 at the top) and down `+0x3440` (2 when the last row is shown).
    pub fn page_states(&self) -> (u8, u8) {
        let n = self.list().len();
        (if self.top < 1 { 2 } else { 0 }, if self.top + self.rows < n { 0 } else { 2 })
    }

    /// GU33: the shown entries and the list's length, `(first, last, count)` counted from 1, when the list is longer
    /// than one page (the panel's "first-last of count" hint); `None` for a list that fits.
    pub fn shown_range(&self) -> Option<(usize, usize, usize)> {
        clipboard::shown_range(self.top, self.rows, self.list().len())
    }

    /// GU33: the mouse wheel over the panel, `notches` > 0 away from the player (up the list): the shown page moves
    /// by one row per notch, kept inside the list; the chosen entry stays chosen. True when the page moved.
    pub fn scroll(&mut self, notches: i32) -> bool {
        let top = clipboard::scrolled(self.top, self.rows, self.list().len(), notches);
        let moved = top != self.top;
        self.top = top;
        moved
    }

    /// The state of shown row `i` (0x5420B0 / 0x541FA0: 2 the chosen one, 1 under the mouse).
    pub fn row_state(&self, i: usize) -> u8 {
        if self.sel_on && self.sel.checked_sub(self.top).is_some_and(|d| d == i) {
            2
        } else if self.hover == Some(i) {
            1
        } else {
            0
        }
    }

    /// 0x5423C0 on a tab: another category.
    pub fn press_tab(&mut self, i: usize) {
        if i >= 5 || self.cat == i as i32 || self.tabs[i] == 2 {
            return;
        }
        if let Some(t) = usize::try_from(self.cat).ok().and_then(|c| self.tabs.get_mut(c)) {
            *t = 0;
        }
        self.cat = i as i32;
        self.choose();
    }

    /// The release of page up (−1) / down (+1) (0x5420B0 zones 0xAE / 0xAF).
    pub fn page(&mut self, d: i32) {
        let n = self.list().len();
        if d < 0 {
            self.top = self.top.saturating_sub(self.rows);
        } else {
            let old = self.top;
            self.top = old + self.rows;
            if n < old + 2 * self.rows {
                self.top = n.saturating_sub(self.rows);
            }
        }
    }

    /// A character for the edit box (Backspace 8 removes the last one, Enter / Return drops the focus; at most
    /// `max`), then the search 0x541B90. True when an entry was found (the caller runs 0x542540 on it).
    pub fn type_char(&mut self, c: char, max: usize, now: u64) -> bool {
        if !self.open || !self.focus {
            return false;
        }
        self.key_ms = now;
        match c {
            '\r' | '\n' => {
                self.focus = false;
                return false;
            }
            '\u{8}' => {
                self.typed.pop();
            }
            c if (c as u32) >= 0x20 && (c as u32) < 0x100 && c != '\u{7F}' => {
                if self.typed.chars().count() < max {
                    self.typed.push(c);
                }
            }
            _ => return false,
        }
        self.search()
    }

    /// 0x541B90: the typed text's entry (0x5418D0) becomes the top and chosen row.
    fn search(&mut self) -> bool {
        let mut t = latin1(&self.typed);
        while t.len() > 1 && t.last() == Some(&b' ') {
            t.pop();
        }
        if t.is_empty() {
            self.sel_on = false;
            return false;
        }
        let names: Vec<Vec<u8>> = self.list().iter().map(|e| latin1(&e.name)).collect();
        let keys: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
        let found = if crate::fixes::global().has("GU18") { clipboard::find_typed_fixed(&keys, &t) } else { clipboard::find_typed(&keys, &t) };
        let Some(i) = found else {
            self.sel_on = false;
            return false;
        };
        let n = keys.len();
        self.sel = i;
        // top <= count - 11 (a page's rows, GU33); the original does not keep it >= 0 (GU21)
        self.top = if n < i + self.rows { n.saturating_sub(self.rows) } else { i };
        self.sel_on = true;
        true
    }

    /// The keys of 0x5420B0 (virtual keys Down / PgDn / Up / PgUp): the chosen row moves (and the page with it).
    /// True when the key was one of them.
    pub fn key(&mut self, vk: u32) -> bool {
        use clipboard::{VK_DOWN, VK_NEXT, VK_PRIOR, VK_UP};
        if !self.open {
            return false;
        }
        let n = self.list().len() as i32;
        let r = self.rows as i32;
        let (mut top, mut sel) = (self.top as i32, self.sel as i32);
        match vk {
            VK_DOWN => {
                // (the original has no `sel < n - 1` test before the page moves: GU21 on a short list)
                if sel < n - 1 {
                    sel += 1;
                }
                if top + r <= sel {
                    let old = top;
                    top += 1;
                    if n < old + r + 1 {
                        top = n - r;
                        if n <= sel {
                            sel = n - 1;
                        }
                    }
                }
            }
            VK_NEXT => {
                let old = top;
                top = old + r;
                sel = top;
                if n < old + 2 * r {
                    top = n - r;
                    sel = top;
                    if top < 0 {
                        top = 0;
                        sel = n - 1;
                    }
                }
            }
            VK_UP => {
                sel -= 1;
                if sel == -1 {
                    sel = 0;
                }
                if sel < top {
                    top = (top - 1).max(0);
                }
            }
            VK_PRIOR => {
                top -= r;
                sel = top;
                if top < 0 {
                    top = 0;
                    sel = 0;
                }
            }
            _ => return false,
        }
        self.sel_on = true;
        self.top = top.max(0) as usize;
        self.sel = sel.max(0) as usize;
        true
    }

    /// 0x5423C0 on shown row `i`: it is chosen. Returns whether there was an entry.
    pub fn press_row(&mut self, i: usize) -> bool {
        if self.top + i >= self.list().len() {
            return false;
        }
        self.sel_on = true;
        self.sel = self.top + i;
        true
    }
}

/// The front panel of an illegal business (organiser `+0x34A0..+0x360C`, 0x69DAB0 / 0x69DF70 / 0x69E110).
#[derive(Debug, Clone, Default)]
pub struct FrontPanel {
    /// `+0x34D8`.
    pub open: bool,
    /// OK `+0x34C0` (2 until a candidate is chosen, then 1) and Cancel `+0x34C1`.
    pub ok: u8,
    pub cancel: u8,
    /// `+0x34C2..`: the directions N, NE, E, SE, S, SW, W, NW (2 not ours, 0, 1 chosen).
    pub dirs: [u8; 8],
    /// The candidates' names (`+0x34CC` of them, vt `+0xF8`), in direction order.
    pub rows: Vec<String>,
    /// `+0x34DC..`: the chosen rows.
    pub picked: [bool; 8],
    /// `+0x350C`: the directions that go together (the three tiles of a size-3 building beside the lot).
    pub links: [[bool; 8]; 8],
    /// `+0x34FC`.
    pub dir: usize,
    /// `+0x3504` / `+0x3508`: the lot.
    pub at: (i32, i32),
    /// The row under the mouse (state 1, 0x69DF70).
    pub hover: Option<usize>,
    /// `+0x34D0..`: the rows' drawn states. Only 0x69DF70 writes them (run 77 h: no other writer in the exe), and it
    /// runs only for left page 3 (`Organiser_update` case 3), so elsewhere (a map spread) they keep their last
    /// page-3 values: no row lights under the mouse there and a newly scanned panel (0x69DAB0) shows the old states.
    pub states: [u8; 8],
}

/// The neighbours in direction order (0x69DAB0; bit `1 << i`, 0x69D920).
const DIRS: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];

/// 0x69DAB0 keeps the first set direction. Each later check sees only that single bit.
fn automatic_front(bits: u8) -> Option<usize> {
    (bits != 0).then(|| bits.trailing_zeros() as usize)
}

impl FrontPanel {
    /// Rebuilds `+0x34DC` from the directions: the k-th candidate (state 0 or 1) is chosen when its state is 1.
    fn repick(&mut self) {
        self.picked = [false; 8];
        let mut k = 0;
        for i in 0..8 {
            match self.dirs[i] {
                1 => {
                    self.picked[k] = true;
                    k += 1;
                }
                0 => k += 1,
                _ => {}
            }
        }
    }

    fn unpress(&mut self) {
        for d in &mut self.dirs {
            if *d == 1 {
                *d = 0;
            }
        }
    }

    fn link(&mut self) {
        for j in 0..8 {
            if self.links[self.dir][j] {
                self.dirs[j] = 1;
            }
        }
    }

    /// 0x69E110, zones 201..208: direction `d` (with the directions linked to it).
    pub fn press_dir(&mut self, d: usize) {
        if d >= 8 || self.dirs[d] == 2 {
            return;
        }
        self.unpress();
        self.dir = d;
        self.dirs[d] = 1;
        self.link();
        self.repick();
        self.ok_state();
    }

    /// 0x69E110, zones 0xD2..0xD9: candidate row `k`.
    pub fn press_row(&mut self, k: usize) {
        if k >= self.rows.len() {
            return;
        }
        self.unpress();
        self.picked = [false; 8];
        self.picked[k] = true;
        self.dir = 0;
        let mut n = 0;
        for i in 0..8 {
            if self.dirs[i] != 2 {
                if self.picked[n] {
                    self.dirs[i] = 1;
                    self.dir = i;
                }
                n += 1;
            }
        }
        self.link();
        self.repick();
        self.ok_state();
    }

    /// 0x69DF70: OK leaves state 2 once a row is chosen.
    fn ok_state(&mut self) {
        if self.ok == 2 && self.picked[..self.rows.len().min(8)].iter().any(|&p| p) {
            self.ok = 1;
        }
    }

    /// Row `i`'s state (0x69DF70: 2 chosen, 1 under the mouse).
    pub fn row_state(&self, i: usize) -> u8 {
        if self.picked.get(i).copied().unwrap_or(false) {
            2
        } else if self.hover == Some(i) {
            1
        } else {
            0
        }
    }
}

/// Set up business's part of the card (organiser `+0x314D`, `+0x3150..+0x3160`, the panels).
#[derive(Debug, Clone)]
pub struct Biz {
    pub panel: BizPanel,
    /// `+0x3150` / `+0x3154`: the type and group of the location's business (0x541F70 at 0x5B82F0).
    pub ty: i32,
    pub group: u8,
    /// `+0x3158` / `+0x315C`: the front; a new card starts with the organiser's last one (`Organiser::biz_front`,
    /// run 49 f6: 0x5B1D70 does not write it).
    pub front: (i32, i32),
    /// `+0x34CA`: the front's direction bit (0xFF none).
    pub front_bit: u8,
    pub fp: FrontPanel,
    /// `+0x314D`: no location yet.
    pub need_location: bool,
    /// `+0x3160`: the front still to choose.
    pub need_front: bool,
}

impl CardSel {
    /// 0x5B1D70 case 2.
    pub(super) fn open_biz(w: &World, t: &TargetLists) -> CardSel {
        let (max, illegal) = t.lots.max_size();
        let biz = Biz {
            panel: BizPanel::open(w, max, illegal),
            ty: 0,
            group: 0,
            front: (0, 0),
            front_bit: 0xFF,
            fp: FrontPanel::default(),
            need_location: true,
            need_front: false,
        };
        let mut c = CardSel {
            class: 2,
            list: None,
            grid_from: None,
            layer1: targets::tile_grid(w),
            sel: targets::tile_grid(w),
            table: Default::default(),
            mode: Mode::None,
            needs: false,
            location: false,
            person_mode: false,
            person_needed: false,
            blocks: false,
            recruit: 0,
            person: None,
            price: 0,
            level: 2,
            rows: [None, Some(formats::tables::ui_text::exe(0x7A4058).into()), Some(String::new())],
            go_to: None,
            confirm: false,
            cost: false,
            level_panel: false,
            level_states: [0, 0],
            biz: Some(Box::new(biz)),
            taken: Vec::new(),
        };
        c.update_confirm();
        c
    }

    /// 0x542540: the chosen entry's selectable grid, select mode 6 with its size, the card when a location is there.
    pub(super) fn biz_pick_row(&mut self, s: &mut Session, t: &TargetLists) {
        let Some(e) = self.biz.as_ref().and_then(|b| b.panel.current()).cloned() else { return };
        let mut from = match e.size {
            1 | 3 | 8 | 9 if t.lots.of_size(e.size).is_some() => Some(super::cardsel::GridFrom::Lot(e.size)),
            _ => None,
        };
        let mut l1 = match e.size {
            1 | 3 | 8 | 9 => t.lots.of_size(e.size).cloned().unwrap_or_else(|| targets::tile_grid(&s.world)),
            _ => {
                let mut g = targets::tile_grid(&s.world);
                g.data.iter_mut().for_each(|b| *b = 0xFF);
                g
            }
        };
        if e.group == 2 {
            l1 = t.lots.centre.clone();
            from = Some(super::cardsel::GridFrom::Lot(0));
        }
        self.layer1 = l1;
        self.grid_from = from;
        if !self.biz.as_ref().is_some_and(|b| b.need_location) {
            for (i, b) in self.sel.data.iter_mut().enumerate() {
                *b &= self.layer1.data.get(i).copied().unwrap_or(0);
            }
            self.biz_changed(s);
        }
        self.mode = Mode::Business(e.size);
        if let Some(b) = self.biz.as_mut() {
            b.fp.open = false;
        }
    }

    /// 0x5B82F0 (message 0x12): the card after the location changed.
    pub(super) fn biz_changed(&mut self, s: &mut Session) {
        if self.biz.is_none() {
            return;
        }
        if plans::gcount(&self.sel) == 0 {
            let b = self.biz.as_mut().unwrap();
            b.need_location = true;
            self.rows[0] = Some(formats::tables::ui_text::exe(0x7A3EC8).into());
            self.rows[1] = Some(formats::tables::ui_text::exe(0x7A4058).into());
            self.cost = false;
            self.rows[2] = Some(String::new());
            self.update_confirm();
            return;
        }
        {
            let b = self.biz.as_mut().unwrap();
            if let Some(e) = b.panel.current() {
                b.ty = e.ty;
                b.group = e.group;
            }
            self.cost = true;
        }
        let (ty, group) = self.biz.as_ref().map(|b| (b.ty, b.group)).unwrap();
        self.rows[0] = Some(type_name(&s.world, ty, group));
        self.rows[1] = Some(String::new());
        self.biz.as_mut().unwrap().need_location = false;
        let (mx, my) = plans::gcentre(&self.sel).unwrap_or((0, 0));
        // vt +0xD4(group, type) of the mean cell's tile (−1 for the groups it has no price for)
        self.price = sim::gang_ai_handlers6::setup_price(&mut s.world, mx, my, group, ty as u8).unwrap_or(-1);
        if self.price != 0 {
            self.rows[2] = Some(format!("Cost ${}", self.price));
        }
        if group == 2 {
            self.biz.as_mut().unwrap().need_front = false;
            if self.front_scan(&s.world, s.player(), mx, my) {
                let b = self.biz.as_mut().unwrap();
                b.fp.open = true;
                b.need_front = true;
            } else {
                let found = self.biz.as_ref().unwrap().front_bit != 0xFF;
                self.biz.as_mut().unwrap().fp.open = false;
                self.biz_front(s, found);
            }
        }
        self.update_confirm();
    }

    /// 0x69DAB0: the front candidates of the lot (x, y). True: several (the front panel is set up); false: none
    /// (`+0x34CA` = 0xFF) or one (its direction bit, the front tile set).
    fn front_scan(&mut self, w: &World, me: usize, x: i32, y: i32) -> bool {
        let Some(b) = self.biz.as_mut() else { return false };
        let fp = &mut b.fp;
        fp.dirs = [2; 8];
        fp.hover = None;
        let (mut bits, mut count, mut unlinked) = (0u8, 0usize, 0);
        for (i, &(dx, dy)) in DIRS.iter().enumerate() {
            let (nx, ny) = (x + dx, y + dy);
            if targets::tile_ours(w, me, nx, ny) {
                bits |= 1 << i;
                count += 1;
                fp.dirs[i] = 0;
                // a kind-3 / 9 building that is not a linked part (vt +0x11C = 0)
                let k = kind(w, nx, ny);
                if (k == 3 || k == 9) && !tile_ref(w, nx, ny).is_some_and(|t| t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b)) {
                    unlinked += 1;
                }
            }
        }
        fp.at = (x, y);
        let Some(i) = automatic_front(bits) else {
            b.front_bit = 0xFF;
            return false;
        };
        if count != 1 && unlinked != 1 {
            fp.picked = [false; 8];
            fp.cancel = 0;
            fp.ok = 2;
            let ctx = Ctx::new(w, me);
            fp.rows.clear();
            let mut j = 0;
            for _ in 0..count.min(8) {
                while j < 8 && fp.dirs[j] != 0 {
                    j += 1;
                }
                let (dx, dy) = DIRS[j.min(7)];
                fp.rows.push(ctx.building_name(x + dx, y + dy));
                j += 1;
            }
            // a size-3 kind-3 building N / E / S / W of the lot: its three directions go together
            fp.links = [[false; 8]; 8];
            for (side, group) in [(0usize, [7usize, 0, 1]), (2, [1, 2, 3]), (4, [3, 4, 5]), (6, [5, 6, 7])] {
                let (nx, ny) = (x + DIRS[side].0, y + DIRS[side].1);
                if kind(w, nx, ny) == 3 && super::cardsel::building_size(w, nx, ny) == 3 {
                    for a in group {
                        for c in group {
                            fp.links[a][c] = true;
                        }
                    }
                }
            }
            return true;
        }
        b.front_bit = 1 << i;
        b.front = (x + DIRS[i].0, y + DIRS[i].1);
        false
    }

    /// 0x5B8B90: no front → rows 2 / 3 empty, the cost panel off, the selection cleared, a location prompt
    /// (`+0x314D` stays clear and Confirm is not updated); a front of an illegal business → "Behind %s".
    pub(super) fn biz_front(&mut self, s: &Session, found: bool) {
        if !found {
            self.rows[1] = Some(String::new());
            self.rows[2] = Some(String::new());
            self.cost = false;
            self.sel = targets::tile_grid(&s.world);
            self.rows[1] = Some(formats::tables::ui_text::exe(0x7A4058).into());
            return;
        }
        let Some(b) = self.biz.as_mut() else { return };
        if b.group != 2 {
            return;
        }
        let name = Ctx::new(&s.world, s.player()).building_name(b.front.0, b.front.1);
        self.rows[1] = Some(format!("Behind {name}"));
        b.need_front = false;
        self.update_confirm();
    }

    /// The front panel's OK (zone 199): the chosen direction's tile is the front.
    pub(super) fn front_ok(&mut self, s: &Session) {
        let Some(b) = self.biz.as_mut() else { return };
        let d = b.fp.dir.min(7);
        b.front_bit = 1 << d;
        b.front = (b.fp.at.0 + DIRS[d].0, b.fp.at.1 + DIRS[d].1);
        b.fp.open = false;
        self.biz_front(s, true);
    }

    /// The front panel's Cancel (zone 200).
    pub(super) fn front_cancel(&mut self, s: &Session) {
        let Some(b) = self.biz.as_mut() else { return };
        b.fp.open = false;
        self.biz_front(s, false);
        if let Some(b) = self.biz.as_mut() {
            b.need_front = true;
        }
    }

    /// The sub-kind of select mode 6.
    fn sub(&self) -> Option<u8> {
        match self.mode {
            Mode::Business(k) => Some(k),
            _ => None,
        }
    }

    /// 0x756790: the Rooftop window's hover rectangle (Rooftop pixels, x0 y0 x1 y1) over tile (tx, ty) in select mode
    /// 6, None when the footprint does not fit there.
    pub(super) fn roof_hover(&self, tx: i32, ty: i32) -> Option<(i32, i32, i32, i32)> {
        let sub = self.sub()?;
        if tx < 0 || ty < 0 {
            return None;
        }
        let (mx, my) = (tx % 5, ty % 5);
        let (px, py) = (tx * 20, ty * 20);
        let l1 = gbit(&self.layer1, tx, ty);
        match sub {
            1 if l1 => Some((px, py, px + 20, py + 20)),
            3 if mx == 2 && (my == 1 || my == 3) && l1 => Some((px - 20, py, px + 40, py + 20)),
            3 if (mx == 1 || mx == 3) && my == 2 && l1 => Some((px, py - 20, px + 20, py + 40)),
            8 | 9 if l1 => Some(((tx / 5) * 100 + 20, (ty / 5) * 100 + 20, (tx / 5) * 100 + 80, (ty / 5) * 100 + 80)),
            _ => None,
        }
    }

    /// 0x756A60: a press on tile (tx, ty) with the hover rectangle shown: the selection = the footprint (message
    /// 0x12). False without the rectangle.
    pub(super) fn roof_press6(&mut self, tx: i32, ty: i32) -> bool {
        let Some(sub) = self.sub() else { return false };
        if self.roof_hover(tx, ty).is_none() {
            return false;
        }
        self.sel.data.iter_mut().for_each(|b| *b = 0);
        self.footprint(sub, tx, ty)
    }

    /// 0x4EE080's (and 0x756A60's) footprints of size `sub` at (x, y); false (no message 0x12) when a size-3 one
    /// does not fit or the size has none.
    fn footprint(&mut self, sub: u8, x: i32, y: i32) -> bool {
        if sub == 3 && !gbit(&self.layer1, x, y) {
            return false;
        }
        Self::mark_footprint(&mut self.sel, sub, x, y)
    }

    /// The same shapes when viewing a plan (0x5B0C40), without a picker availability test.
    pub(super) fn mark_footprint(sel: &mut formats::save::objects::BitGrid, sub: u8, x: i32, y: i32) -> bool {
        let (mx, my) = (x % 5, y % 5);
        match sub {
            1 => gset(sel, x, y),
            3 => {
                if mx == 2 && (my == 1 || my == 3) {
                    for d in -1..=1 {
                        gset(sel, x + d, y);
                    }
                } else if (mx == 1 || mx == 3) && my == 2 {
                    for d in -1..=1 {
                        gset(sel, x, y + d);
                    }
                } else {
                    return false;
                }
            }
            8 | 9 => {
                let (cx, cy) = ((x / 5) * 5 + 2, (y / 5) * 5 + 2);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if sub == 9 || dx != 0 || dy != 0 {
                            gset(sel, cx + dx, cy + dy);
                        }
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// 0x4ED9B0 in select mode 6 on block (bx, by): a block whose selectable tiles are not as many as the size (sizes
    /// 1 / 3) zooms the Rooftop View onto it (message 0x16); else 0x4EDEE0 takes the tile (size 1: the first
    /// selectable one, x outer; 3: the first selectable of (2, 1), (3, 2), (2, 3), (1, 2); 8 / 9: (1, 1)) and 0x4EE080
    /// the footprint (the selection is cleared first, also when nothing fits).
    pub(super) fn plan_press6(&mut self, w: &World, bx: i32, by: i32) -> PlanPress {
        let Some(sub) = self.sub() else { return PlanPress::None };
        let (tw, th) = targets::tile_dims(w);
        if bx < 0 || by < 0 || bx * 5 >= tw || by * 5 >= th {
            return PlanPress::None;
        }
        let (x0, y0) = (bx * 5, by * 5);
        let n = (y0..y0 + 5).flat_map(|y| (x0..x0 + 5).map(move |x| (x, y))).filter(|&(x, y)| gbit(&self.layer1, x, y)).count() as i32;
        if n != i32::from(sub) && sub != 8 && sub != 9 {
            return PlanPress::Zoom((x0 + 2) * 0x60 + 0x30, (y0 + 2) * 0x60 + 0x30);
        }
        let (mut px, mut py) = (x0, y0);
        match sub {
            1 => {
                if let Some(t) = (x0..x0 + 5).flat_map(|x| (y0..y0 + 5).map(move |y| (x, y))).find(|&(x, y)| gbit(&self.layer1, x, y)) {
                    (px, py) = t;
                }
            }
            3 => {
                if let Some(t) = [(2, 1), (3, 2), (2, 3), (1, 2)].iter().map(|&(dx, dy)| (x0 + dx, y0 + dy)).find(|&(x, y)| gbit(&self.layer1, x, y)) {
                    (px, py) = t;
                }
            }
            8 | 9 => (px, py) = (x0 + 1, y0 + 1),
            _ => {}
        }
        self.sel.data.iter_mut().for_each(|b| *b = 0);
        if self.footprint(sub, px, py) {
            PlanPress::Changed
        } else {
            PlanPress::None
        }
    }
}

/// The business panel's and the front panel's buttons, and the card's level arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BizBtn {
    /// The panel's background (takes the click).
    Bg,
    /// A category tab (zones 0x318..0x31C).
    Tab(u8),
    /// Page up / down (zones 0xAE / 0xAF).
    Page(i8),
    /// Shown row i (zones 0xB0 + i).
    Row(u8),
    /// The front panel: background, OK (199), Cancel (200), direction i (201 + i), candidate row i (0xD2 + i).
    FrontBg,
    FrontOk,
    FrontCancel,
    FrontDir(u8),
    FrontRow(u8),
    /// Adjust protection's level arrows (zones 0xC5 down / 0xC6 up) and the panels' backgrounds.
    Level(i8),
    PanelBg,
    /// The business panel's edit box (`+0x3488`): a click gives it the focus.
    Edit,
}

/// The records of the panels: the business panel's tabs (clipboard member `+0x1BC`), the front panel (common member
/// `+0x13C8`: `+0x17A`, buttons `+0x180 + 0xE i`, rows `+0x21A + 0x14 i`), the job card member's cost / level panel
/// (`+0x1FA`; price at `+0x21C` / `+0x220` / `+0x224`, cash `+0x238` / `+0x23C` / `+0x240`; arrows `+0x27E` /
/// `+0x28C`, the level gauge `+0x270` + level).
pub struct Recs {
    pub tabs: Group,
    pub front_bg: Pair<SprRec>,
    pub front_btns: Vec<Pair<BtnRec>>,
    pub front_rows: Vec<Pair<TextRec>>,
    pub panel: Pair<SprRec>,
    pub price: (Pair<Xy>, Pair<Xy>, Pair<SprRec>),
    pub cash: (Pair<Xy>, Pair<Xy>, Pair<SprRec>),
    pub down: Pair<BtnRec>,
    pub up: Pair<BtnRec>,
    pub gauge: Pair<SprRec>,
}

/// Common member `+0x13C8` (800 set).
const COMMON: u32 = 0x7AB000;

fn xy(b: &[u8]) -> Option<Xy> {
    (b.len() >= 4).then(|| (i32::from(i16::from_le_bytes([b[0], b[1]])), i32::from(i16::from_le_bytes([b[2], b[3]]))))
}

impl Recs {
    pub fn load(exe: &[u8]) -> Option<Recs> {
        let jm = super::jobcard::MEMBER;
        let s = |m: u32, o: u32| read(exe, m, o, SprRec::parse);
        let b = |m: u32, o: u32| read(exe, m, o, BtnRec::parse);
        let p = |o: u32| read(exe, jm, o, xy);
        Some(Recs {
            tabs: Group::load(exe, clipboard::MEMBER, 0x1BC)?,
            front_bg: s(COMMON, 0x17A)?,
            front_btns: (0..10u32).map(|i| b(COMMON, 0x180 + 0xE * i)).collect::<Option<_>>()?,
            front_rows: (0..8u32).map(|i| read(exe, COMMON, 0x21A + 0x14 * i, TextRec::parse)).collect::<Option<_>>()?,
            panel: s(jm, 0x1FA)?,
            price: (p(0x21C)?, p(0x220)?, s(jm, 0x224)?),
            cash: (p(0x238)?, p(0x23C)?, s(jm, 0x240)?),
            down: b(jm, 0x27E)?,
            up: b(jm, 0x28C)?,
            gauge: s(jm, 0x270)?,
        })
    }
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

pub fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| org_art::exe().and_then(|e| Recs::load(&e))).as_ref()
}

impl Organiser {
    fn biz(&self) -> Option<&Biz> {
        self.ord.sel.as_ref().filter(|_| self.card_sel_active()).and_then(|c| c.biz.as_deref())
    }

    /// The business type panel is shown (it covers the clipboard's place, 0x473A70).
    pub(super) fn biz_panel_open(&self) -> bool {
        self.biz().is_some_and(|b| b.panel.open)
    }

    /// The business type panel is shown (its keys 0x5420B0 are read every frame).
    pub fn biz_panel_shown(&self) -> bool {
        self.biz_panel_open()
    }

    /// The business type panel's edit box has the focus.
    pub(super) fn biz_focus(&self) -> bool {
        self.biz().is_some_and(|b| b.panel.open && b.panel.focus)
    }

    /// The clipboard or the business type panel is open: their keys (0x50E330 / 0x5420B0) and edit boxes take the
    /// keyboard.
    pub fn keys_box_open(&self) -> bool {
        self.clip.open || self.biz_panel_open()
    }

    /// 0x473A70: the business type panel on the clipboard's records (background, clip, the category tabs `+0x1BC`,
    /// page up / down when enabled, the 11 rows).
    pub(super) fn biz_draw(&mut self, f: &mut Frame, art: &Art, _s: &Session) {
        let Some(p) = self.biz().map(|b| b.panel.clone()).filter(|p| p.open) else { return };
        let (Some(oa), Some(cr), Some(r)) = (org_art::get(), clipboard::recs(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let bg = org_rec::draw_spr(f, oa, cr.bg, 0, ox, oy);
        self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Biz(BizBtn::Bg)));
        // `Org_hit_biz_panel` 0x590D40 ends with the background (0x62A670, zone 9): no tooltip from under the panel
        org_rec::tip_block(bg);
        org_rec::draw_spr(f, oa, cr.clip, 0, ox, oy);
        let boxes = org_rec::draw_group(f, oa, &r.tabs, &p.tabs, ox, oy);
        for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
            if p.tabs.get(i).copied().unwrap_or(2) != 2 {
                self.buttons.push((x, y, w, h, Btn::Biz(BizBtn::Tab(i as u8))));
            }
        }
        let (up, down) = p.page_states();
        let mut arrows = [None; 2];
        for (k, (b, st, d)) in [(cr.up, up, -1i8), (cr.down, down, 1)].into_iter().enumerate() {
            if st != 2 {
                let bx = org_rec::draw_btn_b4(f, oa, b, st, ox, oy);
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Biz(BizBtn::Page(d))));
                arrows[k] = Some(bx);
            }
        }
        let prev_ink = art.ink.get();
        // GU33: "first-last" / "of count" under the page-down arrow's place while the list is longer than a page
        if let Some(range) = p.shown_range().filter(|_| crate::fixes::global().has("GU33")) {
            clipboard::page_count(f, art, oa, cr, arrows, range, None);
        }
        // GU33: only the rows wholly on the page (the original's last row lies under the page's bottom edge)
        for (i, rec) in cr.rows.iter().enumerate().take(p.rows) {
            let Some(e) = p.list().get(p.top + i) else { break };
            let st = p.row_state(i);
            art.ink.set(Some(oa.ink(rec.r800.ink[usize::from(st)].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &e.name);
            let (w, h) = if f.small { (rec.r640.w, rec.r640.h) } else { (rec.r800.w, rec.r800.h) };
            self.buttons.push((x, y, w, h, Btn::Biz(BizBtn::Row(i as u8))));
        }
        // the edit box `+0x3488` on the clipboard's record `+0x1F6` (drawn as the clipboard's, clipboard.rs)
        let ink = oa.ink(cr.edit.r800.ink[0].0);
        let (x, y) = cr.edit.at(f, ox, oy);
        if !p.typed.is_empty() {
            art.ink.set(Some(ink));
            f.text(art, x, y, &p.typed);
        }
        let fh = crate::msgbox::line_height(&art.font);
        let ew = if f.small { cr.edit.r640.h } else { cr.edit.r800.h };
        self.buttons.push((x, y, ew, fh, Btn::Biz(BizBtn::Edit)));
        let since = crate::street_balloons::now_ms().saturating_sub(p.key_ms);
        if p.focus && since / 500 % 2 == 0 {
            let cx = if p.typed.is_empty() { x } else { x + Frame::text_width(art, &p.typed) - 2 };
            f.fill(cx, y, 2, fh, ink);
        }
        art.ink.set(prev_ink);
    }

    /// A character for the business panel's edit box while it has the focus (typed search 0x541B90; a found entry
    /// is chosen as a row press, 0x542540). False when the box does not take it.
    pub fn biz_char(&mut self, s: &mut Session, c: char) -> bool {
        if !self.biz().is_some_and(|b| b.panel.open && b.panel.focus) {
            return false;
        }
        let max = clipboard::recs().map_or(24, |r| r.edit.r800.w.max(1) as usize);
        let t = self.order_targets(s, 9);
        let Some(mut c0) = self.ord.sel.take() else { return false };
        let now = crate::street_balloons::now_ms();
        if c0.biz.as_mut().is_some_and(|b| b.panel.type_char(c, max, now)) {
            c0.biz_pick_row(s, &t);
        }
        self.ord.sel = Some(c0);
        true
    }

    /// A key for the open business panel (0x5420B0: Down / PgDn / Up / PgUp). True when used.
    pub fn biz_key(&mut self, vk: u32) -> bool {
        if !self.card_sel_active() {
            return false;
        }
        self.ord.sel.as_mut().and_then(|c| c.biz.as_mut()).is_some_and(|b| b.panel.key(vk))
    }

    /// GU33: a mouse-wheel turn of `notches` (> 0 away from the player) at UI point (x, y). Over the open business
    /// type panel (its clipboard, rows, tabs, arrows or edit box; not a panel drawn over it) the list scrolls one
    /// row per notch ([`BizPanel::scroll`]). True when the panel took the turn. The original reads no wheel, so
    /// `--keep-bug GU33` / `--original-bugs` leave it out.
    pub fn biz_wheel(&mut self, x: i32, y: i32, notches: i32) -> bool {
        if notches == 0 || !crate::fixes::global().has("GU33") || !self.biz_panel_open() {
            return false;
        }
        if !matches!(self.hit(x, y), Some(Btn::Biz(BizBtn::Bg | BizBtn::Row(_) | BizBtn::Page(_) | BizBtn::Tab(_) | BizBtn::Edit))) {
            return false;
        }
        if let Some(b) = self.ord.sel.as_mut().and_then(|c| c.biz.as_mut()) {
            b.panel.scroll(notches);
        }
        true
    }

    /// Enter / Return: the business panel's edit box drops the focus (0x5FAAF0). True when it had it.
    pub fn biz_drop_focus(&mut self) -> bool {
        let active = self.card_sel_active();
        match self.ord.sel.as_mut().filter(|_| active).and_then(|c| c.biz.as_mut()).filter(|b| b.panel.open && b.panel.focus) {
            Some(b) => {
                b.panel.focus = false;
                true
            }
            None => false,
        }
    }

    /// The cost panel of `Org_draw_common_left` 0x471280 (`+0x3141`): background `+0x1FA`, the price `price`
    /// (`+0x3144`) and the gang's cash `+0x514`.
    pub(super) fn cost_panel_draw(&mut self, f: &mut Frame, s: &Session, price: i32) {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let bg = org_rec::draw_spr(f, oa, r.panel, 0, ox, oy);
        self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Biz(BizBtn::PanelBg)));
        // the job card's hit test 0x590940 finds the panel `+0x1FA` (0x62A670, zone 10) before the page under it
        org_rec::tip_block(bg);
        org_rec::draw_money(f, oa, r.price.2, r.price.0, r.price.1, ox, oy, price);
        let cash = sim::week::gang_data(&s.world, s.player()).cash as i32;
        org_rec::draw_money(f, oa, r.cash.2, r.cash.0, r.cash.1, ox, oy, cash);
    }

    /// The panels of `Org_draw_common_left` 0x471280 (not on page 10): Adjust protection's level panel (`+0x3138`),
    /// the cost panel (`+0x3141`: the price `+0x3144` and the gang's cash), Set up business's front panel
    /// (`+0x34D8`). `spread`: on a map spread (left page 2 / 4, run 77 g), where 0x471280 draws the Recruit card's
    /// type group `+0x2BA` not (left page 3 only) and the front panel is drawn but not hit-tested: `Org_hit_front_panel`
    /// 0x590E10, its hover 0x69DF70 and press 0x69E110 run only for left page 3 (`Organiser_hit_regions` /
    /// `Organiser_update` case 3), so on the spread a press on it reaches the map window behind (GU23; `--fix-bug
    /// GU23`: it works there as on the Lieutenants page).
    pub(super) fn card_panels_draw(&mut self, f: &mut Frame, art: &Art, s: &Session, spread: bool) {
        // 0x471280 draws the Recruit card's type group first (jobcard.rs), on left page 3 only
        if !spread {
            self.recruit_type_draw(f);
        }
        let Some(c) = self.ord.sel.clone().filter(|_| self.card_sel_active()) else { return };
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        if c.level_panel {
            let bg = org_rec::draw_spr(f, oa, r.panel, 0, ox, oy);
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Biz(BizBtn::PanelBg)));
            // the job card's hit test 0x590940 finds the panel `+0x1FA` (0x62A670, zone 10) before the page under it
            org_rec::tip_block(bg);
            for (b, st, d) in [(r.down, c.level_states[0], -1i8), (r.up, c.level_states[1], 1)] {
                let bx = org_rec::draw_btn(f, oa, b, st, ox, oy);
                if st != 2 {
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Biz(BizBtn::Level(d))));
                }
            }
            // 0x471673 -> 0x629C20: the low byte of the level offsets the gauge's base sprite, even in GU34
            // original mode. The widened sum and bounded lookup avoid the original's invalid sprite reads.
            org_rec::draw_spr(f, oa, r.gauge, c.level as u8, ox, oy);
        }
        if c.cost {
            self.cost_panel_draw(f, s, c.price);
        }
        let Some(fp) = c.biz.as_ref().map(|b| b.fp.clone()).filter(|fp| fp.open) else { return };
        let bg = org_rec::draw_spr(f, oa, r.front_bg, 0, ox, oy);
        // GU23: on a map spread the panel takes no mouse in the original
        let live = !spread || crate::fixes::global().has("GU23");
        if live {
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Biz(BizBtn::FrontBg)));
            // `Org_hit_front_panel` 0x590E10 ends with the panel `+0x17A` (0x62A670, zone 9)
            org_rec::tip_block(bg);
        }
        let states: Vec<u8> = [fp.ok, fp.cancel].into_iter().chain(fp.dirs).collect();
        // `Org_hit_front_panel` 0x590E10 tests the buttons before the rows: their zones go on top of the rows' below
        let mut btn_zones = Vec::new();
        for (i, (b, &st)) in r.front_btns.iter().zip(&states).enumerate() {
            let bx = org_rec::draw_btn(f, oa, *b, st, ox, oy);
            if st != 2 && live {
                let what = match i {
                    0 => BizBtn::FrontOk,
                    1 => BizBtn::FrontCancel,
                    d => BizBtn::FrontDir(d as u8 - 2),
                };
                btn_zones.push((bx.0, bx.1, bx.2, bx.3, Btn::Biz(what)));
            }
        }
        let prev_ink = art.ink.get();
        // the rows' states `+0x34D0` (0x69DF70 per frame, on left page 3 only; frozen on a spread unless GU23)
        let row_states: [u8; 8] = if live { std::array::from_fn(|i| fp.row_state(i)) } else { fp.states };
        if live {
            if let Some(b) = self.ord.sel.as_mut().and_then(|c| c.biz.as_mut()) {
                b.fp.states = row_states;
            }
        }
        // The rows' zones are `Org_rec_text_hit` 0x62A800's (edges included). They overlap and 0x590E10 takes the first
        // row that holds the mouse, so each row starts below the zone of the row before it (emulated original, x 573
        // to 729: rows at y 246, 268, 286, 303, 321, 338, 355, 373 to 388).
        let mut below = i32::MIN;
        for (i, (rec, t)) in r.front_rows.iter().zip(&fp.rows).enumerate() {
            art.ink.set(Some(oa.ink(rec.r800.ink[usize::from(row_states.get(i).copied().unwrap_or(0).min(2))].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, t);
            if !live {
                continue;
            }
            let (zx, zy, zw, zh) = super::pages::slot_zone(f.small, *rec, ox, oy);
            let y0 = zy.max(below);
            below = zy + zh;
            self.buttons.push((zx, y0, zw, below - y0, Btn::Biz(BizBtn::FrontRow(i as u8))));
            // row i's tooltip 196 + i ("North" .. "Northwest", `Org_hit_front_panel` 0x590E10 with 0x62A800)
            org_rec::tip_text(f, *rec, ox, oy);
        }
        self.buttons.extend(btn_zones);
        art.ink.set(prev_ink);
    }

    /// The presses of the panels.
    pub(super) fn biz_click(&mut self, s: &mut Session, b: BizBtn) {
        if !self.card_sel_active() {
            return;
        }
        let t = self.order_targets(s, 9);
        let Some(mut c) = self.ord.sel.take() else { return };
        match b {
            BizBtn::Tab(i) => {
                if let Some(bz) = c.biz.as_mut() {
                    bz.panel.press_tab(usize::from(i));
                }
            }
            BizBtn::Page(d) => {
                if let Some(bz) = c.biz.as_mut() {
                    bz.panel.page(i32::from(d));
                }
            }
            BizBtn::Row(i) => {
                if c.biz.as_mut().is_some_and(|bz| bz.panel.press_row(usize::from(i))) {
                    c.biz_pick_row(s, &t);
                }
            }
            BizBtn::FrontDir(d) => {
                if let Some(bz) = c.biz.as_mut() {
                    bz.fp.press_dir(usize::from(d));
                }
            }
            BizBtn::FrontRow(k) => {
                if let Some(bz) = c.biz.as_mut() {
                    bz.fp.press_row(usize::from(k));
                }
            }
            BizBtn::FrontOk => c.front_ok(s),
            BizBtn::FrontCancel => c.front_cancel(s),
            BizBtn::Level(d) => c.level_step(d),
            BizBtn::Edit => {
                // one focus for every edit box (`DAT_007B3B80`): the clipboard's goes
                if let Some(bz) = c.biz.as_mut() {
                    bz.panel.focus = true;
                    bz.panel.key_ms = crate::street_balloons::now_ms();
                    self.clip.focus = false;
                }
            }
            BizBtn::Bg | BizBtn::FrontBg | BizBtn::PanelBg => {}
        }
        self.ord.sel = Some(c);
    }

    /// Edit / the target row on a Set up business card: the panel again (0x5BAE40). False for other cards.
    pub(super) fn biz_reopen(&mut self, s: &Session) -> bool {
        if !self.card_sel_active() || !self.ord.sel.as_ref().is_some_and(|c| c.class == 2) {
            return false;
        }
        let t = self.order_targets(s, 9);
        let (max, illegal) = t.lots.max_size();
        // 0x5424B0(1) -> 0x5FBB70: the new box takes the focus only when no other edit box has it (run 73 n)
        let other = self.edit_focus_but_biz();
        if let Some(b) = self.ord.sel.as_mut().and_then(|c| c.biz.as_mut()) {
            b.panel = BizPanel::open(&s.world, max, illegal);
            b.panel.focus &= !other;
        }
        // 0x5BAE40 leaves an open clipboard open under the panel (as 0x5B1D70 case 2, cardsel.rs)
        true
    }

    /// The mouse at (mx, my) (virtual coordinates): the panels' rows under it (0x5420B0 / 0x69DF70) and select mode 6's
    /// hover rectangle on the Rooftop window (0x756790, the flash rectangle with a far end time; gone when the
    /// footprint does not fit). `covered`: a window over the organiser (mapwins.rs) is under the mouse.
    ///
    /// The Rooftop window's update 0x754E30 runs 0x756790 only while that window is the hovered one (its `+0xC`, set
    /// by UI_frame's front-to-back hit test): with the organiser (its cost / level panel, the tools, the page) or a
    /// window in front of it under the mouse, or the mouse off the map, the flash rectangle stays as it was (only
    /// 0x756790 and the ctor write `+0x150`; the draw 0x756FE0 ends it at `+0x154`).
    pub fn biz_hover(&mut self, mx: i32, my: i32, covered: bool) {
        let roof_hovered = !covered && self.hit(mx, my) == Some(Btn::LtMap(super::ltmap::MapBtn::Client));
        let rows: Vec<(i32, i32, i32, i32, Btn)> = self.buttons.iter().copied().filter(|b| matches!(b.4, Btn::Biz(BizBtn::Row(_) | BizBtn::FrontRow(_)))).collect();
        let under = |which: fn(Btn) -> Option<u8>| {
            rows.iter().rev().find(|&&(x, y, w, h, b)| which(b).is_some() && mx >= x && my >= y && mx < x + w && my < y + h).and_then(|&(.., b)| which(b)).map(usize::from)
        };
        let row = under(|b| if let Btn::Biz(BizBtn::Row(i)) = b { Some(i) } else { None });
        let frow = under(|b| if let Btn::Biz(BizBtn::FrontRow(i)) = b { Some(i) } else { None });
        let active = self.card_sel_active();
        let small = self.small;
        let Some(c) = self.ord.sel.as_mut().filter(|_| active) else { return };
        if let Some(b) = c.biz.as_mut() {
            b.panel.hover = row;
            b.fp.hover = frow;
        }
        if !matches!(c.mode, Mode::Business(_)) || !roof_hovered {
            return;
        }
        let Some(v) = self.ltmap.roof.as_mut() else { return };
        let (fx, fy) = if small { ((mx * 4).div_euclid(5), (my * 4).div_euclid(5)) } else { (mx, my) };
        let inside = fx >= v.x && fy >= v.y && fx < v.x + v.w && fy < v.y + v.h;
        let (tx, ty) = v.select_tile_at(fx, fy);
        // the window's sub-kind `+0x1BC` = the entry's size (select mode 6; 8 draws the inner rectangle too)
        if let Mode::Business(size) = c.mode {
            v.sub_kind = u32::from(size);
        }
        v.flash = c.roof_hover(tx, ty).filter(|_| inside).map(|r| (r, crate::street_balloons::now_ms() + 99_999));
    }
}

impl CardSel {
    /// The level arrows (5B1600 zones 0xC5 / 0xC6): `+0x313C` −1 / +1, at 0 / 4 that arrow disabled (2), the other
    /// one enabled again; `+0x3140` cleared, Confirm, row 4 "Level: ...".
    pub(super) fn level_step(&mut self, d: i8) {
        if !self.level_panel {
            return;
        }
        let (me, other) = if d < 0 { (0, 1) } else { (1, 0) };
        if self.level_states[me] == 2 {
            return;
        }
        self.level = (self.level + i32::from(d)).clamp(0, 4);
        self.level_states[me] = if (d < 0 && self.level == 0) || (d > 0 && self.level == 4) { 2 } else { 0 };
        if self.level_states[other] == 2 {
            self.level_states[other] = 0;
        }
        self.update_confirm();
        self.rows[2] = Some(super::cardsel::level_text(self.level).into());
    }

    /// One held step of a level arrow as 0x5B1600 does it, without GU34 (`--keep-bug GU34`): the level steps by one
    /// with no bound (0x5B1600 0x5B1938..0x5B1942 / 0x5B1A21..0x5B1A31 test nothing before the store); the pressed
    /// arrow is disabled (2) only when the level is exactly 0 / 4, and the other arrow's disabled state is cleared.
    /// A level outside 0..4 shows no level text in row 4 (the original passes a stale stack slot, `TODO(verify)`
    /// what that shows). The gauge uses its base sprite plus the low byte of the level (0x471673 / 0x629C20;
    /// 18 synthetic emulator cases checked). A missing sprite is safely omitted, not read past the bank.
    pub(super) fn level_step_unbounded(&mut self, d: i8) {
        if !self.level_panel {
            return;
        }
        let (me, other) = if d < 0 { (0, 1) } else { (1, 0) };
        self.level = self.level.saturating_add(i32::from(d));
        self.level_states[me] = if (d < 0 && self.level == 0) || (d > 0 && self.level == 4) { 2 } else { 0 };
        if self.level_states[other] == 2 {
            self.level_states[other] = 0;
        }
        self.update_confirm();
        self.rows[2] = super::cardsel::level_row(self.level).map(Into::into);
    }
}

/// The business panel of a Set up business card, for the headless driver (playscript.rs `biz`): the shown category
/// and its entries.
impl Organiser {
    /// The business type panel's first shown entry (play scripts).
    pub fn biz_top(&self) -> Option<usize> {
        self.biz().filter(|b| b.panel.open).map(|b| b.panel.top)
    }

    pub fn biz_rows(&self) -> Option<(i32, Vec<String>)> {
        let b = self.biz()?;
        Some((b.panel.cat, b.panel.list().iter().map(|e| format!("{} (type {} group {} size {})", e.name, e.ty, e.group, e.size)).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::reports::RepBtn;
    use super::super::{Btn, Organiser, Page};
    use super::*;
    use crate::gfx::{Art, Frame};
    use formats::save::objects::BitGrid;

    fn session(name: &str) -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::names::init(&g);
        Session::load(&g, name).ok()
    }

    /// The lot grid an entry's map pick uses (0x542540), when it has one.
    fn entry_grid<'a>(t: &'a TargetLists, e: &BizEntry) -> Option<&'a BitGrid> {
        if e.group == 2 {
            Some(&t.lots.centre)
        } else if matches!(e.size, 1 | 3 | 8 | 9) {
            t.lots.of_size(e.size)
        } else {
            None
        }
    }

    /// The panel's lists on Week 25.011: the categories follow the largest lot size and the centre lots (0x5AB220
    /// in the emulator: `+0x3148` = 0, `+0x314C` = 1, every verb enabled).
    #[test]
    fn business_panel_lists_week25() {
        let Some(s) = session("Week 25.011") else { return };
        let t = TargetLists::build(&s.world, s.player());
        let (max, illegal) = t.lots.max_size();
        assert_eq!((max, illegal), (0, true));
        assert_eq!(t.verb_states(), [[0; 8]; 4]);
        let l = entries(&s.world, max, illegal);
        for v in &l[..4] {
            assert!(v.iter().all(|e| i32::from(e.size) <= max));
        }
        for v in &l {
            assert!(v.windows(2).all(|p| latin1(&p[0].name) <= latin1(&p[1].name)));
        }
        assert_eq!(l[4].len(), 15);
        assert!(l[4].iter().all(|e| e.group == 2 && e.size == 1 && !e.name.is_empty()));
        // the full lists (size 9, illegal): 0x541510's groups
        let all = entries(&s.world, 9, true);
        assert!(all[1].iter().any(|e| e.group == 6) && all[3].iter().all(|e| e.group == 7) && all[2].iter().all(|e| e.group == 9));
        assert!(all[1].iter().all(|e| e.ty != 0x7C && e.ty != 0x8B));
        let p = BizPanel::open(&s.world, 9, true);
        assert!(p.open && p.cat == 0 && p.tabs[0] == 1 && !p.sel_on);
        assert_eq!(p.page_states(), (2, if all[0].len() > ROWS { 0 } else { 2 }));
    }

    /// Run 79 k (owner play-test: "Whorehouse does not appear in the list"): 0x541510 puts all 15 illegal types on
    /// the fifth tab whenever `+0x314C` is set (a block centre lot with one of our buildings beside it), with no
    /// condition per type, front or lieutenant. Sorted by name (0x541860), Whorehouse (type 14) is the last of the
    /// 15, so with 11 rows (0x541FA0) it is on the second page: page down (or typing "W") shows it.
    #[test]
    fn whorehouse_on_the_illegal_tab_second_page_week25() {
        let Some(s) = session("Week 25.011") else { return };
        let t = TargetLists::build(&s.world, s.player());
        let (max, illegal) = t.lots.max_size();
        assert!(illegal);
        let mut p = BizPanel::open(&s.world, max, illegal);
        p.press_tab(4);
        assert_eq!(p.cat, 4);
        let names: Vec<&str> = p.list().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names.len(), 15);
        let k = names.len() - 1;
        assert_eq!((k, p.list()[k].ty), (14, 14), "the last row of the sorted list");
        // a page is 11 rows in the original, the rows wholly on the page with GU33 (page_rows)
        let r = p.rows;
        assert_eq!(r, page_rows());
        assert!(k >= r && p.top == 0, "not on the first page");
        assert_eq!(p.page_states(), (2, 0), "page down enabled");
        p.page(1);
        assert_eq!(p.top, 15 - r);
        assert!(k - p.top < r, "shown after page down");
        if r == ROWS {
            // the original: the last type is in the 11th row, under the page's bottom edge (GU33)
            assert_eq!(k - p.top, ROWS - 1);
        }
        // typing W finds it (0x541B90)
        p.press_tab(0);
        p.press_tab(4);
        assert!(p.type_char('W', 24, 0));
        assert!(p.current().is_some_and(|e| !e.name.is_empty()));
        // no illegal tab without a centre lot (0x541400 adds the 15 only with `+0x314C`)
        let none = entries(&s.world, max, false);
        assert!(none[4].is_empty());
    }

    fn card(layer1: BitGrid, mode: Mode) -> CardSel {
        CardSel {
            class: 2,
            list: None,
            grid_from: None,
            sel: BitGrid { data: vec![0; layer1.data.len()].into(), ..layer1.clone() },
            layer1,
            table: Default::default(),
            mode,
            needs: false,
            location: false,
            person_mode: false,
            person_needed: false,
            blocks: false,
            recruit: 0,
            person: None,
            price: 0,
            level: 2,
            rows: [None, None, None],
            go_to: None,
            confirm: false,
            cost: false,
            level_panel: false,
            level_states: [0, 0],
            biz: None,
            taken: Vec::new(),
        }
    }

    /// The footprints of select mode 6 (0x756790 / 0x756A60 / 0x4EE080) on a hand-made selectable grid.
    #[test]
    fn mode6_footprints() {
        let mut g = BitGrid { w: 20, h: 20, data: vec![0; 50].into() };
        for (x, y) in [(6, 6), (7, 6), (8, 6), (6, 7), (8, 7), (6, 8), (7, 8), (8, 8), (12, 12)] {
            gset(&mut g, x, y);
        }
        let mut c = card(g, Mode::Business(3));
        // size 3: the middle of a side; a horizontal row at (7, 6), a vertical one at (6, 7), nothing at a corner
        assert_eq!(c.roof_hover(7, 6), Some((120, 120, 180, 140)));
        assert_eq!(c.roof_hover(6, 7), Some((120, 120, 140, 180)));
        assert_eq!(c.roof_hover(6, 6), None);
        assert!(c.roof_press6(7, 8));
        assert_eq!(targets::cells(&c.sel), vec![(6, 8), (7, 8), (8, 8)]);
        // size 8 / 9: the block's inner 3 x 3 from any selectable tile of it
        c.mode = Mode::Business(8);
        assert_eq!(c.roof_hover(12, 12), Some((220, 220, 280, 280)));
        assert!(c.roof_press6(6, 6));
        assert_eq!(targets::cells(&c.sel).len(), 8);
        c.mode = Mode::Business(9);
        assert!(c.roof_press6(8, 8));
        assert_eq!(targets::cells(&c.sel).len(), 9);
        // size 1: the tile itself; a size the hover does not know: nothing
        c.mode = Mode::Business(1);
        assert_eq!(c.roof_hover(12, 12), Some((240, 240, 260, 260)));
        assert_eq!(c.roof_hover(11, 12), None);
        c.mode = Mode::Business(0);
        assert_eq!(c.roof_hover(12, 12), None);
    }

    /// The City Plan's block press in mode 6 (0x4ED9B0 / 0x4EDEE0 / 0x4EE080): zoom when the block's selectable count is
    /// not the size (sizes 1 / 3), else the footprint.
    #[test]
    fn mode6_plan_press() {
        let Some(s) = session("Week 25.011") else { return };
        let w = &s.world;
        let mut g = targets::tile_grid(w);
        for (x, y) in [(7, 6), (6, 7), (7, 7), (12, 12)] {
            gset(&mut g, x, y);
        }
        let mut c = card(g, Mode::Business(1));
        // block (1, 1): three selectable tiles, size 1 -> zoom onto its centre; block (2, 2): one -> that tile
        assert_eq!(c.plan_press6(w, 1, 1), PlanPress::Zoom(7 * 0x60 + 0x30, 7 * 0x60 + 0x30));
        assert_eq!(c.plan_press6(w, 2, 2), PlanPress::Changed);
        assert_eq!(targets::cells(&c.sel), vec![(12, 12)]);
        // size 3 with three tiles: (2, 1) of the block is (7, 6), a horizontal row
        c.mode = Mode::Business(3);
        assert_eq!(c.plan_press6(w, 1, 1), PlanPress::Changed);
        assert_eq!(targets::cells(&c.sel), vec![(6, 6), (7, 6), (8, 6)]);
        // size 9 on a block without lots: still the inner 3 x 3 (0x4ED9B0 never zooms for 8 / 9)
        c.mode = Mode::Business(9);
        assert_eq!(c.plan_press6(w, 5, 5), PlanPress::Changed);
        assert_eq!(targets::cells(&c.sel).len(), 9);
    }

    /// The front panel's links (a size-3 building's three directions) and its rows.
    #[test]
    fn automatic_front_uses_the_first_eligible_direction() {
        assert_eq!(automatic_front(0), None);
        for bits in 1..=u8::MAX {
            let first = (0..DIRS.len()).find(|i| bits & (1 << i) != 0);
            assert_eq!(automatic_front(bits), first, "mask {bits:08b}");
        }
    }

    #[test]
    fn front_panel_presses() {
        let mut fp = FrontPanel { ok: 2, dirs: [0, 0, 2, 2, 0, 2, 2, 0], rows: vec!["N".into(), "NE".into(), "S".into(), "NW".into()], ..Default::default() };
        for a in [7usize, 0, 1] {
            for b in [7usize, 0, 1] {
                fp.links[a][b] = true;
            }
        }
        // row 2 = the third candidate = S
        fp.press_row(2);
        assert_eq!((fp.dir, fp.dirs), (4, [0, 0, 2, 2, 1, 2, 2, 0]));
        assert_eq!(fp.picked[..4], [false, false, true, false]);
        assert_eq!(fp.ok, 1);
        // the N button takes NE and NW along
        fp.press_dir(0);
        assert_eq!(fp.dirs, [1, 1, 2, 2, 0, 2, 2, 1]);
        assert_eq!(fp.picked[..4], [true, true, false, true]);
    }

    /// Through the organiser: Orders, Business, Set up business, a business type with lots, a lot on the Rooftop window
    /// (hover rectangle, press), the front of an illegal business, Confirm: a plan of type 9 with the group / type.
    fn set_up_business_ui(name: &str) {
        set_up_business_ui_ed(name, false);
    }

    /// [`set_up_business_ui`]; `fan`: the Fan edition's cover read-outs (docs/fan_qol.md item 3) are checked too.
    fn set_up_business_ui_ed(name: &str, fan: bool) {
        let Some(mut s) = session(name) else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || crate::rooftop::art().is_none() || recs().is_none() {
            return;
        }
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let tag = format!("{}{}", name.replace(' ', "_"), if fan { "_fan" } else { "" });
        let png = |f: &Frame, step: &str| {
            let _ = std::fs::write(std::env::temp_dir().join(format!("bizcard_{tag}_{step}.png")), platform::png::encode(&f.px, 800, 600));
        };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let t = o.targets_for(&s);
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0))] {
            let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        // the verb is disabled without lots (0x5AB220)
        if t.lots.none() {
            assert!(find(&o, Btn::Rep(RepBtn::Verb(1))).is_none());
            return;
        }
        let (x, y) = find(&o, Btn::Rep(RepBtn::Verb(1))).expect("Set up business verb");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        let c = o.ord.sel.clone().expect("Set up business card");
        assert_eq!((c.class, c.mode, c.confirm), (2, Mode::None, false));
        let b = c.biz.as_ref().unwrap();
        assert!(b.panel.open && b.need_location && !o.clip.open);
        assert_eq!(c.rows[1].as_deref(), Some(formats::tables::ui_text::exe(0x7A4058)));
        png(&f, "open");
        let Some((cat, row)) = (0..5).flat_map(|k| (0..b.panel.lists[k].len()).map(move |i| (k, i))).find(|&(k, i)| {
            let e = &b.panel.lists[k][i];
            entry_grid(&t, e).is_some_and(|g| plans::gcount(g) > 0)
        }) else {
            return;
        };
        if b.panel.cat != cat as i32 {
            let (x, y) = find(&o, Btn::Biz(BizBtn::Tab(cat as u8))).expect("tab");
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        while row >= o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.top + o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.rows {
            let (x, y) = find(&o, Btn::Biz(BizBtn::Page(1))).expect("page down");
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let top = o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.top;
        let (x, y) = find(&o, Btn::Biz(BizBtn::Row((row - top) as u8))).expect("row");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        let c = o.ord.sel.clone().unwrap();
        let e = c.biz.as_ref().unwrap().panel.current().cloned().unwrap();
        assert_eq!(c.mode, Mode::Business(e.size));
        assert_eq!(Some(&c.layer1), entry_grid(&t, &e));
        png(&f, "type");
        // a fitting tile on the Rooftop window, the hover rectangle there, a press
        let (tx, ty) = c.layer1_cells().into_iter().find(|&(x, y)| c.roof_hover(x, y).is_some()).expect("a fitting lot");
        let now = crate::street_balloons::now_ms();
        o.ltmap.roof.as_mut().unwrap().centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, now);
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.clone().unwrap();
        let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
        o.biz_hover(x, y, false);
        assert!(o.ltmap.roof.as_ref().unwrap().flash.is_some(), "hover rectangle");
        o.draw(&mut f, &art, &s);
        png(&f, "hover");
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        png(&f, "picked");
        let c = o.ord.sel.clone().unwrap();
        let b = c.biz.as_ref().unwrap();
        assert!(!b.need_location && c.cost && plans::gcount(&c.sel) > 0, "{:?}", c.rows);
        assert_eq!(c.rows[0].as_deref(), Some(type_name(&s.world, e.ty, e.group).as_str()));
        // The cost panel (595, 430) lies over the Rooftop window (behind the organiser, 0x62E620): drawn after it and
        // taking the mouse there (0x590940 returns 10 on its background); the same for Adjust protection's arrows.
        let v = o.ltmap.roof.clone().unwrap();
        let in_map = |x: i32, y: i32| x >= v.x && y >= v.y && x < v.x + v.w && y < v.y + v.h;
        let (px, py) = find(&o, Btn::Biz(BizBtn::PanelBg)).expect("cost panel");
        assert!(in_map(px, py));
        assert_eq!(o.hit(px, py), Some(Btn::Biz(BizBtn::PanelBg)));
        let mut g = Frame::new(800, 600);
        org_rec::draw_spr(&mut g, crate::org_art::get().unwrap(), recs().unwrap().panel, 0, o.ox, o.oy);
        // the panel's opaque pixels show in the frame but where the price / cash digits lie over it
        let &(bx, by, bw, bh, _) = o.buttons.iter().rev().find(|b| b.4 == Btn::Biz(BizBtn::PanelBg)).unwrap();
        let idx: Vec<usize> = (by..by + bh).flat_map(|y| (bx..bx + bw).map(move |x| (y * 800 + x) as usize)).filter(|&i| g.px[i] != 0).collect();
        let same = idx.iter().filter(|&&i| f.px[i] == g.px[i]).count();
        assert!(idx.len() > 1000 && same * 10 > idx.len() * 9, "the cost panel over the map: {same} / {}", idx.len());
        // the mouse over the cost panel: the organiser is the hovered window, the Rooftop's 0x756790 does not run and
        // its flash rectangle stays as it was (also with a window over the organiser on the map)
        let mark = Some(((1, 2, 3, 4), 7));
        o.ltmap.roof.as_mut().unwrap().flash = mark;
        o.biz_hover(px, py, false);
        assert_eq!(o.ltmap.roof.as_ref().unwrap().flash, mark, "no hover flash under the cost panel");
        o.biz_hover(x, y, true);
        assert_eq!(o.ltmap.roof.as_ref().unwrap().flash, mark, "no hover flash under a window");
        o.biz_hover(x, y, false);
        assert_ne!(o.ltmap.roof.as_ref().unwrap().flash, mark, "the Rooftop window hovered again");
        // Adjust protection's panel alone (the cost panel's background, pushed after it, would take the arrows)
        let cost = std::mem::replace(&mut o.ord.sel.as_mut().unwrap().cost, false);
        o.ord.sel.as_mut().unwrap().level_panel = true;
        o.draw(&mut f, &art, &s);
        for d in [-1i8, 1] {
            let (ax, ay) = find(&o, Btn::Biz(BizBtn::Level(d))).expect("level arrow");
            assert!(in_map(ax, ay), "arrow {d} over the map");
            assert_eq!(o.hit(ax, ay), Some(Btn::Biz(BizBtn::Level(d))));
        }
        o.ord.sel.as_mut().unwrap().level_panel = false;
        o.ord.sel.as_mut().unwrap().cost = cost;
        o.draw(&mut f, &art, &s);
        if b.fp.open {
            // several fronts: the first candidate, OK
            let (x, y) = find(&o, Btn::Biz(BizBtn::FrontRow(0))).expect("front row");
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            png(&f, "front");
            let (x, y) = find(&o, Btn::Biz(BizBtn::FrontOk)).expect("front OK");
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let c = o.ord.sel.clone().unwrap();
        if e.group == 2 {
            assert!(c.rows[1].as_deref().is_some_and(|r| r.starts_with("Behind ")), "{:?}", c.rows);
        }
        assert!(c.confirm, "{:?}", c.rows);
        let card = c.order_card(&s.world, 9, 1, 0, 0);
        let (mx, my) = plans::gcentre(&c.sel).unwrap();
        assert_eq!((card.kind, card.f_48, card.f_49, i32::from(card.pos.x), i32::from(card.pos.y)), (9, e.group, e.ty as u8, mx, my));
        let lt = o.lt.unwrap();
        let before = sim::order_issue::plan_lines(&s.world, lt).len();
        let (x, y) = find(&o, Btn::Ord(super::super::orders::OrdBtn::Give)).expect("Confirm enabled");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        png(&f, "given");
        if sim::order_issue::plan_lines(&s.world, lt).len() > before {
            let sim::world::ObjData::T1F(p) = &s.world.obj(lt).data else { panic!("{}", formats::tables::ui_text::exe(0x7BEF34)) };
            let q = p.plans_a.iter().rev().find(|q| q.head.f_10 == 9).expect("the plan");
            assert_eq!((q.head.f_48, q.head.f_49, i32::from(q.head.pos_14.x), i32::from(q.head.pos_14.y)), (e.group, e.ty as u8, mx, my));
            assert!(o.ord.view.is_some() && o.ord.sel.is_none());
        } else {
            assert!(!o.ord.msg.is_empty());
        }
    }

    fn named(names: &[&str]) -> BizPanel {
        let list: Vec<BizEntry> = names.iter().enumerate().map(|(i, n)| BizEntry { name: n.to_string(), ty: i as i32, group: 2, size: 1 }).collect();
        let mut lists: [Vec<BizEntry>; 5] = Default::default();
        lists[0] = list;
        let tabs = [0, 2, 2, 2, 2];
        let mut p = BizPanel { open: true, tabs, cat: -1, lists, top: 0, sel: 0, sel_on: false, hover: None, typed: String::new(), focus: true, key_ms: 0, rows: ROWS };
        assert!(p.choose());
        p
    }

    /// A panel of `n` made-up names (sorted) with `rows` rows a page.
    fn paged(n: usize, rows: usize) -> BizPanel {
        let names: Vec<String> = (0..n).map(|i| format!("T{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut p = named(&refs);
        p.rows = rows;
        p
    }

    /// Issue #17 (GU33): a list of 15 (the illegal tab) on the original's 11-row pages puts the last entry, after
    /// page down, in the 11th row, which lies under the page's bottom edge (never seen). With GU33 a page is the
    /// rows on the page (10): page down shows entries 6..15 with the last in the 10th row, the count reads
    /// "1-10" / "of 15" then "6-15" / "of 15", the wheel moves one row a notch inside the list, and typing or the
    /// keys keep the chosen entry on the shown rows.
    #[test]
    fn gu33_last_illegal_type_on_a_shown_row() {
        use super::super::clipboard::{VK_DOWN, VK_NEXT};
        // the original's paging: the last of 15 in row 10 (the hidden one)
        let mut o = paged(15, ROWS);
        o.page(1);
        assert_eq!((o.top, 14 - o.top), (4, ROWS - 1));
        // GU33: ten rows a page
        let shown = ROWS - 1;
        let mut p = paged(15, shown);
        assert_eq!(p.shown_range(), Some((1, 10, 15)));
        assert_eq!(p.page_states(), (2, 0));
        p.page(1);
        assert_eq!(p.top, 5);
        assert!(14 - p.top < shown, "the last entry is on a shown row");
        assert_eq!(p.shown_range(), Some((6, 15, 15)));
        assert_eq!(p.page_states(), (0, 2), "page down off at the end");
        assert!(p.press_row(shown - 1) && p.current().is_some_and(|e| e.name == "T14"));
        p.page(-1);
        assert_eq!(p.top, 0);
        // the wheel: one row a notch (negative = towards the player, down the list), kept inside the list
        assert!(p.scroll(-1));
        assert_eq!(p.top, 1);
        p.scroll(-10);
        assert_eq!(p.top, 5);
        assert!(!p.scroll(-1), "no further than the last page");
        p.scroll(3);
        assert_eq!(p.top, 2);
        p.scroll(10);
        assert_eq!(p.top, 0);
        assert!(!p.scroll(1));
        // the chosen entry stays chosen while the list scrolls
        assert!(p.press_row(0));
        p.scroll(-2);
        assert_eq!((p.sel, p.sel_on, p.row_state(0)), (0, true, 0));
        // typing the last name: top = count - 10
        p.choose();
        for c in "T14".chars() {
            p.type_char(c, 24, 0);
        }
        assert_eq!((p.sel, p.top), (14, 5));
        // Down to the end keeps the chosen row on the page; PgDn ends on the last page
        p.choose();
        for _ in 0..20 {
            p.key(VK_DOWN);
            assert!(p.sel >= p.top && p.sel < p.top + shown, "sel {} top {}", p.sel, p.top);
        }
        assert_eq!((p.sel, p.top), (14, 5));
        p.choose();
        p.key(VK_NEXT);
        p.key(VK_NEXT);
        assert_eq!(p.top, 5);
        // a list that fits one page has no count and does not scroll
        let mut q = paged(shown, shown);
        assert_eq!((q.shown_range(), q.scroll(-1), q.page_states()), (None, false, (2, 2)));
    }

    /// GU33: the page's rows come from the install's row records and the page clip: the rows whose record lies
    /// wholly above the page's bottom edge, and the last of the 11 does not (needs the install's executable:
    /// `OPENGOC_GAME_EXE` / `OPENGOC_GAME_DIR`). Without the switch a page is the original's 11 rows.
    #[test]
    fn gu33_page_rows_from_the_records() {
        if !crate::fixes::global().has("GU33") {
            assert_eq!(page_rows(), ROWS);
        }
        let Some(exe) = formats::test_game_dir().and_then(|g| g.read_executable().ok()) else { return };
        let Some(cr) = clipboard::Recs::load(&exe) else { return };
        let bottom = 48 + super::super::PAGE_ART_H;
        let n = rows_on_page(&cr.rows);
        let end = |i: usize| cr.rows[i].r800.y + cr.rows[i].r800.h;
        assert!(n < ROWS, "the last row record ends below the page ({} > {bottom})", end(ROWS - 1));
        assert!((0..n).all(|i| end(i) <= bottom) && end(n) > bottom);
        // the count lines go under the page-down arrow, beside the rows (not over them) and on the page
        let (up, down) = (cr.up.r800, cr.down.r800);
        assert!(down.y > up.y && up.x == down.x);
        assert!(cr.rows.iter().all(|r| r.r800.x + r.r800.w <= down.x), "the arrows are right of the rows");
    }

    /// Run 73 l: 0x541B90 / 0x5418D0 on the edit box's text: case-sensitive prefix search, the walk back stops at
    /// index 1 (GU18), top <= count - 11, not found / empty = nothing chosen; Backspace, Enter (focus off), a tab
    /// change empties the box (0x5419F0).
    #[test]
    fn panel_typed_search() {
        let names: Vec<String> = (0..20).map(|i| format!("{}{}", (b'A' + i as u8 / 2) as char, i)).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        // A0 A1 B2 B3 C4 C5 .. J18 J19
        let mut p = named(&refs);
        assert!(p.type_char('C', 24, 0));
        assert_eq!((p.sel, p.top, p.sel_on), (4, 4, true));
        assert!(p.type_char('5', 24, 0));
        assert_eq!((p.sel, p.top), (5, 5));
        // near the end the top stops at count - 11
        p.type_char('\u{8}', 24, 0);
        p.type_char('\u{8}', 24, 0);
        assert!(p.typed.is_empty() && !p.sel_on);
        assert!(p.type_char('J', 24, 0));
        assert_eq!((p.sel, p.top), (18, 9));
        // trailing spaces are cut; not found: nothing chosen
        assert!(p.type_char(' ', 24, 0));
        assert_eq!(p.sel, 18);
        p.type_char('\u{8}', 24, 0);
        assert!(!p.type_char('x', 24, 0));
        assert!(!p.sel_on);
        // case-sensitive: "a" finds nothing
        p.typed.clear();
        assert!(!p.type_char('a', 24, 0));
        // GU18: "A" finds A1, not A0
        p.typed.clear();
        if !crate::fixes::global().has("GU18") {
            assert!(p.type_char('A', 24, 0));
            assert_eq!(p.sel, 1);
        }
        // at most 24 characters
        p.typed.clear();
        for _ in 0..30 {
            p.type_char('Z', 24, 0);
        }
        assert_eq!(p.typed.len(), 24);
        // Enter drops the focus; then the box takes nothing
        p.type_char('\r', 24, 0);
        assert!(!p.focus);
        assert!(!p.type_char('B', 24, 0));
        assert_eq!(p.typed.len(), 24);
        // a tab change empties it
        p.choose();
        assert!(p.typed.is_empty() && !p.sel_on && p.top == 0);
    }

    /// Run 73 l: the keys of 0x5420B0 move the chosen row and the page (Down / PgDn / Up / PgUp).
    #[test]
    fn panel_keys() {
        use super::super::clipboard::{VK_DOWN, VK_NEXT, VK_PRIOR, VK_UP};
        let names: Vec<String> = (0..30).map(|i| format!("N{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut p = named(&refs);
        assert!(p.key(VK_DOWN));
        assert_eq!((p.sel, p.top, p.sel_on), (1, 0, true));
        for _ in 0..10 {
            p.key(VK_DOWN);
        }
        assert_eq!((p.sel, p.top), (11, 1));
        assert!(p.key(VK_NEXT));
        assert_eq!((p.sel, p.top), (12, 12));
        p.key(VK_NEXT);
        assert_eq!((p.sel, p.top), (19, 19));
        p.key(VK_DOWN);
        p.key(VK_DOWN);
        p.key(VK_DOWN);
        assert_eq!((p.sel, p.top), (22, 19));
        assert!(p.key(VK_UP));
        assert_eq!((p.sel, p.top), (21, 19));
        assert!(p.key(VK_PRIOR));
        assert_eq!((p.sel, p.top), (8, 8));
        p.key(VK_PRIOR);
        assert_eq!((p.sel, p.top), (0, 0));
        p.key(VK_UP);
        assert_eq!((p.sel, p.top), (0, 0));
        assert!(!p.key(0x41));
        // a short list (GU21 in the original): kept inside it here
        let mut q = named(&["A", "B", "C"]);
        for _ in 0..15 {
            q.key(VK_DOWN);
        }
        assert_eq!((q.sel, q.top), (2, 0));
        q.key(VK_NEXT);
        assert_eq!((q.sel, q.top), (2, 0));
        assert!(q.type_char('C', 24, 0));
        assert_eq!((q.sel, q.top), (2, 0));
    }

    /// Run 73 l, Week 25.011: the Set up business card's panel takes typed characters (its edit box has the focus
    /// when it opens): the found entry is chosen as a row press (0x542540: select mode 6 with its size, its lot
    /// grid); Down moves the chosen row without 0x542540; Enter drops the focus.
    #[test]
    fn panel_typing_week25() {
        let Some(mut s) = session("Week 25.011") else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || crate::rooftop::art().is_none() || recs().is_none() {
            return;
        }
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let t = o.targets_for(&s);
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0))] {
            let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let (x, y) = find(&o, Btn::Rep(RepBtn::Verb(1))).expect("Set up business verb");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        assert!(o.keys_box_open() && o.biz_panel_open());
        assert!(find(&o, Btn::Biz(BizBtn::Edit)).is_some());
        let p = o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.clone();
        assert!(p.focus && p.list().len() > 3);
        // the third entry's first two letters (the walk back may stop on an earlier entry with the same start)
        let want = p.list()[3].name.clone();
        let prefix: String = want.chars().take(2).collect();
        let first = p.list().iter().position(|e| e.name.starts_with(&prefix)).unwrap();
        for c in prefix.chars() {
            assert!(o.biz_char(&mut s, c));
        }
        let c = o.ord.sel.clone().unwrap();
        let pn = &c.biz.as_ref().unwrap().panel;
        assert!(pn.sel_on && pn.typed == prefix);
        assert!(pn.sel == first || (first == 0 && pn.sel == 1), "{} {first}", pn.sel);
        let e = pn.current().cloned().unwrap();
        assert!(e.name.starts_with(&prefix));
        assert_eq!(c.mode, Mode::Business(e.size));
        assert_eq!(Some(&c.layer1), entry_grid(&t, &e));
        o.draw(&mut f, &art, &s);
        // Down: the next row chosen, no 0x542540 (mode / grid stay)
        let before = (c.mode, c.layer1.clone());
        assert!(o.biz_key(super::super::clipboard::VK_DOWN));
        let c2 = o.ord.sel.clone().unwrap();
        assert_eq!(c2.biz.as_ref().unwrap().panel.sel, pn.sel + 1);
        assert_eq!((c2.mode, c2.layer1.clone()), before);
        // Enter: the focus goes, characters go to nobody here
        assert!(o.biz_drop_focus());
        assert!(!o.biz_char(&mut s, 'Q'));
        // a click on the box gives it back
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::Biz(BizBtn::Edit)).unwrap();
        o.click(&mut s, x, y);
        assert!(o.biz_char(&mut s, '\u{8}'));
    }

    /// Run 73 n, Week 25.011: the panel's box takes the focus when it opens only if no other edit box has it
    /// (0x5424B0(1) -> 0x5FBB70, `DAT_007B3B80`): with the clipboard open and its search box focused the panel opens
    /// without it (typed characters stay the clipboard's); with the clipboard's box unfocused the panel takes it.
    #[test]
    fn panel_focus_at_open_week25() {
        let Some(mut s) = session("Week 25.011") else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || crate::rooftop::art().is_none() || recs().is_none() {
            return;
        }
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        for clip_focus in [true, false] {
            let mut o = Organiser::new();
                o.page = Page::Lieutenants;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0))] {
                let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
                o.click(&mut s, x, y);
                o.draw(&mut f, &art, &s);
            }
            o.clip_click(&mut s, super::super::clipboard::ClipBtn::Open);
            assert!(o.clip.open && o.clip.focus, "the clipboard's box has the focus");
            if !clip_focus {
                assert!(o.clip_drop_focus());
            }
            o.draw(&mut f, &art, &s);
            let (x, y) = find(&o, Btn::Rep(RepBtn::Verb(1))).expect("Set up business verb");
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            assert!(o.biz_panel_open());
            let focus = o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.focus;
            if o.clip.open && o.clip.focus {
                assert!(!focus, "another box has the focus: the panel's box opens without it");
                assert!(!o.biz_char(&mut s, 'A'), "characters are not the panel's");
                assert!(o.edit_focus(), "the hot keys stay off (the clipboard's box)");
            } else {
                assert!(!clip_focus || !o.clip.open, "the clipboard kept the focus when it stayed open");
                assert!(focus, "no other focus: the panel's box takes it");
            }
            // Edit (the panel again, 0x5BAE40): the same rule
            if clip_focus && o.clip.open {
                assert!(o.biz_reopen(&s));
                assert!(!o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel.focus);
            }
        }
    }

    /// The front panel's row zones (emulated original: 0x590E10 run with eight rows, x 572..730, y 236..399): the rows
    /// overlap and the first one wins; the port gave the shared lines to the lower row.
    #[test]
    #[ignore = "requires an installed game"]
    fn front_row_zones_match_the_original() {
        let g = formats::test_game_dir().expect("select an installed game");
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let s = Session::new_game(&g, "Scene2.dat").expect("load Scene2");
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // Scene 2 starts without a lot to set up, so its Set up verb is off: the card is opened directly
        let kind = (0..32).find(|&k| super::super::reports::card_class(k) == 2).expect("the Set up business order");
        o.ord.open = true;
        o.card_open(&s, kind, None);
        let c = o.ord.sel.as_mut().filter(|c| c.class == 2).expect("the Set up business card");
        let rows = (0..8).map(|i| format!("Row {i}")).collect();
        c.biz.as_mut().unwrap().fp = FrontPanel { open: true, ok: 2, cancel: 2, dirs: [2; 8], rows, at: (40, 40), ..Default::default() };
        o.draw(&mut f, &art, &s);
        let starts = [246, 268, 286, 303, 321, 338, 355, 373];
        for x in [572, 573, 650, 729, 730] {
            for y in 240..=396 {
                let row = starts.iter().rposition(|&a| y >= a).filter(|_| y <= 388 && (573..=729).contains(&x));
                let got = o.hit(x, y).filter(|b| matches!(b, Btn::Biz(BizBtn::FrontRow(_))));
                assert_eq!(got, row.map(|i| Btn::Biz(BizBtn::FrontRow(i as u8))), "x {x} y {y}");
            }
        }
    }

    /// Run 77 g, GU23: the Set up business card taken to the City Plan spread (right page 2's map button) keeps its
    /// panels of 0x471280 (drawn on every left page but 10's right page) and the job card; its front panel is drawn
    /// there but `Org_hit_front_panel` 0x590E10 / 0x69E110 run on left page 3 only, so in the original its rows and
    /// OK / Cancel take no press on the spread (the map behind does); `--fix-bug GU23` makes them work there. The
    /// Recruit card's type group and the business type panel (0x473A70) are left page 3's only.
    #[test]
    fn front_panel_on_map_spread_gu23() {
        use super::super::accountant::AccBtn;
        use super::super::pages::PgBtn;
        let Some(mut s) = session("Week 25.011") else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::other_recs().is_none() || crate::rooftop::art().is_none() || recs().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0)), Btn::Rep(RepBtn::Verb(1))] {
            let Some((x, y)) = find(&o, b) else { return };
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let Some(c) = o.ord.sel.as_mut().filter(|c| c.class == 2) else { return };
        // a front panel with two candidates (as 0x69DAB0 opens it), no row chosen yet
        let b = c.biz.as_mut().unwrap();
        b.fp = FrontPanel { open: true, ok: 2, cancel: 0, dirs: [0, 2, 0, 2, 2, 2, 2, 2], rows: vec!["Gym".into(), "Bar".into()], at: (40, 40), ..Default::default() };
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Biz(BizBtn::FrontRow(0))).is_some() && find(&o, Btn::Biz(BizBtn::FrontCancel)).is_some(), "left page 3");
        // run 77 h: the mouse on row 0 lights it (0x69DF70 writes the states `+0x34D0` each frame on left page 3)
        let (hx, hy) = find(&o, Btn::Biz(BizBtn::FrontRow(0))).unwrap();
        o.biz_hover(hx, hy, false);
        o.draw(&mut f, &art, &s);
        let states = |o: &Organiser| o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().fp.states;
        assert_eq!(states(&o)[..2], [1, 0]);
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::Acc(AccBtn::MapExpand)).expect("the City Plan's map button");
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert_eq!(o.page, Page::Maps);
        o.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("bizcard_spread_front.png"), platform::png::encode(&f.px, 800, 600));
        assert!(find(&o, Btn::Biz(BizBtn::Tab(0))).is_none(), "no business type panel on the spread");
        let fixed = crate::fixes::global().has("GU23");
        for b in [BizBtn::FrontBg, BizBtn::FrontRow(0), BizBtn::FrontRow(1), BizBtn::FrontCancel] {
            assert_eq!(find(&o, Btn::Biz(b)).is_some(), fixed, "{b:?} on the spread (GU23 {fixed})");
        }
        if !fixed {
            // the panel's place over the map belongs to the City Plan behind
            let r = recs().unwrap();
            let (rx, ry) = r.front_rows[0].at(&f, o.ox, o.oy);
            assert_eq!(o.hit(rx + 4, ry + 4), Some(Btn::Pg(PgBtn::MapClick)));
            // run 77 h: 0x69DF70 does not run on the spread: the states keep their last page-3 values, the mouse on
            // row 1 lights nothing and row 0 stays lit
            let (rx, ry) = r.front_rows[1].at(&f, o.ox, o.oy);
            o.biz_hover(rx + 4, ry + 4, false);
            o.draw(&mut f, &art, &s);
            assert_eq!(states(&o)[..2], [1, 0], "frozen on the spread");
        } else {
            let (rx, ry) = recs().unwrap().front_rows[1].at(&f, o.ox, o.oy);
            o.biz_hover(rx + 4, ry + 4, false);
            o.draw(&mut f, &art, &s);
            assert_eq!(states(&o)[..2], [0, 1], "GU23: live on the spread");
        }
    }

    #[test]
    #[cfg(feature = "fan-edition")]
    fn set_up_business_ui_week25_fan() {
        set_up_business_ui_ed("Week 25.011", true);
    }

    #[test]
    fn set_up_business_ui_week25() {
        set_up_business_ui("Week 25.011");
    }

    #[test]
    fn set_up_business_ui_sds02() {
        set_up_business_ui("sds.02");
    }
}
