// SPDX-License-Identifier: GPL-3.0-or-later
//! The Lieutenants page's Reports / Orders panel and the report rolodex in the original layout (run 25, piece C;
//! docs/systems/ui.md "Reports panel", re/notes/run25_clipboard_handover.md).
//!
//! `Org_draw_lieutenants_left` 0x46FD00 draws, beside the lieutenant card (member `+0x13C4` = 0x7AA7B0):
//! - the **Reports** button `+0x7CE` (337, 50) (zone 0x76, tooltip 145, state `+0x1461`) and **Orders** `+0x7DC`
//!   (306, 49) (zone 0x77, tooltip 146, state `+0x1462`); with no lieutenant both are drawn 1 / 2. The organiser
//!   opens with Reports on.
//! - with Reports on, the report tab column `+0x7EA` (307, 51) (list 2, file 0, bg 82, pressed 41, disabled 47,
//!   6 tabs, zones 0x2CF..0x2D4, tooltips 147..152: This Week's Orders, Last Week's Orders, Deaths and Desertion,
//!   Other Gangs, Prisoners, Recruit), states `+0x3AC4..+0x3AC9` (2 when the report is empty, set at
//!   `Organiser_open` from the counts of 0x4ACCB0 / 0x4ACD60 / 0x4ACDB0 / 0x4ACE70 / 0x4ACF30 / `+0x360C`), the
//!   open one pressed (`+0x14CC`). A second click on the open tab closes it (0x5E5E70).
//! - with Orders on, the category column `+0x7FA` (307, 51) (bg 83, pressed 53, disabled 57, 4 tabs, zones
//!   0x2D9..0x2DC, tooltips 153..156: Business, Personnel, Minor Crimes, Violent Crimes, `+0x14D8`) and on the right
//!   page the verb group of the category (`+0x13C8 + 0x11E + 0x10·cat`, (410, 51), file 2, zones 0x2E7..,
//!   tooltips 384..390 / 392..396 / 182..186 / 188..193, states `+0x3118 + 8·cat`). A verb starts the order
//!   placement (0x5B1B60(1)) with the job card overlay 0x4735E0; here it opens the front-end job card
//!   (orders.rs) on that order kind.
//!
//! The open report's **rolodex card** (organiser `+0x4644`; records of member `+0x13F0` = 0x7ACEE8): background
//! `+0x1AA` (43, 322) file 10 #0, Previous / Next Job Card `+0x1B0` / `+0x1BE` (zones 0xDF / 0xE0, states `+0x1463`
//! / `+0x1464`, 2 at the ends), Edit Order `+0x1CC` (zone 0xE1, state `+0x1465`, only This Week's Orders), Retry
//! Order `+0x1DA` (zone 0xE4, `+0x1468`), and either five text rows `+0x1F6 + 0x14·i` (84, 339 + ~17 i) — the job
//! card text of 0x6C8710 — or for a person (portrait `+0x4684`) the portrait at `+0x4D4` (65, 325), plate `+0x4D8`
//! file 1 #23, Close Rolodex `+0x1E8` (zone 0xE5, tooltip 234) and four rows `+0x524 + 0x14·i` (148, 337 + ~17 i).
//! Deaths and Other Gangs show the gang group `+0x13C8 + 0xEE` (410, 51) (Red / Green / Blue / Orange, zones
//! 0x2E7..0x2EA, states `+0x3ACA..`, 2 for a gang without entries, the chosen one `+0x14D0` pressed); Prisoners the
//! action group `+0x13C8 + 0x10E` (Interrogate, Assault, Kill, Release; not wired here).
//!
//! Report contents:
//! - **This Week's Orders** (0x4AD920): every lieutenant slot's plans `+0x200` in slot order, then the accountant's
//!   queue and the lawyer's jobs (run 35 N3, `this_week`; the accountant's cards all show his first order, bug GU12);
//!   the card of 0x6C8710 (person, order).
//! - **Last Week's Orders** (0x4ADB50): the report's kind-0 entries (`ReportFilter_select(0)`); card 0x6C8710
//!   (the entry's person `+0` by id, else a kind-1 entry's person; the entry's order copy), row 5 the result phrase
//!   (`LastWeekReport_phrase` 0x439B30) unless the result is not 1 and the entry has a list (then the second card
//!   0x4AEF30 shows the list item by item, run 35 N2); result 1 of a Raid (0x15) puts "%s taken" (`Money_format` of `+0x1C`) in row 4.
//! - **Deaths and Desertion** (0x4ADD10): the kind-1 entries of the chosen gang (`+0x84 & 0x1F`, 0x43A8F0; run 35 N2:
//!   also the living deserters, gang 0xF, whose old gang `+0x78` has that index `+0xF8`); rows first name, `"nickname"` for a
//!   hood class 0x1A..0x1F (0x712D30) else empty, surname, "(DEAD)" / "(DESERTED)" by the life bits of `+0x24`.
//! - **Other Gangs** (0x4ADFD0): the kind-2 entries whose person (`entry data +4` by id) is of the chosen gang
//!   (0x43AA00); the person rows (fourth row empty). Run 35 N3 (disassembly 0x4AE040..0x4AE338): an entry with an
//!   order copy (0x439F70: data `+8`'s first dword) shows the copy's job card text on the card (0x6C8710: rows
//!   `+0x1F6..`, its marks) and the person on the second card `+0x4645` (portrait `+0x4DE` = `+0x4680`, rows
//!   `+0x4E8 / +0x4FC / +0x510`); without one the person card and the entry's place (0x43AB10: entry `+0xD` / `+0xE`)
//!   with its building (0x411E80 / 0x5B0FA0) on layer 4, centred (0x5B79B0).
//! - **Prisoners** (0x4AE3A0): the gang's captive list `+0x17C` (`paths`, person `+4`); person rows, the fourth
//!   "(Released)" for `+0x55` = 1, "(Killed)" for 2 (run 35 J: the port had them the other way round; Release
//!   0x4A7CD0 sets 1, Kill 0x4A7D90 sets 2). The action group's states: Interrogate / Assault / Kill / Release 0;
//!   Assault 2 once the prisoner talked (`+0x08`); all 2 for a released / killed one (`+0x55`); Interrogate 2 once
//!   the record has its interrogation list (`+0x46C0[k]`). Run 35 N: the four actions are wired —
//!   **Interrogate** (0x4AFAD0, a UI action: nothing for a prisoner who has not talked; else the list of what he
//!   told, his record's people `+0xC` then positions `+0x2C`, kept per record while the organiser is open
//!   (0x4ACF30 from `Organiser_open_headers` 0x5FD8A0), and with entries the **second card** (`+0x4645`,
//!   0x4AF170): background `+0x44E`, a person's portrait `+0x4DE` and rows `+0x4E8 / +0x4FC / +0x510` (first name,
//!   `"nickname"` for a hood class, surname), a position's building name (vt `+0xF8`) in row `+0x470`, Previous /
//!   Next `+0x454` / `+0x462` (zones 0xE2 / 0xE3, 0x4AEBE0 / 0x4AE8D0; drawn and hit only when not 2: the first /
//!   last entry)); **Assault** (0x682980 -> `sim::captive_week::assault` with the best fists / intelligence of the
//!   lieutenant slots, then `Samples\ManAssault.wav` / `ManKillAssault.wav` when he died, the women's names
//!   `WomenAssault` / `WomenKillAssault` by `+0x28` bit 0); **Kill** (0x682BB0 -> `sim::captive_week::kill`, then
//!   `ManDie.wav` / `WomenDie.wav`). The game ships `Woman*.wav`, so the women's samples never play (bug GU2: the
//!   port asks for the original's names; `--fix-bug GU2` the shipped ones). The sample plays only while no earlier
//!   organiser sample is playing (`+0x33EC` = -1).
//! - **Recruit**: opens the Recruit page (0x418230).
//!
//! Map highlights (run 35 N2, `Organiser::rep_layers`): Last Week's card (0x6C8710), its list item and the
//! interrogation card's place (0x411E80 / 0x5B0FA0, centred by 0x5B79B0); not ported: This Week's / Deaths cards'.
//! Retry Order (0x4AF490
//! decides it, run 35 N; run 35 N2: Audit / lawyer orders in card modes 2 / 3, retry.rs). Release (0x682F60 -> 0x4A7CD0) is wired since run 35 J, the other prisoner actions since run 35 N.
//!
//! **Retry Order** (run 35 N; zone 0xE4, record `+0x1DA`, state `+0x1468`): on a Last Week's Orders card (0x4ADB50
//! sets the state from 0x4AF490: 0 = drawn and hit, 2 = not drawn). 0x4AF490 allows it when the entry's result is
//! not 1 (done), its order copy's kind is not 0xF (Recruit), its target (`+0x18`) if any is alive (`+0x24 &
//! 0x38000000` = 0) and found by its id, the copy's flag bit 0 is set (every report copy has it), the page shows a
//! lieutenant (`+0x158 + 0x214 * +0x13C`), and for Collect protection (7), Extort (0x12) and Intimidate (0x13)
//! without a target the entry has a list (`+0x4654`). 0x4AF560: the card's lieutenant `+0x2E28` = him, `+0x2E2C` =
//! 0, mode `+0x3170` 1 (Audit 0x24: 2, lawyer kinds 0x26..0x29: 3); Kill (0x1A) zeroes the entry's `+0x1C`; the
//! entry's flag bits 0x7C00 are cleared; the copy goes to `+0x3AD4` (target looked up again by id, flag bit 0
//! cleared) and 0x5B9A00 -> 0x5B9C00 gives it to the lieutenant as the job card's Confirm does
//! (`Organiser::card_give`). The area kinds first rebuild the copy's own area grid from the list's places (blocks
//! for 7, tiles with their building's vt `+0x70` marks for 0x12 / 0x13 without a target: run 35 N3, `retry_area`). Run 35 N2:
//! 0x5B9C00 takes a bomb for the card class `+0x2DD0` = 0x15 (Bomb) left by the last card opened or viewed
//! (`Organiser::card_class`), not by the retried order (bug GU9, `--fix-bug GU9`: by the kind); a give that worked
//! clears the entry's flag bit 0 (Retry disabled after it). Audit (0x24) / lawyer orders (0x26..0x29): retry.rs.

use super::{Btn, Organiser, Page};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec, TextRec};
use crate::session::Session;
use formats::save::report::{EntryData, ReportObject};
use sim::world::{ObjData, ObjId, Ref, World};
use std::sync::OnceLock;

/// Lieutenant member `+0x13C4` (800 set).
const LT: u32 = 0x7AA7B0;
/// Common member `+0x13C8`.
const COMMON: u32 = 0x7AB000;
/// Lawyer / rolodex member `+0x13F0`.
const ROLO: u32 = 0x7ACEE8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RepBtn {
    /// Reports (zone 0x76) / Orders (0x77).
    Reports,
    Orders,
    /// Report tab 0..5 (zones 0x2CF..0x2D4).
    Tab(u8),
    /// Order category 0..3 (zones 0x2D9..0x2DC).
    Cat(u8),
    /// Verb `i` of the open category (zones 0x2E7..).
    Verb(u8),
    /// The paper strip the verbs lie on (the group's background, zone 10): nothing happens, but it covers the map.
    VerbStrip,
    /// Gang 0..3 of Deaths / Other Gangs (zones 0x2E7..0x2EA).
    Gang(u8),
    Prev,
    Next,
    /// Edit Order (zone 0xE1, 0x4AEC50) of This Week's card in slot `+0x4640` at index `+0x463C`.
    Edit(u8, usize),
    /// Close Rolodex (zone 0xE5).
    Close,
    /// A prisoner action 0..3 (Interrogate, Assault, Kill, Release; zones 0x2E7..0x2EA on the release, 0x5E5E70:
    /// 0x4AFAD0, 0x682850, 0x682BB0, 0x682F60). Run 35 J: Release; run 35 N: the others.
    Prisoner(u8),
    /// The second card's Previous / Next (zones 0xE2 / 0xE3; 0x4AEBE0 / 0x4AE8D0 on the Prisoners report).
    Prev2,
    Next2,
    /// Retry Order (zone 0xE4, 0x4AF560) of Last Week's Orders entry `k`.
    Retry(usize),
}

/// One entry of a prisoner's interrogation list (0x4AFAD0: 8-byte pairs, a person or a tile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Told {
    Person(ObjId),
    /// A position of the record's `+0x2C` (its tile, `Map_tile_at`).
    Tile(i16, i16),
}

/// The interrogation lists `+0x46C0` / cursors `+0x46C4` / counts `+0x46C8` by captive record index, made by
/// Interrogate and kept while the organiser is open (`Organiser_open_headers` 0x5FD8A0 -> 0x4ACF30 starts them
/// empty).
#[derive(Debug, Clone, Default)]
pub(super) struct PrisonUi {
    pub lists: std::collections::BTreeMap<usize, (Vec<Told>, usize)>,
}

/// Which panel the column shows (`+0x1461` / `+0x1462`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Panel {
    #[default]
    Reports,
    Orders,
    /// Neither button on (`+0x1461` = 0, Orders 0 or disabled): the Accountant / Lawyer page entered again with
    /// Orders saved on while Orders is disabled now (0x414BA0 case 7 / 8 restore after 0x601020 / 0x6011B0, e.g.
    /// the accountant sacked with Orders on, another page, back). No tabs, no categories; Reports turns it back.
    Off,
}

#[derive(Debug, Clone, Default)]
pub(super) struct RepUi {
    pub panel: Panel,
    /// Open report tab (`+0x14CC`).
    pub tab: Option<u8>,
    /// Open order category (`+0x14D8` / `+0x14E0`).
    pub cat: Option<u8>,
    /// Gang of Deaths / Other Gangs (`+0x14D0`).
    pub gang: u8,
    /// Card index in the open report (`+0x463C` / `+0x464C` / `+0x4668 + 4·gang` / `+0x46B4`).
    pub cur: usize,
    /// Run 35 N2: Last Week's Orders' second card, the entry's list index (`+0x4650`, the report's `+0x328`; 0 for
    /// every card 0x4ADB50 draws).
    pub item: usize,
    /// Run 35 N4: a refused Retry Order's shrunken area (0x5B9C00) on Last Week's entry `k`: the selection
    /// `+0x2DF8` until the next card is drawn.
    pub shrunk: Option<(usize, Vec<(i32, i32)>)>,
}

/// The records used here.
pub struct Recs {
    pub reports: Pair<BtnRec>,
    pub orders: Pair<BtnRec>,
    pub tabs: Group,
    pub cats: Group,
    pub verbs: Vec<Group>,
    pub gangs: Group,
    pub prisoner: Group,
    pub bg: Pair<SprRec>,
    pub prev: Pair<BtnRec>,
    pub next: Pair<BtnRec>,
    pub edit: Pair<BtnRec>,
    pub close: Pair<BtnRec>,
    pub rows: Vec<Pair<TextRec>>,
    pub prows: Vec<Pair<TextRec>>,
    pub portrait: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    /// The second card (`+0x4645`): background `+0x44E`, Previous / Next `+0x454` / `+0x462`, the rows without a
    /// portrait `+0x470..+0x498`, with one `+0x4E8..+0x510`, the portrait `+0x4DE`.
    pub bg2: Pair<SprRec>,
    pub prev2: Pair<BtnRec>,
    pub next2: Pair<BtnRec>,
    pub rows2: Vec<Pair<TextRec>>,
    pub prows2: Vec<Pair<TextRec>>,
    pub portrait2: Pair<SprRec>,
    /// Retry Order `+0x1DA`.
    pub retry: Pair<BtnRec>,
}

impl Recs {
    pub fn load(exe: &[u8]) -> Option<Recs> {
        let b = |m, o| read(exe, m, o, BtnRec::parse);
        let s = |m, o| read(exe, m, o, SprRec::parse);
        let t = |o| read(exe, ROLO, o, TextRec::parse);
        Some(Recs {
            reports: b(LT, 0x7CE)?,
            orders: b(LT, 0x7DC)?,
            tabs: Group::load(exe, LT, 0x7EA)?,
            cats: Group::load(exe, LT, 0x7FA)?,
            verbs: (0..4).map(|c| Group::load(exe, COMMON, 0x11E + 0x10 * c)).collect::<Option<_>>()?,
            gangs: Group::load(exe, COMMON, 0xEE)?,
            prisoner: Group::load(exe, COMMON, 0x10E)?,
            bg: s(ROLO, 0x1AA)?,
            prev: b(ROLO, 0x1B0)?,
            next: b(ROLO, 0x1BE)?,
            edit: b(ROLO, 0x1CC)?,
            close: b(ROLO, 0x1E8)?,
            rows: (0..5).map(|i| t(0x1F6 + 0x14 * i)).collect::<Option<_>>()?,
            prows: (0..4).map(|i| t(0x524 + 0x14 * i)).collect::<Option<_>>()?,
            portrait: s(ROLO, 0x4D4)?,
            plate: s(ROLO, 0x4D8)?,
            bg2: s(ROLO, 0x44E)?,
            prev2: b(ROLO, 0x454)?,
            next2: b(ROLO, 0x462)?,
            rows2: (0..3).map(|i| t(0x470 + 0x14 * i)).collect::<Option<_>>()?,
            prows2: (0..3).map(|i| t(0x4E8 + 0x14 * i)).collect::<Option<_>>()?,
            portrait2: s(ROLO, 0x4DE)?,
            retry: b(ROLO, 0x1DA)?,
        })
    }
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

pub fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| org_art::exe().and_then(|e| Recs::load(&e))).as_ref()
}

/// The order kinds of each category's verbs (the tooltips 384..390, 392..396, 182..186, 188..193 by the order
/// names of 0x5AA9B0 / 0x5AAB40).
pub const VERB_KINDS: [&[u8]; 4] = [
    &[6, 9, 2, 7, 5, 0x1F, 8],
    &[1, 0xE, 0xC, 0xF, 0],
    &[0x11, 0x13, 0x12, 0x15, 0x14],
    &[0x1B, 0x18, 0x1C, 0x19, 0x1A, 0x17],
];

/// `0x5AAB40`: order kind → job card class.
pub fn card_class(kind: u8) -> u8 {
    match kind {
        0 | 0x1E => 0xC,
        1 => 8,
        2 => 3,
        5 => 5,
        6 => 1,
        7 => 4,
        8 => 7,
        9 => 2,
        0xC => 10,
        0xE => 9,
        0xF => 0xB,
        0x11 => 0xD,
        0x12 => 0xF,
        0x13 => 0xE,
        0x14 => 0x11,
        0x15 => 0x10,
        0x17 => 0x17,
        0x18 => 0x13,
        0x19 => 0x15,
        0x1A => 0x16,
        0x1B => 0x12,
        0x1C => 0x14,
        0x1F => 6,
        0x24 => 0x18,
        0x26 => 0x1A,
        0x27 => 0x1B,
        0x28 => 0x1C,
        0x29 => 0x19,
        0x2A => 0x1E,
        0x2B => 0x1D,
        _ => 0,
    }
}

/// `0x5AA9B0`: the job card's name of a class.
pub fn class_name(c: u8) -> &'static str {
    match c {
        1 => formats::tables::ui_text::exe(0x7A3E94),
        2 => formats::tables::ui_text::exe(0x7A3EC8),
        3 => formats::tables::ui_text::exe(0x7A3ED8),
        4 => formats::tables::ui_text::exe(0x7A3EA4),
        5 => formats::tables::ui_text::exe(0x7A3E80),
        6 => "Export",
        7 => "Donate",
        8 => formats::tables::ui_text::exe(0x7A3F08),
        9 => "Patrol",
        10 => "Explore",
        0xB => "Recruit",
        0xC => "Go to",
        0xD => "Bribe",
        0xE => formats::tables::ui_text::exe(0x7A3F28),
        0xF => "Extort",
        0x10 => "Raid",
        0x11 => "Kidnap",
        0x12 => formats::tables::ui_text::exe(0x7A3F64),
        0x13 => "Assault",
        0x14 => "Torch",
        0x15 => "Bomb",
        0x16 => "Kill",
        0x17 => "Ambush",
        0x18 => "Audit",
        0x19 => "Bribe",
        0x1A => formats::tables::ui_text::exe(0x7A3F88),
        0x1B => formats::tables::ui_text::exe(0x7A3F98),
        0x1C => formats::tables::ui_text::exe(0x7A3FB4),
        0x1D => formats::tables::ui_text::exe(0x7A3FC4),
        0x1E => formats::tables::ui_text::exe(0x7A3FA4),
        _ => "NOTHING",
    }
}

/// The order fields the job card text reads (the order at route `+4`, or a report's copy of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderView {
    /// `+0xC` order kind.
    pub kind: u8,
    /// `+0x1C` money.
    pub money: i32,
    /// `+0x18` target person.
    pub target: Option<ObjId>,
    /// `+0x10` / `+0x12` the order's tile (the card's mark and, for classes 0x10 / 0x12 / 0x14 / 0x15, the
    /// building name row); `None` when the caller has none.
    pub pos: Option<(i32, i32)>,
    /// `+0x20` (class 0xB: the recruit's person type, 0x5BB570), `+0x44` / `+0x45` (class 2: the business group and
    /// type, 0x541D20).
    pub b_20: u8,
    pub b_44: u8,
    pub b_45: u8,
}

/// 0x6C8710's building name of classes 0x10 / 0x12 / 0x14 / 0x15 (run 49 f4): the text record of game list `+0x25EC`
/// keyed `x << 16 | y` (0x6689F0, the record's first string), else tile virtual `+0xF8` (0x5268E0,
/// [`sim::news::tile_name`]), printed "%s" into row 3 (`+0x21E`).
fn building_name(w: &World, x: i32, y: i32) -> String {
    let key = ((x as u32) << 16) | (y as u32 & 0xFFFF);
    if let Some(s) = w.values.texts.iter().find(|t| t.f_0 == key).and_then(|t| t.texts.0.first()) {
        let b = &s.0;
        return b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].iter().map(|&c| char::from(c)).collect();
    }
    sim::news::tile_name(w, x, y)
}

/// 0x5BB570's first string (the recruit order's person type `+0x20`); its second string (the hood's skill, by
/// the argument 4 = " (Stealth)") is not used by the job card.
pub(super) fn recruit_text(ty: u8) -> &'static str {
    match ty {
        0x1A => formats::tables::ui_text::exe(0x7A42C8),
        0x1B => formats::tables::ui_text::exe(0x7A42E0),
        0x1D => formats::tables::ui_text::exe(0x7A423C),
        _ => "",
    }
}

/// "%s %s" (virtual `+0x70(0xF)`, `+0x74(0xF)`) of a person, or "" when it has no name.
fn full_name(w: &World, id: ObjId) -> String {
    crate::names::person(w, id).unwrap_or_default()
}

/// The five rows of the job card (`0x6C8710`, rows `+0x1F6..+0x246` of `+0x13F0`): "%s %s" of the gangster,
/// "Order: %s", then by class: 1 "Cost $%i"; 2 the business type name (0x541D20(`+0x45`, `+0x44`),
/// [`super::bizcard::type_name`]) and "Cost $%i" (row 4); 7 / 0xD / 0x19 the target "%s %s" and "With $%i" (row 4);
/// 0xE (with a target), 0x11, 0x13, 0x16, 0x18 the target; 0x10, 0x12, 0x14, 0x15 the building name at the order's
/// tile ([`building_name`]); 5 "Level: ..." of the organiser's **current** Adjust protection level `+0x313C`
/// (`level`, strings 0x7BD150..), not the order's, so every class-5 card shows the level last set in the organiser
/// (bug GU13, run 49 f5); 0xB the recruit kind ([`recruit_text`], 0x5BB570(`+0x20`, 4)); 0xC formats "Go to %s" but
/// never sets a row (original). The fifth row stays empty.
pub fn job_card_rows(w: &World, who: ObjId, o: &OrderView, level: i32) -> [String; 5] {
    let class = card_class(o.kind);
    let mut r: [String; 5] = Default::default();
    r[0] = full_name(w, who);
    if o.kind == sim::block_survey::ORDER && sim::block_survey::enabled(w) {
        r[1] = "Evaluate block".into();
        if let Some((x, y)) = o.pos {
            r[2] = format!("Block {}, {}", x / 5 + 1, y / 5 + 1);
        }
        return r;
    }
    r[1] = format!("Order: {}", class_name(class));
    let target = o.target.map(|t| full_name(w, t)).unwrap_or_default();
    match class {
        1 => r[2] = format!("Cost ${}", o.money),
        2 => {
            r[2] = super::bizcard::type_name(w, i32::from(o.b_45), o.b_44);
            r[3] = format!("Cost ${}", o.money);
        }
        7 | 0xD | 0x19 => {
            r[2] = match o.pos {
                Some((x, y)) if class == 7 && o.target.is_none() && super::targets::civic_donation(w, x, y) => building_name(w, x, y),
                _ => target,
            };
            r[3] = format!("With ${}", o.money);
        }
        0xE | 0x11 | 0x13 | 0x16 | 0x18 if o.target.is_some() => r[2] = target,
        5 => {
            // bug GU13: the organiser's current level, not the order's (`--fix-bug GU13`: the order's `+0x1C`)
            let level = if crate::fixes::global().has("GU13") { o.money } else { level };
            if let Some(t) = super::cardsel::level_row(level) {
                r[2] = t.into();
            }
        }
        // 0x5BB570(`+0x20`, 4): the accountant recruit (0x1A) / the lawyer recruit (0x1B) / the hood recruit
        // (0x1D); other types give a null string (row left empty)
        0xB => r[2] = recruit_text(o.b_20).into(),
        0x10 | 0x12 | 0x14 | 0x15 => {
            if let Some((x, y)) = o.pos {
                r[2] = building_name(w, x, y);
            }
        }
        _ => {}
    }
    r
}

/// One card of an open report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The job card rows (5) or a person's rows (4).
    pub rows: Vec<String>,
    /// The person card's portrait.
    pub person: Option<ObjId>,
    /// This Week's Orders: the card's slot `+0x4640` (0..7 lieutenant, 8 accountant, 9 lawyer) and its index in
    /// the slot `+0x463C` (Edit Order, 0x4AEC50).
    pub edit: Option<(u8, usize)>,
}

/// The player's lieutenants in slot order (`t1f_a`, then `t1f_b`, 8 slots).
pub fn lt_slots(w: &World, g: ObjId) -> Vec<ObjId> {
    let go = w.obj(g);
    go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().take(8).collect()
}

/// One This Week's Orders card: the card's person (row 0), its slot `+0x4640` (0..7 the lieutenant slots, 8 the
/// accountant, 9 the lawyer) and index in the slot `+0x463C` (Edit Order, 0x4AEC50), the order (kind / money /
/// target) and its tile `+0x10` and area `+0x24` (for 0x6C8710's marks).
#[derive(Clone)]
pub struct TwCard {
    pub who: ObjId,
    pub slot: u8,
    pub idx: usize,
    pub view: OrderView,
    pub pos: (i32, i32),
    pub grid: formats::save::objects::BitGrid,
}

/// This Week's Orders (0x4AD920, counts 0x4ACCB0 `+0x4610[10]`): the lieutenant slots' plans `+0x200` (slots
/// 0..7), then (run 35 N3) slot 8 the accountant's queue `+0x88` (count 0x569220) and slot 9 the lawyer's jobs `+0xF0`
/// (count `+0xFC`, job `+0x463C` by 0x4B0930). For slot 8 0x4AD920 takes `OrderQueue_first` (disassembly
/// 0x4ADA4C..0x4ADA62) whatever the card index, so every accountant card shows his first queued order (bug GU12;
/// `--fix-bug GU12`: the card's own order).
pub fn this_week(w: &World, g: ObjId) -> Vec<TwCard> {
    let mut v = vec![];
    for (slot, l) in lt_slots(w, g).into_iter().enumerate() {
        let ObjData::T1F(f) = &w.obj(l).data else { continue };
        for (idx, (p, pl)) in sim::order_issue::plan_lines(w, l).into_iter().zip(&f.plans_a).enumerate() {
            let h = &pl.head;
            // run 35 N4: 0x4AD920 hands 0x6C8710 the plan's person `+0x58` (row 0), not the slot's lieutenant
            // (0x6C8710 reads its vtable unconditionally: always set; the lieutenant if the link is lost)
            let who = sim::plans::world::plan_link(w, l, "plans_a.+0x58", idx).unwrap_or(l);
            v.push(TwCard {
                who,
                slot: slot as u8,
                idx,
                view: OrderView {
                    kind: p.kind,
                    money: p.money,
                    target: p.target,
                    pos: Some((i32::from(h.pos_14.x), i32::from(h.pos_14.y))),
                    b_20: h.f_24,
                    b_44: h.f_48,
                    b_45: h.f_49,
                },
                pos: (i32::from(h.pos_14.x), i32::from(h.pos_14.y)),
                grid: h.grid_28.clone(),
            });
        }
    }
    let go = w.obj(g);
    let card = |who: ObjId, slot: u8, idx: usize, h: &formats::save::objects::person::RouteHead, target: Option<ObjId>| TwCard {
        who,
        slot,
        idx,
        view: OrderView {
            kind: h.f_10,
            money: h.f_20.0 as i32,
            target,
            pos: Some((i32::from(h.pos_14.x), i32::from(h.pos_14.y))),
            b_20: h.f_24,
            b_44: h.f_48,
            b_45: h.f_49,
        },
        pos: (i32::from(h.pos_14.x), i32::from(h.pos_14.y)),
        grid: h.grid_28.clone(),
    };
    let link = |o: ObjId, field: &str, k: usize| w.obj(o).links.iter().find(|l| l.field == field && l.at[0] == k as u32).and_then(|l| l.target.obj());
    if let Some(&a) = go.child_list("t1a").first() {
        if let Some(hb) = w.obj(a).data.hood_base() {
            let fix = crate::fixes::global().has("GU12");
            for i in 0..hb.routes.len() {
                let j = if fix { i } else { 0 };
                v.push(card(a, 8, i, &hb.routes[j].head, link(a, "routes_88.+0x1C", j)));
            }
        }
    }
    if let Some(&l) = go.child_list("t1b").first() {
        if let ObjData::T1B(p) = &w.obj(l).data {
            for (i, it) in p.items.iter().enumerate() {
                v.push(card(l, 9, i, &it.head, link(l, "items", i)));
            }
        }
    }
    v
}

/// The person of report entry `k` stored through the `report.+8` link, else by its id `+0` (`0x664E30`).
fn entry_person(w: &World, k: usize, id: u32) -> Option<ObjId> {
    w.game_links
        .iter()
        .find(|l| l.field == "report.+8" && l.at[0] == k as u32)
        .and_then(|l| l.target.obj())
        .or_else(|| w.lookup(id))
}

/// A person of the report by game id (`0x439D80`): the object with that id, else the person of a kind-1 entry
/// with that id.
fn report_person(w: &World, id: u32) -> Option<ObjId> {
    w.lookup(id).or_else(|| {
        let k = w.game.report.entries.iter().position(|e| e.kind == 1 && e.v0 == id)?;
        entry_person(w, k, id)
    })
}

/// The gang slot `+0x84 & 0x1F` of a person (0xFF without a hood part).
fn gang_slot(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or(0xFF, |h| (h.flags & 0x1F) as u8)
}

/// The place of report entry `k` (0x439EC0: entry bytes `+0xD` / `+0xE`, the `d` / `e` of every data kind).
fn entry_place(w: &World, k: usize) -> Option<(i32, i32)> {
    let (d, e) = match &w.game.report.entries.get(k)?.data {
        EntryData::WithList { d, e, .. } | EntryData::Plain { d, e } | EntryData::OptObject { d, e, .. } | EntryData::Value { d, e, .. } => (*d, *e),
        EntryData::Object { d, e, .. } | EntryData::Kind6 { d, e, .. } | EntryData::Byte8 { d, e, .. } | EntryData::Kind13 { d, e, .. } => (*d, *e),
        _ => return None,
    };
    Some((i32::from(d), i32::from(e)))
}

/// Run 35 N3: the order copy of an Other Gangs entry (kind 2, 0x439F70).
fn other_copy(w: &World, k: usize) -> Option<&ReportObject> {
    match &w.game.report.entries.get(k)?.data {
        EntryData::OptObject { object, .. } => object.as_ref(),
        _ => None,
    }
}

/// Report entries of `kind` in list order.
fn entries(w: &World, kind: u32) -> Vec<usize> {
    (0..w.game.report.entries.len()).filter(|&k| w.game.report.entries[k].kind == kind).collect()
}

/// Deaths and Desertion of gang slot `gang` (0x43A8F0): kind-1 entries whose person is of that gang.
pub fn deaths(w: &World, gang: u8) -> Vec<(usize, ObjId)> {
    entries(w, 1)
        .into_iter()
        .filter_map(|k| entry_person(w, k, w.game.report.entries[k].v0).map(|p| (k, p)))
        .filter(|&(_, p)| gang_slot(w, p) == gang || deserter_of(w, p) == Some(gang))
        .collect()
}

/// Run 35 N2: 0x43A8F0's second test: a person without a gang (`+0x84 & 0x1F` = 0xF) whose old gang `+0x78` (kept by
/// `Hood_release`, actions.rs) has index `gang` (`+0xF8`), while alive (`+0x24 & 0x38000000` = 0): a deserter.
fn deserter_of(w: &World, p: ObjId) -> Option<u8> {
    if gang_slot(w, p) != 0xF || w.obj(p).data.life_state().unwrap_or(0) != 0 {
        return None;
    }
    let old = w.obj(p).links.iter().find(|l| l.field == "+0x78" && l.at == [0; 3]).and_then(|l| l.target.obj())?;
    matches!(w.obj(old).data, ObjData::Gang(_)).then(|| sim::actions::gang_index(w, old))
}

/// Other Gangs of gang slot `gang` (0x43AA00): kind-2 entries whose seen person (data `+4`, by id) is of it.
pub fn others(w: &World, gang: u8) -> Vec<(usize, ObjId)> {
    entries(w, 2)
        .into_iter()
        .filter_map(|k| match &w.game.report.entries[k].data {
            EntryData::OptObject { v4, .. } => w.lookup(*v4).map(|p| (k, p)),
            _ => None,
        })
        .filter(|&(_, p)| gang_slot(w, p) == gang)
        .collect()
}

/// The Prisoners report's cards (the records with a person) as (record index in `+0x17C`, done: `+0x55` != 0).
fn prisoner_records(w: &World, g: ObjId) -> Vec<(usize, bool)> {
    prisoners(w, g).into_iter().enumerate().filter_map(|(k, (p, st))| p.map(|_| (k, st != 0))).collect()
}

/// Prisoners: the gang's captive list `+0x17C` (person `paths.+0x4`, state `+0x55`).
pub fn prisoners(w: &World, g: ObjId) -> Vec<(Option<ObjId>, u8)> {
    let o = w.obj(g);
    let ObjData::Gang(d) = &o.data else { return vec![] };
    d.paths
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let who = o.links.iter().find(|l| l.field == "paths.+0x4" && l.at[0] == k as u32).and_then(|l| l.target.obj());
            (who, p.f_55)
        })
        .collect()
}

/// Record `k`'s `+0x08` (the prisoner talked, `Captive_talk` 0x4A7A10).
fn prisoner_talked(w: &World, g: ObjId, k: usize) -> bool {
    matches!(&w.obj(g).data, ObjData::Gang(d) if d.paths.get(k).is_some_and(|p| p.f_08 != 0))
}

/// What 0x4AFAD0 lists for record `k`: its people `+0xC` (in list order), then its positions `+0x2C`.
fn told(w: &World, g: ObjId, k: usize) -> Vec<Told> {
    let o = w.obj(g);
    let mut people: Vec<(u32, ObjId)> =
        o.links.iter().filter(|l| l.field == "paths.+0xC" && l.at[0] == k as u32).filter_map(|l| l.target.obj().map(|p| (l.at[1], p))).collect();
    people.sort_by_key(|x| x.0);
    let mut v: Vec<Told> = people.into_iter().map(|(_, p)| Told::Person(p)).collect();
    if let ObjData::Gang(d) = &o.data {
        if let Some(r) = d.paths.get(k) {
            v.extend(r.points.iter().map(|p| Told::Tile(p.x, p.y)));
        }
    }
    v
}

/// The second card's three rows of an interrogation entry (0x4AF170): a person's first name (vt `+0x70(0xF)`),
/// `"nickname"` for a hood class (else empty) and surname (vt `+0x74(0xF)`); a tile's building name (vt `+0xF8`)
/// and two empty rows.
fn told_rows(w: &World, me: usize, t: Told) -> Vec<String> {
    match t {
        Told::Person(p) => person_rows(w, p, "")[..3].to_vec(),
        Told::Tile(x, y) => vec![super::clipboard::building_name_at(w, me, i32::from(x), i32::from(y)), String::new(), String::new()],
    }
}

/// The person rows of 0x4ADD10 / 0x4ADFD0 / 0x4AE3A0: first name, `"nickname"` for a hood class (0x712D30) or
/// empty, surname, `status`.
fn person_rows(w: &World, id: ObjId, status: &str) -> Vec<String> {
    let hood = w.obj(id).data.actor().is_some_and(|a| (0x1A..=0x1F).contains(&a.base.kind));
    let (first, nick, last) = match crate::names::parts(w, id) {
        Some((f, n, l)) => (f.to_string(), n.to_string(), l.to_string()),
        None => {
            let n = full_name(w, id);
            let (f, l) = n.split_once(' ').map_or((n.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
            (f, String::new(), l)
        }
    };
    vec![first, if hood { format!("\"{nick}\"") } else { String::new() }, last, status.to_string()]
}

/// The result phrase of a kind-0 entry (`0x439B30`): results 0..3, 8..10 the phrase itself, 4 the phrase 12,
/// 5 / 0xB the phrase with the name of the entry's list person (the report's index `+0x328`, clamped to count − 1;
/// no list: "A DEAD MAN"), 6 / 7 with the entry's person. Run 49 f5: the index matters only on the second card
/// ([`last_week_list`] sets it); the first card shows a 5 / 0xB phrase only with an empty list (else it is a list
/// card with row 5 empty), so `items.first()` (None) is exact there.
pub(crate) fn phrase(w: &World, result: u32, person: Option<ObjId>, item_person: Option<ObjId>) -> String {
    let ph = |i: usize| -> String {
        w.game.report.phrases.as_ref().and_then(|p| p.get(i)).map(|b| String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or(&[])).into_owned()).unwrap_or_default()
    };
    let fill = |fmt: String, name: String| if fmt.contains("%s") { fmt.replacen("%s", &name, 1) } else { fmt };
    match result {
        0..=3 | 8..=10 => ph(result as usize),
        4 => ph(12),
        // run 35 N2: a person with `+0x28` bit 7 (set by the Collect protection / Extort reports for a shopkeeper,
        // gang_member_week.md) gets phrase 2 (`+0x3FC`) instead
        5 | 0xB => match item_person {
            Some(p) if bit_28_7(w, p) => fill(ph(2), full_name(w, p)),
            Some(p) => fill(ph(result as usize), full_name(w, p)),
            None => fill(ph(result as usize), formats::tables::ui_text::exe(0x79AEDC).to_string()),
        },
        6 | 7 => fill(ph(result as usize), person.map(|p| full_name(w, p)).unwrap_or_default()),
        _ => String::new(),
    }
}

/// An actor's `+0x28` bit 7 (saved bit-field byte 10, the byte before the sex byte; frontend.md).
pub(crate) fn bit_28_7(w: &World, p: ObjId) -> bool {
    let (sex, _) = sim::new_game::sex_group_index(w.layout);
    w.obj(p).data.actor().and_then(|a| a.bits_24.0.get(sex.wrapping_sub(1)).copied()).is_some_and(|b| b & 1 != 0)
}

/// Last Week's Orders' second card (0x4AEEF0 / 0x4ADB50): entry `k`'s result list when the result is not 1 and
/// the list is not empty, as (list length, the phrase of item `i`: 0x439B30 with the report's `+0x328` = `i`,
/// clamped to the last item).
pub fn last_week_list(w: &World, k: usize, i: usize) -> Option<(usize, String)> {
    let e = w.game.report.entries.get(k)?;
    let EntryData::WithList { v4, items, .. } = &e.data else { return None };
    if *v4 == 1 || items.is_empty() {
        return None;
    }
    let it = &items[i.min(items.len() - 1)];
    let person = report_person(w, u32::from_le_bytes([it[0], it[1], it[2], it[3]]));
    Some((items.len(), phrase(w, *v4, report_person(w, e.v0), person)))
}

/// The report object's target person `+0x18` (the entry's `report.object` link).
fn object_target(w: &World, k: usize) -> Option<ObjId> {
    w.game_links.iter().find(|l| l.field == "report.object" && l.at[0] == k as u32).and_then(|l| match l.target {
        Ref::To(o) => Some(o),
        _ => None,
    })
}

fn object_view(o: &ReportObject, target: Option<ObjId>) -> OrderView {
    OrderView {
        kind: o.b_c,
        money: o.v_1c as i32,
        target,
        pos: Some((i32::from(o.rec_10.a as i16), i32::from(o.rec_10.b as i16))),
        b_20: o.b_20,
        b_44: o.b_44,
        b_45: o.b_45,
    }
}

/// The person (0x439D80) and the order copy (0x439DE0) of kind-0 report entry `k`, as the job card text reads them.
pub(crate) fn entry_view(w: &World, k: usize) -> (Option<ObjId>, OrderView) {
    let e = &w.game.report.entries[k];
    let view = match &e.data {
        EntryData::WithList { object, .. } => object_view(object, object_target(w, k)),
        _ => OrderView { kind: 0, money: 0, target: None, pos: None, b_20: 0, b_44: 0, b_45: 0 },
    };
    (report_person(w, e.v0), view)
}

/// Last Week's Orders: the kind-0 entries with an order copy, in card order (for the tests of retry.rs).
#[cfg(test)]
pub(super) fn last_week_entries(w: &World) -> Vec<usize> {
    last_week(w)
}

/// Last Week's Orders: the kind-0 entries with an order copy, in card order.
fn last_week(w: &World) -> Vec<usize> {
    entries(w, 0).into_iter().filter(|&k| matches!(w.game.report.entries[k].data, EntryData::WithList { .. })).collect()
}

/// The report copy's target `+0x18` looked up again by its id (`Game_object_by_id`).
fn retry_target(w: &World, k: usize) -> Option<ObjId> {
    object_target(w, k).and_then(|t| w.obj(t).data.game_id()).and_then(|id| w.lookup(id))
}

/// `0x4AF490`: may Last Week's Orders entry `k` be given again to lieutenant `lt` (see the module doc)? Run 35 N2:
/// also an Audit (0x24) or a lawyer order (0x26..0x29): 0x4AF490 has no test for them (0x4AF560 gives them in card
/// modes 2 / 3).
pub fn retry_ok(w: &World, k: usize, lt: Option<ObjId>) -> bool {
    let Some(e) = w.game.report.entries.get(k) else { return false };
    let EntryData::WithList { object: o, v4, items, .. } = &e.data else { return false };
    if *v4 == 1 || o.b_c == 0xF || lt.is_none() {
        return false;
    }
    let target = object_target(w, k);
    if let Some(t) = target {
        if w.obj(t).data.life_state().unwrap_or(0) != 0 || retry_target(w, k).is_none() {
            return false;
        }
    }
    if sim::orders::OrderFlags::from_saved(o.flags).0 & 1 == 0 {
        return false;
    }
    !((matches!(o.b_c, 7 | 0x12) || (o.b_c == 0x13 && target.is_none())) && items.is_empty())
}

/// `0x4AF560` up to the give: the entry's own copy loses its money for a Kill (0x1A) and its flag bits 0x7C00; the
/// job card's order (`+0x3AD4`) is that copy with the target looked up again by id and flag bit 0 cleared, a new
/// order serial (0x5B9C00's fresh head) and no second person (`+0x2E2C` = 0).
pub fn retry_card(w: &mut World, k: usize) -> Option<sim::plans::world::OrderCard> {
    let target = retry_target(w, k);
    retry_area(w, k);
    let EntryData::WithList { object: o, .. } = &mut w.game.report.entries.get_mut(k)?.data else { return None };
    if o.b_c == 0x1A {
        o.v_1c = 0;
    }
    let flags = sim::orders::OrderFlags::from_saved(o.flags).0 & !0x7C00;
    o.flags = sim::tick::people::order_flags_to_saved(flags);
    let pos = |r: &formats::save::report::Rec6| sim::behaviour::Pos { x: r.a as i16, y: r.b as i16, sx: r.c as i8, sy: r.d as i8 };
    let mut c = sim::plans::world::OrderCard::new(o.b_c);
    c.men = o.b_d;
    c.money = o.v_1c as i32;
    c.f_24 = o.b_20;
    c.f_48 = o.b_44;
    c.f_49 = o.b_45;
    c.pos = pos(&o.rec_10);
    c.pos_4a = pos(&o.rec_46);
    let a = &o.bitmaps[0];
    if a.firsts != 0 {
        c.area = Some(formats::save::objects::BitGrid { w: a.firsts, h: a.lasts, data: a.bytes.clone().into() });
    }
    c.flags = flags & !1;
    c.target = target;
    if c.kind == 6 {
        c.money = sim::tick::order_business::booked_premises_price(w, c.pos.x, c.pos.y, c.money);
    }
    Some(c)
}

/// Run 35 N3, `0x4AF560` cases 7 / 0x12 / 0x13 (Intimidate only without a target, the copy's `+0x18`): the entry's
/// own area grid (copy `+0x24`, `BitGrid_clear` 0x411F40: `w * h / 8` bytes) is rebuilt from its result list (the
/// report cursor `+0x328` stepped over `+0x4654` items by 0x43A6C0, each item's tile bytes 4 / 5 read by 0x439E30,
/// then the cursor put back to `+0x4650`): Collect protection (7) sets the item's block `(x / 5, y / 5)`
/// (`BitGrid_set` 0x411E80), Extort / Intimidate the tile itself and its building's tiles (tile vt `+0x70` =
/// 0x528660 into the same grid, `law_card::building_vt70`). The copy keeps the new grid (0x567220 copies it to the
/// job card's order). The map selection `+0x2DF8` is not touched (the Pos the cases build is a local, 0x40253B).
pub fn retry_area(w: &mut World, k: usize) {
    let tgt = object_target(w, k);
    let Some(EntryData::WithList { object: o, items, .. }) = w.game.report.entries.get(k).map(|e| &e.data) else { return };
    let kind = o.b_c;
    if !(kind == 7 || kind == 0x12 || (kind == 0x13 && tgt.is_none())) {
        return;
    }
    let (gw, gh) = (o.bitmaps[0].firsts as i32, o.bitmaps[0].lasts as i32);
    let mut set: Vec<(i32, i32)> = vec![];
    for it in items.iter() {
        let (x, y) = (i32::from(it[4]), i32::from(it[5]));
        if kind == 7 {
            set.push((x / 5, y / 5));
        } else {
            set.push((x, y));
            set.extend(super::law_card::building_vt70(w, x, y));
        }
    }
    let Some(EntryData::WithList { object: o, .. }) = w.game.report.entries.get_mut(k).map(|e| &mut e.data) else { return };
    let a = &mut o.bitmaps[0];
    let n = ((gw * gh) >> 3).max(0) as usize;
    for b in a.bytes.iter_mut().take(n) {
        *b = 0;
    }
    for (x, y) in set {
        if (0..gw).contains(&x) && (0..gh).contains(&y) {
            let i = (x + y * gw) as usize;
            if let Some(b) = a.bytes.get_mut(i >> 3) {
                *b |= 0x80 >> (i & 7);
            }
        }
    }
}

/// Run 35 N2, `0x4AF560` for the card modes 2 (Audit) / 3 (lawyer kinds): the head 0x5B9C00 gives, the entry's copy
/// read as an order head (both are written by 0x566C60, field for field) with a fresh serial (0x5B9C00's new head
/// 0x566900(0, 1)), flag bits 0x7C00 cleared on the entry's copy too and bit 0 on the head; the target looked up
/// again by id.
pub fn retry_head(w: &mut World, k: usize, next_order_id: &mut i16) -> Option<(formats::save::objects::person::RouteHead, Option<ObjId>)> {
    let target = retry_target(w, k);
    let EntryData::WithList { object: o, .. } = &mut w.game.report.entries.get_mut(k)?.data else { return None };
    let flags = sim::orders::OrderFlags::from_saved(o.flags).0 & !0x7C00;
    o.flags = sim::tick::people::order_flags_to_saved(flags);
    let grid = |a: &formats::save::names_used::PairBitmap| formats::save::objects::BitGrid { w: a.firsts, h: a.lasts, data: a.bytes.clone().into() };
    let mut h = sim::tick::people::new_order(next_order_id);
    let pos = |r: &formats::save::report::Rec6, p: &formats::save::objects::Pos| {
        let mut p = p.clone();
        p.x = r.a as i16;
        p.y = r.b as i16;
        p.f_4 = r.c;
        p.f_5 = r.d;
        p
    };
    h.bits_0c = sim::tick::people::order_flags_to_saved(flags & !1);
    h.f_08 = o.w_4 as i16;
    h.f_10 = o.b_c;
    h.f_11 = o.b_d;
    h.f_20 = formats::save::objects::Wide(o.v_1c);
    h.f_24 = o.b_20;
    h.f_49 = o.b_45;
    h.f_48 = o.b_44;
    h.f_12 = o.b_e;
    h.grid_28 = grid(&o.bitmaps[0]);
    h.grid_38 = grid(&o.bitmaps[1]);
    h.pos_14 = pos(&o.rec_10, &h.pos_14);
    h.pos_4a = pos(&o.rec_46, &h.pos_4a);
    Some((h, target))
}

/// 0x5B9C00's tail after a give that worked with the placement off (`+0x2DCC` = 0) and the rolodex card shown
/// (`+0x4644`): the entry's flag bit 0 cleared, so 0x4AF490 disables its Retry Order (`+0x1468` = 2).
pub fn retry_done(w: &mut World, k: usize) {
    if let Some(EntryData::WithList { object: o, .. }) = w.game.report.entries.get_mut(k).map(|e| &mut e.data) {
        let flags = sim::orders::OrderFlags::from_saved(o.flags).0 & !1;
        o.flags = sim::tick::people::order_flags_to_saved(flags);
    }
}

/// The cards of report tab `tab` (gang slot `gang` for Deaths / Other Gangs).
pub fn cards(w: &World, g: ObjId, tab: u8, gang: u8, level: i32) -> Vec<Card> {
    match tab {
        0 => this_week(w, g)
            .into_iter()
            .map(|c| Card { rows: job_card_rows(w, c.who, &c.view, level).to_vec(), person: None, edit: Some((c.slot, c.idx)) })
            .collect(),
        1 => entries(w, 0)
            .into_iter()
            .filter_map(|k| {
                let e = &w.game.report.entries[k];
                let EntryData::WithList { object, v4, items, .. } = &e.data else { return None };
                let who = report_person(w, e.v0);
                let mut rows = job_card_rows(w, who.unwrap_or(sim::world::ObjId(0)), &object_view(object, object_target(w, k)), level);
                if who.is_none() {
                    rows[0].clear();
                }
                let list_card = *v4 != 1 && !items.is_empty();
                let item_person = items.first().and_then(|it| report_person(w, u32::from_le_bytes([it[0], it[1], it[2], it[3]])));
                rows[4] = if list_card { String::new() } else { phrase(w, *v4, who, item_person) };
                if *v4 == 1 && object.b_c == 0x15 {
                    rows[3] = format!("{} taken", sim::building_window::text::money(object.v_1c as i32));
                }
                Some(Card { rows: rows.to_vec(), person: None, edit: None })
            })
            .collect(),
        2 => deaths(w, gang)
            .into_iter()
            .map(|(_, p)| {
                let alive = w.obj(p).data.life_state().is_some_and(|s| s == 0) && !w.is_removed(p);
                Card { rows: person_rows(w, p, if alive { formats::tables::ui_text::exe(0x79C1C8) } else { "(DEAD)" }), person: Some(p), edit: None }
            })
            .collect(),
        3 => others(w, gang)
            .into_iter()
            .map(|(k, p)| match other_copy(w, k) {
                // 0x4ADFD0 with an order copy: 0x6C8710(person, copy) on the card, the person on the second card
                Some(o) => Card { rows: job_card_rows(w, p, &object_view(o, object_target(w, k)), level).to_vec(), person: None, edit: None },
                None => Card { rows: person_rows(w, p, ""), person: Some(p), edit: None },
            })
            .collect(),
        4 => prisoners(w, g)
            .into_iter()
            .filter_map(|(p, st)| {
                let p = p?;
                // 0x4AE3A0: 1 = released (0x4A7CD0), 2 = killed (0x4A7D90)
                let status = match st {
                    1 => formats::tables::ui_text::exe(0x79C210),
                    2 => formats::tables::ui_text::exe(0x79C204),
                    _ => "",
                };
                Some(Card { rows: person_rows(w, p, status), person: Some(p), edit: None })
            })
            .collect(),
        _ => vec![],
    }
}

/// Counts of the six report tabs (`Organiser_open` 0x5FC8F0 disables a tab with count 0): this week's plans,
/// kind-0 entries, deaths (all gangs), other gangs (all gangs), prisoners, recruit candidates (`+0x27C`).
pub fn tab_counts(w: &World, g: ObjId) -> [usize; 6] {
    [
        this_week(w, g).len(),
        entries(w, 0).len(),
        (0..4).map(|k| deaths(w, k).len()).sum(),
        (0..4).map(|k| others(w, k).len()).sum(),
        prisoners(w, g).len(),
        w.obj(g).child_list("any").len(),
    ]
}

/// The sample of a prisoner action (0x682980 / 0x682BB0, `Snd_play_wav_file` 0x7301E0): Assault
/// `Samples\ManAssault.wav`, `ManKillAssault.wav` when the victim died (`+0x24 & 0x38000000`), Kill `ManDie.wav`;
/// for a woman (`+0x28` bit 0) the original's `Women...` names, which the game does not ship (`Woman...`): bug GU2,
/// silent unless `--fix-bug GU2`.
pub fn prisoner_sample(assault: bool, died: bool, female: bool) -> String {
    let what = match (assault, died) {
        (true, false) => "Assault",
        (true, true) => "KillAssault",
        (false, _) => "Die",
    };
    let who = match (female, crate::fixes::global().has("GU2")) {
        (false, _) => "Man",
        (true, false) => "Women",
        (true, true) => "Woman",
    };
    format!("Samples/{who}{what}.wav")
}

impl Organiser {
    fn rep_gang(s: &Session) -> ObjId {
        sim::actions::gang_of_player(&s.world, s.player())
    }

    /// The column beside the card (Lieutenants page, with a lieutenant on the card): the report tabs or the
    /// order categories (drawn before the mode group `+0x828`, 0x46FD00), then the Reports / Orders buttons.
    pub(super) fn rep_draw_column(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let g = Self::rep_gang(s);
        let reports = self.rep.panel == Panel::Reports;
        if reports {
            let counts = tab_counts(w, g);
            if self.rep.tab.is_some_and(|t| counts[usize::from(t)] == 0) {
                self.rep.tab = None;
            }
            let states: Vec<u8> = (0..6u8).map(|i| if counts[usize::from(i)] == 0 { 2 } else { u8::from(self.rep.tab == Some(i) || (i == 5 && self.page == Page::Recruit && !self.rec_tab_off)) }).collect();
            let boxes = org_rec::draw_group(f, oa, &r.tabs, &states, ox, oy);
            for (i, b) in boxes.into_iter().enumerate() {
                if states[i] != 2 {
                    self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Tab(i as u8))));
                }
            }
        } else {
            let states: Vec<u8> = (0..4).map(|i| u8::from(self.rep.cat == Some(i))).collect();
            let boxes = org_rec::draw_group(f, oa, &r.cats, &states, ox, oy);
            for (i, b) in boxes.into_iter().enumerate() {
                self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Cat(i as u8))));
            }
        }
        for (b, on, what) in [(r.reports, reports, RepBtn::Reports), (r.orders, !reports, RepBtn::Orders)] {
            let bx = org_rec::draw_btn(f, oa, b, u8::from(on), ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(what)));
        }
    }

    /// The Lieutenants page with no lieutenant (0x46FD00, slot `+0x158` = 0): the report tab column (Reports on;
    /// [`Self::rep_draw_column`]'s tabs), or with `buttons` Reports `+0x7CE` in state 1 and Orders `+0x7DC` in state
    /// 2 (drawn after the rolodex; the disabled Orders takes no click).
    pub(super) fn rep_draw_column_none(&mut self, f: &mut Frame, s: &Session, buttons: bool) {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        if buttons {
            let bx = org_rec::draw_btn(f, oa, r.reports, 1, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Reports)));
            org_rec::draw_btn(f, oa, r.orders, 2, ox, oy);
            return;
        }
        if self.rep.panel != Panel::Reports {
            return;
        }
        let w = &s.world;
        let counts = tab_counts(w, Self::rep_gang(s));
        if self.rep.tab.is_some_and(|t| counts[usize::from(t)] == 0) {
            self.rep.tab = None;
        }
        let states: Vec<u8> = (0..6u8).map(|i| if counts[usize::from(i)] == 0 { 2 } else { u8::from(self.rep.tab == Some(i)) }).collect();
        let boxes = org_rec::draw_group(f, oa, &r.tabs, &states, ox, oy);
        for (i, b) in boxes.into_iter().enumerate() {
            if states[i] != 2 {
                self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Tab(i as u8))));
            }
        }
    }

    /// The open report's rolodex card (drawn after the mode group `+0x828`, over it, as in 0x46FD00). Returns true
    /// when a card is shown (it takes the place of the skills / squad panel).
    pub(super) fn rep_draw(&mut self, f: &mut Frame, art: &Art, s: &Session) -> bool {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return false };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let g = Self::rep_gang(s);
        if self.rep.panel != Panel::Reports {
            return false;
        }
        let Some(tab) = self.rep.tab.filter(|&t| t < 5) else { return false };
        let cards = cards(w, g, tab, self.rep.gang, self.prot_level);
        if cards.is_empty() {
            return false;
        }
        self.rep.cur = self.rep.cur.min(cards.len() - 1);
        let card = &cards[self.rep.cur];
        org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        let ends = [self.rep.cur == 0, self.rep.cur + 1 >= cards.len()];
        for ((b, end), what) in [r.prev, r.next].into_iter().zip(ends).zip([RepBtn::Prev, RepBtn::Next]) {
            let bx = org_rec::draw_btn_b4(f, oa, b, if end { 2 } else { 0 }, ox, oy);
            if !end {
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(what)));
            }
        }
        let prev_ink = art.ink.get();
        let rows = match card.person {
            Some(p) => {
                let (px, py) = r.portrait.at(f, ox, oy);
                self.faces.draw_kept(f, &oa.rgb, w, p, px, py);
                org_rec::draw_spr(f, oa, r.plate, 0, ox, oy);
                let bx = org_rec::draw_btn_b4(f, oa, r.close, 0, ox, oy);
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Close)));
                &r.prows
            }
            None => {
                // Edit Order `+0x1465`: 0x4AD920 sets it 0 for every slot (the other reports 2)
                if let Some((slot, idx)) = card.edit {
                    let bx = org_rec::draw_btn_b4(f, oa, r.edit, 0, ox, oy);
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Edit(slot, idx))));
                }
                // Retry Order (`+0x1468` from 0x4AF490, drawn only when not 2)
                if tab == 1 {
                    if let Some(&k) = last_week(w).get(self.rep.cur).filter(|&&k| retry_ok(w, k, self.lt)) {
                        let bx = org_rec::draw_btn_b4(f, oa, r.retry, 0, ox, oy);
                        self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Retry(k))));
                    }
                }
                &r.rows
            }
        };
        for (rec, t) in rows.iter().zip(&card.rows) {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, t);
        }
        // run 35 N2: Last Week's Orders' second card (`+0x4645`, 0x4AEF30): the entry's result list, one item at a
        // time: its phrase word-wrapped (0x6A3910 by the width of `+0x470`) over the rows `+0x470 / +0x484 /
        // +0x498`, Previous / Next (`+0x1466` / `+0x1467`, zones 0xE2 / 0xE3: 0x4AEBE0 / 0x4AE8D0 step `+0x4650`
        // and the report's `+0x328`). The map highlight of the item's tile: `rep_layers`.
        if tab == 1 {
            let k = last_week(w).get(self.rep.cur).copied();
            if let Some((n, text)) = k.and_then(|k| last_week_list(w, k, self.rep.item)) {
                self.rep.item = self.rep.item.min(n - 1);
                org_rec::draw_spr(f, oa, r.bg2, 0, ox, oy);
                let lines = crate::gfx::flow_lines(art, &text, r.rows2[0].r800.w);
                for (i, rec) in r.rows2.iter().enumerate() {
                    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                    let (x, y) = rec.at(f, ox, oy);
                    f.text(art, x, y, lines.get(i).map_or("", |l| l.as_str()));
                }
                if self.rep.item > 0 {
                    let bx = org_rec::draw_btn_b4(f, oa, r.prev2, 0, ox, oy);
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Prev2)));
                }
                if self.rep.item + 1 < n {
                    let bx = org_rec::draw_btn_b4(f, oa, r.next2, 0, ox, oy);
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Next2)));
                }
            }
        }
        // run 35 N3: Other Gangs' second card (`+0x4645` = 1, 0x4ADFD0 with an order copy): the seen person's portrait
        // `+0x4DE` and rows `+0x4E8 / +0x4FC / +0x510` (first name, `"nickname"` for a hood class, surname); no
        // Previous / Next: the second card's draw 0x46FD00 shows `+0x1466` / `+0x1467` (0x470284) only on report tabs
        // `+0x14CC` 1 and 4 (Last Week, Prisoners), so none here
        if tab == 3 {
            if let Some(&(_, p)) = others(w, self.rep.gang).get(self.rep.cur).filter(|&&(k, _)| other_copy(w, k).is_some()) {
                org_rec::draw_spr(f, oa, r.bg2, 0, ox, oy);
                let (px, py) = r.portrait2.at(f, ox, oy);
                self.faces.draw_kept(f, &oa.rgb, w, p, px, py);
                for (rec, t) in r.prows2.iter().zip(person_rows(w, p, "")) {
                    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                    let (x, y) = rec.at(f, ox, oy);
                    f.text(art, x, y, &t);
                }
            }
        }
        // the Prisoners report's second card (`+0x4645`, 0x4AF170): the current record's interrogation list
        if tab == 4 {
            let rec = prisoner_records(w, g).get(self.rep.cur).map(|r| r.0);
            // run 35 N2, bug GU10: a prisoner who talked but told nothing has an empty list (0x4AFAD0 allocates
            // it, count 0, and shows no card), yet 0x4AE3A0 tests only the list pointer and calls 0x4AF170 on
            // every redraw of his card, which reads entry 0 past the empty array (undefined memory in the
            // original). The port draws the empty second card there (no rows, Previous / Next off: `+0x1466` /
            // `+0x1467` = 2); `--fix-bug GU10` draws none.
            if rec.and_then(|k| self.prison.lists.get(&k)).is_some_and(|l| l.0.is_empty()) && !crate::fixes::global().has("GU10") {
                org_rec::draw_spr(f, oa, r.bg2, 0, ox, oy);
            }
            if let Some((list, at)) = rec.and_then(|k| self.prison.lists.get(&k)).filter(|l| !l.0.is_empty()) {
                let at = (*at).min(list.len() - 1);
                let entry = list[at];
                org_rec::draw_spr(f, oa, r.bg2, 0, ox, oy);
                let rows2 = match entry {
                    Told::Person(p) => {
                        let (px, py) = r.portrait2.at(f, ox, oy);
                        self.faces.draw_kept(f, &oa.rgb, w, p, px, py);
                        &r.prows2
                    }
                    Told::Tile(..) => &r.rows2,
                };
                for (rec, t) in rows2.iter().zip(told_rows(w, s.player(), entry)) {
                    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                    let (x, y) = rec.at(f, ox, oy);
                    f.text(art, x, y, &t);
                }
                // Previous `+0x1466` = 2 on the first entry, Next `+0x1467` = 2 on the last; drawn only when not 2
                if at > 0 {
                    let bx = org_rec::draw_btn_b4(f, oa, r.prev2, 0, ox, oy);
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Prev2)));
                }
                if at + 1 < list.len() {
                    let bx = org_rec::draw_btn_b4(f, oa, r.next2, 0, ox, oy);
                    self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Rep(RepBtn::Next2)));
                }
            }
        }
        art.ink.set(prev_ink);
        true
    }

    /// The right-page groups (gang buttons of Deaths / Other Gangs, prisoner actions, order verbs), drawn after the
    /// right page.
    pub(super) fn rep_draw_right(&mut self, f: &mut Frame, _art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        if self.rep.panel == Panel::Orders {
            let Some(c) = self.rep.cat else { return };
            let g = &r.verbs[usize::from(c)];
            // the verbs' states `+0x3118 + 8 · cat` of 0x5AB220 (targets.rs): a disabled verb is drawn so and not hit
            let states = self.targets_for(s).verb_states()[usize::from(c).min(3)];
            let boxes = org_rec::draw_group(f, oa, g, &states, ox, oy);
            // the strip over the map's left side takes the mouse where it is painted (measured in the original on the
            // 800 and 640 sets: its whole height, between and around the verbs)
            let strip = Btn::Rep(RepBtn::VerbStrip);
            let (rec, small) = (if f.small { g.rec.r640 } else { g.rec.r800 }, f.small);
            if let Some(sp) = oa.sprite(rec.file, u16::from(rec.bg)) {
                let (x, y) = (rec.x + i32::from(sp.x), rec.y + i32::from(sp.y));
                let (w, h) = (i32::from(sp.w), i32::from(sp.h));
                let v = org_rec::virt_640;
                if small {
                    self.buttons.push((v(x), v(y), v(x + w) - v(x), v(y + h) - v(y), strip));
                } else {
                    self.buttons.push((ox + x, oy + y, w, h, strip));
                    self.pic_px.push((strip, rec.file, u16::from(rec.bg), ox + rec.x, oy + rec.y));
                }
            }
            if self.skill_tips {
                for (&kind, &rect) in VERB_KINDS[usize::from(c)].iter().zip(&boxes) {
                    crate::order_skills::Topic::Order(kind).zone(f, rect);
                }
            }
            for (i, b) in boxes.iter().enumerate() {
                if states.get(i).copied().unwrap_or(0) != 2 {
                    self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Verb(i as u8))));
                }
            }
            return;
        }
        match self.rep.tab {
            Some(t @ (2 | 3)) => {
                let n = |k: u8| if t == 2 { deaths(w, k).len() } else { others(w, k).len() };
                let gangs = super::colour_gangs(w);
                let states = gangs.map(|g| match g {
                    Some(k) if n(k) > 0 => u8::from(k == self.rep.gang),
                    _ => 2,
                });
                let boxes = org_rec::draw_group(f, oa, &r.gangs, &states, ox, oy);
                for (i, b) in boxes.into_iter().enumerate() {
                    if let Some(k) = gangs[i].filter(|_| states[i] != 2) {
                        self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Gang(k))));
                    }
                }
            }
            Some(4) => {
                // 0x4AE3A0: all four disabled for a killed / released prisoner (`+0x55`), Assault once he talked
                // (`+0x08`), Interrogate once the record has its interrogation list (`+0x46C0[k]`)
                let g = Self::rep_gang(s);
                let states = match prisoner_records(w, g).get(self.rep.cur).copied() {
                    None | Some((_, true)) => [2; 4],
                    Some((k, false)) => {
                        let st = |off: bool| if off { 2 } else { 0 };
                        [st(self.prison.lists.contains_key(&k)), st(prisoner_talked(w, g, k)), 0, 0]
                    }
                };
                let boxes = org_rec::draw_group(f, oa, &r.prisoner, &states, ox, oy);
                for (i, b) in boxes.into_iter().enumerate() {
                    if states.get(i) == Some(&0) {
                        self.buttons.push((b.0, b.1, b.2, b.3, Btn::Rep(RepBtn::Prisoner(i as u8))));
                    }
                }
            }
            _ => {}
        }
    }

    /// The map marks of the open report card: the selection grid `+0x2DF8`, sent to the map windows as layer 4
    /// (message (9, 4)). Run 35 N2 / N3:
    /// - This Week's (0x4AD920) and Last Week's (0x4ADB50) cards: 0x6C8710's places of the order (its tile / area /
    ///   target with its building, `lawyer::order_marks`; run 35 N3: the disassembly shows `+0x2DF8` and layer 4 in
    ///   every case, N2 had layer 2);
    /// - Last Week's second card (0x4AEF30, called after 0x6C8710): the grid cleared again and the item's tile `+0xC +
    ///   8 i` bytes 4 / 5 with its building (0x411E80 / 0x5B0FA0), when the list has an item (0x439E30);
    /// - Deaths and Desertion (0x4ADD10 tail, 0x4ADF0F..0x4ADFB9): the entry's tile (entry `+0xD`, `+0xE`, 0x439EC0)
    ///   alone, no building; its -1 tests compare zero-extended bytes (never true), 0xFF / 0xFF drops out by
    ///   `BitGrid_set`'s bounds;
    /// - Other Gangs (0x4ADFD0): an order copy's 0x6C8710 places, else the entry's place (0x43AB10) with its building;
    /// - the Prisoners report's second card (0x4AF170) a told position with its building.
    /// This Week's accountant / lawyer cards (slots 8 / 9, run 35 N3) the same way.
    pub(super) fn rep_layers(&self, w: &World) -> Option<Vec<(i32, i32)>> {
        if self.rep.panel != Panel::Reports {
            return None;
        }
        let me = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
        let g = w.gangs.get(me)?.boss;
        match self.rep.tab? {
            0 => {
                let c = this_week(w, g).into_iter().nth(self.rep.cur)?;
                Some(super::lawyer::order_marks(w, me, c.view.kind, c.pos, &c.grid, c.view.target))
            }
            1 => {
                let &k = last_week(w).get(self.rep.cur)?;
                if let Some((sk, cells)) = self.rep.shrunk.as_ref().filter(|(sk, _)| *sk == k) {
                    let _ = sk;
                    return Some(cells.clone());
                }
                Some(match &w.game.report.entries[k].data {
                    EntryData::WithList { v4, items, .. } if *v4 != 1 && !items.is_empty() => {
                        let it = &items[self.rep.item.min(items.len() - 1)];
                        super::law_card::building_tiles(w, i32::from(it[4]), i32::from(it[5]))
                    }
                    _ => super::lawyer::crime_marks(w, me, k),
                })
            }
            2 => {
                let &(k, _) = deaths(w, self.rep.gang).get(self.rep.cur)?;
                let (x, y) = entry_place(w, k)?;
                let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
                Some(if x < tw && y < th { vec![(x, y)] } else { vec![] })
            }
            3 => {
                let &(k, _) = others(w, self.rep.gang).get(self.rep.cur)?;
                Some(match other_copy(w, k) {
                    Some(o) => {
                        let b = &o.bitmaps[0];
                        let grid = formats::save::objects::BitGrid { w: b.firsts, h: b.lasts, data: b.bytes.clone().into() };
                        let at = (i32::from(o.rec_10.a as i16), i32::from(o.rec_10.b as i16));
                        super::lawyer::order_marks(w, me, o.b_c, at, &grid, object_target(w, k))
                    }
                    None => {
                        let (x, y) = entry_place(w, k)?;
                        let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
                        if x < tw && y < th {
                            super::law_card::building_tiles(w, x, y)
                        } else {
                            vec![]
                        }
                    }
                })
            }
            4 => {
                let k = prisoner_records(w, g).get(self.rep.cur)?.0;
                let (list, at) = self.prison.lists.get(&k)?;
                match list.get((*at).min(list.len().saturating_sub(1)))? {
                    Told::Tile(x, y) => Some(super::law_card::building_tiles(w, i32::from(*x), i32::from(*y))),
                    Told::Person(_) => None,
                }
            }
            _ => None,
        }
    }

    /// 0x5B79B0 after a card that marks the selection grid `+0x2DF8` (0x6C8710, 0x4AEF30, 0x4ADD10, 0x4AF170): the open map window
    /// centres on the marked tiles' mean (the City Plan on its block corner, `(x / 5) * 0x1E0`, mode 4; else the
    /// Rooftop window on the tile corner, `x * 0x60`, mode 3), as the clipboard rows do (accountant.rs).
    fn rep_centre(&mut self, w: &World) {
        let Some(l4) = self.rep_layers(w) else { return };
        self.centre_cells(w, &l4);
    }

    /// 0x5B79B0 on the given marked tiles (the report cards above, the job card's viewing mode 0x5B3440).
    pub(super) fn centre_cells(&mut self, w: &World, l4: &[(i32, i32)]) {
        let n = l4.len() as i32;
        if n == 0 {
            return;
        }
        let (sx, sy) = l4.iter().fold((0, 0), |a, m| (a.0 + m.0, a.1 + m.1));
        let (tx, ty) = (sx / n, sy / n);
        // run 35 N4: the right page's City Plan not open yet (just switched to by 0x5B6CE0, the old window still
        // up until the frame ends): the new window opens on the map point, so the centre goes there
        if self.acc.view.is_none() && self.page == Page::Lieutenants && self.lt_right() == 2 {
            self.ltmap.centre = Some(((tx / 5) * 480, (ty / 5) * 480));
            return;
        }
        if let Some(v) = self.acc.view.as_mut() {
            v.centre((tx / 5) * crate::plan::BLOCK, (ty / 5) * crate::plan::BLOCK, w);
        } else if let Some(r) = self.ltmap.roof.as_mut() {
            r.centre_on(tx * 0x60, ty * 0x60, 3, crate::street_balloons::now_ms());
        }
    }

    pub(super) fn rep_click(&mut self, s: &mut Session, b: RepBtn) {
        // any other card action draws a card again (0x6C8710 / 0x4AEF30 remake `+0x2DF8`)
        if !matches!(b, RepBtn::Retry(_)) {
            self.rep.shrunk = None;
        }
        self.rep_click_inner(s, b);
        // run 35 N4: Other Gangs' card without an order copy but with a place (0x4ADFD0 -> 0x5B6CE0
        // `Org_report_map_windows`): `Organiser_set_pages(0, 2)` (left pages 2 / 4: (2, 2)), the City Plan on the
        // right page before the place is marked and centred
        if self.rep.tab == Some(3) && self.page == Page::Lieutenants && matches!(b, RepBtn::Tab(3) | RepBtn::Gang(_) | RepBtn::Prev | RepBtn::Next) {
            let w = &s.world;
            if let Some(&(k, _)) = others(w, self.rep.gang).get(self.rep.cur) {
                if other_copy(w, k).is_none() && entry_place(w, k).is_some() {
                    self.pool_on = false;
                    self.set_lt_right(2);
                }
            }
        }
        if matches!(b, RepBtn::Tab(0..=4) | RepBtn::Gang(_) | RepBtn::Prev | RepBtn::Next | RepBtn::Prev2 | RepBtn::Next2 | RepBtn::Prisoner(0)) {
            self.rep_centre(&s.world);
        }
    }

    #[cfg(test)]
    pub(crate) fn monkey_edit_first_plan(&mut self, s: &mut Session, lt: ObjId) -> bool {
        let g = Self::rep_gang(s);
        let Some(slot) = lt_slots(&s.world, g)
            .iter()
            .position(|&id| id == lt)
            .map(|i| i as u8)
        else {
            return false;
        };
        let Some(card) = this_week(&s.world, g).into_iter().find(|c| c.slot == slot) else {
            return false;
        };
        self.rep_edit(s, card.slot, card.idx);
        self.ord.open && self.ord.view.is_none() && self.ord.edit_of.is_some()
    }

    /// Edit Order on This Week's card (zone 0xE1 released, 0x4AEC50): the card's page by its slot `+0x4640`
    /// (`Organiser_set_pages` 0x414BA0: slots 0..7 (0, 2) with the slot as the shown lieutenant `+0x13C`, 8 the
    /// accountant (7, 2), 9 the lawyer (8, 2)), the rolodex closed (0x416EB0, Reports off, tab / category -1),
    /// the skills panel (0x417390(1)), Orders on, the placement started (0x5B1B60(1)), the card's order shown
    /// (`Org_jobcard_view` 0x5B3440(0, order): a lieutenant's plan `+0x463C`, the accountant's **first** order
    /// (`OrderQueue_first`, as bug GU12), the lawyer's job `+0x463C`) and at once `Org_jobcard_edit` 0x5B5340: the
    /// plan's id `+0x68` (a new-order card replacing it), -1 for the accountant (his queue cleared, a new Audit card),
    /// the job's handle `+0x50` (the job removed, a new card of its class). 0x5B3440(0, order) shows the order it is
    /// given and leaves the card index `+0x2E3C` as it was (run 35 N5): the port views by index, so the index is put
    /// back afterwards (only a later Previous / Next sees it).
    pub(super) fn rep_edit(&mut self, s: &mut Session, slot: u8, idx: usize) {
        // 0x4AEC50 commits the team name box first (0x687030(1), teamname.rs)
        self.team_commit(s);
        let keep = self.card_index;
        self.rep_edit_inner(s, slot, idx);
        self.card_index = keep;
    }

    fn rep_edit_inner(&mut self, s: &mut Session, slot: u8, idx: usize) {
        let g = Self::rep_gang(s);
        self.clip.open = false;
        match slot {
            0..=7 => {
                let Some(&lt) = lt_slots(&s.world, g).get(usize::from(slot)) else { return };
                self.page = Page::Lieutenants;
                self.pool_on = false;
                self.set_lt_right(2);
                self.sel = Some(lt);
                self.lt = Some(lt);
                self.group = super::Group::Squad(lt);
                // `Org_report_edit_order` 0x4AEC50: 0x416EB0, 0x417390(1) on the new slot (the mode `+0x45F9` stays)
                self.show_skills(s);
                self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                self.view_open(s, lt, idx);
                self.view_edit(s);
            }
            8 => {
                if super::accountant::accountant(s).is_none() {
                    return;
                }
                if self.page != Page::Accountant {
                    self.page = Page::Accountant;
                    self.acc_enter(s);
                }
                self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                self.acc.card = None;
                if sim::block_survey::enabled(&s.world) {
                    self.audit_view(s, idx);
                }
                self.audit_edit(s);
            }
            9 => {
                if super::lawyer::lawyer(s).is_none() {
                    return;
                }
                if self.page != Page::Lawyer {
                    self.page = Page::Lawyer;
                    self.law_enter(s);
                }
                self.law_close_tab();
                self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                let law = super::lawyer::lawyer(s).unwrap();
                let handle = sim::order_issue::lawyer_jobs(&s.world, law).get(idx).map(|j| j.handle);
                self.law_view(s, handle, idx);
                self.law_edit(s);
            }
            _ => {}
        }
    }

    fn rep_click_inner(&mut self, s: &mut Session, b: RepBtn) {
        let w = &s.world;
        match b {
            // 0x5E5E70 case 0x76 (Reports not on yet): 0x5B1B60(0) closes the order placement (the job card, and
            // with it the clipboard) before the reports column comes back (run 34: the card stayed open).
            RepBtn::Reports => {
                if self.rep.panel != Panel::Reports {
                    self.rep = RepUi::default();
                    self.ord_click(s, super::orders::OrdBtn::Open(false));
                }
            }
            RepBtn::Orders => {
                if self.rep.panel != Panel::Orders {
                    self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                    // 0x5E5E70 case 0x77: with the hood list shown (right page 5 / 6) `Organiser_set_pages(0, 2)`,
                    // the City Plan on the right page (ltmap.rs)
                    if self.page == Page::Lieutenants && self.pool_on {
                        self.pool_on = false;
                        self.set_lt_right(2);
                    }
                    // run 78 h: from the Recruit page too (right page 6): the Lieutenants page with the City Plan
                    // (before, the port stayed on the Recruit page with the order categories)
                    if self.page == Page::Recruit {
                        self.page = Page::Lieutenants;
                        self.set_lt_right(2);
                    }
                    // 0x417780(1): the squad panel, no hood card or skills panel (`+0x1453` = 0)
                    self.show_squad(s);
                    self.skills_btn = 0;
                    // ... then `+0x1462` = 1 and `Org_jobcard_view` 0x5B3440(-1, 0): the job card in viewing mode on
                    // the lieutenant's plan `+0x2E3C` (Previous / Next / Edit Order); without plans the placement
                    // closes (0x5B1B60(0)). Owner play-test 2026-11-15 B6: the port showed nothing here.
                    if self.page == Page::Lieutenants {
                        if let Some(lt) = self.card_lt(s) {
                            self.view_open(s, lt, self.card_index);
                        }
                    }
                }
            }

            // tab 5 again on the Recruit page (0x5E5E70: `+0x14CC` = 5 -> set_pages(0, 1)): back to the Lieutenants page
            RepBtn::Tab(5) if self.page == Page::Recruit && !self.rec_tab_off => self.page = Page::Lieutenants,
            // run 78 h: the tab released on the Recruit page (`+0x14CC` = -1, a squad row or the squad panel): 0x416EB0
            // (the candidate goes), `+0x14CC` = 5 and 0x418230: the first category with candidates, but set_pages(0, 6)
            // on right page 6 neither leaves nor enters it, so no refill: the cards stay the old category's (GU27;
            // `--fix-bug GU27`: refilled)
            RepBtn::Tab(5) if self.page == Page::Recruit => {
                if self.sel.is_some_and(|c| self.is_candidate(s, c)) {
                    self.sel = None;
                }
                self.rec_pay = false;
                self.rec_tab_off = false;
                let first = super::rec_first_cat(s);
                let fill = self.rec_fill.unwrap_or(self.rec_cat);
                self.rec_fill = (fill != first && !crate::fixes::global().has("GU27")).then_some(fill);
                self.rec_cat = first;
            }
            RepBtn::Tab(t) if self.rep.tab == Some(t) => self.rep.tab = None,
            // `Org_recruit_first_cat` 0x418230: the first category with candidates, then set_pages(0, 6) (run 78 h:
            // before, the category of the last visit)
            RepBtn::Tab(5) => {
                self.rep.tab = None;
                self.page = Page::Recruit;
                self.rec_cat = super::rec_first_cat(s);
            }
            RepBtn::Tab(t) => {
                // another tab from the Recruit page: its rolodex on the Lieutenants page
                if self.page == Page::Recruit {
                    self.page = Page::Lieutenants;
                }
                self.rep.tab = Some(t);
                self.rep.cur = 0;
                self.rep.item = 0;
                // Deaths / Other Gangs start on the first gang with entries.
                let n = |k: u8| if t == 2 { deaths(w, k).len() } else { others(w, k).len() };
                self.rep.gang = if matches!(t, 2 | 3) {
                    super::colour_gangs(w).into_iter().flatten().find(|&k| n(k) > 0).unwrap_or(0)
                } else { 0 };
            }
            RepBtn::Cat(c) => self.rep.cat = Some(c),
            RepBtn::VerbStrip => {}
            RepBtn::Verb(i) => {
                if let Some(&kind) = self.rep.cat.and_then(|c| VERB_KINDS[usize::from(c)].get(usize::from(i))) {
                    self.ord_open_kind(s, kind);
                    // 0x5B1D70: the card's selection on the map windows (cardsel.rs)
                    self.card_open(s, kind, None);
                    // 0x5E5E70 (zones 0x2E7..0x2F1): with right page 5 `Organiser_set_pages(0, 2)`
                    if self.page == Page::Lieutenants && self.pool_on {
                        self.pool_on = false;
                        self.set_lt_right(2);
                    }
                }
            }
            RepBtn::Gang(k) => {
                self.rep.gang = k;
                self.rep.cur = 0;
            }
            // 0x4AE960 / 0x4AE7xx: the card again (0x4ADB50 starts its list at 0, 0x43A380 the report's `+0x328`)
            RepBtn::Prev => {
                self.rep.cur = self.rep.cur.saturating_sub(1);
                self.rep.item = 0;
            }
            RepBtn::Next => {
                self.rep.cur += 1;
                self.rep.item = 0;
            }
            RepBtn::Edit(slot, idx) => self.rep_edit(s, slot, idx),
            RepBtn::Close => self.rep.tab = None,
            // Release (0x682F60): the shown prisoner's record, then the card again (0x4AE3A0)
            RepBtn::Prisoner(3) => {
                let g = Self::rep_gang(s);
                if let Some(&(k, false)) = prisoner_records(&s.world, g).get(self.rep.cur) {
                    crate::organiser::net(crate::multiplayer::commands::Org::Captive { index: k as u16, op: crate::multiplayer::commands::Captive::Release });
                    sim::captive_week::release(&mut s.world, g, k);
                }
            }
            // Interrogate (0x4AFAD0): a prisoner who talked gets his list (once); with entries the second card
            RepBtn::Prisoner(0) => {
                let g = Self::rep_gang(s);
                if let Some(&(k, false)) = prisoner_records(&s.world, g).get(self.rep.cur) {
                    if !self.prison.lists.contains_key(&k) && prisoner_talked(&s.world, g, k) {
                        self.prison.lists.insert(k, (told(&s.world, g, k), 0));
                    }
                }
            }
            // Assault (0x682850 -> 0x682980) / Kill (0x682BB0)
            RepBtn::Prisoner(a @ (1 | 2)) => {
                let g = Self::rep_gang(s);
                let Some(&(k, false)) = prisoner_records(&s.world, g).get(self.rep.cur) else { return };
                let Some(v) = prisoners(&s.world, g)[k].0 else { return };
                crate::organiser::net(crate::multiplayer::commands::Org::Captive { index: k as u16, op: if a == 1 { crate::multiplayer::commands::Captive::Assault } else { crate::multiplayer::commands::Captive::Kill } });
                let out = if a == 1 {
                    let (fists, intel) = sim::captive_week::assault_values(&s.world, &lt_slots(&s.world, g));
                    sim::captive_week::assault(&mut s.world, g, k, fists, intel)
                } else {
                    sim::captive_week::kill(&mut s.world, g, k)
                };
                if let Some(out) = out {
                    let female = s.world.obj(v).data.actor().and_then(|x| sim::new_game::sex_and_group(s.world.layout, x)).is_some_and(|(x, _)| x & 1 != 0);
                    self.sample = Some(prisoner_sample(a == 1, out.killed, female));
                }
            }
            RepBtn::Prisoner(_) => {}
            // Retry Order (0x4AF560 -> 0x5B9A00 -> 0x5B9C00): the order again for the page's lieutenant (mode 1),
            // run 35 N2: an Audit to the accountant (mode 2), a lawyer order to the lawyer (mode 3)
            RepBtn::Retry(k) => {
                let Some(lt) = self.lt.filter(|_| retry_ok(&s.world, k, self.lt)) else { return };
                let kind = match &s.world.game.report.entries[k].data {
                    EntryData::WithList { object, .. } => object.b_c,
                    _ => return,
                };
                if kind == 0x24 || (0x26..=0x29).contains(&kind) {
                    self.retry_staff(s, k, kind != 0x24);
                    return;
                }
                // 0x5B9C00 takes a bomb by the card class `+0x2DD0` left by the last card opened or viewed
                // (bug GU9; `--fix-bug GU9`: by the retried order's kind, as a card's own Confirm)
                let bomb = (!crate::fixes::global().has("GU9")).then_some(self.card_class == 0x15);
                crate::organiser::net(crate::multiplayer::commands::Org::Retry { lt: lt.0, entry: k as u16, bomb });
                if let Some(card) = retry_card(&mut s.world, k) {
                    let g = Self::rep_gang(s);
                    self.card_give_bomb(s, g, lt, card, bomb, Some(k));
                }
            }
            // 0x4AEBE0 / 0x4AE8D0 (tab 1): Last Week's list index -1 / +1 (`+0x4650`, 0x43A6C0), then 0x4AEF30
            RepBtn::Prev2 | RepBtn::Next2 if self.rep.tab == Some(1) => {
                let n = last_week(&s.world).get(self.rep.cur).and_then(|&k| last_week_list(&s.world, k, 0)).map_or(0, |x| x.0);
                if b == RepBtn::Prev2 {
                    self.rep.item = self.rep.item.saturating_sub(1);
                } else if self.rep.item + 1 < n {
                    self.rep.item += 1;
                }
            }
            // 0x4AEBE0 / 0x4AE8D0 (tab 4): the interrogation cursor -1 / +1 within the list
            RepBtn::Prev2 | RepBtn::Next2 => {
                let k = prisoner_records(&s.world, Self::rep_gang(s)).get(self.rep.cur).map(|r| r.0);
                if let Some((list, at)) = k.and_then(|k| self.prison.lists.get_mut(&k)) {
                    if b == RepBtn::Prev2 {
                        *at = at.saturating_sub(1);
                    } else if *at + 1 < list.len() {
                        *at += 1;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> Option<Vec<u8>> {
        formats::test_game_dir().and_then(|game| game.read_executable().ok())
    }

    /// The records of the Reports panel and the rolodex (800 set), as decoded in the handover.
    #[test]
    fn report_records_from_exe() {
        let Some(exe) = exe() else { return };
        let r = Recs::load(&exe).unwrap();
        assert_eq!(r.reports.r800, BtnRec { x: 337, y: 50, b4: 0, sprite: [35, 36, 37], ..r.reports.r800 });
        assert_eq!(r.orders.r800, BtnRec { x: 306, y: 49, b4: 0, sprite: [38, 39, 40], ..r.orders.r800 });
        assert_eq!(r.tabs.rec.r800, org_rec::GroupRec { x: 307, y: 51, list: 2, file: 0, bg: 82, pressed: 41, disabled: 47, count: 6, ..r.tabs.rec.r800 });
        assert_eq!(r.cats.rec.r800.count, 4);
        assert_eq!(r.verbs.iter().map(|g| g.rec.r800.count).collect::<Vec<_>>(), [7, 5, 5, 6]);
        assert_eq!(VERB_KINDS.iter().map(|v| v.len() as u8).collect::<Vec<_>>(), [7, 5, 5, 6]);
        assert_eq!(r.gangs.rec.r800, org_rec::GroupRec { x: 410, y: 51, list: 3, file: 2, bg: 19, pressed: 20, disabled: 24, count: 4, ..r.gangs.rec.r800 });
        assert_eq!(r.bg.r800, SprRec { x: 43, y: 322, file: 10, sprite: 0 });
        assert_eq!((r.prev.r800.x, r.prev.r800.y, r.prev.r800.b4), (312, 392, 9));
        assert_eq!((r.next.r800.x, r.next.r800.y), (312, 451));
        assert_eq!((r.close.r800.x, r.close.r800.y), (282, 405));
        assert_eq!(r.rows.iter().map(|t| (t.r800.x, t.r800.y)).collect::<Vec<_>>(), [(84, 339), (84, 357), (84, 374), (84, 391), (84, 409)]);
        assert_eq!(r.prows.iter().map(|t| (t.r800.x, t.r800.y)).collect::<Vec<_>>(), [(148, 337), (148, 355), (148, 372), (148, 389)]);
        assert_eq!(r.rows[0].r800.ink[0].0, 87);
        assert_eq!(r.portrait.r800, SprRec { x: 65, y: 325, file: 61, sprite: 0 });
        assert_eq!(r.plate.r800, SprRec { x: 61, y: 321, file: 1, sprite: 23 });
    }

    /// The job card classes and names agree with the order kinds the front end issues.
    #[test]
    fn job_card_classes() {
        assert_eq!(class_name(card_class(0x1A)), "Kill");
        assert_eq!(class_name(card_class(0x15)), "Raid");
        assert_eq!(class_name(card_class(6)), formats::tables::ui_text::exe(0x7A3E94));
        assert_eq!(class_name(card_class(0x1F)), "Export");
        assert_eq!(class_name(card_class(3)), "NOTHING");
        for (c, v) in VERB_KINDS.iter().enumerate() {
            let names: Vec<&str> = v.iter().map(|&k| class_name(card_class(k))).collect();
            let want: &[&str] = match c {
                0 => &[formats::tables::ui_text::exe(0x7A3E94), formats::tables::ui_text::exe(0x7A3EC8), formats::tables::ui_text::exe(0x7A3ED8), formats::tables::ui_text::exe(0x7A3EA4), formats::tables::ui_text::exe(0x7A3E80), "Export", "Donate"],
                1 => &[formats::tables::ui_text::exe(0x7A3F08), "Patrol", "Explore", "Recruit", "Go to"],
                2 => &["Bribe", formats::tables::ui_text::exe(0x7A3F28), "Extort", "Raid", "Kidnap"],
                _ => &[formats::tables::ui_text::exe(0x7A3F64), "Assault", "Torch", "Bomb", "Kill", "Ambush"],
            };
            assert_eq!(names, want);
        }
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::gfx::{Art, Frame};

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

    /// Run 49 f4: classes 0x10 / 0x12 / 0x14 / 0x15 print the building name at the order's tile in row 3: the text
    /// record keyed `x << 16 | y` first (0x6689F0), else the tile's economics record name (vt `+0xF8`).
    #[test]
    fn job_card_building_name() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let kind = (0..=255u8).find(|&k| card_class(k) == 0x10).unwrap();
        let mut named = None;
        'o: for x in 0..200 {
            for y in 0..200 {
                let n = sim::news::tile_name(w, x, y);
                if n != "Unknown" && !w.values.texts.iter().any(|t| t.f_0 == ((x as u32) << 16 | y as u32)) {
                    named = Some((x, y, n));
                    break 'o;
                }
            }
        }
        let (x, y, n) = named.unwrap();
        let v = OrderView { kind, money: 0, target: None, pos: Some((x, y)), b_20: 0, b_44: 0, b_45: 0 };
        assert_eq!(job_card_rows(w, ObjId(0), &v, 2)[2], n);
        if let Some(t) = w.values.texts.first() {
            let (x, y) = ((t.f_0 >> 16) as i32, (t.f_0 & 0xFFFF) as i32);
            let first = t.texts.0[0].0.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>();
            assert_eq!(job_card_rows(w, ObjId(0), &OrderView { pos: Some((x, y)), ..v }, 2)[2], first);
        }
    }

    /// Run 49 f5: class 5 prints the organiser's level (not the order's `+0x1C`; out of range: no row), class 0xB
    /// the recruit kind of `+0x20`, class 2 the business type name of `+0x45` / `+0x44` and the cost in row 4.
    #[test]
    fn job_card_level_recruit_biz() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let v = OrderView { kind: 5, money: 4, target: None, pos: None, b_20: 0, b_44: 0, b_45: 0 };
        assert_eq!(card_class(5), 5);
        assert_eq!(job_card_rows(w, ObjId(0), &v, 1)[2], formats::tables::ui_text::exe(0x7A4094));
        assert_eq!(job_card_rows(w, ObjId(0), &v, 7)[2], "");
        let k = (0..=255u8).find(|&k| card_class(k) == 0xB).unwrap();
        assert_eq!(job_card_rows(w, ObjId(0), &OrderView { kind: k, b_20: 0x1B, ..v }, 2)[2], formats::tables::ui_text::exe(0x7A42E0));
        assert_eq!(job_card_rows(w, ObjId(0), &OrderView { kind: k, b_20: 0x1D, ..v }, 2)[2], formats::tables::ui_text::exe(0x7A423C));
        let k = (0..=255u8).find(|&k| card_class(k) == 2).unwrap();
        let r = job_card_rows(w, ObjId(0), &OrderView { kind: k, money: 900, b_44: 3, b_45: 0, ..v }, 2);
        assert_eq!(r[2], super::super::bizcard::type_name(w, 0, 3));
        assert!(!r[2].is_empty());
        assert_eq!(r[3], "Cost $900");
    }

    fn find(o: &Organiser, b: RepBtn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == Btn::Rep(b)).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    /// The report contents of Week 25.011: tab counts (Prisoners and Recruit empty, so disabled), the first cards
    /// of This Week's / Last Week's Orders, Deaths of gang 0 and 1, Other Gangs (gang 0 has none), the result
    /// phrases (result 1 the job-completed line, a Raid's "%s taken").
    #[test]
    fn report_contents_week25() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let g = Organiser::rep_gang(&s);
        // run 35 N2: Deaths 14 -> 22 with the 8 deserters (0x43A8F0's old-gang test): every kind-1 entry is listed
        // run 35 N3: This Week 11 -> 12 with the lawyer's job (slot 9, 0x4ACCB0 `+0x4634`)
        assert_eq!(tab_counts(w, g), [12, 15, 22, 37, 0, 0]);
        assert_eq!(entries(w, 1).len(), 22);
        let tw = cards(w, g, 0, 0, 2);
        assert_eq!(tw[0].rows, ["Franz Trapp", "Order: Collect protection", "", "", ""]);
        assert_eq!(tw[2].rows[1], "Order: Explore");
        let lw = cards(w, g, 1, 0, 2);
        assert_eq!(lw.len(), 15);
        // Extort with result 4 and a list: the list card (row 5 empty).
        assert_eq!(lw[0].rows[1], "Order: Extort");
        assert!(lw[0].rows[0].split_whitespace().count() >= 2);
        assert!(lw[0].rows[2..].iter().all(|row| row.is_empty()));
        // Buy premises, result 1.
        assert_eq!(lw[4].rows[1], "Order: Buy premises");
        assert!(lw[4].rows[2].starts_with("Cost $"), "{:?}", lw[4].rows);
        // the phrase of result 1 is the save's own (chunk 18, written from the report table by the original)
        let ph = |i: usize| {
            w.game.report.phrases.as_ref().and_then(|p| p.get(i)).map(|b| String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or(&[])).into_owned()).unwrap_or_default()
        };
        assert_eq!(lw[4].rows[4], ph(1));
        // Raid, result 1: "%s taken" in row 4.
        assert_eq!(lw[12].rows[1], "Order: Raid");
        assert!(lw[12].rows[3].ends_with(" taken") && lw[12].rows[3].starts_with('$'), "{:?}", lw[12].rows);
        assert!(cards(w, g, 2, 0, 2)[0].rows.iter().all(|row| !row.is_empty()));
        assert!(cards(w, g, 2, 1, 2)[0].rows.iter().all(|row| !row.is_empty()));
        assert!(cards(w, g, 3, 0, 2).is_empty());
        assert!(cards(w, g, 3, 1, 2)[0].rows[0..3].iter().all(|row| !row.is_empty()));
        assert!(cards(w, g, 4, 0, 2).is_empty());
    }

    /// Run 35 J: a prisoner (another gang's lieutenant put on the player's captive list as kidnap phase 6 does):
    /// the Prisoners tab shows him with the four actions enabled;
    /// Release (0x682F60 -> 0x4A7CD0) marks the record 1, clears the victim's `+0x84` bits 0x80 / 0x80000, the card
    /// says "(Released)" and the actions are disabled.
    #[test]
    fn prisoner_release() {
        let Some((art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let other = s.world.gangs.iter().map(|x| x.boss).find(|&b| b != g).unwrap();
        let Some(&v) = s.world.obj(other).child_list("t1f_a").first() else { return };
        let c = sim::tick::captive::fill(&mut s.world, v, 0);
        sim::tick::captive::push(&mut s.world, g, c);
        if let Some(h) = sim::tick::people::hood_base_mut(&mut s.world.obj_mut(v).data) {
            h.flags |= 0x8_0080;
        }
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Tab(4)).expect("Prisoners enabled");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("reports_prisoner.png"), platform::png::encode(&f.px, 800, 600));
        // run 35 N: Interrogate, Assault and Kill are enabled for a prisoner who has not talked
        assert!((0..3).all(|i| find(&o, RepBtn::Prisoner(i)).is_some()));
        let (x, y) = find(&o, RepBtn::Prisoner(3)).expect("Release");
        o.click(&mut s, x, y);
        let k = prisoners(&s.world, g).len() - 1;
        assert_eq!(prisoners(&s.world, g)[k], (Some(v), 1));
        assert_eq!(s.world.obj(v).data.hood_base().unwrap().flags & 0x8_0080, 0);
        o.draw(&mut f, &art, &s);
        assert!(find(&o, RepBtn::Prisoner(3)).is_none(), "done: disabled");
        assert_eq!(cards(&s.world, g, 4, 0, 2)[k].rows[3], formats::tables::ui_text::exe(0x79C210));
    }

    /// Issue 36. Exercise both sets of fixed artwork without needing a saved week.
    #[test]
    fn death_buttons_and_graph_names_follow_each_leader_colour() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        let art = Art::load(&g).unwrap();
        for colour in 0..4 {
            let leader = crate::setup::Leader { colour, ..Default::default() };
            let mut s = Session::new_city(&g, &Default::default(), &leader, 1).unwrap();
            let me = s.player();
            let mut o = Organiser::new();
            o.graph_for(&s);
            // Changing only our caption must change pixels inside our swatch.
            let mut before = Frame::new(800, 600);
            let mut after = Frame::new(800, 600);
            sim::week::gang_data_mut(&mut s.world, me).f_2bc = [0; 20];
            o.graphs(&mut before, &art, &s);
            sim::week::gang_data_mut(&mut s.world, me).f_2bc[0] = b'X';
            o.graphs(&mut after, &art, &s);
            let x = 74 + 167 * usize::from(colour);
            assert!((538..565).any(|y| {
                let start = y * 800 + x;
                before.px[start..start + 153] != after.px[start..start + 153]
            }), "graph colour {colour}");

            // Give each gang one synthetic death so every button is enabled.
            for gang in 0..s.world.gang_count() {
                let boss = s.world.gangs[gang].boss;
                sim::tick::death_report::report_dead_obj(&mut s.world, boss, gang as u32);
            }
            o.rep_click_inner(&mut s, RepBtn::Tab(2));
            o.rep_draw_right(&mut after, &art, &s);
            let buttons: Vec<_> = o.buttons.iter().filter_map(|b| match b.4 {
                Btn::Rep(RepBtn::Gang(g)) => Some(g),
                _ => None,
            }).collect();
            assert_eq!(buttons.len(), 4);
            assert_eq!(usize::from(buttons[usize::from(colour)]), me);
        }
    }

    #[test]
    fn report_buttons_open_gangs_in_colour_order() {
        let Some(g) = formats::test_game_dir() else { return };
        let Ok(mut s) = Session::load(&g, "Week 11.011") else { return };
        org_art::init(&g);
        let art = Art::load(&g).unwrap();
        let mut f = Frame::new(800, 600);
        for (gang, colour) in [2, 3, 1, 0].into_iter().enumerate() {
            s.world.values.g_214[gang] = colour;
        }
        for tab in [2, 3] {
            let mut o = Organiser::new();
            o.rep_click_inner(&mut s, RepBtn::Tab(tab));
            o.rep_draw_right(&mut f, &art, &s);
            let enabled: Vec<_> = [3, 2, 0, 1].into_iter().filter(|&gang| {
                if tab == 2 { !deaths(&s.world, gang).is_empty() } else { !others(&s.world, gang).is_empty() }
            }).collect();
            let actual: Vec<_> = o.buttons.iter().filter_map(|b| match b.4 {
                Btn::Rep(RepBtn::Gang(g)) => Some(g),
                _ => None,
            }).collect();
            assert_eq!(actual, enabled);
            assert_eq!(o.rep.gang, enabled.first().copied().unwrap_or(0));
        }
    }

    /// Headless render of the Lieutenants page with the Reports panel: the tab column (Prisoners / Recruit
    /// disabled, so not clickable), This Week's Orders opens the rolodex with the job card text in the rows'
    /// ink 87 and a Next button (Previous disabled at the first card), Next steps the card; Deaths and Desertion
    /// shows the person card with Close Rolodex and the gang buttons (Orange disabled), a gang button changes
    /// the list, Close Rolodex and a second click on the open tab close it; the Orders button shows the four
    /// categories, a category its verbs and a verb opens the job card. Writes `reports_*.png` to the temp dir.
    #[test]
    fn reports_panel_render() {
        let Some((art, mut s)) = setup() else { return };
        let Some(oa) = org_art::get() else { return };
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        let mut draw = |o: &mut Organiser, s: &Session, name: &str| {
            o.draw(&mut f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("reports_{name}.png")), platform::png::encode(&f.px, 800, 600));
            f.px.clone()
        };
        draw(&mut o, &s, "closed");
        assert_eq!(o.rep.panel, Panel::Reports);
        for t in 0..4 {
            assert!(find(&o, RepBtn::Tab(t)).is_some(), "tab {t}");
        }
        assert!(find(&o, RepBtn::Tab(4)).is_none() && find(&o, RepBtn::Tab(5)).is_none());
        assert!(find(&o, RepBtn::Prev).is_none());
        // the orders of the week
        let (x, y) = find(&o, RepBtn::Tab(0)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.rep.tab, Some(0));
        let px = draw(&mut o, &s, "this_week");
        let r = recs().unwrap();
        let ink = oa.ink(r.rows[0].r800.ink[0].0);
        let (rx, ry) = (r.rows[0].r800.x, r.rows[0].r800.y);
        let n = (rx..rx + 120).flat_map(|x| (ry..ry + 14).map(move |y| (x, y))).filter(|&(x, y)| px[(y * 800 + x) as usize] == ink).count();
        assert!(n > 30, "row 0 ink pixels {n}");
        assert!(find(&o, RepBtn::Prev).is_none());
        let (x, y) = find(&o, RepBtn::Next).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.rep.cur, 1);
        draw(&mut o, &s, "this_week_2");
        assert!(find(&o, RepBtn::Prev).is_some());
        assert!(o.buttons.iter().any(|b| matches!(b.4, Btn::Rep(RepBtn::Edit(..)))));
        // death and desertion rows
        let (x, y) = find(&o, RepBtn::Tab(2)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.rep.tab, o.rep.gang, o.rep.cur), (Some(2), 0, 0));
        draw(&mut o, &s, "deaths");
        assert!(find(&o, RepBtn::Close).is_some());
        assert!(find(&o, RepBtn::Gang(1)).is_some() && find(&o, RepBtn::Gang(3)).is_none());
        let (x, y) = find(&o, RepBtn::Gang(1)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.rep.gang, 1);
        draw(&mut o, &s, "deaths_green");
        let (x, y) = find(&o, RepBtn::Close).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.rep.tab, None);
        draw(&mut o, &s, "closed2");
        let (x, y) = find(&o, RepBtn::Tab(1)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, "last_week");
        o.click(&mut s, x, y);
        assert_eq!(o.rep.tab, None);
        // Orders.
        draw(&mut o, &s, "closed3");
        let (x, y) = find(&o, RepBtn::Orders).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.rep.panel, Panel::Orders);
        draw(&mut o, &s, "orders");
        let (x, y) = find(&o, RepBtn::Cat(3)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, "violent");
        assert!(find(&o, RepBtn::Verb(5)).is_some() && find(&o, RepBtn::Verb(6)).is_none());
        let (x, y) = find(&o, RepBtn::Verb(4)).unwrap();
        o.click(&mut s, x, y);
        assert!(o.ord.open);
        assert_eq!(o.pick_request().map(|p| p.0), Some(0x1A));
    }

    /// Run 35 N: the prisoner actions. Two prisoners of another gang on the player's captive list (as kidnap phase
    /// 6 makes them, the first one with a full list): the first one talked (`+0x08`), so Assault is disabled and
    /// Interrogate gives the second card (portrait / rows of his first entry, Next steps, Previous back), after
    /// which Interrogate is disabled; Kill marks him "(Killed)", retires him and asks for `Samples/ManDie.wav` (or the
    /// women's name). The second one: Assault raises `+0x4C` by 8 + (4 fists - intelligence) / 32 of the best
    /// lieutenant values and asks for an assault sample. Writes `reports_prisoner_*.png` to the temp dir.
    #[test]
    fn prisoner_actions() {
        let Some((art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let other = s.world.gangs.iter().map(|x| x.boss).find(|&b| b != g).unwrap();
        let hoods: Vec<ObjId> = s.world.obj(other).child_list("hoods_a").iter().copied().take(2).collect();
        if hoods.len() < 2 {
            return;
        }
        let base = prisoners(&s.world, g).len();
        for &v in &hoods {
            sim::tick::captive::set_b9d(&mut s.world, v, 0xFF);
            let c = sim::tick::captive::fill(&mut s.world, v, 0);
            sim::tick::captive::push(&mut s.world, g, c);
        }
        if let ObjData::Gang(d) = &mut s.world.obj_mut(g).data {
            d.paths[base].f_08 = 1;
        }
        let n_told = told(&s.world, g, base).len();
        assert!(n_told >= 2, "a full list: {n_told}");
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        let mut draw = |o: &mut Organiser, s: &Session, name: &str| {
            o.draw(&mut f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("reports_prisoner_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, "0");
        let (x, y) = find(&o, RepBtn::Tab(4)).expect("Prisoners enabled");
        o.click(&mut s, x, y);
        o.rep.cur = base;
        draw(&mut o, &s, "talked");
        assert!(find(&o, RepBtn::Prisoner(1)).is_none(), "Assault disabled once he talked");
        assert!(find(&o, RepBtn::Next2).is_none(), "no second card yet");
        let (x, y) = find(&o, RepBtn::Prisoner(0)).expect(formats::tables::ui_text::tip(165));
        o.click(&mut s, x, y);
        draw(&mut o, &s, "interrogated");
        assert!(find(&o, RepBtn::Prisoner(0)).is_none(), "Interrogate disabled with the list");
        assert!(find(&o, RepBtn::Prev2).is_none());
        let (x, y) = find(&o, RepBtn::Next2).expect("Next on the second card");
        o.click(&mut s, x, y);
        draw(&mut o, &s, "next");
        assert_eq!(o.prison.lists[&base].1, 1);
        assert!(find(&o, RepBtn::Prev2).is_some());
        let (x, y) = find(&o, RepBtn::Prisoner(2)).expect("Kill");
        o.click(&mut s, x, y);
        draw(&mut o, &s, "killed");
        assert_eq!(prisoners(&s.world, g)[base].1, 2);
        assert_eq!(s.world.obj(hoods[0]).data.life_state(), Some(3));
        assert_eq!(cards(&s.world, g, 4, 0, 2)[base].rows[3], formats::tables::ui_text::exe(0x79C204));
        let snd = o.sample.take().expect("a sample");
        assert!(snd == "Samples/ManDie.wav" || snd == "Samples/WomenDie.wav", "{snd}");
        assert!((0..4).all(|i| find(&o, RepBtn::Prisoner(i)).is_none()), "all disabled");
        // the second prisoner: Assault
        o.rep.cur = base + 1;
        draw(&mut o, &s, "second");
        let (fists, intel) = sim::captive_week::assault_values(&s.world, &lt_slots(&s.world, g));
        let (x, y) = find(&o, RepBtn::Prisoner(1)).expect("Assault");
        o.click(&mut s, x, y);
        draw(&mut o, &s, "assaulted");
        let want = 8 + (4 * i32::from(fists) - i32::from(intel)) / 32;
        let (f4c, done) = match &s.world.obj(g).data {
            ObjData::Gang(d) => (d.paths[base + 1].f_4c as i32, d.paths[base + 1].f_55),
            _ => unreachable!(),
        };
        assert_eq!(f4c, want, "fists {fists} intel {intel}");
        let snd = o.sample.take().expect("a sample");
        assert!(snd.contains("Assault"), "{snd}");
        assert_eq!(done == 2, f4c >= 16);
    }

    /// Run 35 N: Retry Order on Last Week's Orders of Week 25.011: never without a lieutenant on the page, never for
    /// a done entry (result 1); an allowed card draws the button (zone 0xE4) and its click gives the copy to the
    /// lieutenant as the job card's Confirm does (a new plan or the card's answer).
    #[test]
    fn retry_order() {
        let Some((art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let Some(&lt) = lt_slots(&s.world, g).first() else { return };
        let lw = last_week(&s.world);
        assert_eq!(lw.len(), 15);
        assert!(lw.iter().all(|&k| !retry_ok(&s.world, k, None)), "no lieutenant: disabled");
        let ok: Vec<bool> = lw.iter().map(|&k| retry_ok(&s.world, k, Some(lt))).collect();
        for (i, &k) in lw.iter().enumerate() {
            if let EntryData::WithList { v4, object, .. } = &s.world.game.report.entries[k].data {
                if *v4 == 1 || object.b_c == 0xF {
                    assert!(!ok[i], "card {i}: done or Recruit");
                }
            }
        }
        println!("retry allowed: {ok:?}");
        let Some(i) = ok.iter().position(|&b| b) else { return };
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Tab(1)).expect(formats::tables::ui_text::tip(148));
        o.click(&mut s, x, y);
        o.lt = Some(lt);
        o.rep.cur = i;
        o.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("reports_retry.png"), platform::png::encode(&f.px, 800, 600));
        let k = lw[i];
        let (x, y) = find(&o, RepBtn::Retry(k)).expect("Retry Order drawn");
        let before = sim::order_issue::plan_lines(&s.world, lt).len();
        o.click(&mut s, x, y);
        let after = sim::order_issue::plan_lines(&s.world, lt).len();
        assert!(after > before || !o.ord.msg.is_empty() || o.box_open(), "plans {before} -> {after}");
        o.draw(&mut f, &art, &s);
        let _ = std::fs::write(std::env::temp_dir().join("reports_retry_given.png"), platform::png::encode(&f.px, 800, 600));
    }

    /// Run 35 N3: 0x4AF560 cases 7 / 0x12 / 0x13 rebuild the entry's own area grid from its result list (blocks for
    /// Collect protection, tiles with their building's vt `+0x70` tiles for Extort / Intimidate); a Retry that gives
    /// the order keeps the rolodex (no job card view: the placement `+0x2DCC` is off) and disables Retry.
    #[test]
    fn retry_area_and_no_view() {
        let Some((art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let Some(&lt) = lt_slots(&s.world, g).first() else { return };
        let lw = last_week(&s.world);
        let mut seen = 0;
        for &k in &lw {
            let (kind, items, gw) = match &s.world.game.report.entries[k].data {
                EntryData::WithList { object, items, .. } => (object.b_c, items.clone(), object.bitmaps[0].firsts as i32),
                _ => continue,
            };
            if !(kind == 7 || kind == 0x12 || (kind == 0x13 && object_target(&s.world, k).is_none())) || items.is_empty() || gw == 0 {
                continue;
            }
            seen += 1;
            retry_area(&mut s.world, k);
            let EntryData::WithList { object, .. } = &s.world.game.report.entries[k].data else { unreachable!() };
            let a = &object.bitmaps[0];
            let bit = |x: i32, y: i32| {
                let i = (x + y * a.firsts as i32) as usize;
                a.bytes[i >> 3] & (0x80 >> (i & 7)) != 0
            };
            let mut want = vec![];
            for it in &items {
                let (x, y) = (i32::from(it[4]), i32::from(it[5]));
                if kind == 7 {
                    want.push((x / 5, y / 5));
                } else {
                    want.extend(super::super::law_card::building_tiles(&s.world, x, y));
                }
            }
            let n: u32 = a.bytes.iter().map(|b| b.count_ones()).sum();
            want.sort();
            want.dedup();
            assert!(want.iter().all(|&(x, y)| bit(x, y)), "kind {kind:#x}");
            assert_eq!(n as usize, want.len(), "kind {kind:#x}: only the list's places");
        }
        println!("area entries rebuilt: {seen}");
        // the give: the rolodex stays, Retry turns disabled
        let Some(i) = lw.iter().position(|&k| retry_ok(&s.world, k, Some(lt))) else { return };
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Tab(1)).expect(formats::tables::ui_text::tip(148));
        o.click(&mut s, x, y);
        o.lt = Some(lt);
        o.rep.cur = i;
        o.draw(&mut f, &art, &s);
        let k = lw[i];
        let class = o.card_class;
        let before = sim::order_issue::plan_lines(&s.world, lt).len();
        let (x, y) = find(&o, RepBtn::Retry(k)).expect("Retry Order drawn");
        o.click(&mut s, x, y);
        if sim::order_issue::plan_lines(&s.world, lt).len() > before {
            assert!(!o.ord.open && o.ord.view.is_none(), "no job card view after a Retry");
            assert_eq!(o.card_class, class, "0x5B3440 not called: the card class stays");
            assert!(!retry_ok(&s.world, k, Some(lt)), "Retry disabled after the give");
            o.draw(&mut f, &art, &s);
            assert!(find(&o, RepBtn::Retry(k)).is_none());
        }
    }

    /// Run 35 N3: This Week's cards mark 0x6C8710's places and the Deaths card its entry's tile (`+0xD` / `+0xE`), all
    /// on layer 4 (`+0x2DF8`); the map layers carry them as layer 4, none as layer 2.
    #[test]
    fn this_week_and_deaths_marks() {
        let Some((art, s)) = setup() else { return };
        let w = &s.world;
        let g = Organiser::rep_gang(&s);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.rep.tab = Some(0);
        let tw = this_week(w, g);
        let mut marked = 0;
        for i in 0..tw.len() {
            o.rep.cur = i;
            let l4 = o.rep_layers(w).expect("a card");
            if !l4.is_empty() {
                marked += 1;
                let layers = o.map_layers(w);
                assert_eq!(layers.l4, l4);
                assert!(layers.l2.is_empty());
            }
        }
        println!("this week: {} cards, {marked} marked", tw.len());
        // slots 8 / 9: the accountant's queue and the lawyer's jobs after the lieutenants' plans
        let go = w.obj(g);
        let acc = go.child_list("t1a").first().and_then(|&a| w.obj(a).data.hood_base().map(|h| (a, h.routes.len()))).unwrap_or((ObjId(0), 0));
        let law = go.child_list("t1b").first().and_then(|&l| match &w.obj(l).data {
            ObjData::T1B(p) => Some((l, p.items.len())),
            _ => None,
        }).unwrap_or((ObjId(0), 0));
        let lts: usize = lt_slots(w, g).iter().map(|&l| sim::order_issue::plan_lines(w, l).len()).sum();
        assert_eq!(tw.len(), lts + acc.1 + law.1);
        assert!(tw[lts..lts + acc.1].iter().all(|c| c.who == acc.0 && c.slot == 8));
        assert!(tw[lts + acc.1..].iter().all(|c| c.who == law.0 && c.slot == 9));
        println!("lieutenant plans {lts}, accountant {}, lawyer {}", acc.1, law.1);
        assert!(tw.is_empty() || marked > 0);
        o.rep.tab = Some(2);
        let mut seen = 0;
        for gang in 0..4u8 {
            o.rep.gang = gang;
            for (i, &(k, _)) in deaths(w, gang).iter().enumerate() {
                o.rep.cur = i;
                let l4 = o.rep_layers(w).expect("a card");
                let (x, y) = entry_place(w, k).unwrap();
                let inside = x < w.game.city.blocks_w as i32 * 5 && y < w.game.city.blocks_h as i32 * 5;
                assert_eq!(l4, if inside { vec![(x, y)] } else { vec![] });
                seen += usize::from(inside);
            }
        }
        println!("deaths with a place: {seen}");
    }

    /// Run 35 N3, bug GU12: two queued accountant orders give two This Week's cards, both showing the first one.
    #[test]
    fn this_week_accountant_first_order() {
        let Some((_art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let Some(&a) = s.world.obj(g).child_list("t1a").first() else { return };
        for kind in [0x24u8, 0x10] {
            let mut h = sim::tick::people::new_order(&mut s.tick.next_order_id);
            h.f_10 = kind;
            let r = sim::tick::accountant_orders::give_order(&mut s.world, a, &mut h, None, &mut s.tick.next_order_id);
            assert!(r.queued, "kind {kind:#x}");
        }
        let n = s.world.obj(a).data.hood_base().unwrap().routes.len();
        let acc: Vec<u8> = this_week(&s.world, g).into_iter().filter(|c| c.who == a).map(|c| c.view.kind).collect();
        println!("accountant cards {acc:?}");
        assert_eq!(acc.len(), n);
        let first = s.world.obj(a).data.hood_base().unwrap().routes[0].head.f_10;
        assert!(acc.iter().all(|&k| k == first), "{acc:?}");
    }

    /// Run 35 N4: Edit Order (0x4AEC50) on every This Week's slot: a lieutenant's card opens the Lieutenants page
    /// with that lieutenant and his plan on a new-order card replacing it (0x5B5340 with the plan's id); the
    /// lawyer's card the Lawyer page, the job removed and a new card of its class (0x5B5340 mode 3); the
    /// accountant's card the Accountant page, his queue cleared and a new Audit card (0x5B5340(-1)).
    #[test]
    fn this_week_edit_order_slots() {
        let Some((art, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let Some(&a) = s.world.obj(g).child_list("t1a").first() else { return };
        let mut h = sim::tick::people::new_order(&mut s.tick.next_order_id);
        h.f_10 = 0x24;
        assert!(sim::tick::accountant_orders::give_order(&mut s.world, a, &mut h, None, &mut s.tick.next_order_id).queued);
        let tw = this_week(&s.world, g);
        let mut f = Frame::new(800, 600);
        let open = |o: &mut Organiser, s: &mut Session, f: &mut Frame, k: usize| {
            o.draw(f, &art, s);
            let (x, y) = find(o, RepBtn::Tab(0)).expect(formats::tables::ui_text::tip(147));
            o.click(s, x, y);
            o.rep.cur = k;
            o.draw(f, &art, s);
        };
        // every card has the button (0x4AD920 sets `+0x1465` 0 for every slot)
        for (k, c) in tw.iter().enumerate() {
            let mut o = Organiser::new();
            open(&mut o, &mut s, &mut f, k);
            assert!(find(&o, RepBtn::Edit(c.slot, c.idx)).is_some(), "card {k} slot {}", c.slot);
        }
        // a lieutenant card
        let k = tw.iter().position(|c| c.slot < 8 && sim::order_issue::CARD_KINDS.iter().any(|&(kd, _)| kd == c.view.kind)).expect("an editable plan");
        let c = &tw[k];
        let lt = lt_slots(&s.world, g)[usize::from(c.slot)];
        let plan = sim::order_issue::plan_lines(&s.world, lt)[c.idx].clone();
        let mut o = Organiser::new();
        open(&mut o, &mut s, &mut f, k);
        let (x, y) = find(&o, RepBtn::Edit(c.slot, c.idx)).unwrap();
        o.card_index = 5;
        o.click(&mut s, x, y);
        assert_eq!((o.page, o.lt, o.rep.panel, o.rep.tab), (Page::Lieutenants, Some(lt), Panel::Orders, None));
        assert!(o.ord.open && o.ord.view.is_none(), "a new-order card, not the viewing one");
        assert_eq!(o.ord.edit_of, Some(plan.id));
        // 0x5B3440(0, order) leaves the card index +0x2E3C as it was (set to 5 before the click)
        assert_eq!(o.card_index, 5);
        o.draw(&mut f, &art, &s);
        // the lawyer's card (Week 25 has one job)
        {
            let k = tw.iter().position(|c| c.slot == 9).expect("the lawyer's job");
            let law = tw[k].who;
            let n = sim::order_issue::lawyer_jobs(&s.world, law).len();
            let kind = sim::order_issue::lawyer_jobs(&s.world, law)[tw[k].idx].kind;
            let mut o = Organiser::new();
            open(&mut o, &mut s, &mut f, k);
            let (x, y) = find(&o, RepBtn::Edit(9, tw[k].idx)).unwrap();
            o.click(&mut s, x, y);
            assert_eq!((o.page, o.rep.panel), (Page::Lawyer, Panel::Orders));
            assert_eq!(sim::order_issue::lawyer_jobs(&s.world, law).len(), n - 1, "the job removed");
            let lc = o.law.card.clone().expect("a new lawyer card");
            assert_eq!((lc.class, lc.view), (card_class(kind), None));
            o.draw(&mut f, &art, &s);
        }
        // the accountant's card
        let tw = this_week(&s.world, g);
        let k = tw.iter().position(|c| c.slot == 8).expect("the accountant's card");
        let mut o = Organiser::new();
        open(&mut o, &mut s, &mut f, k);
        let (x, y) = find(&o, RepBtn::Edit(8, 0)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.page, o.rep.panel), (Page::Accountant, Panel::Orders));
        assert!(sim::order_issue::accountant_queue(&s.world, a).is_empty(), "his queue cleared");
        assert!(o.acc.card.as_ref().is_some_and(|c| c.acc == a && c.view.is_none() && c.target.is_none()));
        o.draw(&mut f, &art, &s);
    }

    /// Run 35 N4: a refused Retry's shrunken area (0x5B9C00 -1 / -2 with the placement off) is the card's layer-4
    /// selection until another card is drawn; a block grid gives its blocks' inner tiles (layer 1 all set under a
    /// report card) with their buildings.
    #[test]
    fn retry_shrunk_area_on_the_map() {
        let Some((art, mut s)) = setup() else { return };
        let w = &s.world;
        let mut area = formats::save::objects::BitGrid { w: sim::plans::BLOCKS.0, h: sim::plans::BLOCKS.1, data: vec![0; (sim::plans::BLOCKS.0 * sim::plans::BLOCKS.1).div_ceil(8) as usize].into() };
        sim::plans::gset(&mut area, 2, 3);
        let sel = super::super::cardsel::shrunk_grid(w, &area, None).expect("a block grid");
        let cells = super::super::targets::cells(&sel);
        for y in 16..19 {
            for x in 11..14 {
                assert!(cells.contains(&(x, y)), "inner tile ({x}, {y})");
            }
        }
        assert!(!cells.contains(&(10, 15)) || !super::super::law_card::building_tiles(w, 10, 15).is_empty(), "the block's edge only through a building");
        let lw = last_week(w);
        assert!(lw.len() >= 2);
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Tab(1)).unwrap();
        o.click(&mut s, x, y);
        o.rep.shrunk = Some((lw[0], cells.clone()));
        assert_eq!(o.rep_layers(&s.world), Some(cells.clone()));
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Next).unwrap();
        o.click(&mut s, x, y);
        assert!(o.rep.shrunk.is_none(), "the next card remakes the selection");
    }

    /// Run 35 N4: an Other Gangs card without an order copy but with a place switches the right page to the City
    /// Plan (0x5B6CE0 `Organiser_set_pages(0, 2)`) and the new window opens centred on the place's block (0x5B79B0).
    #[test]
    fn other_gangs_place_opens_the_city_plan() {
        let Some((art, mut s)) = setup() else { return };
        let w = &s.world;
        let Some((gang, cur)) = (0..4u8).find_map(|gg| others(w, gg).iter().position(|&(k, _)| other_copy(w, k).is_none() && entry_place(w, k).is_some()).map(|i| (gg, i))) else { panic!("Week 25 has such entries") };
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.set_lt_right(4);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, RepBtn::Tab(3)).unwrap();
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        o.set_lt_right(4);
        o.rep.gang = gang;
        o.rep.cur = cur.saturating_sub(1);
        o.draw(&mut f, &art, &s);
        let b = if cur == 0 { RepBtn::Gang(gang) } else { RepBtn::Next };
        let (x, y) = find(&o, b).expect("gang / next button");
        o.click(&mut s, x, y);
        assert_eq!(o.rep.cur, cur);
        assert_eq!(o.lt_right(), 2, "the City Plan on the right page");
        let marks = o.rep_layers(&s.world).unwrap();
        let n = marks.len() as i32;
        let (sx, sy) = marks.iter().fold((0, 0), |a, m| (a.0 + m.0, a.1 + m.1));
        assert_eq!(o.ltmap.centre, Some((((sx / n) / 5) * 480, ((sy / n) / 5) * 480)));
    }

    /// Run 35 N3: Other Gangs (0x4ADFD0): an entry with an order copy shows the job card text and the person on the
    /// second card, its marks are the copy's; one without shows the person card and its place with the building.
    #[test]
    fn other_gangs_order_card() {
        let Some((art, s)) = setup() else { return };
        let w = &s.world;
        let g = Organiser::rep_gang(&s);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.rep.tab = Some(3);
        let (mut with, mut without) = (0, 0);
        for gang in 0..4u8 {
            o.rep.gang = gang;
            let cs = cards(w, g, 3, gang, 2);
            for (i, &(k, p)) in others(w, gang).iter().enumerate() {
                o.rep.cur = i;
                let l4 = o.rep_layers(w).unwrap_or_default();
                if other_copy(w, k).is_some() {
                    with += 1;
                    assert!(cs[i].person.is_none());
                    if with == 1 {
                        o.draw(&mut f, &art, &s);
                        let _ = std::fs::write(std::env::temp_dir().join("reports_other_copy.png"), platform::png::encode(&f.px, 800, 600));
                    }
                } else {
                    without += 1;
                    assert_eq!(cs[i].person, Some(p));
                    let (x, y) = entry_place(w, k).unwrap();
                    if x < w.game.city.blocks_w as i32 * 5 && y < w.game.city.blocks_h as i32 * 5 {
                        assert!(l4.contains(&(x, y)));
                    }
                }
            }
        }
        println!("other gangs: {with} with an order copy, {without} without");
    }

    /// The prisoner samples by action, death and sex (GU2: the women's names the game does not ship).
    #[test]
    fn prisoner_samples() {
        assert_eq!(prisoner_sample(false, true, false), "Samples/ManDie.wav");
        assert_eq!(prisoner_sample(true, false, false), "Samples/ManAssault.wav");
        assert_eq!(prisoner_sample(true, true, false), "Samples/ManKillAssault.wav");
        assert_eq!(prisoner_sample(false, true, true), "Samples/WomenDie.wav");
        assert_eq!(prisoner_sample(true, true, true), "Samples/WomenKillAssault.wav");
    }

    /// Run 35 N2: Last Week's Orders' second card (0x4AEF30): the first entry of Week 25.011 (Extort, result 4,
    /// a list) shows its list item by item, the phrase word-wrapped over the second card's rows; Next steps to the
    /// last item and disappears there, Previous comes back; the next main card starts its list at 0.
    #[test]
    fn last_week_second_card() {
        let Some((art, mut s)) = setup() else { return };
        let w = &s.world;
        let k = last_week(w)[0];
        let (n, first) = last_week_list(w, k, 0).expect("a list card");
        assert!(n >= 1 && !first.is_empty());
        // the main card has no row 5, the result-1 cards no list
        assert!(last_week(w).iter().filter_map(|&k| last_week_list(w, k, 0)).count() < last_week(w).len());
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.rep.tab = Some(1);
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert!(find(&o, RepBtn::Prev2).is_none());
        // the item's tile with its building on the map's layer 4 (0x4AEF30 -> 0x411E80 / 0x5B0FA0)
        let l4 = o.rep_layers(&s.world).expect("marks");
        if let EntryData::WithList { items, .. } = &s.world.game.report.entries[k].data {
            assert!(l4.contains(&(i32::from(items[0][4]), i32::from(items[0][5]))), "{l4:?}");
        }
        for i in 1..n {
            let (x, y) = find(&o, RepBtn::Next2).expect("Next on the second card");
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            assert_eq!(o.rep.item, i);
            o.draw(&mut f, &art, &s);
        }
        assert!(find(&o, RepBtn::Next2).is_none(), "no Next on the last item");
        if n > 1 {
            let (x, y) = find(&o, RepBtn::Prev2).unwrap();
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            assert_eq!(o.rep.item, n - 2);
            let (x, y) = {
                o.draw(&mut f, &art, &s);
                find(&o, RepBtn::Next).unwrap()
            };
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            assert_eq!((o.rep.cur, o.rep.item), (1, 0));
        }
        let _ = std::fs::write(std::env::temp_dir().join("reports_lastweek_card2.png"), platform::png::encode(&f.px, 800, 600));
    }

    /// Run 35 N2: 0x43A8F0 lists a deserter (no gang, `+0x84 & 0x1F` = 0xF, alive) under his old gang `+0x78`.
    #[test]
    fn deserters_listed_under_old_gang() {
        let Some((_, mut s)) = setup() else { return };
        let g = Organiser::rep_gang(&s);
        let gi = sim::actions::gang_index(&s.world, g);
        let before = deaths(&s.world, gi).len();
        // a kind-1 entry's person of another slot, made a deserter of the player's gang
        let w = &mut s.world;
        let Some((k, p)) = (0..4u8).filter(|&x| x != gi).flat_map(|x| deaths(w, x)).find(|&(_, p)| w.obj(p).data.hood_base().is_some()) else { return };
        let _ = k;
        if let Some(h) = sim::tick::people::hood_base_mut(&mut w.obj_mut(p).data) {
            h.flags = (h.flags & !0x1F) | 0xF;
        }
        let set_life = |w: &mut World, alive: bool| {
            if let Some(a) = w.obj_mut(p).data.actor_mut() {
                a.bits_24b = if alive { 0 } else { 1 };
            }
        };
        set_life(w, true);
        w.obj_mut(p).links.retain(|l| l.field != "+0x78");
        w.obj_mut(p).links.push(sim::world::Link { field: "+0x78", at: [0; 3], target: Ref::To(g) });
        assert_eq!(deaths(w, gi).len(), before + 1);
        let c = cards(w, g, 2, gi, 2);
        assert!(c.iter().any(|c| c.person == Some(p) && c.rows[3] == formats::tables::ui_text::exe(0x79C1C8)));
        // dead: no longer a deserter (0x43A8F0 tests `+0x24 & 0x38000000`)
        set_life(w, false);
        assert_eq!(deaths(w, gi).len(), before);
    }
}

