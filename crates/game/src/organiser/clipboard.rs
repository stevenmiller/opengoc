// SPDX-License-Identifier: GPL-3.0-or-later
//! The People / Buildings clipboard (`Org_draw_common_b` 0x473150, run 26 piece F; docs/systems/ui.md "The
//! People / Buildings clipboard"). Opened by the clipboard button `+0x81A` of the Lieutenants page (zone 0xE6,
//! 0x5ED8F0) and by the job card's target row (here: the original's target picker, replacing the City Plan pick
//! for person and building orders).
//!
//! Records: member `+0x13E0` = 0x7AC8E0 (800 set), open flag `+0x2CB4`, mode `+0x2D4C` (0 People, 1 Buildings,
//! 2 / 3 the order-target lists of the job card and the accountant / lawyer pages):
//!
//! | Off | Record | Zone | State |
//! |----:|--------|-----:|-------|
//! | +0x000 | background, file 26 #244 at (48, 272) | – | – |
//! | +0x006 | clip, file 26 #254 at (208, 272) (not on page 0xE) | – | – |
//! | +0x00C | People / Buildings group (355, 495), file 26 #247.., 2 items (tooltips 157 / 158) | 0x2E0.. | `+0x2D58` |
//! | +0x01C | People category tabs (51, 323) #0.., 8 (tooltips 235..242) | 0x318.. | `+0x2CBC` |
//! | +0x02C + 0x10·t | People sub-tabs of tab t (80, 332), 7/3/1/7/4/1/4/3 items (tooltips 243..270) | 0x322.. | `+0x2CCC` |
//! | +0x0AC | Buildings tabs #85.., 7 (tooltips 271..277) | 0x318.. | `+0x2CBC` |
//! | +0x0BC + 0x10·t | Buildings sub-tabs, 8/8/8/6/7/7/7 items (tooltips 278..285) | 0x322.. | `+0x2CCC` |
//! | +0x12C / +0x13C.. | mode 3 tabs "Bribed ..." #209.. (286..292) and their sub-tabs (#0.. of file 29) | | |
//! | +0x1AC | mode 2 tabs, lieutenants / businesses, #224.. (299 / 300) | 0x318.. | |
//! | +0x1CC | Close, file 26 #245/246 (362, 321) | 0xAD | `+0x2CD6` |
//! | +0x1DA / +0x1E8 | page up / down #240 / #241 (367, 381 / 430), not drawn when disabled | 0xAE / 0xAF | `+0x2CD7` / `+0x2CD8` |
//! | +0x202 + 0x14·i | 11 rows (124, 364 + 21 i), 196×21, ink 87 / 181 / 3 | 0xB0 + i | `+0x2D08` (2 = selected) |
//! | +0x2DE + 6·i / +0x320 + 6·i | row marks #252 (mode 3) / #253 (vt +0x3C(gang): bribed) at (322, 362 + 21 i) | – | – |
//!
//! Behaviour (0x50E940 press, 0x50E330 release / keys): a category tab (another one) chooses the tab, the sub-tab
//! group shows only sub-lists that have entries and their filter bit `+0x2D8D..` (0x507B00 / 0x507DC0; a picker's
//! template, here its cleared lists), the first
//! enabled tab / sub-tab is taken when none is chosen (0x5083A0 / 0x508FD0 with `+0x2CB8` = −1); rows show 11
//! entries from `+0x2D3C`, page up / down step by 11 (down: at most to count − 11); a row click selects it (state
//! 2) and, for a person, gives the job card its target (0x5B85F0: only while a new order needs a person); a
//! building row marks its cells on the page map (0x50F050). Row text "%s, %s" (surname, first name, 0x503880),
//! building names vt +0xF8; the lists are sorted (qsort 0x6FE000 after the fill 0x503AF0).
//!
//! Here: all four modes; the lists are built from the World when the clipboard opens by the decoded builders
//! (run 26 piece J, [`build_lists`]): `Clip_build` 0x4FE1A0 = people 0x4FE990 (lists 0..59: count passes 0x500F00,
//! 0x500430 per gang, 0x501130, 0x5012D0, 0x500B50; fill passes 0x501970 citizens, 0x501C80 per gang (0x502240 a
//! lieutenant's squad), 0x502640 unattached, 0x502830 police, the FBI, 0x502C40 building controllers, 0x503120
//! type 0x18, 0x503230 reporters, the mayor, 0x503470 judges, 0x5035D0 DAs) and buildings 0x503AF0 (lists
//! 60..114: count 0x505C60, fill 0x506A90 by the business group vt +0x40 0x61F870), then a qsort per list
//! (0x503760 surname / first name, 0x507450 record name). Tab / sub-tab → list: [`PEOPLE_LISTS`],
//! [`BUILDING_LISTS`] (tab states 0x507B00 / 0x507DC0 with the filter bytes `+0x741..`, [`filter_bit`]).
//! Lists 32..59 ("Bribed …", vt +0x3C(g)) and 111..114 are built (run 27 piece D). Run 29 piece C: modes 2 / 3
//! ([`MODE2_LISTS`], [`MODE3_LISTS`]; the draw 0x473150 hides People / Buildings in them), the row colours / glyph
//! (0x503880) and marks (0x50E000), hover / selected rows, the keys (0x50E330), the typed search (0x50B720 with the
//! edit box `+0x1F6`), the clipboard button's opener chain (0x5ED8F0) and the accountant page's openers (Bribes →
//! mode 3, Police on Payroll; 0x4747C0 / 0x5E84B0). `+0x2C8C` (the marks' gang): no writer (raw .text scan, run
//! 49 f7: only the five reads 0x50E125 / 0x50E146 / 0x50E162 / 0x50F42D / 0x50F582), so heap residue of the
//! uncleared organiser; taken as game `+0x505`. Run 49 f9: the book card's templates (`+0x3185..`, 0x5BC170,
//! [`card_template`], narrowed by 0x50BD30 to the card's sorted target set). The Audit card's mode-2 pick
//! feeds the Audit job card of audit_card.rs (class 0x18, run 30 D; this note's old verify marker was stale, run 50
//! f4). Run 29 piece F:
//! the row's map marks / centring (0x50F3C0 / 0x50F050, organiser/accountant.rs), the edit box's focus and caret
//! (0x5FBB70 / 0x5FAAF0 / 0x5FA7B0), the payroll filter left behind by Close (`ClipUi::payroll_stale`).
//!
//! GU33 (BUGS.md, an OpenGOC improvement, on by default): the 11th row record lies under the book page's bottom edge,
//! so a page is the 10 rows on it ([`page_rows`]); the wheel scrolls the list and a count shows under the arrows.

use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec, TextRec};
use crate::session::Session;
use sim::order_issue::{self as oi, Target, TargetClass};
use sim::world::{ObjData, ObjId, Ref, World};
use std::sync::OnceLock;

/// Member `+0x13E0` (800 set).
pub const MEMBER: u32 = 0x7AC8E0;
/// Rows per page (`+0x202 + 0x14·i`, i < 11).
pub const ROWS: usize = 11;

/// The rows one page of a list drawn on the clipboard's row records shows: the People / Buildings / "Your
/// Lieutenants" / "Bribed" lists (0x473150, every page that shows the clipboard and the job card's picker) and the
/// Set up business type panel (0x541FA0, bizcard.rs). The original pages by [`ROWS`], but the last row record lies
/// below the bottom of the book's page (the page clip ends at `48 + PAGE_ART_H`), so its name is never seen: after
/// page down the last entry sat in that hidden row (issue #17, BUGS.md GU33). With `GU33` (on by default) a page is
/// the rows whose record lies wholly on the page (10 with the install's records), the hidden row takes no click, and
/// the list also scrolls with the mouse wheel and shows a count. `--keep-bug GU33` / `--original-bugs`: [`ROWS`].
pub fn page_rows() -> usize {
    page_rows_with(crate::fixes::global().has("GU33"))
}

/// [`page_rows`] with the switch given.
pub fn page_rows_with(gu33: bool) -> usize {
    if !gu33 {
        return ROWS;
    }
    recs().map_or(ROWS, |r| rows_on_page(&r.rows))
}

/// GU33: how many of the row records (from the first) lie wholly above the bottom of the book's page (the page
/// clip `48 + PAGE_ART_H` of the Lieutenants, Recruit, Accountant and Lawyer pages, on the 800 records; the 640 set
/// is the same layout scaled), at least 1 and at most [`ROWS`].
pub fn rows_on_page(rows: &[Pair<TextRec>]) -> usize {
    let bottom = 48 + super::PAGE_ART_H;
    rows.iter().take(ROWS).take_while(|rec| rec.r800.y + rec.r800.h <= bottom).count().clamp(1, ROWS)
}

/// GU33: the shown entries of a list of `n` from `top` on pages of `rows`, `(first, last, count)` counted from 1,
/// when the list is longer than one page (the "first-last of count" hint); `None` for a list that fits.
pub fn shown_range(top: usize, rows: usize, n: usize) -> Option<(usize, usize, usize)> {
    (n > rows).then(|| (top + 1, (top + rows).min(n), n))
}

/// GU33: the first shown entry after a mouse-wheel turn of `notches` (> 0 away from the player: up the list), one
/// row per notch, kept inside the list (at most `n - rows`).
pub fn scrolled(top: usize, rows: usize, n: usize, notches: i32) -> usize {
    let max = n.saturating_sub(rows) as i64;
    (top as i64 - i64::from(notches)).clamp(0, max) as usize
}

/// GU33: the "first-last" / "of count" lines under the page-down arrow's place (right-aligned in the rows'
/// normal ink), for the clipboard's lists and the business type panel. `arrows`: the drawn page up / down boxes
/// (None when not drawn, i.e. disabled). `above`: the top of what is drawn below them (the clipboard's People /
/// Buildings buttons): the two lines are lifted to end 4 pixels above it (the arrow's box ends 8 transparent
/// pixels below its arrow, so there is room).
pub(super) fn page_count(f: &mut Frame, art: &Art, oa: &org_art::OrgArt, cr: &Recs, arrows: [Option<(i32, i32, i32, i32)>; 2], range: (usize, usize, usize), above: Option<i32>) {
    let below = match arrows {
        [_, Some(d)] => Some((d.1 + d.3, d.0 + d.2)),
        // only page up: the down arrow's place is the record's distance below it
        [Some(u), None] => Some((u.1 + u.3 + (cr.down.r800.y - cr.up.r800.y), u.0 + u.2)),
        _ => None,
    };
    let Some((y, right)) = below else { return };
    let (a, b, n) = range;
    art.ink.set(Some(oa.ink(cr.rows[0].r800.ink[0].0)));
    let lh = crate::msgbox::line_height(&art.font);
    let y = above.map_or(y + 4, |b| (y + 4).min(b - 2 * lh - 4));
    let lines = [format!("{a}-{b}"), format!("of {n}")];
    for (k, t) in lines.iter().enumerate() {
        let x = count_left(f, right, Frame::text_width(art, t));
        f.text(art, x, y + lh * k as i32, t);
    }
}

// The book is centred. At 640 the arrow can extend across the seam and only the
// text origin scales. Subtract the glyph advances in pixels before mapping back.
fn count_left(f: &Frame, arrow_right: i32, width: i32) -> i32 {
    let edge = f.map(arrow_right, 0).0.min(f.w / 2).min(f.clip.2);
    let x = edge - 2 - width;
    if f.small { org_rec::virt_640(x) } else { x }
}

/// The People tabs and their sub-tabs (Tooltips.dat 235..270, the ids of the group records; names for the tooltips,
/// not wired yet).
#[allow(dead_code)]
pub static PEOPLE: std::sync::LazyLock<[(&str, Vec<&str>); 8]> = std::sync::LazyLock::new(|| [
    (formats::tables::ui_text::tip(235), vec![formats::tables::ui_text::tip(243), formats::tables::ui_text::tip(244), formats::tables::ui_text::tip(245), "Judges", formats::tables::ui_text::tip(247), "DAs", formats::tables::ui_text::tip(249)]),
    (formats::tables::ui_text::tip(236), vec![formats::tables::ui_text::tip(230), formats::tables::ui_text::tip(231), formats::tables::ui_text::tip(232)]),
    (formats::tables::ui_text::tip(237), vec![formats::tables::ui_text::tip(251)]),
    (formats::tables::ui_text::tip(238), vec![formats::tables::ui_text::tip(252), formats::tables::ui_text::tip(253), formats::tables::ui_text::tip(161), formats::tables::ui_text::tip(162), formats::tables::ui_text::tip(163), formats::tables::ui_text::tip(164), formats::tables::ui_text::tip(258)]),
    (formats::tables::ui_text::tip(239), vec!["All", formats::tables::ui_text::tip(260), formats::tables::ui_text::exe(0x79C814), formats::tables::ui_text::tip(262)]),
    (formats::tables::ui_text::tip(240), vec!["All"]),
    (formats::tables::ui_text::tip(241), vec!["All", formats::tables::ui_text::tip(265), "Jurors", formats::tables::ui_text::tip(267)]),
    (formats::tables::ui_text::tip(242), vec!["All", formats::tables::ui_text::tip(269), formats::tables::ui_text::tip(267)]),
]);

/// The Buildings tabs (271..277); every tab's sub-tabs are the first n of [`BUILDING_SUBS`] (278..285).
/// (Names for the tooltips, not wired yet.)
#[allow(dead_code)]
pub static BUILDINGS: std::sync::LazyLock<[&str; 7]> = std::sync::LazyLock::new(|| [formats::tables::ui_text::exe(0x79C6F8), formats::tables::ui_text::exe(0x79C6EC), formats::tables::ui_text::exe(0x79C68C), formats::tables::ui_text::tip(274), formats::tables::ui_text::tip(275), "Illegal", formats::tables::ui_text::tip(277)]);
#[allow(dead_code)]
pub static BUILDING_SUBS: std::sync::LazyLock<[&str; 8]> = std::sync::LazyLock::new(||
    ["All", formats::tables::ui_text::tip(279), formats::tables::ui_text::tip(280), formats::tables::ui_text::tip(281), formats::tables::ui_text::tip(282), formats::tables::ui_text::tip(283), "Owned", formats::tables::ui_text::tip(83)]);
/// Sub-tab counts of the Buildings tabs (group records `+0xBC + 0x10·t`, byte `+9`).
#[allow(dead_code)]
pub const BUILDING_SUB_COUNT: [usize; 7] = [8, 8, 8, 6, 7, 7, 7];

/// The clipboard's records (one layout).
pub struct Recs {
    pub bg: Pair<SprRec>,
    pub clip: Pair<SprRec>,
    /// People / Buildings (`+0xC`).
    pub kinds: Group,
    /// Category tabs of modes 0..3 (`+0x1C`, `+0xAC`, `+0x1AC`, `+0x12C`).
    pub tabs: [Group; 4],
    /// Sub-tab groups per category tab of modes 0..3 (mode 2 has none).
    pub subs: [Vec<Group>; 4],
    pub close: Pair<BtnRec>,
    pub up: Pair<BtnRec>,
    pub down: Pair<BtnRec>,
    pub rows: Vec<Pair<TextRec>>,
    /// Row marks `+0x2DE + 6·i` (#252, mode 3) and `+0x320 + 6·i` (#253, modes 0 / 2).
    pub mark3: Vec<Pair<SprRec>>,
    pub mark: Vec<Pair<SprRec>>,
    /// The typed-name edit box `+0x1F6` (0x62A1D0): (x, y), `w` = 24 chars, `h` = width 224, ink 87.
    pub edit: Pair<TextRec>,
}

impl Recs {
    // Leave room for the last tile above the book edge. Move the records once,
    // so drawing, split cells, hit boxes and help all use the same positions.
    fn inset_stacks(&mut self) {
        self.kinds.rec.r640.y -= 26;
        self.kinds.rec.r800.y -= 32;
        for g in self.tabs.iter_mut().chain(self.subs.iter_mut().flatten()) {
            g.rec.r640.y -= 24;
            g.rec.r800.y -= 28;
        }
        // Keep room for both count lines between the arrows and the mode switch.
        for arrow in [&mut self.up, &mut self.down] {
            arrow.r640.y -= 16;
            arrow.r800.y -= 26;
        }
    }

    pub fn load(exe: &[u8]) -> Option<Recs> {
        let m = MEMBER;
        let g = |o: u32| Group::load(exe, m, o);
        let s = |o: u32| read(exe, m, o, SprRec::parse);
        let b = |o: u32| read(exe, m, o, BtnRec::parse);
        let subs = |o: u32, n: u32| (0..n).map(|t| g(o + 0x10 * t)).collect::<Option<Vec<_>>>();
        Some(Recs {
            bg: s(0)?,
            clip: s(6)?,
            kinds: g(0xC)?,
            tabs: [g(0x1C)?, g(0xAC)?, g(0x1AC)?, g(0x12C)?],
            subs: [subs(0x2C, 8)?, subs(0xBC, 7)?, Vec::new(), subs(0x13C, 7)?],
            close: b(0x1CC)?,
            up: b(0x1DA)?,
            down: b(0x1E8)?,
            rows: (0..ROWS as u32).map(|i| read(exe, m, 0x202 + 0x14 * i, TextRec::parse)).collect::<Option<_>>()?,
            mark3: (0..ROWS as u32).map(|i| s(0x2DE + 6 * i)).collect::<Option<_>>()?,
            mark: (0..ROWS as u32).map(|i| s(0x320 + 6 * i)).collect::<Option<_>>()?,
            edit: read(exe, m, 0x1F6, TextRec::parse)?,
        })
    }
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

pub fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| {
        let mut r = Recs::load(org_art::exe()?)?;
        if org_art::game_dir().is_some_and(|g| g.is_independent()) {
            r.inset_stacks();
        }
        Some(r)
    }).as_ref()
}

/// The clipboard's clickable parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClipBtn {
    /// The clipboard button `+0x81A` of the Lieutenants page (zone 0xE6).
    Open,
    /// People (0) / Buildings (1), zones 0x2E0 / 0x2E1.
    Mode(u8),
    /// Category tab (zones 0x318..).
    Tab(u8),
    /// Sub-tab (zones 0x322..).
    Sub(u8),
    Close,
    Up,
    Down,
    /// A row: index into the shown list.
    Row(usize),
    /// The clipboard art: takes the click so the page under it does not.
    Bg,
    /// The edit box (record `+0x1F6`): a click gives it the focus.
    Edit,
    /// Accountant page: Reports (zone 0x76) / Orders (0x77) and a report tab (0x2CF..0x2D3).
    AccReports,
    AccOrders,
    AccTab(u8),
}

/// One entry of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    pub target: Target,
    pub text: String,
    /// The row's colour override `+0x2D13 + i` (0 = none): a known hood's gang colour (0x503880).
    pub colour: u8,
    /// The row mark (0x50E000): mode 3 #252 for a witness / juror against the player's gang, modes 0 / 2 #253 for
    /// a person bribed by it (vt `+0x3C`); none in Buildings.
    pub mark: bool,
    /// The search key: "Surname First" of a person (0x5076E0 "%s %s"), the record name of a building.
    pub key: Vec<u8>,
    /// BUGS.md GL11: the case a detective works on, shown after his name in the lawyer's Bribe Officials picker;
    /// BUGS.md GU30: the game's own person descriptor after a rival hood's name in the Kill card's picker (empty for every
    /// other row, and always empty without the switch). Not part of the search key.
    pub note: String,
}

impl Item {
    #[cfg(test)]
    fn plain(target: Target, text: String) -> Item {
        Item { target, key: latin1(&text), text, colour: 0, mark: false, note: String::new() }
    }

    /// The row as drawn: the name, and for a GL11 detective " - " and his case, shortened (letters dropped from the
    /// end) to at most `max` pixels wide.
    pub fn shown(&self, art: &Art, max: i32) -> String {
        if self.note.is_empty() {
            return self.text.clone();
        }
        let mut t = format!("{} - {}", self.text, self.note);
        while t.chars().count() > self.text.chars().count() + 3 && Frame::text_width(art, &t) > max {
            t.pop();
        }
        t
    }
}

/// Lists of one mode: `[tab][sub]`.
type Lists = Vec<Vec<Vec<Item>>>;

/// Mode 2 tabs, lieutenants / businesses (0x508220: lists 30 / 31, no sub-tabs).
pub const MODE2_LISTS: [&[usize]; 2] = [&[30], &[31]];
/// Mode 3 "Bribed …" tabs and their sub-tabs (0x508260 / 0x50AB60: lists 32..59).
pub const MODE3_LISTS: [&[usize]; 7] =
    [&[32, 33, 34, 35, 36, 37], &[38, 39, 40], &[41, 42, 43, 44, 45, 46, 47], &[48, 49, 50, 51], &[52], &[53, 54, 55, 56], &[57, 58, 59]];

/// Glyph 0x8D before a hood's name (`+0x84 & 0x40` without `& 0x80`, "%c%s, %s" of 0x503880).
pub const MARKER: char = '\u{8D}';

/// The keys of 0x50E330 (scan codes Down 0xD0, PgDn 0xD1, Up 0xC8, PgUp 0xC9) as Windows virtual keys.
pub const VK_DOWN: u32 = 0x28;
pub const VK_NEXT: u32 = 0x22;
pub const VK_UP: u32 = 0x26;
pub const VK_PRIOR: u32 = 0x21;

#[derive(Default)]
pub(super) struct ClipUi {
    pub open: bool,
    /// Run 78 i (emulator, EmuOrg.java): a job card's picker built while the clipboard was closed. 0x5B1D70's
    /// pickers (0x5BABA0 / 0x5BAD60 / ...) narrow the lists (0x50B600) and close an empty clipboard (0x50ED00(0)) but
    /// never open it (`+0x2CB4` stays 0); the clipboard button 0x5ED8F0 then opens it on those narrowed lists.
    pub card_pending: bool,
    /// `+0x2D4C`: 0 People, 1 Buildings, 2 "Your Lieutenants / Businesses", 3 "Bribed …".
    pub mode: u8,
    /// `+0x2CB8` / `+0x2CC8`.
    pub tab: usize,
    pub sub: usize,
    /// First shown row `+0x2D3C`, selected entry `+0x2D40` and whether it shows (`+0x2D48`): the index stays when
    /// the selection is off (a tab change sets both to 0 with the selection off, so Down then selects entry 1).
    pub top: usize,
    pub sel: usize,
    pub has_sel: bool,
    /// The row under the mouse (state 1, 0x50E330), page-relative.
    pub hover: Option<usize>,
    /// The text of the edit box `+0x2D44` (typed search 0x50B720).
    pub typed: String,
    /// Fan, more than four gangs (run 82 ao): the colour slots 4..7 of the game's gangs (bit c − 4), set by the
    /// openers: their colour cells are drawn split ([`fan_sub`]). 0 in a game of up to four gangs.
    pub fan_cols: u8,
    /// The order kind whose targets the lists hold (the job card's picker); None = every person / building.
    pub filter: Option<u8>,
    /// The lists of modes 0..3, built when the clipboard opens.
    lists: [Lists; 4],
    /// People / Buildings both off (`+0x2D58` = 2 by the filter of 0x50B600, byte 0 bits 0 / 1 clear).
    pub kinds_off: bool,
    /// The filter 0x20000 of Police on Payroll left behind: closing the clipboard with its Close button on the
    /// accountant page (0x50ED00(0)) does not reset the filter (0x50B660), so the clipboard button (0x5ED8F0: People /
    /// Buildings states 2, filter byte 0 = 0) opens nothing until a reset: the tab's own close (0x5207F0 case 2) or
    /// another filter (the job card's picker; its close resets it, 0x5B1B60(0)).
    pub payroll_stale: bool,
    /// The edit box has the focus (`+0x110`): set when the clipboard opens (0x50ED00(1) → 0x5FBB70), cleared by
    /// Enter / Return (0x5FAAF0), set again by a click on the box. Typed characters go to it only with the focus.
    pub focus: bool,
    /// Another edit box has the focus (`DAT_007B3B80`, e.g. the lieutenant card's team name box): 0x5FBB70 then
    /// leaves the clipboard's box without it when the clipboard opens (a click on the box still takes it, 0x5FAAF0).
    /// Set by the organiser before each open (`Organiser::clip_hold`).
    pub held: bool,
    /// The time (ms) of the last key: the caret blinks from it (0x5FA7B0: `+0x138` = key time + 500, toggled every
    /// 500 ms; a key shows it at once).
    pub key_ms: u64,
    /// Run 78 g: the 115 builder lists of this organiser visit, sorted (`Clip_build` 0x4FE1A0 runs only in the
    /// organiser's refresh 0x5FD8A0: its opening, a load / restart / new city in place), built at the first draw
    /// ([`ClipUi::visit_start`]); the team actions only take people out of them (0x50F510,
    /// [`ClipUi::remove_person`]). None with `--fix-bug GU25`: built again at every open.
    pub(super) visit: Option<std::rc::Rc<Vec<Vec<Target>>>>,
    /// Run 78 g: the shown list as copied when it was chosen (`+0x2D34`, 0x50B9A0 copies the entries), while
    /// 0x50F510 has taken a person out of its builder list without showing it again (any list but the People
    /// refresh cases): the copy stays until another list is shown.
    stale: Option<Vec<Item>>,
    /// Tests only: GU33 on / off and the rows a page in place of the switch and [`page_rows`] (None: those).
    pub(super) page_test: Option<(bool, usize)>,
}

/// "Surname, First" (0x503880 "%s, %s" of vt +0x74 / +0x70).
pub fn row_name(w: &World, id: ObjId) -> Option<String> {
    let (sur, first) = name_parts(w, id)?;
    Some(format!("{sur}, {first}"))
}

/// Surname (vt +0x74(0xF)) and first name (vt +0x70(0xF)) of a person; a gang (type 0x1E) answers with its
/// names `+0x802` / `+0x7F4` (the boss's chosen name; the emulator dump sorts the player's boss by them).
fn name_parts(w: &World, id: ObjId) -> Option<(String, String)> {
    let d = &w.obj(id).data;
    if let ObjData::Gang(g) = d {
        let cs = |b: &[u8]| b.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>();
        return Some((cs(&g.second_name), cs(&g.first_name)));
    }
    let a = d.actor()?;
    let (sex, group) = sim::new_game::sex_and_group(w.layout, a)?;
    Some((crate::names::get(a.face_part, group, 2, sex)?.to_string(), crate::names::get(a.face, group, 1, sex)?.to_string()))
}

// ---------------------------------------------------------------------------------------------------------------
// The list builders (run 26 piece J). `Clip_build` 0x4FE1A0 (`this` = organiser + 0x264C; list k at `+4k`, its
// count at `+0x2AC + 4k`, 115 lists) runs the people builder 0x4FE990 (lists 0..59) and the buildings builder
// 0x503AF0 (60..114): each a count pass, `new` per list, the fill pass and a qsort 0x6FE000 per list. The builder
// inputs are set by 0x4FC2E0: `+0x63C` = 1 << (player gang `+0xF8`), `+0x640` = game `+0x505`.
// ---------------------------------------------------------------------------------------------------------------

/// Number of builder lists.
pub const N_LISTS: usize = 115;

/// The builder list of every People sub-tab (tab states 0x507B00: filter byte `+0x741 + t`, bit s).
pub const PEOPLE_LISTS: [&[usize]; 8] =
    [&[0, 1, 2, 3, 4, 5, 6], &[7, 8, 9], &[10], &[11, 12, 13, 14, 15, 16, 17], &[18, 19, 20, 21], &[22], &[23, 24, 25, 26], &[27, 28, 29]];

/// The builder list of every Buildings sub-tab (0x507DC0: filter byte `+0x749 + t`): All (bit 0), the territory of
/// gang slots 0..3 (bits 3..6), Neutral (bit 7), Owned (bit 1), Protected (bit 2).
pub const BUILDING_LISTS: [&[usize]; 7] = [
    &[60, 61, 62, 63, 64, 65, 102, 103],
    &[66, 67, 68, 69, 70, 71, 104, 105],
    &[72, 73, 74, 75, 76, 77, 106, 107],
    &[78, 79, 80, 81, 82, 83],
    &[84, 85, 86, 87, 88, 89, 108],
    &[90, 91, 92, 93, 94, 95, 109],
    &[96, 97, 98, 99, 100, 101, 110],
];

// Fan "up to 8 gangs" (run 82 ao, docs/fan_eight_gangs.md): in a game of more than four gangs the builder has 36
// lists more after the original's 115, for the colour slots 4..7 the original's sub-tabs have no cell for: the People
// The colour gang-member lists, their mode-3 bribed-members twins and the seven Buildings tabs' territories.
// They are extra sub-tabs after a tab's own ([`subs_of`]), drawn as the right half of the colour cell of slot c − 4
// (`Organiser::clip_split_cells`). A game of up to four gangs builds the original's 115 lists only.

/// People gang-member lists of colour slots 4..7 (`FAN_PEOPLE + c − 4`).
pub const FAN_PEOPLE: usize = N_LISTS;
/// Mode-3 bribed-members lists of colour slots 4..7.
pub const FAN_BRIBED: usize = N_LISTS + 4;
/// Buildings tab t's territory of colour slot c (4..7): `FAN_TERR + 4 t + c − 4`.
pub const FAN_TERR: usize = N_LISTS + 8;
/// The builder lists of a game of more than four gangs.
pub const ALL_LISTS: usize = FAN_TERR + 4 * 7;

/// Whether the clipboard of this game has the Fan lists of colour slots 4..7 (more than four gangs).
pub fn wide(w: &World) -> bool {
    w.gang_bytes() > sim::gang_slots::ORIGINAL_GANGS
}

/// The gang-member list of colour slot c (13 + c for the original's four).
pub fn colour_list(c: usize) -> usize {
    if c < 4 {
        13 + c
    } else {
        FAN_PEOPLE + c - 4
    }
}

/// The bribed-members list of colour slot c (43 + c for the original's four).
fn bribed_colour_list(c: usize) -> usize {
    if c < 4 {
        43 + c
    } else {
        FAN_BRIBED + c - 4
    }
}

/// The original tab table of mode `m`.
fn tabs_of(m: u8) -> &'static [&'static [usize]] {
    match m {
        0 => &PEOPLE_LISTS,
        1 => &BUILDING_LISTS,
        2 => &MODE2_LISTS,
        _ => &MODE3_LISTS,
    }
}

/// The builder lists of mode `m` tab `t`'s sub-tabs: the original's, and in a wide game ([`wide`]) the four lists
/// of colour slots 4..7 after them on the tabs that have colour sub-tabs (People gang members, mode 3 bribed
/// members, every Buildings tab).
pub fn subs_of(m: u8, t: usize, wide: bool) -> Vec<usize> {
    let mut v = tabs_of(m).get(t).map_or_else(Vec::new, |s| s.to_vec());
    if wide {
        match (m, t) {
            (0, 3) => v.extend(FAN_PEOPLE..FAN_PEOPLE + 4),
            (3, 2) => v.extend(FAN_BRIBED..FAN_BRIBED + 4),
            (1, t) if t < 7 => v.extend(FAN_TERR + 4 * t..FAN_TERR + 4 * t + 4),
            _ => {}
        }
    }
    v
}

/// A Fan sub-tab (index `k` past the original's of mode `m` tab `t`): the original colour cell it shares (the cell
/// of colour slot c − 4) and its colour slot c (4..7).
pub fn fan_sub(m: u8, t: usize, k: usize) -> Option<(usize, usize)> {
    let n = tabs_of(m).get(t)?.len();
    let first = match (m, t) {
        (0, 3) | (3, 2) => 2,
        (1, _) => 1,
        _ => return None,
    };
    (n..n + 4).contains(&k).then(|| (first + k - n, 4 + k - n))
}

/// The Fan sub-tab that shares original colour cell `cell` of mode `m` tab `t` (the inverse of [`fan_sub`]).
pub fn fan_sub_of_cell(m: u8, t: usize, cell: usize) -> Option<usize> {
    let n = tabs_of(m).get(t)?.len();
    (n..n + 4).find(|&k| fan_sub(m, t, k).is_some_and(|(c, _)| c == cell))
}

/// The colour slots 4..7 a gang of the game has (bit c − 4).
pub fn fan_colours(w: &World) -> u8 {
    if !wide(w) {
        return 0;
    }
    (0..w.gang_count()).fold(0u8, |a, j| {
        let c = crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, j).gang_index));
        if (4..8).contains(&c) {
            a | 1 << (c - 4)
        } else {
            a
        }
    })
}

/// The builder's inputs from the World.
pub(super) struct Ctx<'a> {
    pub(super) w: &'a World,
    /// Game `+0x505` (`+0x640`: the gang argument of the person / tile tests).
    pub(super) me: u8,
    /// The player's gang object (game `+0x210`).
    pub(super) gang: Option<ObjId>,
    /// `+0x63C`: 1 << the player gang's `+0xF8`.
    mask: u32,
    /// Fan "up to 8 gangs" (run 82 ac): the player gang's `+0xF8` when it is a gang 4..7 (`mask` is 0 then; its
    /// known bits live in `sim::gang_bits`).
    wide_me: Option<usize>,
    /// `+0xF8` of gang slots 0..3 (the territory tests' argument).
    idx: Vec<u8>,
    /// The live map (door records for the kind-6 / 7 / 8 anchors).
    pub(super) map: sim::map::Map,
    /// Test stand-in for the person virtual `+0x3C` (by object id `+0x40`), as the hook of EmuClip.java.
    bribed_hook: Option<fn(u32) -> bool>,
}

/// The map tile at tile (x, y) (for law_card.rs).
pub(super) fn tile_ref(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    tile_at(w, x, y)
}

fn tile_at(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    c.blocks.get(((y / 5) * bw + x / 5) as usize)?.tiles.get(((y % 5) * 5 + x % 5) as usize)
}

fn link(w: &World, x: i32, y: i32) -> (Ref, Ref) {
    let bw = w.game.city.blocks_w as i32;
    let key = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
    w.tile_links.find(key.0 as usize, usize::from(key.1)).map_or((Ref::Null, Ref::Null), |t| (t.f_2c, t.f_30))
}

/// `+0x28` bits 0..7 of the building at (x, y) (bits 0..3 known to gang g, bit 4 closed).
fn bits_28(w: &World, x: i32, y: i32) -> u8 {
    sim::buildings::building_at(w, x as i16, y as i16).map_or(0, |b| b.bits_28)
}

/// The map tile kind at tile (x, y).
pub(super) fn tile_kind(w: &World, x: i32, y: i32) -> Option<u8> {
    tile_at(w, x, y).map(|t| t.kind)
}

/// Tile vt `+0x90(g)` (`Tile_gang_knows` 0x5256A0 through the anchor) for the marks' gang `+0x2C8C` (game `+0x505`).
pub(crate) fn tile_known_here(w: &World, me: usize, x: i32, y: i32) -> bool {
    let c = Ctx::new(w, me);
    c.tile_known(x, y, c.me)
}

/// The building row key of 0x50F050: the name (vt `+0xF8`) and the business group (vt `+0x40`) of the tile.
pub(super) fn building_key(w: &World, me: usize, x: i32, y: i32) -> (String, u8) {
    let c = Ctx::new(w, me);
    (c.building_name(x, y), c.group(x, y))
}

/// Vt `+0xF8` of the tile at (x, y): its economics record name.
pub(super) fn building_name_at(w: &World, me: usize, x: i32, y: i32) -> String {
    Ctx::new(w, me).building_name(x, y)
}

impl<'a> Ctx<'a> {
    pub(super) fn new(w: &'a World, me: usize) -> Self {
        let gi = |s: usize| sim::week::gang_data(w, s).gang_index;
        let mask = if me < w.gangs.len() && gi(me) < 4 { 1 << gi(me) } else { 0 };
        let wide_me = (me < w.gangs.len() && sim::gang_bits::is_wide(w, usize::from(gi(me)))).then(|| usize::from(gi(me)));
        Ctx {
            w,
            me: w.values.g_505,
            gang: w.gangs.get(me).map(|g| g.boss),
            mask,
            wide_me,
            idx: (0..w.gang_count()).map(gi).collect(),
            map: w.place_map(),
            bribed_hook: None,
        }
    }

    /// The person virtual `+0x3C(g)` (0x5A3C10 in every person vtable): `+0x24` bit 16 + g, g < 4 (bribed by gang
    /// g, `Actor_set_flag16` 0x5A3B50; saved byte 7 of the bit field).
    fn bribed(&self, id: ObjId) -> bool {
        if self.me >= 4 {
            return false;
        }
        match self.bribed_hook {
            Some(f) => f(self.w.obj(id).data.actor().map_or(0, |a| a.game_id)),
            None => self.bits24(id, 7) >> self.me & 1 != 0,
        }
    }

    pub(super) fn ty(&self, id: ObjId) -> u8 {
        self.w.obj(id).class.type_id().unwrap_or(0)
    }

    /// `+0x84` of a gang person (types 0x1A..0x1F).
    pub(super) fn f84(&self, id: ObjId) -> u32 {
        self.w.obj(id).data.hood_base().map_or(0, |h| h.flags)
    }

    /// `mask & (+0x84 & 0xF00) >> 8`: the player's gang knows the person (`HoodBase_marked_for_gang` 0x461600).
    fn known(&self, id: ObjId) -> bool {
        self.mask & (self.f84(id) & 0xF00) >> 8 != 0 || self.wide_me.is_some_and(|g| sim::gang_bits::hood_knows(self.w, id, g))
    }

    /// `(+0x24 & 0x38000000) != 0x10000000`: life state not 2.
    fn alive(&self, id: ObjId) -> bool {
        self.w.obj(id).data.life_state() != Some(2)
    }

    /// The saved `+0x24` bit bytes (new_game.md): byte 6 = bits 24..26, byte 8 = bits 20..23.
    fn bits24(&self, id: ObjId, byte: usize) -> u8 {
        self.w.obj(id).data.actor().and_then(|a| a.bits_24.0.get(byte).copied()).unwrap_or(0)
    }

    /// 0x5A4720(g): `+0x24` bit 20 + g (a squealer to gang g).
    pub(super) fn squealer(&self, id: ObjId) -> bool {
        self.me < 4 && self.bits24(id, 8) >> self.me & 1 != 0
    }

    /// 0x5A47E0(g): `+0x24` bits 24..26 == g + 1 (a juror on gang g's case).
    pub(super) fn juror(&self, id: ObjId) -> bool {
        self.me < 4 && self.bits24(id, 6) & 7 == self.me + 1
    }

    /// 0x5DDC60(g): `+0x64` bits 13..15 == g + 1 (a witness against gang g).
    pub(super) fn witness(&self, id: ObjId) -> bool {
        self.me < 4 && (sim::tick::order_chain::flags64(self.w, id) >> 13) & 7 == u32::from(self.me) + 1
    }

    /// The tile whose virtuals answer for (x, y): a linked part of a kind-3/9 building (`a != -1`, vtable
    /// 0x781260) forwards to its anchor (the tile at in-block offset (`a`, `b`), as `sim::gang_intel`).
    pub(super) fn fwd(&self, x: i32, y: i32) -> (i32, i32) {
        match tile_at(self.w, x, y) {
            Some(t) if (t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) => {
                (x / 5 * 5 + t.a, y / 5 * 5 + t.b)
            }
            _ => (x, y),
        }
    }

    /// Virtual `+0xA8` (the controller `+0x2C`); kinds 6 / 7 / 8 ask their anchor (`Tile_anchor` 0x5C4610 in
    /// 0x52D030 / 0x55ED70 / 0x6FDAD0).
    pub(super) fn controller(&self, x: i32, y: i32) -> Option<ObjId> {
        let map = &self.map;
        let (x, y) = self.fwd(x, y);
        let t = tile_at(self.w, x, y)?;
        let sub = map.tile(x, y).map_or(0, |m| m.sub44);
        let (ax, ay) = match t.kind {
            6 | 7 if !map.doors.is_empty() => sim::path::kind67_anchor(map, x, y, t.kind, sub),
            8 if !map.doors.is_empty() => sim::path::kind8_anchor(map, x, y, sub),
            _ => (x, y),
        };
        link(self.w, ax, ay).0.obj()
    }

    /// Virtual `+0xB0` (the owner `+0x30`).
    pub(super) fn owner(&self, x: i32, y: i32) -> Option<ObjId> {
        let (x, y) = self.fwd(x, y);
        link(self.w, x, y).1.obj()
    }

    fn building(&self, x: i32, y: i32) -> bool {
        let (x, y) = self.fwd(x, y);
        tile_at(self.w, x, y).is_some_and(|t| (1..=10).contains(&t.kind))
    }

    /// `Tile_controlled_by_gang` 0x61FBE0(id): kind 1..10 and the controller (vt `+0xA8`) is a person of type 0x1C..0x1F whose
    /// `+0x84 & 0x1F` is `id`.
    fn controlled_by(&self, x: i32, y: i32, id: u8) -> bool {
        self.building(x, y)
            && self.controller(x, y).is_some_and(|c| (0x1C..=0x1F).contains(&self.ty(c)) && self.f84(c) & 0x1F == u32::from(id))
    }

    /// `Tile_owned_by_gang` 0x61FCA0(id): kind 1..10 and the owner is a gang with `+0xF8` == `id`.
    fn owned_by(&self, x: i32, y: i32, id: u8) -> bool {
        self.building(x, y) && self.owner(x, y).is_some_and(|o| matches!(&self.w.obj(o).data, ObjData::Gang(g) if g.gang_index == id))
    }

    /// Virtual `+0x5C` 0x61FB40: kind 1..10 and the controller (vt `+0xA8`) is a hood 0x1C / 0x1D / 0x1F of the
    /// player's gang (its gang pointer `+0x74`, the saved link; a recruit candidate has the gang's index in
    /// `+0x84 & 0x1F` but no `+0x74` yet, run 49 f7) or the player's gang itself (0x1E).
    fn ours(&self, x: i32, y: i32) -> bool {
        let Some(c) = self.controller(x, y).filter(|_| self.building(x, y)) else { return false };
        match self.ty(c) {
            0x1E => Some(c) == self.gang,
            0x1C | 0x1D | 0x1F => self.gang.is_some() && self.w.obj(c).link("+0x74").and_then(Ref::obj) == self.gang,
            _ => false,
        }
    }

    /// Virtual `+0x64` 0x61FBB0: kind 1..10 and the owner (`+0xB0`) is the player's gang.
    fn protected(&self, x: i32, y: i32) -> bool {
        self.building(x, y) && self.gang.is_some() && self.owner(x, y) == self.gang
    }

    /// `Tile_gang_knows` 0x5256A0(g): bit g of `+0x28` (g < 4); a Fan gang 4..7: `sim::gang_bits` (run 82 ac).
    pub(super) fn tile_known(&self, x: i32, y: i32, g: u8) -> bool {
        let (x, y) = self.fwd(x, y);
        if g < 4 {
            bits_28(self.w, x, y) >> g & 1 != 0
        } else {
            sim::gang_bits::knows_at(self.w, x, y, usize::from(g))
        }
    }

    /// The business group (virtual `+0x40` 0x61F870) of the tile at (x, y): 0 commercial, 1 industrial, 2 empty,
    /// 3 / 7 residential, 5 charity, 6 municipal, 9 illegal, 8 none. `+0xDC` = closed (`+0x28` bit 4); kinds 3 / 5:
    /// record `+0x12C` above 0x74 is industrial.
    pub(super) fn group(&self, x: i32, y: i32) -> u8 {
        use formats::save::city::TileBody as B;
        let (x, y) = self.fwd(x, y);
        let Some(t) = tile_at(self.w, x, y) else { return 8 };
        let closed = bits_28(self.w, x, y) & 0x10 != 0;
        let me_idx = self.idx.get(usize::from(self.me)).copied().unwrap_or(0xFF);
        match t.kind {
            1 if x % 5 == 2 && y % 5 == 2 && !self.tile_known(x, y, self.me) => 8,
            1 => if closed { 2 } else { 8 },
            2 | 4 if self.tile_known(x, y, me_idx) => if closed { 2 } else { 9 },
            2 | 4 => 8,
            3 | 5 if closed => 2,
            3 | 5 => {
                let rec = match &t.body {
                    B::Kind3 { k3, .. } | B::Kind9 { k3, .. } => k3.b_44,
                    _ => 0,
                };
                u8::from(rec > 0x74)
            }
            6 => if closed { 2 } else { 1 },
            7 => if closed { 2 } else { 5 },
            8 => 6,
            9 => 7,
            10 => 3,
            _ => 8,
        }
    }

    /// Virtual `+0xF8` 0x5268E0: the name of the tile's economics record (kinds 4 / 5: "Unknown").
    pub(super) fn building_name(&self, x: i32, y: i32) -> String {
        use formats::save::city::TileBody as B;
        let (x, y) = self.fwd(x, y);
        let unknown = || "Unknown".to_string();
        let Some(t) = tile_at(self.w, x, y) else { return unknown() };
        let e = &self.w.game.economy;
        let tb = &self.w.tables;
        let legal = |i: usize| tb.economics.businesses.get(i).map_or_else(unknown, |b| b.name.clone());
        let first = |k: usize| e.group_first[k] as usize;
        match (t.kind, &t.body) {
            (1, _) => legal(first(2)),
            (2, B::Kind2 { k2, .. }) => tb.illegal_economics.get(usize::from(k2.b_54)).map_or_else(unknown, |b| b.name.clone()),
            (3, B::Kind3 { k3, .. }) => legal(usize::from(k3.b_44)),
            (6, _) => legal(first(3)),
            (7, B::Kind7 { v_44, .. }) => legal(first(5) + v_44[0] as usize),
            (8, B::Kind8 { b_44, .. }) => legal(first(6) + usize::from(*b_44)),
            (9, _) => legal(first(7)),
            (10, _) => legal(first(4)),
            _ => unknown(),
        }
    }
}

/// The 115 builder lists of the original for the World, unsorted ([`sort_lists`] sorts them). `me` = the player's
/// gang slot. Every people pass also fills the mode-3 "Bribed …" list of its list (32..59) when the person's
/// virtual `+0x3C(g)` is set ([`Ctx::bribed`]); lists 111..114 are each gang slot's `+0x1BC` people's tiles.
pub fn build_lists(w: &World, me: usize) -> Vec<Vec<Target>> {
    build_lists_with(Ctx::new(w, me))
}

fn build_lists_with(c: Ctx) -> Vec<Vec<Target>> {
    let mut l: Vec<Vec<Target>> = vec![Vec::new(); if wide(c.w) { ALL_LISTS } else { N_LISTS }];
    people_lists(&c, &mut l);
    building_lists(&c, &mut l);
    gang_tile_lists(&c, &mut l);
    l
}

fn push(l: &mut [Vec<Target>], k: usize, id: ObjId) {
    l[k].push(Target::Person(id));
}

/// The people lists (0x501970 .. 0x5035D0): the list passes without the building tiles, then the tiles' owners.
fn people_lists(c: &Ctx, l: &mut [Vec<Target>]) {
    people_lists_people(c, l);
    people_lists_owners(c, l);
}

/// `push` to k and, when the person is bribed by the player's gang, to the mode-3 list b.
fn push_both(c: &Ctx, l: &mut [Vec<Target>], k: usize, b: usize, id: ObjId) {
    push(l, k, id);
    if c.bribed(id) {
        push(l, b, id);
    }
}

/// GU41: the assignment bit can outlive the investigation. Do not advertise the
/// detective on a dropped or solved case, even if the old bit is still set.
pub(super) fn investigating(w: &World, id: ObjId, me: u8, fix: bool) -> bool {
    if me >= 4 || sim::patrol::officer::bits_90(w, id) & (0x10 << me) == 0 {
        return false;
    }
    if !fix {
        return true;
    }
    let Some(e) = w.obj(id).link("+0xC0").and_then(Ref::obj) else { return false };
    !w.is_removed(e)
        && matches!(&w.obj(e).data, ObjData::CrimeEvent(d) if d.bits_14a == sim::crime_events::state::INVESTIGATING)
        && sim::gang_ai_handlers2::event_has_gang(w, e, usize::from(me))
}

/// GU44: a dismissal can close a trial before the officials' case counts are
/// reduced. Check the live cases, not just those counts, on both agencies.
fn case_officials(w: &World, me: usize) -> std::collections::HashSet<ObjId> {
    let mut officials = std::collections::HashSet::new();
    for (case, _) in sim::court_week::court_cases(w) {
        if case.state == 3 {
            continue;
        }
        let Some(e) = sim::court_week::find_event(w, case.police, case.event) else { continue };
        if matches!(&w.obj(e).data, ObjData::CrimeEvent(d) if d.bits_14a & 0x1F == sim::crime_events::state::IN_COURT)
            && sim::gang_ai_handlers2::event_has_gang(w, e, me)
        {
            for field in ["+0x30", "+0x34"] {
                officials.extend(w.obj(e).link(field).and_then(Ref::obj));
            }
        }
    }
    officials
}

// Judges and DAs on our cases, including their bribed counterparts.
const ON_CASE: [usize; 4] = [4, 6, 35, 37];

fn retain_case_officials(lists: &mut [Vec<Target>], officials: &std::collections::HashSet<ObjId>) {
    for k in ON_CASE {
        lists[k].retain(|t| matches!(t, Target::Person(id) if officials.contains(id)));
    }
}

/// The people lists' passes over the game's person lists (every list but the building owners' 23..26 / 31 and
/// 53..56, [`people_lists_owners`]; run 79 o: split so the accountant's tab test can stop before the tile scan).
fn people_lists_people(c: &Ctx, l: &mut [Vec<Target>]) {
    let w = c.w;
    let both = |l: &mut [Vec<Target>], k: usize, b: usize, id: ObjId| push_both(c, l, k, b, id);
    // 0x501970: citizens (game list +0x04 without type 0x18, then +0x144): All 27 (57), Squealers 29 (59),
    // Witnesses 28 (58).
    for &id in w.lists.residents.iter().filter(|&&id| c.ty(id) != 0x18).chain(&w.lists.t24) {
        both(l, 27, 57, id);
        if c.squealer(id) {
            both(l, 29, 59, id);
        }
        if c.witness(id) {
            both(l, 28, 58, id);
        }
    }
    // 0x501C80 per gang in display order (0x666B10(0..3)): accountant / lawyer 12 and boss 11 (other gangs; their
    // bribed lists 42 / 41 do not need the person known); every member of the colour list 13 + game
    // +0x214[+0xF8] (0x6DDEE0, bribed 43..46); the player's lieutenants 30.
    let mut n42 = 0;
    // (Fan, more than four gangs, run 82 ac: display slots 4..7 too, for the leaders' / accountants' lists; run 82
    // ao: and their colour lists, the Fan lists `FAN_PEOPLE` / `FAN_BRIBED`)
    let slots = if w.gang_bytes() > sim::gang_slots::ORIGINAL_GANGS { 8 } else { 4 };
    for d in 0..slots {
        let Some(k) = (0..w.gang_count()).find(|&j| u32::from(w.values.g_214[j as usize]) == d) else { continue };
        let g = w.gangs[k].boss;
        let go = w.obj(g);
        let mine = Some(g) == c.gang;
        if !mine {
            for f in ["t1a", "t1b"] {
                for &x in go.child_list(f) {
                    if c.known(x) {
                        push(l, 12, x);
                        if c.bribed(x) {
                            n42 += 1;
                        }
                    }
                    if c.bribed(x) {
                        push(l, 42, x);
                    }
                }
            }
            if c.known(g) && c.alive(g) {
                push(l, 11, g);
            }
            if c.bribed(g) && c.alive(g) {
                push(l, 41, g);
            }
        }
        let gidx = c.idx.get(k).copied().unwrap_or(0) & 3;
        // (Fan, more than four gangs, run 82 ao: every display slot d has its colour list, 4..7 the Fan lists)
        let (col, bcol) = if slots > 4 {
            (colour_list(d as usize), bribed_colour_list(d as usize))
        } else {
            let col = 13 + usize::from(w.values.g_214[u32::from(gidx) as usize] & 3);
            (col, col + 30)
        };
        let coloured = d < slots;
        if coloured && c.known(g) && c.alive(g) {
            push(l, col, g);
        }
        if coloured && c.bribed(g) && c.alive(g) {
            push(l, bcol, g);
        }
        // A known member goes to the colour list, and to its bribed list when bribed.
        let member = |l: &mut [Vec<Target>], id: ObjId| {
            if coloured && c.known(id) {
                both(l, col, bcol, id);
            }
        };
        for f in ["t1f_a", "t1f_b"] {
            for &lt in go.child_list(f) {
                if mine {
                    push(l, 30, lt);
                }
                member(l, lt);
                // 0x502240: the lieutenant's lists +0x1A0 and +0x1C0 (each member's +0x114 after him).
                let lo = w.obj(lt);
                for &h in lo.child_list("hoods_a") {
                    member(l, h);
                }
                for &h in lo.child_list("type1c") {
                    member(l, h);
                    for &s in w.obj(h).child_list("hoods") {
                        member(l, s);
                    }
                }
            }
        }
        for f in ["t1c", "hoods_a", "hoods_b"] {
            for &h in go.child_list(f) {
                member(l, h);
            }
        }
    }
    // The fill pass 0x501C80 pushes every bribed accountant / lawyer to 42, but the count pass 0x50043A sizes (and the
    // clipboard shows) the list by the KNOWN bribed ones only: the first `n42` fill-order entries are the list.
    l[42].truncate(n42);
    // 0x502640: unattached gangsters (game lists +0x124 / +0x1A4) 17 (47).
    for &id in w.lists.mixed_a.iter().chain(&w.lists.mixed_b) {
        if c.known(id) {
            both(l, 17, 47, id);
        }
    }
    // 0x502830: the police chief (7 and 1; bribed 38 and 33), the force 7 (38; investigating our crimes 9 (40):
    // +0x90 bit 4 + g), the payroll of the player's lawyer (+0x48C, its pairs' +4) 8 (39).
    if let Some(ch) = w.lists.t21 {
        push(l, 7, ch);
        push(l, 1, ch);
        if c.bribed(ch) {
            push(l, 38, ch);
            push(l, 33, ch);
        }
        let fix = crate::fixes::global().has("GU41");
        for id in sim::police_week::force_people(w) {
            both(l, 7, 38, id);
            if investigating(w, id, c.me, fix) {
                both(l, 9, 40, id);
            }
        }
        if let Some(g) = c.gang {
            for &lw in w.obj(g).child_list("t1b") {
                for id in sim::court_week::linked(w, lw, "pairs.+4") {
                    both(l, 8, 39, id);
                }
            }
        }
    }
    // The FBI head (10 and 2), then the FBI's people (0x4F7A80: each leader +0xB8 with his squad, the pool); no
    // bribed lists.
    if let Some(f) = w.lists.t22 {
        push(l, 10, f);
        push(l, 2, f);
        for &ld in w.obj(f).child_list("type14") {
            push(l, 10, ld);
            for &m in w.obj(ld).child_list("members") {
                push(l, 10, m);
            }
        }
        for &a in w.obj(f).child_list("type13") {
            push(l, 10, a);
        }
    }
    // 0x503120: type 0x18 of game list +0x04 (18, churches 19; bribed 49 then 48).
    for &id in w.lists.residents.iter().filter(|&&id| c.ty(id) == 0x18) {
        push(l, 18, id);
        push(l, 19, id);
        if c.bribed(id) {
            push(l, 49, id);
            push(l, 48, id);
        }
    }
    // 0x503230: reporters (+0x44), each followed by his people (+0x7C, type 0x19) 22 (52).
    for &id in &w.lists.t23 {
        both(l, 22, 52, id);
        for &m in w.obj(id).child_list("members") {
            both(l, 22, 52, m);
        }
    }
    // The mayor (game +0x2A4) 0 (32).
    if let Some(m) = w.lists.t20 {
        both(l, 0, 32, m);
    }
    // 0x503470 / 0x5035D0: judges (+0xE4) 3 (34), on our case (+0x70 + 4g) 4 (35); DAs (+0x104) 5 (36),
    // (+0x74 + 4g) 6 (37).
    let me = usize::from(c.me);
    let case = |b: &[u8]| me < 4 && b.get(4 * me..4 * me + 4).is_some_and(|s| s.iter().any(|&v| v != 0));
    for &id in &w.lists.t15 {
        both(l, 3, 34, id);
        if matches!(&w.obj(id).data, ObjData::T15(j) if case(&j.f_70[..])) {
            both(l, 4, 35, id);
        }
    }
    for &id in &w.lists.t16 {
        both(l, 5, 36, id);
        if matches!(&w.obj(id).data, ObjData::T16(d) if case(&d.f_74[..])) {
            both(l, 6, 37, id);
        }
    }
    if crate::fixes::global().has("GU44") {
        retain_case_officials(l, &case_officials(w, me));
    }
}

/// The building owners' lists of the people lists (0x502C40, the tile scan).
fn people_lists_owners(c: &Ctx, l: &mut [Vec<Target>]) {
    let w = c.w;
    let both = |l: &mut [Vec<Target>], k: usize, b: usize, id: ObjId| push_both(c, l, k, b, id);
    // 0x502C40: the controllers of the buildings of kinds 1..9 (kinds 3 / 9: anchors only; not 7 / 8): business
    // owners 23 (53), jurors 25 (55), squealers 26 (56), businesses 31, won't pay (owner = the player's gang,
    // +0x88 bit 3) 24 (54); kind 7: soup kitchens (type 0) 18 + 21, orphanages (type 2) 18 + 20.
    let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    for y in 0..th {
        for x in 0..tw {
            let Some(t) = tile_at(w, x, y) else { continue };
            let (fx, fy) = c.fwd(x, y);
            let kind = tile_at(w, fx, fy).map_or(0, |a| a.kind);
            if !(1..=9).contains(&kind) {
                continue;
            }
            let linked = (t.kind == 3 || t.kind == 9) && t.a != -1;
            let owners = if kind == 3 || kind == 9 { !linked } else { kind != 7 && kind != 8 };
            if owners {
                if let Some(o) = c.controller(x, y) {
                    both(l, 23, 53, o);
                    if c.juror(o) {
                        both(l, 25, 55, o);
                    }
                    if c.squealer(o) {
                        both(l, 26, 56, o);
                    }
                    if c.ours(x, y) && (kind == 3 || kind == 9 || c.ty(o) != 0x1E) {
                        push(l, 31, o);
                    }
                    let flags = sim::buildings::flags_at(w, fx as i16, fy as i16).unwrap_or(0);
                    if c.gang.is_some() && c.owner(x, y) == c.gang && flags & 8 != 0 {
                        both(l, 24, 54, o);
                    }
                }
            }
            // Kind 7 (charity type 0 → 18 + 21, type 2 → 18 + 20, bribed 48 + 51 / 48) sits inside the "not 7 / 8"
            // branch: never reached (the emulator dump has lists 20 / 21 empty).
        }
    }
}

/// `Gang_by_display_slot` 0x666B10(i): the gang slot j (game `+0x1FC + 4j`) whose display byte game `+0x214 + j` is i.
fn gang_by_display(w: &World, i: usize) -> Option<ObjId> {
    (0..4).find(|&j| u32::from(w.values.g_214[j as usize]) == i as u32).and_then(|j| w.gangs.get(j)).map(|g| g.boss)
}

/// The end of 0x506A90 (counts in 0x505C60): for display slot i the gang 0x666B10(i), every person of its `+0x1BC`
/// list (the 0x1C hoods) known to the player's gang whose tile `+0x3E` / `+0x3F` (`Map_tile_at` 0x664D50) has a
/// kind > 0 (vt `+0x20`) and is known to game `+0x505` (vt `+0x90`): that tile → list 111 + i (not shown by modes
/// 0..3).
fn gang_tile_lists(c: &Ctx, l: &mut [Vec<Target>]) {
    let w = c.w;
    for i in 0..4 {
        let Some(g) = gang_by_display(w, i) else { continue };
        for &h in w.obj(g).child_list("t1c") {
            if !c.known(h) {
                continue;
            }
            let Some(a) = w.obj(h).data.actor() else { continue };
            let (x, y) = (i32::from(a.f_3e), i32::from(a.f_3f));
            let Some(t) = tile_at(w, x, y) else { continue };
            if (t.kind as i8) <= 0 || !c.tile_known(x, y, c.me) {
                continue;
            }
            let kind = if (t.kind == 3 || t.kind == 9) && t.a != -1 { 3 } else { t.kind };
            l[111 + i].push(Target::Building { x: x as u16, y: y as u16, kind });
        }
    }
}

/// 0x506A90 (counts 0x505C60): every tile (y outer, x inner) of kind 1..10 by its business group; a linked part
/// answers as its anchor, so a multi-tile building is listed once per tile.
fn building_lists(c: &Ctx, l: &mut [Vec<Target>]) {
    let w = c.w;
    let wide = l.len() > N_LISTS;
    let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    for y in 0..th {
        for x in 0..tw {
            let (fx, fy) = c.fwd(x, y);
            let Some(kind) = tile_at(w, fx, fy).map(|t| t.kind) else { continue };
            if !(1..=10).contains(&kind) {
                continue;
            }
            // The entry is the tile itself with its own kind byte +7
            // (a linked part, class 0x6B7540, has kind 3 there, also for kind-9 anchors).
            let own_kind = tile_at(w, x, y).map_or(kind, |t| if (t.kind == 3 || t.kind == 9) && t.a != -1 { 3 } else { t.kind });
            let t = Target::Building { x: x as u16, y: y as u16, kind: own_kind };
            let (base, own, prot) = match c.group(x, y) {
                0 => (60, Some(102), Some(103)),
                1 => (66, Some(104), Some(105)),
                3 | 7 => (72, Some(106), Some(107)),
                6 => (78, None, None),
                5 => (84, Some(108), None),
                9 => (90, Some(109), None),
                2 => (96, Some(110), None),
                _ => continue,
            };
            let known = c.tile_known(x, y, c.me);
            if base != 90 || known {
                l[base].push(t);
            }
            if known {
                // Sub-list d = the gang whose display slot (game +0x214[+0xF8]) is d (the emulator dump).
                // (Fan, more than four gangs, run 82 ao: colour slots 0..7 by each gang's own byte, 4..7 to the Fan
                // territory lists of the tab)
                let terr: Vec<bool> = if wide {
                    (0..8usize)
                        .map(|d| c.idx.iter().any(|&id| crate::gang_colour::slot(w, usize::from(id)) == d && (c.controlled_by(x, y, id) || c.owned_by(x, y, id))))
                        .collect()
                } else {
                    (0..4u32)
                        .map(|d| c.idx.iter().any(|&id| u32::from(w.values.g_214[u32::from(id & 3) as usize]) == d && (c.controlled_by(x, y, id) || c.owned_by(x, y, id))))
                        .collect()
                };
                for (i, &b) in terr.iter().enumerate() {
                    if b {
                        l[if i < 4 { base + 1 + i } else { FAN_TERR + 4 * ((base - 60) / 6) + i - 4 }].push(t);
                    }
                }
                if !terr.iter().any(|&b| b) {
                    l[base + 5].push(t);
                }
            }
            if let Some(o) = own {
                if c.ours(x, y) {
                    l[o].push(t);
                } else if let Some(pr) = prot.filter(|_| c.protected(x, y)) {
                    l[pr].push(t);
                }
            }
        }
    }
}

/// The row text of a list entry: "Surname, First" or the building's record name.
fn entry_text(c: &Ctx, t: &Target) -> String {
    match *t {
        Target::Person(id) => row_name(c.w, id).unwrap_or_else(|| "?".into()),
        Target::Building { x, y, .. } => c.building_name(i32::from(x), i32::from(y)),
        _ => String::new(),
    }
}

/// The qsort 0x6FE000 of every list: people by surname, then first name (0x503760, `strcmp` each), buildings by
/// record name (0x507450).
pub fn sort_lists(w: &World, me: usize, lists: &mut [Vec<Target>]) {
    let c = Ctx::new(w, me);
    for l in lists.iter_mut() {
        let mut keyed: Vec<(Vec<u8>, Vec<u8>, Target)> = l
            .iter()
            .map(|t| match *t {
                Target::Person(id) => {
                    let (s, f) = name_parts(w, id).unwrap_or_default();
                    (latin1(&s), latin1(&f), *t)
                }
                _ => (latin1(&entry_text(&c, t)), Vec::new(), *t),
            })
            .collect();
        crate::street::msvc_qsort(&mut keyed, |a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)) as i32);
        *l = keyed.into_iter().map(|k| k.2).collect();
    }
}

/// The bytes of a name as the original compares them (one byte per char).
fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// The filter byte / bit of People (mode 0) or Buildings (mode 1) sub-tab (t, s) in the 16-byte filter `+0x740`
/// (0x50B600; byte 0 bits 0 / 1 = the People / Buildings buttons).
pub fn filter_bit(mode: u8, t: usize, s: usize) -> (usize, u8) {
    // (Fan, run 82 ao: a sub-tab of colour slot 4..7 answers with the bit of the cell it shares; see [`masked_off`])
    let s = fan_sub(mode, t, s).map_or(s, |(cell, _)| cell);
    if mode == 0 {
        (1 + t, 1 << s)
    } else {
        let bit = match s {
            0 => 1,
            1..=4 => 1 << (s + 2),
            5 => 0x80,
            6 => 2,
            _ => 4,
        };
        (9 + t, bit)
    }
}

/// Whether a filter template `mask` ([`card_template`], the lawyer's templates) clears mode `m` (People 0 /
/// Buildings 1) tab `t` sub-tab `k`: its bit ([`filter_bit`]) is clear. A Fan sub-tab of colour slot c (4..7, run
/// 82 ao) has no bit of its own: it is on when the template has any gang bit of its byte (People gang members
/// 0x3C, the Buildings territories 0x78) and, in People, c is not the player's own colour slot `own` (the
/// templates' gang bytes are "the other gangs").
pub fn masked_off(mask: &[u8; 16], m: u8, t: usize, k: usize, own: usize) -> bool {
    let (byte, bit) = filter_bit(m, t, k);
    let b = mask.get(byte).copied().unwrap_or(0);
    match fan_sub(m, t, k) {
        Some((_, c)) if m == 0 => b & 0x3C == 0 || c == own,
        Some(_) => b & 0x78 == 0,
        None => b & bit == 0,
    }
}

/// The lawyer's bribe picker template `+0x3265` (0x5BC170): People tabs 0 (officials: lists 0..6) and 1 (police:
/// 7..9), Buildings tab 3 (Municipal, 78..83), every sub-tab.
pub const TEMPLATE_BRIBE: [u8; 16] = [0, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0, 0, 0];

/// The Employ Police Buildings clipboard's template `+0x32D5` (0x5BC170): People tab 1 (police), Buildings tabs 0..4
/// and 6 (all but Illegal), every sub-tab.
pub const TEMPLATE_POLICE_BUILDINGS: [u8; 16] = [0, 0, 0xFF, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0xFF];

/// The job card picker's filter template of target list `n` (`+0x3314 + 8 n`): 0x5BC170 fills one 16-byte template
/// per list at `+0x3185 + 0x10 k` (k = n for lists 0..22, k = 23 for list 24; list 23 has none) and the class's
/// picker (0x5BA9E0..0x5BB450, Recruit 0x5BB160) hands it to 0x50B600 with the list. Byte 0 (People / Buildings) is
/// not written: 0x50BD30 recomputes it. People tab 3's byte (lists 11..17: bits 0 / 1 lists 11 / 12, bits 2..5 the
/// gangs by display slot, bit 6 list 17) is `3 |` every display slot's bit but 0x666AB0(game `+0x505`)'s, for list
/// 15 those bits `| 0x40`. `me` = game `+0x505`. Lists 14 / 21 are [`TEMPLATE_BRIBE`] / [`TEMPLATE_POLICE_BUILDINGS`].
pub fn card_template(w: &World, me: u8, n: usize) -> Option<[u8; 16]> {
    const F: u8 = 0xFF;
    const G: u8 = 0xA5; // stand-in: 3 | the other gangs
    const H: u8 = 0xA6; // stand-in: the other gangs | 0x40
    #[rustfmt::skip]
    const T: [[u8; 16]; 24] = [
        [0, 0, 0, 0, 0, F, F, F, 0, F, F, F, 0, F, F, F],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 4, 4, 4, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 0xF9, 0xF9, 0xF9, 0, 0, 0, 0],
        [0, F, F, F, G, 0xA, F, 0xE, 6, F, F, F, F, F, F, F],
        [0, 0, 0, 0, 0, 8, 0, F, 0, F, F, F, 0, F, F, F],
        [0, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 6, 6, 6, 0, 2, 2, 2],
        [0, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 2, 2, 2, 0, 2, 2, 0],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 6, 6, 6, 0, 2, 2, 2],
        [0, F, F, F, G, 0xA, F, F, 6, F, F, F, F, F, F, 0],
        [0, F, F, F, G, 0xA, F, F, 6, F, F, F, F, F, F, 0],
        [0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0, F, 0, 0],
        [0, 0, 0, 0, 0, 2, 1, 0xD, 6, F, F, F, 0, F, 0, 0],
        [0, F, F, 0, 0, 0, 0, 0, 0, 0, 0, 0, F, 0, 0, 0],
        [0, 0, 0, 0, H, 0, 0, 0, 0, F, F, 0, F, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, F, 0, 0, F, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, F, 0, 0, F, 0, 0, 0],
        [0, F, F, F, G, F, F, F, F, F, F, F, F, F, F, 0],
        [0, 0, 0, 0, G, F, 0, F, 0, F, F, F, 0, F, F, 0],
        [0, F, F, F, G, 0xA, F, F, 6, F, F, F, F, F, F, F],
        [0, 0, F, 0, 0, 0, 0, 0, 0, F, F, F, F, F, 0, F],
        [0, 0, 0, 0, 0, 0, 0, F, 0, 4, 4, 4, 0, 0, 0, 0],
        [0, 0, 0, 0, F, 0, 0, F, 0, 0, F, 0, 0, 0, 0, 0],
    ];
    let k = match n {
        0..=22 => n,
        24 => 23,
        _ => return None,
    };
    // (Fan, more than four gangs, run 82 ao: the player's own colour slot 0..7; a slot 4..7 leaves all four bits)
    let own = if wide(w) { crate::gang_colour::slot(w, usize::from(me)) as u8 } else { w.values.g_214[u32::from(me & 3) as usize] };
    let others = (0..4u8).filter(|&i| i != own).fold(0u8, |a, i| a | (4 << i));
    let mut t = T[k];
    if n == 0xC && w.city_rules.civic_donations {
        // Buildings > Municipal > All, narrowed to the donation grid.
        t[12] = 1;
    }
    for b in t.iter_mut() {
        *b = match *b {
            G => others | 3,
            H => others | 0x40,
            v => v,
        };
    }
    Some(t)
}

/// BUGS.md GU30 (presentation only): the role of a rival gang's hood in the Kill card's picker, read from the live
/// object: a living lieutenant (type 0x1F), gangster (0x1C) or plain hood (0x1D), as the game's own person descriptor
/// (exe 0x79CB14, 0x79CAE8, 0x79CAF8: the table at 0x79CA.. of descriptors, one per person kind, read from the
/// player's install). Other targets (the boss, the accountant and the lawyer, police, reporters,
/// officials, shopkeepers) get no label, and none without the install's strings.
pub(super) fn kill_role(w: &World, p: ObjId) -> Option<&'static str> {
    let o = w.obj(p);
    if w.is_removed(p) || o.data.life_state() != Some(0) {
        return None;
    }
    let va = match o.class.type_id() {
        Some(0x1F) => 0x79CB14,
        Some(0x1C) => 0x79CAE8,
        Some(0x1D) => 0x79CAF8,
        _ => return None,
    };
    Some(formats::tables::ui_text::exe(va)).filter(|t| t.starts_with("(A "))
}

/// The labels of [`kill_role`] for the targets `list`, for [`ClipUi::note_cases`].
pub(super) fn kill_roles(w: &World, list: &[ObjId]) -> std::collections::HashMap<ObjId, String> {
    list.iter().filter_map(|&p| kill_role(w, p).map(|r| (p, r.to_string()))).collect()
}

/// The row text, colour override and search key of a list entry (0x503880 for a person: "Surname, First"; for a
/// hood class 0x1A..0x1F known to game `+0x505` (0x461600) the colour 0x7AF9FC[game `+0x214 + (+0x84 & 0x1F)`]
/// unless the gang is 0xF, and the glyph 0x8D before the name for `+0x84 & 0x40` without `& 0x80`; a building's
/// record name).
fn row_item(c: &Ctx, t: &Target, mode: u8) -> Item {
    let Target::Person(id) = *t else {
        let text = entry_text(c, t);
        return Item { target: *t, key: latin1(&text), text, colour: 0, mark: false, note: String::new() };
    };
    let (sur, first) = name_parts(c.w, id).unwrap_or_else(|| ("?".into(), String::new()));
    let key = latin1(&format!("{sur} {first}"));
    let mut colour = 0;
    let mut glyph = false;
    let ty = c.ty(id);
    if (0x1A..0x20).contains(&ty) && c.me < 4 {
        let f = c.f84(id);
        if (f >> 8) & 0xF & (1 << c.me) != 0 {
            let g = f & 0x1F;
            if g != 0xF {
                // (Fan, more than four gangs: gangs 4..7 in their own colour, run 82 aa)
                colour = super::gang_ink_index(c.w, g as usize);
            }
            glyph = f & 0x40 != 0 && f & 0x80 == 0;
        }
    }
    let text = if glyph { format!("{MARKER}{sur}, {first}") } else { format!("{sur}, {first}") };
    // 0x50E000: `+0x2C8C` (never written, heap residue) is taken as game `+0x505` (the bribed builder's gang argument).
    let mark = match mode {
        3 => (ty == 0x10 && c.witness(id)) || (ty == 0x17 && c.juror(id)),
        1 => false,
        _ => c.bribed(id),
    };
    Item { target: *t, text, colour, mark, key, note: String::new() }
}

/// Builds the lists of modes 0..3 from the builder lists ([`build_lists`], sorted): People [`PEOPLE_LISTS`],
/// Buildings [`BUILDING_LISTS`], mode 2 [`MODE2_LISTS`], mode 3 [`MODE3_LISTS`]; for the job card's picker (`filter`
/// = order kind) each list keeps the targets of the order ([`oi::candidates`]; the original's per-order filter
/// 0x50BD30 enables a sub-tab when its list holds one of the card's targets, binary search 0x50DF80, and the rows
/// are narrowed to them, 0x50B9A0 / 0x50BBE0). Front-end stand-in for an order without a book card; the book card
/// takes its class's template ([`card_template`], `ClipUi::open_card`).
fn build(s: &Session, raw: &[Vec<Target>], filter: Option<u8>) -> [Lists; 4] {
    let w = &s.world;
    let allowed: Option<std::collections::HashSet<String>> =
        filter.map(|kind| oi::candidates(w, super::player_gang(s), kind, usize::MAX).iter().map(|t| format!("{t:?}")).collect());
    let c = Ctx::new(w, s.player());
    build_with(s, raw, |t| allowed.as_ref().is_none_or(|a| a.contains(&format!("{t:?}")) || a.contains(&format!("{:?}", anchor_target(&c, t)))))
}

/// [`build`] without a filter, for the tests of other modules.
#[cfg(test)]
pub(super) fn tests_build(s: &Session, raw: &[Vec<Target>]) -> [Lists; 4] {
    build(s, raw, None)
}

/// The builder lists from the World, sorted (`Clip_build` 0x4FE1A0 with the qsorts).
pub(super) fn build_raw(s: &Session) -> Vec<Vec<Target>> {
    let (w, me) = (&s.world, s.player());
    let mut raw = build_lists(w, me);
    // GU35: the list is empty whenever it can be seen (the week-end clean-up clears the marks first); with the fix on,
    // it shows the refusals the session kept just before that clean-up
    if let Some([owners, bribed]) = &s.wont_pay {
        let live = |t: &&Target| !matches!(**t, Target::Person(p) if w.is_removed(p));
        raw[24] = owners.iter().filter(live).copied().collect();
        raw[54] = bribed.iter().filter(live).copied().collect();
    }
    sort_lists(w, me, &mut raw);
    raw
}

/// The job card's picker (0x50B9A0 with a new order placed): People rows narrowed to the card's target list
/// (`+0x3314 + 8 n`, the binary search 0x50DF80), Buildings rows to the tiles of its selectable grid `+0x2E08`
/// (0x50BBE0); tabs / sub-tabs without rows are disabled.
fn build_card(s: &Session, raw: &[Vec<Target>], list: &[ObjId], grid: &formats::save::objects::BitGrid) -> [Lists; 4] {
    let set: std::collections::HashSet<ObjId> = list.iter().copied().collect();
    build_with(s, raw, |t| match *t {
        Target::Person(p) => set.contains(&p),
        Target::Building { x, y, .. } => sim::plans::gbit(grid, i32::from(x), i32::from(y)),
        Target::Block { .. } => false,
    })
}

/// `raw`: the visit's builder lists. A person the World no longer has is left out: the original keeps the deleted
/// object's pointer (BUGS.md GU26, Promote Hood / Demote / a new lieutenant from a candidate during the visit),
/// which the port cannot show.
fn build_with(s: &Session, raw: &[Vec<Target>], ok: impl Fn(&Target) -> bool) -> [Lists; 4] {
    let w = &s.world;
    let me = s.player();
    let c = Ctx::new(w, me);
    let live = |t: &Target| !matches!(*t, Target::Person(p) if w.is_removed(p));
    // (Fan, more than four gangs, run 82 ao: the sub-tabs of colour slots 4..7 after a tab's own, [`subs_of`])
    let wide = raw.len() > N_LISTS;
    let mk = |mode: u8| -> Lists {
        (0..tabs_of(mode).len())
            .map(|t| subs_of(mode, t, wide).iter().map(|&k| raw[k].iter().filter(|t| live(t) && ok(t)).map(|t| row_item(&c, t, mode)).collect()).collect())
            .collect()
    };
    [mk(0), mk(1), mk(2), mk(3)]
}

fn empty_lists() -> [Lists; 4] {
    let e = |tabs: &[&[usize]]| -> Lists { tabs.iter().map(|subs| vec![Vec::new(); subs.len()]).collect() };
    [e(&PEOPLE_LISTS), e(&BUILDING_LISTS), e(&MODE2_LISTS), e(&MODE3_LISTS)]
}

/// A building entry as the candidate set names it (its anchor for a linked part).
fn anchor_target(c: &Ctx, t: &Target) -> Target {
    match *t {
        Target::Building { x, y, kind } => {
            let (ax, ay) = c.fwd(i32::from(x), i32::from(y));
            Target::Building { x: ax as u16, y: ay as u16, kind }
        }
        t => t,
    }
}

/// `strncmp(typed, key, strlen(typed))` with the C library's unsigned bytes.
fn strncmp_typed(typed: &[u8], key: &[u8]) -> std::cmp::Ordering {
    for (i, &a) in typed.iter().enumerate() {
        let b = key.get(i).copied().unwrap_or(0);
        if a != b {
            return a.cmp(&b);
        }
    }
    std::cmp::Ordering::Equal
}

/// 0x5076E0 (people, key "Surname First") / 0x507830 (buildings, vt `+0xF8`): binary search of the sorted list for
/// an entry starting with `typed`, then back while the previous entry matches too, but never back to index 0 (the
/// loop stops below index 1: BUGS.md GU18; `--fix-bug GU18` walks back to index 0, [`find_typed_fixed`]).
pub fn find_typed(keys: &[&[u8]], typed: &[u8]) -> Option<usize> {
    find_typed_to(keys, typed, false)
}

/// [`find_typed`] with `--fix-bug GU18`: the walk back also reaches the list's first entry.
pub fn find_typed_fixed(keys: &[&[u8]], typed: &[u8]) -> Option<usize> {
    find_typed_to(keys, typed, true)
}

fn find_typed_to(keys: &[&[u8]], typed: &[u8], fix_gu18: bool) -> Option<usize> {
    let (mut lo, mut hi) = (0i32, keys.len() as i32 - 1);
    if keys.is_empty() {
        return None;
    }
    let found = loop {
        let mid = lo + ((hi - lo) >> 1);
        match strncmp_typed(typed, keys[mid as usize]) {
            std::cmp::Ordering::Less => hi = mid - 1,
            std::cmp::Ordering::Equal => break mid as usize,
            std::cmp::Ordering::Greater => lo = mid + 1,
        }
        if hi < lo {
            return None;
        }
    };
    let mut r = found;
    let stop = if fix_gu18 { 1 } else { 2 };
    while r >= stop && strncmp_typed(typed, keys[r - 1]).is_eq() {
        r -= 1;
    }
    Some(r)
}

impl ClipUi {
    fn lists(&self) -> &Lists {
        &self.lists[usize::from(self.mode.min(3))]
    }

    fn unattached_notice(&self) -> Option<&'static str> {
        if !self.list().is_empty() {
            return None;
        }
        Some(if self.mode == 1 { "No buildings listed" } else { "No known hoods" })
    }

    /// The shown list.
    pub fn list(&self) -> &[Item] {
        if let Some(l) = &self.stale {
            return l;
        }
        self.lists().get(self.tab).and_then(|t| t.get(self.sub)).map_or(&[], |v| v.as_slice())
    }

    /// The organiser's refresh 0x5FD8A0 (here its first draw): `Clip_build` 0x4FE1A0 builds the visit's lists once
    /// (Legacy; `--fix-bug GU25` builds them at every open instead).
    pub(super) fn visit_start(&mut self, s: &Session) {
        if self.visit.is_none() && !crate::fixes::global().has("GU25") {
            self.visit = Some(std::rc::Rc::new(build_raw(s)));
        }
    }

    /// 0x751820 calls 0x4FE3E0 even with the original visit-cache behaviour: refresh gang people lists.
    pub(super) fn refresh_informer_people(&mut self, s: &Session) {
        if let Some(v) = &mut self.visit {
            let fresh = build_raw(s);
            let v = std::rc::Rc::make_mut(v);
            for k in (11..=17).chain([30]).chain(41..=47) {
                v[k] = fresh[k].clone();
            }
            // Additional gang colours in larger games use their own corresponding lists.
            if wide(&s.world) {
                for k in FAN_PEOPLE..FAN_BRIBED + 4 {
                    v[k] = fresh[k].clone();
                }
            }
        }
    }

    /// The builder lists an open takes: the visit's, or with `--fix-bug GU25` (or before the first draw) built now.
    pub(super) fn raw(&self, s: &Session) -> std::rc::Rc<Vec<Vec<Target>>> {
        match &self.visit {
            Some(v) => v.clone(),
            None => std::rc::Rc::new(build_raw(s)),
        }
    }

    /// The two list tests of the accountant's report tabs: a Bribed list (mode 3, lists 32..59) holds an entry, and
    /// Police on Payroll (People tab 1 sub-tab 1) does; the same as building the clipboard's rows and testing them
    /// for empty, but per frame without the rows and (with `--fix-bug GU25`, no visit lists) without sorting the new
    /// lists, which leaves their emptiness as it is (run 79 l: the accountant page built, sorted and formatted every
    /// list each frame, ~25 ms in the Fan edition).
    pub(super) fn tab_lists(&self, s: &Session) -> (bool, bool) {
        let w = &s.world;
        let any = |raw: &[Vec<Target>], k: usize| raw[k].iter().any(|t| !matches!(*t, Target::Person(p) if w.is_removed(p)));
        // (Fan, more than four gangs: also the bribed colour lists of slots 4..7, run 82 ao)
        let tests = |raw: &[Vec<Target>]| {
            let fan = (raw.len() > N_LISTS).then_some(FAN_BRIBED..FAN_BRIBED + 4).into_iter().flatten();
            (MODE3_LISTS.iter().flat_map(|subs| subs.iter().copied()).chain(fan).any(|k| any(raw, k)), any(raw, PEOPLE_LISTS[1][1]))
        };
        let fresh;
        let raw: &[Vec<Target>] = match &self.visit {
            Some(v) => v,
            None => {
                // the tested lists (8, 32..59) all come from the people pass: the building and gang-tile passes
                // only add other lists (run 79 o: they were ~4 ms a frame of the Fan accountant page)
                let mut l: Vec<Vec<Target>> = vec![Vec::new(); if wide(w) { ALL_LISTS } else { N_LISTS }];
                let c = Ctx::new(w, s.player());
                people_lists_people(&c, &mut l);
                // the tile scan only adds owners (lists 53..56 of the mode-3 test): not needed once that test holds
                if !tests(&l).0 {
                    people_lists_owners(&c, &mut l);
                }
                fresh = l;
                &fresh
            }
        };
        tests(raw)
    }

    /// GU44: a sack can happen with the clipboard still open. Keep its filter
    /// and any unrelated lists, including the full lists of city officials.
    pub(super) fn refresh_case_officials(&mut self, w: &World, me: usize) {
        let officials = case_officials(w, me);
        if let Some(v) = &mut self.visit {
            retain_case_officials(std::rc::Rc::make_mut(v).as_mut_slice(), &officials);
        }
        let mut reset = false;
        for mode in [0, 3] {
            let Some(subs) = self.lists[mode].first_mut() else { continue };
            for (sub, (rows, k)) in subs.iter_mut().zip(tabs_of(mode as u8)[0]).enumerate() {
                if ON_CASE.contains(k) {
                    let before = rows.len();
                    rows.retain(|it| matches!(it.target, Target::Person(id) if officials.contains(&id)));
                    if before != rows.len() && self.mode as usize == mode && self.tab == 0 && self.sub == sub {
                        reset = true;
                    }
                }
            }
        }
        if reset {
            self.reset_view();
            self.hover = None;
        }
    }

    /// 0x50F510(id), run by the team actions that take a person out of the gang (sack / kill of a lieutenant, a pool
    /// hood, the accountant or the lawyer, Sack Hood of a squad hood and of the building window, the old accountant /
    /// lawyer a hire replaces; not Kill Hood of a squad hood 0x67CED0): the first entry of `id` leaves the visit's
    /// builder lists 12 (Accountants and Lawyers), 13 + the colour of `+0x2C8C` (no writer: taken as the player's
    /// gang, as the row marks take it), 23 (Business Owners / All), 30 and 31 (mode 2), each list's other copies
    /// with it. The shown list is a copy (0x50B9A0): only with People (`+0x2D4C` = 0) on Gang Members' Accountants
    /// and Lawyers / the colour's sub-tab, or Business Owners / All, is it shown again (0x5083A0: top = selection = 0,
    /// selection off, edit box emptied; rows refilled 0x50E000), or the clipboard closes (0x50ED00(0)) when that
    /// builder list is now empty; any other shown list keeps its old copy until another list is chosen.
    pub(super) fn remove_person(&mut self, w: &World, me: usize, id: ObjId) {
        if crate::fixes::global().has("GU44") {
            self.refresh_case_officials(w, me);
        }
        let colour = crate::plan::gang_colour(w, me);
        // (Fan, colour slots 4..7: their Fan list, run 82 ao; `13 + colour` named Unattached 17.. before)
        let ks = [12, colour_list(colour), 23, 30, 31];
        let wide = wide(w);
        let t = Target::Person(id);
        if let Some(v) = &mut self.visit {
            let v = std::rc::Rc::make_mut(v);
            for &k in &ks {
                if let Some(i) = v[k].iter().position(|x| *x == t) {
                    v[k].remove(i);
                }
            }
        }
        let shown = self.open.then_some((usize::from(self.mode.min(3)), self.tab, self.sub));
        let old = self.list().to_vec();
        let mut hit_shown = false;
        for m in [0usize, 2] {
            for ti in 0..tabs_of(m as u8).len() {
                for (si, k) in subs_of(m as u8, ti, wide).iter().enumerate() {
                    if !ks.contains(k) {
                        continue;
                    }
                    let Some(rows) = self.lists[m].get_mut(ti).and_then(|x| x.get_mut(si)) else { continue };
                    if let Some(i) = rows.iter().position(|it| it.target == t) {
                        rows.remove(i);
                        hit_shown |= shown == Some((m, ti, si));
                    }
                }
            }
        }
        let Some((m, ti, si)) = shown else { return };
        let own_sub = subs_of(0, 3, wide).iter().position(|&k| k == colour_list(colour));
        let refresh = m == 0 && ((ti, si) == (3, 1) || (ti == 3 && Some(si) == own_sub) || (ti, si) == (6, 0));
        if refresh {
            let k = subs_of(0, ti, wide)[si];
            let empty = self.visit.as_ref().map_or_else(|| self.list().is_empty(), |v| v[k].is_empty());
            self.stale = None;
            if empty {
                self.open = false;
            } else {
                self.reset_view();
            }
        } else if hit_shown && self.stale.is_none() {
            self.stale = Some(old);
        }
    }

    /// The persons the World no longer has (deleted by Promote Hood, Demote, a new lieutenant from a candidate):
    /// out of the lists the open clipboard holds (BUGS.md GU26: the original keeps the freed object's pointer).
    /// `Org_lt_slots_build` 0x5FF5E0 (at the organiser's open and after every team action) rebuilds builder list 30,
    /// Your Lieutenants, with 0x4FE1D0 (this = organiser + 0x264C: the gang's lieutenants `+0xFC`, sorted): unlike
    /// the other visit lists it follows a Promote / Demote / hire in the visit (run 78 i, emulator: Promote Hood
    /// 0x67DC90 on Week 25.011, list 30 6 -> 7 entries inside 0x5FF5E0; the colour list keeps 301, GU26).
    pub(super) fn refresh_lieutenants(&mut self, s: &Session) {
        if let Some(v) = &mut self.visit {
            let fresh = build_raw(s);
            std::rc::Rc::make_mut(v)[30] = fresh[30].clone();
        }
    }

    pub(super) fn drop_removed(&mut self, w: &World) {
        let gone = |it: &Item| matches!(it.target, Target::Person(p) if w.is_removed(p));
        for rows in self.lists.iter_mut().flatten().flatten() {
            rows.retain(|it| !gone(it));
        }
        if let Some(l) = &mut self.stale {
            l.retain(|it| !gone(it));
        }
    }

    /// The selected entry (`+0x2D40` while `+0x2D48`).
    pub fn selected(&self) -> Option<usize> {
        self.has_sel.then_some(self.sel)
    }

    /// Whether mode `m` has any entry.
    fn mode_has(&self, m: u8) -> bool {
        self.lists[usize::from(m)].iter().flatten().any(|l| !l.is_empty())
    }

    /// Category tab states (0 normal, 1 chosen, 2 empty = disabled; 0x507B00 / 0x507DC0 / 0x508220 / 0x508260).
    pub fn tab_states(&self) -> Vec<u8> {
        self.lists().iter().enumerate().map(|(t, subs)| if subs.iter().all(|l| l.is_empty()) { 2 } else { u8::from(t == self.tab) }).collect()
    }

    /// Sub-tab states of the chosen tab (0x5083A0 / 0x50AB60: 2 for an empty list, 1 for the chosen one).
    pub fn sub_states(&self) -> Vec<u8> {
        self.lists().get(self.tab).map_or_else(Vec::new, |subs| subs.iter().enumerate().map(|(k, l)| if l.is_empty() { 2 } else { u8::from(k == self.sub) }).collect())
    }

    /// People / Buildings states (`+0x2D58`; the group is drawn in modes 0 / 1 only).
    pub fn mode_states(&self) -> [u8; 2] {
        [0u8, 1].map(|m| if self.kinds_off || !self.mode_has(m) { 2 } else { u8::from(m == self.mode) })
    }

    /// A new list is shown (the selectors 0x5083A0 / 0x508FD0 / 0x50AA60 / 0x50AB60): top = sel = 0, no selection,
    /// the edit box emptied (0x5FB5F0("")).
    fn reset_view(&mut self) {
        self.stale = None;
        self.top = 0;
        self.sel = 0;
        self.has_sel = false;
        self.typed.clear();
    }

    /// Chooses the first non-empty tab / sub-tab of the mode (the selectors with `+0x2CB8` = −1); false when the
    /// mode is empty.
    fn first(&mut self) -> bool {
        let Some((t, k)) = self.lists().iter().enumerate().find_map(|(t, subs)| subs.iter().position(|l| !l.is_empty()).map(|k| (t, k))) else {
            return false;
        };
        self.tab = t;
        self.sub = k;
        self.reset_view();
        true
    }

    /// Opens with the lists of `filter`. The job card's picker (`filter` = order kind) opens `mode` (or the other of
    /// People / Buildings when it is empty); the clipboard button (no filter: the default filter 0x1F of 0x50B660)
    /// takes People, else Buildings, else mode 2, else mode 3 (0x5ED8F0). Stays closed when nothing is listed
    /// (0x50ED00(0)).
    pub fn open(&mut self, s: &Session, filter: Option<u8>, mode: u8) {
        let raw = self.raw(s);
        self.fan_cols = fan_colours(&s.world);
        self.open_lists(build(s, &raw, filter), filter, mode);
    }

    /// The job card's picker on its target list and selectable grid (cardsel.rs), People (mode 0) or Buildings (1).
    /// `mask`: the list's template ([`card_template`]); a sub-tab whose bit is clear has no rows.
    pub(super) fn open_card(
        &mut self,
        s: &Session,
        kind: u8,
        list: &[ObjId],
        grid: &formats::save::objects::BitGrid,
        mask: Option<&[u8; 16]>,
        mode: u8,
    ) {
        let raw = self.raw(s);
        let mut l = build_card(s, &raw, list, grid);
        self.fan_cols = fan_colours(&s.world);
        let own = crate::plan::gang_colour(&s.world, s.player());
        if let Some(mask) = mask {
            for (m, lists) in l.iter_mut().enumerate().take(2) {
                for (t, subs) in lists.iter_mut().enumerate() {
                    for (k, rows) in subs.iter_mut().enumerate() {
                        if masked_off(mask, m as u8, t, k, own) {
                            rows.clear();
                        }
                    }
                }
            }
        }
        if kind == 8 && s.world.city_rules.civic_donations {
            // The raw building lists contain a row per tile. Offer one row per entrance.
            l[1][3][0].retain(|i| match i.target {
                Target::Building { x, y, .. } => {
                    let at = (i32::from(x), i32::from(y));
                    super::cardsel::anchor(&s.world, at.0, at.1) == at
                }
                _ => false,
            });
        }
        let was_open = self.open;
        self.open_lists(l, Some(kind), mode);
        self.keep_closed(was_open);
    }

    /// The people the lists of `mode` hold (the stress harness picks its card targets from them).
    #[cfg(test)]
    pub(super) fn stress_people(&self, mode: usize) -> Vec<ObjId> {
        self.lists[mode].iter().flatten().flatten().filter_map(|i| match i.target { Target::Person(p) => Some(p), _ => None }).collect()
    }

    /// A job card's picker does not open a closed clipboard (run 78 i for the lieutenant's cards, run 80 g for the
    /// Audit / Bribe / Employ Police cards): 0x5B1D70's pickers narrow the lists and close an empty clipboard but
    /// never open it, the lists wait for the clipboard button ([`Self::open_pending`]).
    pub(super) fn keep_closed(&mut self, was_open: bool) {
        if !was_open && self.open {
            self.open = false;
            self.focus = false;
            self.card_pending = true;
        }
    }

    /// The clipboard button 0x5ED8F0 with a card's picker pending: opens on its lists (the first tab with rows).
    pub(super) fn open_pending(&mut self) -> bool {
        if !self.card_pending {
            return false;
        }
        self.card_pending = false;
        // 0x5ED8F0 on the picker's filter `+0x2D8C`: People if enabled, else Buildings, else mode 2, else mode 3 (run
        // 80 g: the emulated original opens a lieutenant's Extort card's lists, and Employ Police's, in People); the
        // Audit card's filter has mode 2 only (People / Buildings off)
        if !self.kinds_off {
            if let Some(m) = [0u8, 1, 2, 3].into_iter().find(|&m| self.mode_has(m)) {
                self.mode = m;
            }
        }
        self.open = self.first();
        if self.open {
            self.focus = !self.held;
            if self.focus {
                self.key_ms = crate::street_balloons::now_ms();
            }
        }
        true
    }

    /// [`ClipUi::open`] on built lists.
    fn open_lists(&mut self, lists: [Lists; 4], filter: Option<u8>, mode: u8) {
        let was_open = self.open;
        self.card_pending = false;
        self.lists = lists;
        self.stale = None;
        self.filter = filter;
        self.kinds_off = false;
        if filter.is_some() {
            self.payroll_stale = false;
        }
        self.hover = None;
        self.mode = if filter.is_none() && mode == 0 {
            [0u8, 1, 2, 3].into_iter().find(|&m| self.mode_has(m)).unwrap_or(0)
        } else if self.mode_has(mode) || mode >= 2 {
            mode
        } else {
            1 - mode.min(1)
        };
        self.open = self.first();
        if self.open && !was_open {
            // 0x5FBB70: only while no other box has the focus
            self.focus = !self.held;
            if self.focus {
                self.key_ms = crate::street_balloons::now_ms();
            }
        }
    }

    pub fn page_states(&self) -> (u8, u8) {
        let n = self.list().len();
        (if self.top < 1 { 2 } else { 0 }, if self.top + self.rows() >= n { 2 } else { 0 })
    }

    /// GU33 (BUGS.md) is on for these lists (the switch; tests may set it).
    pub fn gu33(&self) -> bool {
        self.page_test.map_or_else(|| crate::fixes::global().has("GU33"), |t| t.0)
    }

    /// The rows of one page ([`page_rows`]: [`ROWS`] in the original, the rows wholly on the book's page with GU33).
    pub fn rows(&self) -> usize {
        self.page_test.map_or_else(page_rows, |t| t.1)
    }

    /// GU33: the shown entries and the list's length, `(first, last, count)` counted from 1, while the list is longer
    /// than a page ([`shown_range`]).
    pub fn shown_range(&self) -> Option<(usize, usize, usize)> {
        shown_range(self.top, self.rows(), self.list().len())
    }

    /// GU33: the mouse wheel over the clipboard, `notches` > 0 away from the player (up the list): the shown page
    /// moves one row per notch inside the list; the selection stays. True when the page moved.
    pub fn scroll(&mut self, notches: i32) -> bool {
        let top = scrolled(self.top, self.rows(), self.list().len(), notches);
        let moved = top != self.top;
        self.top = top;
        moved
    }

    /// A click on the clipboard (0x50E940 press, 0x50E330 release); returns the target of a clicked row.
    pub fn click(&mut self, b: ClipBtn) -> Option<Target> {
        match b {
            ClipBtn::Mode(m) if m != self.mode && m < 2 && !self.kinds_off && self.mode_has(m) => {
                self.mode = m;
                self.first();
            }
            // Another tab: its first non-empty sub-tab (`+0x2CC8` = −1); the open tab again does nothing.
            ClipBtn::Tab(t) if usize::from(t) != self.tab => {
                self.tab = usize::from(t);
                let k = self.lists().get(self.tab).and_then(|subs| subs.iter().position(|l| !l.is_empty()));
                self.sub = k.unwrap_or(0);
                self.reset_view();
            }
            ClipBtn::Sub(k) => {
                self.sub = usize::from(k);
                self.reset_view();
            }
            ClipBtn::Close => self.open = false,
            ClipBtn::Edit => {
                self.focus = true;
                self.key_ms = crate::street_balloons::now_ms();
            }
            // 0x50E330 on the release of 0xAE / 0xAF.
            // (pages of 11 rows; of the rows on the book's page with GU33)
            ClipBtn::Up => self.top = self.top.saturating_sub(self.rows()),
            ClipBtn::Down => {
                let (old, n, r) = (self.top, self.list().len(), self.rows());
                self.top = if n < old + 2 * r { n.saturating_sub(r) } else { old + r };
            }
            ClipBtn::Row(i) => {
                let t = self.list().get(i)?.target;
                self.sel = i;
                self.has_sel = true;
                return Some(t);
            }
            _ => {}
        }
        None
    }

    /// The keys of 0x50E330: Down / PgDn / Up / PgUp move the selection (and the page with it) and select; the
    /// selected entry goes to the job card (0x5B85F0) or marks the building (0x50F050). Returns the entry's target,
    /// None for another key (or an empty list, where the original reads past the list).
    pub fn key(&mut self, vk: u32) -> Option<Target> {
        let n = self.list().len() as i32;
        // 11 rows a page in the original, the rows on the book's page with GU33
        let r = self.rows() as i32;
        let (mut top, mut sel) = (self.top as i32, self.sel as i32);
        match vk {
            VK_DOWN => {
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
            _ => return None,
        }
        self.has_sel = true;
        self.top = top.max(0) as usize;
        self.sel = sel.max(0) as usize;
        self.list().get(self.sel).map(|it| it.target)
    }

    /// A character typed into the edit box (24 at most, the record's `w`; Backspace 8 removes the last one), then
    /// the search 0x50B720: trailing spaces cut (not the first character), empty = no selection; found: top = sel =
    /// the entry, top at most count − 11 and at least 0, selected; not found: no selection.
    pub fn type_char(&mut self, c: char, max: usize) {
        if !self.focus {
            return;
        }
        self.key_ms = crate::street_balloons::now_ms();
        match c {
            '\r' | '\n' => {
                self.focus = false;
                return;
            }
            '\u{8}' => {
                self.typed.pop();
            }
            c if (c as u32) >= 0x20 && (c as u32) < 0x100 && c != '\u{7F}' => {
                if self.typed.chars().count() < max {
                    self.typed.push(c);
                }
            }
            _ => return,
        }
        self.search();
    }

    fn search(&mut self) {
        let mut t = latin1(&self.typed);
        while t.len() > 1 && t.last() == Some(&b' ') {
            t.pop();
        }
        if t.is_empty() {
            self.has_sel = false;
            return;
        }
        let keys: Vec<&[u8]> = self.list().iter().map(|it| it.key.as_slice()).collect();
        match find_typed_to(&keys, &t, crate::fixes::global().has("GU18")) {
            Some(i) => {
                let n = keys.len();
                self.sel = i;
                let r = self.rows();
                self.top = if n < i + r { n.saturating_sub(r) } else { i };
                self.has_sel = true;
            }
            None => self.has_sel = false,
        }
    }
}

impl Organiser {
    /// The clipboard button `+0x81A` (323, 355) file 0 #99 (zone 0xE6), drawn by 0x46FD00 before the mode group;
    /// state `+0x2D74`, which stays 0 also while the clipboard is open (run 49 f2: its only writer is the close
    /// 0x50ED00(0), back to 0 unless 2; the open sets `+0x2CB4` only). The zone stays too: a click while open only
    /// plays the click (0x5E65A4 opens only with `+0x2D74` and `+0x2CB4` both 0); that sample is 0x602FD0 =
    /// `Sound_click` 0x6ABA10 on the sound object `0x7C0040` (run 49 f3), which the window loop plays for every left
    /// click while the organiser is open (main.rs), so the button needs nothing of its own.
    pub(super) fn clip_button(&mut self, f: &mut Frame) {
        let (Some(oa), Some(_)) = (org_art::get(), recs()) else { return };
        let Some(b) = btn_81a() else { return };
        let bx = org_rec::draw_btn(f, oa, b, 0, self.ox, self.oy);
        self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Clip(ClipBtn::Open)));
    }

    /// 0x751140 selects one existing clipboard list directly. The gang tabs replace the two
    /// filter strips; an empty list stays empty rather than falling through to another gang.
    pub(super) fn gang_clipboard(&mut self, s: &Session) {
        let tab = self.ui_tab(&s.world);
        let buildings = self.clip.open && self.clip.mode == 1;
        let unattached = tab == super::TAB_UNATTACHED;
        // Both clipboard tables use display colours. Only narrow Fan tabs need conversion.
        let slot = if wide(&s.world) && !unattached {
            crate::gang_colour::slot(&s.world, self.tab_gang(&s.world))
        } else {
            usize::from(tab)
        };
        let raw = self.clip.raw(s);
        let c = Ctx::new(&s.world, s.player());
        let rows = |index: usize, mode: u8| -> Vec<Item> {
            raw.get(index).into_iter().flatten()
                .filter(|&&t| !matches!(t, Target::Person(p) if s.world.is_removed(p)))
                .map(|t| row_item(&c, t, mode)).collect()
        };
        let mut lists = empty_lists();
        let sub = if unattached { 6 } else if slot < 4 { slot + 2 } else { slot + 3 };
        lists[0][3].resize_with(sub + 1, Vec::new);
        lists[0][3][sub] = rows(if unattached { 17 } else { colour_list(slot) }, 0);
        // 0x508FD0's extra Buildings tab is not part of the ordinary picker.
        let mut sites = vec![Vec::new(); slot + 1];
        if !unattached && slot < 4 {
            sites[slot] = rows(111 + slot, 1);
        }
        lists[1].push(sites);
        self.clip.lists = lists;
        self.clip.open = true;
        self.clip.card_pending = false;
        self.clip.filter = None;
        self.clip.focus = false;
        self.clip.hover = None;
        self.clip.reset_view();
        self.clip.mode = u8::from(buildings);
        (self.clip.tab, self.clip.sub) = if buildings { (7, slot) } else { (3, sub) };
        self.acc.marks.clear();
    }

    // The compact independent clipboard has transparent padding over the stance
    // buttons. Keep both its click zone and tooltip blocker below their drawn boxes.
    fn clip_background(&mut self, (x, mut y, w, h): (i32, i32, i32, i32), compact_gangs: bool) {
        let bottom = y + h;
        if compact_gangs {
            for &(_, by, _, bh, action) in &self.buttons {
                if matches!(action, Btn::Offer(..) | Btn::OfferSelf(_)) {
                    y = y.max(by + bh);
                }
            }
        }
        self.buttons.push((x, y, w, bottom - y, Btn::Clip(ClipBtn::Bg)));
        org_rec::tip_block((x, y, w, bottom - y));
    }

    /// Draws the open clipboard (0x473150) and registers its buttons.
    pub(super) fn clip_draw(&mut self, f: &mut Frame, art: &Art) {
        if !self.clip.open {
            return;
        }
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let bg = org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        // run 80 j: 0x62A670 tests the sprite's 1-bit mask (0x6A1420), not its box: zone 9 only on its set pixels
        self.pic_mask(f, r.bg, Btn::Clip(ClipBtn::Bg));
        // `Org_hit_clipboard` 0x5903D0 ends with the background (0x62A670, zone 9, no tooltip): nothing under the open
        // clipboard (the squad rows) shows its tooltip
        let gangs = self.page == super::Page::Gangs;
        self.clip_background(bg, gangs && f.small && org_art::game_dir().is_some_and(|g| g.is_independent()));
        let group = |me: &mut Self, f: &mut Frame, g: &Group, st: &[u8], what: fn(u8) -> ClipBtn| {
            let boxes = org_rec::draw_group(f, oa, g, st, ox, oy);
            for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                if st.get(i).copied().unwrap_or(0) != 2 {
                    me.buttons.push((x, y, w, h, Btn::Clip(what(i as u8))));
                }
            }
            boxes
        };
        let m = usize::from(self.clip.mode.min(3));
        let (ms, ts, ss) = (self.clip.mode_states(), self.clip.tab_states(), self.clip.sub_states());
        // People / Buildings only in modes 0 / 1; mode 2 has no sub-tabs.
        // (the top of the People / Buildings buttons: GU33's count stays above them)
        let mut kinds_top = None;
        if gangs {
            // 0x47346C and 0x590836: only the switch, arrows and rows, no clasp, close or filters.
            let states = [u8::from(m == 0), u8::from(m == 1)];
            kinds_top = group(self, f, &r.kinds, &states, ClipBtn::Mode).iter().map(|b| b.1).min();
        } else {
            org_rec::draw_spr(f, oa, r.clip, 0, ox, oy);
            if m < 2 {
                kinds_top = group(self, f, &r.kinds, &ms, ClipBtn::Mode).iter().map(|b| b.1).min();
            }
            group(self, f, &r.tabs[m], &ts, ClipBtn::Tab);
            if let Some(g) = r.subs[m].get(self.clip.tab) {
                if self.clip.fan_cols != 0 && ss.len() > g.items.r800.len() {
                    self.clip_split_cells(f, oa, g, &ss, m as u8);
                } else {
                    group(self, f, g, &ss, ClipBtn::Sub);
                }
            }
            let bx = org_rec::draw_btn_b4(f, oa, r.close, 0, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Clip(ClipBtn::Close)));
        }
        let (up, down) = self.clip.page_states();
        let mut arrows = [None; 2];
        for (k, (b, st, what)) in [(r.up, up, ClipBtn::Up), (r.down, down, ClipBtn::Down)].into_iter().enumerate() {
            if st != 2 {
                let bx = org_rec::draw_btn_b4(f, oa, b, st, ox, oy);
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Clip(what)));
                arrows[k] = Some(bx);
            }
        }
        // Rows (0x6298E0): state 2 selected, 1 under the mouse, else 0 with the row's colour override; then the
        // marks (#252 in mode 3, #253 otherwise).
        let prev_ink = art.ink.get();
        // GU33: "first-last" / "of count" under the page-down arrow's place while the list is longer than a page
        if let Some(range) = self.clip.shown_range().filter(|_| self.clip.gu33()) {
            page_count(f, art, oa, r, arrows, range, kinds_top);
        }
        if gangs && self.gang_tab == Some(super::TAB_UNATTACHED) && org_art::game_dir().is_some_and(|g| g.is_independent()) {
            if let (Some(rec), Some(message)) = (r.rows.first(), self.clip.unattached_notice()) {
                let (x, y) = rec.at(f, ox, oy);
                art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                f.text(art, x, y, message);
            }
        }
        let top = self.clip.top;
        // GU33: only the rows wholly on the page (the original's 11th row lies under the page's bottom edge)
        let rows: Vec<Item> = self.clip.list().iter().skip(top).take(self.clip.rows()).cloned().collect();
        // run 80 j: the rows' zones are `Org_rec_text_hit` 0x62A800's (x ..= x + w, y ..= y + h), tested from row 0
        // down by `Org_hit_clipboard` 0x5903D0 (the first hit wins): row 0 takes its last line y + h = the next
        // row's first, so rows 1.. start a line lower (emulated original: rows at y 364, 386, 407, .., 470)
        let mut below = i32::MIN;
        for (i, (rec, it)) in r.rows.iter().zip(rows).enumerate() {
            let state = if self.clip.selected() == Some(top + i) {
                2
            } else if self.clip.hover == Some(i) {
                1
            } else {
                0
            };
            let ink = if state == 0 && it.colour != 0 { it.colour } else { rec.r800.ink[state].0 };
            art.ink.set(Some(oa.ink(ink)));
            let (x, y) = rec.at(f, ox, oy);
            let (w, h) = if f.small { (rec.r640.w, rec.r640.h) } else { (rec.r800.w, rec.r800.h) };
            f.text(art, x, y, &it.shown(art, w));
            let y0 = y.max(below);
            self.buttons.push((x, y0, w + 1, y + h + 1 - y0, Btn::Clip(ClipBtn::Row(top + i))));
            below = y + h + 1;
            if it.mark {
                let mk = if m == 3 { r.mark3[i] } else { r.mark[i] };
                org_rec::draw_spr(f, oa, mk, 0, ox, oy);
            }
        }
        // The edit box `+0x2D44` (record `+0x1F6`: x, y, max chars, width; ink 87) with the typed text and, while
        // it has the focus, the caret (0x5FA7B0): 2 pixels wide, the font's height, in the text colour, at the
        // caret's glyph offset − 2 (at x for the caret at 0), shown 500 ms of every 1000 from the last key.
        let ink = oa.ink(r.edit.r800.ink[0].0);
        let (x, y) = r.edit.at(f, ox, oy);
        if !self.clip.typed.is_empty() {
            art.ink.set(Some(ink));
            f.text(art, x, y, &self.clip.typed);
        }
        let fh = crate::msgbox::line_height(&art.font);
        let ew = if f.small { r.edit.r640.h } else { r.edit.r800.h };
        self.buttons.push((x, y, ew, fh, Btn::Clip(ClipBtn::Edit)));
        let since = crate::street_balloons::now_ms().saturating_sub(self.clip.key_ms);
        if self.clip.focus && since / 500 % 2 == 0 {
            let cx = if self.clip.typed.is_empty() { x } else { x + Frame::text_width(art, &self.clip.typed) - 2 };
            f.fill(cx, y, 2, fh, ink);
        }
        art.ink.set(prev_ink);
    }

    /// Fan, more than four gangs (run 82 ao): the sub-tab group of a tab with sub-tabs of colour slots 4..7
    /// ([`fan_sub`]). The original's cells are drawn as they are ([`org_rec::draw_group`], their tooltips with them);
    /// the colour cell of slot c − 4 of a game with a gang of colour slot c is then cut in two halves: the left one
    /// is the original cell's middle (its own sub-tab and state), the right one the middle of the red cell (slot
    /// 0) with its red shades in colour c (`gang_colour::palette`, as the narrow informer ticks) for the Fan sub-tab,
    /// with a text tooltip ("Purple Gang", "Purple Gang Territory", ...).
    fn clip_split_cells(&mut self, f: &mut Frame, oa: &org_art::OrgArt, g: &Group, ss: &[u8], m: u8) {
        use org_rec::virt_640;
        let (ox, oy, t) = (self.ox, self.oy, self.clip.tab);
        let boxes = org_rec::draw_group(f, oa, g, ss, ox, oy);
        let small = f.small;
        let (r, items) = if small { (g.rec.r640, &g.items.r640) } else { (g.rec.r800, &g.items.r800) };
        let at = |x: i32, y: i32| if small { (virt_640(x), virt_640(y)) } else { (ox + x, oy + y) };
        let item = |i: usize| items.get(i).map_or(at(r.x, r.y), |&(dx, dy)| at(r.x + dx, r.y + dy));
        let (gx, gy) = at(r.x, r.y);
        // one half: the group background and source cell `src` (state `st`) moved onto cell `cell`, shifted by `sx`
        // so the source's middle is the half's middle, clipped to the half
        let half = |f: &mut Frame, cell: usize, src: usize, st: u8, pal: &[u32; 256], clip: (i32, i32, i32, i32), sx: i32| {
            let ((cx, cy), (srcx, srcy)) = (item(cell), item(src));
            let (dx, dy) = (cx - srcx + sx, cy - srcy);
            let prev = f.clip;
            f.set_clip(clip.0, clip.1, clip.2, clip.3);
            let c = f.clip;
            f.clip = (c.0.max(prev.0), c.1.max(prev.1), c.2.min(prev.2), c.3.min(prev.3));
            oa.draw_pal(f, r.file, u16::from(r.bg), gx + dx, gy + dy, pal);
            if let Some(sp) = r.item_sprite(src, st) {
                oa.draw_pal(f, r.file, u16::from(sp), srcx + dx, srcy + dy, pal);
            }
            f.clip = prev;
        };
        for (i, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            let st = ss.get(i).copied().unwrap_or(0);
            let split = fan_sub_of_cell(m, t, i).and_then(|k| fan_sub(m, t, k).map(|(_, c)| (k, c))).filter(|&(_, c)| self.clip.fan_cols >> (c - 4) & 1 != 0);
            let Some((k, c)) = split else {
                if st != 2 {
                    self.buttons.push((x, y, bw, bh, Btn::Clip(ClipBtn::Sub(i as u8))));
                }
                continue;
            };
            let kst = ss.get(k).copied().unwrap_or(2);
            // the red cell: the first colour cell (slot 0) of the tab
            let red = i - (c - 4);
            let hw = bw / 2;
            half(f, i, i, st, &oa.rgb, (x, y, x + hw, y + bh), -bw / 4);
            let pal = crate::gang_colour::palette(&oa.rgb, c);
            half(f, i, red, kst, &pal, (x + hw, y, x + bw, y + bh), bw / 4);
            if st != 2 {
                self.buttons.push((x, y, hw, bh, Btn::Clip(ClipBtn::Sub(i as u8))));
            }
            if kst != 2 {
                self.buttons.push((x + hw, y, bw - hw, bh, Btn::Clip(ClipBtn::Sub(k as u8))));
            }
            let name = crate::gang_colour::NAMES[c];
            let text = if m == 1 { format!("{name} Gang Territory") } else { format!("{name} Gang") };
            let at = f.map(x + bw, y);
            org_rec::tip_push_text((x + hw, y, bw - hw, bh), (at.0 + 5, at.1), text);
        }
    }

    /// The row under the mouse (hover state 1 of 0x50E330), from the rows registered by the last draw.
    pub fn clip_hover(&mut self, mx: i32, my: i32) {
        if !self.clip.open {
            self.clip.hover = None;
            return;
        }
        let top = self.clip.top;
        self.clip.hover = self.buttons.iter().rev().find_map(|&(x, y, w, h, b)| match b {
            Btn::Clip(ClipBtn::Row(i)) if mx >= x && my >= y && mx < x + w && my < y + h => i.checked_sub(top),
            _ => None,
        });
    }

    /// Whether the clipboard is open (its edit box then takes the typed keys).
    pub fn clip_is_open(&self) -> bool {
        self.clip.open
    }

    /// GU33: a mouse-wheel turn of `notches` (> 0 away from the player) at UI point (x, y). Over the open clipboard
    /// (its art, rows, tabs, sub-tabs, People / Buildings, arrows, Close or edit box; not a panel drawn over it) the
    /// list scrolls one row per notch ([`ClipUi::scroll`]). True when the clipboard took the turn. The original
    /// reads no wheel, so `--keep-bug GU33` / `--original-bugs` leave it out.
    pub fn clip_wheel(&mut self, x: i32, y: i32, notches: i32) -> bool {
        if notches == 0 || !self.clip.open || !self.clip.gu33() {
            return false;
        }
        use ClipBtn::*;
        if !matches!(self.hit(x, y), Some(Btn::Clip(Bg | Row(_) | Up | Down | Tab(_) | Sub(_) | Mode(_) | Close | Edit))) {
            return false;
        }
        self.clip.scroll(notches);
        true
    }

    /// GU33: the wheel over the organiser's lists: the business type panel ([`Organiser::biz_wheel`]), else the
    /// clipboard ([`Organiser::clip_wheel`]). True when one of them took the turn.
    pub fn list_wheel(&mut self, x: i32, y: i32, notches: i32) -> bool {
        self.biz_wheel(x, y, notches) || self.clip_wheel(x, y, notches)
    }

    /// The first shown entry of the open clipboard's list (play scripts).
    pub fn clip_top(&self) -> Option<usize> {
        self.clip.open.then_some(self.clip.top)
    }

    /// A key while the clipboard is open (0x50E330: Down / PgDn / Up / PgUp); the selected person goes to the job
    /// card. Returns whether the key was used.
    pub fn clip_key(&mut self, s: &mut Session, vk: u32) -> bool {
        if !self.clip.open || !matches!(vk, VK_DOWN | VK_NEXT | VK_UP | VK_PRIOR) {
            return false;
        }
        if let Some(t) = self.clip.key(vk) {
            self.clip_pick(s, t);
        }
        true
    }

    /// Enter / Return for the clipboard's edit box (0x5FAAF0): its focus (given when the clipboard opens, 0x50ED00 ->
    /// 0x5FBB70) is dropped. True when it had the focus.
    pub fn clip_drop_focus(&mut self) -> bool {
        let had = self.clip.open && self.clip.focus;
        if had {
            self.clip.focus = false;
        }
        had
    }

    /// A character for the clipboard's edit box (typed search 0x50B720).
    pub fn clip_char(&mut self, c: char) -> bool {
        if !self.clip.open {
            return false;
        }
        let max = recs().map_or(24, |r| r.edit.r800.w.max(1) as usize);
        self.clip.type_char(c, max);
        true
    }

    /// Opens the clipboard as the job card's target picker for a person or building order (the target row);
    /// false for orders without such a target (area orders keep the City Plan pick) or without the records.
    pub(super) fn clip_open_picker(&mut self, s: &Session) -> bool {
        if recs().is_none() || org_art::get().is_none() {
            return false;
        }
        let (kind, _) = oi::CARD_KINDS[self.ord.kind];
        let mode = match oi::target_class(kind) {
            TargetClass::Person => 0,
            TargetClass::Building => 1,
            _ => return false,
        };
        self.clip_hold();
        self.clip.open(s, Some(kind), mode);
        if !self.clip.open {
            self.ord.msg = "No targets for this order.".into();
        }
        true
    }

    /// `DAT_007B3B80` for the clipboard's 0x5FBB70: whether another edit box over the organiser (the team name box,
    /// the legend's, the Save panel's) has the focus; set before each open.
    pub(super) fn clip_hold(&mut self) {
        self.clip.held = self.wins_focus();
    }

    pub(super) fn clip_click(&mut self, s: &mut Session, b: ClipBtn) {
        match b {
            ClipBtn::Mode(m) if self.page == super::Page::Gangs => {
                if m != self.clip.mode && m < 2 {
                    self.clip.mode = m;
                    // 0x5ECE6C / 0x5ECEB7: changing lists on the unattached tab returns to gang zero.
                    if self.ui_tab(&s.world) == super::TAB_UNATTACHED {
                        self.gang_tab = Some(0);
                        self.gang_cards(s);
                    }
                    self.gang_clipboard(s);
                }
            }
            // 0x5ED8F0 with the payroll filter left behind: People / Buildings disabled, no mode bit: stays closed
            ClipBtn::Open if self.clip.payroll_stale || self.clip.open => {}
            ClipBtn::Open => {
                self.clip_hold();
                // 0x50ED00 hides the clipboard, not the Audit filter. 0x5ED8F0
                // still finds mode 2 on reopening, but not after cancelling the card.
                if self.clip.mode == 2 {
                    self.clip.card_pending = self.page == super::Page::Accountant && self.acc.card.as_ref().is_some_and(|c| c.view.is_none());
                }
                if self.clip.open_pending() {
                    if self.clip.open && self.clip.mode == 2 {
                        self.acc.marks.clear(); // 0x5EDA34: 0x50F3C0(-1)
                    }
                    return;
                }
                self.clip.open(s, None, 0);
                if self.clip.open {
                    // 0x50F3C0(-1) / 0x50F050(-1): the marks cleared
                    self.acc.marks.clear();
                }
            }
            ClipBtn::AccReports | ClipBtn::AccOrders | ClipBtn::AccTab(_) => self.acc_click(s, b),
            b => {
                // 0x50ED00(0) on the accountant page closes its Bribes / Police on Payroll tab; the payroll filter
                // stays (0x50B660 is not called)
                if b == ClipBtn::Close && self.page == super::Page::Accountant && matches!(self.rep.tab, Some(1 | 2)) {
                    if self.rep.tab == Some(2) {
                        self.clip.payroll_stale = true;
                    }
                    self.rep.tab = None;
                }
                // on the lawyer page with Squealers / Legal Proceedings / Employed Police: 0x6C7A90 (the filter
                // reset, the officer card closed), `+0x14CC` = −1
                if b == ClipBtn::Close && self.page == super::Page::Lawyer && matches!(self.rep.tab, Some(1 | 4 | 5)) {
                    self.law_close_tab();
                }
                if let Some(t) = self.clip.click(b) {
                    self.clip_pick(s, t);
                }
            }
        }
    }

    /// A row's target goes on the job card when a new order there takes it (0x5B85F0 for a person). The
    /// original's row handler (mode `+0x2D4C` 0 / 2 / 3: 0x50F3C0 then 0x5B85F0; mode 1, Buildings: 0x50F050
    /// only) never puts a building row on the card: that is picked on the map. The front-end order card without a
    /// map selection (orders.rs) still takes a building row (front-end stand-in).
    fn clip_pick(&mut self, s: &mut Session, t: Target) {
        // 0x50F3C0 / 0x50F050: the row's map marks and the map page centred (accountant.rs)
        let list: Vec<Target> = self.clip.list().iter().map(|it| it.target).collect();
        self.clip_mark(s, t, &list);
        if self.page == super::Page::Gangs {
            // 0x50F3C0 calls 0x7511C0 only with the right-hand cards, not the map. Find the
            // person in skill order, not the clipboard's surname order, and refill from that index.
            if let Target::Person(p) = t {
                if !self.gangs_map {
                    self.sel = None;
                    if let Some(index) = self.gangs_ids(s).iter().position(|&id| id == p) {
                        self.gang_scroll = index;
                        self.sel = Some(p);
                        self.gang_cards(s);
                    }
                }
            }
            return;
        }
        // the accountant page: the officer card (Police on Payroll) or the Audit card's target (audit_card.rs);
        // the lawyer page: the bribe card's target (law_card.rs)
        if let Target::Person(p) = t {
            if self.law_row_pick(s, p) || self.acc_row_pick(s, p) {
                return;
            }
            // GL11: a detective on a case of the gang, clicked on the lawyer page with no card open: the Bribe
            // Officials card with him as its person, as if picked from its own list
            if self.law_detective_pick(s, p) {
                return;
            }
        }
        if !self.ord.open || self.ord.view.is_some() {
            return;
        }
        // the book card with a map selection (cardsel.rs): a person row is the card's person (0x5B85F0); a building
        // row only marks and centres the map (0x50F050), the building is picked on the map
        if self.card_sel_active() {
            if let Target::Person(p) = t {
                self.card_person(s, p);
            } else if let Target::Building { x, y, .. } = t {
                let (x, y) = (i32::from(x), i32::from(y));
                if self.ord.order == Some(8) && super::targets::civic_donation(&s.world, x, y)
                    && self.ord.sel.as_ref().is_some_and(|c| !sim::plans::gbit(&c.sel, x, y))
                {
                    self.card_roof_press(s, x, y);
                }
            }
            return;
        }
        let g = super::player_gang(s);
        let (kind, class) = oi::CARD_KINDS[self.ord.kind];
        let ok = match (class, t) {
            (TargetClass::Person, Target::Person(p)) => oi::person_ok(&s.world, g, kind, p),
            (TargetClass::Building, Target::Building { .. }) => true,
            _ => false,
        };
        if ok {
            self.ord.picked = Some(t);
            self.ord.msg.clear();
            self.price_target(s);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The Accountant page's openers (run 29 piece C). `Org_draw_accountant_left` 0x4747C0 (member `+0x13E8` =
// 0x7AD758) draws, besides the staff card, the Reports `+0x1C2` / Orders `+0x1D0` buttons (states `+0x1461` /
// `+0x1462`, shared with the Lieutenants page), with Reports on the report tab group `+0x1DE` (Finances, Bribes,
// Police on Payroll, Tax Evasion, Audit; zones 0x2CF..0x2D3, states `+0x38E0..+0x38E4`, the open one `+0x14CC`
// pressed), with Orders on the order group `+0x1EE` (Audit, zone 0x2D9, state `+0x38E5`), the clipboard button
// `+0x13C4 + 0x81A` and the mode group `+0x13C4 + 0x828`. Clicks 0x5E84B0: the open tab again closes it; Bribes
// opens the clipboard in mode 3 (0x508260 / 0x50AB60, right page 4); Police on Payroll in People with the filter
// 0x20000 (only Police / Police on Payroll; People / Buildings off; sub-tab preset 1); Finances shows the finance
// page (7), Tax Evasion / Audit set the right page's flags `+0x38DE` / `+0x38DB`. Closing the clipboard there
// (0x50ED00(0) on page 7 with tab 1 / 2) closes the tab. Tab states (0x6004C0 / 0x600940): Finances on; Bribes when
// a mode-3 list has entries (`+0x2D5B` ≠ 2); Police on Payroll when list 8 has entries and the gang has a lawyer;
// with an accountant who is not arrested (`+0x84` bit 7 / bit 19), Tax Evasion, and Audit while his `+0xF4` (the
// audit target) is set. The tab effects, right pages, panels and tooltips: organiser/accountant.rs (run 29 piece F).
// Not ported: the Audit job card (class 0x18; the Audit order opens only the mode-2 pick of 0x5BAF80).
// ---------------------------------------------------------------------------------------------------------------

/// The accountant page's panel records (member 0x7AD758).
pub struct AccRecs {
    pub reports: Pair<BtnRec>,
    pub orders: Pair<BtnRec>,
    pub tabs: Group,
    pub audit: Group,
}

impl AccRecs {
    pub fn load(exe: &[u8]) -> Option<AccRecs> {
        let m = org_rec::ACCOUNTANT.member800;
        Some(AccRecs {
            reports: read(exe, m, 0x1C2, BtnRec::parse)?,
            orders: read(exe, m, 0x1D0, BtnRec::parse)?,
            tabs: Group::load(exe, m, 0x1DE)?,
            audit: Group::load(exe, m, 0x1EE)?,
        })
    }
}

pub(super) fn acc_recs() -> Option<&'static AccRecs> {
    static R: OnceLock<Option<AccRecs>> = OnceLock::new();
    R.get_or_init(|| org_art::exe().and_then(|e| AccRecs::load(&e))).as_ref()
}

impl ClipUi {
    /// Police on Payroll of the accountant page (0x50B600 with the filter 0x20000): People only, the one list
    /// (Police / Police on Payroll), the People / Buildings buttons off.
    pub fn open_payroll(&mut self, s: &Session) {
        let raw = self.raw(s);
        self.fan_cols = fan_colours(&s.world);
        let mut l = build(s, &raw, None);
        for (m, lists) in l.iter_mut().enumerate() {
            for (t, subs) in lists.iter_mut().enumerate() {
                for (k, list) in subs.iter_mut().enumerate() {
                    if (m, t, k) != (0, 1, 1) {
                        list.clear();
                    }
                }
            }
        }
        self.open_lists(l, None, 0);
        self.kinds_off = true;
    }

    /// BUGS.md GL11: the picker's rows of the detectives in `cases` (detective, case text) carry the case
    /// ([`Item::note`]).
    pub fn note_cases(&mut self, cases: &std::collections::HashMap<ObjId, String>) {
        for it in self.lists.iter_mut().flatten().flatten().flatten() {
            if let Target::Person(p) = it.target {
                if let Some(c) = cases.get(&p) {
                    it.note = c.clone();
                }
            }
        }
    }

    /// Every row of People (mode 0) in every tab and sub-tab (tests).
    #[cfg(test)]
    pub(super) fn people_rows(&self) -> Vec<Item> {
        self.lists[0].iter().flatten().flatten().cloned().collect()
    }

    /// Every row target of People (mode 0) / Buildings (mode 1) (tests).
    #[cfg(test)]
    pub(super) fn targets_of(&self, mode: usize) -> Vec<Target> {
        self.lists[mode].iter().flatten().flatten().map(|it| it.target).collect()
    }

    /// The job card picker's filter template (0x5BB0F0 / 0x5BB370: 0x50B600 with a template of 0x5BC170 narrowed
    /// by 0x50BD30): byte 0 = People / Buildings (recomputed: bit 0 when a People bit is left, bit 1 for Buildings),
    /// bytes 1..8 the People tabs and 9..15 the Buildings tabs (bits = sub-tabs, [`filter_bit`]). 0x50BD30 keeps a
    /// People bit when its list holds one of the targets `people` (binary search 0x50DF80; none when the target count
    /// is 0) and a Buildings bit when its list's map bitmap has a tile of the target grid `grid` (0x411D30); the rows
    /// are narrowed the same way (0x50B9A0 / 0x50BBE0). `None` = not narrowed (no caller: the lawyer's
    /// cards pass their target sets). Modes 2 / 3 empty. Opens `mode` on its first enabled tab (0x5083A0 / 0x508FD0); nothing
    /// there → closed (0x50ED00(0)).
    pub fn open_template(
        &mut self,
        s: &Session,
        mask: &[u8; 16],
        people: Option<&std::collections::HashSet<ObjId>>,
        grid: Option<&std::collections::HashSet<(i32, i32)>>,
        mode: u8,
    ) {
        let raw = self.raw(s);
        let mut l = build(s, &raw, None);
        self.fan_cols = fan_colours(&s.world);
        let own = crate::plan::gang_colour(&s.world, s.player());
        for (m, lists) in l.iter_mut().enumerate().take(2) {
            for (t, subs) in lists.iter_mut().enumerate() {
                for (k, list) in subs.iter_mut().enumerate() {
                    if masked_off(mask, m as u8, t, k, own) {
                        list.clear();
                        continue;
                    }
                    list.retain(|it| match it.target {
                        Target::Person(p) => people.is_none_or(|set| set.contains(&p)),
                        Target::Building { x, y, .. } => grid.is_none_or(|g| g.contains(&(i32::from(x), i32::from(y)))),
                        _ => false,
                    });
                }
            }
        }
        for m in 2..4 {
            for list in l[m].iter_mut().flatten() {
                list.clear();
            }
        }
        let was_open = self.open;
        self.lists = l;
        self.stale = None;
        self.filter = None;
        self.kinds_off = false;
        self.payroll_stale = false;
        self.hover = None;
        self.mode = mode;
        self.open = self.first();
        if self.open && !was_open {
            // 0x5FBB70: only while no other box has the focus
            self.focus = !self.held;
            if self.focus {
                self.key_ms = crate::street_balloons::now_ms();
            }
        }
    }

    /// Squealers of the lawyer page (0x6C9640 at the organiser's opening, 0x6C97D0 on the tab): the targets are the
    /// entries of the builder lists 26 and 29; the filter `+0x3933`: People and Buildings on, People only tab 6
    /// bit 3 (list 26) and tab 7 bit 2 (list 29), Buildings tabs 0, 1, 2 and 4 every sub-tab; 0x50BD30 keeps a bit
    /// when its list holds a target, the building rows narrowed to the cells of the grid `+0x3944` (each target's
    /// tile and, for a building tile of kind 1..10, tile vt `+0x70`, law_card::building_tiles). Opens in People on
    /// the first non-empty tab (0x5083A0); closed when People has nothing.
    pub fn open_squealers(&mut self, s: &Session) {
        let w = &s.world;
        let raw = self.raw(s);
        self.fan_cols = fan_colours(w);
        let mut l = build(s, &raw, None);
        let c = Ctx::new(w, s.player());
        let keep_people = |t: usize, k: usize| (t, k) == (6, 3) || (t, k) == (7, 2);
        for (t, subs) in l[0].iter_mut().enumerate() {
            for (k, list) in subs.iter_mut().enumerate() {
                if !keep_people(t, k) {
                    list.clear();
                }
            }
        }
        // the grid `+0x3944`: each target's tile (0x411E80) and, on a building tile (kind 1..10), its building's
        // tiles (tile vt `+0x70`, law_card::building_tiles)
        let mut grid = std::collections::HashSet::new();
        for subs in &l[0] {
            for it in subs.iter().flatten() {
                if let Target::Person(p) = it.target {
                    if let Some(e) = w.obj(p).data.entity() {
                        let (x, y) = (i32::from(e.pos.x), i32::from(e.pos.y));
                        grid.extend(super::law_card::building_tiles(w, x, y));
                    }
                }
            }
        }
        let _ = &c;
        for (t, subs) in l[1].iter_mut().enumerate() {
            for list in subs.iter_mut() {
                if matches!(t, 0 | 1 | 2 | 4) {
                    list.retain(|it| match it.target {
                        Target::Building { x, y, .. } => grid.contains(&(i32::from(x), i32::from(y))),
                        _ => false,
                    });
                } else {
                    list.clear();
                }
            }
        }
        for m in 2..4 {
            for list in l[m].iter_mut().flatten() {
                list.clear();
            }
        }
        let was_open = self.open;
        self.lists = l;
        self.stale = None;
        self.filter = None;
        self.kinds_off = false;
        self.payroll_stale = false;
        self.hover = None;
        self.mode = 0;
        self.open = self.first();
        if self.open && !was_open {
            // 0x5FBB70: only while no other box has the focus
            self.focus = !self.held;
            if self.focus {
                self.key_ms = crate::street_balloons::now_ms();
            }
        }
    }
}

impl Organiser {
    /// The accountant tab states (0x6004C0 / 0x600940): Finances on; Bribes when a mode-3 list has entries; Police on
    /// Payroll when list 8 has entries and the gang has a lawyer; Tax Evasion for an accountant who is not arrested
    /// (`+0x372D` / `+0x372E`), Audit as well and only while his `+0xF4` (audit target) is set.
    fn acc_tab_states(&self, s: &Session) -> [u8; 5] {
        let w = &s.world;
        let g = w.obj(super::player_gang(s));
        let acc = super::accountant::accountant(s);
        let lawyer = !g.child_list("t1b").is_empty();
        let (any3, payroll) = self.clip.tab_lists(s);
        let free = acc.is_some_and(|a| !super::accountant::acc_out(w, a));
        let audit = acc.is_some_and(|a| free && super::accountant::audit_target(w, a).is_some());
        let on = |b: bool| if b { 0 } else { 2 };
        let mut st = [0, on(any3), on(payroll && lawyer), on(free), on(audit)];
        if let Some(t) = self.rep.tab.filter(|&t| t < 5) {
            st[usize::from(t)] = 1;
        }
        st
    }

    /// The accountant page's Reports / Orders buttons, its report tabs or the Audit order group, and the clipboard
    /// button (0x4747C0). Orders is disabled without an accountant (0x601020); the Audit order without an
    /// accountant, for an arrested one or without lieutenants and buildings (0x6004C0 `+0x38E5`).
    pub(super) fn acc_panel(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), acc_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let reports = self.rep.panel == super::reports::Panel::Reports;
        let orders = self.rep.panel == super::reports::Panel::Orders;
        let acc = super::accountant::accountant(s);
        let tips = super::accountant::page_recs();
        if reports {
            let st = self.acc_tab_states(s);
            let boxes = org_rec::draw_group(f, oa, &r.tabs, &st, ox, oy);
            for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                if st[i] != 2 {
                    self.buttons.push((x, y, w, h, Btn::Clip(ClipBtn::AccTab(i as u8))));
                }
            }
            if let Some(t) = tips {
                self.tip_group(f, &r.tabs, t.tip_tabs, &boxes);
            }
        } else if orders {
            // 0x6004C0 at 0x60089A: disabled without lieutenants (`+0x138` = 0) only when 0x4125F0 finds the grid
            // of list 0x17 (`+0x2F88`, our buildings, the Audit's other targets) empty
            let ours = sim::plans::gcount(&self.targets_for(s).grids[0x17]) > 0;
            let w = &s.world;
            let lts = !w.obj(super::player_gang(s)).child_list("t1f_a").is_empty();
            let ok = acc.is_some_and(|a| !super::accountant::acc_out(w, a)) && (lts || ours);
            let boxes = org_rec::draw_group(f, oa, &r.audit, &[if ok { 0 } else { 2 }], ox, oy);
            if let (true, Some(&(x, y, w, h))) = (ok, boxes.first()) {
                self.buttons.push((x, y, w, h, Btn::Acc(super::accountant::AccBtn::AuditOrder)));
            }
            if let Some(t) = tips {
                self.tip_group(f, &r.audit, t.tip_audit, &boxes);
            }
        }
        self.clip_button(f);
        // run 35 J: the mode group `+0x13C4 + 0x828` (0x4747C0 draws it after the clipboard button; the hit test
        // 0x591250 tests it as `+0x13E8 + 0x21C`, the same place and states `+0x3ADC`): 0x601020 sets Pool and
        // Weapons 2, Vehicles 0 with an accountant who is not arrested (`+0x372D` / `+0x372E`), else 2. Vehicles
        // (zone 0x2E4, 0x5E84B0) sets the holder kind to accountant (`+0x3B50` = 1) and opens the Resources page
        // (0x5312D0).
        if let Some(top) = org_rec::res_top() {
            let free = acc.is_some_and(|a| !super::accountant::acc_out(&s.world, a));
            let st = [2, if free { 0 } else { 2 }, 2];
            let boxes = org_rec::draw_group(f, oa, &top.mode, &st, ox, oy);
            if let (true, Some(&(x, y, w, h))) = (free, boxes.get(1)) {
                self.buttons.push((x, y, w, h, Btn::Acc(super::accountant::AccBtn::Vehicles)));
            }
        }
        // Orders 2 without an accountant, and as the entry 0x601020 left it (`acc.orders_off`); with neither panel
        // on ([`super::reports::Panel::Off`]) both buttons are up
        let orders_off = acc.is_none() || self.acc.orders_off;
        let orders_state = |on: bool| if orders_off { 2 } else { u8::from(on) };
        for (b, st, what) in [(r.reports, u8::from(reports), ClipBtn::AccReports), (r.orders, orders_state(orders), ClipBtn::AccOrders)] {
            let bx = org_rec::draw_btn(f, oa, b, st, ox, oy);
            if st != 2 {
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Clip(what)));
            }
        }
        self.acc_tips(f, s);
    }
}

/// The clipboard button record `+0x81A` of member `+0x13C4`.
pub(super) fn btn_81a() -> Option<Pair<BtnRec>> {
    static B: OnceLock<Option<Pair<BtnRec>>> = OnceLock::new();
    *B.get_or_init(|| {
        let e = org_art::exe()?;
        read(&e, org_rec::lt::MEMBER800, 0x81A, BtnRec::parse)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "run alone with OPENGOC_ASSET_PACK pointing to the independent pack"]
    fn independent_clipboard_stacks_clear_the_book_edge() {
        let pack = std::env::var_os("OPENGOC_ASSET_PACK").unwrap();
        let game = formats::GameDir::from_root(std::path::PathBuf::new()).with_pack(pack, false).with_independent(vec![]);
        org_art::init(&game);
        let r = recs().unwrap();
        for (w, h) in crate::screen_size::SIZES {
            let mut f = Frame::new(w, h);
            f.small = org_art::select(w, h);
            let oa = org_art::get().unwrap();
            let (ox, oy) = ((w - 800).max(0) / 2, (h - 600).max(0) / 2);
            let edge = f.map(0, oy + 48 + super::super::PAGE_ART_H).1;
            for g in [&r.kinds, &r.tabs[0], &r.tabs[1], &r.subs[1][0]] {
                let boxes = org_rec::draw_group(&mut f, oa, g, &[], ox, oy);
                let &(_, y, bw, bh) = boxes.last().unwrap();
                let bottom = f.map(0, y + bh).1;
                assert!(bw > 0 && bh > 0 && bottom <= edge - 4, "{w}, group {}: {bottom} vs {edge}", g.rec.r800.bg);
            }
        }
    }

    #[test]
    fn count_lines_end_inside_the_page_in_frame_pixels() {
        for (w, h, scale) in [(640, 480, 1), (800, 600, 1), (1024, 768, 1), (1920, 1080, 2)] {
            let mut f = Frame::new(w / scale, h / scale);
            f.small = w == 640;
            for edge in [f.w / 2, f.w / 2 - 7] {
                f.clip.2 = edge;
                for width in [37, 56, 71] {
                    let x = count_left(&f, 405 + (f.w - 800).max(0) / 2, width);
                    assert_eq!((f.map(x, 0).0 + width) * scale, (edge - 2) * scale);
                }
            }
        }
    }

    #[test]
    fn compact_clipboard_leaves_stance_actions_and_tips_exposed() {
        let mut o = Organiser::new();
        o.small = true;
        org_rec::tips_begin();
        let centres = [69, 109, 149, 188, 228];
        for (k, cx) in centres.into_iter().enumerate() {
            let (x, y) = Frame::unmap(cx - 16, 204);
            let (end, bottom) = Frame::unmap(cx + 16, 232);
            let r = (x, y, end - x, bottom - y);
            o.buttons.push((x, y, r.2, r.3, Btn::Offer(1, k as u8)));
            let id = 467 + k as u16;
            org_rec::tip_push(org_rec::RecTip { r, id, at: (0, 0), help: id });
        }
        o.clip_background((52, 271, 355, 330), true);
        o.acc.tips = org_rec::tips_end();
        for (k, cx) in centres.into_iter().enumerate() {
            for (x, y) in [(cx, 217), (cx - 16, 204), (cx + 15, 204), (cx - 16, 231), (cx + 15, 231)] {
                assert_eq!(o.hit(x, y), Some(Btn::Offer(1, k as u8)));
                assert_eq!(o.org_tooltip(x, y).map(|t| t.0), Some(467 + k as u16));
            }
            assert_eq!(o.hit(cx, 232), Some(Btn::Clip(ClipBtn::Bg)));
            assert!(o.org_tooltip(cx, 232).is_none());
        }
    }

    fn exe() -> Option<Vec<u8>> {
        formats::test_game_dir().and_then(|game| game.read_executable().ok())
    }

    /// The clipboard records (800 set) as read from 0x473150, and their zones / tooltip ids (group `+10` / `+12`).
    #[test]
    fn clipboard_records_from_exe() {
        let Some(e) = exe() else { return };
        let r = Recs::load(&e).unwrap();
        let sp = |p: Pair<SprRec>| (p.r800.x, p.r800.y, p.r800.file, p.r800.sprite);
        assert_eq!(sp(r.bg), (48, 272, 26, 244));
        assert_eq!(sp(r.clip), (208, 272, 26, 254));
        let g = |g: &Group| (g.rec.r800.x, g.rec.r800.y, g.rec.r800.file, g.rec.r800.bg, g.rec.r800.count);
        assert_eq!(g(&r.kinds), (355, 495, 26, 247, 2));
        assert_eq!(g(&r.tabs[0]), (51, 323, 26, 0, 8));
        assert_eq!(g(&r.tabs[1]), (51, 323, 26, 85, 7));
        assert_eq!(g(&r.tabs[2]), (51, 323, 26, 224, 2));
        assert_eq!(g(&r.tabs[3]), (51, 323, 26, 209, 7));
        let counts: Vec<u8> = r.subs[0].iter().map(|s| s.rec.r800.count).collect();
        assert_eq!(counts, PEOPLE.iter().map(|p| p.1.len() as u8).collect::<Vec<_>>());
        let counts: Vec<usize> = r.subs[1].iter().map(|s| usize::from(s.rec.r800.count)).collect();
        assert_eq!(counts, BUILDING_SUB_COUNT);
        assert_eq!(r.subs[3][0].rec.r800.file, 29);
        let counts: Vec<usize> = r.subs[3].iter().map(|s| usize::from(s.rec.r800.count)).collect();
        assert_eq!(counts, MODE3_LISTS.iter().map(|l| l.len()).collect::<Vec<_>>());
        let ed = r.edit.r800;
        assert_eq!((ed.x, ed.y, ed.w, ed.h, ed.ink[0].0), (123, 335, 24, 224, 87));
        let b = |b: Pair<BtnRec>| (b.r800.x, b.r800.y, b.r800.b4, b.r800.sprite);
        assert_eq!(b(r.close), (362, 321, 26, [245, 246, 245]));
        assert_eq!(b(r.up), (367, 381, 26, [240, 242, 240]));
        assert_eq!(b(r.down), (367, 430, 26, [241, 243, 241]));
        let rows: Vec<_> = r.rows.iter().map(|t| (t.r800.x, t.r800.y, t.r800.w, t.r800.h, t.r800.ink[0].0, t.r800.ink[2].0)).collect();
        assert_eq!(rows[0], (124, 364, 196, 21, 87, 3));
        assert_eq!(rows[10], (124, 574, 196, 21, 87, 3));
        assert_eq!(sp(r.mark[0]), (322, 362, 26, 253));
        assert_eq!(sp(r.mark3[10]), (322, 572, 26, 252));
        // Zones (+8 of buttons and rows, +10 of groups) and the first tooltip id (+12 of groups).
        let u16at = |o: u32| u16::from_le_bytes(org_art::pe_slice(&e, MEMBER + o, 2).unwrap().try_into().unwrap());
        assert_eq!([u16at(0x1CC + 8), u16at(0x1DA + 8), u16at(0x1E8 + 8)], [0xAD, 0xAE, 0xAF]);
        assert_eq!([u16at(0xC + 10), u16at(0x1C + 10), u16at(0x2C + 10)], [0x2E0, 0x318, 0x322]);
        assert_eq!([u16at(0xC + 12), u16at(0x1C + 12), u16at(0x2C + 12), u16at(0xAC + 12), u16at(0xBC + 12)], [157, 235, 243, 271, 278]);
        assert_eq!([u16at(0x202 + 14), u16at(0x2CA + 14)], [0xB0, 0xBA]);
        // The clipboard button +0x81A of the Lieutenants page.
        let o = read(&e, org_rec::lt::MEMBER800, 0x81A, BtnRec::parse).unwrap().r800;
        assert_eq!((o.x, o.y, o.b4, o.sprite), (323, 355, 0, [99, 100, 99]));
        assert_eq!(u16::from_le_bytes(org_art::pe_slice(&e, org_rec::lt::MEMBER800 + 0x81A + 8, 2).unwrap().try_into().unwrap()), 0xE6);
    }

    /// Paging (0x50E330): page down stops at count − 11, page up at 0; arrow states.
    #[test]
    fn clipboard_paging() {
        let mut c = ClipUi::default();
        let it = |i: usize| Item::plain(Target::Block { bx: i as u8, by: 0 }, format!("{i:03}"));
        c.lists = empty_lists();
        c.lists[0][7][0] = (0..30).map(it).collect();
        assert!(c.first());
        assert_eq!((c.tab, c.sub), (7, 0));
        assert_eq!(c.page_states(), (2, 0));
        c.click(ClipBtn::Down);
        assert_eq!(c.top, 11);
        c.click(ClipBtn::Down);
        assert_eq!(c.top, 19);
        assert_eq!(c.page_states(), (0, 2));
        c.click(ClipBtn::Up);
        c.click(ClipBtn::Up);
        assert_eq!(c.top, 0);
        assert_eq!(c.click(ClipBtn::Row(3)), Some(Target::Block { bx: 3, by: 0 }));
        assert_eq!(c.selected(), Some(3));
        assert_eq!(c.tab_states(), [2, 2, 2, 2, 2, 2, 2, 1]);
        assert_eq!(c.sub_states(), [1, 2, 2]);
        assert_eq!(c.mode_states(), [1, 2]);
    }

    fn thirty() -> ClipUi {
        let mut c = ClipUi::default();
        let it = |i: usize| Item::plain(Target::Block { bx: i as u8, by: 0 }, format!("{i:03}"));
        c.lists = empty_lists();
        c.lists[0][7][0] = (0..30).map(it).collect();
        assert!(c.first());
        // the edit box has the focus as when the clipboard opens (0x5FBB70)
        c.focus = true;
        c
    }

    /// The keys of 0x50E330 on a 30-entry list: a fresh list has sel 0 with the selection off, so Down selects
    /// entry 1; Down past the page scrolls by one; PgDn / PgUp jump 11 and stop at count − 11 / 0; Up stops at 0.
    #[test]
    fn clipboard_keys() {
        let mut c = thirty();
        let at = |c: &ClipUi| (c.top, c.sel, c.has_sel);
        assert_eq!(c.key(VK_DOWN), Some(Target::Block { bx: 1, by: 0 }));
        assert_eq!(at(&c), (0, 1, true));
        for _ in 0..10 {
            c.key(VK_DOWN);
        }
        assert_eq!(at(&c), (1, 11, true));
        c.key(VK_NEXT);
        assert_eq!(at(&c), (12, 12, true));
        c.key(VK_NEXT);
        assert_eq!(at(&c), (19, 19, true));
        for _ in 0..20 {
            c.key(VK_DOWN);
        }
        assert_eq!(at(&c), (19, 29, true));
        c.key(VK_PRIOR);
        assert_eq!(at(&c), (8, 8, true));
        c.key(VK_UP);
        assert_eq!(at(&c), (7, 7, true));
        c.key(VK_PRIOR);
        assert_eq!(at(&c), (0, 0, true));
        c.key(VK_UP);
        assert_eq!(at(&c), (0, 0, true));
        assert_eq!(c.key(0x41), None);
        // a short list: PgDn goes to its last entry
        c.lists[0][7][0].truncate(5);
        c.key(VK_NEXT);
        assert_eq!(at(&c), (0, 4, true));
        // a sub-tab click resets the view and the edit box
        c.typed.push('x');
        c.click(ClipBtn::Sub(0));
        assert_eq!((at(&c), c.typed.as_str()), ((0, 0, false), ""));
    }

    /// GU33 on the clipboard's own lists (People, Buildings, modes 2 / 3: one list code): a 30-entry list on pages of
    /// the 10 rows on the book's page. Page down ends at 20 (entries 21..30, the last in the 10th row), the count
    /// reads 1-10 / 11-20 / 21-30 "of 30", the keys and the typed search keep the chosen entry on the 10 shown rows,
    /// the wheel moves one row a notch inside the list. With the switch off the same list pages by 11 (the
    /// original's 0, 11, 19, the last entry then in the hidden 11th row) and has no count.
    #[test]
    fn gu33_clipboard_pages_by_the_rows_on_the_page() {
        let at = |c: &ClipUi| (c.top, c.sel, c.has_sel);
        // the original: pages of 11, after the last page down the last entry is in row 10 (the hidden one)
        let mut o = thirty();
        o.page_test = Some((false, ROWS));
        assert!(!o.gu33());
        o.click(ClipBtn::Down);
        o.click(ClipBtn::Down);
        assert_eq!((o.top, 29 - o.top), (19, ROWS - 1));
        // GU33: ten rows a page
        let shown = ROWS - 1;
        let mut c = thirty();
        c.page_test = Some((true, shown));
        assert_eq!((c.rows(), c.shown_range(), c.page_states()), (shown, Some((1, 10, 30)), (2, 0)));
        c.click(ClipBtn::Down);
        assert_eq!((c.top, c.shown_range()), (10, Some((11, 20, 30))));
        c.click(ClipBtn::Down);
        assert_eq!((c.top, c.shown_range(), c.page_states()), (20, Some((21, 30, 30)), (0, 2)));
        assert!(29 - c.top < shown, "the last entry is on a shown row");
        c.click(ClipBtn::Up);
        c.click(ClipBtn::Up);
        assert_eq!(c.top, 0);
        // the wheel: negative = towards the player (down the list), kept inside the list
        assert!(c.scroll(-1));
        assert_eq!(c.top, 1);
        c.scroll(-50);
        assert_eq!(c.top, 20);
        assert!(!c.scroll(-1));
        c.scroll(3);
        assert_eq!(c.top, 17);
        c.scroll(50);
        assert!(c.top == 0 && !c.scroll(1));
        // the selection stays while the list scrolls
        assert!(c.click(ClipBtn::Row(2)).is_some());
        c.scroll(-4);
        assert_eq!((c.top, c.selected()), (4, Some(2)));
        c.scroll(4);
        // the keys: Down past the page scrolls by one, PgDn / PgUp by 10, the chosen entry always shown
        c.click(ClipBtn::Sub(0));
        for _ in 0..40 {
            c.key(VK_DOWN);
            assert!(c.sel >= c.top && c.sel < c.top + shown, "sel {} top {}", c.sel, c.top);
        }
        assert_eq!(at(&c), (20, 29, true));
        c.click(ClipBtn::Sub(0));
        c.key(VK_NEXT);
        assert_eq!(at(&c), (10, 10, true));
        c.key(VK_NEXT);
        c.key(VK_NEXT);
        assert_eq!(at(&c), (20, 20, true));
        c.key(VK_PRIOR);
        assert_eq!(at(&c), (10, 10, true));
        // typing the last name: top = count - 10, the entry in the 10th row
        c.click(ClipBtn::Sub(0));
        for ch in "029".chars() {
            c.type_char(ch, 24);
        }
        assert_eq!(at(&c), (20, 29, true));
        // a list that fits one page: no count, no scroll
        c.lists[0][7][0].truncate(shown);
        c.click(ClipBtn::Sub(0));
        assert_eq!((c.shown_range(), c.scroll(-1), c.page_states()), (None, false, (2, 2)));
    }

    /// 0x5076E0 / 0x507830: binary search with `strncmp` over the typed length, then back over equal prefixes,
    /// never to index 0; 0x50B720: trailing spaces cut, empty = no selection, top clamped to count − 11.
    #[test]
    fn clipboard_typed_search() {
        let keys: Vec<&[u8]> = vec![b"Abel Ann", b"Baker Bob", b"Baker Carl", b"Baker Dan", b"Cole Eve", b"Dunn Fay"];
        assert_eq!(find_typed(&keys, b"Baker"), Some(1));
        assert_eq!(find_typed(&keys, b"Baker D"), Some(3));
        assert_eq!(find_typed(&keys, b"Cole"), Some(4));
        assert_eq!(find_typed(&keys, b"baker"), None);
        assert_eq!(find_typed(&keys, b"Zed"), None);
        // index 0 is never reached by the walk back
        let keys0: Vec<&[u8]> = vec![b"Baker A", b"Baker B", b"Baker C"];
        assert_eq!(find_typed(&keys0, b"Baker"), Some(1));
        assert_eq!(find_typed(&keys0, b"Baker A"), Some(0));
        // GU18 fixed: the walk back reaches index 0
        assert_eq!(find_typed_fixed(&keys0, b"Baker"), Some(0));
        assert_eq!(find_typed_fixed(&keys, b"Baker D"), Some(3));
        let mut c = thirty();
        for ch in "025 ".chars() {
            c.type_char(ch, 24);
        }
        assert_eq!((c.top, c.sel, c.has_sel), (19, 25, true));
        c.type_char('9', 24);
        assert!(!c.has_sel, "\"025 9\" matches nothing");
        for _ in 0..5 {
            c.type_char('\u{8}', 24);
        }
        assert_eq!((c.typed.as_str(), c.has_sel), ("", false));
        c.type_char('0', 24);
        c.type_char('0', 24);
        assert_eq!((c.top, c.sel, c.has_sel), (1, 1, true), "\"00\" walks back to 1, not to 0");
        for ch in "0123456789012345678901234".chars() {
            c.type_char(ch, 24);
        }
        assert_eq!(c.typed.chars().count(), 24);
        // Return takes the focus away (0x5FAAF0); typing then does nothing until the box is clicked
        c.type_char('\u{d}', 24);
        assert!(!c.focus);
        let before = c.typed.clone();
        c.type_char('\u{8}', 24);
        assert_eq!(c.typed, before);
        c.click(ClipBtn::Edit);
        assert!(c.focus);
        c.type_char('\u{8}', 24);
        assert_eq!(c.typed.chars().count(), 23);
    }

    /// 0x5ED8F0: the clipboard button opens People, else Buildings, else mode 2, else mode 3; the picker keeps its
    /// mode; mode 2 / 3 tab and sub-tab states come from their lists only.
    #[test]
    fn clipboard_openers() {
        let it = |i: usize| Item::plain(Target::Block { bx: i as u8, by: 0 }, format!("{i:03}"));
        let mut c = ClipUi::default();
        let mut l = empty_lists();
        l[3][2][4] = vec![it(1), it(2)];
        c.open_lists(l.clone(), None, 0);
        assert!(c.open);
        assert_eq!((c.mode, c.tab, c.sub), (3, 2, 4));
        assert_eq!(c.tab_states(), [2, 2, 1, 2, 2, 2, 2]);
        assert_eq!(c.sub_states(), [2, 2, 2, 2, 1, 2, 2]);
        assert_eq!(c.mode_states(), [2, 2]);
        l[2][1][0] = vec![it(3)];
        c.open_lists(l.clone(), None, 0);
        assert_eq!((c.mode, c.tab, c.sub), (2, 1, 0));
        assert_eq!(c.tab_states(), [2, 1]);
        // the People / Buildings buttons do nothing in modes 2 / 3
        c.click(ClipBtn::Mode(0));
        assert_eq!(c.mode, 2);
        l[1][3][2] = vec![it(4)];
        c.open_lists(l.clone(), None, 0);
        assert_eq!((c.mode, c.tab, c.sub), (1, 3, 2));
        c.open_lists(empty_lists(), None, 0);
        assert!(!c.open);
        // the job card's picker: People empty -> Buildings
        c.open_lists(l.clone(), Some(0x1A), 0);
        assert_eq!(c.mode, 1);
        c.open_lists(l, None, 3);
        assert_eq!((c.mode, c.tab), (3, 2));
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::organiser::orders::OrdBtn;
    use crate::organiser::reports::RepBtn;

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    #[test]
    fn unattached_notice_tracks_the_displayed_list() {
        let mut clip = ClipUi::default();
        assert_eq!(clip.unattached_notice(), Some("No known hoods"));
        clip.lists[0].push(vec![vec![Item::plain(Target::Person(ObjId(1)), "Test".into())]]);
        assert_eq!(clip.unattached_notice(), None);
        clip.mode = 1;
        assert_eq!(clip.unattached_notice(), Some("No buildings listed"));
    }

    #[test]
    fn gangs_clipboard_pages_and_finds_the_selected_card() {
        let Some(g) = formats::test_game_dir() else { return };
        if !g.has_executable() {
            return;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let (Ok(art), Some(mut s)) = (Art::load(&g), crate::testdata::session(&g, "Week 11.011")) else { return };
        let mut o = Organiser::new();
        o.page = crate::organiser::Page::Gangs;
        o.gang_tab = Some(crate::plan::gang_colour(&s.world, s.player()) as u8);
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Clip(ClipBtn::Close)).is_none());
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Down)).expect("live page arrow");
        o.click(&mut s, x, y);
        assert!(o.clip.top > 0);
        o.draw(&mut f, &art, &s);
        // The boss has a clipboard entry but no hood card.
        let cards = o.gangs_ids(&s);
        let (i, person) = o.clip.list().iter().enumerate().skip(o.clip.top).find_map(|(i, row)| {
            match row.target {
                Target::Person(id) if cards.contains(&id) => Some((i, id)),
                _ => None,
            }
        }).expect("a hood from the selected gang");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(i))).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.clip.selected(), Some(i));
        assert_eq!(o.sel, Some(person));
        assert_eq!(o.gangs_shown(&s).first(), Some(&person));
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Mode(1))).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.clip.mode, o.clip.tab, o.clip.top), (1, 7, 0));
    }

    /// GU33 on the drawn clipboard (needs the install's executable and its `Week 11.011`: `OPENGOC_GAME_EXE` /
    /// `OPENGOC_GAME_DIR`): the People > Citizens and the Buildings lists, with the switch on and off. On: the 10 rows
    /// wholly on the book's page are drawn and take clicks (the 11th row's place none), page down steps 10, the
    /// wheel over the clipboard scrolls one row a notch (not elsewhere), and the count is drawn between the page-down
    /// arrow and the People / Buildings buttons, inside the clipboard (the only pixels that differ from the same
    /// frame without it). Off: 11 rows a page, the wheel not taken.
    #[test]
    fn gu33_clipboard_lists_drawn() {
        let Some(g) = formats::test_game_dir() else { return };
        if !g.has_executable() {
            return;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let (Ok(art), Some(mut s)) = (Art::load(&g), crate::testdata::session(&g, "Week 11.011")) else { return };
        let Some(r) = recs() else { return };
        let shown = rows_on_page(&r.rows);
        assert!(shown < ROWS, "the 11th row record ends below the page");
        let rows_drawn = |o: &Organiser| {
            let mut v: Vec<usize> = o.buttons.iter().filter_map(|b| if let Btn::Clip(ClipBtn::Row(i)) = b.4 { Some(i) } else { None }).collect();
            v.sort();
            v
        };
        for (mode, tab) in [(0u8, 7u8), (1, 0)] {
            for fix in [true, false] {
                let rows = page_rows_with(fix);
                assert_eq!(rows, if fix { shown } else { ROWS });
                let mut o = Organiser::new();
                let mut f = Frame::new(800, 600);
                o.draw(&mut f, &art, &s);
                let (x, y) = find(&o, Btn::Clip(ClipBtn::Open)).expect("clipboard button");
                o.click(&mut s, x, y);
                o.clip.page_test = Some((fix, rows));
                o.clip.click(ClipBtn::Mode(mode));
                o.clip.click(ClipBtn::Tab(tab));
                let n = o.clip.list().len();
                assert!(n > 2 * ROWS, "mode {mode} tab {tab}: {n} entries");
                o.draw(&mut f, &art, &s);
                assert_eq!(rows_drawn(&o), (0..rows).collect::<Vec<_>>(), "mode {mode} fix {fix}");
                let (x, y) = find(&o, Btn::Clip(ClipBtn::Down)).expect("page down");
                o.click(&mut s, x, y);
                assert_eq!(o.clip.top, rows);
                o.draw(&mut f, &art, &s);
                assert_eq!(rows_drawn(&o), (rows..2 * rows).collect::<Vec<_>>());
                // the wheel over a row: one row a notch with the switch, nothing without; off the clipboard: nothing
                let (rx, ry) = find(&o, Btn::Clip(ClipBtn::Row(rows))).unwrap();
                assert_eq!(o.list_wheel(rx, ry, -2), fix);
                assert_eq!(o.clip.top, if fix { rows + 2 } else { rows });
                assert!(!o.list_wheel(700, 100, -1));
                if !fix {
                    continue;
                }
                // the count: the only pixels the switch's count adds lie under the down arrow, above the People /
                // Buildings buttons and inside the clipboard's art
                o.clip.top = rows;
                o.draw(&mut f, &art, &s);
                let with = f.px.clone();
                o.clip.page_test = Some((false, rows));
                o.draw(&mut f, &art, &s);
                let diff: Vec<(i32, i32)> = (0..600).flat_map(|y| (0..800).map(move |x| (x, y))).filter(|&(x, y)| with[(y * 800 + x) as usize] != f.px[(y * 800 + x) as usize]).collect();
                assert!(!diff.is_empty(), "the count is drawn");
                let down = o.buttons.iter().find(|b| b.4 == Btn::Clip(ClipBtn::Down)).map(|b| (b.0, b.1, b.2, b.3)).unwrap();
                let bg = o.buttons.iter().find(|b| b.4 == Btn::Clip(ClipBtn::Bg)).map(|b| (b.0, b.1, b.2, b.3)).unwrap();
                let kinds_top = o.buttons.iter().filter(|b| matches!(b.4, Btn::Clip(ClipBtn::Mode(_)))).map(|b| b.1).min().unwrap();
                let last_row_right = r.rows[0].r800.x + r.rows[0].r800.w + o.ox;
                for &(x, y) in &diff {
                    assert!(y > down.1 + down.3 - 10 && y < kinds_top, "count pixel at {x},{y}: below the arrow, above the buttons");
                    assert!(x > last_row_right && x <= down.0 + down.2 + 2 && x >= bg.0, "count pixel at {x},{y}: right of the rows, on the clipboard");
                }
            }
        }
    }

    /// Headless: the clipboard button opens the People directory in the original layout (art at (48, 272)), the
    /// tabs / pages work, Buildings lists names; then as the job card's picker: Kill's target row opens the People
    /// lists of rival gang members, a row click puts the person on the card (Confirm enabled); Buy premises' row
    /// opens the Buildings lists and a row sets the building and its price ("Cost $%i").
    /// Writes `clipboard_*.png` to the temp dir.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn clipboard_render() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::organiser::jobcard::recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, s: &Session, f: &mut Frame, name: &str| {
            o.draw(f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("clipboard_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, &mut f, "closed");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Open)).expect("clipboard button +0x81A");
        o.click(&mut s, x, y);
        assert!(o.clip.open);
        draw(&mut o, &s, &mut f, "people");
        let (bx, by, bw, bh, _) = o.buttons.iter().find(|b| b.4 == Btn::Clip(ClipBtn::Bg)).copied().unwrap();
        assert_eq!((bx, by), (o.ox + 48, o.oy + 272));
        assert!(bw > 250 && bh > 250, "{bw}x{bh}");
        assert_eq!(o.clip.mode, 0);
        // Gang Members tab, the first gang's members.
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Tab(3))).expect("Gang Members tab");
        o.click(&mut s, x, y);
        assert_eq!(o.clip.tab, 3);
        assert!(!o.clip.list().is_empty());
        assert!(o.clip.list()[0].text.contains(", "), "{:?}", o.clip.list()[0].text);
        draw(&mut o, &s, &mut f, "gang");
        // Citizens: many rows, page down.
        if let Some((x, y)) = find(&o, Btn::Clip(ClipBtn::Tab(7))) {
            o.click(&mut s, x, y);
            draw(&mut o, &s, &mut f, "tab7_a");
            if o.clip.list().len() > ROWS {
                let (x, y) = find(&o, Btn::Clip(ClipBtn::Down)).unwrap();
                o.click(&mut s, x, y);
                assert_eq!(o.clip.top, ROWS);
                assert!(find(&o, Btn::Clip(ClipBtn::Up)).is_none());
                draw(&mut o, &s, &mut f, "tab7_b");
                assert!(find(&o, Btn::Clip(ClipBtn::Up)).is_some());
            }
        }
        // building lists
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Mode(1))).expect(formats::tables::ui_text::tip(158));
        o.click(&mut s, x, y);
        assert_eq!(o.clip.mode, 1);
        assert!(!o.clip.list().is_empty());
        draw(&mut o, &s, &mut f, "tab8");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Close)).unwrap();
        o.click(&mut s, x, y);
        assert!(!o.clip.open);

        // The job card's picker: Orders -> Violent Crimes -> Kill, then the target row (run 77 h: a Fan zone; the
        // original reopens the clipboard by its button 0xE6 only)
        o.fan = true;
        let rep = |o: &Organiser, b: RepBtn| find(o, Btn::Rep(b));
        draw(&mut o, &s, &mut f, "x");
        let (x, y) = rep(&o, RepBtn::Orders).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "x");
        let (x, y) = rep(&o, RepBtn::Cat(3)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "x");
        let (x, y) = rep(&o, RepBtn::Verb(4)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "x");
        // 0x5B1D70 narrowed the lists to the card's picker (People, the Kill list 0x14) without opening the clipboard
        // (run 78 i, emulator); its button 0x5ED8F0 opens it on them; the target row opens it again
        assert!(!o.clip.open);
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Open)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "kill");
        assert!(o.clip.open && o.clip.filter == Some(0x1A) && o.clip.mode == 0);
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Pick)).unwrap();
        o.click(&mut s, x, y);
        assert!(o.clip.open && o.clip.filter == Some(0x1A));
        assert_eq!(o.clip.mode, 0);
        let kill = o.targets.clone().unwrap().lists[0x14].clone();
        assert!(o.clip.list().iter().all(|it| matches!(it.target, Target::Person(p) if kill.contains(&p))));
        draw(&mut o, &s, &mut f, "kill_pick");
        // The job card stays on top: its Cancel is still a button.
        assert!(find(&o, Btn::Ord(OrdBtn::Open(false))).is_some());
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(0))).unwrap();
        o.click(&mut s, x, y);
        // 0x5B85F0: the row's person is the card's person
        let Some(p) = o.ord.sel.as_ref().and_then(|c| c.person) else { panic!("no person picked") };
        assert!(kill.contains(&p));
        draw(&mut o, &s, &mut f, "kill_picked");
        assert!(find(&o, Btn::Ord(OrdBtn::Give)).is_some(), "Confirm enabled after the pick");
        assert_eq!(o.clip.selected(), Some(0));
    }

    /// Week 25.011: the mode 2 / 3 lists are builder lists 30 / 31 and 32..59 in order; Police on Payroll rows carry
    /// mark #253 and gang leaders their gang colour; the clipboard in modes 2 / 3 hides People / Buildings; hover,
    /// typed search and the keys on Citizens. Writes `clipboard_mode2.png`, `clipboard_mode3.png`,
    /// `clipboard_search.png` to the temp dir.
    #[test]
    fn clipboard_modes_render() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let l = build(&s, &build_raw(&s), None);
        let (w, me) = (&s.world, s.player());
        let mut raw = build_lists(w, me);
        sort_lists(w, me, &mut raw);
        for (m, tabs) in [(2usize, &MODE2_LISTS[..]), (3, &MODE3_LISTS[..])] {
            for (t, subs) in tabs.iter().enumerate() {
                for (k, &li) in subs.iter().enumerate() {
                    assert_eq!(l[m][t][k].iter().map(|i| i.target).collect::<Vec<_>>(), raw[li], "mode {m} tab {t} sub {k}");
                }
            }
        }
        assert!(!l[2][0][0].is_empty(), "the player's lieutenants (list 30)");
        // All Police: a row is marked exactly when the officer is in the bribed-police list (mode 3, list 38)
        let bribed: Vec<Target> = l[3][1][0].iter().map(|i| i.target).collect();
        assert!(!bribed.is_empty());
        assert!(l[0][1][0].iter().all(|i| i.mark == bribed.contains(&i.target)));
        assert!(l[0][7][0].iter().all(|i| !i.mark && i.colour == 0), "citizens: no marks, no colours");
        assert!(l[0][3][0].iter().all(|i| i.colour != 0), "gang leaders in their gang colour");
        let glyphs = l.iter().flatten().flatten().flatten().filter(|i| i.text.starts_with(MARKER)).count();
        println!("rows with glyph 0x8D: {glyphs}");
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, s: &Session, f: &mut Frame, name: &str| {
            o.draw(f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("clipboard_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, &mut f, "x");
        for (m, name) in [(2u8, "mode2"), (3, "mode3")] {
            o.clip.open_lists(l.clone(), None, m);
            assert!(o.clip.open && o.clip.mode == m);
            draw(&mut o, &s, &mut f, name);
            assert!(find(&o, Btn::Clip(ClipBtn::Mode(0))).is_none() && find(&o, Btn::Clip(ClipBtn::Mode(1))).is_none());
            let tabs = o.buttons.iter().filter(|b| matches!(b.4, Btn::Clip(ClipBtn::Tab(_)))).count();
            assert_eq!(tabs, o.clip.tab_states().iter().filter(|&&st| st != 2).count());
            assert!(find(&o, Btn::Clip(ClipBtn::Row(0))).is_some());
        }
        // mode 3: the first tab with entries, its sub-tabs drawn
        assert!(o.buttons.iter().any(|b| matches!(b.4, Btn::Clip(ClipBtn::Sub(_)))));
        // People, Citizens: hover, typed search, keys
        o.clip.open_lists(l.clone(), None, 0);
        o.clip.click(ClipBtn::Tab(7));
        draw(&mut o, &s, &mut f, "x");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(2))).unwrap();
        o.clip_hover(x, y);
        assert_eq!(o.clip.hover, Some(2));
        let want = o.clip.list()[300].key.clone();
        let typed: String = want.iter().take(5).map(|&b| b as char).collect();
        for c in typed.chars() {
            assert!(o.clip_char(c));
        }
        let i = o.clip.selected().expect("typed name found");
        assert!(o.clip.list()[i].key.starts_with(&want[..5]) && i <= 300);
        assert!(i == 1 || !o.clip.list()[i - 1].key.starts_with(&want[..5]));
        assert!(o.clip.top <= i && i < o.clip.top + ROWS);
        draw(&mut o, &s, &mut f, "search");
        assert!(o.clip_key(&mut s, VK_DOWN));
        assert_eq!(o.clip.selected(), Some(i + 1));
        assert!(!o.clip_key(&mut s, 0x41));
    }

    /// The accountant page's openers (0x5E84B0): Bribes opens mode 3, Close closes the tab again; Police on Payroll
    /// opens People with only Police / Police on Payroll and both mode buttons off; Orders shows the Audit group.
    /// Writes `clipboard_acc_bribes.png` / `clipboard_acc_payroll.png` to the temp dir.
    #[test]
    fn clipboard_accountant_openers() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || acc_recs().is_none() {
            return;
        }
        let r = acc_recs().unwrap();
        assert_eq!((r.tabs.rec.r800.count, r.audit.rec.r800.count), (5, 1));
        let mut o = Organiser::new();
        o.page = super::super::Page::Accountant;
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, s: &Session, f: &mut Frame, name: &str| {
            o.draw(f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("clipboard_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, &mut f, "x");
        assert!(find(&o, Btn::Clip(ClipBtn::Open)).is_some(), "the clipboard button on the accountant page");
        let st = o.acc_tab_states(&s);
        assert_eq!(st[0], 0);
        let (x, y) = find(&o, Btn::Clip(ClipBtn::AccTab(1))).expect("Bribes enabled (mode 3 lists 32 / 33 / 38)");
        o.click(&mut s, x, y);
        assert!(o.clip.open && o.clip.mode == 3 && o.rep.tab == Some(1));
        draw(&mut o, &s, &mut f, "acc_bribes");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Close)).unwrap();
        o.click(&mut s, x, y);
        assert!(!o.clip.open && o.rep.tab.is_none());
        draw(&mut o, &s, &mut f, "x");
        if st[2] != 2 {
            let (x, y) = find(&o, Btn::Clip(ClipBtn::AccTab(2))).unwrap();
            o.click(&mut s, x, y);
            assert!(o.clip.open && o.clip.mode == 0 && (o.clip.tab, o.clip.sub) == (1, 1));
            assert_eq!(o.clip.mode_states(), [2, 2]);
            assert_eq!(o.clip.tab_states().iter().filter(|&&t| t != 2).count(), 1);
            draw(&mut o, &s, &mut f, "acc_payroll");
            assert!(find(&o, Btn::Clip(ClipBtn::Mode(1))).is_none());
            // the tab again closes the tab (the clipboard stays, as 0x5E84B0 only resets `+0x14CC`)
            let (x, y) = find(&o, Btn::Clip(ClipBtn::AccTab(2))).unwrap();
            o.click(&mut s, x, y);
            assert!(o.rep.tab.is_none());
        }
        let (x, y) = find(&o, Btn::Clip(ClipBtn::AccOrders)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "x");
        assert!(find(&o, Btn::Clip(ClipBtn::AccTab(0))).is_none());
    }
}

#[cfg(test)]
mod list_tests {
    use super::*;

    fn session() -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::names::init(&g);
        crate::testdata::session(&g, "Week 25.011")
    }

    /// The lists in the format of tools/ghidra_scripts/EmuClip.java ("list k n", "p k id type", "b k x y kind").
    fn dump(w: &World, l: &[Vec<Target>]) -> Vec<String> {
        let mut out = Vec::new();
        for (k, v) in l.iter().enumerate() {
            out.push(format!("list {k} {}", v.len()));
            for t in v {
                match *t {
                    Target::Person(id) => {
                        let o = w.obj(id);
                        out.push(format!("p {k} {} {:x}", o.data.actor().map_or(0, |a| a.game_id), o.class.type_id().unwrap_or(0)));
                    }
                    Target::Building { x, y, kind } => out.push(format!("b {k} {x} {y} {kind}")),
                    Target::Block { .. } => {}
                }
            }
        }
        out
    }

    /// FNV-1a 64 of the dump's entry lines ("p ..." / "b ...", each + newline) of the lists `ks`, in list order.
    fn entry_hash(lines: &[String], ks: impl Fn(usize) -> bool) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for line in lines {
            let k: usize = line.split(' ').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
            if line.starts_with("list") || !ks(k) {
                continue;
            }
            for b in line.bytes().chain([b'\n']) {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
        h
    }

    /// The original's list counts on Week 25.011 (0x4FE990 + 0x503AF0 run in the emulator on a fresh builder,
    /// tools/ghidra_scripts/EmuClip.java, run 26 piece J).
    const EMU_COUNTS: [usize; N_LISTS] = [
        1, 1, 1, 11, 0, 12, 0, 400, 18, 20, 101, 2, 0, 39, 51, 301, 0, 9, 4, 4, 0, 0, 36, 2020, 0, 0, 0, 2003, 0, 0, 6, 71, 1, 1, 0,
        0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1677, 9, 27, 783, 0, 0, 540, 0, 0, 202, 0, 0,
        4329, 8, 0, 2400, 0, 8, 147, 0, 0, 0, 0, 147, 27, 0, 0, 0, 0, 5, 19, 0, 0, 19, 0, 0, 9, 0, 0, 2, 0, 2, 36, 747, 126, 90,
        56, 2344, 0, 19, 2, 1, 0, 52, 0,
    ];

    /// FNV-1a 64 of the entry lines of ALL 115 lists of the emulator dump (EmuClip.java, full run of run 28 piece E,
    /// including the "Bribed" lists 32..59 and the gang tile lists 111..114): pins every entry and the qsort order.
    const EMU_HASH: u64 = 0x9797_b8cb_6481_2eae;

    /// The second run of EmuClip.java (run 28 piece E): the people builder with the person virtual `+0x3C`
    /// answering 1 for every id `+0x40` that is a multiple of 3: counts of lists 32..59 and the hash of their entries.
    const EMU_HOOK_COUNTS: [usize; 28] = [
        0, 0, 4, 0, 4, 0, 129, 8, 7, 0, 0, 11, 18, 111, 0, 4, 1, 1, 0, 0, 12, 670, 0, 0, 0, 667, 0, 0,
    ];
    const EMU_HOOK_HASH: u64 = 0x3c46_e120_79f2_ebce;

    /// The builders against the emulator dump of the original on Week 25.011: every list has the same entries in
    /// the same order (`CLIP_DUMP=1` prints the Rust dump).
    #[test]
    fn clip_lists_week25() {
        let Some(s) = session() else { return };
        let mut l = build_lists(&s.world, s.player());
        sort_lists(&s.world, s.player(), &mut l);
        let lines = dump(&s.world, &l);
        if std::env::var("CLIP_DUMP").is_ok() {
            println!("{}", lines.join("\n"));
        }
        for (k, v) in l.iter().enumerate() {
            assert_eq!(v.len(), EMU_COUNTS[k], "list {k}");
        }
        assert_eq!(entry_hash(&lines, |_| true), EMU_HASH);
    }

    /// The mode-3 "Bribed …" lists with every third person bribed (the emulator's hooked virtual `+0x3C`): the
    /// known / alive conditions of each pass and the lists' entries and order.
    #[test]
    fn clip_bribed_lists_hooked() {
        let Some(s) = session() else { return };
        let mut c = Ctx::new(&s.world, s.player());
        c.bribed_hook = Some(|id| id % 3 == 0);
        let mut l = build_lists_with(c);
        sort_lists(&s.world, s.player(), &mut l);
        let lines = dump(&s.world, &l);
        if std::env::var("CLIP_DUMP").is_ok() {
            println!("{}", lines.join("\n"));
        }
        let counts: Vec<usize> = (32..60).map(|k| l[k].len()).collect();
        assert_eq!(counts, EMU_HOOK_COUNTS);
        assert_eq!(entry_hash(&lines, |k| (32..60).contains(&k)), EMU_HOOK_HASH);
    }

    /// The UI lists of the decoded builder: People tabs / sub-tabs and Buildings sub-tabs in the original's order.
    #[test]
    fn clip_ui_lists_week25() {
        let Some(s) = session() else { return };
        let [people, blds, _, _] = build(&s, &build_raw(&s), None);
        let n = |l: &Lists, t: usize, k: usize| l[t][k].len();
        // Police Chief, FBI Head, police on payroll, gang leaders, reporters, Won't Pay (none), citizens.
        assert_eq!((n(&people, 0, 1), n(&people, 0, 2), n(&people, 1, 1), n(&people, 3, 0), n(&people, 5, 0)), (1, 1, 18, 2, 36));
        assert_eq!((n(&people, 6, 0), n(&people, 6, 1), n(&people, 7, 0)), (2020, 0, 2003));
        // Commercial: All, the territories (display slots 0..3), Neutral, Owned, Protected.
        assert_eq!((0..8).map(|k| n(&blds, 0, k)).collect::<Vec<_>>(), vec![1677, 9, 27, 783, 0, 0, 36, 747]);
        assert!(people[0][3].windows(2).all(|p| p[0].text <= p[1].text || p[0].text.starts_with(&p[1].text[..1])));
        assert_eq!(filter_bit(1, 0, 6), (9, 2));
        assert_eq!(filter_bit(1, 2, 5), (11, 0x80));
        assert_eq!(filter_bit(0, 3, 4), (4, 0x10));
    }

    /// Run 78 g (BUGS.md GU25, 0x50F510): the clipboard's lists are the visit's (built at the organiser's first draw,
    /// `Clip_build` from 0x5FD8A0); a team action only takes people out (Sack: 0x67CBF0 / 0x67C390 -> 0x50F510), Kill
    /// Hood of a squad hood (0x67CED0) not even that, and nothing it adds shows. With People on the player's colour
    /// sub-tab the shown list is shown again (top / selection reset); on mode 2's Your Lieutenants (list 30) the old
    /// copy stays until another list is chosen. `--fix-bug GU25`: every open builds the lists again.
    #[test]
    fn clipboard_visit_lists_gu25() {
        let Ok(gd) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !gd.has_executable() {
            return;
        }
        org_art::init(&gd);
        crate::portrait::init(&gd);
        crate::names::init(&gd);
        let (Ok(art), Ok(mut s)) = (Art::load(&gd), Session::load(&gd, "Week 25.011")) else { return };
        if recs().is_none() {
            return;
        }
        use super::super::{player_gang, squad_rows, Act, Page};
        let legacy = !crate::fixes::global().has("GU25");
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert_eq!(o.clip.visit.is_some(), legacy, "the visit's lists at the first draw");
        let me = s.player();
        let g = player_gang(&s);
        let sub = 2 + crate::plan::gang_colour(&s.world, me);
        let col = |o: &Organiser| -> Vec<Target> { o.clip.lists[0][3][sub].iter().map(|it| it.target).collect() };
        let lts: Vec<ObjId> = ["t1f_a", "t1f_b"].iter().flat_map(|l| s.world.obj(g).child_list(l).iter().copied()).collect();
        assert!(lts.len() >= 2, "Week 25.011: the player has lieutenants");
        o.clip.open(&s, None, 0);
        assert!(o.clip.open);
        let first = col(&o);
        // two squad hoods of the first lieutenant in the colour list
        let squad: Vec<ObjId> = squad_rows(&s.world, lts[0]).into_iter().filter(|&h| first.contains(&Target::Person(h))).collect();
        assert!(squad.len() >= 2, "squad hoods in the player's colour list");
        let (h, h2) = (squad[0], squad[1]);
        o.lt = Some(lts[0]);
        // the colour sub-tab shown, a row selected, then Sack: shown again without him, top / selection back to 0
        o.clip.click(ClipBtn::Tab(3));
        o.clip.click(ClipBtn::Sub(sub as u8));
        o.clip.click(ClipBtn::Row(1));
        assert_eq!(o.clip.selected(), Some(1));
        o.sel = Some(h);
        o.act(&mut s, Act::Sack);
        assert!(!squad_rows(&s.world, lts[0]).contains(&h), "{}", o.msg);
        assert!(o.clip.open && o.clip.selected().is_none() && o.clip.top == 0);
        assert!(!o.clip.list().iter().any(|it| it.target == Target::Person(h)), "out of the shown list");
        // Kill Hood of a squad hood: no 0x50F510, he stays listed
        o.sel = Some(h2);
        o.act(&mut s, Act::Kill);
        assert!(!squad_rows(&s.world, lts[0]).contains(&h2), "{}", o.msg);
        assert!(o.clip.list().iter().any(|it| it.target == Target::Person(h2)), "Kill Hood leaves him in the shown list");
        // a hood joins a squad during the visit (as a hire would): reopened, the lists are the visit's in Legacy
        let joined = s.world.lists.mixed_a.iter().copied().find(|&x| s.world.obj(x).class == sim::world::Class::Hood);
        if let Some(j) = joined {
            s.world.lists.mixed_a.retain(|&x| x != j);
            sim::actions::attach(&mut s.world, j, lts[0], "hoods_a");
        }
        o.clip.open = false;
        o.clip.open(&s, None, 0);
        let again = col(&o);
        if legacy {
            let expect: Vec<Target> = first.iter().copied().filter(|t| *t != Target::Person(h)).collect();
            assert_eq!(again, expect, "the visit's list without the sacked hood, the killed one still in it");
        } else {
            let raw = build_raw(&s);
            let fresh: Vec<Target> = build(&s, &raw, None)[0][3][sub].iter().map(|it| it.target).collect();
            assert_eq!(again, fresh, "rebuilt at the open");
            assert!(!again.contains(&Target::Person(h2)), "the killed hood is out with the fix");
        }
        // mode 2 (Your Lieutenants, list 30): a sacked lieutenant stays in the shown copy until another list is shown
        o.clip.open = false;
        o.clip.open(&s, None, 2);
        assert_eq!((o.clip.open, o.clip.mode, o.clip.tab), (true, 2, 0));
        let lt2 = *lts.last().unwrap();
        assert!(o.clip.list().iter().any(|it| it.target == Target::Person(lt2)), "the player's lieutenants in list 30");
        o.sel = Some(lt2);
        o.lt = Some(lt2);
        o.act(&mut s, Act::Sack);
        assert!(!["t1f_a", "t1f_b"].iter().any(|l| s.world.obj(g).child_list(l).contains(&lt2)), "{}", o.msg);
        assert!(o.clip.list().iter().any(|it| it.target == Target::Person(lt2)), "the old copy stays shown");
        o.clip.click(ClipBtn::Tab(1));
        o.clip.click(ClipBtn::Tab(0));
        assert!(!o.clip.list().iter().any(|it| it.target == Target::Person(lt2)), "chosen again: without him");
    }
}
