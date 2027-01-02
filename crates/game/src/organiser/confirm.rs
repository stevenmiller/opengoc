// SPDX-License-Identifier: GPL-3.0-or-later
//! The organiser's message boxes (run 34 AD / AF; docs/systems/ui.md "Organiser message boxes"): plain message
//! boxes (window type 0xE, msgbox.rs) the organiser opens over itself and whose answer comes back as message 7
//! (`Organiser_on_message` 0x5FF120).
//!
//! Opening: `Window_open`(0, 0xE, x, y, w, h, -1) with a layout record's rectangle, `MessageBox_open` 0x4A5800
//! (`+0x3C` = 1, then `MessageBox_set` 0x4A5830 with the text, no title, the button set and the organiser as
//! owner). `MessageBox_set` lays the box out from the width only; it does not move the frame. Only the Quit panel's
//! three boxes (0x5EBCF0), the working-week box (0x5EE370), the objectives window (0x5EC440) and the job
//! card's repeat-order box (0x5B9C00) call `Window_center` 0x4A6010; every other box keeps the record's (x, y)
//! plus the organiser origin `+0x45FC/+0x4600` (the already-running box 0x5BC050 without the origin).
//!
//! | Box | Handle | Opened by | Rectangle (800 / 640) | Buttons | Yes does |
//! |---|---|---|---|---|---|
//! | the quit confirmation | `+0x14C0` | Quit panel zone 0x6A (press, 0x5EBCF0) | `+0x13CC +0x8B2`, centred | 4 | 0x704530: `+0x4298` = 4 + quit flag `+0x45F8` |
//! | the new-city / restart-city confirmation | `+0x14C0` | zones 0x6B / 0x6C | same | 4 | 0x704570 / 0x704750: the generating / regenerating progress box (set 9003, `+0x423C`, record `+0x1410 +0x40C`), `+0x4238` = 9 / 7 |
//! | the load confirmation / the overwrite confirmation (`%s` = the save name) | `+0x423C` | Load / Save panel Accept (0x5EC440) | `+0x1410 +0x40C` (350, 250) / (240, 200) | 4 | 0x704150: `+0x4238` 1 -> 2 / 4 -> 5 |
//! | the load result boxes (loaded / corrupt / save problem) | `+0x423C` | 0x703BC0 / 0x703F80 | same | 0 / 9000 | closes |
//! | the working-week confirmation, titled with the week | `+0x14C0` | `+0x4298` = 4 (0x5EE370) | 200 wide, centred | 4 | 0x5EE440: the saving box (0x704420), `+0x4298` = 5 |
//! | the saving box | `+0x4244` | 0x704420 (leave states 4 / 7) | `+0x1410 +0x414` (337, 250) / (270, 200), 100 wide | 9003 | closed by a good autosave (0x7041E0) |
//! | the autosave-failure box | `+0x4244` | 0x7044B0 (autosave failed, `+0x4298` = 8) | `+0x1410 +0x40C` | 0 | any answer / close: `+0x4298` 8 -> 7 (leave anyway) |
//! | the objectives window | `+0x4290` | zone 0x8C | `+0x1410 +0x1B4`, centred, `+0x2C` = 0 | 0 | closes, 0x703A20 |
//! | sack / kill, Promote, hire | `+0x14C0` | the cards (`+0x13C4 +0x6E0` / `+0x6E8`, `+0x13E8 +0x140`, `+0x13F0 +0x12C`), hood list / Promote / Recruit (`+0x13CC +0x8B2`) | the record's (x, y) | 4 | the callbacks |
//! | the already-running confirmation (first name, nickname, surname) | `+0x14C0` | Own business card Confirm (0x5B8DC0 -> 0x5BC050) | `+0x13CC +0x8B2` without the origin | 4 | 0x5B9A00 (the order goes on) |
//! | the repeat-order confirmation | `+0x3178` | job card Confirm of an order equal to a queued one (0x5B9C00 mode 1) | 200 wide, centred | 4 | 0x5BC030 (confirm the queued plan); No / close 0x5BA550 (take it back) |
//!
//! Answers (`MessageBox_update` 0x4A6060): Enter held then released = the first button (every open box gets it; a
//! box without buttons answers 0); a press in the box then a release on a button = that button (frames 4 / 6 / 8 /
//! 10 / 12 / 14 -> 1 Cancel / 2 Yes / 3 No / 4 OK / 5 / 6). The close box (zone 400) closes the window itself
//! (`+0x34` = 1) and sends message 1. The organiser closes a box (`Window_close` 0x62E4E0) only when the answer's
//! handle is one of its handles; a box opened into a handle that holds another box orphans the older one (it stays
//! up, its buttons answer nobody, only its close box closes it). Message boxes are draggable by the title bar
//! (`+0x2C` = 1 from the msgbox ctor, windrag.rs); the objectives window is not (`+0x2C` = 0 after its opening).
//!
//! The work after a Yes runs in later organiser updates, as the original: `OrgOptions_update` 0x5EC440 (left page
//! 0xD only) steps `+0x4238` 2 -> 3 -> load, 5 -> 6 -> save, 7 -> 8 -> restart, 9 -> 10 -> new city, one step per
//! update, so the status box is drawn first; 0x7045F0 / 0x7047D0 close the `+0x423C` box (`Window_close` at
//! 0x704723 / 0x704949, disassembly). `Organiser_update` 0x5E4500 steps the leave states `+0x4298`: 4 -> the Begin
//! box (3), or with the quit flag, the saving box and 5; 5 -> 6; 6 the autosave (good: 7, the box closed; failed: 8
//! and the error box); 7 leaves (the quit flag: the main menu, game `+0x16D0` = 1).

use super::pages::{self, OptPanel};
use super::{Act, Btn, Click, Organiser, Page};
use crate::gfx::{Art, Frame};
use crate::msgbox::MsgBox;
use crate::org_art;
use crate::session::Session;
use crate::windrag::{Borders, Drag, Geom};
use sim::world::ObjId;

fn installed_text(va: u32) -> &'static str {
    crate::org_art::exe_text_at(va, 128).unwrap_or("")
}

pub(super) fn quit_text() -> &'static str { installed_text(0x7A_3E5C) }
pub(super) fn new_city_text() -> &'static str { installed_text(0x7A_5414) }
pub(super) fn restart_text() -> &'static str { installed_text(0x7A_5440) }
pub(super) fn end_game_text() -> &'static str { installed_text(0x7A_547C) }
pub(super) fn loaded_text() -> &'static str { installed_text(0x7B_DA70) }
pub(crate) fn corrupt_text() -> &'static str { installed_text(0x7B_DA28) }
pub(super) fn save_error_text() -> &'static str { installed_text(0x7B_DAC8) }
pub(super) fn generating_text() -> &'static str { installed_text(0x7B_DC30) }
pub(super) fn regenerating_text() -> &'static str { installed_text(0x7B_DC8C) }
pub(super) fn autosave_error_text() -> &'static str { installed_text(0x7B_DBD8) }


/// Rectangle widths (800 set, 640 set) of the boxes' `Window_open`: member `+0x13CC` (0x7AB460 / 0x7A6770)
/// record `+0x8B2` (492, 198, 258, 127) / (393, 159, 206, 100).
pub(super) const W_QUIT: (i32, i32) = (258, 206);
/// Member `+0x1410` (0x7AF078) record `+0x40C`: (350, 250, 300, 120) / (240, 200, 300, 120).
pub(super) const W_LOAD: (i32, i32) = (300, 300);
/// Member `+0x1410` record `+0x1B4`: (200, 200, 350, 300) / (120, 140, 350, 300).
pub(super) const W_OBJ: (i32, i32) = (350, 350);
/// The Sack / Kill boxes of the lieutenant card (member `+0x13C4` records `+0x6E0` / `+0x6E8`, the squad hood's)
/// and the staff cards (`+0x13E8 +0x140`, `+0x13F0 +0x12C`): 260 wide (800), 206 (640). The hood-list page's
/// (0x5E7530) and the Promote / hire boxes use [`W_QUIT`].
pub(super) const W_CARD: (i32, i32) = (260, 206);
/// 0x5EE370: `Window_open(0xE, 0, 0, 200, 100)`; 0x5B9C00's repeat-order box the same.
pub(super) const W_BEGIN: (i32, i32) = (200, 200);
/// Member `+0x1410` record `+0x414`: (337, 250, 100, 80) / (270, 200, 100, 80) (the saving box).
pub(super) const W_SAVING: (i32, i32) = (100, 100);

/// Record positions (x, y) of the 800 and the 640 set.
pub(super) type RecPos = ((i32, i32), (i32, i32));
/// `+0x13CC +0x8B2`.
pub(super) const P_QUIT: RecPos = ((492, 198), (393, 159));
/// `+0x1410 +0x40C`.
pub(super) const P_LOAD: RecPos = ((350, 250), (240, 200));
/// `+0x1410 +0x414`.
pub(super) const P_SAVING: RecPos = ((337, 250), (270, 200));
/// `+0x13C4 +0x6E0` (the lieutenant card).
pub(super) const P_LT: RecPos = ((60, 185), (47, 174));
/// `+0x13C4 +0x6E8` (the squad hood).
pub(super) const P_SQUAD: RecPos = ((60, 185), (47, 278));
/// `+0x13E8 +0x140` / `+0x13F0 +0x12C` (the accountant's and the lawyer's cards).
pub(super) const P_STAFF: RecPos = ((60, 217), (47, 174));

pub(super) static BEGIN: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| formats::tables::ui_text::exe(0x7A5704));
/// 0x704570 / 0x704750 (set 9003, no buttons).
/// 0x704420 (0x7BDBC8, one full stop).
pub(super) static SAVING: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| formats::tables::ui_text::exe(0x7BDBC8));
/// 0x7044B0.

/// What the box asks (its Yes callback).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Quit,
    NewCity,
    Restart,
    /// Load slot k (0-based).
    Load(usize),
    /// Save to the used slot k.
    Overwrite(usize),
    Begin,
    Objectives,
    /// A notice of the Load / Save panel (`+0x423C`: OK / Cancel only).
    Note,
    /// A box without buttons (set 9003): the generating / regenerating box (`+0x423C`), the saving box (`+0x4244`).
    Status(Slot),
    /// The autosave error of 0x7044B0 (`+0x4244`).
    AutosaveFailed,
    /// Sack / Kill (the Yes callbacks 0x67C300 / 0x67C720 / ..., zones 0x65 / 0x66 of the cards, 0x9F.. of the
    /// hood list), Promote (0x5EDA60 / 0x5EDB40 -> 0x67F270 / 0x67DBD0) and the Recruit page's hire buttons
    /// (0x5EDC40 / 0x5EDE80 / 0x5EE040 -> 0x680DC0 / 0x6808C0 / 0x6813A0) on the person they were asked for.
    Act(Act, Option<ObjId>),
    /// "... is already running this place." (0x5BC050): Yes gives lieutenant `lt` the card's order (0x5B9A00).
    Running(ObjId, sim::plans::world::OrderCard),
    /// The repeat confirmation (`+0x3178`, 0x5B9C00 mode 1): plan `id` of lieutenant `lt` (gang `g`) is queued
    /// already; Yes confirms it (0x5BC030), No takes it back (0x5BA550). `edit_of`: the plan an Edit Order replaces.
    Again { g: ObjId, lt: ObjId, id: i32, edit_of: Option<i32>, bomb: Option<bool>, retry: Option<usize> },
    /// Run 35 N2: the same box for a Retry Order of an Audit (`law` false, 0x5B9C00 mode 2) or a lawyer order
    /// (mode 3, job `handle`): the order is queued already; Yes (0x5BC030) confirms (the lawyer's jobs checked),
    /// No leaves it queued (as the cards' own boxes, audit_card.rs / law_card.rs).
    AgainStaff { k: usize, law: bool, staff: ObjId, handle: u32 },
    /// The "DIPLOMACY" box of `Organiser_open` 0x5FD740 (0x750750, [`diplomacy_text`]): OK only.
    Diplomacy,
}

/// The organiser field that holds a box's window handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    H14C0,
    H423C,
    H4244,
    H4290,
    H3178,
    /// The diplomacy box (0x750750); any answer or the close box closes it (`Organiser_on_message` 0x5FF219 /
    /// 0x5FF3D3: `+0x42B0` = −1).
    H42B0,
    /// A box whose handle was overwritten by a newer box: nobody answers it.
    Orphan,
}

/// Where the box's frame goes when it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// `Window_center` 0x4A6010: ((screen w − client w) >> 1, (screen h − client h) >> 1).
    Centre,
    /// The record's (x, y) of the set in use, plus the organiser origin when `offset`.
    Rec(RecPos, bool),
}

impl Ask {
    fn slot(&self) -> Slot {
        match self {
            Ask::Load(_) | Ask::Overwrite(_) | Ask::Note => Slot::H423C,
            Ask::Status(s) => *s,
            Ask::AutosaveFailed => Slot::H4244,
            Ask::Objectives => Slot::H4290,
            Ask::Diplomacy => Slot::H42B0,
            Ask::Again { .. } | Ask::AgainStaff { .. } => Slot::H3178,
            _ => Slot::H14C0,
        }
    }

    fn place(&self) -> Place {
        match self {
            Ask::Quit | Ask::NewCity | Ask::Restart | Ask::Begin | Ask::Objectives | Ask::Again { .. } | Ask::AgainStaff { .. } | Ask::Diplomacy => Place::Centre,
            Ask::Status(Slot::H4244) => Place::Rec(P_SAVING, true),
            Ask::Load(_) | Ask::Overwrite(_) | Ask::Note | Ask::Status(_) | Ask::AutosaveFailed => Place::Rec(P_LOAD, true),
            Ask::Running(..) => Place::Rec(P_QUIT, false),
            Ask::Act(..) => Place::Rec(P_QUIT, true),
        }
    }
}

pub(super) struct OrgBox {
    /// Unique per organiser (the window handle).
    pub id: u32,
    pub ask: Ask,
    pub slot: Slot,
    pub text: String,
    pub title: Option<String>,
    /// The `Window_open` width (800 set, 640 set).
    pub w: (i32, i32),
    /// The button set of 0x4A5830.
    pub set: i32,
    pub place: Place,
    /// `+0x2C`: draggable by the title bar.
    pub draggable: bool,
    /// Frame top-left in screen pixels once placed (moved by a drag); client size of the last layout.
    pub pos: Option<(i32, i32)>,
    pub size: (i32, i32),
    /// A press in the box (`+0x185`) and the button it is on (drawn pressed, `|0x80`).
    pub press: Option<Option<usize>>,
    /// The `Buttons.spr` frames of its buttons as last laid out.
    pub frames: Vec<usize>,
    /// Opened modal (`MessageBox_open` 0x4A5800 sets `+0x3C`; every organiser box but the objectives window, which
    /// 0x704E30 sets up with `MessageBox_set` 0x4A5830 alone).
    pub modal: bool,
}

/// The work a Yes left for the next updates (`+0x4238`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Job {
    /// States 2 / 3: `Organiser_load_game` 0x703BC0 of slot k.
    Load(usize),
    /// States 5 / 6: 0x703F80 into slot k.
    Save(usize),
    /// States 7 / 8: `Game_load_dispatch` 0x7047D0.
    Restart,
    /// States 9 / 10: 0x7045F0.
    NewCity,
}

/// The organiser's update states (`+0x4238` work, `+0x4298` leave, `+0x45F8` quit flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Flow {
    /// The job and whether its first state has passed.
    pub work: Option<(Job, bool)>,
    /// `+0x4298`: 0, 3 (the Begin box asked), 4 (ask / save), 5, 6 (autosave), 7 (leave), 8 (save failed).
    pub leave: u8,
    pub quit: bool,
}

/// `MessageBox_update` 0x4A6060: the answer of a button's `Buttons.spr` frame.
pub(super) fn answer(frame: usize) -> u8 {
    match frame {
        4 => 1,
        6 => 2,
        8 => 3,
        10 => 4,
        12 => 5,
        14 => 6,
        _ => 0,
    }
}

/// The organiser's copy of the graph data (`Graph_prepare` 0x440390), as laid out from `+0x3CAC`: [0] the history
/// count `+0x3CAC`, then 7 categories of 40 dwords (`+0x3CB0 + 0xA0 c`): 4 gangs x 8 weeks, then 8 weeks of the
/// local player's copy. Graph_prepare writes only the rows below the count, so the rest keeps what the organiser
/// object held: zero in a new organiser (run 49 f6: the heap block of `Window_open`'s `operator new` is not
/// cleared by `Organiser_ctor` 0x5FC220, so this is heap residue; the organiser lives one visit (state 7 of
/// 0x5E4500 closes it, `Window_close` frees it, `UI_enter_organiser` 0x738AA0 makes a new one), so a reused block
/// can carry the last visit's rows; taken as a fresh block's zeros), the previous game's rows after an in-place
/// New City / Restart / Load (the organiser stays open).
pub(super) const GRAPH_MEM: usize = graph_mem_len(4);

/// Fan, more than four gangs (run 82 aa): the copy holds `gangs` gang rows per category (`gangs` = the world's
/// `gang_bytes`, 4 in a game of up to four gangs: exactly [`GRAPH_MEM`]), then the player's copy.
pub(super) const fn graph_mem_len(gangs: usize) -> usize {
    1 + 7 * graph_stride(gangs)
}

/// The dwords of one category of the copy: `gangs` x 8 weeks + the player's 8 (40 for four gangs).
pub(super) const fn graph_stride(gangs: usize) -> usize {
    8 * gangs + 8
}

/// The gang rows of a copy, from its length (4 for [`GRAPH_MEM`]).
pub(super) fn graph_gangs(mem: &[i32]) -> usize {
    (mem.len().saturating_sub(1) / 7 / 8).saturating_sub(1).max(1)
}

/// `Graph_prepare` 0x440390 into `mem` (see [`GRAPH_MEM`]) for world `w` with the local player `player` (game
/// `+0x505`).
pub(super) fn graph_prepare(mem: &mut [i32], w: &sim::world::World, player: usize) {
    let data = pages::graph_data(w);
    let gangs = graph_gangs(mem);
    let stride = graph_stride(gangs);
    let count = data[0].first().map_or(0, |r| r.len());
    mem[0] = w.game.report.v_320 as i32;
    for (c, cat) in data.iter().enumerate() {
        let base = 1 + stride * c;
        for (g, rows) in cat.iter().enumerate().take(gangs) {
            for (r, &v) in rows.iter().enumerate().take(8) {
                mem[base + 8 * g + r] = v as i32;
            }
        }
        // the local player's copy (power: his gang's row of the shares; the others: switch on +0x505, nothing
        // for a slot above 3)
        if player < gangs {
            for r in 0..count.min(8) {
                mem[base + 8 * gangs + r] = mem[base + 8 * player + r];
            }
        }
    }
}

/// The value 0x704E30 reads for gang `g` in category `cat` (0 power, 1 net worth, 2 blocks): row `count − 1` of the
/// organiser's copy with the live history count (`DAT_007C0038 +0x320`). Week 1 already has a row (`Game_new_city`
/// step 22 runs `History_week` 0x43B370; every shipped scenario and tutorial file has count 1 or 2: run 34 AF), so
/// in play the count is at least 1. With count 0 (no shipped file, no start) it would be index −1:
/// the dword before the gang's row, i.e. the count `+0x3CAC` for the power of gang 0, the previous gang's week-8
/// slot for gangs 1..3, and the player's copy's week-8 slot of the previous category for gang 0's net worth /
/// blocks.
pub(super) fn graph_value(mem: &[i32], live_count: i32, cat: usize, g: usize) -> i32 {
    let at = 1 + graph_stride(graph_gangs(mem)) as i64 * cat as i64 + 8 * g as i64 + i64::from(live_count) - 1;
    usize::try_from(at).ok().and_then(|i| mem.get(i)).copied().unwrap_or(0)
}

/// Independent text is printable ASCII, so its colour slot lacks the
/// bitmap font's escape. Don't measure or draw the index as a letter.
fn standings_colour(template: &str, index: u8) -> String {
    if template.contains("\u{2}%c") { char::from(index).to_string() } else { String::new() }
}

/// The text of the Objectives window, `OrgOptions_objectives_text` 0x704E30 (thiscall on the organiser, argument
/// the window). Headings, row templates and scenario footer format are loaded from the installed executable by
/// virtual address; no original wording is stored in the port. The objective byte selects normal/scenario,
/// territory, wealth or power presentation; unsupported bytes leave the body empty. Rows use the organiser's graph
/// copy at live history count − 1 (see [`graph_value`]), the original present/not-out filter and stable descending
/// order. Templates also supply bitmap-text control codes and spacing; scenario body text is game `+0x86D8`.
pub(super) fn objectives_text(s: &Session, mem: &[i32]) -> String {
    let w = &s.world;
    let st = &w.game.settings;
    let obj = (st.g_25a8[0] & 0xFF) as usize;
    let objective = st.objective.as_deref().map(|b| b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>());
    let live = w.game.report.v_320 as i32;
    let value = |cat: usize, g: usize| graph_value(mem, live, cat, g);
    const HEAD: [u32; 4] = [0x7BDE48, 0x7BDF24, 0x7BE004, 0x7BE0E4];
    const SUBHEAD: [u32; 4] = [0x7BDE78, 0x7BDF5C, 0x7BE040, 0x7BE128];
    const ROWS: [[u32; 4]; 4] = [
        [0x7BDE94, 0x7BDEB8, 0x7BDEDC, 0x7BDF00],
        [0x7BDF74, 0x7BDF98, 0x7BDFBC, 0x7BDFE0],
        [0x7BE054, 0x7BE078, 0x7BE09C, 0x7BE0C0],
        [0x7BE144, 0x7BE168, 0x7BE18C, 0x7BE1B0],
    ];
    let mut text = match obj {
        0 => {
            let head = if objective.is_some() { format!("{}\n\n", formats::tables::ui_text::exe(0x7BDE38)) }
                else { formats::tables::ui_text::exe(HEAD[0]).to_string() };
            format!("{head}{}", formats::tables::ui_text::exe(SUBHEAD[0]))
        }
        1 => formats::tables::exe_news::format_with(formats::tables::ui_text::exe(HEAD[1]), &[&(st.g_25a8[1] as i32).to_string()]) + formats::tables::ui_text::exe(SUBHEAD[1]),
        2 => formats::tables::exe_news::format_with(formats::tables::ui_text::exe(HEAD[2]), &[&crate::setup::money(st.g_25a8[2] as i32)]) + formats::tables::ui_text::exe(SUBHEAD[2]),
        3 => formats::tables::exe_news::format_with(formats::tables::ui_text::exe(HEAD[3]), &[&(st.g_25a8[3] as i32).to_string()]) + formats::tables::ui_text::exe(SUBHEAD[3]),
        _ => String::new(),
    };
    let (cat, check) = match obj {
        0 => (0, true),
        1 => (2, true),
        2 => (1, true),
        3 => (0, false),
        _ => (0, false),
    };
    let mut lines: Vec<(i32, String)> = Vec::new();
    if obj <= 3 {
        for g in 0..w.gang_bytes() {
            let Some(slot) = w.gangs.get(g) else { continue };
            if check && w.is_removed(slot.boss) {
                continue;
            }
            if w.obj(slot.boss).data.life_state() == Some(2) {
                continue;
            }
            let gd = sim::week::gang_data(w, g);
            let name = |b: &[u8]| b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>();
            let colour = super::gang_ink_index(w, usize::from(gd.gang_index));
            let v = value(cat, g);
            // the exe has one row template per gang slot, all alike; Fan gangs 5..8 take the last one
            let template = formats::tables::ui_text::exe(ROWS[obj][g.min(ROWS[obj].len() - 1)]);
            let line = formats::tables::exe_news::format_with(
                &template.replace("%c", "%s"),
                &[
                    &standings_colour(template, colour),
                    &name(&gd.first_name),
                    &name(&gd.nick_name),
                    &name(&gd.second_name),
                    &v.to_string(),
                ],
            );
            lines.push((v, line));
        }
    }
    // largest first; `sort_by` is stable, so ties keep the gang order
    lines.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, l) in lines {
        text.push_str(&l);
    }
    if let Some(o) = objective {
        let footer = formats::tables::ui_text::exe(0x7BE1D4).replace("%c", "%s");
        text.push_str(&formats::tables::exe_news::format_with(&footer, &["\u{1}"]));
        text.push_str(&o);
    }
    text
}

/// 0x5BC050: the already-running question of an Own business card (class 3, order 2) whose target tile has a
/// controller (tile slot `+0xA8`) other than the player's gang (game `+0x210`): "Are you sure? %s %s is already
/// running this place." (first name vt +0x70(0xF), surname vt +0x74(0xF)), or with the nickname "%s \"%s\" %s" for
/// the hood types 0x1A..0x1F (`Person_is_hood_class` 0x712D30; a gang object 0x1E speaks with its boss's names).
pub(super) fn running_text(s: &Session, card: &sim::plans::world::OrderCard) -> Option<String> {
    if card.kind != 2 {
        return None;
    }
    let w = &s.world;
    let ctl = sim::tick::tile_virtuals::LazyAnchors::new(None).controller(w, card.pos.x, card.pos.y)?;
    if ctl == super::player_gang(s) {
        return None;
    }
    let text = |b: &[u8]| b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>();
    // the box's own text (0x7A4418 with a nickname, 0x7A4450 without) from the exe
    let say = |va: u32, args: &[&str]| formats::tables::exe_news::format_with(formats::tables::ui_text::exe(va), args);
    if let Some(g) = w.gangs.iter().position(|sl| sl.boss == ctl) {
        let gd = sim::week::gang_data(w, g);
        return Some(say(0x7A4418, &[&text(&gd.first_name), &text(&gd.nick_name), &text(&gd.second_name)]));
    }
    let hood = w.obj(ctl).class.type_id().is_some_and(|t| (0x1A..0x20).contains(&t));
    if hood {
        if let Some((f, n, l)) = crate::names::parts(w, ctl) {
            return Some(say(0x7A4418, &[&f, &n, &l]));
        }
    }
    let (f, l) = crate::names::first_last(w, ctl).unwrap_or_default();
    Some(say(0x7A4450, &[&f, &l]))
}

/// The stance names of 0x750750's first-week box (0x7C0E1C..; another value: the empty string 0x7C0E4C).
static STANCE_NAMES: std::sync::LazyLock<[&str; 5]> = std::sync::LazyLock::new(|| [
    formats::tables::ui_text::exe(0x7C0E1C),
    formats::tables::ui_text::exe(0x7C0E28),
    formats::tables::ui_text::exe(0x7C0E30),
    formats::tables::ui_text::exe(0x7C0E3C),
    formats::tables::ui_text::exe(0x7C0E48),
]);

/// 0x750750's change message for gang stance `old` -> `new` (towards the player), `None` for the pairs its switch
/// sends to the default (equal stances, values above 4): the buffer then keeps its last text.
fn stance_change_message(old: u8, new: u8) -> Option<&'static str> {
    const ALLY_OFF: &str = "%s has canceled the alliance! ";
    const BLOOD: &str = "%s is after our blood! ";
    const ALLY: &str = "%s has offered an alliance! ";
    const AWAY: &str = "%s has told us to stay away! ";
    const PEACE: &str = "%s wants to make peace! ";
    const CEASE: &str = "%s has called a Cease-Fire! ";
    Some(match (old, new) {
        (0, 1..=3) => ALLY_OFF,
        (0..=3, 4) => BLOOD,
        (1..=4, 0) => ALLY,
        (1, 2 | 3) | (2, 3) => AWAY,
        (2..=4, 1) => PEACE,
        (3 | 4, 2) => CEASE,
        (4, 3) => "%s has called off the war!",
        _ => return None,
    })
}

/// The text of the "DIPLOMACY" box that `Organiser_open` 0x5FD740 opens through 0x750750 (run 82 l, decompile;
/// the gang list is `Org_diplo_init` 0x74EDA0 on the organiser's `+0x429C`). The three "other" gangs are game
/// `+0x1FC + 4 k` for k = 1, 2, 3 (local gang 0 and, an original slip, 3: gang 3 then lists itself and not gang 0),
/// 0, 2, 3 (local gang 1) or 0, 1, 3 (local gang 2); per gang its stance towards the player before the week's
/// diplomacy (`+0x4C3 + me`) and now (`+0x4BB + me`).
///
/// - Week 0 (game `+0x2594` = 0): every one of the three, `"\x02%c\"%s\" %s:"` + 10 × code 1 + `"%s\n"` (gang
///   colour 0x7AF9FC[`Game_gang_colour`], nickname vt `+0x12C`, surname vt `+0x74`(0xF), the stance name).
/// - Later weeks: only when a gang that is not out (`+0x24 & 0x38000000 != 0x10000000`) changed its stance; one
///   message per such gang (a feud line with the surname), separated by "\n", and the last
///   character of the whole text cut off (the last line loses its final mark).
///
/// `None`: no box.
pub(super) fn diplomacy_text(w: &sim::world::World) -> Option<String> {
    let me = w.values.g_505;
    let ks: Vec<usize> = match me {
        // Fan, more than four gangs (run 82 aa): every other gang
        _ if w.gang_count() > sim::gang_slots::ORIGINAL_GANGS => (0..w.gang_count()).filter(|&k| k != usize::from(me)).collect(),
        0 | 3 => vec![1, 2, 3],
        1 => vec![0, 2, 3],
        2 => vec![0, 1, 3],
        _ => return None,
    };
    let me = usize::from(me);
    let name = |b: &[u8]| b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>();
    let mut gangs = Vec::new();
    for k in ks {
        let slot = w.gangs.get(k)?;
        let gd = sim::week::gang_data(w, k);
        let (old, new) = (gd.last_stance[me], gd.stance[me]);
        let out = w.obj(slot.boss).data.life_state() == Some(2);
        gangs.push((gd, old, new, out));
    }
    if w.game.city.g_2594 == 0 {
        let mut text = String::new();
        for (gd, _, new, _) in &gangs {
            let colour = super::gang_ink_index(w, usize::from(gd.gang_index));
            let stance = STANCE_NAMES.get(usize::from(*new)).copied().unwrap_or("");
            text += &format!("\u{2}{}\"{}\" {}:{}{stance}\n", char::from(colour), name(&gd.nick_name), name(&gd.second_name), "\u{1}".repeat(10));
        }
        return Some(text);
    }
    if !gangs.iter().any(|&(_, old, new, out)| old != new && !out) {
        return None;
    }
    let (mut text, mut last, mut n) = (String::new(), String::new(), 0);
    for (gd, old, new, out) in &gangs {
        if old == new || *out {
            continue;
        }
        if n > 0 {
            text.push('\n');
        }
        n += 1;
        if let Some(m) = stance_change_message(*old, *new) {
            last = m.replace("%s", &name(&gd.second_name));
        }
        text += &last;
    }
    text.pop();
    Some(text)
}

impl Organiser {
    /// `Organiser_open` 0x5FD740 calls 0x750750 after the pages are made: the "DIPLOMACY" box (window type 0xE at
    /// the `+0x1410 +0x40C` record's rectangle, `MessageBox_open` with button set 0, `Window_center`, the title in
    /// colour 3, centred) when [`diplomacy_text`] has something to say. Before run 82 l the port never showed it
    /// (player report: no pop-up when another gang changes its stance).
    pub fn diplomacy_box(&mut self, s: &Session) {
        if let Some(text) = diplomacy_text(&s.world) {
            self.open_box(Ask::Diplomacy, text, W_LOAD, 0, Some(formats::tables::ui_text::exe(0x7C0E6C).into()));
        }
    }

    /// Opens a box at the place its kind opens at (see [`Self::open_box_at`]).
    pub(super) fn open_box(&mut self, ask: Ask, text: impl Into<String>, w: (i32, i32), set: i32, title: Option<String>) {
        let place = ask.place();
        self.open_box_at(ask, text, w, set, title, place);
    }

    /// Opens a box into its handle; a box already in that handle is orphaned (it stays up, answering nobody).
    pub(super) fn open_box_at(&mut self, ask: Ask, text: impl Into<String>, w: (i32, i32), set: i32, title: Option<String>, place: Place) {
        let slot = ask.slot();
        for b in self.boxes.iter_mut().filter(|b| b.slot == slot) {
            b.slot = Slot::Orphan;
        }
        self.box_seq += 1;
        let draggable = ask != Ask::Objectives;
        let modal = ask != Ask::Objectives;
        self.boxes.push(OrgBox { id: self.box_seq, ask, slot, text: text.into(), title, w, set, place, draggable, pos: None, size: (0, 0), press: None, frames: Vec::new(), modal });
    }

    /// The modal window (`DAT_007B3B84`): `UI_frame` 0x62D850 gives it to the first window whose state `+0x3C`
    /// (window `+0x3C`, set by `MessageBox_open` 0x4A5800) is set while none holds it, and frees it when that
    /// window closes (`Window_close` 0x62E360); so the oldest open modal box.
    pub(super) fn modal_box(&self) -> Option<u32> {
        self.boxes.iter().find(|b| b.modal).map(|b| b.id)
    }

    /// The zone under the mouse as the window manager hands it out: while a modal box is open only that window is
    /// hit-tested (`UI_frame` 0x62D850 skips every other window, so the organiser page, the windows over it and a
    /// newer box get no mouse: `+0xC` stays 0 and their updates take no click); otherwise the top zone.
    pub(super) fn mouse_hit(&self, x: i32, y: i32) -> Option<Btn> {
        let Some(m) = self.modal_box() else { return self.hit(x, y) };
        let (x, y) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        self.buttons
            .iter()
            .rev()
            .filter(|z| matches!(z.4, Btn::BoxBtn(id, _) | Btn::BoxClose(id) | Btn::BoxFrame(id) if id == m))
            .find(|&&(bx, by, bw, bh, _)| x >= bx && y >= by && x < bx + bw && y < by + bh)
            .map(|z| z.4)
    }

    /// A modal box is open and (x, y) is not on it: the press, release, right button and cursor reach nothing (no
    /// window is hovered; the cursor is the "no" arrow 9).
    pub fn modal_blocks(&self, x: i32, y: i32) -> bool {
        self.modal_box().is_some() && self.mouse_hit(x, y).is_none()
    }

    /// `Window_close` of the box in handle `slot` (if any).
    pub(super) fn close_slot(&mut self, slot: Slot) {
        self.boxes.retain(|b| b.slot != slot);
    }

    /// A box is open.
    pub fn box_open(&self) -> bool {
        !self.boxes.is_empty()
    }

    /// The top box's text, for scripts and tests.
    #[cfg(test)]
    pub fn box_text(&self) -> Option<&str> {
        self.boxes.last().map(|b| b.text.as_str())
    }

    /// Every open box's text, bottom to top (scripts).
    pub fn box_texts(&self) -> Vec<String> {
        self.boxes.iter().map(|b| b.text.clone()).collect()
    }

    /// Play-tests (`boxinfo`): the open already-running box's card place, its controller (vt `+0xA8`) and the
    /// controller's gang (the player's gang object: `mine`).
    pub fn running_box_info(&self, s: &Session) -> Option<String> {
        self.boxes.iter().find_map(|b| match &b.ask {
            Ask::Running(lt, card) => {
                let w = &s.world;
                let ctl = sim::tick::tile_virtuals::LazyAnchors::new(None).controller(w, card.pos.x, card.pos.y);
                let gang = ctl.and_then(|c| if w.gangs.iter().any(|g| g.boss == c) { Some(c) } else { sim::actions::gang_of(w, c) });
                let mine = gang == Some(super::player_gang(s));
                Some(format!("lieutenant #{} place {},{} controller {:?} gang {:?} mine {mine}", lt.0, card.pos.x, card.pos.y, ctl.map(|c| c.0), gang.map(|g| g.0)))
            }
            _ => None,
        })
    }

    /// The box holding handle `slot` (not an orphan).
    pub(super) fn box_in(&self, slot: Slot) -> Option<&OrgBox> {
        self.boxes.iter().find(|b| b.slot == slot)
    }

    /// The point is on an open box (its frame, close box or buttons).
    pub fn box_at(&self, x: i32, y: i32) -> bool {
        matches!(self.hit(x, y), Some(Btn::BoxBtn(..) | Btn::BoxFrame(_) | Btn::BoxClose(_)))
    }

    /// Box `b` laid out on the screen (`sw` x `sh` pixels, 640 or 800 wide): 0x4A5830 with the width of the set in
    /// use; the frame where it opened (centred or at its record) or where a drag left it.
    fn box_layout(&self, b: &OrgBox, art: &Art, sw: i32, sh: i32) -> MsgBox {
        let w = if self.small { b.w.1 } else { b.w.0 };
        let w = if matches!(b.place, Place::Centre) {
            MsgBox::fit_width(art, w, &b.text, b.title.as_deref())
        } else {
            w
        };
        let mut mb = MsgBox::new(art, 0, 0, w, 2, &b.text, b.set);
        let (x, y) = b.pos.unwrap_or_else(|| match b.place {
            Place::Centre => mb.centred(art, (sw, sh)),
            Place::Rec((r800, r640), offset) => {
                if self.small {
                    r640
                } else if offset {
                    (r800.0 + self.ox, r800.1 + self.oy)
                } else {
                    r800
                }
            }
        });
        // `Window_base_ctor` 0x736DA0: a negative x / y becomes 0
        mb.x = x.max(0);
        mb.y = y.max(0);
        mb
    }

    /// Draws the open boxes over everything (screen pixels, 640 or 800 wide), oldest first, and pushes their zones
    /// last: per box the rest of the frame (it takes the clicks it covers), the close box (zone 400) and the
    /// buttons; the newest box's zones are found first.
    pub(super) fn box_draw(&mut self, f: &mut Frame, art: &Art) {
        // the zones follow the organiser's layout, not the frame's flag: `draw_pages` leaves `f.small` off, and zones
        // stored in 640 pixels would then be hit-tested as virtual ones (the buttons answered up and left of the art)
        let small = self.small;
        let was = f.small;
        let (sw, sh) = if self.small { (640, 480) } else { (f.w, f.h) };
        self.box_screen = (sw, sh);
        let bd = Borders::of(art);
        self.box_borders = bd;
        let v = |x: i32, y: i32, w: i32, h: i32| {
            if small {
                use crate::org_rec::virt_640 as vt;
                (vt(x), vt(y), vt(x + w) - vt(x), vt(y + h) - vt(y))
            } else {
                (x, y, w, h)
            }
        };
        let mut zones = Vec::new();
        for i in 0..self.boxes.len() {
            // Measure printed boxes with the window font used below.
            if art.print_ui {
                art.use_org_font.set(false);
            }
            let mut mb = self.box_layout(&self.boxes[i], art, sw, sh);
            let b = &mut self.boxes[i];
            b.pos = Some((mb.x, mb.y));
            b.size = (mb.w, mb.h);
            b.frames = mb.buttons.iter().map(|&(fr, _)| fr).collect();
            mb.pressed = b.press.flatten();
            f.small = false;
            art.use_org_font.set(false);
            mb.draw(f, art);
            if let Some(t) = &b.title {
                crate::winframe::draw_title(f, art, mb.x, mb.y, mb.w, mb.style, t, 1, 0);
            }
            f.small = was;
            let r = v(mb.x, mb.y, mb.w + bd.left + bd.right, mb.h + bd.title + bd.edge);
            zones.push((r.0, r.1, r.2, r.3, Btn::BoxFrame(b.id)));
            let r = v(mb.x + bd.left, mb.y + bd.edge, 0x19, bd.title - bd.edge);
            zones.push((r.0, r.1, r.2, r.3, Btn::BoxClose(b.id)));
            let (cx, cy) = mb.client();
            for (k, &(fr, bx)) in mb.buttons.iter().enumerate() {
                let Some(sp) = art.buttons.get(fr) else { continue };
                let r = v(cx + bx + i32::from(sp.x), cy + mb.button_y + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h));
                zones.push((r.0, r.1, r.2, r.3, Btn::BoxBtn(b.id, k as u8)));
            }
        }
        self.buttons.extend(zones);
    }

    fn box_index(&self, id: u32) -> Option<usize> {
        self.boxes.iter().position(|b| b.id == id)
    }

    /// A left press on a box at frame pixel (x, y): the press flag and the button under it; on the title bar of a
    /// draggable box a drag starts (`Window_drag_begin` 0x7360C0, zone 0x192); the close box closes it.
    pub(super) fn box_press(&mut self, s: &mut Session, b: Btn, x: i32, y: i32) -> Click {
        match b {
            Btn::BoxClose(id) => self.box_closed(s, id),
            Btn::BoxBtn(id, i) => {
                if let Some(k) = self.box_index(id) {
                    self.boxes[k].press = Some(Some(usize::from(i)));
                }
            }
            Btn::BoxFrame(id) => {
                if let Some(k) = self.box_index(id) {
                    let bx = &mut self.boxes[k];
                    bx.press = Some(None);
                    if let (true, Some((fx, fy))) = (bx.draggable, bx.pos) {
                        let zone = crate::windrag::hit_test((fx, fy, bx.size.0, bx.size.1), self.box_borders, 2, x, y);
                        self.box_drag = Drag::begin(zone, true, false, x, y).map(|d| (id, d));
                    }
                }
            }
            _ => {}
        }
        Click::None
    }

    /// The held mouse at frame pixel (x, y): a box drag follows it (`Window_drag_move` 0x736110).
    pub(super) fn box_held(&mut self, x: i32, y: i32) {
        let Some((id, mut d)) = self.box_drag else { return };
        let Some(k) = self.box_index(id) else {
            self.box_drag = None;
            return;
        };
        let b = &mut self.boxes[k];
        let Some((bx, by)) = b.pos else { return };
        let mut g = Geom::new(bx, by, b.size.0, b.size.1, self.box_screen);
        g.x = bx;
        g.y = by;
        d.step(&mut g, self.box_borders, self.box_screen, x, y);
        b.pos = Some((g.x, g.y));
        self.box_drag = Some((id, d));
    }

    /// The left release after a press in a box: a drag ends; the answer of the button under the mouse when the
    /// press was in the same box.
    pub(super) fn box_release(&mut self, s: &mut Session, x: i32, y: i32) -> Option<Click> {
        if let Some((id, _)) = self.box_drag.take() {
            self.box_held(x, y);
            if let Some(k) = self.box_index(id) {
                self.boxes[k].press = None;
            }
            self.box_drag = None;
            return Some(Click::None);
        }
        let k = self.boxes.iter().rposition(|b| b.press.is_some())?;
        self.boxes[k].press = None;
        let id = self.boxes[k].id;
        let Some(Btn::BoxBtn(bid, i)) = self.mouse_hit(x, y) else { return Some(Click::None) };
        if bid != id {
            return Some(Click::None);
        }
        let code = self.boxes[k].frames.get(usize::from(i)).map_or(0, |&fr| answer(fr));
        Some(self.box_answer(s, id, code))
    }

    /// Enter (`DAT_008FCC2C` held, then released): every open box answers with its first button (0 without
    /// buttons), oldest first.
    pub fn box_enter(&mut self, s: &mut Session) -> Click {
        let ids: Vec<(u32, u8)> = self.boxes.iter().map(|b| (b.id, crate::msgbox::button_set(b.set).first().map_or(0, |&fr| answer(fr)))).collect();
        let mut out = Click::None;
        for (id, code) in ids {
            if self.box_index(id).is_some() {
                let c = self.box_answer(s, id, code);
                if !matches!(c, Click::None) {
                    out = c;
                }
            }
        }
        out
    }

    /// The close box (zone 400): the window closes itself, message 1 to the organiser by the handle.
    fn box_closed(&mut self, s: &mut Session, id: u32) {
        let Some(k) = self.box_index(id) else { return };
        let b = self.boxes.remove(k);
        match b.slot {
            // 0x703A20
            Slot::H4290 => {
                self.opts.panel = OptPanel::None;
                self.opts.slot = None;
            }
            // the save error box: `+0x4298` 8 -> 7
            Slot::H4244 => {
                if self.flow.leave == 8 {
                    self.flow.leave = 7;
                }
            }
            // 0x5BA550: the queued plan taken back
            Slot::H3178 => self.again_answer(s, &b.ask, false),
            Slot::H14C0 => {
                if matches!(b.ask, Ask::Act(..)) {
                    self.pending = None;
                }
            }
            Slot::H423C | Slot::H42B0 | Slot::Orphan => {}
        }
    }

    /// Message 7 from box `id` with `code` (2 = Yes): `Organiser_on_message` 0x5FF120 by the box's handle. An orphan
    /// gets no answer (it stays up).
    pub(super) fn box_answer(&mut self, s: &mut Session, id: u32, code: u8) -> Click {
        let Some(k) = self.box_index(id) else { return Click::None };
        let yes = code == 2;
        match self.boxes[k].slot {
            Slot::Orphan => return Click::None,
            // 0x704150 (Yes) / 0x704130 (No, Cancel) / 0x7041C0 (OK) close; other answers leave it up
            Slot::H423C => {
                if !matches!(code, 1..=4) {
                    return Click::None;
                }
                let b = self.boxes.remove(k);
                if yes {
                    match b.ask {
                        Ask::Load(k) => self.flow.work = Some((Job::Load(k), false)),
                        Ask::Overwrite(k) => self.flow.work = Some((Job::Save(k), false)),
                        _ => {}
                    }
                }
                return Click::None;
            }
            Slot::H4290 => {
                self.boxes.remove(k);
                self.opts.panel = OptPanel::None;
                self.opts.slot = None;
                return Click::None;
            }
            Slot::H4244 => {
                self.boxes.remove(k);
                if self.flow.leave == 8 {
                    self.flow.leave = 7;
                }
                return Click::None;
            }
            Slot::H42B0 => {
                self.boxes.remove(k);
                return Click::None;
            }
            Slot::H3178 => {
                let b = self.boxes.remove(k);
                if code == 2 || code == 3 {
                    self.again_answer(s, &b.ask, yes);
                }
                return Click::None;
            }
            Slot::H14C0 => {}
        }
        let b = self.boxes.remove(k);
        match b.ask {
            // 0x704530 (single player): the quit flag and `+0x4298` = 4
            Ask::Quit if yes => {
                self.flow.leave = 4;
                self.flow.quit = true;
            }
            // 0x5EE440: the saving box and `+0x4298` = 5
            Ask::Begin if yes => {
                self.show_saving();
                self.flow.leave = 5;
            }
            // 0x704570 / 0x704750: the status box at the `+0x40C` record, `+0x4238` = 9 / 7
            Ask::NewCity if yes => {
                self.open_box(Ask::Status(Slot::H423C), generating_text(), W_LOAD, 9003, None);
                self.flow.work = Some((Job::NewCity, false));
            }
            Ask::Restart if yes => {
                self.open_box(Ask::Status(Slot::H423C), regenerating_text(), W_LOAD, 9003, None);
                self.flow.work = Some((Job::Restart, false));
            }
            Ask::Act(a, id) => {
                // the card's pressed Sack / Kill (`+0x1451` / `+0x1452`) comes up with the box
                self.pending = None;
                if yes {
                    // run 78 h: on the Recruit page the selected candidate stays (`act_on`)
                    match id.filter(|&i| !s.world.is_removed(i)) {
                        Some(id) => self.act_on(s, a, id),
                        None => self.act(s, a),
                    }
                }
            }
            // 0x5B9A00 -> 0x5B9C00: the order goes on
            Ask::Running(lt, card) if yes => {
                if !s.world.is_removed(lt) {
                    let g = super::player_gang(s);
                    self.card_give(s, g, lt, card);
                }
            }
            _ => {}
        }
        Click::None
    }

    /// 0x704420: the saving box (set 9003) at the `+0x1410 +0x414` record into `+0x4244` (closing a box there).
    fn show_saving(&mut self) {
        // A multiplayer organiser does not autosave. Only the host writes checkpoints, separately.
        if crate::multiplayer::commands::capturing() {
            return;
        }
        self.close_slot(Slot::H4244);
        self.open_box(Ask::Status(Slot::H4244), *SAVING, W_SAVING, 9003, None);
    }

    /// The streets button (zone 400): `+0x4298` = 4; the next update asks.
    pub(super) fn hit_streets(&mut self) {
        self.flow.leave = 4;
    }

    /// Update states that still step on their own (work queued, leave states 4..7).
    pub fn busy(&self) -> bool {
        self.flow.work.is_some() || matches!(self.flow.leave, 4..=7)
    }

    /// Tests: the top box answers `code`.
    #[cfg(test)]
    pub(super) fn top_answer(&mut self, s: &mut Session, code: u8) -> Click {
        match self.boxes.last().map(|b| b.id) {
            Some(id) => self.box_answer(s, id, code),
            None => Click::None,
        }
    }

    /// Tests: `n` updates; the last click that was not `None`.
    #[cfg(test)]
    pub(super) fn updates(&mut self, s: &mut Session, n: usize) -> Click {
        let mut out = Click::None;
        for _ in 0..n {
            let c = self.update(s);
            if !matches!(c, Click::None) {
                out = c;
            }
        }
        out
    }

    /// One organiser update's state steps (call once per frame): `Organiser_update` 0x5E4500's leave states
    /// `+0x4298` (on every page), then `OrgOptions_update` 0x5EC440's `+0x4238` work (left page 0xD only).
    /// `Click::Autosave` asks the caller for `Organiser_autosave` 0x7041E0 and [`Self::autosave_done`].
    pub fn update(&mut self, s: &mut Session) -> Click {
        // the lieutenant card's team name box follows the shown card (teamname.rs)
        self.team_sync(s);
        match self.flow.leave {
            // 0x5E4500 case 4: without the quit flag (and `g_auto_continue`, not modelled) the Begin box (0x5EE370,
            // state 3); with it (single player) the saving box and state 5
            4 => {
                if self.flow.quit {
                    self.show_saving();
                    self.flow.leave = 5;
                } else {
                    self.begin_week(s);
                    self.flow.leave = 3;
                }
            }
            5 => self.flow.leave = 6,
            6 => return Click::Autosave,
            // case 7 (single player): the organiser closes (`+0x34` = 1), or with the quit flag game +0x16D0 = 1
            7 => {
                self.flow.leave = 0;
                return if self.flow.quit { Click::Quit } else { Click::HitTheStreets };
            }
            _ => {}
        }
        if self.page != Page::Options {
            return Click::None;
        }
        // the Quit panel's button states come up once `+0x14C0` is free
        if self.box_in(Slot::H14C0).is_none() {
            self.opts.pressed = [false; 3];
        }
        match self.flow.work {
            Some((job, false)) => self.flow.work = Some((job, true)),
            Some((job, true)) => {
                self.flow.work = None;
                return self.run_job(s, job);
            }
            None => {}
        }
        Click::None
    }

    /// The result of the autosave asked by `Click::Autosave` (0x5E4500 case 6): saved -> state 7 (0x7041E0 closed
    /// the saving box); failed -> state 8 and the box of 0x7044B0 (its answer or close box: 7).
    pub fn autosave_done(&mut self, ok: bool) {
        if self.flow.leave != 6 {
            return;
        }
        if ok {
            self.close_slot(Slot::H4244);
            self.flow.leave = 7;
        } else {
            self.close_slot(Slot::H4244);
            self.open_box(Ask::AutosaveFailed, autosave_error_text(), W_LOAD, 0, None);
            self.flow.leave = 8;
        }
    }

    fn run_job(&mut self, s: &mut Session, job: Job) -> Click {
        match job {
            Job::Load(k) => self.load_slot(s, k),
            Job::Save(k) => self.save_slot(s, k),
            Job::Restart => {
                self.restart(s);
                // 0x704949: `Window_close`(+0x423C)
                self.close_slot(Slot::H423C);
            }
            Job::NewCity => {
                let c = self.new_city(s);
                if matches!(c, Click::None) {
                    // 0x704723: `Window_close`(+0x423C)
                    self.close_slot(Slot::H423C);
                }
                return c;
            }
        }
        Click::None
    }

    /// The repeat-order box's Yes (0x5BC030: `+0x3174` = 1, the confirm again without a second add) or No / close
    /// (0x5BA550 -> 0x5BA630: the queued plan taken back).
    fn again_answer(&mut self, s: &mut Session, ask: &Ask, yes: bool) {
        if let Ask::AgainStaff { k, law, staff, handle } = *ask {
            if yes && !s.world.is_removed(staff) {
                crate::organiser::net(crate::multiplayer::commands::Org::StaffYes { staff: staff.0, law, handle, entry: Some(k as u16) });
                self.retry_staff_yes(s, k, law, staff, handle);
            }
            return;
        }
        let Ask::Again { g, lt, id, edit_of, bomb, retry } = *ask else { return };
        if s.world.is_removed(lt) {
            return;
        }
        if yes {
            self.card_again_yes(s, g, lt, id, edit_of, bomb, retry);
        } else {
            // No removes the pending copy with the placement card still shown.
            if sim::plans::world::find_plan(&s.world, lt, id).is_some() {
                self.change_card_tiles(super::targets::TileChange::Release);
            }
            // 0x5BA550 -> 0x5BA630 returns a bomb by the card class (`+0x2DD0` = 0x15), the class the Retry Order
            // took its bomb by (bug GU9), not by the plan's type
            // (a Retry Order's repeat was confirmed by its own command, reports.rs)
            if retry.is_none() {
                crate::organiser::net(crate::multiplayer::commands::Org::Cancel { lt: lt.0, plan: id, bomb });
            }
            let _ = s.with_serial(|w, n| sim::plans::world::cancel_plan_with(w, g, lt, id, n, bomb));
        }
    }

    /// The pages of a session that replaced the old one (Organiser headers 0x5FC8F0 / 0x5FD8A0 with `News_build`
    /// and `Graph_prepare`). Everything that names objects of the old world (the selected person / lieutenant,
    /// the squad group, the hood card, the job card and its map pick, the reports, clipboard, accountant / lawyer
    /// and map-window states, the target lists) starts afresh: the object ids of a loaded game are not the old
    /// ones (run 35 A: a load after played weeks panicked on the Lieutenants page's stale squad). Kept: the page,
    /// the Options page, the boxes and update states, the fix switches, the graph copy `GRAPH_MEM` (its rows
    /// survive, confirm.rs) and the graph / map page settings.
    fn new_world(&mut self, s: &mut Session) {
        s.open_organiser();
        let old = std::mem::replace(self, Organiser::new());
        self.page = old.page;
        self.opts = old.opts;
        self.boxes = old.boxes;
        self.box_seq = old.box_seq;
        self.box_drag = old.box_drag;
        self.box_screen = old.box_screen;
        self.box_borders = old.box_borders;
        self.flow = old.flow;
        self.swap_fix = old.swap_fix;
        self.slot_fix = old.slot_fix;
        self.promotion_limit_fix = old.promotion_limit_fix;
        self.hood_overlay_fix = old.hood_overlay_fix;
        self.voice = old.voice;
        self.graph_mem = old.graph_mem;
        self.graph = old.graph;
        self.map = old.map;
        self.ticks = old.ticks;
        (self.ox, self.oy, self.small) = (old.ox, old.oy, old.small);
        (self.l, self.t, self.cw, self.r, self.bottom, self.right_edge) = (old.l, old.t, old.cw, old.r, old.bottom, old.right_edge);
        self.world_replaced = true;
    }

    /// The window loop: whether a load / new city / restart replaced the world since the last call.
    pub fn take_world_replaced(&mut self) -> bool {
        std::mem::take(&mut self.world_replaced)
    }

    /// `Graph_prepare` 0x440390 once per opening (the organiser's first draw, and after a load / restart / new city
    /// in place): the graph copy [`GRAPH_MEM`] keeps the rows it does not write.
    pub(super) fn graph_for(&mut self, s: &Session) {
        if self.graph_ready {
            return;
        }
        self.graph_ready = true;
        let len = graph_mem_len(s.world.gang_bytes());
        if self.graph_mem.len() != len {
            self.graph_mem = vec![0; len];
        }
        graph_prepare(&mut self.graph_mem, &s.world, s.player());
    }

    /// 0x7045F0 (state 9 after the new-city box): a game with an objective text (game `+0x86D8`: tutorials and the
    /// front end's scenarios) leaves for the front end (`+0x16D0` = 1) on page 6 (Tutorials, game `+0x2EC2`) or 1
    /// (Scenarios); any other game gets a new city in place from the launch block, the generator not reseeded,
    /// then `+0x4238` = 0 and `Organiser_set_pages`(0xB, 0xB) (the newspaper).
    pub(super) fn new_city(&mut self, s: &mut Session) -> Click {
        // a multiplayer game: the host asks, the other player agrees, then both PCs start a new city
        if crate::multiplayer::commands::capturing() {
            self.msg = crate::multiplayer::window::propose(crate::multiplayer::lobby::Ask::NewCity);
            return Click::None;
        }
        if let Some(page) = pages::new_city_choice(s) {
            return Click::FrontEnd(page);
        }
        let Some(g) = org_art::game_dir() else { return Click::None };
        let next = if g.is_independent() {
            crate::independent_city::replace(g, s, None)
        } else {
            pages::generated_city(g, s, s.world.rng.seed, crate::fixes::global().has("GU53"))
        };
        match next {
            Ok(ns) => {
                *s = ns;
                self.new_world(s);
                self.opts = pages::Options::default();
                self.page = Page::News;
                self.msg.clear();
            }
            Err(e) => {
                eprintln!("new city failed: {e}");
                self.msg = format!("New city failed: {e}");
            }
        }
        Click::None
    }

    /// `Game_load_dispatch` 0x7047D0 (state 7 after the restart box), [`pages::restart`]; then `+0x4238` = 0 and
    /// `Organiser_set_pages`(0xB, 0xB).
    pub(super) fn restart(&mut self, s: &mut Session) {
        // a multiplayer game: the host asks, the other player agrees, then both PCs start the game again
        if crate::multiplayer::commands::capturing() {
            self.msg = crate::multiplayer::window::propose(crate::multiplayer::lobby::Ask::Restart);
            return;
        }
        let Some(g) = org_art::game_dir() else { return };
        match pages::restart(g, s) {
            Ok(ns) => {
                *s = ns;
                self.new_world(s);
                self.opts = pages::Options::default();
                self.page = Page::News;
                self.msg.clear();
            }
            Err(e) => {
                eprintln!("restart failed: {e}");
                self.msg = format!("Restart failed: {e}");
            }
        }
    }

    /// `Organiser_load_game` 0x703BC0 (state 3 after the end-game box): `Game_load_saved` of the slot's file;
    /// success: the load-result box (OK); failure: the corrupt-save box, which asks the player to quit
    /// Gangsters and start again." (set 9000) and the launch block's game again ([`pages::load_fallback`]). The
    /// panel state `+0x4238` = 1 (the Load panel) with no slot chosen (`+0x41B4` = 0), the organiser headers and
    /// `News_build` again; the page stays.
    pub(super) fn load_slot(&mut self, s: &mut Session, k: usize) {
        // a multiplayer game: the slots are the host's multiplayer checkpoints; the host asks the other player to
        // agree, then both PCs load it
        if crate::multiplayer::commands::capturing() {
            self.opts.panel = OptPanel::Load;
            self.opts.slot = None;
            self.msg = crate::multiplayer::window::load(k);
            return;
        }
        let Some(g) = org_art::game_dir() else { return };
        let file = pages::slot_files(k + 1).into_iter().next();
        let res = match &file {
            Some(p) => Session::load(g, &p.to_string_lossy()),
            None => Err("no file in the slot".into()),
        };
        self.opts.panel = OptPanel::Load;
        self.opts.slot = None;
        match res {
            Ok(mut ns) => {
                // `Game_load_saved` rewrites the launch block (record 0 kept: session_launch.rs)
                ns.launch = crate::session_launch::LaunchBlock::after_saved_load(&ns, s.launch.leader.clone());
                ns.launch_leader = s.launch_leader.clone();
                // `Game_load_saved` reseeds the game generator only (rng.md); the CRT goes on
                ns.world.crt = s.world.crt.clone();
                *s = ns;
                self.new_world(s);
                self.msg.clear();
                let text = if s.data_changed { formats::save::mode::DATA_WARNING } else { loaded_text() };
                self.open_box(Ask::Note, text, W_LOAD, 0, None);
            }
            Err(e) => {
                eprintln!("load: {e}");
                if matches!(e.as_str(), formats::save::mode::NEED_NORMAL | formats::save::mode::NEED_INDEPENDENT) {
                    self.open_box(Ask::Note, e, W_LOAD, 0, None);
                    return;
                }
                // the loader had cleared the game (`Game_clear` 0x653560, `+0x2EC2` = 0) unless the file did not open
                let cleared = file.as_ref().is_some_and(|p| std::fs::metadata(p).is_ok());
                match pages::load_fallback(g, s, cleared) {
                    Ok(ns) => {
                        *s = ns;
                        self.new_world(s);
                    }
                    Err(e) => {
                eprintln!("load failed: {e}");
                self.msg = format!("Load failed: {e}");
            }
                }
                self.open_box(Ask::Note, corrupt_text(), W_LOAD, 9000, None);
            }
        }
    }

    /// 0x703F80 (state 6): the slot's old file deleted, the game written as `Saved Games\<name>.0<slot>` with the
    /// Save panel's name `+0x4240` (the typed one, or the slot's own; trailing spaces cut as 0x703F80 cuts them,
    /// [`pages::trim_save_name`]), the panel state back to 4 (Save) with no slot chosen; on failure the box
    /// "There was a problem saving the game, ..." (set 9000).
    pub(super) fn save_slot(&mut self, s: &mut Session, k: usize) {
        // a multiplayer game: never a save slot; the host writes a multiplayer checkpoint instead
        if crate::multiplayer::commands::capturing() {
            self.msg = crate::multiplayer::window::save();
            return;
        }
        let name = self.opts.name.take().unwrap_or_else(|| format!("Week {}", s.shown_week()));
        self.opts.panel = OptPanel::Save;
        self.opts.slot = None;
        self.opts.edit = None;
        match pages::save_slot(s, k, &pages::trim_save_name(&name)) {
            Ok(out) => self.msg = format!("Saved {}", out.display()),
            Err(e) => {
                eprintln!("save: {e}");
                self.msg.clear();
                if e == pages::OTHER_MODE_SLOT {
                    self.open_box(Ask::Note, e, W_LOAD, 0, None);
                } else {
                    self.open_box(Ask::Note, save_error_text(), W_LOAD, 9000, None);
                }
            }
        }
    }

    /// The Save panel's save into slot `k` under `name`, then the Load panel's load of that slot (the stress
    /// harness: both replace nothing the player owns, its current directory is a temp folder).
    #[cfg(test)]
    pub(crate) fn stress_save_and_load(&mut self, s: &mut Session, k: usize, name: &str) {
        self.boxes.clear();
        self.opts.name = Some(name.into());
        self.save_slot(s, k);
        assert!(self.boxes.is_empty(), "BROKEN SAVE: the Save panel failed: {:?}", self.box_texts());
        self.load_slot(s, k);
        assert!(!self.box_texts().iter().any(|t| *t == corrupt_text()) && !self.msg.starts_with("Load failed"), "BROKEN SAVE: the Load panel failed: {} {:?}", self.msg, self.box_texts());
        self.boxes.clear();
    }

    /// The "Do you really want to sack / kill \"%s\" %s?" box (nickname vt `+0x12C`, surname vt `+0x74(0xF)`) of
    /// `id` (the card's person or the selected one); the button stays pressed while it is open.
    pub(super) fn ask_sack_kill(&mut self, s: &Session, a: Act, id: Option<ObjId>, wide: (i32, i32), at: RecPos) {
        let Some(id) = id else { return };
        let w = &s.world;
        let (nick, last) = crate::names::parts(w, id).map(|(_, n, l)| (n.to_string(), l.to_string())).unwrap_or_else(|| (String::new(), super::short(w, id)));
        let verb = if a == Act::Kill { "kill" } else { "sack" };
        self.pending = Some(a);
        self.open_box_at(Ask::Act(a, Some(id)), format!("Do you really want to {verb} \"{nick}\" {last}?"), wide, 4, None, Place::Rec(at, true));
    }

    /// The streets button (zone 400 -> `+0x4298` = 4 -> 0x5EE370 without `g_auto_continue`): the
    /// working-week box, titled with the week number (game `+0x2594` + 1; a "of N" suffix with `+0x25B4` in a power short
    /// game, objective 3), colour 1, centred (`Window_set_title` 0x7389C0).
    pub(super) fn begin_week(&mut self, s: &Session) {
        let st = &s.world.game.settings;
        let week = s.world.week() + 1;
        let title = if st.g_25a8[0] & 0xFF == 3 { format!("Week {week} of {}", st.g_25a8[3] as i32) } else { format!("Week {week}") };
        self.open_box(Ask::Begin, *BEGIN, W_BEGIN, 4, Some(title));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        let art = Art::load(&g).ok().filter(|a| a.buttons.len() > 10)?;
        org_art::init(&g);
        crate::names::init(&g);
        let s = crate::testdata::session(&g, "Week 25.011")?;
        Some((art, s))
    }

    #[test]
    fn standings_do_not_print_the_colour_index() {
        assert_eq!(standings_colour("%c%s", b'X'), "");
        assert_eq!(standings_colour("\u{2}%c%s", b'X'), "X");
    }

    /// Fan, more than four gangs: the Objectives window has a row for every gang (it indexed past its four row
    /// templates and the game closed).
    #[test]
    #[cfg(feature = "fan-edition")]
    fn objectives_text_has_a_row_for_each_of_eight_gangs() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let (setup, leader) = (crate::setup::Setup::default(), crate::setup::Leader::default());
        let mut s = Session::new_city_gangs(&g, &setup, &leader, 1, &[], sim::map_size::MapSize::ORIGINAL, 8).expect("eight-gang city");
        let mut mem = vec![0; graph_mem_len(s.world.gang_bytes())];
        graph_prepare(&mut mem, &s.world, s.player());
        for objective in 0..4 {
            s.world.game.settings.g_25a8[0] = objective;
            let t = objectives_text(&s, &mem);
            let names = (0..8).map(|i| &sim::week::gang_data(&s.world, i).second_name);
            for n in names {
                let n: String = n.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
                assert!(t.contains(&n), "objective {objective}: gang {n} is missing from {t:?}");
            }
        }
    }

    fn mem_of(s: &Session) -> Vec<i32> {
        let mut m = vec![0; GRAPH_MEM];
        graph_prepare(&mut m, &s.world, s.player());
        m
    }

    fn generated_setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&[
            "--game-dir".into(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into(),
        ]).ok()?;
        let art = Art::load(&g).ok().filter(|a| a.buttons.len() > 10)?;
        org_art::init(&g);
        crate::names::init(&g);
        let s = Session::new_city(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), 1).ok()?;
        Some((art, s))
    }

    /// The change messages of 0x750750's nested switch (old stance -> new).
    #[test]
    fn stance_change_messages() {
        assert_eq!(stance_change_message(0, 2), Some("%s has canceled the alliance! "));
        assert_eq!(stance_change_message(1, 4), Some("%s is after our blood! "));
        assert_eq!(stance_change_message(3, 0), Some("%s has offered an alliance! "));
        assert_eq!(stance_change_message(1, 3), Some("%s has told us to stay away! "));
        assert_eq!(stance_change_message(2, 3), Some("%s has told us to stay away! "));
        assert_eq!(stance_change_message(4, 1), Some("%s wants to make peace! "));
        assert_eq!(stance_change_message(3, 2), Some("%s has called a Cease-Fire! "));
        assert_eq!(stance_change_message(4, 3), Some("%s has called off the war!"));
        assert_eq!(stance_change_message(2, 2), None);
        assert_eq!(stance_change_message(5, 1), None);
    }

    /// Run 82 l (player report: no pop-up when a gang changes its stance): the "DIPLOMACY" box of `Organiser_open`
    /// on "Week 25.011" — none while no other gang's stance towards the player changed; two changes: the messages
    /// with the surnames, "\n" between them, the last character cut; week 0: all three stances; the box opens with
    /// that title and closes on OK.
    #[test]
    fn diplomacy_box_on_stance_change() {
        let Some((_art, mut s)) = setup() else { return };
        let me = usize::from(s.world.values.g_505);
        let others: Vec<usize> = (0..4).filter(|&k| k != me).collect();
        let set = |s: &mut Session, k: usize, old: u8, new: u8| {
            let d = sim::week::gang_data_mut(&mut s.world, k);
            let mut b = d.last_stance.to_le_bytes();
            b[me] = old;
            d.last_stance = sim::gang_slots::GangBytes::from_le_bytes(b);
            let mut b = d.stance.to_le_bytes();
            b[me] = new;
            d.stance = sim::gang_slots::GangBytes::from_le_bytes(b);
        };
        for &k in &others {
            set(&mut s, k, 1, 1);
        }
        assert_eq!(diplomacy_text(&s.world), None);
        let surname = |s: &Session, k: usize| sim::week::gang_data(&s.world, k).second_name.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>();
        // the gangs that are not out (`+0x24 & 0x38000000 != 0x10000000`); an out gang's change gives no message
        let live: Vec<usize> = others.iter().copied().filter(|&k| s.world.obj(s.world.gangs[k].boss).data.life_state() != Some(2)).collect();
        assert!(live.len() >= 2, "two gangs in play");
        if let Some(&out) = others.iter().find(|k| !live.contains(k)) {
            set(&mut s, out, 0, 4);
        }
        set(&mut s, live[0], 1, 4);
        set(&mut s, live[1], 4, 3);
        let want = format!("{} is after our blood! \n{} has called off the war", surname(&s, live[0]), surname(&s, live[1]));
        assert_eq!(diplomacy_text(&s.world).as_deref(), Some(want.as_str()));
        let mut o = Organiser::open();
        o.diplomacy_box(&s);
        assert_eq!(
            (o.boxes.len(), o.boxes[0].title.as_deref(), o.boxes[0].set),
            (1, Some(formats::tables::ui_text::exe(0x7C0E6C)), 0)
        );
        let id = o.boxes[0].id;
        o.box_answer(&mut s, id, 4);
        assert!(o.boxes.is_empty());
        let week = s.world.game.city.g_2594;
        s.world.game.city.g_2594 = 0;
        let t = diplomacy_text(&s.world).unwrap();
        assert_eq!(t.matches('\n').count(), 3);
        assert!(t.contains(":\u{1}\u{1}\u{1}\u{1}\u{1}\u{1}\u{1}\u{1}\u{1}\u{1}War\n"), "{t:?}");
        s.world.game.city.g_2594 = week;
    }

    #[test]
    fn answers_of_the_button_frames() {
        assert_eq!([4, 6, 8, 10, 12, 14, 0].map(answer), [1, 2, 3, 4, 5, 6, 0]);
    }

    /// 0x704E30 on Week 25.011 (objective 0): the installed header, then one line per gang with its power share
    /// of the newest history row, largest first; the shares add up to 100.
    #[test]
    fn objectives_text_of_a_normal_game() {
        let Some((_, s)) = setup() else { return };
        let t = objectives_text(&s, &mem_of(&s));
        let header = format!("{}{}", formats::tables::ui_text::exe(0x7BDE48), formats::tables::ui_text::exe(0x7BDE78));
        assert!(t.starts_with(&header), "{t:?}");
        let data = pages::graph_data(&s.world);
        let lines: Vec<&str> = t.lines().skip(4).collect();
        let alive: Vec<usize> = (0..4).filter(|&g| s.world.obj(s.world.gangs[g].boss).data.life_state() != Some(2)).collect();
        assert_eq!(lines.len(), alive.len(), "{t:?}");
        let mut vals: Vec<i64> = Vec::new();
        for l in &lines {
            assert!(l.starts_with('\u{2}'));
            assert!(l.contains(&"\u{1}".repeat(14)));
            vals.push(l.rsplit(": ").next().unwrap().trim_end_matches('%').parse().unwrap());
        }
        assert!(vals.windows(2).all(|w| w[0] >= w[1]), "{vals:?}");
        let mut want: Vec<i64> = alive.iter().map(|&g| *data[0][g].last().unwrap()).collect();
        want.sort_by(|a, b| b.cmp(a));
        assert_eq!(vals, want);
        assert!(vals.iter().sum::<i64>() <= 100);
        let gd = sim::week::gang_data(&s.world, 0);
        let first: String = gd.first_name.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
        assert!(lines.iter().any(|l| l.contains(&first)));
    }

    /// The short games: territory (blocks, no percent), wealth (`Money_format` target, net worth), power (week
    /// target); an objective text: "Scenarios" and the text after "\x02\x01\n".
    #[test]
    fn objectives_text_of_short_games_and_scenarios() {
        let Some((_, mut s)) = setup() else { return };
        let m = mem_of(&s);
        s.world.game.settings.g_25a8[..4].copy_from_slice(&[1, 300, 0, 0]);
        let t = objectives_text(&s, &m);
        let expected = formats::tables::exe_news::format_with(formats::tables::ui_text::exe(0x7BDF24), &["300"])
            + formats::tables::ui_text::exe(0x7BDF5C);
        assert!(t.starts_with(&expected), "{t:?}");
        assert!(!t.contains('%'));
        let blocks: Vec<i64> = (0..4).map(|g| *pages::graph_data(&s.world)[2][g].last().unwrap()).collect();
        assert!(t.contains(&format!(": {}\n", blocks.iter().max().unwrap())));
        s.world.game.settings.g_25a8[..4].copy_from_slice(&[2, 0, 250_000, 0]);
        let expected = formats::tables::exe_news::format_with(formats::tables::ui_text::exe(0x7BE004), &[&crate::setup::money(250_000)])
            + formats::tables::ui_text::exe(0x7BE040);
        assert!(objectives_text(&s, &m).starts_with(&expected));
        s.world.game.settings.g_25a8[..4].copy_from_slice(&[3, 0, 0, 40]);
        let expected = formats::tables::exe_news::format_with(formats::tables::ui_text::exe(0x7BE0E4), &["40"])
            + formats::tables::ui_text::exe(0x7BE128);
        assert!(objectives_text(&s, &m).starts_with(&expected));
        s.world.game.settings.g_25a8[..4].copy_from_slice(&[0, 0, 0, 0]);
        s.world.game.settings.objective = Some(b"Kill them all.\0".to_vec());
        let t = objectives_text(&s, &m);
        let expected = format!("{}\n\n{}", formats::tables::ui_text::exe(0x7BDE38), formats::tables::ui_text::exe(0x7BDE78));
        assert!(t.starts_with(&expected), "{t:?}");
        assert!(t.ends_with("\u{2}\u{1}\nKill them all."), "{t:?}");
    }

    /// Week 1 (history count 0): 0x704E30 reads index -1 of the organiser's graph copy. In a new organiser that is
    /// the count (0) for gang 0 and zeros; after an in-place new city (the organiser stays, `Graph_prepare` writes
    /// only the count) gang g >= 1 shows gang g - 1's week-8 slot of the old game, gang 0's net worth / blocks the
    /// player's copy of the category before.
    #[test]
    fn objectives_in_week_one_read_index_minus_one() {
        let Some((_, mut s)) = setup() else { return };
        assert_eq!(s.world.game.report.v_320, 8, "Week 25.011 has the full history");
        let mut m = mem_of(&s);
        let old = m.clone();
        s.world.game.report.v_320 = 0;
        graph_prepare(&mut m, &s.world, s.player());
        assert_eq!(m[0], 0);
        assert_eq!(m[1..], old[1..], "no row written");
        let at = |c: usize, g: usize, r: usize| old[1 + 40 * c + 8 * g + r];
        assert_eq!(graph_value(&m, 0, 0, 0), 0);
        for g in 1..4 {
            assert_eq!(graph_value(&m, 0, 0, g), at(0, g - 1, 7));
            assert_eq!(graph_value(&m, 0, 1, g), at(1, g - 1, 7));
        }
        // gang 0's net worth: the player's power copy (+0x3D30) week 8; blocks: the player's net worth copy
        assert_eq!(graph_value(&m, 0, 1, 0), old[1 + 32 + 7]);
        assert_eq!(graph_value(&m, 0, 2, 0), old[1 + 40 + 32 + 7]);
        assert_eq!(old[1 + 32 + 7], at(0, s.player(), 7));
        // a new organiser: all zero
        let mut fresh = vec![0; GRAPH_MEM];
        graph_prepare(&mut fresh, &s.world, s.player());
        assert!((0..4).all(|g| graph_value(&fresh, 0, 0, g) == 0));
        // the text with the old game's rows: the values of gangs 1..3 are the old week-8 shares
        let t = objectives_text(&s, &m);
        for g in 1..4usize {
            if s.world.obj(s.world.gangs[g].boss).data.life_state() != Some(2) {
                assert!(t.contains(&format!(": {}%", at(0, g - 1, 7))), "{t:?}");
            }
        }
    }

    /// Headless render using a generated city (no saved-game fixture): the message box changes pixels over the
    /// Options page, using the install's body text and the expected width, button, and drag state.
    #[test]
    fn objectives_window_renders_on_generated_city() {
        let Some((art, mut s)) = generated_setup() else { return };
        let mut o = Organiser::open();
        o.page = Page::Options;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let page = f.px.clone();
        o.page_click(&mut s, super::super::PgBtn::OptPanel(OptPanel::Info));
        assert!(o.box_open());
        o.draw(&mut f, &art, &s);
        assert!(f.px.iter().zip(&page).any(|(now, before)| now != before));
        let mb = o.box_layout(o.boxes.last().unwrap(), &art, 800, 600);
        assert_eq!(mb.w, 348);
        assert_eq!(mb.buttons.len(), 1);
        assert!(!o.boxes.last().unwrap().draggable);
    }

    #[test]
    fn multiplayer_streets_confirmation_does_not_claim_to_save() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        let mut s = Session::shared_city(&g).unwrap();
        let mut o = Organiser::open();
        crate::multiplayer::commands::capture(|| {
            o.hit_streets();
            o.update(&mut s);
            assert!(o.box_open());
            o.top_answer(&mut s, 2);
            assert!(!o.box_open());
            assert!(matches!(o.updates(&mut s, 2), Click::Autosave));
            o.autosave_done(true); // main.rs acknowledges without writing a single-player save
            assert!(matches!(o.update(&mut s), Click::HitTheStreets));
        });
    }

    /// The objectives button opens the window (OK, 350 wide, centred, not draggable) and OK closes it with the
    /// panel; Quit asks, No closes, Yes runs the leave states: the saving box at its record, the autosave, then the
    /// quit; the streets button asks the working week one update later.
    #[test]
    fn boxes_open_answer_and_close() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::open();
        o.page = Page::Options;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let page_pixels = f.px.clone();
        o.page_click(&mut s, super::super::PgBtn::OptPanel(OptPanel::Info));
        assert_eq!(o.opts.panel, OptPanel::Info);
        let normal = formats::tables::ui_text::exe(0x7BDE48);
        let head = normal.split_once(',').map_or(normal, |(h, _)| h);
        assert!(o.box_text().is_some_and(|t| t.starts_with(head)), "{:?}", o.box_text());
        o.draw(&mut f, &art, &s);
        assert!(f.px.iter().zip(&page_pixels).any(|(now, before)| now != before), "Objectives box renders over the page");
        let b = o.boxes.last().unwrap();
        assert!(!b.draggable);
        let mb = o.box_layout(b, &art, 800, 600);
        assert_eq!(mb.w, 348);
        assert_eq!((mb.x, mb.y), ((800 - mb.w) >> 1, (600 - mb.h) >> 1));
        assert_eq!(mb.buttons.len(), 1);
        let ok = o.buttons.iter().rev().find(|b| matches!(b.4, Btn::BoxBtn(_, 0))).copied().unwrap();
        let (x, y) = (ok.0 + ok.2 / 2, ok.1 + ok.3 / 2);
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert!(!o.box_open());
        assert_eq!(o.opts.panel, OptPanel::None);
        // Quit asks; No closes
        o.page_click(&mut s, super::super::PgBtn::QuitGame);
        assert_eq!(o.box_text(), Some(quit_text()));
        assert!(matches!(o.top_answer(&mut s, 3), Click::None));
        assert!(!o.box_open());
        // Enter (Yes): the quit flag and state 4; then the saving box, 5, 6 (the autosave), 7: quit
        o.page_click(&mut s, super::super::PgBtn::QuitGame);
        assert!(matches!(o.box_enter(&mut s), Click::None));
        assert_eq!((o.flow.leave, o.flow.quit), (4, true));
        assert!(matches!(o.update(&mut s), Click::None));
        assert_eq!(o.box_text(), Some(*SAVING));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.boxes.last().unwrap().pos, Some((337 + o.ox, 250 + o.oy)), "at the +0x414 record, not centred");
        assert!(matches!(o.update(&mut s), Click::None));
        assert!(matches!(o.update(&mut s), Click::Autosave));
        o.autosave_done(true);
        assert!(!o.box_open());
        assert!(matches!(o.update(&mut s), Click::Quit));
        // The streets button: the box one update later, with the week title; Yes: the saving box, then leave
        let mut o = Organiser::open();
        o.hit_streets();
        assert!(!o.box_open());
        o.update(&mut s);
        assert_eq!(o.box_text(), Some(*BEGIN));
        assert_eq!(o.boxes.last().and_then(|b| b.title.clone()), Some(format!("Week {}", s.world.week() + 1)));
        o.top_answer(&mut s, 2);
        assert_eq!(o.box_text(), Some(*SAVING));
        assert!(matches!(o.updates(&mut s, 2), Click::Autosave));
        // a failed autosave: the error box (OK); its answer leaves anyway
        o.autosave_done(false);
        assert_eq!(o.box_text(), Some(autosave_error_text()));
        assert_eq!(o.flow.leave, 8);
        assert!(matches!(o.update(&mut s), Click::None));
        o.box_enter(&mut s);
        assert!(matches!(o.update(&mut s), Click::HitTheStreets));
    }

    /// A second box into the same handle orphans the first: it stays up, its buttons and Enter answer nobody, its
    /// close box closes it. A title-bar drag moves a box; the status box opens at its record and the work runs
    /// two updates after the Yes.
    #[test]
    fn orphans_places_and_drags() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::open();
        o.page = Page::Options;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.page_click(&mut s, super::super::PgBtn::QuitGame);
        o.page_click(&mut s, super::super::PgBtn::NewCity);
        assert_eq!(o.box_texts(), vec![quit_text().to_string(), new_city_text().to_string()]);
        let quit = o.boxes[0].id;
        assert_eq!(o.boxes[0].slot, Slot::Orphan);
        // the orphan's Yes: nothing, it stays
        assert!(matches!(o.box_answer(&mut s, quit, 2), Click::None));
        assert_eq!(o.boxes.len(), 2);
        assert_eq!(o.flow.leave, 0);
        // No on the new city box; the orphan stays through Enter
        o.top_answer(&mut s, 3);
        assert_eq!(o.box_texts(), vec![quit_text().to_string()]);
        o.box_enter(&mut s);
        assert_eq!(o.box_texts(), vec![quit_text().to_string()]);
        assert_eq!(o.opts.pressed, [false, true, true], "+0x14C0 is free again: the next update clears the states");
        o.update(&mut s);
        assert_eq!(o.opts.pressed, [false; 3]);
        o.draw(&mut f, &art, &s);
        // its close box (zone 400 on the press)
        let close = o.buttons.iter().rev().find(|b| b.4 == Btn::BoxClose(quit)).copied().unwrap();
        o.click(&mut s, close.0 + 2, close.1 + 2);
        assert!(!o.box_open());
        // Restart: centred; a drag by the title bar moves it (x in 4s)
        o.page_click(&mut s, super::super::PgBtn::Restart);
        o.draw(&mut f, &art, &s);
        let b = o.boxes.last().unwrap();
        assert_eq!(b.pos, Some(((800 - b.size.0) >> 1, (600 - b.size.1) >> 1)), "the Quit panel's boxes are centred");
        let id = b.id;
        let (bx, by) = b.pos.unwrap();
        let (mx, my) = (bx + 120, by + 8);
        assert_eq!(o.hit(mx, my), Some(Btn::BoxFrame(id)));
        o.click(&mut s, mx, my);
        o.held(mx + 40, my + 20);
        o.release(&mut s, mx + 40, my + 20);
        assert_eq!(o.boxes.last().unwrap().pos, Some((((bx + 40) & !3), by + 20)));
        assert!(o.box_open(), "a drag answers nothing");
        // Yes: the regenerating box at the +0x40C record; the restart two updates later
        o.top_answer(&mut s, 2);
        assert_eq!(o.box_text(), Some(regenerating_text()));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.boxes.last().unwrap().pos, Some((350 + o.ox, 250 + o.oy)));
        assert!(o.boxes.last().unwrap().frames.is_empty(), "set 9003: no buttons");
        assert_eq!(o.flow.work, Some((Job::Restart, false)));
        o.update(&mut s);
        assert_eq!(o.flow.work, Some((Job::Restart, true)));
        assert_eq!(o.box_text(), Some(regenerating_text()), "drawn one frame");
    }

    /// Sack asks 'Do you really want to sack "<nickname>" <surname>?' (Yes / No, the card's record); the button
    /// stays pressed while the box is open, No keeps the hood, Yes sacks him.
    #[test]
    fn sack_asks_first() {
        let Some((art, mut s)) = setup() else { return };
        let gang = super::super::player_gang(&s);
        let Some(&h) = s.world.obj(gang).child_list("hoods_a").first() else { return };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.sel = Some(h);
        o.buttons.push((100, 100, 40, 20, Btn::Act(Act::Sack)));
        o.click(&mut s, 110, 110);
        let (_, nick, last) = crate::names::parts(&s.world, h).unwrap();
        assert_eq!(o.box_text(), Some(format!("Do you really want to sack \"{nick}\" {last}?").as_str()));
        let b = o.boxes.last().unwrap();
        assert_eq!(b.w, W_CARD);
        assert_eq!(b.place, Place::Rec(P_SQUAD, true));
        assert_eq!(o.pending, Some(Act::Sack));
        o.top_answer(&mut s, 3);
        assert!(s.world.obj(gang).child_list("hoods_a").contains(&h));
        assert_eq!(o.pending, None);
        o.click(&mut s, 110, 110);
        o.top_answer(&mut s, 2);
        assert!(!s.world.obj(gang).child_list("hoods_a").contains(&h));
    }

    /// 0x703F80's cut of trailing spaces (never the first character) and the Save panel: an empty slot keeps Accept
    /// off until a name is typed; the typed name is the save's.
    #[test]
    fn save_names() {
        assert_eq!(pages::trim_save_name("My Game     "), "My Game");
        assert_eq!(pages::trim_save_name(&" ".repeat(12)), " ");
        assert_eq!(pages::trim_save_name("A"), "A");
        let Some((_, mut s)) = setup() else { return };
        let mut o = Organiser::open();
        o.page = Page::Options;
        o.page_click(&mut s, super::super::PgBtn::OptPanel(OptPanel::Save));
        // slot 10 (`.010`, none in the install): empty; the autosave slots 11 / 12 cannot be chosen
        o.page_click(&mut s, super::super::PgBtn::Slot(10));
        assert_eq!(o.opts.slot, None);
        if !pages::slot_files(10).is_empty() {
            return;
        }
        o.page_click(&mut s, super::super::PgBtn::Slot(9));
        assert!(o.opts.edit.as_ref().is_some_and(|e| e.focus));
        assert_eq!(o.opts.name, None);
        assert!(o.wins_focus());
        o.page_click(&mut s, super::super::PgBtn::Accept);
        assert!(o.flow.work.is_none(), "Accept is off");
        for c in "Big Al!".chars() {
            o.wins_key(&mut s, c as u32);
        }
        assert_eq!(o.opts.name.as_deref(), Some("Big Al      "));
        o.page_click(&mut s, super::super::PgBtn::Accept);
        assert_eq!(o.flow.work, Some((Job::Save(9), false)));
    }

    /// Run 35 A play-test: a Load after played weeks gives a world with other object ids; the Lieutenants page kept
    /// the old squad group / hood card / selection and panicked on its next draw. `new_world` starts every
    /// world-naming state afresh (the page, boxes and update states stay) and tells the window loop.
    #[test]
    fn new_world_drops_the_old_world_ids() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::open();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let stale = sim::world::ObjId(s.world.objects.len() as u32 + 100);
        o.group = super::super::Group::Squad(stale);
        o.lt_slots[0].card[0] = true;
        o.sel = Some(stale);
        o.lt = Some(stale);
        o.pay_edit = Some((stale, 5));
        o.open_box(Ask::Note, loaded_text(), W_LOAD, 0, None);
        o.new_world(&mut s);
        assert!(matches!(o.group, super::super::Group::Pool));
        assert_eq!((o.lt_slots[0].card[0], o.sel, o.lt, o.pay_edit), (false, None, None, None));
        assert_eq!(o.page, Page::Lieutenants);
        assert_eq!(o.box_texts(), vec![loaded_text().to_string()]);
        assert!(o.take_world_replaced());
        assert!(!o.take_world_replaced());
        o.draw(&mut f, &art, &s);
    }

    /// 0x5B9C00 mode 1 (single player): an order equal to a queued one runs the plan check 0x4917D0 **before** the
    /// The repeat-order box opens (its result is not used; the check's side effects stay: the week share `+0x174` now
    /// counts the second copy), as the original does (run 35 A, part 3 of the piece). No (0x5BA550 -> 0x5BA630)
    /// takes the copy back and checks again.
    #[test]
    fn again_box_after_the_plan_check() {
        use sim::order_issue as oi;
        let Some((_, mut s)) = setup() else { return };
        let g = super::super::player_gang(&s);
        let share = |w: &sim::world::World, lt: sim::world::ObjId| match &w.obj(lt).data {
            sim::world::ObjData::T1F(f) => f.f_174,
            _ => 0,
        };
        let (mut seen, mut boxes) = (0, 0);
        for lt in crate::overlays::lieutenants(&s.world, s.player()) {
            for &(kind, _) in oi::CARD_KINDS.iter() {
                let cands = oi::candidates(&s.world, g, kind, 40);
                let card = oi::card(kind, cands.first().copied(), 1, 0, 1, 0);
                let before = s.world.clone();
                if !matches!(oi::issue(&mut s.world, g, lt, &card, &mut s.tick.next_order_id), sim::plans::world::Given::Added { .. }) {
                    s.world = before;
                    continue;
                }
                let (v1, n1) = (share(&s.world, lt), oi::plan_lines(&s.world, lt).len());
                let mut o = Organiser::open();
                o.card_give(&mut s, g, lt, card.clone());
                // not every card counts as equal to the queued copy (0x48F860's compare): those are given again
                if o.box_text() != Some(crate::organiser::audit_card::again_text()) {
                    s.world = before;
                    continue;
                }
                assert_eq!(oi::plan_lines(&s.world, lt).len(), n1 + 1, "the copy is queued while the box asks");
                let v2 = share(&s.world, lt);
                // the check ran: what a check of the plans as they are now gives
                let mut probe = s.world.clone();
                let mut ids = s.tick.next_order_id;
                let _ = sim::plans::world::check_lieutenant(&mut probe, g, lt, &mut ids);
                assert_eq!(share(&probe, lt), v2);
                boxes += 1;
                if v2 != v1 {
                    seen += 1;
                }
                o.top_answer(&mut s, 3);
                assert!(o.box_text().is_none());
                assert_eq!((share(&s.world, lt), oi::plan_lines(&s.world, lt).len()), (v1, n1));
                s.world = before;
            }
        }
        assert!(seen > 0, "no duplicate changed the week share ({boxes} boxes)");
    }

    /// 0x5BC050: an Own business card on a place another gang's person runs asks "Are you sure? ... is already
    /// running this place."; other cards do not.
    #[test]
    fn already_running() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let me = super::super::player_gang(&s);
        let mut found = None;
        'outer: for b in &w.game.city.blocks {
            for t in &b.tiles {
                let (x, y) = ((t.base.b_4 as i16), (t.base.b_5 as i16));
                if !(1..=10).contains(&t.kind) {
                    continue;
                }
                if let Some(c) = sim::tick::tile_virtuals::LazyAnchors::new(None).controller(w, x, y) {
                    if c != me && !w.gangs.iter().any(|g| g.boss == c) {
                        found = Some((x, y, c));
                        break 'outer;
                    }
                }
            }
        }
        let Some((x, y, c)) = found else { return };
        let mut card = sim::plans::world::OrderCard::new(2);
        card.pos.x = x;
        card.pos.y = y;
        let t = running_text(&s, &card).expect("a controlled place");
        let tpl = formats::tables::ui_text::exe(0x7A4450);
        let (head, rest) = tpl.split_once("%s").unwrap_or((tpl, ""));
        let tail = rest.rsplit_once("%s").map_or(rest, |(_, t)| t);
        assert!(t.starts_with(head) && t.ends_with(tail), "{t}");
        let hood = w.obj(c).class.type_id().is_some_and(|t| (0x1A..0x20).contains(&t));
        assert_eq!(t.contains('"'), hood, "{t}");
        card.kind = 1;
        assert_eq!(running_text(&s, &card), None);
    }

    fn centre(o: &Organiser, want: impl Fn(Btn) -> bool) -> Option<(i32, i32)> {
        let small = o.small;
        o.buttons.iter().rev().find(|z| want(z.4)).map(|&(x, y, w, h, _)| {
            let (cx, cy) = (x + w / 2, y + h / 2);
            if small {
                ((cx * 4).div_euclid(5), (cy * 4).div_euclid(5))
            } else {
                (cx, cy)
            }
        })
    }

    /// Run 35 E: the organiser's boxes are modal (`MessageBox_open` 0x4A5800 sets `+0x3C`, `UI_frame` 0x62D850 then
    /// hit-tests that window alone): a press on the page under the box does nothing, the box's own button answers;
    /// the oldest modal box holds the mouse (a newer box waits); the objectives window (0x4A5830 only) is not modal.
    #[test]
    fn boxes_are_modal() {
        use super::super::PgBtn;
        let Some((art, mut s)) = setup() else { return };
        for (w, h) in [(800, 600), (640, 480)] {
            let mut o = Organiser::open();
            o.page = Page::Options;
            let mut f = Frame::new(w, h);
            o.draw(&mut f, &art, &s);
            let load = centre(&o, |b| b == Btn::Pg(PgBtn::OptPanel(OptPanel::Load))).unwrap();
            o.page_click(&mut s, PgBtn::QuitGame);
            o.draw(&mut f, &art, &s);
            assert!(o.modal_blocks(load.0, load.1));
            assert_eq!(o.cursor(load.0, load.1), crate::cursor::NOT);
            o.click(&mut s, load.0, load.1);
            o.release(&mut s, load.0, load.1);
            assert_ne!(o.opts.panel, OptPanel::Load, "the page under the box took no press");
            // the box's No (button 1 of set 4) answers and closes it
            let id = o.boxes[0].id;
            let no = centre(&o, |b| b == Btn::BoxBtn(id, 1)).unwrap();
            assert!(!o.modal_blocks(no.0, no.1));
            o.click(&mut s, no.0, no.1);
            o.release(&mut s, no.0, no.1);
            assert!(!o.box_open());
            o.update(&mut s);
            o.draw(&mut f, &art, &s);
            o.click(&mut s, load.0, load.1);
            o.release(&mut s, load.0, load.1);
            assert_eq!(o.opts.panel, OptPanel::Load);
            // two boxes: the older one is the modal window, the newer one's buttons wait
            o.open_box(Ask::Note, loaded_text(), W_LOAD, 0, None);
            o.open_box(Ask::Quit, quit_text(), W_QUIT, 4, None);
            o.draw(&mut f, &art, &s);
            let (old, new) = (o.boxes[0].id, o.boxes[1].id);
            assert_eq!(o.modal_box(), Some(old));
            if let Some(yes) = centre(&o, |b| b == Btn::BoxBtn(new, 0)) {
                if !matches!(o.mouse_hit(yes.0, yes.1), Some(Btn::BoxBtn(i, _) | Btn::BoxFrame(i) | Btn::BoxClose(i)) if i == old) {
                    assert!(o.modal_blocks(yes.0, yes.1));
                }
            }
            o.boxes.clear();
            // the objectives window: not modal
            o.open_box(Ask::Objectives, "x", W_OBJ, 0, None);
            o.draw(&mut f, &art, &s);
            assert_eq!(o.modal_box(), None);
            assert!(!o.modal_blocks(load.0, load.1));
        }
    }

    /// Exercise the actual frame-pixel mouse path at both organiser layouts. At 640×480 the box is drawn in raw
    /// pixels while its button zones are stored in 800×600 virtual coordinates; click coordinates go through the
    /// window's frame→client→frame conversion before the organiser sees them.
    #[test]
    fn box_buttons_answer_through_mouse_path_at_640_and_1024() {
        let Some((art, mut s)) = generated_setup() else { return };

        for (w, h) in [(640, 480), (1024, 768)] {
            let mut o = Organiser::open();
            let mut f = Frame::new(w, h);
            let layout = platform::display::layout(2560, 1440, w, h, platform::display::ScaleMode::Fit);

            for (ask, set, button) in [(Ask::Load(0), 4, 0), (Ask::Load(0), 4, 1), (Ask::Diplomacy, 0, 0)] {
                for delayed in [false, true] {
                    o.boxes.clear();
                    o.box_drag = None;
                    o.flow.work = None;
                    if ask == Ask::Diplomacy {
                        // The original opens the diplomacy notice at the first week; use its real text and opener.
                        s.world.game.city.g_2594 = 0;
                        o.diplomacy_box(&s);
                    } else {
                        o.open_box(ask.clone(), "test confirmation", W_LOAD, set, None);
                    }
                    o.draw(&mut f, &art, &s);
                    let id = o.boxes.last().unwrap().id;
                    // `centre` returns frame pixels even though 640 button zones are stored in virtual coordinates.
                    let (px, py) = centre(&o, |b| b == Btn::BoxBtn(id, button)).unwrap();
                    // the zone is where the button is drawn (the art's own hit test, in frame pixels)
                    let drawn = o.box_layout(o.boxes.last().unwrap(), &art, w, h);
                    assert_eq!(drawn.hit(&art, px, py), Some(usize::from(button)), "{ask:?} zone off the art at {w}x{h}");
                    let client = platform::display::frame_to_client(layout, w, h, px, py);
                    let down = platform::display::to_frame(layout, w, h, client.0, client.1);
                    assert_eq!(down, (px, py), "frame {w}x{h}");

                    // The main window's modal guard runs before Organiser::click; both must accept this point.
                    assert!(!o.modal_blocks(down.0, down.1), "modal guard must admit the button at {w}x{h}");
                    // WM_LBUTTONDOWN produces Click with no preceding Move; this sets the box's press flag.
                    o.click(&mut s, down.0, down.1);
                    assert_eq!(o.boxes.last().unwrap().press, Some(Some(usize::from(button))), "frame {w}x{h}");
                    if delayed {
                        o.held(down.0, down.1);
                        let _ = o.update(&mut s);
                        o.draw(&mut f, &art, &s);
                        assert_eq!(o.boxes.last().unwrap().press, Some(Some(usize::from(button))), "frame {w}x{h}");
                    }

                    let (ux, uy) = (px + 1, py + 1);
                    let up_client = platform::display::frame_to_client(layout, w, h, ux, uy);
                    let up = platform::display::to_frame(layout, w, h, up_client.0, up_client.1);
                    assert_eq!(o.mouse_hit(up.0, up.1), Some(Btn::BoxBtn(id, button)), "frame {w}x{h}");
                    o.release(&mut s, up.0, up.1);
                    assert!(!o.box_open(), "{ask:?} button {button} must answer at {w}x{h} (delayed={delayed})");
                    if ask == Ask::Load(0) && button == 0 {
                        assert!(matches!(o.flow.work, Some((Job::Load(0), false))), "Yes should queue Load");
                    } else {
                        assert!(o.flow.work.is_none(), "No/OK should not queue Load");
                    }
                }
            }
        }
    }

    /// Run 35 E: the Save / Load slot list from the records of `+0x1410` (0x703730 / 0x4780F0): at 640 the rows are
    /// the 640 records (y 90 + 22 k), at 800 the 800 ones (129 + 26 k) at the organiser origin; each slot has two zones
    /// (name, date) while no slot is chosen, 10 on the Save panel; the hovered slot is tracked.
    #[test]
    fn slot_list_layout() {
        use super::super::PgBtn;
        let Some((art, s)) = setup() else { return };
        if super::super::pages::SlotRecsProbe::get().is_none() {
            return;
        }
        for (w, h, panel, n) in [(800, 600, OptPanel::Load, 12), (640, 480, OptPanel::Load, 12), (800, 600, OptPanel::Save, 10), (640, 480, OptPanel::Save, 10)] {
            let mut o = Organiser::open();
            o.page = Page::Options;
            o.opts.panel = panel;
            let mut f = Frame::new(w, h);
            o.draw(&mut f, &art, &s);
            let zones: Vec<_> = o.buttons.iter().filter(|z| matches!(z.4, Btn::Pg(PgBtn::Slot(_)))).copied().collect();
            assert_eq!(zones.len(), 2 * n, "{w} {panel:?}");
            let (ox, oy) = (o.ox, o.oy);
            for k in 0..n {
                let z = zones.iter().find(|z| z.4 == Btn::Pg(PgBtn::Slot(k))).unwrap();
                if w == 640 {
                    let v = crate::org_rec::virt_640;
                    assert_eq!((z.0, z.1), (v(139), v(90 + 22 * k as i32)));
                } else {
                    assert_eq!((z.0, z.1, z.2, z.3), (ox + 187, oy + 129 + 26 * k as i32, 146, 22));
                }
            }
            let (x, y) = centre(&o, |b| b == Btn::Pg(PgBtn::Slot(3))).unwrap();
            o.hover(x, y);
            assert_eq!(o.opts.hover, Some(3));
            // a chosen slot: no slot zones (the card covers the list; 0x592450 tests Accept / Reject only)
            o.opts.slot = Some(3);
            o.draw(&mut f, &art, &s);
            assert!(!o.buttons.iter().any(|z| matches!(z.4, Btn::Pg(PgBtn::Slot(_)))));
        }
    }

}
