// SPDX-License-Identifier: GPL-3.0-or-later
//! The Lawyer page (left page 8) beyond the staff card (run 30 piece H; docs/systems/ui.md "Lawyer page").
//!
//! - **Records**: left page member `+0x13F0` = 0x7ACEE8, right page member `+0x13F4` = 0x7AD460.
//! - **Entry** (`Organiser_set_pages` 0x414BA0 case 8 → 0x6011B0, data 0x600940 run by the page's openers):
//!   without a lawyer (gang `+0x48C`) the page opens on (8, 8) (0x414BA0 forces right page 8) with Most Wanted
//!   open (`+0x39C2`, tab 0) and Orders disabled; with a lawyer on (8, 2) with Reports on and no tab; an arrested
//!   lawyer (`+0x84` bit 7 → `+0x3915`, bit 19 → `+0x3916`) has Orders and Kill disabled.
//! - **Report tabs** (group `+0x150` (307, 51), zones 0x2CF..0x2D4, tooltips 479..484, states `+0x3917..+0x391C`
//!   of 0x600940, the open one `+0x14CC` pressed): Most Wanted (always enabled), and for a lawyer who is not
//!   arrested: Squealers when the builder lists 26 / 29 have entries (`+0x2960` / `+0x296C`), Crimes when one of
//!   the eleven crime kinds has entries (`+0x3A4C..` of 0x6C6740), Election Campaign while the election week (game
//!   `+0x2555`) is 1..6, Legal Proceedings while the legal list `+0x3ABC` has entries, Employed Police when list 8
//!   (the payroll) has entries.
//! - **Tab clicks** (0x5E8D70): the open tab again closes it (with a lawyer; 0x6C7A90), another tab closes the open
//!   one first, then: Most Wanted → right page 8 with the six most wanted (`+0x39C2`); Squealers → the clipboard
//!   with the filter `+0x3933` (0x6C9640 / 0x6C97D0, [`super::clipboard::ClipUi::open_squealers`]); Crimes → the
//!   crime card (`+0x39E4`) on the first crime kind with entries (`+0x3924`, card `+0x3A58` = 0) and the kind group
//!   `+0x13F4 + 0xEA` over the right page's map (0x471280); Election Campaign → right page 8 with the candidates
//!   (0x6C91A0, `+0x3A5C`); Legal Proceedings → `+0x39E4` + 0x6C7D50; Employed Police → the clipboard with the
//!   filter 0x20000 and right page 4. A clipboard that opens nothing closes the tab again (0x50ED00(0) on page 8
//!   with tab 1 / 4 / 5 → 0x6C7A90).
//! - **Close** 0x6C7A90: Most Wanted / Election → right page 2; Squealers / Employed Police → clipboard closed and
//!   the filter reset (0x50B660), Employed Police also the officer card `+0x38DF`; Crimes / Legal → the card.
//!   Zone 0x91 / 0x92 (right page 8's Close Page `+0xC8`) runs it with a lawyer (0x5E1xxx case 8).
//! - **Panels**: the crime card (rolodex records `+0x1AA` bg, Previous / Next `+0x1B0` / `+0x1BE` zones 0xDF /
//!   0xE0 on the release, rows `+0x1F6 + 0x14 i`): the job card text 0x6C8710 of the kind-0 report entry (Last
//!   Week's Orders) whose order kind is the chosen crime kind (0x43A580), row 5 "Risk: Poor / Fair / High" by the
//!   order copy's `+0xE` (< 4 / < 8 / else; 0x6C7CB0); election candidates (0x6C91A0: slot 1 / 2 on the left,
//!   `+0x25A` / `+0x2AE`, slots 3..6 on the right, `+0x2F4 + 0x46 k`): portrait, three sprites, the share
//!   (`0x62B6A0`: digits and a percent sign of record `+0x284`), the name 0x6C9560 ("Judge %s" for type 0x15,
//!   "Mayor %s" for 0x20, else "'%s' %s" in the gang colour); the officer card of Employed Police (0x475570 with
//!   `+0x38DF`, the accountant records `+0x13E8 + 0x22C..`, audit_card.rs).
//! - **Right page 8** (0x475DA0): background `+0`, Close Page `+0xC8` (zone 0x91), with Most Wanted the six
//!   boxes `+0xFE + 0x54 k` (portrait `+0xFA + 0x54 k`; first name, "`nick'", surname in the gang colour
//!   0x7AF9FC[display slot], 3 for a person without a gang slot < 4; 0x6C7390 from game `+0x1E4..+0x1F8`).
//!
//! - **Run 30 piece K**: Legal Proceedings (organiser/legal.rs: the list 0x6C6D00 / 0x6C70A0, the card 0x6C7D50 /
//!   0x6C8570 with its trial sub-panel; the tab enabled while the list has entries), the lawyer's job card of the
//!   order categories (organiser/law_card.rs, classes 0x19..0x1E with the Employ Police kinds `+0x3928`), the crime
//!   card's map marks (0x6C8710 by the order's card class: the order's tile and its building 0x411E80 / 0x5B0FA0,
//!   its area 0x6C8EA0, or its target's tile 0x6C90B0; mark layer 4, map message (9, 4) with `+0x2DF8`), the
//!   lawyer's pay editor (zone 0x6A: 0x4182C0 opens with the offer `+0x4138` = his wage paid `+0x7E`, `+0x390D` =
//!   1, the button pressed `+0x1456`; again 0x417300 → 0x6803C0 `Hood_set_wage`; leaving the page commits it too,
//!   0x414BA0 case 8; drawn after the pages, 0x4735E0's tail: right-page member `+0x13F4` panel `+6`, Increase
//!   `+0xC` / Decrease `+0x1A` (zones 0x9E / 0x9F, held: ±1 within 0..999, 0x5E9640), the offer 0x62B3B0 at
//!   `+0x28` / `+0x2C` / `+0x30`, the cash panel `+0x8A` and the gang's cash `+0x90` / `+0x94` / `+0x98`).

use super::{reports::Panel, reports::RepUi, Btn, Organiser, Page};
use crate::gfx::{Art, Frame};
use crate::org_art::{self, pe_slice};
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec, TextRec, Xy};
use crate::session::Session;
use formats::save::report::EntryData;
use sim::world::{ObjData, ObjId, World};
use std::sync::OnceLock;

/// Member `+0x13F0` (left page 8, 800 set).
pub const LAW: u32 = 0x7ACEE8;
/// Member `+0x13F4` (right page 8).
pub const LAW_R: u32 = 0x7AD460;

/// Right pages (`+0x118`).
pub const RIGHT_MAP: u8 = 2;
pub const RIGHT_CLIP: u8 = 4;
pub const RIGHT_LAW: u8 = 8;

/// The order kinds of the Crimes group (0x6C6740: `+0x39E6..`, tooltips 343..353 Bribe, Extort, Intimidate,
/// Kidnap, Raid, Ambush, Assault, Bomb, Kill, Smash Up, Torch).
pub const CRIME_KINDS: [u8; 11] = [0x11, 0x12, 0x13, 0x14, 0x15, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LawBtn {
    /// Reports (zone 0x76) / Orders (0x77).
    Reports,
    Orders,
    /// Report tab 0..5 (zones 0x2CF..0x2D4).
    Tab(u8),
    /// Order category 0..3 (zones 0x2D9..0x2DC): the lawyer job card (not ported).
    Cat(u8),
    /// Crime kind 0..10 (zones 0x2E7..0x2F1).
    Crime(u8),
    /// The crime card's Previous / Next Job Card (zones 0xDF / 0xE0, on the release).
    Prev,
    Next,
    /// Right page 8's Close Page (zone 0x91): closes the open tab (0x6C7A90) with a lawyer.
    CloseTab,
    /// The legal card's trial sub-panel: Previous / Next perpetrator (zones 0xE2 / 0xE3, on the release).
    WhoPrev,
    WhoNext,
    /// The card's pay button (zone 0x6A): the lawyer's pay editor (0x4182C0 / 0x417300).
    Pay,
    /// Mode group item 1 (zone 0x2E4): the Resources page's vehicles for the lawyer (`+0x3B50` = 2, 0x5312D0).
    Vehicles,
}

/// A Most Wanted box of right page 8.
pub struct WantedBox {
    pub portrait: Pair<SprRec>,
    pub bg: Pair<SprRec>,
    /// First name, "`nick'", surname.
    pub texts: [Pair<TextRec>; 3],
}

/// An election candidate's records.
pub struct CandBox {
    pub portrait: Pair<SprRec>,
    pub spr: [Pair<SprRec>; 3],
    pub pos: Pair<Xy>,
    pub size: Pair<Xy>,
    pub text: Pair<TextRec>,
}

/// The page's records.
pub struct LawPage {
    pub reports: Pair<BtnRec>,
    pub orders: Pair<BtnRec>,
    pub tabs: Group,
    pub ords: Group,
    pub close: Pair<BtnRec>,
    pub right_bg: Pair<SprRec>,
    pub crimes: Group,
    pub wanted: Vec<WantedBox>,
    pub card_bg: Pair<SprRec>,
    pub prev: Pair<BtnRec>,
    pub next: Pair<BtnRec>,
    pub rows: [Pair<TextRec>; 5],
    /// Slots 1..6 (two on the left page, four on the right).
    pub cands: Vec<CandBox>,
    pub digits: Pair<SprRec>,
    /// Tooltip ids: Reports, Orders, Close Page, Previous, Next (button `+0xC`), the groups (`+0xE`).
    pub tip_btn: [u16; 5],
    pub tip_tabs: u16,
    pub tip_ords: u16,
    pub tip_crimes: u16,
    /// The card's Sack / Kill / pay buttons and their tooltips (325..327).
    pub card_btns: Vec<(Pair<BtnRec>, u16)>,
    /// The legal card's trial sub-panel: panel `+0x44E`, Previous / Next `+0x454` / `+0x462`, texts `+0x470`
    /// (perpetrator), `+0x484` (judge), `+0x498` (attorney).
    pub legal_panel: Pair<SprRec>,
    pub who_prev: Pair<BtnRec>,
    pub who_next: Pair<BtnRec>,
    pub legal_texts: [Pair<TextRec>; 3],
    /// The pay editor (right member `+0x13F4`): panel `+6`, Increase `+0xC`, Decrease `+0x1A`, the offer
    /// (pos `+0x28`, size `+0x2C`, digits `+0x30`), the cash panel `+0x8A` and the cash (`+0x90` / `+0x94` / `+0x98`).
    pub pay_panel: Pair<SprRec>,
    pub pay_up: Pair<BtnRec>,
    pub pay_down: Pair<BtnRec>,
    pub pay_pos: Pair<Xy>,
    pub pay_size: Pair<Xy>,
    pub pay_digits: Pair<SprRec>,
    pub cash_panel: Pair<SprRec>,
    pub cash_pos: Pair<Xy>,
    pub cash_size: Pair<Xy>,
    pub cash_digits: Pair<SprRec>,
}

fn u16_at(exe: &[u8], va: u32) -> Option<u16> {
    pe_slice(exe, va, 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn xy(b: &[u8]) -> Option<Xy> {
    (b.len() >= 4).then(|| (i32::from(i16::from_le_bytes([b[0], b[1]])), i32::from(i16::from_le_bytes([b[2], b[3]]))))
}

impl LawPage {
    pub fn load(exe: &[u8]) -> Option<LawPage> {
        let s = |m: u32, o: u32| read(exe, m, o, SprRec::parse);
        let t = |m: u32, o: u32| read(exe, m, o, TextRec::parse);
        let b = |m: u32, o: u32| read(exe, m, o, BtnRec::parse);
        let p = |m: u32, o: u32| read(exe, m, o, xy);
        let wanted = (0..6u32)
            .map(|k| {
                let o = 0xFA + 0x54 * k;
                Some(WantedBox { portrait: s(LAW_R, o)?, bg: s(LAW_R, o + 4)?, texts: [t(LAW_R, o + 0x10)?, t(LAW_R, o + 0x24)?, t(LAW_R, o + 0x38)?] })
            })
            .collect::<Option<Vec<_>>>()?;
        // slots 1 / 2: (portrait, value pos, size, text) at +0x25A / +0x27C / +0x280 / +0x292 and +0x2AE / +0x2D0 /
        // +0x2D4 / +0x2D8; slots 3..6: +0x2F4 + 0x46 k with the value at +0x22 / +0x26 and the text at +0x2A
        let left = [(0x25Au32, 0x27Cu32, 0x280u32, 0x292u32), (0x2AE, 0x2D0, 0x2D4, 0x2D8)];
        let right = (0..4u32).map(|k| {
            let o = 0x2F4 + 0x46 * k;
            (o, o + 0x22, o + 0x26, o + 0x2A)
        });
        let cands = left
            .into_iter()
            .chain(right)
            .map(|(o, pos, size, text)| {
                Some(CandBox { portrait: s(LAW, o)?, spr: [s(LAW, o + 4)?, s(LAW, o + 0x10)?, s(LAW, o + 0x1C)?], pos: p(LAW, pos)?, size: p(LAW, size)?, text: t(LAW, text)? })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(LawPage {
            reports: b(LAW, 0x134)?,
            orders: b(LAW, 0x142)?,
            tabs: Group::load(exe, LAW, 0x150)?,
            ords: Group::load(exe, LAW, 0x160)?,
            close: b(LAW_R, 0xC8)?,
            right_bg: s(LAW_R, 0)?,
            crimes: Group::load(exe, LAW_R, 0xEA)?,
            wanted,
            card_bg: s(LAW, 0x1AA)?,
            prev: b(LAW, 0x1B0)?,
            next: b(LAW, 0x1BE)?,
            rows: [t(LAW, 0x1F6)?, t(LAW, 0x20A)?, t(LAW, 0x21E)?, t(LAW, 0x232)?, t(LAW, 0x246)?],
            cands,
            digits: s(LAW, 0x284)?,
            tip_btn: [u16_at(exe, LAW + 0x134 + 0xC)?, u16_at(exe, LAW + 0x142 + 0xC)?, u16_at(exe, LAW_R + 0xC8 + 0xC)?, u16_at(exe, LAW + 0x1B0 + 0xC)?, u16_at(exe, LAW + 0x1BE + 0xC)?],
            tip_tabs: u16_at(exe, LAW + 0x150 + 0xE)?,
            tip_ords: u16_at(exe, LAW + 0x160 + 0xE)?,
            tip_crimes: u16_at(exe, LAW_R + 0xEA + 0xE)?,
            card_btns: [0xC6u32, 0xD4, 0xE2].iter().map(|&o| Some((b(LAW, o)?, u16_at(exe, LAW + o + 0xC)?))).collect::<Option<_>>()?,
            legal_panel: s(LAW, 0x44E)?,
            who_prev: b(LAW, 0x454)?,
            who_next: b(LAW, 0x462)?,
            legal_texts: [t(LAW, 0x470)?, t(LAW, 0x484)?, t(LAW, 0x498)?],
            pay_panel: s(LAW_R, 6)?,
            pay_up: b(LAW_R, 0xC)?,
            pay_down: b(LAW_R, 0x1A)?,
            pay_pos: p(LAW_R, 0x28)?,
            pay_size: p(LAW_R, 0x2C)?,
            pay_digits: s(LAW_R, 0x30)?,
            cash_panel: s(LAW_R, 0x8A)?,
            cash_pos: p(LAW_R, 0x90)?,
            cash_size: p(LAW_R, 0x94)?,
            cash_digits: s(LAW_R, 0x98)?,
        })
    }
}

pub(super) fn page_recs() -> Option<&'static LawPage> {
    static R: OnceLock<Option<LawPage>> = OnceLock::new();
    R.get_or_init(|| org_art::exe().and_then(|e| LawPage::load(&e))).as_ref()
}

/// The page state (organiser `+0x38F0..` of 0x6C6740 and the flags of 0x600940).
#[derive(Debug, Clone, Default)]
pub(super) struct LawUi {
    /// Right page `+0x118` (2, 4 or 8; 0 = not entered yet).
    pub right: u8,
    /// `+0x39C2` Most Wanted, `+0x3A5C` Election Campaign, `+0x39E4` the crime card.
    pub wanted: bool,
    pub elect: bool,
    pub crimes: bool,
    /// `+0x3924` the crime kind, `+0x3A58` the card in it.
    pub crime: usize,
    pub cur: usize,
    /// `+0x3917..+0x391C` the report tabs, `+0x391D..+0x3920` the order categories (0x600940).
    pub states: [u8; 10],
    /// The lawyer's job card (law_card.rs).
    pub card: Option<super::law_card::LawCard>,
    /// The Employ Police place grids `+0x2F98 + 0x10 k` and states `+0x3928 + k` (0x5BB630).
    pub police: Vec<formats::save::objects::BitGrid>,
    pub police_st: [u8; 11],
    /// The press of an Employ Police map drag (`CityPlan_area_drag` 0x4ED310 anchor; frame pixels), painted on the
    /// release (law_card.rs).
    pub drag: Option<(i32, i32)>,
    /// Mark layer 4 (`+0x2DF8`): the crime / legal card's places, a viewed job's.
    pub marks: Vec<(i32, i32)>,
    /// Legal Proceedings (legal.rs): the list `+0x3AB8`, the shown node (`+0x3AC0`), the perpetrator `+0x3958`,
    /// the card shown (`+0x39E4` with tab 4).
    pub legal: Vec<super::legal::LegalNode>,
    pub legal_cur: usize,
    pub legal_who: usize,
    pub legal_on: bool,
    /// The pay editor is open (`+0x390D`).
    pub pay: bool,
}

/// The player's lawyer (gang `+0x48C`).
pub(super) fn lawyer(s: &Session) -> Option<ObjId> {
    s.world.obj(super::player_gang(s)).child_list("t1b").first().copied().filter(|&l| !s.world.is_removed(l))
}

/// `+0x3915` / `+0x3916` (0x600940): the lawyer is arrested (`+0x84` bit 7) or has bit 19.
pub(super) fn law_out(w: &World, law: ObjId) -> bool {
    w.obj(law).data.hood_base().is_some_and(|h| h.flags & 0x80080 != 0)
}

/// The kind-0 report entries (Last Week's Orders) whose order copy has kind `kind` (`ReportFilter_select(0)`
/// 0x439A50, then 0x43A580(kind)), in list order.
pub fn crime_entries(w: &World, kind: u8) -> Vec<usize> {
    (0..w.game.report.entries.len())
        .filter(|&k| {
            let e = &w.game.report.entries[k];
            e.kind == 0 && matches!(&e.data, EntryData::WithList { object, .. } if object.b_c == kind)
        })
        .collect()
}

/// The counts of the eleven crime kinds (`+0x3A20..`, 0x6C6740 with 0x43AAC0).
pub fn crime_counts(w: &World) -> [usize; 11] {
    CRIME_KINDS.map(|k| crime_entries(w, k).len())
}

/// "Risk: Poor / Fair / High" of an order copy's `+0xE` (0x6C7CB0).
pub fn risk_text(b_e: u8) -> &'static str {
    match b_e {
        0..=3 => formats::tables::ui_text::exe(0x7BCF9C),
        4..=7 => formats::tables::ui_text::exe(0x7BCFA8),
        _ => formats::tables::ui_text::exe(0x7BCFB4),
    }
}

/// The crime card's five rows (0x6C7CB0): the job card text 0x6C8710 of the entry (its person 0x439D80, its order
/// copy 0x439DE0) and the risk in row 5.
pub fn crime_rows(w: &World, k: usize, level: i32) -> [String; 5] {
    let e = &w.game.report.entries[k];
    let EntryData::WithList { object, .. } = &e.data else { return Default::default() };
    let (who, view) = super::reports::entry_view(w, k);
    let mut rows = super::reports::job_card_rows(w, who.unwrap_or(ObjId(0)), &view, level);
    if who.is_none() {
        rows[0].clear();
    }
    rows[4] = risk_text(object.b_e).to_string();
    rows
}

/// The crime card's marks (0x6C8710 by the card class 0x5AAB40 of the order copy): classes 1, 3, 0xC, 0x10, 0x12,
/// 0x14, 0x15 the order's tile `+0x10` with its building (0x411E80 / 0x5B0FA0); 4, 5, 9, 10, 0xF, 0x17, 0x1A (and
/// 0xE without a target) its area `+0x24` (0x6C8EA0: a block grid as tiles, then grown to the buildings 0x688BA0);
/// 7, 0xD, 0x19, 0xE, 0x11, 0x13, 0x16, 0x18 the target's tile with its building unless a kind-2 building the
/// player does not know (0x6C90B0); others none.
pub fn crime_marks(w: &World, me: usize, k: usize) -> Vec<(i32, i32)> {
    let e = &w.game.report.entries[k];
    let EntryData::WithList { object, .. } = &e.data else { return vec![] };
    let (_, view) = super::reports::entry_view(w, k);
    let b = &object.bitmaps[0];
    let grid = formats::save::objects::BitGrid { w: b.firsts, h: b.lasts, data: b.bytes.clone().into() };
    let (x, y) = (i32::from(object.rec_10.a as i16), i32::from(object.rec_10.b as i16));
    order_marks(w, me, object.b_c, (x, y), &grid, view.target)
}

/// 0x6C8710's marks for an order of `kind` with its tile `+0x10`, area `+0x24` and target `+0x18` (run 35 N3: shared
/// by the report copies of [`crime_marks`] and This Week's plans, whose head has the same layout). Every case marks
/// the selection grid `+0x2DF8` and sends it as layer 4 (message (9, 4), disassembly 0x6C8842 / 0x6C8917 ..), then
/// centres the map window on it (0x5B79B0).
pub fn order_marks(w: &World, me: usize, kind: u8, (x, y): (i32, i32), grid: &formats::save::objects::BitGrid, target_of: Option<ObjId>) -> Vec<(i32, i32)> {
    let class = super::reports::card_class(kind);
    let tile = |x: i32, y: i32| super::law_card::building_tiles(w, x, y);
    let target = |t: ObjId| -> Vec<(i32, i32)> {
        let Some(e) = w.obj(t).data.entity() else { return vec![] };
        let (x, y) = (i32::from(e.pos.x), i32::from(e.pos.y));
        if super::clipboard::tile_kind(w, x, y) == Some(2) && !super::clipboard::tile_known_here(w, me, x, y) {
            return vec![];
        }
        tile(x, y)
    };
    let area = || {
        let mut g = grid.clone();
        if g.w == w.game.city.blocks_w {
            let mut t = sim::plans::galloc(g.w as i32 * 5, g.h as i32 * 5);
            for y in 0..g.h as i32 {
                for x in 0..g.w as i32 {
                    if sim::plans::gbit(&g, x, y) {
                        for ty in y * 5..y * 5 + 5 {
                            for tx in x * 5..x * 5 + 5 {
                                sim::plans::gset(&mut t, tx, ty);
                            }
                        }
                    }
                }
            }
            g = t;
        }
        super::law_card::grow_buildings(w, &mut g);
        super::law_card::grid_tiles(&g)
    };
    match class {
        1 | 3 | 0xC | 0x10 | 0x12 | 0x14 | 0x15 => tile(x, y),
        4 | 5 | 9 | 10 | 0xF | 0x17 | 0x1A => area(),
        0xE if target_of.is_none() => area(),
        7 | 0xD | 0x19 | 0xE | 0x11 | 0x13 | 0x16 | 0x18 => target_of.map(target).unwrap_or_default(),
        _ => vec![],
    }
}

/// A person's gang colour of 0x6C7390 / 0x6C9560: 0x7AF9FC[game `+0x214` + (`+0x84 & 0x1F`)] for a gang slot below
/// 4, else 3.
pub fn gang_ink(w: &World, p: ObjId) -> u8 {
    let g = w.obj(p).data.hood_base().map_or(0x1F, |h| h.flags & 0x1F);
    if g < 4 {
        let slot = u32::from(w.values.g_214[g as usize]);
        org_art::ink::ROWS4.get(slot as usize).copied().unwrap_or(3)
    } else if (g as usize) < w.gang_count() && w.gang_count() > sim::gang_slots::ORIGINAL_GANGS {
        // Fan, more than four gangs (run 82 aa): gangs 4..7 in their colour
        super::gang_ink_index(w, g as usize)
    } else {
        3
    }
}

/// The three portrait labels of 0x6C7390. A boss supplies his own strings rather than name-pool indices.
fn wanted_labels(w: &World, p: ObjId) -> [String; 3] {
    if let ObjData::Gang(g) = &w.obj(p).data {
        return [super::gang_header(&g.first_name), format!("`{}'", super::gang_header(&g.nick_name)), super::gang_header(&g.second_name)];
    }
    let (first, nick, last) = crate::names::parts(w, p).unwrap_or_else(|| {
        let (first, last) = crate::names::first_last(w, p).unwrap_or_default();
        (first, "".into(), last)
    });
    [first.into(), format!("`{nick}'"), last.into()]
}

/// An election candidate's name and colour (0x6C9560): type 0x15 "Judge %s" (surname), 0x20 "Mayor %s", else
/// "'%s' %s" (nickname, surname) in the gang colour.
pub fn cand_name(w: &World, p: ObjId) -> (String, u8) {
    let ty = w.obj(p).class.type_id().unwrap_or(0);
    let last = crate::names::first_last(w, p).map(|(_, l)| l).unwrap_or_default();
    match ty {
        0x15 => (format!("Judge {last}"), 0),
        0x20 => (format!("Mayor {last}"), 0),
        _ => {
            let nick = crate::names::parts(w, p).map(|(_, n, _)| n).unwrap_or_default();
            (format!("'{nick}' {last}"), gang_ink(w, p))
        }
    }
}

/// The candidates of slots 1..count (0x4BC160 / 0x4BC170) with their shares (0x4BC1C0: `+0x20 + 4 · slot`).
pub fn candidates(w: &World) -> Vec<(usize, Option<ObjId>, i32)> {
    let r = sim::election_week::load(w);
    (1..=usize::from(r.count).min(6)).map(|k| (k, r.candidate(k), r.shares[k - 1])).collect()
}

/// The tab and order states of 0x600940 (`+0x3917..+0x3920`).
pub(super) fn law_states(s: &Session) -> [u8; 10] {
    let w = &s.world;
    let mut st = [2u8; 10];
    st[0] = 0;
    let Some(law) = lawyer(s) else { return st };
    st[6..].fill(0);
    if law_out(w, law) {
        return st;
    }
    let lists = super::clipboard::build_lists(w, s.player());
    if !lists[26].is_empty() || !lists[29].is_empty() {
        st[1] = 0;
    }
    if crime_counts(w).iter().any(|&n| n != 0) {
        st[2] = 0;
    }
    let week = w.game.chunk23.g_2555;
    if (1..7).contains(&week) {
        st[3] = 0;
    }
    // Legal Proceedings: the legal list `+0x3ABC` (0x6C6D00) has entries
    if !super::legal::legal_list(w, s.player()).is_empty() {
        st[4] = 0;
    }
    if !lists[8].is_empty() {
        st[5] = 0;
    }
    let g = super::player_gang(s);
    let running = sim::election_week::load(w).gangs.contains(&Some(g));
    st[9] = if running || (1..5).contains(&week) { 0 } else { 2 };
    // Go Straight: not a network game (0x46B540) and `Lawyer_can_go_straight` 0x761B00 > 0 (net worth taken on a
    // copy, as the finance sheet)
    if sim::gang_week_update::lawyer_can_go_straight(&mut w.clone(), s.player(), law) <= 0 {
        st[8] = 2;
    }
    st
}

/// The number drawn by 0x62B6A0: the digits of |v| then a percent sign (sprite `digits.sprite + 10`), each glyph
/// advancing by its width + 2, centred in the `size` box at `pos`.
fn draw_percent(f: &mut Frame, oa: &org_art::OrgArt, digits: Pair<SprRec>, pos: Pair<Xy>, size: Pair<Xy>, ox: i32, oy: i32, v: i32) {
    let small = f.small;
    let (d, p, sz) = if small { (digits.r640, pos.r640, size.r640) } else { (digits.r800, pos.r800, size.r800) };
    let mut glyphs: Vec<u8> = v.unsigned_abs().to_string().bytes().map(|c| c - b'0').collect();
    glyphs.push(10);
    let spr: Vec<Option<(i32, i32)>> = glyphs.iter().map(|&k| oa.sprite(d.file, u16::from(d.sprite + k)).map(|s| (i32::from(s.w), i32::from(s.h)))).collect();
    let total: i32 = spr.iter().map(|s| s.map_or(0, |s| s.0) + 2).sum::<i32>() - 2;
    let mut x = p.0 + (sz.0 - total) / 2;
    for (&k, s) in glyphs.iter().zip(&spr) {
        let Some(&(w, h)) = s.as_ref() else { continue };
        let y = p.1 + (sz.1 - h) / 2;
        let idx = u16::from(d.sprite + k);
        if small {
            oa.draw(f, d.file, idx, org_rec::virt_640(x), org_rec::virt_640(y));
        } else {
            oa.draw(f, d.file, idx, ox + x, oy + y);
        }
        x += w + 2;
    }
}

/// A text record in mode 0 with the colour override `ink` (0 = the record's colour; 0x6298E0's fourth argument).
pub(super) fn text(f: &mut Frame, art: &Art, oa: &org_art::OrgArt, rec: Pair<TextRec>, ink: u8, ox: i32, oy: i32, t: &str) {
    let prev = art.ink.get();
    art.ink.set(Some(oa.ink(if ink != 0 { ink } else { rec.r800.ink[0].0 })));
    let (x, y) = rec.at(f, ox, oy);
    f.text(art, x, y, t);
    art.ink.set(prev);
}

impl Organiser {
    /// Entering the page (0x414BA0 case 8 → 0x6011B0 with the data of 0x600940). Then 0x414BA0's restore (run 76
    /// a): the Reports / Orders panel and the order category saved when the page was left before come back
    /// (jobcard.rs `staff_pages_restore`; Orders is disabled now without a lawyer or for an arrested one), and its
    /// tail: with a lawyer (`+0x3904`), Orders on, no job card shown and jobs (`+0xFC`), `Org_jobcard_view`
    /// 0x5B3440(−1, 0): the viewing card on his job at `+0x2E3C` (clamped to the last, law_card.rs `law_view`).
    pub(super) fn law_enter(&mut self, s: &Session) {
        self.law_entry(s, None);
    }

    /// Back from the map spreads (run 77 b, `Organiser_set_pages(1, 2)` / `(1, 4)` with `+0x11C` = 8): only
    /// 0x414BA0's entry (0x6011B0, the restore, the tail), not the nav tabs' 0x600940 / 0x5B1B60(0). The page's data
    /// (kinds, Employ Police grids, legal list) and the job card stay; with the card shown Orders is on; the gang
    /// `+0x14D0` stays (the report tab does not: the leave's 0x6C7A90 resets it); the right page is the spread's.
    /// Without a lawyer Most Wanted is on (`+0x39C2`, tab 0) but the right page stays 2 / 4 (BUGS.md GU22; the fix
    /// shows right page 8 as the nav tab does).
    pub(super) fn law_back(&mut self, s: &Session, right: u8) {
        self.law_entry(s, Some(right));
    }

    fn law_entry(&mut self, s: &Session, back: Option<u8>) {
        let has = lawyer(s).is_some();
        let live_gang = self.rep.gang;
        self.rep = RepUi::default();
        if let Some(right) = back {
            self.law.pay = false;
            self.law.right = if !has && crate::fixes::global().has("GU22") { RIGHT_LAW } else { right };
            self.rep.gang = live_gang;
        } else {
            self.law = LawUi { states: law_states(s), ..Default::default() };
            // `Organiser_set_pages` 0x414BA0's entry (0x6011B0, the states) forces right page 8 for left page 8
            // ([`docs/systems/ui.md`](../docs/systems/ui.md) "Lawyer": "(8, 8) (0x414BA0 forces 8)"; measured on the
            // original's own organiser: entering left page 8 from page 0xB leaves `+0x118` = 8 whether the call
            // passed 8 or 2, docs/ui-parity.md fourth round). The map page is the *spread* (2 / 4) the tabs open, not
            // the entry state: with a lawyer the right page here is plain paper (`wanted` off), without one Most Wanted.
            self.law.right = RIGHT_LAW;
            self.acc.officer = None;
            self.acc.marks.clear();
        }
        if self.pay_edit.is_some_and(|(e, _)| Some(e) == lawyer(s)) {
            self.pay_edit = None;
        }
        self.law.wanted = !has;
        if !has {
            self.rep.tab = Some(0);
        }
        let orders_ok = lawyer(s).is_some_and(|l| !law_out(&s.world, l));
        // 0x6011B0: the job card shown puts Orders on (a lawyer who is not arrested)
        if orders_ok && self.law.card.is_some() {
            self.rep.panel = Panel::Orders;
        }
        let saved = self.law_saved.clone();
        self.staff_pages_restore(saved.as_ref(), orders_ok);
        if let Some(l) = lawyer(s) {
            if self.rep.panel == Panel::Orders && self.law.card.is_none() && !sim::order_issue::lawyer_jobs(&s.world, l).is_empty() {
                self.law_view(s, None, self.card_index);
            }
        }
    }

    /// The lawyer's pay editor (`+0x390D`, drawn by 0x4735E0's tail from the right-page member `+0x13F4`): the
    /// panel (it takes the clicks it covers), Increase / Decrease (zones 0x9E / 0x9F, held), the offer `+0x4138`
    /// (0x62B3B0), the cash panel and the gang's cash `+0x514`.
    pub(super) fn law_pay_draw(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        if !self.law.pay {
            return;
        }
        let Some((_, offer)) = self.pay_edit else { return };
        let (ox, oy) = (self.ox, self.oy);
        let p = org_rec::draw_spr(f, oa, r.pay_panel, 0, ox, oy);
        self.buttons.push((p.0, p.1, p.2, p.3, Btn::PayStep(0)));
        for (b, d) in [(r.pay_up, 1), (r.pay_down, -1)] {
            let st = u8::from(self.armed == Some(Btn::PayStep(d)));
            let bx = org_rec::draw_btn(f, oa, b, st, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::PayStep(d)));
        }
        org_rec::draw_money(f, oa, r.pay_digits, r.pay_pos, r.pay_size, ox, oy, offer);
        org_rec::draw_spr(f, oa, r.cash_panel, 0, ox, oy);
        let cash = sim::week::gang_data(&s.world, s.player()).cash as i32;
        org_rec::draw_money(f, oa, r.cash_digits, r.cash_pos, r.cash_size, ox, oy, cash);
    }

    /// 0x6C7A90: closes the open report tab.
    pub(super) fn law_close_tab(&mut self) {
        match self.rep.tab {
            Some(0) => {
                self.law.wanted = false;
                self.law.right = RIGHT_MAP;
            }
            Some(1) => {
                self.clip.open = false;
                self.clip.payroll_stale = false;
            }
            Some(2) => {
                self.law.crimes = false;
                self.acc.marks.clear();
                self.law.marks.clear();
            }
            Some(4) => {
                self.law.legal_on = false;
                self.law.marks.clear();
            }
            Some(3) => {
                self.law.elect = false;
                self.law.right = RIGHT_MAP;
            }
            Some(5) => {
                self.clip.open = false;
                self.clip.payroll_stale = false;
                self.acc.officer = None;
            }
            _ => {}
        }
        self.rep.tab = None;
    }

    pub(super) fn law_click(&mut self, s: &mut Session, b: LawBtn) {
        let has = lawyer(s).is_some();
        match b {
            // 0x76: 0x5B1B60(0), Reports on, no tab / category
            LawBtn::Reports if self.rep.panel != Panel::Reports => {
                self.law_card_close();
                self.rep = RepUi::default();
            }
            // 0x77: 0x6C7A90, Orders on, 0x5B3440(−1, 0): the viewing card on the lawyer's jobs (none: closed)
            LawBtn::Orders if self.rep.panel != Panel::Orders => {
                self.law_close_tab();
                self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                self.law_view(s, None, self.card_index);
            }
            // zone 0x6A: 0x4182C0 opens (offer = his wage paid), 0x417300 commits (0x6803C0)
            LawBtn::Pay => {
                if self.law.pay {
                    self.law.pay = false;
                    self.pay_close(s);
                } else if let Some(l) = lawyer(s) {
                    self.pay_close(s);
                    let paid = sim::hoods::wage_state(&s.world, l).map_or(0, |ws| ws.paid);
                    self.pay_edit = Some((l, i32::from(paid)));
                    self.law.pay = true;
                }
            }
            LawBtn::Tab(t) if self.rep.panel == Panel::Reports => {
                if self.rep.tab == Some(t) {
                    if has {
                        self.law_close_tab();
                    }
                    return;
                }
                self.law_close_tab();
                self.rep.tab = Some(t);
                match t {
                    0 => {
                        self.law.wanted = true;
                        self.law.right = RIGHT_LAW;
                    }
                    1 => {
                        self.clip_hold();
                        self.clip.open_squealers(s);
                        if self.clip.open {
                            self.acc.marks.clear();
                        } else {
                            self.law_close_tab();
                        }
                    }
                    2 => {
                        self.law.crimes = true;
                        let n = crime_counts(&s.world);
                        self.law.crime = n.iter().position(|&c| c != 0).unwrap_or(0);
                        self.law.cur = 0;
                    }
                    3 => {
                        self.law.elect = true;
                        self.law.right = RIGHT_LAW;
                    }
                    4 => self.legal_open(s),
                    5 => {
                        self.clip.open_payroll(s);
                        if self.clip.open {
                            self.law.right = RIGHT_CLIP;
                        } else {
                            self.law_close_tab();
                        }
                    }
                    _ => {}
                }
            }
            // 0x2D9..0x2DC: the class and the job card (law_card.rs)
            LawBtn::Cat(c) if self.rep.panel == Panel::Orders => self.law_cat(s, c),
            // 0x2E7..0x2F1 with the Employ Police card: 0x5BBAA0 (the kind's places)
            LawBtn::Crime(i) if self.law.card.as_ref().is_some_and(|c| c.class == 0x1A && c.view.is_none()) => {
                if usize::from(i) != self.law.crime {
                    self.law_police_kind(usize::from(i));
                }
            }
            // 0x2E7..0x2F1 (0x5E8D70 end): another kind → card 0 of it (0x6C7C80 / 0x6C7CB0)
            LawBtn::Crime(i) if self.law.crimes && usize::from(i) != self.law.crime => {
                self.law.crime = usize::from(i);
                self.law.cur = 0;
            }
            // 0x5E9640 cases 0xDF / 0xE0 with tab 4: 0x6C86D0 / 0x6C86B0
            LawBtn::Prev if self.law.legal_on => self.legal_step(s, -1),
            LawBtn::Next if self.law.legal_on => self.legal_step(s, 1),
            // 0xE2 / 0xE3: 0x6C86F0 / 0x6C8700
            LawBtn::WhoPrev if self.law.legal_on => self.legal_who_step(s, -1),
            LawBtn::WhoNext if self.law.legal_on => self.legal_who_step(s, 1),
            // 0x5E9640 cases 0xDF / 0xE0 (tab 2: 0x6C8650 / 0x6C8680)
            LawBtn::Prev if self.law.crimes => self.law.cur = self.law.cur.saturating_sub(1),
            LawBtn::Next if self.law.crimes => {
                let n = crime_entries(&s.world, CRIME_KINDS[self.law.crime.min(10)]).len();
                if self.law.cur + 1 < n {
                    self.law.cur += 1;
                }
            }
            LawBtn::CloseTab if has => self.law_close_tab(),
            LawBtn::Vehicles => {
                if let Some(l) = lawyer(s) {
                    self.staff_vehicles(l, Page::Lawyer);
                }
            }
            _ => {}
        }
    }

    /// The left page's column (0x475570 before the card): Reports' tabs or Orders' categories, the clipboard
    /// button, the mode group.
    pub(super) fn law_column(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        if self.law.right == 0 {
            self.law_enter(s);
        }
        match self.rep.panel {
            Panel::Reports => {
                let mut st = [0u8; 6];
                st.copy_from_slice(&self.law.states[..6]);
                if let Some(t) = self.rep.tab.filter(|&t| t < 6) {
                    st[usize::from(t)] = 1;
                }
                let boxes = org_rec::draw_group(f, oa, &r.tabs, &st, ox, oy);
                for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                    if st[i] != 2 {
                        self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Tab(i as u8))));
                    }
                }
                self.tip_group(f, &r.tabs, r.tip_tabs, &boxes);
            }
            Panel::Off => {}
            Panel::Orders => {
                let mut st = [0u8; 4];
                st.copy_from_slice(&self.law.states[6..]);
                // the class `+0x14D8` of a card in placement (0x19 → 0, 0x1A → 1, 0x1B / 0x1E → 2, 0x1C / 0x1D → 3)
                if let Some(c) = self.law.card.as_ref().filter(|c| c.view.is_none()).and_then(|c| super::law_card::class_cat(c.class)) {
                    st[usize::from(c)] = 1;
                }
                let boxes = org_rec::draw_group(f, oa, &r.ords, &st, ox, oy);
                for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                    if st[i] != 2 {
                        self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Cat(i as u8))));
                    }
                }
                self.tip_group(f, &r.ords, r.tip_ords, &boxes);
            }
        }
        self.clip_button(f);
        // mode group `+0x828`: Pool / Weapons 2 (0x6011B0), Vehicles 0 with a lawyer who is not arrested. Run 35 J:
        // the hit test 0x591450 tests it (as `+0x13F0 + 0x17E`) only while no crime / legal card is shown
        // (`+0x39E4` = 0); with the card its Previous / Next take that place, the group is drawn under it but gives
        // neither a tooltip nor a click.
        if let Some(top) = crate::org_rec::res_top() {
            let card = self.law.crimes || self.law.legal_on;
            let free = lawyer(s).is_some_and(|l| !law_out(&s.world, l));
            let st = [2, if free { 0 } else { 2 }, 2];
            let mark = org_rec::tips_mark();
            let boxes = org_rec::draw_group(f, oa, &top.mode, &st, ox, oy);
            if card {
                org_rec::tips_drop_since(mark);
            } else if let (true, Some(&(x, y, w, h))) = (free, boxes.get(1)) {
                self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Vehicles)));
            }
        }
    }

    /// Reports / Orders (drawn after the card in 0x475570) and the card buttons' tooltips. Orders is 2 without a
    /// lawyer or for an arrested one (0x6011B0).
    pub(super) fn law_buttons(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let reports = self.rep.panel == Panel::Reports;
        let law = lawyer(s);
        let orders_ok = law.is_some_and(|l| !law_out(&s.world, l));
        let small = f.small;
        let size = |b: Pair<BtnRec>| {
            let bb = if small { b.r640 } else { b.r800 };
            org_art::get().and_then(|oa| oa.sprite(org_art::file::LT_LEFT, u16::from(bb.sprite[0]))).map_or((24, 24), |sp| (i32::from(sp.x) + i32::from(sp.w), i32::from(sp.y) + i32::from(sp.h)))
        };
        for (k, (b, st, what)) in [(r.reports, u8::from(reports), LawBtn::Reports), (r.orders, if orders_ok { u8::from(self.rep.panel == Panel::Orders) } else { 2 }, LawBtn::Orders)].into_iter().enumerate() {
            let bx = org_rec::draw_btn(f, oa, b, st, ox, oy);
            if st != 2 {
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Law(what)));
            }
            self.tip_btn(f, b, r.tip_btn[k], bx);
        }
        if law.is_some() {
            for (k, &(b, id)) in r.card_btns.iter().enumerate() {
                let (w, h) = size(b);
                let (x, y) = if f.small { (org_rec::virt_640(b.r640.x), org_rec::virt_640(b.r640.y)) } else { (ox + b.r800.x, oy + b.r800.y) };
                // the pay button (zone 0x6A, state `+0x1456`: pressed while the editor is open)
                if k == 2 && orders_ok {
                    if self.law.pay {
                        org_rec::draw_btn(f, oa, b, 1, ox, oy);
                    }
                    self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Pay)));
                }
                self.tip_btn(f, b, id, (x, y, w, h));
            }
        }
        // the clipboard button's tooltip (114)
        if let Some(t) = super::accountant::page_recs() {
            if let Some(&(b, id)) = t.tips_btn.last() {
                let (w, h) = size(b);
                let (x, y) = if f.small { (org_rec::virt_640(b.r640.x), org_rec::virt_640(b.r640.y)) } else { (ox + b.r800.x, oy + b.r800.y) };
                self.tip_btn(f, b, id, (x, y, w, h));
            }
        }
    }

    /// The left page's panels (0x475570 after the card): the crime card, the election's slots 1 / 2, the officer
    /// card.
    pub(super) fn law_panels(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        if self.law.crimes {
            org_rec::draw_spr(f, oa, r.card_bg, 0, ox, oy);
            let list = crime_entries(w, CRIME_KINDS[self.law.crime.min(10)]);
            let cur = self.law.cur.min(list.len().saturating_sub(1));
            self.law.cur = cur;
            // 0x6C7CB0: Previous 2 at card 0, Next 2 at the last; pressed while held (`+0x3B6C`)
            let st = |b: LawBtn, off: bool, me: &Self| if off { 2 } else { u8::from(me.armed == Some(Btn::Law(b))) };
            let prev = st(LawBtn::Prev, cur == 0, self);
            let next = st(LawBtn::Next, cur + 1 >= list.len(), self);
            for (k, (b, st, what)) in [(r.prev, prev, LawBtn::Prev), (r.next, next, LawBtn::Next)].into_iter().enumerate() {
                // the rolodex buttons' sprites are in file `b4` = 9 (as reports.rs)
                let bx = org_rec::draw_btn_b4(f, oa, b, st, ox, oy);
                if st != 2 {
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Law(what)));
                }
                self.tip_btn(f, b, r.tip_btn[3 + k], bx);
            }
            if let Some(&k) = list.get(cur) {
                for (rec, t) in r.rows.iter().zip(crime_rows(w, k, self.prot_level)) {
                    text(f, art, oa, *rec, 0, ox, oy, &t);
                }
                self.law.marks = crime_marks(w, s.player(), k);
            }
        }
        if self.law.legal_on {
            self.legal_draw(f, art, s);
        }
        if self.law.elect {
            let c = candidates(w);
            for (slot, who, share) in c.into_iter().filter(|&(k, _, _)| k <= 2) {
                self.cand_draw(f, art, oa, r, slot, who, share, w);
            }
        }
        self.officer_draw(f, art, s);
    }

    #[allow(clippy::too_many_arguments)]
    fn cand_draw(&mut self, f: &mut Frame, art: &Art, oa: &org_art::OrgArt, r: &LawPage, slot: usize, who: Option<ObjId>, share: i32, w: &World) {
        let Some(p) = who.filter(|&p| !w.is_removed(p)) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let b = &r.cands[slot - 1];
        let (px, py) = b.portrait.at(f, ox, oy);
        self.faces.draw(f, &oa.rgb, w, p, px, py);
        for &sp in &b.spr {
            org_rec::draw_spr(f, oa, sp, 0, ox, oy);
        }
        draw_percent(f, oa, r.digits, b.pos, b.size, ox, oy, share);
        let (name, ink) = cand_name(w, p);
        text(f, art, oa, b.text, ink, ox, oy, &name);
    }

    /// The right page: 2 the City Plan map page (accountant.rs `acc_map`), 4 the Rooftop View window (the
    /// clipboard's tabs open it, 0x414BA0(0, 4); ltmap.rs), 8 Most Wanted / the election.
    pub(super) fn law_right(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.law.right == 0 {
            self.law_enter(s);
        }
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        if self.law.right != RIGHT_LAW {
            if self.law.right == RIGHT_CLIP {
                self.roof_page(f, art, s, false);
            } else {
                self.acc_map(f, art, s);
            }
            // 0x471280 on left page 8: the crime kinds over the map (`+0x14D4` set by the Crimes tab), states
            // `+0x3A4C` (2 for a kind without entries; nothing writes 1 there, so no item shows pressed)
            let police = self.law.card.as_ref().is_some_and(|c| c.class == 0x1A && c.view.is_none());
            if police {
                // 0x471280 with `+0x14E0` != −1: the Employ Police kinds `+0x3928` (the chosen one pressed)
                let mut st = self.law.police_st.to_vec();
                if let Some(x) = st.get_mut(self.law.crime).filter(|x| **x != 2) {
                    *x = 1;
                }
                let boxes = org_rec::draw_group(f, oa, &r.crimes, &st, ox, oy);
                for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                    if st[i] != 2 {
                        self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Crime(i as u8))));
                    }
                }
                self.tip_group(f, &r.crimes, r.tip_crimes, &boxes);
            } else if self.law.crimes {
                let n = crime_counts(&s.world);
                let st: Vec<u8> = n.iter().map(|&c| if c == 0 { 2 } else { 0 }).collect();
                let boxes = org_rec::draw_group(f, oa, &r.crimes, &st, ox, oy);
                for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
                    if st[i] != 2 {
                        self.buttons.push((x, y, w, h, Btn::Law(LawBtn::Crime(i as u8))));
                    }
                }
                self.tip_group(f, &r.crimes, r.tip_crimes, &boxes);
            }
            return;
        }
        let w = &s.world;
        if self.law.wanted || self.law.elect {
            org_rec::draw_spr(f, oa, r.right_bg, 0, ox, oy);
            let bx = org_rec::draw_btn(f, oa, r.close, 0, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Law(LawBtn::CloseTab)));
            self.tip_btn(f, r.close, r.tip_btn[2], bx);
        }
        if self.law.wanted {
            for (b, p) in r.wanted.iter().zip(sim::week_people::most_wanted(w)) {
                if w.is_removed(p) {
                    continue;
                }
                org_rec::draw_spr(f, oa, b.bg, 0, ox, oy);
                let (px, py) = b.portrait.at(f, ox, oy);
                self.faces.draw(f, &oa.rgb, w, p, px, py);
                let ink = gang_ink(w, p);
                for (rec, label) in b.texts.iter().zip(wanted_labels(w, p)) {
                    text(f, art, oa, *rec, ink, ox, oy, &label);
                }
            }
        }
        if self.law.elect {
            for (slot, who, share) in candidates(w).into_iter().filter(|&(k, _, _)| k >= 3) {
                self.cand_draw(f, art, oa, r, slot, who, share, w);
            }
        }
    }

    /// The lawyer card's badge (`+0x3910`, 0x600940): the rank 0x602FE0 of his `+0x120`.
    pub(super) fn law_badge(&self, s: &Session) -> u8 {
        lawyer(s).map_or(0, |l| match &s.world.obj(l).data {
            ObjData::T1B(t) => super::accountant::rank_of_time(t.f_120),
            _ => 0,
        })
    }
}

/// Whether `id` has a person part (a hood-like person; used by the tests).
#[cfg(test)]
fn is_person(w: &World, id: ObjId) -> bool {
    w.obj(id).data.hood_base().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organiser::accountant::AccBtn;
    use crate::organiser::clipboard::ClipBtn;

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

    #[test]
    fn wanted_boss_labels_survive_a_save() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::names::init(&game);
        let mut s = Session::new_game(&game, "Scene2.dat").unwrap();
        let me = s.player();
        let boss = s.world.gangs[me].boss;
        let g = sim::week::gang_data_mut(&mut s.world, me);
        g.first_name[..4].copy_from_slice(b"Zed\0");
        g.nick_name[..4].copy_from_slice(b"Zip\0");
        g.second_name[..4].copy_from_slice(b"D\xEDx\0");
        sim::week_people::set_most_wanted(&mut s.world, &[boss]);
        let check = |w: &World| {
            let p = sim::week_people::most_wanted(w)[0];
            assert_eq!(p, w.gangs[me].boss);
            assert_eq!(wanted_labels(w, p), ["Zed", "`Zip'", "Díx"]);
        };
        check(&s.world);
        let bytes = crate::save_out::file_bytes(&mut s).unwrap();
        check(&World::from_save(formats::save::parse(&bytes).unwrap(), s.world.tables.clone()));
    }

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    fn draw(o: &mut Organiser, art: &Art, s: &Session, f: &mut Frame, name: &str) {
        o.draw(f, art, s);
        let _ = std::fs::write(std::env::temp_dir().join(format!("lawyer_{name}.png")), platform::png::encode(&f.px, 800, 600));
    }

    fn press(o: &mut Organiser, s: &mut Session, b: Btn) {
        let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?} not drawn"));
        o.click(s, x, y);
        o.release(s, x, y);
    }

    /// The lawyer page's tab states (`+0x3917..+0x3920`, `Lawyer_state` 0x600940) for Week 10.012. The emulator's
    /// own fields confirm each branch of that builder on this save: `+0x2960` / `+0x296C` = 0 (tab 1 stays 2), the
    /// eleven crime bytes `+0x3A4C..+0x3A56` all 2 (tab 2 stays 2), the week byte `+0x2555` = 0 (tab 3 stays 2),
    /// `+0x3ABC` non-zero (tab 4 enabled) and `+0x2918` = 0 (tab 5 stays 2); the last order category (Go Straight)
    /// is 2 because neither the election nor the week 1..4 holds. The oracle's frames instead show every tab enabled:
    /// it never runs 0x600940 (its `+0x3917..` are still 0 at draw time), so the port's disabled tab faces there are
    /// correct - a harness gap (`docs/status/render-oracle.md`, twenty-first round).
    #[test]
    fn tab_states_match_the_builders_rule_week10() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Ok(s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let st = super::law_states(&s);
        assert_eq!(st, [0, 2, 2, 2, 0, 2, 0, 0, 0, 2], "tabs 0..5 and the Go Straight category");
    }

    #[test]
    fn lawyer_records_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let r = LawPage::load(&exe).unwrap();
        assert_eq!((r.tabs.rec.r800.x, r.tabs.rec.r800.y, r.tabs.rec.r800.count), (307, 51, 6));
        assert_eq!((r.ords.rec.r800.count, r.crimes.rec.r800.count), (4, 11));
        assert_eq!((r.tip_tabs, r.tip_ords, r.tip_crimes), (479, 332, 343));
        assert_eq!(r.tip_btn, [145, 146, 160, 318, 319]);
        assert_eq!((r.wanted[5].bg.r800.x, r.wanted[5].bg.r800.y), (480, 489));
        assert_eq!((r.wanted[0].texts[2].r800.x, r.wanted[0].texts[2].r800.y), (569, 108));
        assert_eq!((r.cands[0].portrait.r800.x, r.cands[0].portrait.r800.y), (151, 323));
        assert_eq!((r.cands[5].text.r800.x, r.cands[5].text.r800.y), (481, 533));
        assert_eq!((r.cands[2].spr[2].r800.x, r.cands[2].spr[2].r800.y), (462, 154));
        assert_eq!((r.digits.r800.file, r.digits.r800.sprite), (10, 6));
        assert_eq!((r.card_bg.r800.x, r.card_bg.r800.y), (43, 322));
        assert_eq!(r.card_btns.iter().map(|b| b.1).collect::<Vec<_>>(), vec![325, 326, 327]);
        assert_eq!(risk_text(3), formats::tables::ui_text::exe(0x7BCF9C));
        assert_eq!(risk_text(7), formats::tables::ui_text::exe(0x7BCFA8));
        assert_eq!(risk_text(8), formats::tables::ui_text::exe(0x7BCFB4));
    }

    /// Week 25: the page opens on the map page with Reports; Most Wanted → right page 8 with the six most wanted;
    /// again → closed (right page 2); Crimes → the card and the kind group, Next steps, another kind; Employed
    /// Police → the payroll clipboard (right page 4), a row → the officer card, the clipboard's Close closes the tab
    /// and the card; Election (when running) → right page 8; tooltips. Writes `lawyer_*.png`.
    #[test]
    fn lawyer_tabs_and_pages() {
        let Some((art, mut s)) = setup() else { return };
        if page_recs().is_none() || lawyer(&s).is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        let mut f = Frame::new(800, 600);
        draw(&mut o, &art, &s, &mut f, "enter");
        assert_eq!(o.law.right, RIGHT_LAW);
        assert_eq!(o.rep.tab, None);
        let st = o.law.states;
        assert_eq!(st[0], 0);
        // the wanted list
        press(&mut o, &mut s, Btn::Law(LawBtn::Tab(0)));
        assert_eq!((o.law.right, o.law.wanted, o.rep.tab), (RIGHT_LAW, true, Some(0)));
        draw(&mut o, &art, &s, &mut f, "wanted");
        let mw = sim::week_people::most_wanted(&s.world);
        assert!(mw.iter().all(|&p| is_person(&s.world, p)));
        // the tab tooltip (479 + 0)
        let (x, y) = find(&o, Btn::Law(LawBtn::Tab(0))).unwrap();
        assert_eq!(o.org_tooltip(x, y).map(|t| t.0), Some(479));
        // Close Page closes it
        press(&mut o, &mut s, Btn::Law(LawBtn::CloseTab));
        assert_eq!((o.law.right, o.law.wanted, o.rep.tab), (RIGHT_MAP, false, None));
        o.draw(&mut f, &art, &s);
        // Crimes
        if st[2] == 0 {
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(2)));
            assert!(o.law.crimes);
            let n = crime_counts(&s.world);
            assert_eq!(o.law.crime, n.iter().position(|&c| c != 0).unwrap());
            draw(&mut o, &art, &s, &mut f, "crimes");
            // run 35 J: with the card (`+0x39E4`) 0x591450 does not test the mode group: no Vehicles, no
            // Weapons tooltip (328, 501) below the card's Next
            assert!(find(&o, Btn::Law(LawBtn::Vehicles)).is_none());
            assert_ne!(o.org_tooltip(o.ox + 328 + 19, o.oy + 501 + 30).map(|t| t.0), Some(401));
            if n[o.law.crime] > 1 {
                press(&mut o, &mut s, Btn::Law(LawBtn::Next));
                assert_eq!(o.law.cur, 1);
                o.draw(&mut f, &art, &s);
            }
            if let Some(k) = (0..11).find(|&k| n[k] != 0 && k != o.law.crime) {
                press(&mut o, &mut s, Btn::Law(LawBtn::Crime(k as u8)));
                assert_eq!((o.law.crime, o.law.cur), (k, 0));
            }
            o.draw(&mut f, &art, &s);
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(2)));
            assert!(!o.law.crimes && o.rep.tab.is_none());
            o.draw(&mut f, &art, &s);
        }
        // police on the payroll
        if st[5] == 0 {
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(5)));
            assert!(o.clip.open);
            assert_eq!(o.law.right, RIGHT_CLIP);
            o.draw(&mut f, &art, &s);
            let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
            press(&mut o, &mut s, row);
            assert!(o.acc.officer.is_some());
            draw(&mut o, &art, &s, &mut f, "officer");
            assert!(find(&o, Btn::Acc(AccBtn::Fire)).is_some());
            press(&mut o, &mut s, Btn::Clip(ClipBtn::Close));
            assert!(!o.clip.open && o.acc.officer.is_none() && o.rep.tab.is_none());
            assert!(!o.clip.payroll_stale);
            o.draw(&mut f, &art, &s);
        }
        // the informer list
        if st[1] == 0 {
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(1)));
            assert!(o.clip.open && o.clip.mode == 0);
            draw(&mut o, &art, &s, &mut f, "squealers");
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(1)));
            assert!(!o.clip.open);
            o.draw(&mut f, &art, &s);
        }
        if st[3] == 0 {
            press(&mut o, &mut s, Btn::Law(LawBtn::Tab(3)));
            assert_eq!((o.law.right, o.law.elect), (RIGHT_LAW, true));
            draw(&mut o, &art, &s, &mut f, "election");
        }
        // Orders: the categories
        press(&mut o, &mut s, Btn::Law(LawBtn::Orders));
        assert_eq!(o.rep.panel, Panel::Orders);
        assert!(!o.law.elect);
        draw(&mut o, &art, &s, &mut f, "orders");
    }

    /// The crime cards of Week 25: each kind's entries are kind-0 report entries with that order kind, and every
    /// card has the risk row.
    #[test]
    fn crime_cards_week25() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let n = crime_counts(w);
        let total: usize = n.iter().sum();
        let kind0 = w.game.report.entries.iter().filter(|e| e.kind == 0).count();
        assert!(total <= kind0);
        for (i, &k) in CRIME_KINDS.iter().enumerate() {
            for e in crime_entries(w, k) {
                let rows = crime_rows(w, e, 2);
                assert!(rows[4].starts_with("Risk: "), "{i} {rows:?}");
                assert!(rows[1].starts_with("Order: "), "{rows:?}");
            }
        }
    }

    /// 0x5BBEE0: the give codes and their samples (no sample for 0, −4, −9).
    #[test]
    fn give_samples() {
        use crate::organiser::jobcard::give_sample;
        let want = [(-1, "NotEnoughTime"), (-2, "NotEnoughPeople"), (-3, "NotEnoughCars"), (-5, "NotEnoughCars"), (-6, "NotEnoughBombs"), (-7, "NotEnoughMoney"), (-8, "NotEnoughLand"), (-10, "OnlyThisMuch"), (-11, "CrimesPending"), (-12, "NotEnoughGuns")];
        for (c, n) in want {
            assert_eq!(give_sample(c), Some(n));
        }
        for c in [0, 1, -4, -9, -13] {
            assert_eq!(give_sample(c), None);
        }
        // every named sample exists in both voices of the game folder
        if let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) {
            if g.exists("Samples/Male/NotEnoughTime.wav") {
                for (_, n) in want {
                    assert!(g.exists(&format!("Samples/Male/{n}.wav")) && g.exists(&format!("Samples/Female/{n}.wav")), "{n}");
                }
            }
        }
    }

    /// `+0x2E3C` is one field: the Lieutenants page's viewing card sets it, the accountant's Audit card reads and
    /// moves it (and the other way round).
    #[test]
    fn card_index_shared() {
        let Some((_, s)) = setup() else { return };
        let g = super::super::player_gang(&s);
        let Some(lt) = s.world.obj(g).child_list("t1f_a").iter().copied().find(|&l| sim::order_issue::plan_lines(&s.world, l).len() >= 2) else { return };
        let mut o = Organiser::new();
        o.view_open(&s, lt, 1);
        assert_eq!((o.card_index, o.ord.view), (1, Some(1)));
        // the Audit card's view takes the same index
        o.card_index = 0;
        o.view_step(&s, 1);
        assert_eq!(o.card_index, 1);
        o.audit_view(&s, 0);
        assert_eq!(o.card_index, 0);
    }
}
