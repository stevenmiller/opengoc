// SPDX-License-Identifier: GPL-3.0-or-later
//! The organiser (window type 0xD, docs/systems/ui.md "Organiser"): the planning screen between weeks.
//!
//! The original opens it when the week-end box is closed and leaves it with the streets button (zone 400). This
//! version draws its pages as text (no clipboard art yet) and its buttons call the game-state actions of
//! `sim::actions` (docs/systems/actions.md), the same functions the original's buttons end in:
//! - **Lieutenants** (L3 / R4): accountant, lawyer, lieutenants, the selected lieutenant's squad or the gangster
//!   pool; pay +/− (`Hood_set_wage` 0x4633B0), Sack (0x6D87A0), Kill (0x6D8360), Send to Pool, Give to
//!   Lieutenant, Promote, Demote (message kinds 5–10);
//! - **Recruit** (the rolodex): the gang's candidates (`+0x27C`, found by recruit orders): to the pool, to the
//!   selected lieutenant's team, as a new lieutenant; an accountant / lawyer replaces the current one;
//! - **Accountant** (L7): the finance fields, his pay and the Evade Tax switch (accountant `+0xF8`, kind 0x2C);
//! - **Gangs** (Diplomacy, 0xE): the four gangs and the stance offered to each (gang `+0x4BF + g`, kind 0x2D).
//!
//! Sack and Kill ask first, like the original's "Do you really want to sack / kill …?" boxes: the button turns
//! into "Really sack?" and a second click does it.

use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::portrait;
use crate::info::gang_name;
use crate::session::Session;
use crate::multiplayer::commands::Org;
use sim::actions::{self, Hire};
use sim::world::{Class, ObjData, ObjId, World};

mod orders;
mod jobcard;
mod card_photos;
pub(crate) mod clipboard;
pub(crate) use clipboard::tile_known_here;
#[cfg(test)]
pub(crate) use audit_card::hostile_mode;
pub(crate) mod reports;
mod pages;
mod personality;
pub(crate) mod accountant;
mod bizsheet;
mod audit_card;
mod survey;
pub(crate) use survey::finish_survey;
mod lawyer;
mod law_card;
pub(crate) mod legal;
mod ltmap;
mod mapwins;
mod targets;
mod cardsel;
mod bizcard;
mod confirm;
mod savename;
mod teamname;
mod resdrag;
mod ltdrag;
mod retry;
mod hotkeys;
#[cfg(test)]
mod ui_order_tests;
#[cfg(test)]
mod help_hit_tests;
#[cfg(test)]
mod parity73_tests;
#[cfg(test)]
mod watch_tests;
#[cfg(test)]
mod bribe_detective;
mod emu78i;
mod emu80g;
/// The game's corrupt-save text (0x7B_DA28), used by the in-game Load and the front end's failed-start box.
pub(crate) use confirm::corrupt_text;
use resdrag::ResOp;
pub(crate) mod soundopts;
use pages::PgBtn;
pub(crate) use pages::autosave;
pub use mapwins::LtList;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Lieutenants,
    Recruit,
    Accountant,
    Gangs,
    /// The lawyer (left page 8) and his bribes (right page 8).
    Lawyer,
    /// Weapons and vehicles (pages (10, 10), `sp_resources.spr`).
    Resources,
    /// Newspaper (0xB, 0xB), Graphs (0xC, 0xC), City Maps (2, 2), Game Options (0xD, 0xD): pages.rs.
    News,
    Graphs,
    Maps,
    Options,
}

impl Page {
    /// `--organiser <name>`.
    pub fn from_name(s: &str) -> Page {
        match s {
            "accountant" => Page::Accountant,
            "recruit" => Page::Recruit,
            "gangs" | "diplomacy" => Page::Gangs,
            "lawyer" => Page::Lawyer,
            "resources" => Page::Resources,
            "newspaper" | "news" => Page::News,
            "graphs" => Page::Graphs,
            "maps" => Page::Maps,
            "options" => Page::Options,
            _ => Page::Lieutenants,
        }
    }
}

static PAGES: std::sync::LazyLock<[(Page, &str); 6]> = std::sync::LazyLock::new(|| [
    (Page::Lieutenants, formats::tables::ui_text::tip(100)),
    (Page::Recruit, formats::tables::ui_text::tip(152)),
    (Page::Accountant, formats::tables::ui_text::tip(101)),
    (Page::Lawyer, formats::tables::ui_text::tip(102)),
    // the two pages of our own (the original's book has no such tab): names we chose
    (Page::Resources, "Resources"),
    (Page::Gangs, "Gangs"),
]);

/// The nav tabs (zones 700..707) → pages; `None` = not in this front end yet.
pub(crate) const NAV: [Option<Page>; 8] = [
    Some(Page::Lieutenants),
    Some(Page::Accountant),
    Some(Page::Lawyer),
    Some(Page::Gangs),
    Some(Page::News),
    Some(Page::Graphs),
    Some(Page::Maps),
    Some(Page::Options),
];
/// The height of a page's art (`LieutenantsLeftScreen1` / `SaveAndLoad1` ... sprite 0: 693 or 694 x 529 at (55, 48)): the page
/// clip ends where the art ends (y 577), measured against the original's own drawing (`tools/render_compare.py`): rows
/// 574..576 of the Options page are page art (693 pixels each differed with the clip at 574).
const PAGE_ART_H: i32 = 529;
/// `Organiser_update` 0x5E4500's hold delay (`DAT_007C5E4C` = `GetTickCount` + 300 at a press): a held Increase /
/// Decrease Pay or job card level arrow steps at the press, then from 300 ms on once per update ([`HoldStep`]).
const HOLD_REPEAT_MS: u64 = 300;

/// A held button that repeats through `Organiser_update` 0x5E4500's hold gate `+0x2648` (the only readers of the
/// gate: the pay editors 0x5E6C20 / 0x5E7990 / 0x5E8BA0 / 0x5E9640 and the job card's 0x5B1600).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldStep {
    /// Increase / Decrease Pay: the step of the open pay editor's offer.
    Pay(i32),
    /// Adjust protection's level arrows on the job card (0x5B1600 zones 0xC5 down / 0xC6 up): `+0x313C` -1 / +1.
    Level(i8),
}

static NAV_NAMES: std::sync::LazyLock<[&str; 8]> = std::sync::LazyLock::new(|| [
    formats::tables::ui_text::tip(100),
    formats::tables::ui_text::tip(101),
    formats::tables::ui_text::tip(102),
    formats::tables::ui_text::tip(103),
    formats::tables::ui_text::tip(104),
    formats::tables::ui_text::tip(105),
    formats::tables::ui_text::tip(106),
    formats::tables::ui_text::tip(107),
]);

/// The two marks of the Gangs page for gang `g` (0x4785D0; run 79 k): ours = the player's offer `+0x4BF + g`
/// (0x74EF10, what the stance buttons write), theirs = gang g's stance towards the player `+0x4BB + me` (0x74EF70).
fn stance_marks(w: &World, me: usize, g: usize) -> (usize, usize) {
    let ours = usize::from(sim::week::gang_data(w, me).diplomacy_offer[g]).min(4);
    let theirs = usize::from(sim::week::gang_data(w, g).stance[me]).min(4);
    (ours, theirs)
}

/// The stance names of 0x6CAA90 (gang_ai.md), 0..4.
pub(crate) static STANCES: std::sync::LazyLock<[&str; 5]> = std::sync::LazyLock::new(|| [formats::tables::ui_text::exe(0x7BD2C4), "Peace", formats::tables::ui_text::exe(0x7BD2D8), formats::tables::ui_text::exe(0x7BD2E4), "War"]);

/// What a click in the organiser did.
pub enum Click {
    None,
    /// Leave state 7 after the streets button, Yes on the working-week box and the autosave (0x5E4500): close
    /// the organiser.
    HitTheStreets,
    /// Yes on the quit confirmation (zone 0x6A -> 0x704530: the organiser's quit flag `+0x45F8`, the leave
    /// states 4..7 with the autosave, then game `+0x16D0` = 1).
    Quit,
    /// The options page's "new city" in a game with an objective text (0x7045F0): back to the front end (`+0x16D0`
    /// = 1) on page `+0x16D1` (6 Tutorials, 1 Scenarios).
    FrontEnd(u8),
    /// "Map" on the job card: the City Plan opens to pick the target (`kind`, prompt); the organiser waits.
    PickTarget(&'static str),
    /// Help (zone 0x1B6, 0x5E4500): toggles help mode `DAT_007C0BD8` (help_win.rs).
    Help,
    /// `+0x4298` = 6: the caller runs `Organiser_autosave` 0x7041E0 and reports with `Organiser::autosave_done`.
    Autosave,
}

/// The middle column of the Lieutenants page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// The gangster pool (`+0x13C`, `+0x15C`).
    Pool,
    /// A lieutenant's squad.
    Squad(ObjId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Pay(i16),
    Sack,
    Kill,
    ToPool,
    Give(ObjId),
    Promote,
    Demote,
    Hire(Hire),
    /// Recruit page, Hoods tab: the button `+0x9A4` (zone 0xE9, tooltip 70; on release 0x6818F0 -> 0x681980):
    /// every candidate in gang `+0x27C` except accountants / lawyers joins the gang (`Gang_add_member`, `+0xBC` =
    /// `+0xC0` = 0, `List_add` to the pool `+0x13C`), no confirmation box.
    HireAll,
    EvadeTax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Btn {
    Page(Page),
    HitStreets,
    /// The common Help button (zone 0x1B6).
    Help,
    /// Select a person (and show his group).
    Person(ObjId),
    Group(Group),
    /// Lieutenants page: the panel button `+0x4CC` (zone 0x6B, 0x5E5E70): from the hood card to the squad panel
    /// (false, 0x417780(1)), from the squad panel to the skills panel (true, 0x417390(1)); the mode `+0x45F9` stays.
    Skills(bool),
    /// Run 78 j: the lieutenant card's fourth button `+0x10E` (zone 0x67): by its state `+0x1453` 1 the squad panel
    /// and mode `+0x45F9` = 0 (0x417780(1)), else the skills panel and mode 1 (0x417390(1)).
    SkillsMode,
    Scroll(i32),
    Act(Act),
    Offer(u8, u8),
    /// The Gangs page's stance button k on the player's own gang's tab: the original's hit test
    /// (`Org_hit_diplomacy_left` 0x592C60) finds the five buttons on every gang tab, so help mode and the cursor see
    /// them; the port makes no offer to the own gang (the click does nothing).
    OfferSelf(u8),
    /// A nav tab 0..7 (zones 700..707).
    Nav(u8),
    /// Resources page: the holder (lieutenant, accountant or lawyer) shown on the left page.
    Holder(ObjId),
    /// Resources page: the right page shows the black market (true) or the gang's stock (false).
    Market(bool),
    Res(Res),
    /// Lawyer page: cancel bribe `i` (kind 0x2E).
    CancelBribe(usize),
    /// Newspaper, graphs, city maps, options (pages.rs).
    Pg(PgBtn),
    /// Lieutenants page, Orders panel (orders.rs).
    Ord(orders::OrdBtn),
    /// Lieutenants page: the Reports / Orders panel and the report rolodex (reports.rs).
    Rep(reports::RepBtn),
    /// The People / Buildings clipboard and its button `+0x81A` (clipboard.rs).
    Clip(clipboard::ClipBtn),
    /// Set up business's type panel and front panel, the card's level arrows (bizcard.rs).
    Biz(bizcard::BizBtn),
    /// The accountant page's right pages and panels (accountant.rs).
    Acc(accountant::AccBtn),
    /// The lawyer page's report tabs, right pages and panels (lawyer.rs).
    Law(lawyer::LawBtn),
    /// The Rooftop map pages: the Lieutenants page's right page 4 and the spread (ltmap.rs).
    LtMap(ltmap::MapBtn),
    /// Recruit page: a lieutenant tab chooses the recruit-team lieutenant.
    TeamLt(ObjId),
    /// Lieutenants page: the swap-mode toggle (zone 0x69, state `+0x1455`; 2 = disabled with fewer than 2
    /// lieutenants, 0x5E6C20).
    Swap,
    /// Swap mode with [`Organiser::swap_fix`]: a lieutenant tab chooses the target slot `+0x140` (the card's own tab
    /// disabled, the target's pressed, 0x46FD00 tab states). The original has no such handler (GU3).
    SwapTo(ObjId),
    /// Swap mode: move the selected hood of the card's squad to the target (zone 0x71, button `+0x145C` in the
    /// `+0x38DA` panel; on release 0x5E6C20 -> 0x67F8B0 -> `Org_move_hood` 0x67F9A0 = [`Act::Give`]); state 2
    /// (not shown here) unless a target is chosen and its squad has fewer than 9 hoods.
    MoveHood(ObjId),
    /// Recruit page: category tab 0 accountants / 1 lawyers / 2 hoods (zones 743..745), scroll by 4 (zones 231 / 232).
    RecCat(u8),
    RecScroll(i32),
    RecSort(u8),
    /// Gangs page: tab 0..3 = a gang, 4 = the unattached gangsters (tab group `+0x16`, zones 0x2C5..0x2C9 of 0x5ECBA0:
    /// `+0x42B4` = zone - 0x2C5).
    GangTab(u8),
    /// Gangs page: the Map button (group `+0x360`, zone 0x2C4), toggles [`Organiser::gangs_map`].
    GangsMap,
    /// Gangs right page: skill tab (sort key) of the hood list.
    GangSkill(u8),
    /// Gangs right page: scroll the hood list.
    GangScroll(i32),
    /// Gangs page: informer tab 0..2 (group `+0x370`, zones 0x2CA..0x2CC).
    Informer(u8),
    /// Informer view: tick / untick gang slot 0..4 (zones 100..104 → 0x750D70).
    Tick(u8),
    /// Informer price panel: Accept (zone 0x74, 0x751820) / Reject (zone 0x75).
    SnitchAccept,
    SnitchReject,
    /// Hood-list page: Hood's Pay (zone 158, tooltip 130, 0x5E7530 case 0x9E) opens the pay editor
    /// (`0x417F40`: offer `+0x4138` = wage paid) or closes it (`0x416BF0` -> `0x680090`: `Hood_set_wage`).
    PayEdit,
    /// Pay editor: Increase / Decrease Pay (zones 162 / 163, 0x5E7990): offer +1 / -1 within 0..=999.
    PayStep(i32),
    /// Recruit page: Pay Demand (zone 158, tooltip 418; 0x5E7E50 case 0x9E: `0x417F80` opens, `0x416C50` closes,
    /// nothing is set).
    RecPay,
    /// Mode group `+0x828` (states `+0x3ADC..+0x3ADE`, zones 0x2E3..0x2E5): 0 Pool, 1 Vehicles, 2 Weapons.
    Mode(u8),
    /// Hood-list page: Promote Hood (zone 157, 0x5E7530 case 0x9D -> on release 0x5EDA60): when the hood's demand
    /// `+0x9A` is below `HoodBase_demand_kept(0x1F)` a Yes / No box "Promoting %s will cost an extra ..." first
    /// (here: the second click confirms), then 0x67F270 = [`actions::promote`].
    PromoteHood,
    /// Hood-list page: Send to Other Team (zone 159, 0x5E7530 case 0x9F -> on release `Org_give_pool_hood`): the
    /// selected pool hood joins the shown lieutenant ([`Act::Give`]).
    Send(ObjId),
    /// Lieutenants page: the card's Demote Lieutenant (card button 3 `+0x100`, zone 0x68, tooltip 121, state
    /// `+0x1454`, pointer `+0x3B6C`): on the release over it 0x5E6C20 closes the pay editors (0x416A70(1) /
    /// 0x416B20(1)) and runs `Org_demote_lieutenant` 0x67D3D0 (via 0x67D340) on the card's lieutenant (slot
    /// `+0x158`), no question asked.
    LtDemote,
    /// Lieutenants page: the card's pay editor (card button 4 `+0x11C`, zone 0x6A, state `+0x1456`): opens with
    /// 0x417E40(1) (slot flag `+0x31`, offer `+0x4138` = his wage paid `+0x7E`) after closing the squad hood's and
    /// the hood list's editors; again: 0x416A70(1) -> 0x67FC90 = `Hood_set_wage` 0x4633B0 (offer).
    LtPay,
    /// Lieutenants page (and the Recruit page's left page): an empty slot's lieutenant tab (zones 0x2C5 + i past
    /// the last lieutenant). `Organiser_hit_lieutenants` 0x58F810 hit-tests the tab list `+0x660` whatever the
    /// states (0x62A940), so the tab has its zone; the press 0x5E5E70 plays the click and calls `Org_lt_select_tab`
    /// 0x5EE200 only for i < the slot count `+0x138`: nothing else happens (run 80 j).
    LtTabEmpty(u8),
    /// Lieutenants page: the shown squad hood's pay editor (zone 0x70, state `+0x145B`): opens with 0x417EB0(1)
    /// (hood record flag `+0x30`, offer = his wage paid) after closing the card's and the hood list's editors;
    /// again: 0x416B20(1) -> 0x67FE60 = `Hood_set_wage` of the **shown** record. With the editor on another squad
    /// record (`+0x145B` = 1, shown record's flag 0) the click does nothing.
    HoodPay,
    /// An open message box (confirm.rs, by its id): button i (zone 0x198 + i), its close box (zone 400), the rest of
    /// its frame (the title bar drags it).
    BoxBtn(u32, u8),
    BoxClose(u32),
    BoxFrame(u32),
}

impl Btn {
    /// The buttons an organiser that only looks answers ([`Organiser::watching`]): they turn pages, pick what is shown
    /// or move a map. The rest give, change or cancel something, or save, load or leave. Every button is named here, so
    /// a new one has to be placed.
    fn only_looks(self) -> bool {
        use accountant::AccBtn as A;
        use lawyer::LawBtn as L;
        use orders::OrdBtn as O;
        use reports::RepBtn as R;
        match self {
            Btn::Page(p) => p != Page::Options,
            Btn::Nav(k) => NAV[usize::from(k)] != Some(Page::Options),
            Btn::Help
            | Btn::Person(_)
            | Btn::Group(_)
            | Btn::Skills(_)
            | Btn::SkillsMode
            | Btn::Scroll(_)
            | Btn::Holder(_)
            | Btn::Market(_)
            | Btn::Clip(_)
            | Btn::LtMap(_)
            | Btn::TeamLt(_)
            | Btn::RecCat(_)
            | Btn::RecScroll(_)
            | Btn::RecSort(_)
            | Btn::GangTab(_)
            | Btn::GangsMap
            | Btn::GangSkill(_)
            | Btn::GangScroll(_)
            | Btn::Informer(_)
            | Btn::Mode(_)
            | Btn::LtTabEmpty(_)
            | Btn::BoxBtn(..)
            | Btn::BoxClose(_)
            | Btn::BoxFrame(_) => true,
            Btn::Pg(b) => matches!(
                b,
                PgBtn::Section(_) | PgBtn::Article(_) | PgBtn::GraphCat(_) | PgBtn::GraphBar(_) | PgBtn::GraphAll(_) | PgBtn::MapOverlay(_) | PgBtn::MapTool(_) | PgBtn::MapClick | PgBtn::ClosePage
            ),
            Btn::Ord(b) => matches!(b, O::Card | O::View(_)),
            Btn::Rep(b) => matches!(b, R::Reports | R::Orders | R::Tab(_) | R::VerbStrip | R::Gang(_) | R::Prev | R::Next | R::Close | R::Prev2 | R::Next2),
            Btn::Acc(b) => matches!(b, A::MapTool(_) | A::MapOverlay(_) | A::MapExpand | A::MapClick | A::CloseTab | A::Card | A::CardView(_) | A::Vehicles | A::Biz(_)),
            Btn::Law(b) => matches!(b, L::Reports | L::Orders | L::Tab(_) | L::Prev | L::Next | L::CloseTab | L::WhoPrev | L::WhoNext | L::Vehicles),
            Btn::HitStreets
            | Btn::Act(_)
            | Btn::Offer(..)
            | Btn::OfferSelf(_)
            | Btn::Res(_)
            | Btn::CancelBribe(_)
            | Btn::Biz(_)
            | Btn::Swap
            | Btn::SwapTo(_)
            | Btn::MoveHood(_)
            | Btn::Tick(_)
            | Btn::SnitchAccept
            | Btn::SnitchReject
            | Btn::PayEdit
            | Btn::PayStep(_)
            | Btn::RecPay
            | Btn::PromoteHood
            | Btn::Send(_)
            | Btn::LtDemote
            | Btn::LtPay
            | Btn::HoodPay => false,
        }
    }
}

/// The hood-list scroll after the list changed: page 5 (`own`, 0x601390) steps back one page (4, not below 0)
/// once when `count <= scroll`; the Gangs page's refill `Org_gangs_cards_build` 0x750EF0 keeps the scroll
/// (cards `i < count - scroll` filled, the rest empty; up arrow `+0x44F0` enabled for scroll > 0, down `+0x44F1`
/// for count - scroll > 4).
fn list_scroll(scroll: usize, len: usize, own: bool) -> usize {
    if own && len <= scroll {
        scroll.saturating_sub(4)
    } else {
        scroll
    }
}

/// Resources-page actions (`sim::resources`, kinds 0x1B–0x22): weapon row / vehicle model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Res {
    /// Stock → holder (0x1B / 0x1F), or buy for the holder on the black market (0x1D / 0x21).
    WeaponIn(usize),
    VehicleIn(usize),
    /// Holder → stock (0x1C / 0x20), or sell on the black market (0x1E / 0x22).
    WeaponOut(usize),
    VehicleOut(usize),
    /// Black market / vehicle purchase: an item pressed (`OrgRes_price_buy` 0x530E00: weapon k / model m, the
    /// price panel opens).
    Pick(usize),
    /// The price panel: Accept Price (zone 0x109: one bought for the holder) / Reject Price (0x10A: closed).
    Accept,
    Reject,
    /// The price panel's own area (0x591B10: it takes the clicks it covers).
    Panel,
    /// Run 35 N2: a weapon / vehicle picture (hit test 0x62B220 while its state is 1; zone 0xE9 + 2k on the left,
    /// 0xF5 + 2k on the right): no click, a drag starts from it (resdrag.rs).
    Pic(u16),
}

/// Run 78 j: one lieutenant slot's left-page flags (organiser `+0x144 + 0x214 i`). `Org_lt_slots_build` 0x5FF5E0
/// (organiser open, every team action) sets `shown` back to 0 and keeps the flags, which stay with the slot's
/// place, not with its lieutenant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LtSlot {
    /// The skills panel, slot `+0x32` (organiser `+0x176`): set by 0x417390 / 0x600EF0.
    skills: bool,
    /// The squad panel, slot `+0x3E` (organiser `+0x182`): set by 0x417780 and a tab with report tab 5 on.
    squad: bool,
    /// The shown squad record `+0x28` (organiser `+0x16C`): set by every squad row click (0x5E5E70 zones
    /// 0x79..0x81, with or without the job card), 0 after 0x5FF5E0. 0x58F810 hit-tests its portrait (zone 0xDB,
    /// GU24) whenever the squad panel or the hood card is on.
    shown: usize,
    /// The hood card flag `+0x20` of each squad record (`+0x40 + 0x34 k`): set for the shown record by 0x417AF0,
    /// cleared for the shown record only (0x417780 / 0x417390 / 0x417020 / 0x416C90), so a record left by a row
    /// click with the job card shown keeps it.
    card: [bool; 9],
}

impl LtSlot {
    /// The port starts every slot on the squad panel (the original's 0x600EF0 does so for the shown slot at the
    /// organiser's open; another slot is reached by a tab, which shows its squad / skills panel first).
    const OPEN: LtSlot = LtSlot { skills: false, squad: true, shown: 0, card: [false; 9] };
}

pub struct Organiser {
    pub page: Page,
    /// Rival plans (rival_view.rs, not in the original): this organiser only looks ([`Btn::only_looks`]).
    watch: bool,
    group: Group,
    /// The selected person.
    sel: Option<ObjId>,
    /// The lieutenant whose squad was shown last: the target of "Give to" and "Hire to team".
    lt: Option<ObjId>,
    /// Run 78 l: the card's slot number `+0x13C` (the place of [`Self::lt`] in [`reports::lt_slots`], 0 at the
    /// open, 0x5FC8F0). The original keeps the number, not the lieutenant: when the shown lieutenant leaves (Sack /
    /// Kill / Demote, the rebuild 0x5FF5E0 and the clamp 0x686D80 to `+0x138` - 1) the card shows the one now in that
    /// place ([`Self::lt_sync`]).
    lt_ix: usize,
    /// Run 78 l: the lieutenant [`Self::lt_ix`] was last taken from (so a card lieutenant who leaves the gang's
    /// lists, not only the world, is noticed).
    lt_seen: Option<ObjId>,
    /// Lieutenants page: the skills mode (organiser `+0x45F9`, 0 at the start: the original opens on the squad
    /// panel): a lieutenant tab (0x5EE200) and the page's entry (0x600EF0) show the skills panel instead of the
    /// squad panel. Set only by the card's button (zone 0x67, [`Btn::SkillsMode`]).
    skills: bool,
    /// Run 78 j: the card's skills button state `+0x1453` (0 up, 1 pressed, 2 disabled for an empty slot): set by
    /// 0x417390 (1 / 2), cleared by 0x417780 / 0x417AF0 / 0x416C90 with the slot's skills flag, by a lieutenant tab
    /// with report tab 5 on and by the page's entry (0x600EF0).
    skills_btn: u8,
    /// Run 78 j: the left-page flags of each lieutenant slot (organiser `+0x144 + 0x214 i`, i the lieutenant's place
    /// in [`reports::lt_slots`]): see [`LtSlot`]. 0x46FD00 draws the slot `+0x13C`'s skills panel, then its squad
    /// panel, then the hood card of its shown record, each over the one before.
    lt_slots: [LtSlot; 8],
    /// Run 78 j: the squad row under the mouse (0x5E6C20 sets record `+0x21` of the hovered zone 0x79..0x81 every
    /// frame, while the organiser is the hovered window `+0xC`): 0x46FD00 draws that row in ink mode 1.
    squad_hover: Option<ObjId>,
    streets_hover: bool,
    /// Run 78 e: the mode group's Pool state `+0x3ADC` = 2 latch of 0x5E6C20 (Orders on with a category open, left
    /// page 3), cleared there once no category is open and the gang has pool hoods ([`Self::lt_cat_update`]).
    pool_lock: bool,
    /// Lieutenants page with the card: the pool row was clicked (the squad panel lists the pool, a front-end
    /// extension); the original panel lists the card lieutenant's squad.
    pool_on: bool,
    /// Sack / Kill waiting for the second click.
    pending: Option<Act>,
    /// Swap mode `+0x1455` = 1 and its target lieutenant (slot `+0x140`).
    swap: bool,
    swap_to: Option<ObjId>,
    /// A button pressed and waiting for the release (organiser `+0x3B70`, a pointer to its state byte, drawn
    /// pressed): Promote Hood / Send to Other Team. See [`Self::release`].
    armed: Option<Btn>,
    scroll: i32,
    msg: String,
    /// Resources page: the holder and the black-market switch.
    holder: Option<ObjId>,
    market: bool,
    /// Fan edition features of the organiser (the business sheet, bizsheet.rs): `edition::running_fan()` at the start.
    pub fan: bool,
    /// The black-market item whose price panel is open (`+0x3B34` / `+0x3B38` with the price `+0x3B28` != 0).
    buy: Option<usize>,
    /// Run 35 N2: the price panel sells (`+0x3B31`, `OrgRes_price_sell` 0x530EC0: half the price, the holder's item
    /// `buy`) instead of buying (`+0x3B30`).
    sell: bool,
    /// Accept Price disabled (`+0x3B01` = 2): set by a short buy price, Reject Price and a sale down to none; a
    /// market item can be dragged only while it is not (0x5EAB70).
    accept_off: bool,
    /// The global drag object (0x62F800: `DAT_0080C3E0` active, `DAT_0080C81C` the item 7..0x21) and where the
    /// held mouse was pressed / is now (`Input_poll_mouse`'s "moved while held" flag 0x80C3BC), resdrag.rs.
    res_drag: Option<u8>,
    res_press: Option<(i32, i32)>,
    /// The Lieutenants page's person drag (ltdrag.rs): (item, person), the pictures a drag starts from and the
    /// lieutenant tab boxes of the last draw.
    lt_drag: Option<(u8, ObjId)>,
    lt_drag_src: Vec<ltdrag::DragSrc>,
    lt_tab_boxes: Vec<(i32, i32, i32, i32)>,
    /// Run 78 g: the mode group's item boxes of the last draw whatever their state (0x5E6C20 tests the drop with
    /// `Organiser_hit_list` 0x62A940 on the group `+0x828`, which looks at the geometry only: no item state, no
    /// record in front).
    mode_boxes: Vec<(i32, i32, i32, i32)>,
    /// This frame's lieutenant tabs as the hot keys 1..8 press them (slot, button; not the shown one's, hotkeys.rs).
    key_tabs: Vec<(u8, Btn)>,
    res_mouse: (i32, i32),
    /// The last Resources draw: the weapons panel shown, Accept Price disabled (for the drag start).
    res_view: (bool, bool),
    /// The job card class `+0x2DD0` of the last card opened (0x5B1D70) or viewed (0x5B3440); 0x5B9C00 takes a bomb
    /// when it is 0x15, also on a Retry Order of another order (bug GU9, run 35 N2).
    card_class: u8,
    /// Recruit page: the category (organiser `+0x36F8`) and the first card shown (`+0x3B58`).
    rec_cat: u8,
    rec_scroll: usize,
    // GU43: a view of the Hoods tab only. Never reorder the gang list or the original refill.
    rec_sort_enabled: bool,
    rec_sort: Option<u8>,
    rec_previews: portrait::Cache,
    /// Gangs page: the selected tab (organiser `+0x42B4`); None = tab 0 (run 49 f4: no ctor write; the organiser is
    /// `operator_new(0x46CC)` without clearing in `Window_open` 0x62D363, so a fresh heap block gives 0, even when gang
    /// 0 is the player's; the only writers are in 0x5ECBA0: a tab click 0x5ECF32 and the Map / Gangsters switch
    /// (4 -> 0, 0x5ECE77 / 0x5ECEC2), so the tab is kept between visits of the page).
    gang_tab: Option<u8>,
    /// GU56. Show the selected computer rival's personality on the Diplomacy card.
    show_personalities: bool,
    enhanced_diplomacy: bool,
    /// Gangs page: the Map button's state `+0x4500` (group `+0x360`, zone 0x2C4 of 0x5ECBA0, run 49 f6): on, the
    /// right page is the Rooftop View window (`Organiser_set_pages(0, 4)`, the map marks `+0x2D7C` as layer 2);
    /// off, the gang's hood list (right page 0xE). `Organiser_set_pages` 0x414BA0 sets it to 0 when it shows right
    /// page 0xE and to 1 when the Gangs page gets another right page, so a page change to Gangs starts with it off.
    gangs_map: bool,
    /// Gangs page with the Map button on: right page 2, the City Plan, instead of 4 (run 77 b). Reached by Space
    /// (0x5E5050: right page 4 <-> 2 on any left page), the Rooftop page's City Plan tool (0x5E5C40 zone 0x30B,
    /// `Organiser_set_pages(0, 2)`) and the City Plan spread's Close Page back to the Gangs page (0xE, 2), after
    /// which the tail of 0x414BA0 sets `+0x4500` = 1 (right page != 0xE).
    gangs_plan: bool,
    /// `+0x11C`: the previous left page, written by `Organiser_set_pages` 0x414BA0 whenever the left page changes
    /// from one that is not a map spread (2 / 4). The spreads' Close Page (0x5E52D0 / 0x5E5920, set_pages(1, 2) /
    /// (1, 4)) goes back to it: the Lieutenants (3), the Accountant (7), the Lawyer (8) or the Gangs page (0xE),
    /// the pages whose City Maps nav tab or map button goes to the spread directly (the others go through (3, 2)).
    prev_left: Page,
    /// Gangs right page: skill tab (`+0x44F8`) and scroll (`+0x44F4`).
    gang_skill: u8,
    gang_scroll: usize,
    /// The Gangs page's last hood order: its input (the walk's known hoods with their keys) and the result (run 79 l:
    /// the order pass is O(n^3), so a page that shows the same hoods reuses it).
    gang_order: std::cell::RefCell<Option<(Vec<(u8, ObjId)>, Vec<ObjId>)>>,
    /// Right page 5 (the gang's hood list): skill tab (`+0x2568`) and scroll (`+0x3B5C`); kept apart from the
    /// Gangs page's like the original.
    hl_skill: u8,
    hl_scroll: usize,
    /// The open pay editor is the Lieutenants page's squad-hood editor (zone 0x70, `+0x145B`; flag `+0x30` of the
    /// hood's record), not the lieutenant's (zone 0x6A) or the hood list's (zone 158).
    pay_squad: bool,
    /// Option (docs/BUGS.md GU3, off = original): finish the swap mode. In the original nothing ever sets the
    /// target slot `+0x140` or the right page 3, so the move button `+0x145C` is always disabled and a tab click
    /// in swap mode just changes the card; with the fix a tab click picks the target and the move button works.
    pub swap_fix: bool,
    /// GU47: the Little Black Book's icon is offered (black_book.rs), and its place in frame pixels.
    pub(crate) book: bool,
    /// GU48: the Game Options page offers the Screen size list (screen_size.rs).
    pub(crate) screen_size: bool,
    book_at: Option<(i32, i32, i32, i32)>,
    /// Option (docs/BUGS.md GU28, off = original): with report tab 5 on, a lieutenant tab also closes the new slot's
    /// hood card and skills flag, and entering left page 3 in the skills mode closes the slot's squad panel and hood
    /// card, so the panel shown is the one the tab / the skills button says.
    pub slot_fix: bool,
    /// GU38: squad promotions use the same capacity as the pool.
    pub promotion_limit_fix: bool,
    /// Option (docs/BUGS.md GU4, off = original): the squad hood card's overlays (prison bars / tied to a chair,
    /// records `+0x64E` / `+0x654`), whose record flags the original never sets ([`hood_card_flags`]).
    pub hood_overlay_fix: bool,
    /// Gangs page: the selected informer tab (`+0x455C`, None = −1) and the ticked gang slots (`+0x4548..+0x454C`).
    informer: Option<u8>,
    ticks: [bool; sim::informer::SLOTS],
    /// Hood-list pay editor: the hood and the offer (organiser `+0x4138`), open while `Some`.
    pay_edit: Option<(ObjId, i32)>,
    /// A press on a repeating button held down (Increase / Decrease Pay, the job card's level arrows): the step and
    /// the time ([`crate::street_balloons::now_ms`]) from which the held button repeats it (`Organiser_update`
    /// 0x5E4500's hold gate `+0x2648`, [`HOLD_REPEAT_MS`]).
    hold: Option<(HoldStep, u64)>,
    /// The lieutenant card's team name box `+0x14B4` (teamname.rs), while the card of left page 3 is shown.
    team: Option<teamname::TeamEdit>,
    /// The box as drawn for a card the box was not yet loaded for (its rectangle and glyph offsets for the next press).
    team_drawn: Option<teamname::TeamEdit>,
    /// The lieutenant whose card this frame's page drew with the box (drawn after the page, `team_draw_shown`).
    team_card: Option<ObjId>,
    /// Recruit page: the Pay Demand panel is open (`+0x1485` = 1, card block `+0x3658`).
    rec_pay: bool,
    /// Recruit page: Recruit to Team stays drawn pressed after a press (`+0x1486` = 1 while the release pointer
    /// `+0x3B70` names `+0x1483`, bug GU16) until the button is disabled.
    rec_team_held: bool,
    /// Resources page opened from the mode group: 1 Vehicles (`+0x3ADD` = 1, 0x5312D0), 2 Weapons (`+0x3ADE` = 1,
    /// 0x531030), 0 otherwise.
    res_mode: u8,
    /// The Resources page's mode group `+0x828`: false until a Vehicles / Weapons item is chosen (the original's bare
    /// entry draws the holder card and the page's records but no panels).
    res_mode_set: bool,
    /// The Resources page's lieutenant tab states (`+0x3B3C`, 8 bytes): the four ways onto the page with a
    /// lieutenant holder (Weapons 0x531030, the black-market jump 0x531170, Vehicles 0x5312D0 and its jump twin
    /// 0x5315B0 while `+0x3B50` = 0) set 2 for every slot, then 0 for each lieutenant slot (`+0x138`);
    /// `Org_draw_resources_left` 0x4766B0 draws the tab group with this array (the holder's slot `+0x3B44` pressed)
    /// and a head on every tab that is not 2. Nothing else writes it: a page reached otherwise (a test or start
    /// option going straight to the page, as the emulator capture of 2026-11-27 did) keeps the zeroed array of a new
    /// organiser, every slot plain (`TODO(verify)` that the original's constructor zeroes it).
    res_tabs: [u8; 8],
    /// The page (and whether the hood list was shown) before the mode group opened the Resources page: Vehicles /
    /// Weapons in state 1 go back with `Organiser_set_pages(1, 1)` (1 = the previous left / right page,
    /// `+0x11C` / `+0x120`, 0x414BA0).
    res_back: Option<(Page, bool)>,
    /// Top-left of the 800×600 layout in the frame (the original's `+0x45FC/+0x4600`).
    ox: i32,
    oy: i32,
    /// 640×480 with the 640 set: drawing and clicks in 800×600 virtual coordinates (org_art.rs).
    small: bool,
    /// Top-left of the text content (inside the book's pages when the art is there).
    l: i32,
    t: i32,
    /// Column width, the right column's x, the lowest y and the rightmost x of the content.
    cw: i32,
    r: i32,
    bottom: i32,
    right_edge: i32,
    /// Built face portraits (`Portrait_get` 0x53F4E0).
    faces: portrait::Cache,
    cards: card_photos::Cards,
    /// The newspaper of this organiser visit (built when the page opens), graph / map / options state.
    news: Option<pages::News>,
    graph: pages::Graph,
    map: pages::MapPage,
    opts: pages::Options,
    ord: orders::OrdUi,
    /// `+0x313C`: Adjust protection's level as last set in this organiser (the class-5 card's open 0x5B1D70 = 2, its
    /// arrows 0x5B1600, viewing a class-5 plan 0x5B3440 = the plan's `+0x1C`). 0x6C8710 prints it on every class-5
    /// job card (This Week's / Last Week's Orders, crimes). Writers only those three (run 49 f5); the organiser
    /// object (`operator_new(0x46CC)` in `Window_open` 0x62D363) is not cleared, so before the first write it is heap
    /// residue (and values outside 0..4 print no level); the port's organiser is made per visit and starts at 2.
    prot_level: i32,
    /// `+0x3158` / `+0x315C`: Set up business's front as last set in this organiser (run 49 f6: writers only the front
    /// scan 0x69DAB0 / panel through pointers and viewing a class-2 plan 0x5B3440 = its `+0x46` / `+0x48`; the card
    /// open 0x5B1D70 keeps it, so a legal business's order 0x5B8ED6 takes the last card's front). Heap residue before
    /// the first write, taken as (0, 0). The plan view's write is not modelled (`PlanLine` has no front).
    biz_front: (i32, i32),
    /// `+0x3144`: the job card's price as last set in this organiser. The card open 0x5B1D70 does not clear it, so a
    /// new card starts with the previous card's price until its own pick sets one (seen in the emulated original:
    /// a second Buy premises card opens with the first card's quote). The card constructor 0x5A9340 leaves
    /// `+0x3144` unchanged (two different synthetic prefilled words survived an emulator call, without stubs).
    /// Before the first price write the original therefore has heap residue; the port uses a deterministic 0.
    card_price: i32,
    /// `+0x2E08`: the job card's selectable grid as last left in this organiser. Every class but Set up business
    /// rebuilds it when its card opens (0x5AB150); Set up business (class 2) does not, so its card opens showing the
    /// previous card's grid until a business type is chosen (emulated original). `None` before the first card.
    card_grid: Option<formats::save::objects::BitGrid>,
    /// `+0x34CA`: Set up business's front bit as last set in this organiser; 0x5B1D70 keeps it too (0xFF = none).
    biz_front_bit: u8,
    /// `+0x3169`: the job card's recruit person type as last set in this organiser; 0x5B1D70 sets it only for a
    /// Recruit card, so the other cards keep the last one (emulated original: a Buy premises card after a Recruit
    /// card still holds 0x1D). 0 before the first Recruit card of a visit (as the first card of a visit reads).
    card_recruit: u8,
    rep: reports::RepUi,
    /// `Organiser_set_pages` 0x414BA0: the Lieutenants page's report state (`+0x1461` / `+0x1462` -> `+0x4588` /
    /// `+0x4589`, `+0x14CC..+0x14E0` -> `+0x458C..`, kept flag `+0x45A4`) saved when the left page 3 goes, put back
    /// when it comes again (jobcard.rs `lt_pages_enter`).
    lt_saved: Option<reports::RepUi>,
    /// The same for the Accountant (left page 7: `+0x45A8..+0x45C0`, kept flag `+0x45C4`) and the Lawyer page (8:
    /// `+0x45C8..+0x45E0`, `+0x45E4`), saved when the page goes; their entries (accountant.rs `acc_enter`, lawyer.rs
    /// `law_enter`) put back Reports / Orders and the order category (jobcard.rs `staff_pages_restore`).
    acc_saved: Option<reports::RepUi>,
    law_saved: Option<reports::RepUi>,
    /// A set_pages call on the Lieutenants page whose tail (0x5B3440(-1, 0) with Orders on, no card, plans) has not
    /// run yet (jobcard.rs `lt_pages_tail`).
    pages_call: bool,
    /// The Prisoners report's interrogation lists (run 35 N, reports.rs).
    prison: reports::PrisonUi,
    clip: clipboard::ClipUi,
    acc: accountant::AccUi,
    law: lawyer::LawUi,
    /// The map windows beside the cards: the Lieutenants page's right page, the Rooftop spread (ltmap.rs).
    ltmap: ltmap::LtMap,
    /// The windows the map windows open in the organiser layer: legend, lieutenant list, building window
    /// (mapwins.rs).
    wins: mapwins::MapWins,
    /// The job card's index `+0x2E3C` (Previous / Next Job Card, 0x5B1600 → 0x5B3440): one field for the
    /// Lieutenants page's card and the accountant's Audit card, never reset (the original's organiser field).
    card_index: usize,
    /// The job card's target lists `+0x3314 + 8 n` and grids (`Org_build_target_lists` 0x5AB500, built when the
    /// organiser opens: the first draw; targets.rs).
    targets: Option<std::rc::Rc<targets::TargetLists>>,
    /// BUGS.md GU30 (improvement, on by default, off with `--original-bugs` / `--keep-bug GU30`): the Kill card's
    /// picker names each rival hood's role ([`clipboard::kill_role`]). Tests set it directly.
    kill_roles: bool,
    /// GU34: a held level arrow of the Adjust protection card stops at 0 / 4 (off: the original's unbounded step).
    level_bound: bool,
    /// GU31: explain the order or rating at the pointer without adding a click target.
    skill_tips: bool,
    /// A speech sample to play (`Samples\Male|Female\<name>.wav`; true = female): the failed give of a job card
    /// (0x5BBEE0); main.rs takes it.
    pub voice: Option<(&'static str, bool)>,
    /// A sample file of the organiser's own (`Snd_play_wav_file` 0x7301E0 on `+0x33EC`, e.g. the prisoner actions'
    /// `Samples/ManDie.wav`), taken by the window loop like [`Self::voice`].
    pub sample: Option<String>,
    /// Clickable areas of the last frame: (x, y, w, h, what).
    buttons: Vec<(i32, i32, i32, i32, Btn)>,
    /// Run 35 N3: the Resources pictures' sprite-pixel hit test (0x62B220 -> 0x6A1420): button, file, the record's
    /// own frame (the unlit one, record `+5`) and the record's position (organiser `+0x45FC / +0x4600` + record).
    pic_px: Vec<(Btn, u8, u16, i32, i32)>,
    /// The message boxes over the organiser, oldest first (confirm.rs: handles `+0x14C0`, `+0x423C`, `+0x4244`,
    /// `+0x4290`, `+0x3178` and orphans), the last id given, the box drag in progress, the screen and frame borders
    /// of the last draw.
    boxes: Vec<confirm::OrgBox>,
    box_seq: u32,
    box_drag: Option<(u32, crate::windrag::Drag)>,
    box_screen: (i32, i32),
    box_borders: crate::windrag::Borders,
    /// The update states `+0x4238` / `+0x4298` / `+0x45F8` (confirm.rs).
    flow: confirm::Flow,
    /// The graph copy `+0x3CAC..` (`Graph_prepare` 0x440390, confirm.rs) and whether this opening filled it.
    graph_mem: Vec<i32>,
    graph_ready: bool,
    /// A load / new city / restart replaced the session's world (confirm.rs `new_world`): the window loop resets its
    /// own state that names objects (main.rs `new_world_ui`).
    world_replaced: bool,
    /// The hood list's Sack / Kill buttons of the last frame (their box has the `+0x13CC +0x8B2` width).
    list_acts: Vec<(i32, i32, i32, i32)>,
    /// Run 78 h: the person the buttons of the lieutenant card and the squad hood card act on (rectangle, person), as
    /// 0x5E5E70 / 0x5E6C20 take the slot's lieutenant `+0x158` (Sack / Kill / Demote / pay) and the shown squad
    /// record's hood `+0x18` (the hood card's buttons) whatever is selected (on the Recruit page the selection is the
    /// candidate, `+0x3700`).
    card_tgt: Vec<(i32, i32, i32, i32, ObjId)>,
    /// Run 78 h: Recruit page with report tab 5 released (`+0x14CC` = -1): 0x416EB0 on right page 6 (a squad row,
    /// the squad panel from the skills / hood card, a tab in that state) clears the tab but keeps the page.
    rec_tab_off: bool,
    /// Run 78 h, GU27: the category the shown candidate cards were filled from (0x601760) when it is not the tab's
    /// (`+0x36F8`): tab 5 pressed again with the tab released runs 0x418230 (the first category with candidates)
    /// without a refill.
    rec_fill: Option<u8>,
}

/// A NUL-terminated byte string.
/// The Gangs page's card header `+0x1414 +0x78`: 0x750E00 sets it from `+0x2BC` of the tab's gang object
/// (`+0x42BC + 4·tab`), the short name "F. Surname" that `Gang_apply_leader` 0x669210 / 0x46BB10 write
/// (bytes, Latin-1).
pub(super) fn gang_header(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect()
}

/// 0x750E00: the boss overrides the three name lookups (0x6DE960/80/70).
fn boss_lines(g: &formats::save::objects::person::Gang) -> [String; 3] {
    [gang_header(&g.first_name), format!("\"{}\"", gang_header(&g.nick_name)), gang_header(&g.second_name)]
}

/// The Gangs page's unattached tab ([`Btn::GangTab`] value, the original's tab 4).
const TAB_UNATTACHED: u8 = 4;

/// 0x74EDA0 fills organiser +0x42BC by display colour (0x666B10). Only the
/// narrow Fan tabs follow gang order. An unused colour has no active gang.
fn gang_of_tab(w: &World, t: u8) -> usize {
    if t == TAB_UNATTACHED || w.gang_count() > sim::gang_slots::ORIGINAL_GANGS {
        return sim::informer::slot_gang(usize::from(t));
    }
    (0..w.gang_count()).find(|&g| w.values.g_214[g] == t).unwrap_or(usize::MAX)
}

/// Fixed colour buttons in the reports (0x4ACDF8, 0x4ACEB8) and the graph
/// legend (0x4403FB). Keep the four report slots in gang order in wide games.
fn colour_gangs(w: &World) -> [Option<u8>; 4] {
    std::array::from_fn(|i| {
        let g = gang_of_tab(w, i as u8);
        (g < w.gang_count()).then_some(g as u8)
    })
}

/// The tab value at position `pos` of `count` tabs: the original's five (0..3, unattached 4), or with more than
/// four gangs `count - 1` gang tabs (gangs 0..3, then 4..7 as 5..=8) and the unattached tab last.
fn tab_of_pos(pos: usize, count: usize) -> u8 {
    if count <= 5 || pos < 4 {
        pos as u8
    } else if pos + 1 == count {
        TAB_UNATTACHED
    } else {
        pos as u8 + 1
    }
}

/// Fan, more than four gangs (run 82 aa, owner answer 6): the Gangs page's tab column with `states.len()` narrower
/// tabs (gangs, then the unattached tab), made from the original five (group record `+0x2E2`): the column from the
/// first tab's top to the last tab's bottom split in equal bands, each showing the middle of its source tab (the
/// group background for state 0, the pressed / disabled sprite for 1 / 2). Gangs 0..3 show tabs 0..3, gangs 4..7
/// tab 0 (red) with their colour's remapped palette (`colours[g]`), the unattached tab tab 4. Returns the bands'
/// boxes (virtual coordinates).
fn narrow_tabs(f: &mut Frame, oa: &org_art::OrgArt, g: &crate::org_rec::Group, states: &[u8], colours: &[usize], ox: i32, oy: i32) -> Vec<(i32, i32, i32, i32)> {
    use crate::org_rec::virt_640;
    let small = f.small;
    let (r, items) = if small { (g.rec.r640, &g.items.r640) } else { (g.rec.r800, &g.items.r800) };
    let at = |x: i32, y: i32| if small { (virt_640(x), virt_640(y)) } else { (ox + x, oy + y) };
    let (gx, gy) = at(r.x, r.y);
    let item = |i: usize| items.get(i).map_or((gx, gy), |&(dx, dy)| at(r.x + dx, r.y + dy));
    let last = items.len().saturating_sub(1);
    // the original tabs' height (virtual) and the column
    let tab_h = if items.len() > 1 { item(1).1 - item(0).1 } else { 64 };
    let (top, bottom) = (item(0).1, item(last).1 + tab_h);
    let bg_w = oa.sprite(r.file, u16::from(r.bg)).map_or(46, |s| i32::from(s.w));
    let x1 = if small { gx + virt_640(bg_w) } else { gx + bg_w };
    let n = states.len().max(1) as i32;
    let prev_clip = f.clip;
    let mut boxes = Vec::new();
    for (pos, &st) in states.iter().enumerate() {
        let (b0, b1) = (top + (bottom - top) * pos as i32 / n, top + (bottom - top) * (pos as i32 + 1) / n);
        let unatt = pos + 1 == states.len();
        let (src, pal) = if unatt {
            (last, std::borrow::Cow::Borrowed(&oa.rgb))
        } else if pos < 4 {
            (pos, std::borrow::Cow::Borrowed(&oa.rgb))
        } else {
            (0, crate::gang_colour::palette(&oa.rgb, colours.get(pos).copied().unwrap_or(0)))
        };
        // the source tab's middle band at this band: everything of the source tab shifted by `dy`
        let dy = b0 - (item(src).1 + (tab_h - (b1 - b0)) / 2);
        f.set_clip(gx, b0, x1, b1);
        oa.draw_pal(f, r.file, u16::from(r.bg), gx, gy + dy, &pal);
        if let Some(sp) = r.item_sprite(src, st) {
            let (ix, iy) = item(src);
            oa.draw_pal(f, r.file, u16::from(sp), ix, iy + dy, &pal);
        }
        // run 82 ac: the white gang's tab (colour slot 7) gets a small white swatch in a black frame at its top
        // right, so it is not taken for the unattached tab (a cream-coloured hat band) below it
        if !unatt && colours.get(pos) == Some(&7) {
            let (sx, sy) = (x1 - 8, b0 + 3);
            f.fill(sx, sy, 6, 6, 0x000000);
            f.fill(sx + 1, sy + 1, 4, 4, 0xFFFFFF);
        }
        f.clip = prev_clip;
        boxes.push((gx, b0, x1 - gx, b1 - b0));
    }
    boxes
}

/// Fan, more than four gangs (run 82 ac): the informer view's tick buttons, one narrow band per gang (in gang order)
/// and the unattached hoods' last, cut from the original five ticks (`ticks`, their marks `marks`) over the span from
/// the first tick's left edge to the last one's right edge, each band the middle of its source as `narrow_tabs` does.
/// `bands`: (source tick, its sprite offset (1: the own gang's blank tick of `--fix-bug GU14`), source mark, colour
/// slot to remap the source's red shades to or `None`, ticked). Returns each band's box.
fn narrow_ticks(
    f: &mut Frame,
    oa: &org_art::OrgArt,
    ticks: &[crate::org_rec::Pair<crate::org_rec::SprRec>],
    marks: &[crate::org_rec::Pair<crate::org_rec::SprRec>],
    bands: &[(usize, u8, usize, Option<usize>, bool)],
    ox: i32,
    oy: i32,
) -> Vec<(i32, i32, i32, i32)> {
    use crate::org_rec::virt_640;
    let small = f.small;
    let rec = |r: &crate::org_rec::Pair<crate::org_rec::SprRec>| if small { r.r640 } else { r.r800 };
    let at = |r: &crate::org_rec::Pair<crate::org_rec::SprRec>| {
        let s = rec(r);
        if small {
            (virt_640(s.x), virt_640(s.y))
        } else {
            (ox + s.x, oy + s.y)
        }
    };
    let size = |r: &crate::org_rec::Pair<crate::org_rec::SprRec>| {
        let s = rec(r);
        oa.sprite(s.file, u16::from(s.sprite)).map_or((0, 0), |sp| (i32::from(sp.w), i32::from(sp.h)))
    };
    let (Some(first), Some(last)) = (ticks.first(), ticks.last()) else { return Vec::new() };
    let (x0, y0) = at(first);
    let x1 = at(last).0 + size(last).0;
    let h = size(first).1;
    let n = bands.len().max(1) as i32;
    let prev_clip = f.clip;
    let mut boxes = Vec::new();
    for (pos, &(src, add, msrc, colour, ticked)) in bands.iter().enumerate() {
        let (b0, b1) = (x0 + (x1 - x0) * pos as i32 / n, x0 + (x1 - x0) * (pos as i32 + 1) / n);
        let mid = (b0 + b1) / 2;
        let pal = match colour {
            Some(c) => crate::gang_colour::palette(&oa.rgb, c),
            None => std::borrow::Cow::Borrowed(&oa.rgb),
        };
        f.set_clip(b0.max(prev_clip.0), prev_clip.1, b1.min(prev_clip.2), prev_clip.3);
        let mut put = |r: &crate::org_rec::Pair<crate::org_rec::SprRec>, add: u8| {
            let ((x, y), (w, _)) = (at(r), size(r));
            let s = rec(r);
            oa.draw_pal(f, s.file, u16::from(s.sprite + add), x + mid - (x + w / 2), y, &pal);
        };
        if let Some(t) = ticks.get(src) {
            put(t, add);
        }
        if ticked {
            if let Some(m) = marks.get(msrc) {
                put(m, 0);
            }
        }
        f.clip = prev_clip;
        boxes.push((b0, y0, b1 - b0, h));
    }
    boxes
}

/// The book palette index of gang index `gi`'s colour (0x7AF9FC[game `+0x214 + gi`], `org_art::ink::ROWS4`): as
/// the original's lookups in a game of up to four gangs (`g_214[gi & 3]`, 0 past the table); in a Fan game of more
/// gangs the colour slots 4..7 take the book palette entry nearest to their remapped red ink (run 82 aa,
/// crate::gang_colour).
pub(super) fn gang_ink_index(w: &World, gi: usize) -> u8 {
    let c = usize::from(w.values.g_214[w.gang_slot_index(gi)]);
    if w.gang_bytes() == sim::gang_slots::ORIGINAL_GANGS || c < 4 {
        return org_art::ink::ROWS4.get(c).copied().unwrap_or(0);
    }
    org_art::get().and_then(|oa| crate::gang_colour::ink_index(&oa.rgb, &org_art::ink::ROWS4, c)).unwrap_or(0)
}

/// The RGB ink of colour slot `c` on the book (`org_art::ink::ROWS4` through the book palette; slots 4..7
/// remapped, crate::gang_colour).
pub(super) fn slot_ink_rgb(oa: &org_art::OrgArt, c: usize) -> u32 {
    crate::gang_colour::ink_rgb(&oa.rgb, &org_art::ink::ROWS4, c)
}

const ROW: i32 = 14;
/// Below the lieutenant card (pay box +0x90 at y 163, two 16-pixel text rows; front-end placement of the lists).
const CARD_BOTTOM: i32 = 205;

/// The lieutenant card's three digit counters (`Org_draw_lieutenants_left` 0x46FD00): hoods in his list + 1 (the
/// slot count `+0x20`, capped at 9 + 1), his weapons `+0x184 + +0x188 + +0x18C + +0x190 + +0x194`, and his cars
/// (object `+0x22C`, the count of his car list `+0x220`; the third is drawn for a lieutenant only). The car count
/// is the live child list, which the Resources page's give / take / buy / sell change (owner report 2026-11-11 R2:
/// the port counted the list as loaded, `T1F::vehicles`, so a given car never showed).
fn lt_counters(w: &World, id: ObjId) -> [i32; 3] {
    let hoods = w.obj(id).child_list("hoods_a").len().min(9) as i32;
    let (guns, cars) = match &w.obj(id).data {
        ObjData::T1F(p) => ((p.f_184 + p.f_188 + p.f_18c + p.f_190 + p.f_194) as i32, sim::resources::vehicles(w, id).len() as i32),
        _ => (0, 0),
    };
    [hoods + 1, guns, cars]
}

/// The lieutenant's rank (`slot +0x2C`, `Org_lt_slots_build` 0x5FF5E0): (f_174 · 64 / (week length / 60)) · 13 / 64,
/// at most 12 and at least 1 for a non-zero f_174 (week length game +0x86E4 = 720000). The card badge is file 1
/// #30 + rank, the tab head #67 + rank.
fn lt_rank(w: &World, id: ObjId) -> u8 {
    match &w.obj(id).data {
        ObjData::T1F(p) => {
            let v = ((u64::from(p.f_174) << 6) & 0xFFFF_FFFF) / u64::from(720_000u32 / 0x3C);
            let r = ((v * 13) >> 6).min(12) as u8;
            if p.f_174 != 0 && r == 0 { 1 } else { r }
        }
        _ => 0,
    }
}

/// The star bars of `FUN_00601e80` (0..10): intelligence `>> 4`, then the skill bytes `>> 2` in the label order
/// (organisation, business, firearms, fists, knives, arson, explosives, intimidation, driving, stealth), each
/// through the table 1 2 2 3 3 4 4 5 6 7 8 8 8 9 10 10; only intelligence for a person without skills.
fn skill_bars(w: &World, id: ObjId) -> Vec<u8> {
    const TBL: [u8; 16] = [1, 2, 2, 3, 3, 4, 4, 5, 6, 7, 8, 8, 8, 9, 10, 10];
    const ORDER: [usize; 10] = [9, 3, 7, 1, 8, 0, 5, 6, 2, 4];
    let Some((_, a)) = sim::hoods::abilities(w, id) else { return Vec::new() };
    let mut vals = vec![TBL[usize::from(a.intelligence >> 4)]];
    if let Some(sk) = a.skills {
        vals.extend(ORDER.iter().map(|&i| TBL[usize::from(sk[i] >> 2).min(15)]));
    }
    vals
}

/// The hoods of gang `g` that gang `me` knows (hood flags `+0x84` bit `8 + me`), as the Gangs right page lists them
/// for skill tab `skill` (0 Intelligence, 1..10 the skills in the order of [`skill_bars`]): members in the walk of
/// 0x74F690 / 0x74FE30. Gang hood lists `+0x13C`, `+0x15C` come first, then each lieutenant, his hoods at
/// `+0x114`, `+0x1A0`, `+0x1E0` (first list only) and gangsters at `+0x1C0` with their hoods. The page
/// also includes business runners at `+0x1BC` and their hoods (0x75064D, [`sim::informer::gang_walk`]).
/// After each addition 0x74EFA0 re-sorts the list by exchange sort (descending by the raw skill byte: `+0x80`,
/// `+0xB5`, `+0xAF`, `+0xB3`, `+0xAD`, `+0xB4`, `+0xAC`, …).
/// `g` = 4 (the Unattached tab): the type-0x1D hoods on game lists `+0x124` then `+0x64` that `me` knows (the other
/// branch of 0x74FE30, [`sim::informer::gang_walk`]).
#[cfg_attr(not(test), allow(dead_code))]
fn gangs_hoods(w: &World, g: usize, me: usize, skill: usize) -> Vec<ObjId> {
    exchange_order(gangs_keys(w, g, me, skill))
}

/// The known hoods of [`gangs_hoods`] in the walk's order, each with its key (the skill tab's value).
fn gangs_keys(w: &World, g: usize, me: usize, skill: usize) -> Vec<(u8, ObjId)> {
    const ORDER: [usize; 10] = [9, 3, 7, 1, 8, 0, 5, 6, 2, 4];
    let all = sim::informer::gang_walk(w, g);
    let key = |id: ObjId| -> u8 {
        let Some((_, a)) = sim::hoods::abilities(w, id) else { return 0 };
        match skill {
            0 => a.intelligence,
            k => a.skills.map_or(0, |sk| sk[ORDER[(k - 1).min(9)]]),
        }
    };
    all.into_iter().filter(|&id| w.obj(id).data.hood_base().is_some() && sim::informer::known_by(w, id, me)).map(|id| (key(id), id)).collect()
}

/// The original's exchange pass after every insertion (descending keys), on keys taken once per hood (run 79 l: the
/// key was looked up in every comparison, O(n^3) look-ups per frame on the Gangs page; same order).
fn exchange_order(keys: Vec<(u8, ObjId)>) -> Vec<ObjId> {
    let mut out: Vec<(u8, ObjId)> = Vec::new();
    for k in keys {
        out.push(k);
        for i in 0..out.len() {
            for j in i..out.len() {
                if out[i].0 < out[j].0 {
                    out.swap(i, j);
                }
            }
        }
    }
    out.into_iter().map(|(_, id)| id).collect()
}

/// A lieutenant's squad is full: the organiser slot field `+0x164` (slot +0x20, 0x5FF5E0) counts the hoods (type
/// 0x1D) of his list `+0x1A0` as it fills the slot's 9 hood cards and stops at 9 (run 80 j: then the street list
/// `+0x1C0`, [`squad_rows`]). Slot +0x20 = 9 disables Send to Other Team (0x5E7990, `+0x1486` = 2) and moving a hood
/// to that slot (0x5E6C20 / 0x5FF5E0 / 0x67F9A0, `+0x145C` = 2).
fn squad_full(w: &World, lt: ObjId) -> bool {
    squad_rows(w, lt).len() >= 9
}

/// The squad hood card's record flags `+0x23` (arrested: prison bars `+0x64E`) and `+0x24` (held captive: tied to
/// a chair `+0x654`). The shipped `Org_lt_slots_build` 0x5FF5E0 never sets them (both 0); with the GU4 fix they
/// follow the hood's `+0x84` as the hood list builder 0x601390 and 0x750EF0 set theirs: bit 19 (0x80000) gives
/// `+0x24`, else bit 7 (0x80) gives `+0x23`.
fn hood_card_flags(w: &World, h: ObjId, fix: bool) -> [bool; 2] {
    if !fix {
        return [false, false];
    }
    let flags = w.obj(h).data.hood_base().map_or(0, |hb| hb.flags);
    if flags & 0x80000 != 0 {
        [false, true]
    } else {
        [flags & 0x80 != 0, false]
    }
}

/// Shared by the pool and GU43. Compare the raw bytes, not rounded stars.
fn hood_sort_key(w: &World, id: ObjId, skill: usize) -> u8 {
    let Some((_, a)) = sim::hoods::abilities(w, id) else { return 0 };
    match skill {
        0 => a.intelligence,
        k => a.skills.map_or(0, |sk| sk[formats::tables::hoods::HOODS_FILE_ROW_SLOT[(k - 1).min(9)]]),
    }
}

/// The hood list of right page 5 (`Org_pool_build` 0x602560, rebuilt when `+0x2640` is set, then the cards by
/// `Org_hoods_build` 0x601390): only the player's gang pool lists `+0x13C` (hoods_a) then `+0x15C` (hoods_b), in
/// list order, no knowledge filter. Per skill tab (11 arrays of 0x60 at `+0x14E4`; keys as [`gangs_hoods`]) each
/// hood is appended while the tab holds fewer than 96, else it replaces the last entry when its key is larger;
/// after each insert the tab is re-sorted by the same descending exchange sort. The total `+0x2644` counts every
/// pool hood, but the cards and the down arrow (`min(+0x2644, 0x60) - scroll > 4`) never get past entry 96.
fn pool_hoods(w: &World, gang: ObjId, skill: usize) -> Vec<ObjId> {
    let key = |id| hood_sort_key(w, id, skill);
    let go = w.obj(gang);
    let mut out: Vec<ObjId> = Vec::new();
    for &id in go.child_list("hoods_a").iter().chain(go.child_list("hoods_b")) {
        if out.len() < 0x60 {
            out.push(id);
        } else if key(out[0x5F]) < key(id) {
            out[0x5F] = id;
        } else {
            continue;
        }
        for i in 0..out.len() {
            for j in i..out.len() {
                if key(out[i]) < key(out[j]) {
                    out.swap(i, j);
                }
            }
        }
    }
    out
}

/// The selected informer's offer on the Gangs page (organiser `+0x4550..+0x4568`).
struct Snitch {
    inf: ObjId,
    /// The informers listed this week (`+0x4550`, 0x751230).
    listed: Vec<ObjId>,
    /// `+0x9C[g]` (0x6317B0).
    knows: [i32; sim::informer::SLOTS],
    /// `+0x4564` (sum of 0x631F40 over the ticked gangs).
    price: i32,
    first: String,
    last: String,
    text: String,
}

/// First name and surname of a person (virtuals +0x70(0xF) / +0x74(0xF), the name tables as [`crate::names::person`]).
fn first_last(w: &World, id: ObjId) -> (String, String) {
    crate::names::first_last(w, id).map(|(f, l)| (f.into_owned(), l.into_owned())).unwrap_or_default()
}

/// The informer's text of 0x751370 (exe strings 0x7C10F0..0x7C11A4): `name` = "First Last"; nothing ticked: "%s asks
/// which gangs you want information on."; else "I know " then per ticked gang 0..3 "1 of %s's hoods" /
/// The known-hood count and the none-known line (`knows[g]` = 1 / ≥ 2 / below 2, `%s` = the gang boss's surname),
/// joined by ", " and " and " before the last ticked item, "." after the last gang when slot 4 is not ticked, then
/// for slot 4 the one-hood / N-hoods / no-hoods lines. Fan, more than four gangs (run
/// 82 ac): gangs 4..7 (slots 5..8, `sim::informer::slot_gang`) after gang 3, before the unattached hoods;
/// `surnames` by gang.
fn snitch_text(name: &str, ticked: &[bool], knows: &[i32], surnames: &[String]) -> String {
    let mut left = ticked.iter().filter(|&&t| t).count();
    if left == 0 {
        return format!("{name} asks which gangs you want information on.");
    }
    let mut out = String::from("I know ");
    for g in (0..4).chain(5..ticked.len()) {
        if !ticked[g] {
            continue;
        }
        let sn = surnames.get(sim::informer::slot_gang(g)).map_or("", |s| s.as_str());
        out += &match knows[g] {
            1 => format!("1 of {sn}'s hoods"),
            k if k < 2 => format!("nothing of {sn}'s hoods"),
            k => format!("{k} of {sn}'s hoods"),
        };
        left -= 1;
        out += match left {
            0 => ".",
            1 => " and ",
            _ => ", ",
        };
    }
    if ticked[4] {
        out += &match knows[4] {
            1 => formats::tables::ui_text::exe(0x7C117C).to_string(),
            k if k < 2 => formats::tables::ui_text::exe(0x7C11A4).to_string(),
            k => format!("{k} available hoods."),
        };
    }
    out
}

/// The lieutenant tab tooltips of the slots (0x58EFD0 for tooltip ids `+0x13C4 + 0x66E` .. + 8 of a filled slot
/// `+0x158 + 0x214·i`): `%s "%s" %s\n%s` (0x79D910) of vt `+0x70(0xF)` first name, `+0x12C` nickname, `+0x74(0xF)`
/// surname and the team name `+0x160` ("Bob's team", `sim::actions::team_name`). The slots are the tabs of
/// [`Organiser::lt_tabs`] (`Org_lt_slots_build` 0x5FF5E0: t1f_a then t1f_b, at most 8).
fn lt_tab_texts(s: &Session) -> Vec<String> {
    let w = &s.world;
    let go = w.obj(player_gang(s));
    ["t1f_a", "t1f_b"]
        .iter()
        .flat_map(|l| go.child_list(l).iter().copied())
        .take(8)
        .map(|id| {
            let (first, nick, last) = crate::names::parts(w, id).unwrap_or_default();
            let team = match &w.obj(id).data {
                ObjData::T1F(p) => p.blob.0.iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).collect(),
                _ => String::new(),
            };
            format!("{first} \"{nick}\" {last}\n{team}")
        })
        .collect()
}

fn player_gang(s: &Session) -> ObjId {
    actions::gang_of_player(&s.world, s.player())
}

/// The player's lieutenant slots (`+0x138`): t1f_a then t1f_b, at most 8 (`Org_lt_slots_build` 0x5FF5E0).
fn lt_slot_count(s: &Session) -> usize {
    let go = s.world.obj(player_gang(s));
    ["t1f_a", "t1f_b"].iter().map(|l| go.child_list(l).len()).sum::<usize>().min(8)
}

/// The Resources entries' tab states `+0x3B3C` for `count` lieutenant slots: 0 (plain) for each, 2 (disabled) for
/// the rest of the eight.
fn res_tab_states(count: usize) -> [u8; 8] {
    std::array::from_fn(|i| if i < count { 0 } else { 2 })
}

/// The 0x8D mark before a nickname (`Org_lt_slots_build` 0x5FF5E0, the staff cards): hood flags `+0x84` bit 6 set
/// and bit 7 clear.
fn nick_mark(w: &World, id: ObjId) -> &'static str {
    let f84 = w.obj(id).data.hood_base().map_or(0, |h| h.flags);
    if f84 & 0x40 != 0 && f84 & 0x80 == 0 { "\u{8D}" } else { "" }
}

/// The Recruit page's candidates (gang `+0x27C`) by category: accountants (0x1A), lawyers (0x1B), the rest.
fn rec_lists(s: &Session) -> [Vec<ObjId>; 3] {
    let w = &s.world;
    let all = w.obj(player_gang(s)).child_list("any");
    let cat_of = |id: ObjId| match w.obj(id).class {
        Class::T1A => 0u8,
        Class::T1B => 1,
        _ => 2,
    };
    [0, 1, 2].map(|c| all.iter().copied().filter(|&id| cat_of(id) == c).collect())
}

/// `Org_recruit_first_cat` 0x418230: the first category with candidates (the hoods without any).
fn rec_first_cat(s: &Session) -> u8 {
    let lists = rec_lists(s);
    (0..3u8).find(|&c| !lists[usize::from(c)].is_empty()).unwrap_or(2)
}

/// The squad panel's rows (0x5FF5E0): the lieutenant's list `+0x1A0` (`hoods_a`), 0x1D members only, at most 9;
/// run 80 j: then his list `+0x1C0` (`type1c`, the hoods out on the streets during the week, class 0x1C), each
/// element followed by its own list `+0x114` (`hoods`). EmuOrg on the week-4 state r34_week4_Week 25.011 (no
/// hoods_a, type1c of 9 / 9 / 6 / 7 + 2 / 2 + 1 / 6): slot counts `+0x20` 9, 9, 6, 9, 3, 6
/// (re/notes/r80j/item5.txt). The original adds a `+0x1C0` element without testing the count (only its `+0x114`
/// loop stops at 9), which would write past the slot's nine entries; the port stops at 9.
pub(crate) fn squad_rows(w: &World, lt: ObjId) -> Vec<ObjId> {
    let o = w.obj(lt);
    let mut v: Vec<ObjId> = o.child_list("hoods_a").iter().copied().filter(|&h| w.obj(h).class == Class::Hood).take(9).collect();
    for &t in o.child_list("type1c") {
        if v.len() >= 9 {
            break;
        }
        v.push(t);
        for &h in w.obj(t).child_list("hoods") {
            if v.len() >= 9 {
                break;
            }
            v.push(h);
        }
    }
    v
}

/// A squad row's text (entry `+0xC`): "`nickname' surname", with the 0x8D mark first ([`nick_mark`]).
fn squad_row_text(w: &World, id: ObjId) -> String {
    match crate::names::parts(w, id) {
        Some((_, nick, last)) => format!("{}`{nick}' {last}", nick_mark(w, id)),
        None => short(w, id),
    }
}

fn short(w: &World, id: ObjId) -> String {
    let o = w.obj(id);
    let what = match o.class {
        Class::T1A => "Acct",
        Class::T1B => "Lawyer",
        Class::T1C => formats::tables::ui_text::exe(0x7A2618),
        Class::Hood => "Hood",
        Class::T1F => "Lt",
        c => return format!("{c:?} #{}", o.game_id.unwrap_or(0)),
    };
    match crate::names::person(w, id) {
        Some(n) => format!("{what} {n}"),
        None => format!("{what} #{}", o.game_id.unwrap_or(0)),
    }
}

type CardSprite = crate::org_rec::Pair<crate::org_rec::SprRec>;

/// Only the generated slip has equal ruled rows. Anchor them to the slip, not the text records.
fn card_text(f: &mut Frame, art: &Art, rec: crate::org_rec::Pair<crate::org_rec::TextRec>, origin: (i32, i32), text: &str,
             slip: Option<(CardSprite, bool)>) {
    if let Some((plate, paid)) = slip {
        let (x, y) = plate.at(f, origin.0, origin.1);
        let (x, y) = f.map(x, y);
        let (inset, width, height) = if f.small { (5, 31, 14) } else { (6, 40, 18) };
        let top = y + 2 + i32::from(paid) * (height + 1);
        f.amount(art.glyphs(), art.ink.get().unwrap_or(art.rgb[1]), text, (x + inset, top, width, height));
    } else {
        let (x, y) = rec.at(f, origin.0, origin.1);
        let row = if f.small { rec.r640 } else { rec.r800 };
        if org_art::game_dir().is_some_and(|g| g.is_independent()) && Frame::text_width(art, text) - 1 > row.w {
            // Long nicknames on the compact cards can reach the wage box.
            // Close the tracking first, then fit unusually long names to the row.
            if Frame::ctext_width_sp(art.glyphs(), 0, text) <= row.w {
                f.text_spaced(art, x, y, text, -1);
            } else {
                let (px, py) = f.map(x, y);
                let inset = if f.small { 3 } else { 4 };
                f.amount(art.glyphs(), art.ink.get().unwrap_or(art.rgb[1]), text, (px, py + inset, row.w, row.h));
            }
        } else {
            f.text(art, x, y, text);
        }
    }
}

/// Align both columns and their tips to the printed ruling (ui_art/fittings.py).
/// The install uses its own per-row records, including its irregular steps.
/// The art pack's ruled paper under the skills and squad panels (tools/ui_art/fittings.py `skill_paper`): the top of
/// line `row`'s rating slots at 800 and at 640.
fn ruled_line(panel: CardSprite, row: usize) -> (i32, i32) {
    let right = panel.r800.sprite == 53;
    let top = panel.r800.y + if right { 12 } else { 18 } + row as i32 * 16;
    let compact = panel.r640.y + if right { 5 } else { 13 } + row as i32 * 13;
    (top, compact)
}

/// Art pack only: text record `rec` moved so its text sits on line `row` of the panel's ruled paper.
fn on_rule(mut rec: crate::org_rec::Pair<crate::org_rec::TextRec>, panel: CardSprite, row: usize) -> crate::org_rec::Pair<crate::org_rec::TextRec> {
    let (top, compact) = ruled_line(panel, row);
    rec.r800.y = top - 1;
    rec.r640.y = compact + 3; // TextRec::at subtracts three in this bank.
    rec
}

#[cfg(test)]
mod ruled_paper_tests {
    use super::*;
    use crate::org_rec::{Pair, SprRec, TextRec};

    #[test]
    fn squad_rows_step_with_the_paper_rules() {
        let panel = Pair { r800: SprRec { x: 20, y: 300, file: 1, sprite: 2 }, r640: SprRec { x: 16, y: 240, file: 1, sprite: 2 } };
        let t = TextRec { x: 100, y: 200, w: 150, h: 20, ink: [(0, 0); 3], help: 0, tip: 7 };
        let rec = Pair { r800: t, r640: TextRec { y: 160, ..t } };
        let first = on_rule(rec, panel, 0);
        for row in 0..11 {
            let r = on_rule(rec, panel, row);
            // the pack's ruling: one line every 16 (800) / 13 (640) pixels, the same lines as the skills panel's
            assert_eq!(r.r800.y - first.r800.y, 16 * row as i32);
            assert_eq!(r.r640.y - first.r640.y, 13 * row as i32);
            assert_eq!((r.r800.y, r.r640.y + 3), (ruled_line(panel, row).0 - 1, ruled_line(panel, row).1 + 6));
            // only the height on the page moves
            assert_eq!((r.r800.x, r.r800.w, r.r800.h, r.r800.tip), (t.x, t.w, t.h, t.tip));
        }
    }
}

fn skill_line(f: &mut Frame, art: &Art, oa: &org_art::OrgArt, origin: (i32, i32), panel: CardSprite,
              label: &(crate::org_rec::Pair<crate::org_rec::TextRec>, String), row: usize, value: Option<u8>,
              stars: (&[CardSprite], &[CardSprite]), tips: bool) {
    let (ox, oy) = origin;
    let (top, compact) = ruled_line(panel, row);
    let rec = if art.print_ui { on_rule(label.0, panel, row) } else { label.0 };
    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
    let (x, y) = rec.at(f, ox, oy);
    f.text(art, x, y, &label.1);
    let Some(value) = value else { return };
    if tips { crate::order_skills::Topic::Rating(row).label(f, rec, ox, oy); }
    let align = |mut slot: CardSprite| {
        if art.print_ui {
            slot.r800.y = top;
            slot.r640.y = compact;
        }
        slot
    };
    let slots = stars.0.iter().copied().map(align).zip(stars.1.iter().copied().map(align));
    rating(f, oa, ox, oy, value, tips.then_some(row), slots);
}

/// The original only draws filled slots. The kit also prints a thin outline under the unfilled part.
fn rating(f: &mut Frame, oa: &org_art::OrgArt, ox: i32, oy: i32, value: u8,
          topic: Option<usize>, slots: impl Iterator<Item = (CardSprite, CardSprite)>) {
    for (i, (full, half)) in slots.enumerate() {
        if let Some(k) = topic {
            let rec = if f.small { full.r640 } else { full.r800 };
            if let Some(sp) = oa.sprite(rec.file, rec.sprite.into()) {
                let (x, y) = full.at(f, ox, oy);
                let (x, y) = f.map(x, y);
                let (x, y) = (x + i32::from(sp.x), y + i32::from(sp.y));
                let virtual_at = |x, y| if f.small { Frame::unmap(x, y) } else { (x, y) };
                let (l, t) = virtual_at(x, y);
                let (r, b) = virtual_at(x + i32::from(sp.w), y + i32::from(sp.h));
                crate::order_skills::Topic::Rating(k).zone(f, (l, t, r - l, b - t));
            }
        }
        let units = usize::from(value).saturating_sub(2 * i);
        if units < 2 {
            if let Some(outline) = &oa.star_outline {
                let (x, y) = full.at(f, ox, oy);
                f.sprite(&oa.rgb, outline, x, y);
            }
        }
        if units > 0 {
            crate::org_rec::draw_spr(f, oa, if units == 1 { half } else { full }, 0, ox, oy);
        }
    }
}

fn pay_text(w: &World, id: ObjId) -> String {
    match sim::hoods::wage_state(w, id) {
        Some(ws) => format!("${}/{} L{}", ws.paid, ws.demanded, ws.loyalty),
        None => String::new(),
    }
}

/// Run 80 b: reads the organiser's record tables from `selected executable` (org_rec.rs and the page modules' tables) once,
/// on a thread of its own at start-up (main.rs), so that the first visit of a page does not wait for them (10-30 ms
/// a page before). The same tables as read on first use; a page that needs one before this thread has read it waits
/// for it (`OnceLock`).
pub fn warm_up() {
    crate::org_rec::warm_up();
    let _ = (accountant::page_recs(), bizcard::recs(), clipboard::recs(), clipboard::acc_recs(), clipboard::btn_81a());
    let _ = (jobcard::recs(), jobcard::other_recs(), lawyer::page_recs(), ltmap::recs(), reports::recs(), resdrag::pics());
    let _ = (teamname::res_rec(), teamname::team_rec());
    soundopts::warm();
    pages::warm_slot_recs();
}

impl Organiser {
    pub fn new() -> Organiser {
        Organiser {
            page: Page::Lieutenants,
            watch: false,
            group: Group::Pool,
            sel: None,
            lt: None,
            lt_ix: 0,
            lt_seen: None,
            skills: false,
            skills_btn: 0,
            lt_slots: [LtSlot::OPEN; 8],
            squad_hover: None,
            streets_hover: false,
            pool_lock: false,
            pool_on: false,
            pending: None,
            swap: false,
            swap_to: None,
            armed: None,
            scroll: 0,
            msg: String::new(),
            holder: None,
            market: false,
            fan: crate::edition::running_fan(),
            buy: None,
            sell: false,
            accept_off: false,
            res_drag: None,
            res_press: None,
            lt_drag: None,
            lt_drag_src: Vec::new(),
            lt_tab_boxes: Vec::new(),
            mode_boxes: Vec::new(),
            key_tabs: Vec::new(),
            res_mouse: (0, 0),
            res_view: (false, false),
            card_class: 0,
            rec_cat: 2,
            rec_scroll: 0,
            rec_sort_enabled: crate::fixes::global().has("GU43"),
            rec_sort: None,
            rec_previews: portrait::Cache::default(),
            gang_tab: None,
            show_personalities: !crate::fixes::original_mode() && crate::fixes::global().has("GU56"),
            enhanced_diplomacy: !crate::fixes::original_mode() && crate::fixes::global().has("GU57"),
            gangs_map: false,
            gangs_plan: false,
            prev_left: Page::Lieutenants,
            gang_skill: 0,
            hl_skill: 0,
            hl_scroll: 0,
            pay_squad: false,
            swap_fix: crate::fixes::global().has("GU3"),
            book: crate::black_book::enabled(),
            screen_size: crate::screen_size::enabled(),
            book_at: None,
            slot_fix: crate::fixes::global().has("GU28"),
            promotion_limit_fix: crate::fixes::global().has("GU38"),
            hood_overlay_fix: crate::fixes::global().has("GU4"),
            pay_edit: None,
            hold: None,
            team: None,
            team_drawn: None,
            team_card: None,
            rec_pay: false,
            rec_team_held: false,
            res_mode: 0,
            res_mode_set: false,
            res_tabs: [0; 8],
            res_back: None,
            gang_scroll: 0,
            gang_order: std::cell::RefCell::new(None),
            informer: None,
            ticks: [false; sim::informer::SLOTS],
            ox: 0,
            oy: 0,
            small: false,
            l: 16,
            t: 44,
            cw: 200,
            r: 440,
            bottom: 560,
            right_edge: 780,
            faces: portrait::Cache::default(),
            cards: card_photos::Cards::default(),
            news: None,
            graph: Default::default(),
            map: Default::default(),
            opts: Default::default(),
            ord: Default::default(),
            prot_level: 2,
            biz_front: (0, 0),
            card_price: 0,
            card_grid: None,
            biz_front_bit: 0xFF,
            card_recruit: 0,
            rep: Default::default(),
            lt_saved: None,
            acc_saved: None,
            law_saved: None,
            pages_call: false,
            prison: Default::default(),
            clip: Default::default(),
            acc: Default::default(),
            law: Default::default(),
            ltmap: Default::default(),
            wins: Default::default(),
            card_index: 0,
            targets: None,
            kill_roles: crate::fixes::global().has("GU30"),
            skill_tips: crate::fixes::global().has("GU31"),
            level_bound: crate::fixes::global().has("GU34"),
            voice: None,
            sample: None,
            buttons: Vec::new(),
            pic_px: Vec::new(),
            boxes: Vec::new(),
            box_seq: 0,
            box_drag: None,
            box_screen: (800, 600),
            box_borders: crate::windrag::Borders::DEFAULT,
            flow: confirm::Flow::default(),
            graph_mem: vec![0; confirm::GRAPH_MEM],
            graph_ready: false,
            world_replaced: false,
            list_acts: Vec::new(),
            card_tgt: Vec::new(),
            rec_tab_off: false,
            rec_fill: None,
        }
    }

    /// An organiser that only looks, on the session's local gang (rival_view.rs): the Lieutenants page with the
    /// Orders panel on, at the first lieutenant who has orders.
    pub fn watching(s: &Session) -> Organiser {
        let mut o = Organiser { watch: true, ..Organiser::new() };
        o.rep.panel = reports::Panel::Orders;
        let lts = reports::lt_slots(&s.world, player_gang(s));
        if let Some(&lt) = lts.iter().find(|&&l| !sim::order_issue::plan_lines(&s.world, l).is_empty()) {
            o.view_open(s, lt, 0);
        }
        o
    }

    /// The order on the card shown: the lieutenant and the order's place in his list (rival_view.rs).
    pub fn viewed_order(&self, s: &Session) -> Option<(ObjId, usize)> {
        if !self.left_page3() {
            return None;
        }
        match self.rep.panel {
            reports::Panel::Orders => Some((self.card_lt(s)?, self.ord.view.filter(|_| self.ord.open)?)),
            // The first report tab lists the current week's orders.
            reports::Panel::Reports if self.rep.tab == Some(0) => {
                let g = player_gang(s);
                let card = reports::this_week(&s.world, g).into_iter().nth(self.rep.cur)?;
                Some((*reports::lt_slots(&s.world, g).get(usize::from(card.slot))?, card.idx))
            }
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn monkey_quit_dialog(&mut self, s: &mut Session) -> Click {
        self.page = Page::Options;
        self.opts.panel = pages::OptPanel::Quit;
        self.page_click(s, PgBtn::QuitGame)
    }

    #[cfg(test)]
    pub(crate) fn monkey_confirm_quit(&mut self, s: &mut Session) -> bool {
        self.top_answer(s, 2);
        let _ = self.update(s);
        let _ = self.update(s);
        matches!(self.update(s), Click::Autosave)
    }

    #[cfg(test)]
    pub(crate) fn monkey_restart_scenario(&mut self, s: &mut Session) -> bool {
        self.page = Page::Options;
        self.opts.panel = pages::OptPanel::Quit;
        self.page_click(s, PgBtn::Restart);
        self.top_answer(s, 2);
        let _ = self.update(s);
        let _ = self.update(s);
        self.take_world_replaced()
    }

    pub fn click(&mut self, s: &mut Session, x: i32, y: i32) -> Click {
        // a press starts a knob drag only on a knob (soundopts.rs), a repeat only on Increase / Decrease Pay or a job
        // card level arrow
        self.opts.snd.drag = None;
        self.hold = None;
        // the press point of the "moved while held" flag (resdrag.rs)
        self.res_press = Some((x, y));
        self.res_mouse = (x, y);
        self.res_drag = None;
        self.lt_drag = None;
        // the lieutenant card's team name box, a window over the organiser (teamname.rs, 0x5FAAF0 zone 9): the press
        // gives it the focus (the other boxes lose theirs, 0x62EDC0) and puts the caret
        self.team_sync(s);
        let (vx, vy) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        if !self.watch && !self.modal_blocks(x, y) && self.team.as_ref().is_some_and(|e| e.hit(vx, vy)) {
            self.clip.focus = false;
            if let Some(e) = &mut self.opts.edit {
                e.focus = false;
            }
            if let Some(e) = &mut self.team {
                e.press(vx, crate::street_balloons::now_ms());
            }
            return Click::None;
        }
        // a modal message box takes the mouse alone (confirm.rs `mouse_hit`)
        let Some(b) = self.mouse_hit(x, y) else { return Click::None };
        // an empty slot's tab: the click sound only (0x5E5E70, played for every press by the window loop)
        if matches!(b, Btn::LtTabEmpty(_)) {
            return Click::None;
        }
        // the message box over the organiser takes the presses on it (its own window, `MessageBox_update` 0x4A6060)
        if matches!(b, Btn::BoxBtn(..) | Btn::BoxClose(_) | Btn::BoxFrame(_)) {
            return self.box_press(s, b, x, y);
        }
        // The Audit card's Yes / No box is a window over the organiser: only its buttons take the click.
        if self.box_up() && !matches!(b, Btn::Acc(accountant::AccBtn::BoxYes | accountant::AccBtn::BoxNo)) {
            return Click::None;
        }
        // Run 74 e (owner play-test 2 B2): a press on a City Plan window with Lieutenant's Area on and a lieutenant
        // selected starts the drag rectangle (0x4EC770: `+0x194` → `CityPlan_area_drag` 0x4ED310); the release
        // paints it (0x4ED4F0 flag 8, `plan_area_release`). A job card's select press still runs (modes 1 / 5 on the
        // press, 3 / 4 / 7 on the same release); without one the press does nothing else (no centring).
        self.ltmap.plan_area = None;
        self.ltmap.plan_end = None;
        let map_click = matches!(b, Btn::Acc(accountant::AccBtn::MapClick) | Btn::Pg(PgBtn::MapClick));
        // run 76 a: the press's first frame makes the block label (0x4EC770 → 0x4EC3D0) before a drag or a pick
        // takes the mouse; not with the Rooftop View pick on (its press opens the Rooftop window)
        if map_click && self.ltmap.pick.is_none() {
            self.plan_label_at(x, y, matches!(b, Btn::Pg(PgBtn::MapClick)));
        }
        if map_click && self.plan_area_on(&s.world) && !self.law_police_map() && self.ltmap.pick.is_none() {
            let (ax, ay) = if self.small { Frame::unmap(x, y) } else { (x, y) };
            self.ltmap.plan_area = Some((matches!(b, Btn::Pg(PgBtn::MapClick)), ax, ay));
            self.ltmap.plan_end = Some((x, y));
            let mode = self.card_mode();
            if !(mode.drags() || mode.picks()) {
                return Click::None;
            }
        }
        // Buttons that act on the release ([`Self::release`]) are only pressed here (state 1, `+0x3B70`); a
        // Promote waiting for its confirmation stays waiting.
        if self.on_release(b) {
            self.armed = Some(b);
            // 0x5E7E50 case 0x9F sets `+0x1486` = 1 but points `+0x3B70` at `+0x1483`: the release clears the wrong
            // byte (GU16; `--fix-bug GU16`: drawn like the other hire buttons)
            if self.page == Page::Recruit && matches!(b, Btn::Act(Act::Hire(Hire::Team(_)))) && !crate::fixes::global().has("GU16") {
                self.rec_team_held = true;
            }
            // the Employ Police / job card drag's anchor (law_card.rs, cardsel.rs), in the coordinates
            // [`Self::fire`] passes on
            if map_click {
                self.ltmap.plan_end = Some((x, y));
                self.law.drag = Some((vx, vy));
            }
            return Click::None;
        }
        self.armed = None;
        let pending = self.pending.take();
        self.fire(s, b, pending, x, y)
    }

    /// Buttons whose action comes with the mouse release, not the press (the pointer `+0x3B70` to their state byte
    /// is set by the click handler, the update runs them once `DAT_007B3B70` = 0 with the mouse still over them):
    /// hood-list page Promote Hood / Send to Other Team (0x5E7530 cases 0x9D / 0x9F -> 0x5E7990); Recruit page
    /// the hire buttons (0x9B, 0x9D, 0x9F, 0xE9) and the scroll arrows (0xE7 / 0xE8) (0x5E7E50 -> 0x5E8140).
    fn on_release(&self, b: Btn) -> bool {
        match b {
            // The hood-list scroll arrows 0xE7 / 0xE8 too, on page 5 (0x5E7530 states `+0x1492` / `+0x1493`,
            // 0x5E7990: close the pay editor 0x4170D0 / 0x416BF0, `+0x3B5C` -= / += 4 (not below 0), `+0x263C` = 0,
            // refill 0x601390) and on the Gangs right page (0x5ED080 own pointer `+0x42DC`, states `+0x44F0` /
            // `+0x44F1`; 0x5ED230: 0x417100, `+0x44F4` -= / += 4, refill 0x750EF0).
            Btn::PromoteHood | Btn::Send(_) | Btn::GangScroll(_) | Btn::MoveHood(_) => true,
            // the officer card's fire button (zone 0x6D: pressed by 0x5E84B0, acts in 0x5E8BA0)
            Btn::Acc(accountant::AccBtn::Fire | accountant::AccBtn::BoxYes | accountant::AccBtn::BoxNo) => true,
            Btn::Act(Act::Hire(_) | Act::HireAll) | Btn::RecScroll(_) => self.page == Page::Recruit,
            // the Resources right page (0x5EAB70 acts once the mouse is up, `+0x3B2C`): Give (zones 0xF6..0x100),
            // the pool / market switches (0x10B / 0x10C), Accept / Reject Price (0x109 / 0x10A); a market item
            // (0x101..0x106) acts on the press
            Btn::Res(Res::WeaponIn(_) | Res::VehicleIn(_) | Res::Accept | Res::Reject) | Btn::Market(_) => {
                self.page == Page::Resources && crate::org_rec::res_right().is_some()
            }
            // run 35 N2: the holder's arrows in the pool (0x5E98F0 presses, 0x5E9FD0 returns the item once the mouse
            // is up over them); in the market they act on the press (the item for sale)
            Btn::Res(Res::WeaponOut(_) | Res::VehicleOut(_)) => {
                self.page == Page::Resources && !self.market && crate::org_rec::res_left().is_some()
            }
            // the lawyer's crime card Previous / Next (zones 0xDF / 0xE0: pressed by 0x5E8D70, act in 0x5E9640)
            Btn::Law(lawyer::LawBtn::Prev | lawyer::LawBtn::Next) => true,
            // the legal card's trial sub-panel Previous / Next (zones 0xE2 / 0xE3: pressed by 0x5E8D70, act in
            // 0x5E9640)
            Btn::Law(lawyer::LawBtn::WhoPrev | lawyer::LawBtn::WhoNext) => true,
            // the map with the Employ Police card in placement: City Plan select mode 3 paints on the release
            // (`CityPlan_area_drag` 0x4ED310 / `CityPlan_paint_area` 0x4ED4F0)
            // (run 77 g: not with the Rooftop View pick on, 0x4EB9C0 opens the Rooftop View on the press and 0x4EC770
            // then starts no drag)
            Btn::Acc(accountant::AccBtn::MapClick) => self.ltmap.pick.is_none() && ((self.page == Page::Lawyer && self.law_placing_police()) || self.card_mode().drags()),
            // the job card's select modes 3 / 4 / 7 on the City Plan: the drag rectangle (0x4ED310) paints on the
            // release (0x4ED4F0, cardsel.rs)
            Btn::Pg(PgBtn::MapClick) => self.ltmap.pick.is_none() && (self.law_police_map() || self.card_mode().drags()),
            // the Rooftop map pages' Centre on Headquarters (zone 0x30D: pressed by 0x5E5C40 / 0x5E5920, acts in
            // the update 0x5E5050 when the button comes up over it)
            Btn::LtMap(ltmap::MapBtn::Tool(2)) => true,
            // the card's Demote Lieutenant (zone 0x68: pressed by 0x5E5E70, acts in 0x5E6C20)
            Btn::LtDemote => true,
            _ => false,
        }
    }

    /// What a button does (on the press, or on the release for [`Self::on_release`] buttons).
    /// (x, y) as given to [`Self::click`] (frame coordinates). Around it `Organiser_set_pages` 0x414BA0's left page
    /// 3 bookkeeping: the report state saved when the Lieutenants page goes, put back when it comes, and the set_pages
    /// tail that views the lieutenant's plans (jobcard.rs).
    fn fire(&mut self, s: &mut Session, b: Btn, pending: Option<Act>, x: i32, y: i32) -> Click {
        if self.watch && !b.only_looks() {
            return Click::None;
        }
        let was = self.left_page3();
        let old = self.page;
        let before = self.rep.clone();
        let rep = if was { Some(before.clone()) } else { None };
        let r = self.fire_btn(s, b, pending, x, y);
        // run 78 h: `Organiser_set_pages` 0x414BA0 leaving right page 6 drops the selected candidate and his Pay
        // Demand panel (`+0x3648`, `+0x3700`, `+0x1485`) and the report tab; entering it resets the page's button
        // states and refills the cards (0x601760: the tab's category, the scroll kept)
        if (old == Page::Recruit) != (self.page == Page::Recruit) {
            // (the port's selection of the Lieutenants page, a person of the gang, is no candidate either)
            if self.page == Page::Recruit || self.sel.is_some_and(|c| self.is_candidate(s, c)) {
                self.sel = None;
            }
            self.rec_pay = false;
            self.rec_tab_off = false;
            self.rec_fill = None;
        }
        // 0x414BA0 cases 7 / 8 of the old left page (run 77 b): 0x5207F0 / 0x6C7A90 close the open tab's effects
        // (the lawyer's also resets the tab `+0x14CC`), the state is saved (`+0x45A8..` / `+0x45C8..`), then the
        // tab, gang and order category are reset unless the new left page is a map spread (2 / 4). The new page's
        // entry (fire_btn) already ran: the Accountant / Lawyer entry resets them itself, and the tab effects matter
        // only when the page comes back from the spread without its nav entry (`acc_back` / `law_back`).
        if old != self.page && matches!(old, Page::Accountant | Page::Lawyer) {
            if self.page == Page::Maps {
                if old == Page::Accountant {
                    self.acc_close_tab();
                } else {
                    self.law_close_tab();
                }
            }
            let tab = if old == Page::Lawyer { None } else { before.tab };
            let saved = Some(reports::RepUi { tab, ..before.clone() });
            if old == Page::Accountant {
                self.acc_saved = saved;
            } else {
                self.law_saved = saved;
            }
            if !matches!(self.page, Page::Maps | Page::Accountant | Page::Lawyer) {
                self.rep.tab = None;
                self.rep.gang = 0;
                self.rep.cat = None;
            }
        }
        // `+0x11C` (the City Maps nav tab of the other pages runs (3, 2) first)
        if self.page == Page::Maps && old != Page::Maps {
            self.prev_left = match old {
                Page::Accountant | Page::Lawyer | Page::Gangs => old,
                _ => Page::Lieutenants,
            };
        }
        match (rep, self.left_page3()) {
            (Some(rep), false) => self.lt_saved = Some(rep),
            (None, true) => {
                self.lt_entry_panels(s);
                self.lt_pages_enter();
            }
            _ => {}
        }
        self.lt_pages_tail(s);
        if self.page == Page::Recruit && (old != Page::Recruit || matches!(b, Btn::RecCat(_) | Btn::RecScroll(_))) {
            self.recruit_cards(s);
        }
        r
    }

    /// Left page 3 (`+0x114`): the Lieutenants page with its right pages (map, hood list 5, Recruit 6).
    fn left_page3(&self) -> bool {
        matches!(self.page, Page::Lieutenants | Page::Recruit)
    }

    fn fire_btn(&mut self, s: &mut Session, b: Btn, _pending: Option<Act>, x: i32, y: i32) -> Click {
        // 640 mode: the click in virtual coordinates (the buttons are kept in them).
        let (x, y) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        if self.closes_pay_now(s, b) {
            self.pay_close(s);
            self.law.pay = false;
            self.acc.pay = false;
        }
        // The Recruit page's Pay Demand panel (0x5E7E50 / 0x5E8140) closes (0x416C50 / 0x4171A0) on Pay Demand
        // again, a candidate card (0xA6..0xA9), another category tab (0x2E7..0x2E9; the current tab is not a
        // button here), the hire buttons and the scroll arrows; clicks on the panel and Increase / Decrease (no
        // case on this page) keep it.
        // Run 78 h: only those (and 0x416EB0 on right page 6, `rec_release_tab`): the left page's other controls
        // (a lieutenant tab, the cards' buttons, the clipboard, the mode group) leave it open; before, every click
        // closed it.
        let candidate = matches!(b, Btn::Person(id) if self.is_candidate(s, id));
        if candidate || matches!(b, Btn::RecSort(_) | Btn::RecCat(_) | Btn::RecScroll(_) | Btn::Act(Act::Hire(_) | Act::HireAll) | Btn::Page(_) | Btn::Nav(_)) {
            self.rec_pay = false;
        }
        // Leaving the Gangs page closes its clipboard (0x50ED00(0)). The other tabs leave an open clipboard open, with
        // the keys in its search box, unless a job card closes with it (0x5B1B60(0), below); the shown page's own tab
        // does nothing to it (measured in the original from every page to every page).
        let to = match b {
            Btn::Page(p) => Some(p),
            Btn::Nav(k) => NAV[usize::from(k)],
            _ => None,
        };
        if self.page == Page::Gangs && to.is_some_and(|p| p != Page::Gangs) {
            self.clip.open = false;
        }
        match b {
            Btn::Page(p) => {
                let old = self.page;
                self.page = p;
                self.scroll = 0;
                self.sel = None;
                self.msg.clear();
                if p == Page::Accountant && old != p {
                    self.acc_enter(s);
                }
                if p == Page::Lawyer && old != p {
                    self.law_enter(s);
                }
                if p == Page::Gangs {
                    self.gangs_map = false;
                    self.gangs_plan = false;
                }
            }
            // zone 400: `+0x4298` = 4; the update asks the working-week box (0x5EE370) and its Yes leaves
            Btn::HitStreets => self.hit_streets(),
            Btn::Help => return Click::Help,
            // taken by `click` (confirm.rs)
            Btn::BoxBtn(..) | Btn::BoxClose(_) | Btn::BoxFrame(_) => {}
            // taken by `click` (nothing happens)
            Btn::LtTabEmpty(_) => {}
            Btn::Person(id) => {
                // a lieutenant's tab: `Org_lt_select_tab` 0x5EE200 commits the team name box first (teamname.rs)
                if s.world.obj(id).class == Class::T1F {
                    self.team_commit(s);
                }
                let was = self.card_lt(s);
                // a Recruit candidate's card (zones 0xA6..0xA9, 0x5E7E50: 0x4171A0, `+0x36FC`, 0x4181E0) selects him
                // and nothing else (a 0x1F candidate is no lieutenant of the gang; the hood card stays)
                if self.page == Page::Recruit && self.is_candidate(s, id) {
                    self.sel = Some(id);
                    return Click::None;
                }
                let o = s.world.obj(id);
                // run 80 j: a squad row is any entry of the slot (0x5FF5E0: also the street list `+0x1C0`, class 0x1C)
                let row = self.card_lt(s).is_some_and(|l| squad_rows(&s.world, l).contains(&id));
                // on the Recruit page the selection stays the candidate's (`+0x3700`); a squad row clears it below
                if !(self.page == Page::Recruit && row) {
                    self.sel = Some(id);
                }
                if o.class == Class::T1F {
                    // run 78 j: `Org_lt_select_tab` 0x5EE200 (report tab 5 is never on here): 0x416C90(1) closes the
                    // old slot's panels and hood card, then the new slot shows its squad panel (0x417780(1)) or, in the
                    // skills mode `+0x45F9`, its skills panel (0x417390(1))
                    let tab = self.page == Page::Lieutenants;
                    if tab {
                        let old = self.slot_ix(s);
                        self.close_panels(s, old);
                    }
                    self.group = Group::Squad(id);
                    // run 79 k (owner play-test, the Pool shut by a tab): 0x5EE200 and its callees never change the
                    // right page, so the hood list (right page 5, Pool pressed `+0x3ADC` = 1) stays open across a
                    // lieutenant tab (EmuOrg on Week 25.011: right 5 / `+0x3ADC` 1 after tabs 2 and 3); before, the
                    // port closed it here
                    if !tab {
                        self.pool_on = false;
                    }
                    self.lt = Some(id);
                    self.scroll = 0;
                    if tab {
                        if self.skills {
                            self.show_skills(s);
                        } else {
                            self.show_squad(s);
                        }
                    }
                    if Some(id) != was && self.page == Page::Lieutenants {
                        self.lt_card_switch(s, id);
                    }
                } else if row {
                    // the slot's shown record `+0x28` = the row, card or not (GU24)
                    let ix = self.slot_ix(s);
                    if let Some(k) = self.card_lt(s).and_then(|l| squad_rows(&s.world, l).iter().position(|&h| h == id)) {
                        self.lt_slots[ix].shown = k;
                    }
                    // a squad row (0x5E5E70 zones 0x79..0x81): with the job card shown (`+0x2DCC`) a new-order card
                    // becomes his (0x5B6900(1): its person `+0x2E2C`, one man again) and a viewed card stays; only
                    // without the card does his card replace the skills / squad panel (0x417AF0(1))
                    if self.ord.open {
                        if self.ord.view.is_none() {
                            self.ord.person = Some(id);
                            self.ord.men = 1;
                        }
                    } else {
                        // 0x417AF0(1); run 78 h, the Recruit page: its 0x416EB0 on right page 6 drops the selected
                        // candidate (`+0x3648` / `+0x3700`) and his Pay Demand panel and releases report tab 5
                        // (`+0x14CC` = -1); the right page stays
                        self.show_member(s);
                    }
                }

            }
            Btn::Group(g) => {
                self.group = g;
                self.pool_on = g == Group::Pool;
                self.scroll = 0;
                self.hl_scroll = 0;
            }
            // the panel button (0x5E5E70 case 0x6B): the shown record's card flag -> 0x417780(1), else the squad
            // panel -> 0x417390(1); on the skills panel alone it does nothing. Run 78 h: 0x417780(1) runs 0x416EB0 (the
            // Recruit page: no candidate, tab 5 released); 0x417390(1) skips it on right page 6
            Btn::Skills(_) => {
                let sl = self.lt_slots[self.slot_ix(s)];
                if sl.card[sl.shown] {
                    self.show_squad(s);
                } else if sl.squad {
                    self.show_skills(s);
                }
            }
            // the card's button (case 0x67): by its state `+0x1453`
            Btn::SkillsMode => {
                if self.skills_btn == 1 {
                    self.skills = false;
                    self.show_squad(s);
                } else {
                    self.skills = true;
                    self.show_skills(s);
                }
            }
            Btn::Scroll(d) => self.scroll = (self.scroll + d).max(0),
            // the cards' / hood list's Sack and Kill: "Do you really want to sack / kill ...?" (Yes / No, confirm.rs);
            // the hood list's box has the `+0x13CC +0x8B2` width, the cards' their own records'
            Btn::Act(a @ (Act::Sack | Act::Kill)) => {
                let list = self.list_acts.iter().any(|&(bx, by, bw, bh)| x >= bx && y >= by && x < bx + bw && y < by + bh);
                // run 78 h: the lieutenant card's / hood card's buttons name their person (0x5E5E70 cases 0x65 / 0x66
                // / 0x6D / 0x6E: `+0x158` / record `+0x18`)
                let tgt = self.card_target(x, y);
                // the box at the record of the card (0x5E5E70 / 0x5E84B0 / 0x5E8D70) or of the hood list (0x5E7530)
                let at = if list {
                    confirm::P_QUIT
                } else if matches!(self.page, Page::Accountant | Page::Lawyer) {
                    confirm::P_STAFF
                } else if tgt.or(self.sel).is_some_and(|id| s.world.obj(id).class == Class::T1F) {
                    confirm::P_LT
                } else {
                    confirm::P_SQUAD
                };
                self.ask_sack_kill(s, a, tgt.or(self.sel), if list { confirm::W_QUIT } else { confirm::W_CARD }, at);
            }
            Btn::Act(Act::Promote) => {
                if let Some(id) = self.card_target(x, y).or(self.sel) {
                    self.promote_hood_ask(s, id);
                }
            }
            Btn::Act(a) => match self.card_target(x, y) {
                Some(t) => self.act_on(s, a, t),
                None => self.act(s, a),
            },
            Btn::Nav(k) => match NAV[k as usize] {
                Some(p) => {
                    // 0x5E5E70 zones 0x2BD..0x2C3 (another page's tab): 0x5B1B60(0) closes the order placement
                    // (the job card, the clipboard) before `Organiser_set_pages`
                    if self.left_page3() && !matches!(p, Page::Lieutenants | Page::Recruit) {
                        self.placement_close(s);
                    }
                    // the accountant's / lawyer's tabs (0x5E84B0 / 0x5E8D70) too: their job card closes, so the
                    // City Maps spread (2, 2) and the way back (`acc_back` / `law_back`) start without it
                    if self.page != p {
                        if self.page == Page::Accountant && self.acc.card.take().is_some() {
                            self.clip.open = false;
                        }
                        if self.page == Page::Lawyer {
                            self.law_card_close();
                        }
                    }
                    // run 77 f: every nav tab of the map spreads (0x5E52D0 / 0x5E5920 cases 700, 0x2BD..0x2C3)
                    // runs 0x5B1B60(0) first: the job card brought to the spread by a map window's enlarge button
                    // closes (the lawyer's, the accountant's, a lieutenant's)
                    if self.page == Page::Maps {
                        self.placement_close(s);
                    }
                    if p == Page::News {
                        self.news = None;
                    }
                    // the map pages' set_pages: Lieutenants (3, 2) (from the Rooftop spread (3, 4)), City Maps
                    // (3, 2) then (2, 2)
                    if p == Page::Lieutenants {
                        self.lt_enter(self.page);
                    }
                    if p == Page::Maps && self.page != p {
                        self.maps_enter();
                    }
                    if p == Page::Accountant && self.page != p {
                        self.page = p;
                        self.acc_enter(s);
                    }
                    if p == Page::Lawyer && self.page != p {
                        self.page = p;
                        self.law_enter(s);
                    }
                    // set_pages(0xE, 0xE): right page 0xE, `+0x4500` = 0
                    if p == Page::Gangs && self.page != p {
                        self.gangs_map = false;
                        self.gangs_plan = false;
                    }
                    self.page = p;
                    self.scroll = 0;
                    self.sel = None;
                    self.msg.clear();
                }
                None => self.msg = format!("{}: not in this version yet.", NAV_NAMES[k as usize]),
            },
            Btn::Holder(h) => {
                self.holder = Some(h);
                self.msg.clear();
                // 0x5E98F0 zones 0x2C5..: a sell panel closes (`+0x3B30` = 0 -> 0x531830, `+0x3B28` = 0)
                if self.sell {
                    self.buy = None;
                    self.sell = false;
                }
            }
            // The black-market / weapon-pool jump buttons (zones 0x10B / 0x10C: 0x531170 / 0x531030, the vehicle
            // twins 0x5315B0 / 0x5312D0) close the price panel (`+0x3B28` = 0)
            Btn::Market(m) => {
                self.market = m;
                self.buy = None;
                self.sell = false;
                // 0x531170 (weapons) always, 0x5315B0 (vehicles) with a lieutenant holder: the tab states again
                let w = &s.world;
                if self.res_mode == 2 || self.holder.is_some_and(|h| !w.is_removed(h) && w.obj(h).class == Class::T1F) {
                    self.res_tabs_set(s);
                }
            }
            Btn::Res(r) => self.res_act(s, r),
            Btn::CancelBribe(i) => {
                if let Some(law) = self.lawyer_of(s) {
                    if let Some(person) = sim::resources::bribes(&s.world, law).get(i).and_then(|b| b.target) {
                        net(Org::CancelBribe { lawyer: law.0, person: person.0 });
                    }
                    if sim::resources::cancel_bribe(&mut s.world, law, i) {
                        self.msg = "Bribe cancelled.".into();
                    }
                }
            }
            Btn::Ord(orders::OrdBtn::Pick) => {
                // Set up business: its business type panel again (0x5BAE40, bizcard.rs)
                if self.biz_reopen(s) {
                    return Click::None;
                }
                // The book card with a map selection picks on the map windows (cardsel.rs); its target row opens
                // the class's clipboard picker again (People for a person card, else Buildings).
                if self.card_sel_active() {
                    self.clip_open_card(s);
                    return Click::None;
                }
                // Person / building orders pick on the clipboard lists, area orders on the City Plan.
                if self.clip_open_picker(s) {
                    return Click::None;
                }
                if let Some((_, p)) = self.pick_request() {
                    return Click::PickTarget(p);
                }
            }
            Btn::Ord(b) => self.ord_click(s, b),
            Btn::Rep(b) => self.rep_click(s, b),
            Btn::Clip(b) => self.clip_click(s, b),
            Btn::Biz(b) => {
                // the level arrows step at the press (0x5B1600 on the gate's first open frame), then repeat when held
                if let bizcard::BizBtn::Level(d) = b {
                    self.hold = Some((HoldStep::Level(d), crate::street_balloons::now_ms() + HOLD_REPEAT_MS));
                }
                self.biz_click(s, b);
            }
            Btn::Pg(PgBtn::MapClick) => self.map_click(s, x, y),
            Btn::Pg(b) => return self.page_click(s, b),
            Btn::Acc(b) => return self.acc_btn(s, b, x, y),
            Btn::LtMap(b) => return self.ltmap_click(s, b, x, y),
            Btn::LtDemote => {
                self.pay_close(s);
                if let Some(l) = self.card_lt(s) {
                    self.act_on(s, Act::Demote, l);
                }
            }
            Btn::Law(b) => self.law_click(s, b),
            Btn::TeamLt(l) => self.lt_select_tab(s, l),
            // 0x5E5E70 case 0x69: toggles `+0x1455` (turning it off with the target page shown goes back to the
            // card's pages).
            Btn::Swap => {
                self.swap = !self.swap;
                self.swap_to = None;
            }
            Btn::SwapTo(l) => self.swap_to = Some(l),
            Btn::MoveHood(l) => self.act(s, Act::Give(l)),
            Btn::RecSort(skill) => {
                self.rec_sort = (self.rec_sort != Some(skill)).then_some(skill);
                self.rec_scroll = 0;
                self.sel = None;
            }
            Btn::RecCat(c) => {
                self.rec_cat = c;
                self.rec_scroll = 0;
                self.sel = None;
                self.rec_fill = None;
            }
            // 0x5E8140 cases 0xE7 / 0xE8: the refill 0x601760 takes the tab's category (GU27's stale cards go)
            // run 78 h: Up `+0x3B58` - 4 (not below 0); Down + 4, but the count - 4 when fewer than 8 are left from the
            // old position (so the last page is full: 6 candidates show 2..5); before, by 4 to a multiple of 4
            Btn::RecScroll(d) => {
                let n = rec_lists(s)[usize::from(self.rec_cat.min(2))].len() as i32;
                let old = self.rec_scroll as i32;
                let v = if d < 0 { old - 4 } else if n < old + 8 { n - 4 } else { old + 4 };
                self.rec_scroll = v.max(0) as usize;
                self.rec_fill = None;
            }
            // 0x5ECBA0 (zones 0x2C5..0x2C9): another gang tab, or the same one while an informer is shown (`+0x455C`
            // != -1), sets the tab, scroll `+0x44F4` = 0 and refills (0x750EF0); the shown tab otherwise does nothing.
            Btn::GangsMap => {
                // 0x5ECBA0 zone 0x2C4. Off: the selected card `+0x44FC` (0..3, set by the card clicks 0xA6..0xA9)
                // falls back to card 0 when its block `+0x4438 + 0x34·i` is empty, then 0x4181A0 highlights it (card
                // byte `+0x4440`). The port selects by person: a selection not on the shown cards becomes card 0's
                // hood (run 49 f7; a card index un-highlighted by a scroll / tab change, 0x417100, is not modelled).
                self.gangs_map ^= true;
                self.gangs_plan = false;
                if !self.gangs_map {
                    let shown = self.gangs_shown(s);
                    if !self.sel.is_some_and(|id| shown.contains(&id)) {
                        if let Some(&first) = shown.first() {
                            self.sel = Some(first);
                        }
                    }
                }
            }
            Btn::GangTab(t) => {
                if self.gang_tab != Some(t) || self.informer.is_some() {
                    self.gang_tab = Some(t);
                    self.gang_scroll = 0;
                    self.informer = None;
                    self.gang_cards(s);
                    self.gang_clipboard(s);
                }
            }
            Btn::Informer(i) => self.open_informer(i),
            Btn::Tick(k) => self.ticks[usize::from(k)] ^= true,
            Btn::SnitchReject => self.informer = None,
            Btn::SnitchAccept => {
                let me = s.player();
                if let Some(sn) = self.snitch(&s.world, me) {
                    if let Some(index) = self.informer {
                        net(Org::Informer { index, ticks: self.ticks });
                    }
                    sim::informer::buy(&mut s.world, &sn.listed, sn.knows, self.ticks, me, sn.price);
                    self.refresh_informer_targets(s);
                    self.msg = format!("Paid ${} to {} {}.", sn.price, sn.first, sn.last);
                }
                self.informer = None;
            }
            // Hood's Pay toggles the editor of the selected card; the original keeps one per card block (`+0x30`),
            // here an editor left open on another hood is set first.
            Btn::PayEdit => match self.pay_edit {
                Some((e, _)) if Some(e) == self.sel => self.pay_close(s),
                _ => {
                    self.pay_close(s);
                    if let Some(id) = self.sel {
                        let paid = sim::hoods::wage_state(&s.world, id).map_or(0, |ws| ws.paid);
                        self.pay_edit = Some((id, i32::from(paid)));
                    }
                }
            },
            Btn::LtPay => {
                let card = self.card_lt(s);
                match self.pay_edit {
                    Some((e, _)) if Some(e) == card && !self.pay_squad => self.pay_close(s),
                    _ => {
                        self.pay_close(s);
                        if let Some(id) = card {
                            let paid = sim::hoods::wage_state(&s.world, id).map_or(0, |ws| ws.paid);
                            self.pay_edit = Some((id, i32::from(paid)));
                        }
                    }
                }
            }
            Btn::HoodPay => match self.pay_edit {
                Some((e, _)) if self.pay_squad && Some(e) == self.card_target(x, y).or(self.sel) => self.pay_close(s),
                Some(_) if self.pay_squad => {}
                _ => {
                    self.pay_close(s);
                    if let Some(id) = self.card_target(x, y).or(self.sel) {
                        let paid = sim::hoods::wage_state(&s.world, id).map_or(0, |ws| ws.paid);
                        self.pay_edit = Some((id, i32::from(paid)));
                        self.pay_squad = true;
                    }
                }
            },
            Btn::PayStep(d) => {
                if let Some((_, v)) = self.pay_edit.as_mut() {
                    *v = (*v + d).clamp(0, 999);
                }
                // held, the button repeats only after the hold delay ([`Self::held`])
                if d != 0 {
                    self.hold = Some((HoldStep::Pay(d), crate::street_balloons::now_ms() + HOLD_REPEAT_MS));
                }
            }
            Btn::Mode(k) => self.mode_click(s, k),
            Btn::PromoteHood | Btn::Send(_) => {}
            Btn::RecPay => self.rec_pay = !self.rec_pay,
            // 0x5E7530 (page 5, `+0x2568` / `+0x3B5C`) and 0x5ED080 (Gangs page, `+0x44F8` / `+0x44F4`): only a
            // different tab sets the tab and scroll = 0; the current tab does nothing.
            Btn::GangSkill(k) => {
                let (skill, scroll) = self.list_state();
                if k != *skill {
                    *skill = k;
                    *scroll = 0;
                    self.list_cards(s);
                }
            }
            Btn::GangScroll(d) => {
                let (_, scroll) = self.list_state();
                *scroll = (*scroll as i32 + d).max(0) as usize;
                self.list_cards(s);
            }
            Btn::Offer(target, stance) => {
                let g = player_gang(s);
                net(Org::Offer { target, stance });
                actions::set_offer(&mut s.world, g, target, stance);
                self.msg = format!("Offer to {}: {}", gang_name(&s.world, target as usize), STANCES[stance as usize]);
            }
            // 0x750D70 -> 0x686A90 -> 0x74EF40 has no self-target exclusion: the own tab writes the own offer
            // slot too. Keep the write, even though it does not make a rival offer (docs/status/todo-verify.md).
            Btn::OfferSelf(stance) => {
                let g = player_gang(s);
                let target = s.player() as u8;
                net(Org::Offer { target, stance });
                actions::set_offer(&mut s.world, g, target, stance);
            }
        }
        Click::None
    }

    /// 0x602230 returns to right page 1 when 0x418230 finds no remaining category.
    fn finish_hire(&mut self, s: &Session) {
        if self.page == Page::Recruit && s.world.obj(player_gang(s)).child_list("any").is_empty() {
            self.page = Page::Lieutenants;
            self.rec_tab_off = false;
            self.rec_pay = false;
        }
    }

    fn act(&mut self, s: &mut Session, a: Act) {
        let member = self.sel;
        let before = self.card_lists(s, member);
        self.apply_action(s, a);
        self.refresh_cards(s, member, a, before);
    }

    fn apply_action(&mut self, s: &mut Session, a: Act) {
        if a == Act::Promote && self.promotion_blocked(s) {
            return;
        }
        let g = player_gang(s);
        // the team actions end in `Org_lt_slots_build` 0x5FF5E0: every slot's shown record back to 0 (GU24); run
        // 78 j: the card / squad hood actions first close the shown slot's panels ([`Self::act_panels`])
        self.lt_sync(s);
        let tail = self.act_panels_before(s, a);
        self.slots_rebuilt();
        // the hires refill the Recruit cards (0x601760 with the tab's category: GU27's stale cards go)
        if matches!(a, Act::Hire(_) | Act::HireAll) {
            self.rec_fill = None;
        }
        if a == Act::HireAll {
            // 0x681980 commits the team name box first (0x687030(1), teamname.rs)
            self.team_commit(s);
        }
        let w = &mut s.world;
        if a == Act::HireAll {
            // 0x681980 (`actions::hire_all`); a 0x1F candidate (a rival HQ lieutenant a Recruit order won over, list
            // 0xF) joins the pool as a lieutenant object there and breaks the next save (BUGS.md GU17); here he stays
            // a candidate
            crate::multiplayer::commands::emit(crate::multiplayer::commands::Org::HireAll);
            let n = actions::hire_all(w, g);
            if n > 0 {
                self.finish_hire(s);
            }
            self.sel = None;
            self.msg = format!("{n} recruits join the pool.");
            return;
        }
        let Some(id) = self.sel else { return };
        // the Recruit page's three hire buttons (0x5EDC40 / 0x5EDE80 / 0x5EE040) act only on 0x1A / 0x1B / 0x1D
        if matches!(a, Act::Hire(_)) && matches!(w.obj(id).class, Class::T1C | Class::T1F) {
            return;
        }
        // a multiplayer view sends the same change to the host (multiplayer::commands; a no-op in single player)
        net_action(w, id, a);
        let name = short(w, id);
        // the squad the person is in before the action (`None` = the pool): 0x5BBB30 rechecks it afterwards
        let from = actions::squad_of(w, g, id).flatten();
        // the card actions commit the team name box first (0x687030(1), the callers of 0x4081FC; teamname.rs): sack /
        // kill a lieutenant 0x67C390 / 0x67C7B0, sack / kill a squad hood 0x67CBF0 / 0x67CED0, demote 0x67D3D0,
        // promote a squad hood 0x67DC90 or a pool hood 0x67F2F0, send to the pool 0x67E3F0, give a pool hood
        // 0x67ED30, the recruit actions 0x680980 / 0x680E40 / 0x681460; not the pay editors, Move Hood 0x67F9A0,
        // sack / kill on the hood list 0x6806C0 / 0x680730 nor the staff pages' actions
        let is_lt = w.obj(id).class == Class::T1F;
        let commits = match a {
            Act::Sack | Act::Kill => is_lt || from.is_some(),
            Act::Give(_) => from.is_none(),
            Act::Demote | Act::Promote | Act::ToPool | Act::Hire(_) => true,
            _ => false,
        };
        // `Org_promote_pool_hood` 0x67F2F0 (a pool hood): the slot of the card before the action
        let pool_promote = (a == Act::Promote && from.is_none()).then(|| self.team_slot(s));
        if commits {
            self.team_commit(s);
        }
        // run 78 g: 0x50F510 (the clipboard's visit lists, clipboard.rs `remove_person`) in every action that takes a
        // person out of the gang: Sack of anyone, Kill of a lieutenant (0x67C7B0), a pool hood (0x680730), the
        // accountant (0x681F50) or the lawyer (0x682290), but not Kill Hood of a squad hood (0x67CED0 / 0x67D050 run
        // none), and the accountant / lawyer a hire replaces (0x680980 / 0x680E40 / 0x681460)
        let me = s.player();
        let w = &s.world;
        let staff = |c: Class| w.obj(g).child_list(if c == Class::T1A { "t1a" } else { "t1b" }).first().copied();
        let out = match a {
            Act::Sack => Some(id),
            Act::Kill if !(w.obj(id).class == Class::Hood && from.is_some()) => Some(id),
            Act::Hire(_) if matches!(w.obj(id).class, Class::T1A | Class::T1B) => staff(w.obj(id).class),
            _ => None,
        };
        let w = &mut s.world;
        // run 78 l: `Org_lt_select_tab` 0x5EE200 at the end of a pool promotion (0x67F2F0) / a new lieutenant hire
        let mut tab_to: Option<ObjId> = None;
        let mut hired = false;
        let mut removed = false;
        // Sack, Kill and Demote (0x67C390 / 0x67C7B0 / 0x67D3D0) release every
        // given plan on the departing lieutenant, even if his object is retired.
        let leaving = if is_lt && matches!(a, Act::Sack | Act::Kill | Act::Demote) {
            self.plans_before_change(w, id)
        } else {
            Vec::new()
        };
        let msg = match a {
            Act::Pay(d) => {
                let cur = sim::hoods::wage_state(w, id).map_or(0, |ws| ws.paid);
                let v = actions::pay_step(cur, d);
                actions::set_wage(w, id, v);
                format!("{name}: pay ${v}")
            }
            Act::Sack => {
                removed = actions::sack(w, g, id);
                self.after_removal(id);
                if removed { format!("{name} sacked.") } else { format!("{name} is not in the gang.") }
            }
            Act::Kill => {
                let female = w.obj(id).data.actor().and_then(|x| sim::new_game::sex_and_group(w.layout, x)).is_some_and(|(x, _)| x & 1 != 0);
                removed = actions::kill(w, g, id);
                // run 35 N2: every Kill's Yes callback (lieutenant 0x67C7B0, squad hood 0x67CED0 / 0x67D050, the
                // hood list 0x680730, accountant 0x681F50 / 0x682050, lawyer 0x682290 / ...) plays
                // `Samples\ManDie.wav`, for a woman (`+0x28` bit 0) `WomenDie.wav`, which the game does not ship
                // (bug GU2; `--fix-bug GU2`: `WomanDie.wav`), while no organiser sample plays (`+0x33EC` = -1)
                if removed {
                    self.sample = Some(reports::prisoner_sample(false, true, female));
                }
                self.after_removal(id);
                if removed { format!("{name} killed.") } else { format!("{name} cannot be killed from here.") }
            }
            Act::ToPool => match actions::send_to_pool(w, g, id) {
                Ok(()) => format!("{name} sent to the pool."),
                Err(e) => format!("{e:?}"),
            },
            Act::Give(lt) => match actions::assign(w, g, id, lt) {
                Ok(()) => format!("{name} joins {}.", short(w, lt)),
                Err(e) => format!("{e:?}"),
            },
            Act::Promote => match actions::promote(w, g, id) {
                Ok(new) => {
                    actions::forget_demoted(w, g, new);
                    self.sel = Some(new);
                    // run 78 l: `Org_promote_hood` 0x67DC90 (a squad hood) keeps the slot `+0x13C` (no 0x5EE200): the
                    // card stays his old lieutenant's, the squad panel or the skills panel by 0x686F40 (`act_panels_after`)
                    if pool_promote.is_some() {
                        self.group = Group::Squad(new);
                    }
                    if let Some(slot) = pool_promote {
                        // 0x67F2F0 after the promotion: the slots rebuilt (0x5FF5E0), the box reloaded for the slot
                        // `+0x13C` (0x686D80, no commit), then the tab choice 0x5EE200(+0x138 - 1) commits it into that
                        // slot's lieutenant and shows the last slot
                        if let Some(last) = teamname::promote_pool_reload(w, g, slot) {
                            tab_to = Some(last);
                            self.group = Group::Squad(last);
                        }
                    }
                    format!("{name} promoted to lieutenant.")
                }
                Err(e) => format!("{e:?}"),
            },
            Act::Demote => match actions::demote(w, g, id) {
                Ok(new) => {
                    removed = true;
                    actions::note_demoted(w, g, new);
                    self.after_removal(id);
                    self.sel = Some(new);
                    self.group = Group::Pool;
                    format!("{name} demoted; his squad joins the pool.")
                }
                Err(e) => format!("{e:?}"),
            },
            Act::Hire(to) => match actions::hire(w, g, id, to) {
                Ok(new) => {
                    hired = true;
                    if let Some(old) = out {
                        self.clip.remove_person(w, me, old);
                    }
                    self.sel = None;
                    // run 78 l: `Org_recruit_lieutenant` 0x680E40 ends in 0x5FF5E0, 0x686D80(1) and the tab choice
                    // 0x5EE200(+0x138 - 1): the new lieutenant's slot (the other hires only rebuild the slots)
                    if to == Hire::Lieutenant {
                        tab_to = reports::lt_slots(w, g).last().copied();
                    }
                    let message = format!("{} hired for ${}.", short(w, new), sim::hoods::wage_state(w, new).map_or(0, |x| x.paid));
                    // 0x602230 backs up just enough to fill the last four cards before 0x601760.
                    if self.page == Page::Recruit && self.rec_scroll > 0 {
                        let lists = rec_lists(s);
                        let current = &lists[usize::from(self.rec_cat.min(2))];
                        let count = if current.is_empty() {
                            lists.iter().find(|list| !list.is_empty()).map_or(0, Vec::len)
                        } else {
                            current.len()
                        };
                        self.rec_scroll = self.rec_scroll.min(count.saturating_sub(4));
                    }
                    message
                }
                Err(e) => format!("{e:?}"),
            },
            Act::HireAll => unreachable!(),
            Act::EvadeTax => {
                let on = !actions::evade_tax(w, id).unwrap_or(false);
                actions::set_evade_tax(w, id, on);
                format!("Evade tax: {}", if on { "on" } else { "off" })
            }
        };
        self.msg = msg;
        if removed {
            for (p, head) in leaving {
                self.release_plan_tiles(&s.world, &p, &head);
            }
        }
        if let Some(o) = out.filter(|_| matches!(a, Act::Sack | Act::Kill)) {
            self.clip.remove_person(&s.world, me, o);
        }
        // the persons an action deleted (Promote, Demote, a new lieutenant) out of the open clipboard (GU26)
        self.clip.drop_removed(&s.world);
        // 0x5FF5E0 after the action: Your Lieutenants (list 30) rebuilt (run 78 i)
        if !matches!(a, Act::EvadeTax) {
            self.clip.refresh_lieutenants(s);
        }
        // `Org_recheck_plans` 0x5BBB30(lt, 1) after a squad change (owner report 2026-11-10 P7: the time badge did
        // not follow): Sack 0x67D2F0 / Kill 0x67CED0 / Send to Pool 0x67E3F0 / Promote 0x67DC90 / Move Hood 0x67F9A0
        // recheck the lieutenant the hood left (Move Hood not the one he joins), Give pool hood 0x67ED30 the one
        // he joins, as does hiring a hood directly to a team (0x680B79)
        let recheck = match a {
            Act::Sack | Act::Kill | Act::ToPool | Act::Promote => from,
            Act::Give(lt) => Some(from.unwrap_or(lt)),
            Act::Hire(Hire::Team(lt)) if hired && s.world.obj(id).class == Class::Hood => Some(lt),
            _ => None,
        };
        if let Some(lt) = recheck.filter(|&l| !s.world.is_removed(l) && matches!(s.world.obj(l).data, ObjData::T1F(_))) {
            self.recheck(s, lt);
        }
        // run 78 l: the card's slot `+0x13C` keeps its number (0x686D80 clamps it): a lieutenant who left gives
        // his place to the next one
        self.lt_sync(s);
        self.act_panels_after(s, tail);
        if let Some(l) = tab_to {
            self.lt_select_tab(s, l);
        }
        if hired {
            self.finish_hire(s);
        }
    }

    /// Run 78 j: the panel calls around the slot rebuild of the Lieutenants left page's team actions (on a squad
    /// hood or a lieutenant, the cards' buttons and drops): `Org_kill_hood` 0x67CED0, `Org_send_to_pool`,
    /// `Org_move_hood`, `Org_promote_hood` 0x67DC90 run 0x417020(1) (the shown record's hood card off) and after the
    /// rebuild 0x686F40(1) (the shown record, 0 now, holds a hood) -> the squad panel 0x417780(1), else the skills
    /// panel 0x417390(1); `Org_sack_lieutenant` / `Org_kill_lieutenant` run 0x416C90(1) and then 0x417390(1),
    /// `Org_demote_lieutenant` 0x416C90(1) and 0x417780(1). Returns the tail to run after the action: 1 squad or
    /// skills by the squad, 2 skills, 3 squad.
    fn act_panels_before(&mut self, s: &Session, a: Act) -> u8 {
        let Some(id) = self.sel else { return 0 };
        if !self.left_page3() || s.world.is_removed(id) {
            return 0;
        }
        let w = &s.world;
        let g = player_gang(s);
        let is_lt = w.obj(id).class == Class::T1F;
        let squad_hood = w.obj(id).class == Class::Hood && actions::squad_of(w, g, id).flatten().is_some();
        let ix = self.slot_ix(s);
        match a {
            Act::Sack | Act::Kill | Act::Demote if is_lt => {
                self.close_panels(s, ix);
                if a == Act::Demote { 3 } else { 2 }
            }
            Act::Sack | Act::Kill | Act::ToPool | Act::Promote | Act::Give(_) if squad_hood => {
                let sl = &mut self.lt_slots[ix];
                sl.card[sl.shown] = false;
                1
            }
            _ => 0,
        }
    }

    fn act_panels_after(&mut self, s: &Session, tail: u8) {
        let squad = match tail {
            1 => self.card_lt(s).is_some_and(|l| !squad_rows(&s.world, l).is_empty()),
            2 => false,
            3 => true,
            _ => return,
        };
        if squad {
            self.show_squad(s);
        } else {
            self.show_skills(s);
        }
    }

    /// `Org_recheck_plans` 0x5BBB30 with its flag set: the lieutenant's plans are checked again (the check sets the
    /// time badge `+0x174`); while it fails the plans of people no longer in the squad (−4) or else the newest plan
    /// are dropped; a first failure other than −4 plays 0x5BBEE0's speech sample.
    pub(crate) fn recheck(&mut self, s: &mut Session, lt: ObjId) {
        let g = player_gang(s);
        let before = self.plans_before_change(&s.world, lt);
        let (first, _) = s.with_serial(|w, n| sim::plans::world::recheck_plans_first(w, g, lt, n));
        // 0x5BBBA8 / 0x5BBD19: both kinds of failed check can drop several
        // plans. Match by id because the list closes up after each deletion.
        if first < 0 {
            for (p, head) in before {
                if sim::plans::world::find_plan(&s.world, lt, p.id).is_none() {
                    self.release_plan_tiles(&s.world, &p, &head);
                }
            }
        }
        if first < 0 && first != -4 {
            self.give_voice(s, lt, first);
        }
    }

    fn lawyer_of(&self, s: &Session) -> Option<ObjId> {
        s.world.obj(player_gang(s)).child_list("t1b").first().copied()
    }

    /// The holders of the resources page: lieutenants, the accountant, the lawyer.
    fn holders(&self, s: &Session) -> Vec<ObjId> {
        let go = s.world.obj(player_gang(s));
        ["t1f_a", "t1f_b", "t1a", "t1b"].iter().flat_map(|f| go.child_list(f).iter().copied()).collect()
    }

    fn res_act(&mut self, s: &mut Session, r: Res) {
        let Some(h) = self.holder else { return };
        let weapons = self.res_weapons(s.world.obj(h).class == Class::T1F);
        let r = match r {
            Res::Pick(k) => {
                self.price_buy(s, weapons, k);
                return;
            }
            // Reject Price (0x10A): `+0x3B28` = 0, 0x531830 closes the panel, Accept / Reject 2
            Res::Reject => {
                self.buy = None;
                self.sell = false;
                self.accept_off = true;
                return;
            }
            Res::Panel | Res::Pic(_) => return,
            // In the market the holder's arrows press the item for sale (0x5E98F0: 0x532670 / 0x532740, `+0x3B34` /
            // `+0x3B38`, `OrgRes_price_sell` 0x530EC0); the sale itself is Accept Price (or a drop, resdrag.rs)
            Res::WeaponOut(k) | Res::VehicleOut(k) if self.market => {
                self.price_sell(k);
                return;
            }
            // Accept Price: 0x683760 (weapon, kind 0x1D) / 0x684560 (vehicle, kind 0x21), one for the holder; the
            // panel stays. Run 35 N2: in sell mode (`+0x3B31`) 0x683AA0 / 0x685BC0 sell one at the panel's price;
            // the panel closes when the holder has none left (0x683B40 / 0x685CC0).
            Res::Accept => match (self.buy, self.sell) {
                (Some(k), true) => {
                    self.res_do(s, if weapons { ResOp::SellWeapon } else { ResOp::SellVehicle }, k);
                    return;
                }
                (Some(k), false) if weapons => Res::WeaponIn(k),
                (Some(m), false) => Res::VehicleIn(m),
                (None, _) => return,
            },
            r => r,
        };
        let (op, k) = match (r, self.market) {
            (Res::WeaponIn(k), false) => (ResOp::GiveWeapon, k),
            (Res::WeaponIn(k), true) => (ResOp::BuyWeapon, k),
            (Res::WeaponOut(k), _) => (ResOp::TakeWeapon, k),
            (Res::VehicleIn(m), false) => (ResOp::GiveVehicle, m),
            (Res::VehicleIn(m), true) => (ResOp::BuyVehicle, m),
            (Res::VehicleOut(m), _) => (ResOp::TakeVehicle, m),
            _ => return,
        };
        self.res_do(s, op, k);
    }

    /// Closes the pay editor: `0x680090` sets the offer as the wage paid (`Hood_set_wage` 0x4633B0).
    fn pay_close(&mut self, s: &mut Session) {
        self.pay_squad = false;
        if let Some((id, v)) = self.pay_edit.take() {
            net(Org::Wage { who: id.0, wage: v.max(0) as u16 });
            if actions::set_wage(&mut s.world, id, v as i16) {
                self.msg = format!("{}: pay ${v}", short(&s.world, id));
            }
        }
    }

    /// Mode group `+0x828` (Pool / Vehicles / Weapons; click handlers 0x5E5E70 and 0x5E98F0). Pool in state 0:
    /// `0x4181C0` = set_pages(0, 5) (the hood-list right page) and state 1; in state 1: set_pages(0, 1) back. From
    /// another page (0x5E98F0) set_pages(3, 2) first (the Lieutenants page). Vehicles / Weapons in state 0:
    /// `0x5312D0` / `0x531030` = set_pages(10, 10) (Resources) for the shown lieutenant, the item in state 1; in
    /// state 1 (Resources handler 0x5E98F0) `set_pages(1, 1)` = back to the previous left and right page
    /// (`+0x11C` / `+0x120`); when that right page is 5 the Pool item is pressed again (`+0x3ADC` = 1).
    /// The Resources page then shows the vehicles (`+0x3B11`) or the weapons (`+0x3ADF`) panel ([`Self::res_weapons`]).
    /// Both items set the holder kind to lieutenant (`+0x3B50` = 0): from the Lieutenants page the shown slot
    /// (`+0x3B44` = `+0x13C`), from the Resources page the last lieutenant there.
    fn mode_click(&mut self, s: &Session, k: u8) {
        let pressed = match k {
            0 => self.page == Page::Lieutenants && self.pool_on,
            _ => self.page == Page::Resources && self.res_mode == k,
        };
        if pressed {
            let (page, pool) = match k {
                0 => (Page::Lieutenants, false),
                _ => self.res_back.take().unwrap_or((Page::Lieutenants, false)),
            };
            let from = self.page;
            self.page = page;
            self.res_mode = 0;
            self.pool_on = pool;
            match (pool, self.lt) {
                (true, _) => self.group = Group::Pool,
                (false, Some(l)) => self.group = Group::Squad(l),
                _ => {}
            }
            // back to the Accountant / Lawyer page: 0x414BA0's entry (0x601020 / 0x6011B0, the restore and the
            // tail; run 76 a)
            if from != page {
                match page {
                    Page::Accountant => self.acc_enter(s),
                    Page::Lawyer => self.law_enter(s),
                    _ => {}
                }
            }
            return;
        }
        match k {
            0 => {
                if self.page != Page::Lieutenants {
                    self.page = Page::Lieutenants;
                    self.sel = None;
                }
                self.res_mode = 0;
                self.group = Group::Pool;
                self.pool_on = true;
                self.hl_scroll = 0;
                self.pool_cards(s);
            }
            _ => {
                let w = &s.world;
                let is_lt = |h: &ObjId| w.obj(*h).class == Class::T1F;
                let first = || self.holders(s).into_iter().find(is_lt);
                self.holder = if self.page == Page::Resources {
                    self.holder.filter(is_lt).or(self.lt).or_else(first)
                } else {
                    self.card_lt(s).or_else(first)
                };
                if self.page != Page::Resources {
                    self.res_back = Some((self.page, self.pool_on));
                }
                self.page = Page::Resources;
                self.res_mode = k;
                self.res_mode_set = true;
                self.scroll = 0;
                self.msg.clear();
                // Weapons 0x531030 / Vehicles 0x5312D0 open the pool, without the price panel
                self.market = false;
                self.buy = None;
                // ... and set the tab states `+0x3B3C` (the holder is a lieutenant here, `+0x3B50` = 0)
                self.res_tabs_set(s);
            }
        }
    }

    /// Vehicles on the Accountant / Lawyer page (0x5312D0, as the mode group's item): the Resources page with that
    /// man as the holder and the pool's vehicles panel.
    fn staff_vehicles(&mut self, holder: ObjId, from: Page) {
        self.holder = Some(holder);
        self.res_back = Some((from, false));
        self.page = Page::Resources;
        self.res_mode = 1;
        self.res_mode_set = true;
        self.scroll = 0;
        self.msg.clear();
        self.market = false;
        self.buy = None;
    }

    /// The mode group states (`+0x3ADC..+0x3ADE`): Pool 2 when the gang pool is empty (`+0x2644` = 0, 0x5FF5E0;
    /// with right page 5 open it also goes back to right page 2, here in [`Self::hoods_right_rec`]),
    /// 1 while the hood list is shown; Vehicles / Weapons 1 while the Resources page is open in that mode.
    /// Vehicles / Weapons are 2 while the Lieutenants page shows an empty slot (0x5E6C20: slot `+0x158` = 0) and
    /// come back (state 0) when the gang has a lieutenant (`+0x138` != 0, only while `+0x2DCC` = 0,
    /// `+0x2DCC` = the order-pick flag: `Org_set_order_pick` 0x5B1B60(1) / 0x5EE200 set it while an order is placed,
    /// 0x5B1B60(0) clears it with the card state `+0x3170`; see the body). The Resources update 0x5E9FD0 leaves them as they are,
    /// so there they stay enabled while the gang has a lieutenant.
    fn mode_states(&self, s: &Session) -> [u8; 3] {
        let w = &s.world;
        let go = w.obj(player_gang(s));
        let hoods = !(go.child_list("hoods_a").is_empty() && go.child_list("hoods_b").is_empty());
        // run 78 e: 0x5E6C20 latches 2 while Orders has a category open (`pool_lock`)
        let pool = if !hoods || self.pool_lock { 2 } else if self.page == Page::Lieutenants && self.pool_on { 1 } else { 0 };
        let any_lt = self.holders(s).iter().any(|&h| w.obj(h).class == Class::T1F);
        // The Lieutenants page shows the first lieutenant when none was chosen, so the slot is empty only without
        // lieutenants. 0x5E6C20 sets 2 for an empty slot and back to 0 only while `+0x2DCC` = 0 (no order being
        // placed: `Org_set_order_pick` 0x5B1B60); without lieutenants no order can be placed, so that latch never
        // shows here.
        let on = |k: u8| if !any_lt { 2 } else { u8::from(self.page == Page::Resources && self.res_mode == k) };
        // run 35 J: opened from the accountant's / lawyer's Vehicles (0x601020 / 0x6011B0 set Pool and Weapons 2,
        // 0x5312D0 Vehicles 1; nothing on the way resets them) the Resources page keeps Pool and Weapons disabled
        let staff = self.page == Page::Resources && self.holder.is_some_and(|h| matches!(w.obj(h).class, Class::T1A | Class::T1B));
        if staff {
            return [2, u8::from(self.res_mode == 1), 2];
        }
        [pool, on(1), on(2)]
    }

    /// The lieutenant shown on the Lieutenants page (slot `+0x13C`): the chosen one, else the gang's first.
    fn card_lt(&self, s: &Session) -> Option<ObjId> {
        let w = &s.world;
        let go = w.obj(player_gang(s));
        let mine = |l: ObjId| ["t1f_a", "t1f_b"].iter().any(|k| go.child_list(k).contains(&l));
        // run 78 l: a lieutenant who left (or none chosen yet): the one in the slot `+0x13C` (clamped, 0x686D80)
        let left = |l: ObjId| w.is_removed(l) || (self.lt_seen == Some(l) && !mine(l));
        self.lt.filter(|&l| !left(l) && w.obj(l).class == Class::T1F).or_else(|| {
            let lts = reports::lt_slots(w, player_gang(s));
            lts.get(self.lt_ix.min(lts.len().saturating_sub(1))).copied()
        })
    }

    /// `Org_lt_select_tab` 0x5EE200 on the Recruit page (its lieutenant tabs, the recruit-team lieutenant; run 78
    /// l: also the tail of `Org_recruit_lieutenant` 0x680E40, the new lieutenant's slot `+0x138` - 1): the team name
    /// box committed, the pay editors closed, then by report tab 5 (`+0x1461` / `+0x14CC` = 5).
    fn lt_select_tab(&mut self, s: &mut Session, l: ObjId) {
        self.team_commit(s);
        self.pay_close(s);
        if self.page == Page::Recruit && !self.rec_tab_off {
            // run 78 h: `Org_lt_select_tab` 0x5EE200 with report tab 5 on (`+0x14CC` = 5): the pay editors
            // close, the new slot's squad panel goes on (`+0x182`) and the skills button up (`+0x1453` = 0).
            // Run 78 j: both slots keep their other flags: the old slot's panels and hood card, the new
            // slot's skills panel (drawn under the squad panel) and hood card (drawn over it)
            self.lt = Some(l);
            let ix = self.slot_ix(s);
            self.skills_btn = 0;
            self.lt_slots[ix].squad = true;
            // GU28: the slot's old hood card would come back over the squad panel
            if self.slot_fix {
                let sl = &mut self.lt_slots[ix];
                sl.card[sl.shown] = false;
                sl.skills = false;
            }
        } else {
            // with the tab released, the Lieutenants page's way: 0x416C90(1) on the old slot (its panels and
            // hood card close, 0x416EB0: the candidate goes), then 0x417780(1) / 0x417390(1) by `+0x45F9`
            let old = self.slot_ix(s);
            self.close_panels(s, old);
            self.lt = Some(l);
            if self.skills {
                self.show_skills(s);
            } else {
                self.show_squad(s);
            }
        }
        self.lt_sync(s);
    }

    /// Run 78 l: the slot number `+0x13C` kept as in the original. While [`Self::lt`] is one of the gang's
    /// lieutenants the number is his place; once he has left (Sack / Kill / Demote, arrest or death) the card's
    /// lieutenant becomes the one now in that place, the last one when the slot is past the end (`Org_lt_slots_build`
    /// 0x5FF5E0 then the clamp 0x686D80), with that slot's flags ([`LtSlot`] stays with the place).
    fn lt_sync(&mut self, s: &Session) {
        let lts = reports::lt_slots(&s.world, player_gang(s));
        if let Some(l) = self.lt {
            if let Some(ix) = lts.iter().position(|&x| x == l) {
                self.lt_ix = ix;
                self.lt_seen = Some(l);
            } else if !(s.world.is_removed(l) || self.lt_seen == Some(l)) {
                // not (yet) one of the gang's lieutenants: left as it was
            } else if !lts.is_empty() {
                let ix = self.lt_ix.min(lts.len() - 1);
                self.lt_ix = ix;
                self.lt = Some(lts[ix]);
                self.lt_seen = Some(lts[ix]);
            } else {
                self.lt = None;
                self.lt_ix = 0;
            }
        }
    }

    /// Resources page: the weapons panel (`+0x3ADF`, records 0x1400+0 / 0x1404+6) instead of the vehicles panel
    /// (`+0x3B11`, 0x1400+0xEC / 0x1404+0x1EC) (0x4766B0 / 0x4772B0). Weapons (0x531030) sets `+0x3ADF`, Vehicles
    /// (0x5312D0) `+0x3B11`; otherwise the panel of the holder kind (weapons only for a lieutenant).
    fn res_weapons(&self, is_lt: bool) -> bool {
        is_lt && self.res_mode != 1
    }

    /// Whether a click closes the hood-list pay editor (`0x416BF0` -> `0x680090` sets the wage). In the original
    /// (0x5E7530 / 0x5E7990): Hood's Pay again, a skill tab other than the current one (0x2E7..0x2F1), the scroll
    /// buttons (0xE7 / 0xE8), Promote Hood / Send to Other Team (0x9D / 0x9F) and leaving the page. A card click
    /// (0xA6..0xA9, 0x418170) only changes the card; the editor stays with its card block (`+0x30`). Increase /
    /// Decrease step the offer. Other pages' buttons leave the page, so they close it too.
    fn closes_pay(b: Btn, gang_skill: u8) -> bool {
        match b {
            Btn::PayEdit | Btn::PayStep(_) | Btn::Person(_) | Btn::LtPay | Btn::HoodPay => false,
            Btn::GangSkill(k) => k != gang_skill,
            _ => true,
        }
    }

    /// [`Self::closes_pay`] plus the Lieutenants page's editors (zones 0x6A / 0x70): a lieutenant tab other than
    /// the card (`Org_lt_select_tab` 0x5EE200 -> 0x416C90(1)) closes both; a squad row (0x5E5E70 zones
    /// 0x79..0x81 -> 0x417AF0(1)) closes the card's editor (`+0x1456` -> 0x67FC90), the squad editor stays with its
    /// record. LtPay / HoodPay handle the editor themselves.
    fn closes_pay_now(&self, s: &Session, b: Btn) -> bool {
        let Some((e, _)) = self.pay_edit else { return false };
        // the lawyer's editor (`+0x390D`): only its own button (0x417300) and leaving the page (0x414BA0 case 8)
        // close it
        if self.page == Page::Lawyer && self.law.pay {
            return matches!(
                b,
                Btn::Page(_) | Btn::Nav(_) | Btn::HitStreets | Btn::Law(lawyer::LawBtn::Vehicles) | Btn::Acc(accountant::AccBtn::MapExpand) | Btn::LtMap(ltmap::MapBtn::Expand)
            );
        }
        // run 80 g: the accountant's (`+0x38D9`): its own button (0x4172C0) and leaving the page (0x414BA0 case 7)
        if self.page == Page::Accountant && self.acc.pay {
            return matches!(
                b,
                Btn::Page(_) | Btn::Nav(_) | Btn::HitStreets | Btn::Acc(accountant::AccBtn::Vehicles) | Btn::Acc(accountant::AccBtn::MapExpand) | Btn::LtMap(ltmap::MapBtn::Expand)
            );
        }
        let left = self.page == Page::Lieutenants && (self.pay_squad || Some(e) == self.card_lt(s));
        match b {
            Btn::Person(p) if left => {
                let card = self.card_lt(s);
                if s.world.obj(p).class == Class::T1F {
                    Some(p) != card
                } else {
                    !self.pay_squad
                }
            }
            _ => Self::closes_pay(b, self.hl_skill),
        }
    }

    /// The skill tab and scroll of the shown hood list: the Gangs page's (`+0x44F8` / `+0x44F4`) or right page 5's
    /// (`+0x2568` / `+0x3B5C`).
    fn list_state(&mut self) -> (&mut u8, &mut usize) {
        if self.page == Page::Gangs {
            (&mut self.gang_skill, &mut self.gang_scroll)
        } else {
            (&mut self.hl_skill, &mut self.hl_scroll)
        }
    }

    /// Increase / Decrease Pay held down (0x5E6C20 zones 0xA0..0xA3, 0x5E7990 0xA2 / 0xA3, 0x5E8BA0 / 0x5E9640
    /// 0x9E / 0x9F): the offer steps within 0..=999 while `Organiser_update` 0x5E4500's hold gate `+0x2648` is open.
    /// The gate opens on the press's first frame (the step of [`Self::click`]), then stays shut until 300 ms
    /// (`GetTickCount`) after the press, then opens on every update until the release: so a click steps once, a
    /// held button steps again after 300 ms and then once per frame. The zone is the pressed one for the whole hold
    /// (0x5E4500 keeps `+0x94` at the press's zone while the button is down), not the one under the mouse. The
    /// caller calls this once per frame while the button stays down. Before the owner's play test (2026-12-18) the
    /// port stepped on every frame from the press, so one ordinary click added several dollars.
    /// A pressed Promote / Send pops up (unpressed, no action) as soon as the mouse leaves it: 0x5E7990 clears
    /// `+0x3B70` and its state byte when the hovered zone `+0x94` differs from the pressed one `+0x2564`.
    pub fn held(&mut self, x: i32, y: i32) {
        // a message box's title-bar drag (confirm.rs)
        self.box_held(x, y);
        // the Rooftop window's Lieutenant's Area rectangle (0x755DA0) follows the held mouse
        self.roof_held(x, y);
        if !self.wins.covered {
            self.plan_anchor_held(x, y);
            // the City Plan windows' block label follows it (0x4EC3D0, run 76 a)
            self.plan_label_held(x, y);
        }
        // the Volume panel's knob drag (0x5EC440 zones 0x85 / 0x86, soundopts.rs)
        self.snd_held(x, y);
        let hit = self.hit(x, y);
        // A plan drag, unlike an ordinary button, keeps the mouse across the window edge.
        if self.ltmap.plan_end.is_some() {
            if !self.wins.covered && matches!(hit, Some(Btn::Acc(accountant::AccBtn::MapClick) | Btn::Pg(PgBtn::MapClick))) {
                self.ltmap.plan_end = Some((x, y));
            }
        } else if self.armed.is_some() && hit != self.armed {
            self.armed = None;
        }
        // the Resources page's drag start (0x5E9FD0 / 0x5EAB70, resdrag.rs)
        self.res_held(hit, x, y);
        // the Lieutenants page's person drag start (0x5E6C20 / 0x5E7990, ltdrag.rs)
        self.lt_held(x, y);
        self.hold_repeat(crate::street_balloons::now_ms());
    }

    /// One held frame of a repeating button at time `now` (ms): a step once the hold delay has passed, on the pressed
    /// button wherever the mouse is now. Increase / Decrease Pay: the open editor's offer within 0..=999. The job
    /// card's level arrows (0x5B1600 zones 0xC5 / 0xC6, the same gate `+0x2648`): [`cardsel::CardSel::level_step`],
    /// which stops at 0 / 4 (the arrow there is disabled). In the original the held step has no bound (bug GU34, read
    /// from the code, not seen in play): 0x5B1600 sets the arrow's state 2 at 0 / 4 but keeps stepping the pressed zone
    /// `+0x94` (0x5E4500 keeps it at the press's zone, `+0xD4`, while the button is down, and reopens the gate
    /// `+0x2648` every frame after 300 ms), so a held arrow takes the level past Zero / Very high. With GU34 on (the
    /// default) the level stops at 0 / 4; `--keep-bug GU34` steps on without a bound
    /// (`CardSel::level_step_unbounded`). The gauge offsets its base sprite by the level's low byte (0x471673 /
    /// 0x629C20). TODO(verify): in the running original, what the stale stack value outside 0..4 shows in row 4.
    fn hold_repeat(&mut self, now: u64) {
        let Some((step, from)) = self.hold else { return };
        if now < from {
            return;
        }
        match step {
            HoldStep::Pay(d) => {
                if let Some((_, v)) = self.pay_edit.as_mut() {
                    *v = (*v + d).clamp(0, 999);
                }
            }
            HoldStep::Level(d) => {
                // 0x5B1600 returns at once without an open card (`+0x2DCC`)
                if self.card_sel_active() {
                    if let Some(c) = self.ord.sel.as_mut() {
                        if self.level_bound {
                            c.level_step(d);
                        } else {
                            c.level_step_unbounded(d);
                        }
                    }
                }
            }
        }
    }

    /// Whether a press on the lawyer page's map is dragging the Employ Police rectangle: `CityPlan_area_drag`
    /// 0x4ED310 sets the mouse-capture flag `DAT_007B3B7C` while it runs, and the organiser's hit test 0x58EFD0
    /// (0x58F02E) then requests no tooltip. The caller adds "left button held" (`law.drag` stays set after a
    /// release elsewhere).
    pub fn map_dragging(&self) -> bool {
        self.law.drag.is_some() && self.law_police_map()
    }

    /// The cursor id at frame (x, y): `Organiser_cursor` 0x5FF080, the arrow over a button zone, else the "no" arrow
    /// (cursor.rs).
    pub fn cursor(&self, x: i32, y: i32) -> i32 {
        // The team editor is a separate window, not a page button (0x5FAAF0).
        let edit = self.team_drawn.as_ref().or(self.team.as_ref());
        let (vx, vy) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        let on_name = matches!(self.page, Page::Lieutenants | Page::Recruit)
            && !self.modal_blocks(x, y) && edit.is_some_and(|e| e.hit(vx, vy));
        if on_name {
            // Edit box cursor slot 0x7805D0 dispatches to Window_cursor, zone 9.
            return crate::cursor::window(9, false, false);
        }
        crate::cursor::organiser(self.mouse_hit(x, y).is_some())
    }

    /// The button under (x, y) (frame coordinates; the buttons are kept in virtual ones in 640 mode).
    /// `Organiser_open` 0x5FD740: the organiser opens on the newspaper, pages (0xB, 0xB) (`Organiser_set_pages`).
    pub fn open() -> Organiser {
        Organiser { page: Page::News, ..Organiser::new() }
    }

    /// Headless scripts (playscript.rs status line): the job card's last message.
    pub fn order_message(&self) -> &str {
        &self.ord.msg
    }

    /// Headless scripts (playscript.rs `buttons` / `press`): the clickable areas of the last frame, centre in frame
    /// pixels (at 640 mapped from the virtual 800 coordinates the buttons are kept in; run 34 AD: `press` clicked
    /// the virtual point), size virtual.
    /// The tooltip zones of the last draw (playscript `tipzones`): (x, y, w, h) in drawing coordinates, tooltip id.
    pub fn tip_zones(&self) -> Vec<((i32, i32, i32, i32), u16)> {
        self.acc.tips.iter().map(|t| (t.r, t.id)).collect()
    }

    /// The middle of every button of the last frame, in frame pixels.
    #[cfg(test)]
    pub(crate) fn button_centres(&self) -> Vec<(i32, i32)> {
        let at = |x: i32, y: i32| if self.small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        self.buttons.iter().map(|&(x, y, w, h, _)| at(x + w / 2, y + h / 2)).collect()
    }

    pub fn button_list(&self) -> Vec<String> {
        let at = |x: i32, y: i32| if self.small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        self.buttons
            .iter()
            .map(|&(x, y, w, h, b)| {
                let (cx, cy) = at(x + w / 2, y + h / 2);
                format!("{cx},{cy} {w}x{h} {b:?}")
            })
            .collect()
    }

    /// GU47: frame point (x, y) is on the book's icon.
    pub(crate) fn on_book(&self, x: i32, y: i32) -> bool {
        self.book_at.is_some_and(|r| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3)
    }

    #[cfg(test)]
    pub(crate) fn has_button_at(&self, x: i32, y: i32) -> bool {
        self.hit(x, y).is_some()
    }

    fn hit(&self, x: i32, y: i32) -> Option<Btn> {
        let px = (x, y);
        let (x, y) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        let on = |&&(bx, by, bw, bh, b): &&(i32, i32, i32, i32, Btn)| x >= bx && y >= by && x < bx + bw && y < by + bh && self.pic_pixel(b, px.0, px.1);
        let first = self.buttons.iter().rev().find(on).map(|b| b.4);
        // `Organiser_hit_regions` 0x58F100 tests the streets button (`+0x13C8 + 0x15E`), then Help (`+0x16C`), before
        // any page record, so a page button drawn over them (the lieutenant map's overlay group at 640) does not win.
        // A message box is a window in front of the organiser and keeps the mouse.
        if matches!(first, None | Some(Btn::BoxBtn(..) | Btn::BoxClose(_) | Btn::BoxFrame(_))) {
            return first;
        }
        [Btn::HitStreets, Btn::Help].into_iter().find(|&top| self.buttons.iter().rev().filter(|b| b.4 == top).any(|b| on(&b))).or(first)
    }

    /// 0x6A1420 for a Resources picture or market item, (x, y) in frame pixels: the mouse over a set pixel of the record's frame (the 1-bit mask at frame
    /// `+0x14`, rows of `(w + 7) / 8` bytes, bit 7 first: the sprite's non-transparent pixels; run 35 N4: built by
    /// `Sprite_build_masks` 0x6A10D0, which the organiser's init runs on its banks, from the locked frame surface,
    /// one bit per byte != 0, MSB first, the last byte of a row padded with 0 bits); a miss lets the hit
    /// test go on to the records below. Other buttons (and the 640 frame's pictures) keep their box.
    fn pic_pixel(&self, b: Btn, x: i32, y: i32) -> bool {
        let Some(&(_, file, fr, px, py)) = self.pic_px.iter().find(|p| p.0 == b) else { return true };
        let Some(s) = org_art::get().and_then(|oa| oa.sprite(file, fr)) else { return true };
        let (cx, cy) = (x - px - i32::from(s.x), y - py - i32::from(s.y));
        cx >= 0 && cy >= 0 && cx < i32::from(s.w) && cy < i32::from(s.h) && s.pixels[(cy * i32::from(s.w) + cx) as usize] != 0
    }

    /// Records a market item for [`Self::pic_pixel`]: 0x62B170 tests the first frame of its button record, in both
    /// frames. The weapons' boxes overlap, so the box alone gives a neighbour.
    fn item_mask(&mut self, f: &Frame, r: crate::org_rec::Pair<crate::org_rec::BtnRec>, b: Btn) {
        let (q, ox, oy) = if f.small { (r.r640, 0, 0) } else { (r.r800, self.ox, self.oy) };
        self.pic_px.push((b, q.b4, u16::from(q.sprite[0]), ox + q.x, oy + q.y));
    }

    /// Records a lit Resources picture for [`Self::pic_pixel`] (800 frame only).
    fn pic_mask(&mut self, f: &Frame, r: crate::org_rec::Pair<crate::org_rec::SprRec>, b: Btn) {
        if !f.small {
            self.pic_px.push((b, r.r800.file, u16::from(r.r800.sprite), self.ox + r.r800.x, self.oy + r.r800.y));
        }
    }

    /// Left button released (0x5E7990 with the mouse up, `DAT_007B3B70` = 0): a pressed Promote Hood / Send to
    /// Other Team still under the mouse acts now. Both first close the skill panels and the pay editor
    /// (`0x416A70` / `0x416B20` / `0x4170D0` / `0x416BF0`), then Promote Hood calls 0x5EDA60 (the Yes / No box when it
    /// costs more; here the second press confirms) and Send to Other Team `Org_give_pool_hood`.
    pub fn release(&mut self, s: &mut Session, x: i32, y: i32) -> Click {
        // Increase / Decrease Pay and the level arrows stop repeating (0x5E4500's hold gate closes with the button)
        self.hold = None;
        // the message box's answer (0x4A6060: the release on a button after a press in the box)
        if let Some(c) = self.box_release(s, x, y) {
            return c;
        }
        // rival_view.rs: nothing is dropped, painted or given
        if self.watch {
            if let (Some(_), Some(v)) = (self.ltmap.drag.take(), &mut self.ltmap.roof) {
                v.area_release();
            }
            self.ltmap.plan_area = None;
            self.res_drag = None;
            self.lt_drag = None;
            self.armed = self.armed.filter(|b| b.only_looks());
        }
        // the Rooftop window's Lieutenant's Area paint (0x755FF0)
        self.roof_release(s);
        // the City Plan windows' Lieutenant's Area paint (0x4ED4F0 flag 8, before its select-mode part)
        // 0x4EC770 updates the rectangle only over the plan. Releasing elsewhere
        // still paints the last rectangle and clears its anchor.
        let end = self.ltmap.plan_end.take();
        let (px, py) = match (end, self.hit(x, y)) {
            (_, Some(Btn::Acc(accountant::AccBtn::MapClick) | Btn::Pg(PgBtn::MapClick))) | (None, _) => (x, y),
            (Some(last), _) => last,
        };
        self.plan_area_release(s, px, py);
        // a knob drag ends with the button (`+0x4264` = 0 once `DAT_007B3B70` = 0)
        self.opts.snd.drag = None;
        // the Resources page's drop (0x62F830 in 0x5E9FD0 / 0x5EAB70; `UI_frame` ends any drag with the button)
        self.res_drop(s, x, y);
        // the Lieutenants page's person drop (ltdrag.rs)
        self.lt_drop(s, x, y);
        let Some(b) = self.armed.take() else { return Click::None };
        let (x, y) = if matches!(b, Btn::Acc(accountant::AccBtn::MapClick) | Btn::Pg(PgBtn::MapClick)) {
            (px, py)
        } else {
            (x, y)
        };
        if self.hit(x, y) != Some(b) {
            self.law.drag = None;
            return Click::None;
        }
        let pending = self.pending.take();
        if let Btn::Act(Act::Hire(to)) = b {
            if self.confirm_hire(s, to) {
                return Click::None;
            }
        }
        if !matches!(b, Btn::PromoteHood | Btn::Send(_)) {
            return self.fire(s, b, pending, x, y);
        }
        self.pay_close(s);
        match b {
            Btn::PromoteHood => {
                let Some(id) = self.sel else { return Click::None };
                self.promote_hood_ask(s, id);
            }
            Btn::Send(lt) => self.act(s, Act::Give(lt)),
            _ => {}
        }
        Click::None
    }

    /// A new order is being placed (job card mode `+0x2E34` = 1).
    fn placing_order(&self) -> bool {
        self.ord.open && self.ord.view.is_none()
    }

    fn roster_full(&self, s: &Session) -> bool {
        let g = s.world.obj(player_gang(s));
        g.child_list("t1f_a").len() + g.child_list("t1f_b").len() >= self.lt_slots.len()
    }

    fn promotion_blocked(&self, s: &Session) -> bool {
        self.promotion_limit_fix && self.roster_full(s)
    }

    /// Pool 0x5EDA60 and squad 0x5EDB40 both ask when the new demand exceeds the current one.
    /// The squad card can name a different person from the selected candidate.
    fn promote_hood_ask(&mut self, s: &mut Session, id: ObjId) {
        // Button and portrait drop meet here, before the extra pay question.
        if self.promotion_blocked(s) {
            return;
        }
        let w = &s.world;
        let demanded = w.obj(id).data.hood_base().map_or(0, |h| h.wage_demanded as i16);
        let extra = actions::demand_kept(w, id, sim::hoods::HoodClass::Lieutenant) - demanded;
        if extra > 0 {
            // The promote-cost confirmation, with the surname and the weekly amount (surname vt
            // +0x74(0xF), the difference), Yes / No at the `+0x13CC +0x8B2` width
            let last = crate::names::first_last(w, id).map_or_else(|| short(w, id), |(_, l)| l.to_string());
            let text = format!("Promoting {last} will cost an extra ${extra} each week. Sure you want to do this?");
            self.open_box(confirm::Ask::Act(Act::Promote, Some(id)), text, confirm::W_QUIT, 4, None);
        } else {
            self.act_on(s, Act::Promote, id);
        }
    }

    /// The move button of the swap mode (`+0x145C`, 0x5E6C20): there with a target lieutenant other than the card's
    /// whose squad is not full (slot `+0x164` != 9), for a selected hood of the card's squad.
    /// Without [`Self::swap_fix`] never: the original's button is always state 2 (it needs right page `+0x118` = 3,
    /// which nothing sets).
    fn move_btn(&self, s: &Session, card: ObjId) -> Option<Btn> {
        if !self.swap_fix {
            return None;
        }
        let to = self.swap_to.filter(|&l| self.swap && l != card && !squad_full(&s.world, l))?;
        let id = self.sel?;
        let o = s.world.obj(id);
        (o.class == Class::Hood && o.owner.map(|x| x.0) == Some(card)).then_some(Btn::MoveHood(to))
    }

    /// The offer `+0x4138` of a Lieutenants-page editor whose Increase / Decrease are live: the card's (zones
    /// 0xA0 / 0xA1, 0x5E6C20 with no record check) or the squad hood's when his record is the shown one (0xA2 /
    /// 0xA3 need the shown record's flag `+0x30`).
    #[cfg(test)]
    fn left_offer(&self, s: &Session) -> Option<i32> {
        let (e, v) = self.pay_edit?;
        let live = if self.pay_squad { self.sel == Some(e) } else { self.card_lt(s) == Some(e) };
        live.then_some(v)
    }

    /// A Recruit hire of the selected candidate without the button (a dropped candidate, ltdrag.rs): the button's
    /// Yes / No box ([`Self::hire_ask`]) or the hire at once.
    fn hire_go(&mut self, s: &mut Session, to: Hire) {
        if !self.confirm_hire(s, to) {
            self.act(s, Act::Hire(to));
        }
    }

    /// Button release (0x5E8140) and drop (0x5E6C20) clear the card with 0x4171A0.
    /// Keep the target in the question so Yes can hire it. No leaves no card selected.
    fn confirm_hire(&mut self, s: &Session, to: Hire) -> bool {
        let Some(ask) = self.hire_ask(s, to) else { return false };
        let candidate = self.sel.take();
        self.rec_pay = false;
        self.open_box(confirm::Ask::Act(Act::Hire(to), candidate), ask, confirm::W_QUIT, 4, None);
        true
    }

    /// The Yes / No question of a Recruit hire button (0x9D `Org_recruit_btn_new_lt` 0x5EDC40, 0x9F
    /// `Org_recruit_btn_team` 0x5EDE80, 0x9B `Org_recruit_btn_pool` 0x5EE040; box at the `+0x8B2` rect, Yes runs
    /// 0x680DC0 / 0x6808C0 / 0x6813A0 via `+0x14BC`): an accountant (0x1A) / lawyer (0x1B) when the gang has one
    /// (`+0x488` / `+0x48C`), on all three buttons; a hood (0x1D) as New Lieutenant always (the literal "$50" text:
    /// 0x680E40 takes no cash; `Gang_add_member` 0x6D8D10 sets his wage with class 0x1F, base 100 instead of 50).
    /// The original's three buttons do nothing for other classes, and neither does the port's `act`: 0x1C / 0x1F
    /// candidates do reach `+0x27C` (Recruit list 0xF holds the rival HQs' 0x1C / 0x1D / 0x1F people, and the
    /// person form of the Recruit order adds any target that agrees), only Hire All (0x681980) takes them.
    fn hire_ask(&self, s: &Session, to: Hire) -> Option<&'static str> {
        let id = self.sel?;
        let go = s.world.obj(player_gang(s));
        match s.world.obj(id).class {
            Class::T1A if !go.child_list("t1a").is_empty() => crate::org_art::exe_text_at(0x7A_55C0, 128),
            Class::T1B if !go.child_list("t1b").is_empty() => crate::org_art::exe_text_at(0x7A_55F8, 128),
            Class::Hood if to == Hire::Lieutenant => crate::org_art::exe_text_at(0x7A_557C, 128),
            _ => None,
        }
    }

    /// Draws the mode group `+0x828` (file 16, (326, 409)) and pushes its items as buttons (disabled ones not).
    fn mode_group(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(top)) = (org_art::get(), crate::org_rec::res_top()) else { return };
        let states = self.mode_states(s);
        let boxes = crate::org_rec::draw_group(f, oa, &top.mode, &states, self.ox, self.oy);
        self.mode_boxes = boxes.clone();
        for (k, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            if states.get(k) != Some(&2) {
                self.buttons.push((x, y, bw, bh, Btn::Mode(k as u8)));
            }
        }
    }

    /// A candidate of the Recruit page (gang `+0x27C`, found by Recruit orders).
    fn is_candidate(&self, s: &Session, id: ObjId) -> bool {
        !s.world.is_removed(id) && s.world.obj(player_gang(s)).child_list("any").contains(&id)
    }

    /// The person a lieutenant card / squad hood card button at (x, y) (virtual coordinates) acts on.
    fn card_target(&self, x: i32, y: i32) -> Option<ObjId> {
        self.card_tgt.iter().rev().find(|&&(bx, by, bw, bh, _)| x >= bx && y >= by && x < bx + bw && y < by + bh).map(|t| t.4)
    }

    /// [`Self::act`] on `id`. On the Recruit page the selected candidate (`+0x3648` / `+0x3700`) stays selected: the
    /// left page's actions (0x5E5E70 / 0x5E6C20 and their Yes callbacks, which end in `Org_lt_slots_build` 0x5FF5E0)
    /// do not touch it.
    fn act_on(&mut self, s: &mut Session, a: Act, id: ObjId) {
        let keep = self.sel.filter(|&c| self.page == Page::Recruit && self.is_candidate(s, c));
        self.sel = Some(id);
        self.act(s, a);
        if self.page == Page::Recruit {
            self.sel = keep.filter(|&c| self.is_candidate(s, c));
        }
    }

    /// 0x416EB0 on right page 6 (the Recruit page; run 78 h): the selected candidate goes (`+0x3648 + 0x34·i` = 0,
    /// `+0x3700` = 0) with his Pay Demand panel (`+0x3658`, `+0x1485`), and report tab 5 is released (`+0x14CC` =
    /// -1) while the page stays.
    fn rec_release_tab(&mut self, s: &Session) {
        if self.page != Page::Recruit {
            return;
        }
        if self.sel.is_some_and(|c| self.is_candidate(s, c)) {
            self.sel = None;
        }
        self.rec_pay = false;
        self.rec_tab_off = true;
    }

    /// The slot `+0x13C` of the card's lieutenant: his place in [`reports::lt_slots`] (0 without one).
    fn slot_ix(&self, s: &Session) -> usize {
        self.card_lt(s).map_or(0, |l| self.slot_of(s, l))
    }

    /// The slot of lieutenant `lt` (0 when he has none).
    fn slot_of(&self, s: &Session, lt: ObjId) -> usize {
        reports::lt_slots(&s.world, player_gang(s)).iter().position(|&x| x == lt).unwrap_or(0).min(7)
    }

    /// The slot's skills flag `+0x32` off, and with it the button `+0x1453` up unless disabled (2).
    fn slot_skills_off(&mut self, ix: usize) {
        if self.lt_slots[ix].skills {
            self.lt_slots[ix].skills = false;
            if self.skills_btn != 2 {
                self.skills_btn = 0;
            }
        }
    }

    /// `Org_lt_show_squad` 0x417780(1) on the shown slot: 0x416EB0, the shown record's hood card and the skills
    /// panel off, the squad panel on.
    fn show_squad(&mut self, s: &Session) {
        self.rec_release_tab(s);
        let ix = self.slot_ix(s);
        let sl = &mut self.lt_slots[ix];
        sl.card[sl.shown] = false;
        self.slot_skills_off(ix);
        self.lt_slots[ix].squad = true;
    }

    /// `Org_lt_show_skills` 0x417390(1): (0x416EB0 except on right page 6, where it would release report tab 5) the
    /// shown record's hood card and the squad panel off; the skills panel on with the button pressed, or for an
    /// empty slot (`+0x158` = 0) only the button disabled (2).
    fn show_skills(&mut self, s: &Session) {
        if self.page != Page::Recruit {
            self.rec_release_tab(s);
        }
        let ix = self.slot_ix(s);
        let has_lt = self.card_lt(s).is_some();
        let sl = &mut self.lt_slots[ix];
        sl.card[sl.shown] = false;
        sl.squad = false;
        if has_lt {
            sl.skills = true;
            self.skills_btn = 1;
        } else {
            self.skills_btn = 2;
        }
    }

    /// `Org_lt_show_member` 0x417AF0(1): 0x416EB0, the skills and squad panels off, the shown record's hood card on.
    fn show_member(&mut self, s: &Session) {
        self.rec_release_tab(s);
        let ix = self.slot_ix(s);
        self.slot_skills_off(ix);
        let sl = &mut self.lt_slots[ix];
        sl.squad = false;
        sl.card[sl.shown] = true;
    }

    /// `Org_lt_close_panels` 0x416C90(1) on slot `ix` (a lieutenant tab with report tab 5 released, the lieutenant
    /// actions before their slot rebuild): the pay editors (the caller's), the shown record's hood card, the squad
    /// and skills panels off, then 0x416EB0 (and the tab group `+0x660`'s redraw 0x62A530).
    fn close_panels(&mut self, s: &Session, ix: usize) {
        let sl = &mut self.lt_slots[ix];
        sl.card[sl.shown] = false;
        sl.squad = false;
        self.slot_skills_off(ix);
        self.rec_release_tab(s);
    }

    /// Run 78 j: 0x600EF0, `Organiser_set_pages` entering left page 3: the button states `+0x1450..` cleared; without
    /// the job card (`+0x2DCC`) the squad panel (0x417780(1), skills flag off) or, in the skills mode `+0x45F9`, the
    /// slot's skills flag on with the button pressed (its squad flag and hood card stay as they were, drawn over
    /// it); with the job card the hood card when the card has a person `+0x2E2C` (0x417AF0(1), the shown record's),
    /// else the skills panel (0x417390(1)).
    fn lt_entry_panels(&mut self, s: &Session) {
        self.skills_btn = 0;
        let ix = self.slot_ix(s);
        if !self.ord.open {
            if self.skills {
                self.skills_btn = 1;
                self.lt_slots[ix].skills = true;
                // GU28: a squad flag (or hood card) left by a tab with report tab 5 on is drawn over the skills panel
                // while the skills button is pressed
                if self.slot_fix {
                    let sl = &mut self.lt_slots[ix];
                    sl.squad = false;
                    sl.card[sl.shown] = false;
                }
            } else {
                self.show_squad(s);
                self.lt_slots[ix].skills = false;
            }
        } else if self.ord.person.is_some() {
            self.show_member(s);
        } else {
            self.show_skills(s);
        }
    }

    /// `Org_lt_slots_build` 0x5FF5E0: every slot's shown record back to 0; the flags stay.
    fn slots_rebuilt(&mut self) {
        for sl in &mut self.lt_slots {
            sl.shown = 0;
        }
    }

    /// The squad hood whose card the shown slot shows: its shown record's hood when that record's flag `+0x20` is set.
    fn shown_card(&self, s: &Session) -> Option<ObjId> {
        let lt = self.card_lt(s)?;
        self.shown_hood(s, lt)
    }

    /// Tests: the hood card of squad hood `h` on (his row as the shown record, 0x417AF0(1)).
    #[cfg(test)]
    fn show_card_of(&mut self, s: &Session, h: ObjId) {
        let lt = self.card_lt(s).expect("no lieutenant");
        let k = squad_rows(&s.world, lt).iter().position(|&x| x == h).expect("a squad row");
        let ix = self.slot_of(s, lt);
        self.lt_slots[ix].shown = k;
        self.show_member(s);
    }

    fn after_removal(&mut self, id: ObjId) {
        if self.sel == Some(id) {
            self.sel = None;
        }
        // run 78 l: a leaving card lieutenant stays in `lt` until [`Self::lt_sync`] puts the one now in his slot
        // `+0x13C` there (0x5FF5E0 + 0x686D80)
        if self.group == Group::Squad(id) {
            self.group = Group::Pool;
        }
    }

    /// A frame-pixel width (text) in virtual coordinates.
    fn vw(&self, w: i32) -> i32 {
        if self.small { Frame::unmap(w, 0).0 } else { w }
    }

    fn button(&mut self, f: &mut Frame, art: &Art, x: i32, y: i32, label: &str, active: bool, what: Btn) -> i32 {
        let w = self.vw(Frame::text_width(art, label)) + 14;
        f.fill(x, y, w, 18, if active { 0xE8D8A8 } else { 0x988058 });
        f.rect(x, y, w, 18, 0x604020);
        f.text(art, x + 7, y + 3, label);
        self.buttons.push((x, y, w, 18, what));
        w
    }

    /// A clickable text row (highlighted when selected), in the people-list record colour (org_art::ink::LIST).
    fn row(&mut self, f: &mut Frame, art: &Art, x: i32, y: i32, w: i32, text: &str, active: bool, what: Btn) {
        if active {
            f.fill(x - 2, y - 1, w, ROW, 0xE8D8A8);
        }
        let prev = art.ink.get();
        if let Some(oa) = org_art::get() {
            art.ink.set(Some(oa.ink(org_art::ink::LIST)));
        }
        f.text(art, x, y, text);
        art.ink.set(prev);
        self.buttons.push((x - 2, y - 1, w, ROW, what));
    }

    /// Draws the organiser. Its texts use the organiser font `+0x45F4` (`Interface/<set>/Font.spr`, 0x5FC8F0): the
    /// 800 file at 800 / 1024; at 640 the 640 file, which is `TextFont.spr` itself.
    /// The 800x600 area of the book in the frame of the last draw (x, y, w, h); none in the 640 mode (the 640 set
    /// fills the frame). Run 79 a: the Fan window shows only this area while the organiser is open (edition.rs
    /// `organiser_view`).
    pub fn view_rect(&self) -> Option<(i32, i32, i32, i32)> {
        (!self.small).then_some((self.ox, self.oy, 800, 600))
    }

    /// Headless `--bench-switch` (main.rs, run 80 b): the page tab `p` pressed.
    pub fn bench_switch(&mut self, s: &mut Session, p: Page) {
        self.fire_btn(s, Btn::Page(p), None, 0, 0);
    }

    /// The organiser fields the open job card writes through to (the original keeps them in the organiser record,
    /// so they outlive the card): Adjust protection's level `+0x313C`, Set up business's front `+0x3158` /
    /// `+0x315C` and front bit `+0x34CA`, the price `+0x3144`, the selectable grid `+0x2E08`.
    pub(super) fn keep_card_fields(&mut self) {
        // `+0x313C` follows the open Adjust protection card (its open and arrows write the organiser field itself)
        if let Some(c) = self.ord.sel.as_ref().filter(|c| c.mode == cardsel::Mode::Protection) {
            self.prot_level = c.level;
        }
        if let Some(b) = self.ord.sel.as_ref().and_then(|c| c.biz.as_ref()) {
            self.biz_front = b.front;
        }
        if let Some(c) = self.ord.sel.as_ref() {
            self.card_price = c.price;
            self.card_recruit = c.recruit;
            self.card_grid = Some(c.layer1.clone());
            if let Some(b) = c.biz.as_ref() {
                self.biz_front_bit = b.front_bit;
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        // 0x5E6C20's per-frame order category rule (it may call set_pages(0, 2) itself)
        self.lt_cat_update(s);
        // a set_pages call outside a button (Space, main.rs) runs its tail here
        self.lt_pages_tail(s);
        // `Organiser_ctor` 0x5FC220 → 0x5FC8F0 → 0x5A9CE0 → 0x5AB500: the job card's target lists of this visit
        self.targets_for(s);
        // 0x5FD8A0's `Clip_build` 0x4FE1A0: the clipboard's lists of this visit (run 78 g)
        self.clip.visit_start(s);
        self.open_cards(s);
        self.keep_card_fields();
        // `Organiser_open_headers` 0x5FD8A0 -> `Graph_prepare` 0x440390 (confirm.rs)
        self.graph_for(s);
        art.use_org_font.set(f.w != 640);
        art.use_compact_font.set(f.w == 640);
        // Text records' fg (org_art::ink): the page default is TEXT; every text whose original record has another
        // fg is drawn with its record's own (`TextRec::ink`, rows LIST). Audited per `Org_text_new` call site in
        // run 51 f (`org_art::tests::default_ink_records_are_text`).
        art.ink.set(org_art::get().map(|oa| oa.ink(org_art::ink::TEXT)));
        // the tooltip zones of the records the pages draw (org_rec::tips_begin) and the lieutenant tab texts
        crate::org_rec::tips_begin();
        self.draw_pages(f, art, s);
        // the empty corner opposite the Help button, under every window over the organiser
        let was = std::mem::replace(&mut f.small, self.small);
        let shown = self.book && !self.watch && org_art::get().is_some();
        self.book_at = shown.then(|| crate::black_book::draw_icon(f, self.ox, self.oy));
        f.small = was;
        self.acc.tips = crate::org_rec::tips_end();
        self.acc.tip_texts = crate::org_rec::tip_texts_take();
        self.acc.lt_texts = lt_tab_texts(s);
        art.ink.set(None);
        art.use_org_font.set(false);
        art.use_compact_font.set(false);
        // the windows the map windows opened over the organiser, in the city's font (mapwins.rs)
        self.wins_draw(f, art, s);
        // the message box, opened last, over everything (confirm.rs)
        self.box_draw(f, art);
    }

    // Both book banks have a second frame. Light the office on hover and
    // through the press that opens the confirmation, without moving its hit box.
    fn streets_state(&self, art: &Art) -> u8 {
        u8::from(art.print_ui && (self.streets_hover || self.flow.leave == 4))
    }

    fn draw_pages(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        self.buttons.clear();
        self.team_card = None;
        self.team_drawn = None;
        self.pic_px.clear();
        self.lt_drag_src.clear();
        self.lt_tab_boxes.clear();
        self.mode_boxes.clear();
        self.key_tabs.clear();
        self.list_acts.clear();
        self.card_tgt.clear();
        // The selection may have left the world (killed, converted).
        if self.sel.is_some_and(|id| s.world.is_removed(id)) {
            self.sel = None;
        }
        // run 78 l: a card lieutenant who left: the one in his slot `+0x13C` now
        self.lt_sync(s);
        if let Group::Squad(l) = self.group {
            if s.world.is_removed(l) {
                self.group = Group::Pool;
            }
        }
        // At 640×480 the 640 set (org_art.rs): everything below is laid out in 800×600 virtual coordinates.
        self.small = org_art::select(f.w, f.h);
        f.small = self.small;
        if let Some(oa) = org_art::get() {
            // The book and its tabs (Organiser_draw 0x46FAD0; the 800×600 layout centred).
            self.ox = if self.small { 0 } else { (f.w - 800) / 2 };
            self.oy = if self.small { 0 } else { (f.h - 600) / 2 };
            let (ox, oy) = (self.ox, self.oy);
            // The right column starts clear of the binder rings (x 375..432; at 420 "Click a person." was under them).
            (self.l, self.t, self.cw, self.r, self.bottom, self.right_edge) = (ox + 64, oy + 60, 160, ox + 440, oy + 548, ox + 740);
            f.fill(0, 0, f.w, f.h, 0);
            // Only the legacy 1024×768 composite includes the book; a fitted pack desk leaves room for it.
            if !oa.desk(f) {
                oa.book(f, ox, oy);
            }
            self.page_art(f, oa, s);
            // Nav tabs: left strip (file 0) at (51, 0), right strip (file 2) at (408, 0) - the 800 set's records.
            // At 640 the record and the coordinate list (list 4) give the 640 positions: the right strip's record is
            // (327, 0) and the tab offsets (0, 68, 136, 204) with y 2, so the fourth right tab is (531, 2) - measured
            // on the original's own Options page at 640 (sprite 4 of the 640 bank there, a 1.000 template match).
            // With the 800 constants mapped down (map(408 + 255) = 530, y 0) the whole tile differed (2,316 pixels).
            let small = f.small;
            for (side, file, x0) in [(0u8, org_art::file::LT_LEFT, 51), (1, org_art::file::LT_RIGHT, 408)] {
                let common = crate::org_rec::common();
                let group = common.map(|c| if side == 0 { &c.nav_left } else { &c.nav_right });
                // the strip's origin in *frame* pixels: the 640 record's own, or the 800 constants (virtual)
                let (fx, fy) = match (&group, small) {
                    (Some(g), true) => (g.rec.r640.x, g.rec.r640.y),
                    _ => (ox + x0, oy),
                };
                let at = |off: (i32, i32), small: bool| if small { (fx + off.0, fy + off.1) } else { (ox + x0 + off.0, oy + off.1) };
                if small {
                    f.small = false;
                }
                oa.draw(f, file, 0, fx, fy);
                if small {
                    f.small = true;
                }
                let mut boxes = Vec::new();
                for i in 0..4u8 {
                    let k = side * 4 + i;
                    let off = match (&group, small) {
                        (Some(g), true) => g.items.r640.get(i as usize).copied().unwrap_or((org_art::NAV_X[i as usize], 0)),
                        (Some(g), false) => g.items.r800.get(i as usize).copied().unwrap_or((org_art::NAV_X[i as usize], 0)),
                        _ => (org_art::NAV_X[i as usize], 0),
                    };
                    let (px, py) = at(off, small);
                    // The current page's tab is drawn pressed (sprite 1 + i).
                    if NAV[k as usize] == Some(self.page) {
                        if small {
                            f.small = false;
                        }
                        oa.draw(f, file, u16::from(i) + 1, px, py);
                        if small {
                            f.small = true;
                        }
                    }
                    let (bx, by, bw, bh) = match oa.sprite(file, u16::from(i) + 1) {
                        Some(sp) => {
                            let (x0_, y0_) = (px + i32::from(sp.x), py + i32::from(sp.y));
                            if small {
                                let (vx, vy) = Frame::unmap(x0_, y0_);
                                (vx, vy, Frame::unmap(i32::from(sp.w), 0).0, Frame::unmap(0, i32::from(sp.h)).1)
                            } else {
                                (x0_, y0_, i32::from(sp.w), i32::from(sp.h))
                            }
                        }
                        None => (px, py, 84, 49),
                    };
                    self.buttons.push((bx, by, bw, bh, Btn::Nav(k)));
                    boxes.push((bx, by, bw, bh));
                }
                // their tooltips 100.. / 104.. (the nav group records, list 4: below the strip)
                if let Some(c) = crate::org_rec::common() {
                    crate::org_rec::tip_group(f, oa, if side == 0 { &c.nav_left } else { &c.nav_right }, &boxes, ox, oy);
                }
            }
            // The streets button (common record +0x15E: (747, 555), file 2 sprite 123, zone 400) and Help (+0x16C:
            // (748, 0), file 2 #121, zone 0x1B6), drawn by every page (e.g. 0x46FD00) in state 0 with their tooltips
            // 109 / 108.
            match crate::org_rec::common() {
                Some(c) => {
                    let (bx, by, bw, bh) = crate::org_rec::draw_btn_b4(f, oa, c.streets, self.streets_state(art), ox, oy);
                    self.buttons.push((bx, by, bw, bh, Btn::HitStreets));
                    // `Organiser_hit_button` 0x62A6C0 -> 0x6A1420: only an opaque pixel of the button's first face
                    // answers, in both sets (the Newspaper draws its own button over this one and keeps its box)
                    if self.page != Page::News {
                        self.item_mask(f, c.streets, Btn::HitStreets);
                    }
                    let (bx, by, bw, bh) = crate::org_rec::draw_btn_b4(f, oa, c.help, 0, ox, oy);
                    self.buttons.push((bx, by, bw, bh, Btn::Help));
                }
                None => {
                    let face = 123 + u16::from(self.streets_state(art));
                    let (bx, by, bw, bh) = oa.draw_keyed(f, org_art::file::LT_RIGHT, face, 123, ox + 747, oy + 555, &oa.rgb);
                    self.buttons.push((bx, by, bw, bh, Btn::HitStreets));
                }
            }
            // No front-end Recruit / Resources buttons (they showed through under the Graphs legend, the Recruit
            // page's right page and the newspaper, and the order verbs column covered the Recruit one): the original
            // opens Recruit from the report tab 5 (reports.rs, `RepBtn::Tab(5)`) and Resources from the Vehicles /
            // Weapons items of the mode group `+0x828` (`mode_click`) or the lawyer's Vehicles button.
            // The page clip spans the whole book across (run 35 Y: from x 40 it cut the lieutenant tabs `+0x660`,
            // which stick out of the left page at x 15..55, to a red sliver beside the card; owner report 2026-11-02).
            // The Newspaper and Gangs pages draw to the book's bottom edge: the Newspaper's page-bottom sprite
            // (NewsScreen1 #11 at (57, 575), 25 pixels tall) and the Gangs page's card/list bottom (its frame showed
            // 8,411 + 5,721 differing pixels in the last 23 rows). The other pages' own artwork ends at 577, where
            // the measured clip 529 (48 .. 577) stops their overdraw. Measured: News 29,958 -> 12,444 and Gangs
            // 98,022 -> 29,531 (then 15,000 more with the panel, see the next commit); other pages' counts unchanged.
            let page_h = if matches!(self.page, Page::News | Page::Gangs) { 600 - 48 } else { PAGE_ART_H };
            f.set_clip(ox, oy + 48, ox + 800, oy + 48 + page_h);
        } else {
            (self.l, self.t, self.cw) = (16, 44, (f.w - 40) / 3);
            (self.r, self.bottom, self.right_edge) = (16 + 2 * (self.cw + 8), f.h - 34, f.w - 14);
            f.fill(0, 0, f.w, f.h, 0xB8A070);
            f.rect(4, 4, f.w - 8, f.h - 8, 0x604020);
            let mut x = 12;
            for &(p, label) in PAGES.iter() {
                x += self.button(f, art, x, 12, label, p == self.page, Btn::Page(p)) + 6;
            }
            let label = formats::tables::ui_text::tip(109);
            let hw = Frame::text_width(art, label) + 14;
            self.button(f, art, f.w - hw - 12, f.h - 30, label, false, Btn::HitStreets);
            f.text(art, 16, f.h - 26, &self.msg);
            f.set_clip(10, 36, f.w - 10, f.h - 34);
        }
        match self.page {
            Page::Lieutenants => {
                self.lieutenants(f, art, s);
                // the team name box, a window over the whole page (over the job card too; teamname.rs)
                self.team_draw_shown(f, art, s);
                // the dragged person at the mouse (ltdrag.rs)
                self.draw_lt_drag(f, s);
            }
            Page::Recruit => {
                self.recruit(f, art, s);
                self.team_draw_shown(f, art, s);
                // the dragged candidate at the mouse (ltdrag.rs, item 6)
                self.draw_lt_drag(f, s);
            }
            Page::Accountant => {
                self.accountant(f, art, s);
                self.survey_draw(f, art, s);
            }
            Page::Gangs => self.gangs(f, art, s),
            Page::Lawyer => self.lawyer(f, art, s),
            Page::Resources => {
                self.resources(f, art, s);
                // the dragged item at the mouse (0x62F470, before the cursor)
                self.draw_drag(f);
            }
            Page::News => self.newspaper(f, art, s),
            Page::Graphs => self.graphs(f, art, s),
            Page::Maps => self.city_maps(f, art, s),
            Page::Options => self.options(f, art, s),
        }
        // the map windows not drawn in this frame close (ltmap.rs)
        self.map_frame_end();
        // The book has no status line: the line at the left page's bottom edge was the port's own front end, not
        // the original's (0x46FD00 draws no record there; TODO(verify) whether any original routine shows these
        // confirmations elsewhere). `self.msg` ("Explosives given.",
        // "... hired for $...", "Order given.", "Saved ...") is kept for the tests (failures also go to stderr) and drawn only
        // by the plain front end above (no organiser art). Owner play-test 2026-12-20 22:59: the line lay over the
        // book's bottom edge on the Resources page.
        f.reset_clip();
        f.small = false;
    }

    /// The static art of a page (the unconditional records of the page draw functions of 0x46FAD0).
    fn page_art(&mut self, f: &mut Frame, oa: &org_art::OrgArt, _s: &Session) {
        use org_art::file::*;
        let (ox, oy) = (self.ox, self.oy);
        let d = |f: &mut Frame, file: u8, i: u16, x: i32, y: i32| oa.draw(f, file, i, ox + x, oy + y);
        // Left page background (record +0x10: (55, 48), file 1 sprite 0) and right page (409, 48), file 3 sprite 0.
        if matches!(self.page, Page::News | Page::Graphs | Page::Maps | Page::Options) {
            // Full-spread pages draw their own art (pages.rs).
            return;
        }
        d(f, LT_LEFT1, 0, 55, 48);
        // The right page's paper sprite is drawn by the pages whose own draw counts on it. Measured on the original's
        // own Resources page (hooks on the record draws 0x629820 / 0x629870 / 0x629B10 and the blits): its draw list
        // has no (409, 48) file 3 sprite 0, so the right page keeps the book picture (the printed page of
        // Newspaper.bmp) and the page's panels are the only thing over it. The port painted the paper there and lost
        // 158,302 pixels of the printed page.
        // Independent mode has no printed page in its book picture: the pack's book keeps only faint newsprint at
        // the outer edges (for the News page), which read as a smudge on Resources (feedback 2026-12-23). Its
        // Resources page lays the plain paper sheet instead.
        let independent = org_art::game_dir().is_some_and(|g| g.is_independent());
        if !matches!(self.page, Page::Resources) || independent {
            d(f, LT_RIGHT1, 0, 409, 48);
        }
        match self.page {
            // Lawyer: the card is `staff_card`, the rest lawyer.rs (lawyer()).
            Page::Lawyer => {}
            // Accountant: the card is `staff_card` (accountant()).
            Page::Accountant => {}
            Page::Resources => {
                // 0x4766B0 left: weapons panel (0x1400+0 (56, 212), file 17 #12) or vehicles (+0xEC (57, 211) #14);
                // 0x4772B0 right: the stock (0x1404+6 (503, 64) #12) / the vehicles (+0x1EC (468, 68) #15).
                d(f, LT_LEFT1, 1, 43, 69);
            }
            _ => {}
        }
    }

    /// A scrolled list of people in a column; returns nothing (rows are buttons).
    fn people_list(&mut self, f: &mut Frame, art: &Art, w: &World, ids: &[ObjId], x: i32, y0: i32, cw: i32) {
        let rows = ((self.bottom - 26 - y0) / ROW).max(1);
        let max = (ids.len() as i32 - rows).max(0);
        self.scroll = self.scroll.min(max);
        for (k, &id) in ids.iter().skip(self.scroll as usize).take(rows as usize).enumerate() {
            let t = format!("{} {}", short(w, id), pay_text(w, id));
            self.row(f, art, x, y0 + ROW * k as i32, cw, &t, self.sel == Some(id), Btn::Person(id));
        }
        if ids.len() as i32 > rows {
            let y = self.bottom - 12;
            f.text(art, x, y + 3, &format!("{}-{} of {}", self.scroll + 1, (self.scroll + rows).min(ids.len() as i32), ids.len()));
            let bx = x + cw - 110;
            self.button(f, art, bx, y, "Up", false, Btn::Scroll(-rows));
            self.button(f, art, bx + 40, y, "Down", false, Btn::Scroll(rows));
        }
    }

    /// The selected person's details and the action buttons that apply to him.
    fn details(&mut self, f: &mut Frame, art: &Art, s: &Session, x: i32, y0: i32) {
        let w = &s.world;
        let Some(id) = self.sel else {
            f.text(art, x, y0, "Click a person.");
            return;
        };
        let g = player_gang(s);
        let mut y = y0;
        let mut line = |f: &mut Frame, t: &str| {
            f.text(art, x, y, t);
            y += ROW;
        };
        // The person's portrait at the top right of the column (front-end placement; the original's cards put it
        // at (59, 73) of the left page).
        if let Some(oa) = org_art::get() {
            if !matches!(self.page, Page::Lawyer | Page::Accountant) {
                self.faces.draw(f, &oa.rgb, w, id, x + 236, y0);
            }
        }
        line(f, &short(w, id));
        if let Some(ws) = sim::hoods::wage_state(w, id) {
            line(f, &format!("pay ${}  asks ${}", ws.paid, ws.demanded));
            line(f, &format!("loyalty {}", ws.loyalty));
        }
        if let Some((_, a)) = sim::hoods::abilities(w, id) {
            line(f, &format!("intelligence {}", a.intelligence));
            line(f, &format!("average {}  best {}", a.average(), a.highest()));
            if let Some(sk) = a.skills {
                // Slot order arson, fists, driving, business, stealth, explosives, intimidation, firearms, knives,
                // organisation (BUGS.md G1).
                let names: [&str; 10] = ["arson", "fists", "driving", "business", "stealth", "explosives", "intimidation", "firearms", "knives", "organisation"];
                for pair in names.iter().zip(sk).collect::<Vec<_>>().chunks(2) {
                    let t: Vec<String> = pair.iter().map(|(n, v)| format!("{n} {v}")).collect();
                    line(f, &t.join("   "));
                }
            }
        }
        let o = w.obj(id);
        if o.class == Class::T1F {
            let n = ["hoods", "hoods_a", "hoods_b", "type1c"].iter().map(|l| o.child_list(l).len()).sum::<usize>();
            line(f, &format!("squad {n}"));
        }
        y += 6;
        let member = actions::gang_of(w, id) == Some(g);
        let candidate = w.obj(g).child_list("any").contains(&id);
        let mut bx = x;
        let mut by = y;
        let mut put = |me: &mut Self, f: &mut Frame, label: &str, a: Act| {
            let wdt = Frame::text_width(art, label) + 14;
            if bx + wdt > me.right_edge {
                bx = x;
                by += 22;
            }
            let active = me.pending == Some(a);
            bx += me.button(f, art, bx, by, label, active, Btn::Act(a)) + 4;
        };
        if member {
            for (l, d) in [("-10", -10), ("-1", -1), ("+1", 1), ("+10", 10)] {
                put(self, f, l, Act::Pay(d));
            }
            let sack = if self.pending == Some(Act::Sack) { "Really sack?" } else { "Sack" };
            put(self, f, sack, Act::Sack);
            let kill = if self.pending == Some(Act::Kill) { "Really kill?" } else { "Kill" };
            put(self, f, kill, Act::Kill);
            match (o.class, o.owner) {
                (Class::T1F, _) => put(self, f, "Demote", Act::Demote),
                (Class::Hood, Some((owner, _))) if owner != g => {
                    put(self, f, "To pool", Act::ToPool);
                    if !self.promotion_blocked(s) {
                        put(self, f, "Promote", Act::Promote);
                    }
                }
                (Class::Hood, _) if !self.promotion_blocked(s) => put(self, f, "Promote", Act::Promote),
                _ => {}
            }
            if let (Class::Hood, Some(lt)) = (o.class, self.lt) {
                // Not to a full squad (slot +0x164 = 9 disables the original's move / send buttons).
                if o.owner.map(|x| x.0) != Some(lt) && !squad_full(w, lt) {
                    put(self, f, &format!("Give to {}", short(w, lt)), Act::Give(lt));
                }
            }
            if o.class == Class::T1A {
                let on = actions::evade_tax(w, id).unwrap_or(false);
                put(self, f, if on { "Evade tax: ON" } else { "Evade tax: off" }, Act::EvadeTax);
            }
        } else if candidate {
            match o.class {
                Class::T1A | Class::T1B => put(self, f, "Hire (replaces the current one)", Act::Hire(Hire::Pool)),
                Class::T1F => put(self, f, "Hire as lieutenant", Act::Hire(Hire::Lieutenant)),
                _ => {
                    put(self, f, "Hire to pool", Act::Hire(Hire::Pool));
                    if let Some(lt) = self.lt {
                        put(self, f, &format!("Hire to {}'s team", short(w, lt)), Act::Hire(Hire::Team(lt)));
                    }
                    put(self, f, "Hire as lieutenant", Act::Hire(Hire::Lieutenant));
                }
            }
        }
    }

    fn lieutenants(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let w = &s.world;
        let g = player_gang(s);
        let go = w.obj(g);
        let cw = self.cw;
        let book = org_art::get().is_some();
        let (x1, x2, x3) = if book { (self.l, self.l, self.r) } else { (self.l, self.l + cw + 8, self.r) };
        let cw = if book { 2 * cw + 8 } else { cw };
        let mut y = self.t;
        // The card of the chosen lieutenant (or the first one) from the original records (org_rec.rs); the lists
        // follow below it.
        let card_lt = self.card_lt(s);
        let mut carded = None;
        if let (true, Some(id)) = (book, card_lt) {
            if self.lt_card(f, art, s, id, false) {
                y = self.oy + CARD_BOTTOM;
                carded = Some(id);
            }
        }
        // With the card: the original's lieutenant tabs, and below the card (0x46FD00) the squad hood card (y 212,
        // a squad row clicked) or nothing, then the skills panel or the squad panel (y 340..540). The gang pool is
        // the mode group's Pool item (right page 5); there is no summary line or pool row (run 34: those front-end
        // lines were drawn in the hood card's place).
        if let Some(id) = carded {
            let hood = self.lt_left_rest(f, art, s, id, Btn::Person);
            // Swap mode (zone 0x69) and its move button (zone 0x71): the shipped original draws and hit-tests no
            // record with these zones (0x46FD00 / 0x58F810), so they exist only with the GU3 fix, as front-end rows
            // at the foot of the left page; not while a job card is open (owner report 2026-11-11 R1: the row lay over
            // the Recruit card's person type group and was taken for it).
            let n_lts = go.child_list("t1f_a").len() + go.child_list("t1f_b").len();
            let swap_rows = self.swap_fix && n_lts >= 2 && !self.ord.open;
            // The clipboard 0x473150 (clipboard.rs), under the job card: Organiser_draw 0x46FAD0's Lieutenants case calls
            // 0x46FD00, 0x473150, 0x473A70, then 0x4735E0 (run 49 f2).
            self.clip_draw(f, art);
            // Set up business's type panel 0x473A70 on the clipboard's place (bizcard.rs)
            self.biz_draw(f, art, s);
            // The job card overlay 0x4735E0 over the left page (jobcard.rs); the front-end card without records.
            let card = self.ord.open && self.jobcard_draw(f, art, s, false);
            // 0x4181C0 opens the pool beside a viewed job card. Only placing a new order needs the map.
            if self.pool_on && !self.placing_order() && self.hoods_right_rec(f, art, s) {
                self.lt_pay_draw(f, s, id, hood);
                return;
            }
            if self.ord.open && !card {
                self.orders_panel(f, art, s, x3, self.t);
            } else {
                // The right page (`+0x118`): no text but the map window, the Rooftop View (right page 4, 0x472E20) or
                // the City Plan (right page 2, 0x472AD0) with their tools (ltmap.rs; run 34: the front end showed
                // the selected person's details and action buttons here).
                self.lt_right_map(f, art, s);
            }
            self.rep_draw_right(f, art, s);
            // The level / cost / front panels of 0x471280 (bizcard.rs), last: 0x46FAD0 calls 0x471280 after the right
            // page's records (0x472E20 / 0x472AD0), and the map window lies behind the organiser (0x414BA0 sends it
            // to the back of the window list, 0x62E620), so the panel at (595, 430) is drawn over the Rooftop / City
            // Plan window; the hit test 0x58F100 → 0x590940 returns the arrows 0xC5 / 0xC6 and 10 on the background
            // before the right page's records, and the organiser is hit-tested before the map window behind it.
            if card {
                self.card_panels_draw(f, art, s, false);
            }
            // Keep GU3's hit area on the left page, away from the map. Measure the former
            // debug prefix for positioning only; reveal the controls once swap is active.
            if swap_rows && org_art::get().is_some() && !self.clip.open && !self.biz_panel_open() {
                let (ox, oy) = (self.ox, self.oy);
                // (without the action message, which is not drawn: the target must not move with hidden text)
                let status = format!("Week {} - cash ${}", s.shown_week(), s.cash());
                // The pack's compact font advances in physical pixels. Convert
                // back before placing the next row and its clickable area.
                let compact = f.small && art.compact_type();
                let span = |label: &str| {
                    let width = Frame::text_width(art, label);
                    if compact { crate::org_rec::virt_640(width) } else { width }
                };
                let sx = ox + 66 + span(status.trim_end()) + 12;
                let saved = f.clip;
                f.set_clip(ox + 60, oy + 548, ox + 372, oy + 580);
                let sw = span("Swap mode") + 6;
                if self.swap {
                    self.row(f, art, sx, oy + 558, sw, "Swap mode", true, Btn::Swap);
                } else {
                    self.buttons.push((sx - 2, oy + 557, sw, ROW, Btn::Swap));
                }
                if let Some(b) = self.move_btn(s, id) {
                    let name = if let Btn::MoveHood(l) = b { short(w, l) } else { String::new() };
                    let label = format!("Move to {name}");
                    let mw = span(&label) + 6;
                    self.row(f, art, sx + sw + 6, oy + 558, mw, &label, self.armed == Some(b), b);
                }
                f.clip = saved;
            }
            self.lt_pay_draw(f, s, id, hood);
            return;
        }
        // No lieutenant in the slot (`+0x158` = 0): the original's left page without the card (0x46FD00 returns
        // after Reports / Orders), the map window on the right page as with one (run 34 K: the front end listed the
        // staff, lieutenants and pool here).
        if book && card_lt.is_none() && crate::org_rec::lt_tabs().is_some() {
            self.lt_left_none(f, art, s);
            self.clip_draw(f, art);
            if !(self.pool_on && self.hoods_right_rec(f, art, s)) {
                self.lt_right_map(f, art, s);
                self.rep_draw_right(f, art, s);
            }
            return;
        }
        f.text(art, x1, y, &format!("{} people, wages ${}", sim::hoods::gang_size(w, g), sim::hoods::wage_bill(w, g)));
        y += ROW + 4;
        for (field, what) in [("t1a", formats::tables::ui_text::exe(0x7A2604)), ("t1b", "Lawyer")] {
            match go.child_list(field).first() {
                Some(&id) => {
                    let t = format!("{} {}", short(w, id), pay_text(w, id));
                    self.row(f, art, x1, y, cw, &t, self.sel == Some(id), Btn::Person(id));
                }
                None => {
                    f.text(art, x1, y, &format!("{what}: none"));
                }
            }
            y += ROW;
        }
        y += 4;
        for field in ["t1f_a", "t1f_b"] {
            for &l in go.child_list(field) {
                let lo = w.obj(l);
                let n = ["hoods", "hoods_a", "hoods_b", "type1c"].iter().map(|x| lo.child_list(x).len()).sum::<usize>();
                let t = format!("{} ({n}) {}", short(w, l), pay_text(w, l));
                let active = self.group == Group::Squad(l);
                self.row(f, art, x1, y, cw, &t, active, Btn::Person(l));
                y += ROW;
            }
        }
        y += 4;
        let pool: Vec<ObjId> = go.child_list("hoods_a").iter().chain(go.child_list("hoods_b")).copied().collect();
        self.row(f, art, x1, y, cw, &format!("Gangster pool ({})", pool.len()), self.group == Group::Pool, Btn::Group(Group::Pool));
        y += ROW;
        let biz = go.child_list("t1c").len();
        if biz > 0 {
            f.text(art, x1, y, &format!("Running businesses: {biz}"));
        }
        // middle column: the group
        let (title, ids): (String, Vec<ObjId>) = match self.group {
            Group::Pool => ("No squad yet".into(), pool),
            Group::Squad(l) => {
                let lo = w.obj(l);
                let ids = ["hoods", "hoods_a", "hoods_b", "type1c"].iter().flat_map(|x| lo.child_list(x).iter().copied()).collect();
                (format!("Squad of {}", short(w, l)), ids)
            }
        };
        // In the book the group goes below the lieutenants on the left page.
        let y2 = if book { y + ROW + 8 } else { self.t };
        f.text(art, x2, y2, &title);
        self.people_list(f, art, w, &ids, x2, y2 + ROW + 4, cw);
        if book && !self.ord.open {
            // the right page is the map window as with a lieutenant (ltmap.rs)
            self.lt_right_map(f, art, s);
        } else if self.ord.open {
            self.orders_panel(f, art, s, x3, self.t);
        } else {
            self.details(f, art, s, x3, self.t);
            if self.lt.is_some() {
                self.button(f, art, x3, self.bottom - 24, "Orders...", false, Btn::Ord(orders::OrdBtn::Open(true)));
            }
        }
    }

    /// The lieutenant card of `Org_draw_lieutenants_left` 0x46FD00 (member `+0x13C4`, org_rec::lt): card, portrait,
    /// name plate, rank badge, first name / `nickname' / surname, the action buttons, the digit counters, pay box
    /// with the demanded and paid wages, each text in its record's mode-0 fg. Returns false without the records.
    /// The three counters (0x46FD00): slot count `+0x20` + 1, the squad sum `+0x184..+0x194`, and object `+0x22C` =
    /// the count of his car list `+0x220` (the World's `vehicles`; 0x6D4690 tests it `< 4`). Buttons `+0x100` /
    /// `+0x10E` / `+0x11C` and the tab group `+0x660` are decoded in org_rec.rs (`lt::BUTTONS`, `lt_tabs`, run 49 f5).
    fn lt_card(&mut self, f: &mut Frame, art: &Art, s: &Session, id: ObjId, disabled: bool) -> bool {
        let (Some(oa), Some(c)) = (org_art::get(), crate::org_rec::lt_card()) else { return false };
        let (ox, oy) = (self.ox, self.oy);
        // run 80 j: the card itself is no zone (`Organiser_hit_lieutenants` 0x58F810 tests only its buttons, the
        // portrait 0xDA and the squad parts; emulated original: zone 0 on the card body). The port's card used to
        // select its lieutenant (as his tab).
        for r in [c.card, c.plate] {
            crate::org_rec::draw_spr(f, oa, r, 0, ox, oy);
        }
        let (px, py) = c.portrait.at(f, ox, oy);
        self.faces.draw(f, &oa.rgb, &s.world, id, px, py);
        // zone 0xDA: the lieutenant's portrait starts drag item 2 (0x5E6C20, not while a new order is placed); run 78 h:
        // also on the Recruit page (0x58F810 / 0x5E6C20 have no right-page case)
        if !disabled && matches!(self.page, Page::Lieutenants | Page::Recruit) && !self.placing_order() {
            let n = crate::portrait::SIZE;
            self.lt_drag_src.push((px, py, n, n, 2, id));
        }
        let w = &s.world;
        // Rank badge: file 1 sprite 30 + slot[0xB] = (f_174 * 64 / (week length / 60)) * 13 / 64, at most 12 and at
        // least 1 for a non-zero value (`Org_lt_slots_build` 0x5FF5E0; week length game +0x86E4 = 720000).
        let t1f = match &w.obj(id).data {
            ObjData::T1F(p) => Some(p),
            _ => None,
        };
        let rank = lt_rank(w, id);
        crate::org_rec::draw_spr(f, oa, c.badge, rank, ox, oy);
        crate::org_rec::draw_spr(f, oa, c.paybox, 0, ox, oy);
        // Action buttons (state 0; Sack / Kill act on the selected person and take the pending state). The fourth
        // (+0x10E, zone 0x67, state `+0x1453`) switches between the skills panel (pressed) and the squad panel; the
        // fifth (+0x11C, zone 0x6A, state `+0x1456`) is his pay editor ([`Btn::LtPay`], pressed while open).
        let pay_open = !self.pay_squad && self.pay_edit.map(|e| e.0) == Some(id);
        // run 80 g (emulator, re/notes/r80g/item3.txt): `Org_lieutenants_left_update` 0x5E6C20 sets Sack / Kill /
        // Demote (`+0x1451` / `+0x1452` / `+0x1454`) to 2 while a new order is placed (`+0x2DCC` and `+0x2E34`) on
        // left page 3, so 0x58F810 tests none of them (nor the portrait 0xDA); back to 0 when the card closes or views
        let placing = matches!(self.page, Page::Lieutenants | Page::Recruit) && self.placing_order();
        for (k, &b) in c.buttons.iter().enumerate() {
            let state = match (k, self.pending) {
                _ if disabled => 2,
                (0..=2, _) if placing => 2,
                (0, Some(Act::Sack)) | (1, Some(Act::Kill)) => 1,
                (2, _) => u8::from(self.armed == Some(Btn::LtDemote)),
                (3, _) => self.skills_btn,
                (4, _) => u8::from(pay_open),
                _ => 0,
            };
            let (bx, by, bw, bh) = crate::org_rec::draw_btn(f, oa, b, state, ox, oy);
            if disabled || (k <= 2 && placing) {
                continue;
            }
            // run 78 h: Sack / Kill (zones 0x65 / 0x66) act on the slot's lieutenant whatever is selected (0x5E5E70
            // takes `+0x158`; before, only with him selected), Demote (0x68) and his pay (0x6A) on the Recruit page
            // too (0x58F810 tests the card's buttons on left page 3 whatever the right page)
            if k < 2 {
                self.buttons.push((bx, by, bw, bh, Btn::Act(if k == 0 { Act::Sack } else { Act::Kill })));
                self.card_tgt.push((bx, by, bw, bh, id));
            }
            if k == 2 {
                self.buttons.push((bx, by, bw, bh, Btn::LtDemote));
            }
            if k == 3 && self.skills_btn != 2 {
                self.buttons.push((bx, by, bw, bh, Btn::SkillsMode));
            }
            if k == 4 {
                self.buttons.push((bx, by, bw, bh, Btn::LtPay));
            }
        }
        let n = if t1f.is_some() { 3 } else { 2 };
        for (k, v) in lt_counters(w, id).into_iter().enumerate().take(n) {
            crate::org_rec::draw_number(f, oa, c.digits, c.digit_pos[k], c.digit_size[k], ox, oy, v);
        }
        // the team name: left page 3's edit box `+0x14B4` (teamname.rs; the Lieutenants and Recruit pages), a window
        // drawn after the whole page (`team_draw_shown`). Resources uses static text instead: 0x531030 / 0x531170
        // load the holder's team name into +0x3B4C, and 0x4766B0 draws it using record +0x70 at 0x476D92. The older
        // blank-strip measurement did not establish that this text object had been populated (docs/status/todo-verify.md).
        if !disabled && matches!(self.page, Page::Lieutenants | Page::Recruit) {
            self.team_card = Some(id);
        }
        let mut texts = Vec::new();
        if self.page == Page::Resources && t1f.is_some() {
            if let (Some(rec), Some(name)) = (teamname::res_rec(), teamname::stored(w, id)) {
                texts.push((rec, name.into_iter().map(char::from).collect()));
            }
        }
        if let Some((first, nick, last)) = crate::names::parts(w, id) {
            texts.push((c.first, first.to_string()));
            texts.push((c.nick, format!("`{nick}'")));
            texts.push((c.last, last.to_string()));
        }
        if let Some(ws) = sim::hoods::wage_state(w, id) {
            texts.push((c.demanded, format!("${}", ws.demanded)));
            texts.push((c.paid, format!("${}", ws.paid)));
        }
        // Mode 2 (ink 2) when the wage paid + 20 is below the demanded one (`slot +0x30`), else mode 0.
        let low = sim::hoods::wage_state(w, id).is_some_and(|ws| ws.paid + 0x14 < ws.demanded);
        let prev = art.ink.get();
        for (rec, t) in texts {
            art.ink.set(Some(oa.ink(rec.r800.ink[if low { 2 } else { 0 }].0)));
            let slip = (oa.boxed_pay && (rec == c.demanded || rec == c.paid)).then_some((c.paybox, rec == c.paid));
            card_text(f, art, rec, (ox, oy), &t, slip);
        }
        art.ink.set(prev);
        true
    }

    /// The accountant / lawyer card of `Org_draw_accountant_left` 0x4747C0 / `Org_draw_lawyer_left` 0x475570 from
    /// their records (`org_rec::StaffCard`): card background, portrait, plate, rank badge, three name rows, pay
    /// box with paid (y 179) and demanded (y 163), the action buttons (Sack, Kill, pay editor, accountant: Evade
    /// Tax), and the car counter at (272, 143) (1 when he has a car: 0x474B30 tests the accountant's `+0xAC`,
    /// 0x4758DC the lawyer's `+0xEC`, run 49 f2). Returns the zones of Sack / Kill / pay editor.
    /// The card flags of the builders 0x6004C0 / 0x600940 (run 49 f3): `+0x25` = person `+0x84` bit 7 (arrested:
    /// portrait, then file 0 #28 prison bars instead of the plate), `+0x26` = bit 19 (captive: file 0 #29 instead of
    /// portrait and plate; bit 19 wins); `+0x24` = the intelligence bar ([`skill_bars`]' first value) drawn after the
    /// car counter as `v / 2` full stars and a half star when odd; the nickname row is "%c`%s'" with 0x8D when
    /// `+0x84` has bit 6 and not bit 7, else "`%s'".
    fn staff_card(&mut self, f: &mut Frame, art: &Art, s: &Session, id: ObjId, c: &crate::org_rec::StaffCard, evade: Option<bool>, disabled: bool) {
        let (Some(oa), w) = (org_art::get(), &s.world) else { return };
        let (ox, oy) = (self.ox, self.oy);
        // Resources already drew the paper (+0x10) under the mode buttons. Drawing it again
        // would hide them. 0x4767D1 / 0x4769DD draw just the staff card (+0x16) here.
        if self.page != Page::Resources {
            crate::org_rec::draw_spr(f, oa, c.bg[0], 0, ox, oy);
        }
        crate::org_rec::draw_spr(f, oa, c.bg[1], 0, ox, oy);
        let f84 = w.obj(id).data.hood_base().map_or(0, |h| h.flags);
        let (captive, arrested) = (f84 & 0x80000 != 0, f84 & 0x80000 == 0 && f84 & 0x80 != 0);
        if !captive {
            let (px, py) = c.portrait.at(f, ox, oy);
            self.faces.draw(f, &oa.rgb, w, id, px, py);
        }
        // The plate covers the portrait's foot: drawn after it as in the original (portrait, plate, badge).
        let over = if captive { c.captive } else if arrested { c.arrested } else { c.plate };
        crate::org_rec::draw_spr(f, oa, over, 0, ox, oy);
        // the accountant's badge frame is `+0x3728` (0x4747C0, accountant.rs `AccUi::badge`)
        // the lawyer's is `+0x3910` (0x600940: the rank of his `+0x120`)
        let badge = match self.page {
            Page::Accountant => self.acc.badge,
            Page::Lawyer => self.law_badge(s),
            _ => 0,
        };
        crate::org_rec::draw_spr(f, oa, c.badge, badge, ox, oy);
        crate::org_rec::draw_spr(f, oa, c.paybox, 0, ox, oy);
        for (k, &b) in c.buttons.iter().enumerate() {
            let state = match (k, self.pending, evade) {
                _ if disabled => 2,
                (0, Some(Act::Sack), _) | (1, Some(Act::Kill), _) | (3, _, Some(true)) => 1,
                (2, _, _) if self.page == Page::Accountant && self.acc.pay => 1,
                _ => 0,
            };
            let (bx, by, bw, bh) = crate::org_rec::draw_btn(f, oa, b, state, ox, oy);
            // run 80 g: the accountant's pay button (zone 0x6A, `+0x1456`; the emulated original's hit test gives it
            // on the accountant page, the port had left it out); the lawyer's is pushed by lawyer.rs
            if k == 2 && !disabled && self.page == Page::Accountant {
                self.buttons.push((bx, by, bw, bh, Btn::Acc(accountant::AccBtn::Pay)));
            }
            let act = match k {
                0 => Some(Act::Sack),
                1 => Some(Act::Kill),
                3 => Some(Act::EvadeTax),
                _ => None,
            };
            if let (Some(a), false) = (act, disabled) {
                self.buttons.push((bx, by, bw, bh, Btn::Act(a)));
            }
        }
        if disabled {
            // The Resources page also draws the lawyer's two extra buttons (state 2).
            for &b in &c.res_extra {
                crate::org_rec::draw_btn(f, oa, b, 2, ox, oy);
            }
        }
        // 0x476950 / 0x476B71: the live slot, not the nested vehicle from the loaded save.
        let car = !w.obj(id).child_list("vehicle").is_empty();
        crate::org_rec::draw_number(f, oa, c.digits, c.digit_pos, c.digit_size, ox, oy, i32::from(car));
        let v = skill_bars(w, id).first().copied().unwrap_or(0);
        rating(f, oa, ox, oy, v, self.skill_tips.then_some(0), c.stars.iter().copied());
        let mut texts = Vec::new();
        if let Some((first, nick, last)) = crate::names::parts(w, id) {
            let mark = if f84 & 0x40 != 0 && f84 & 0x80 == 0 { "\u{8D}" } else { "" };
            texts.push((c.names[0], first.to_string()));
            texts.push((c.names[1], format!("{mark}`{nick}'")));
            texts.push((c.names[2], last.to_string()));
        }
        let low = match sim::hoods::wage_state(w, id) {
            Some(ws) => {
                texts.push((c.demanded, format!("${}", ws.demanded)));
                texts.push((c.paid, format!("${}", ws.paid)));
                ws.paid + 0x14 < ws.demanded
            }
            None => false,
        };
        let prev = art.ink.get();
        for (rec, t) in texts {
            art.ink.set(Some(oa.ink(rec.r800.ink[if low { 2 } else { 0 }].0)));
            let slip = (oa.boxed_pay && (rec == c.demanded || rec == c.paid)).then_some((c.paybox, rec == c.paid));
            card_text(f, art, rec, (ox, oy), &t, slip);
        }
        art.ink.set(prev);
    }

    /// The lieutenant tab group (`+0x660`, `Org_draw_group_rec` with coordinate list 0) of
    /// `Org_draw_lieutenants_left` 0x46FD00: tab i for the i-th lieutenant (t1f_a then t1f_b, at most 8), state 2
    /// (disabled) past the last one, 1 (pressed) for the card's; the head (`+0x670 + 0xE·i`, file 1 #67 + rank)
    /// on every tab that is not disabled. Clicking a tab chooses that lieutenant (zones 0x2C5..0x2CC ->
    /// `Org_lt_select_tab` 0x5EE200, also in swap mode). Swap mode (`+0x1455 == 1`): the card's tab disabled, the
    /// target `+0x140` pressed only with right page `+0x118` = 3, which nothing in the exe sets (the only writers
    /// of `+0x140` are the init 0x5FC8F0 and the clamp 0x686D80; no set_pages(_, 3)); with [`Self::swap_fix`] a
    /// tab picks the target instead (docs/BUGS.md GU3).
    fn lt_tabs(&mut self, f: &mut Frame, s: &Session, card: ObjId, btn: fn(ObjId) -> Btn) {
        let (Some(oa), Some(t)) = (org_art::get(), crate::org_rec::lt_tabs()) else { return };
        let w = &s.world;
        let go = w.obj(player_gang(s));
        let lts: Vec<ObjId> = ["t1f_a", "t1f_b"].iter().flat_map(|l| go.child_list(l).iter().copied()).take(t.heads.len()).collect();
        // Swap mode (`+0x1455` = 1) only on the Lieutenants page (the tabs that select a person).
        let swap = self.swap && btn(card) == Btn::Person(card);
        let states: Vec<u8> = (0..t.heads.len())
            .map(|i| match lts.get(i) {
                None => 2,
                Some(&l) if swap && l == card => 2,
                Some(&l) if swap => u8::from(self.swap_fix && self.swap_to == Some(l)),
                Some(&l) if l == card => 1,
                Some(_) => 0,
            })
            .collect();
        // The Resources page's left draw (0x4766B0) paints the tab group with the states its entry set
        // ([`Self::res_tabs`], `+0x3B3C`: the lieutenant slots plain, the others disabled) and the holder's slot
        // pressed. Owner report 2026-12-22: the port painted every slot plain there (the zeroed array of the
        // emulator capture, which reached the page without an entry), so all eight tabs showed a hood.
        let drawn = if self.page == Page::Resources {
            let mut d: Vec<u8> = (0..states.len()).map(|i| self.res_tabs.get(i).copied().unwrap_or(2)).collect();
            if let Some(i) = lts.iter().position(|&l| l == card) {
                d[i] = 1;
            }
            d
        } else {
            states.clone()
        };
        let boxes = crate::org_rec::draw_group(f, oa, &t.group, &drawn, self.ox, self.oy);
        // the tab zones 0x2C5..0x2CC a dragged person is dropped on (ltdrag.rs; the empty slots' tabs too: whether
        // the original's hit test skips their state 2 is not decoded)
        self.lt_tab_boxes.extend(boxes.iter().copied());
        // the hot keys 1..8 (0x593080): slot i other than the shown one (`+0x13C` / `+0x3B44`), whatever its state
        for (i, &l) in lts.iter().enumerate().filter(|&(_, &l)| l != card) {
            self.key_tabs.push((i as u8, if swap && self.swap_fix { Btn::SwapTo(l) } else { btn(l) }));
        }
        // run 80 j: the empty slots' tabs keep their zones on left page 3 (0x58F810 tests the list whatever its
        // states): `Organiser_hit_list` 0x62A940 takes item i at the group's x, y + list offset, the size of the
        // pressed sprite `+7` for every item, edges included
        if matches!(self.page, Page::Lieutenants | Page::Recruit) {
            let r = t.group.rec.r800;
            let wh = oa.sprite(r.file, u16::from(r.pressed)).map(|sp| (i32::from(sp.w), i32::from(sp.h)));
            for (i, &(x, y, bw, bh)) in boxes.iter().enumerate().skip(lts.len()) {
                let b = match (f.small, wh, t.group.items.r800.get(i)) {
                    (false, Some((w, h)), Some(d)) => (self.ox + r.x + d.0, self.oy + r.y + d.1, w + 1, h + 1),
                    _ => (x, y, bw, bh),
                };
                self.buttons.push((b.0, b.1, b.2, b.3, Btn::LtTabEmpty(i as u8)));
            }
        }
        for (i, &l) in lts.iter().enumerate() {
            // both left draws (0x46FD00, 0x4766B0) put the head on every tab not drawn disabled (so not on the
            // shown lieutenant's tab in swap mode)
            if drawn[i] != 2 {
                crate::org_rec::draw_spr(f, oa, t.heads[i], lt_rank(w, l), self.ox, self.oy);
            }
            if let Some(&(x, y, bw, bh)) = boxes.get(i).filter(|_| states[i] != 2) {
                self.buttons.push((x, y, bw, bh, if swap && self.swap_fix { Btn::SwapTo(l) } else { btn(l) }));
            }
        }
    }

    /// The Resources entries' tab states (`+0x3B3C`, 0x531030 / 0x531170 / 0x5312D0 / 0x5315B0): 2 for all eight
    /// slots, then 0 for each lieutenant slot (`+0x138`: t1f_a then t1f_b, at most 8, as [`Self::lt_tabs`]).
    fn res_tabs_set(&mut self, s: &Session) {
        self.res_tabs = res_tab_states(lt_slot_count(s));
    }

    /// The squad panel (slot flag `+0x3E`): panel `+0x12A`, then one text record `+0x4DA + 0x14·i` per squad member
    /// (at most 9, the slot's count `+0x20`), ink mode 1 for the row under the mouse (`entry +0x21`, set every frame
    /// by 0x5E6C20 for the hovered zone 0x79..0x81: `squad_hover`), else mode 2 when underpaid (`entry
    /// +0x22`), else mode 0. Clicking a row selects that person.
    /// The entries are made by `Org_lt_slots_build` 0x5FF5E0 (slot `+0x40 + 0x34·k`) from the lieutenant's list
    /// `+0x1A0` (`hoods_a`), 0x1D members only, at most 9 ([`squad_rows`]); the row text `+0xC` is
    /// "`%s' %s" (0x7AFE00) of vt `+0x12C` nickname and `+0x74(0xF)` surname, "%c`%s' %s" with 0x8D first when
    /// `+0x84` has bit 6 and not bit 7 (as the hood card's nickname row `+0x4`).
    fn lt_squad(&mut self, f: &mut Frame, art: &Art, s: &Session, ids: &[ObjId]) {
        let (Some(oa), Some(c), Some(t)) = (org_art::get(), crate::org_rec::lt_card(), crate::org_rec::lt_tabs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        crate::org_rec::draw_spr(f, oa, c.skill_panel, 0, ox, oy);
        let prev = art.ink.get();
        // The rows' zones are `Org_rec_text_hit` 0x62A800's (x ..= x + w, y ..= y + h). They overlap (21 lines high,
        // 16 apart) and the hit test 0x58F810 takes the first row that holds the mouse, so each row starts below the
        // zone of the row before it (emulated original, x 222: rows at y 359, 381, 397, 413, 429 to 444).
        let mut below = i32::MIN;
        for (row, (rec, &id)) in t.rows.iter().zip(ids).enumerate() {
            // The art pack's paper is ruled every 16 pixels at 800 and the rule cut through the names' last pixel row
            // (feedback 2026-12-22): each name now sits on its line, as the skills panel's labels do. At 640 the
            // records already sit on the 13-pixel ruling.
            let rec = &if art.print_ui { crate::org_rec::Pair { r800: on_rule(*rec, c.skill_panel, row).r800, r640: rec.r640 } } else { *rec };
            let low = sim::hoods::wage_state(w, id).is_some_and(|ws| ws.paid + 0x14 < ws.demanded);
            // run 78 j: ink 1 is the hovered row (record `+0x21`, 0x5E6C20), not the selected person
            let mode = if self.squad_hover == Some(id) { 1 } else if low { 2 } else { 0 };
            art.ink.set(Some(oa.ink(rec.r800.ink[mode].0)));
            let (x, y) = rec.at(f, ox, oy);
            let (rw, rh) = if f.small { (crate::org_rec::virt_640(rec.r640.w), crate::org_rec::virt_640(rec.r640.h)) } else { (rec.r800.w, rec.r800.h) };
            // The text is clipped to the record's width (at 640 a long name would run past the panel).
            f.set_clip(x, y - 4, x + rw, y + rh + 4);
            f.text(art, x, y, &squad_row_text(w, id));
            f.set_clip(ox, oy + 48, ox + 800, oy + 574);
            f.set_clip(ox, oy + 48, ox + 800, oy + 574);
            // the row's tooltip 124, a lieutenant's hood (0x58F810 hit-tests the rows with 0x62A800 while the squad panel
            // is up and no hood card is shown); run 78 h: on the Recruit page too (no right-page case there, nor in
            // 0x5E5E70)
            let (zx, zy, zw, zh) = pages::slot_zone(f.small, *rec, ox, oy);
            let y0 = zy.max(below);
            below = zy + zh;
            self.buttons.push((zx, y0, zw, below - y0, Btn::Person(id)));
            crate::org_rec::tip_text(f, *rec, ox, oy);
        }
        art.ink.set(prev);
    }

    /// The panel button `+0x4CC` (58, 525), drawn in state 0 with either panel; on the squad panel it opens the
    /// skills panel (zone 0x6B).
    /// The Lieutenants left page after the card (0x46FD00): the lieutenant tabs (`tab` makes their buttons), the
    /// report / order column, the clipboard button, the mode group `+0x828`, then the report rolodex, the squad
    /// hood card or the skills / squad panel, and the panel button. The Recruit page (right page 6, opened by
    /// report tab 5: `Org_recruit_first_cat` 0x418230 -> set_pages(0, 6) keeps the left page) draws it too.
    /// Returns the shown squad hood.
    fn lt_left_rest(&mut self, f: &mut Frame, art: &Art, s: &Session, id: ObjId, tab: fn(ObjId) -> Btn) -> Option<ObjId> {
        self.lt_tabs(f, s, id, tab);
        // run 78 h: the hood card on the Recruit page too (0x46FD00 draws the slot's flags whatever the right page)
        let hood = self.shown_hood(s, id);
        self.rep_draw_column(f, s);
        self.clip_button(f);
        self.mode_group(f, s);
        // run 78 j: the slot's own flags, drawn in 0x46FD00's order (skills panel, squad panel, hood card), each over
        // the one before; none of them (e.g. after a slot rebuild moved the shown record off a card) leaves the
        // place empty, without the panel button
        let sl = self.lt_slots[self.slot_of(s, id)];
        if self.rep_draw(f, art, s) {
        } else if let Some(h) = hood {
            self.lt_hood_card(f, art, s, h);
            self.lt_skills(f, art, s, h);
            self.lt_panel_btn(f, true);
        } else if sl.squad {
            let ids = squad_rows(&s.world, id);
            self.lt_squad(f, art, s, &ids);
            self.squad_ghost(f, id, &ids, sl.shown);
            self.lt_panel_btn(f, false);
        } else if sl.skills {
            self.lt_skills(f, art, s, id);
            self.lt_panel_btn(f, false);
        }
        hood
    }

    /// GU24 (run 78 e): 0x58F810 tests the squad hood card's portrait (`+0x13C4 + 0x594`, zone 0xDB, 0x62B2D0 with
    /// the shown record's portrait `+0x1C`) while the squad panel is on (slot `+0x182`) as well as with the hood
    /// card, but 0x46FD00 draws the portrait only with the card (record flag `+0x20`). So on the squad panel an
    /// undrawn portrait of the shown record's hood (the last squad row clicked, record 0 after a slot rebuild) lies
    /// below the lieutenant card at (59, 214), 80 x 80, under a job card too: a press there and a move drag that
    /// hood (0x5E6C20 drag item 3, not while a new order is placed), and the drop acts as from his card (to the
    /// Pool, another lieutenant's tab). Run 78 g: also on the Recruit page, whose left page is this one (0x58F810 and
    /// 0x5E6C20 have no right-page case). `--fix-bug GU24`: no zone without the card.
    fn squad_ghost(&mut self, f: &Frame, _lt: ObjId, rows: &[ObjId], shown: usize) {
        if !matches!(self.page, Page::Lieutenants | Page::Recruit) || self.placing_order() || crate::fixes::global().has("GU24") {
            return;
        }
        // the shown record's hood (an empty record past the squad has no portrait to drag)
        let Some(&h) = rows.get(shown) else { return };
        let Some(c) = crate::org_rec::lt_hood() else { return };
        let (px, py) = c.0.portrait.at(f, self.ox, self.oy);
        let n = crate::portrait::SIZE;
        self.lt_drag_src.push((px, py, n, n, 3, h));
    }

    /// The Lieutenants left page with no lieutenant in the slot (0x46FD00 with the slot's `+0x158` = 0): the
    /// lieutenant tab group `+0x660` with every tab disabled (`+0x138` = 0 lieutenants) and no heads, the report tab
    /// column `+0x7EA` while Reports is on (`+0x1461`) or the order categories `+0x7FA` while Orders is on, the
    /// clipboard button `+0x81A`, the mode group `+0x828`, the open report's rolodex (`+0x4644`), then Reports
    /// `+0x7CE` in state 1 and Orders `+0x7DC` in state 2 (disabled); no card, hood card or panels.
    fn lt_left_none(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(t)) = (org_art::get(), crate::org_rec::lt_tabs()) else { return };
        crate::org_rec::draw_group(f, oa, &t.group, &vec![2; t.heads.len()], self.ox, self.oy);
        // Orders cannot be on without a lieutenant (its button is disabled)
        if self.rep.panel == reports::Panel::Orders {
            self.rep = reports::RepUi::default();
        }
        self.rep_draw_column_none(f, s, false);
        self.clip_button(f);
        self.mode_group(f, s);
        self.rep_draw(f, art, s);
        self.rep_draw_column_none(f, s, true);
    }

    /// With the squad hood card (0x5E5E70 case 0x6B: the shown record's flag `+0x20`) it goes back to the squad
    /// panel (0x417780).
    /// Run 78 j: on the skills panel alone the button is drawn and does nothing (0x6B tests the card flag and the
    /// squad flag only).
    fn lt_panel_btn(&mut self, f: &mut Frame, hood_card: bool) {
        let (Some(oa), Some(t)) = (org_art::get(), crate::org_rec::lt_tabs()) else { return };
        let (x, y, bw, bh) = crate::org_rec::draw_btn(f, oa, t.panel_btn, 0, self.ox, self.oy);
        self.buttons.push((x, y, bw, bh, Btn::Skills(!hood_card)));
    }

    /// The squad hood whose card is shown below lieutenant `card`'s card: the hood of his slot's shown record
    /// `+0x28` when that record's flag `+0x20` is set (run 78 j: per slot, [`LtSlot`]).
    fn shown_hood(&self, s: &Session, card: ObjId) -> Option<ObjId> {
        let sl = self.lt_slots[self.slot_of(s, card)];
        let h = *squad_rows(&s.world, card).get(sl.shown).filter(|_| sl.card[sl.shown])?;
        (!s.world.is_removed(h)).then_some(h)
    }

    /// The squad hood card ([`crate::org_rec::LtHoodCard`], 0x46FD00): card, portrait, plate, names, pay box with
    /// the demanded / paid wages (mode 2 for a low wage), and, unless an order is being placed (`+0x2DCC`), the
    /// buttons Send Hood to Pool, Sack Hood, Kill Hood, Promote Hood, Hood's Pay and the overlays `+0x64E` (file 0
    /// #28, prison bars) / `+0x654` (#29, tied to a chair) over the portrait for the record flags `+0x23` / `+0x24`.
    /// Nothing in the shipped exe sets those flags for the squad records (`Org_lt_slots_build` 0x5FF5E0 writes
    /// `+0x22` only, the ctor 0x601D10 clears both), unlike the hood list's cards (0x601390) and the Gangs page's
    /// (0x750EF0): `+0x23` = `+0x84` bit 7 (arrested) while bit 19 is clear, `+0x24` = bit 19 (held captive). So the
    /// original never draws them (docs/BUGS.md GU4); [`Self::hood_overlay_fix`] sets them as those builders do. The
    /// skills panel below is [`Self::lt_skills`] of the hood.
    fn lt_hood_card(&mut self, f: &mut Frame, art: &Art, s: &Session, h: ObjId) {
        let (Some(oa), Some((c, _, _))) = (org_art::get(), crate::org_rec::lt_hood()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        crate::org_rec::draw_spr(f, oa, c.card, 0, ox, oy);
        let (px, py) = c.portrait.at(f, ox, oy);
        self.faces.draw(f, &oa.rgb, w, h, px, py);
        // zone 0xDB: the squad hood's portrait starts drag item 3 (0x5E6C20, not while a new order is placed)
        if matches!(self.page, Page::Lieutenants | Page::Recruit) && !self.placing_order() {
            let n = crate::portrait::SIZE;
            self.lt_drag_src.push((px, py, n, n, 3, h));
        }
        crate::org_rec::draw_spr(f, oa, c.plate, 0, ox, oy);
        let ws = sim::hoods::wage_state(w, h);
        let low = ws.as_ref().is_some_and(|ws| ws.paid + 0x14 < ws.demanded);
        let mut texts = Vec::new();
        if let Some((first, nick, last)) = crate::names::parts(w, h) {
            // entry +0x4: "%c`%s'" with 0x8D on the same flag test as the row (0x5FF5E0)
            texts.push((c.names[0], first.to_string()));
            texts.push((c.names[1], format!("{}`{nick}'", nick_mark(w, h))));
            texts.push((c.names[2], last.to_string()));
        }
        crate::org_rec::draw_spr(f, oa, c.paybox, 0, ox, oy);
        if let Some(ws) = &ws {
            texts.push((c.demanded, format!("${}", ws.demanded)));
            texts.push((c.paid, format!("${}", ws.paid)));
        }
        let prev = art.ink.get();
        for (rec, t) in texts {
            art.ink.set(Some(oa.ink(rec.r800.ink[if low { 2 } else { 0 }].0)));
            let slip = (oa.boxed_pay && (rec == c.demanded || rec == c.paid)).then_some((c.paybox, rec == c.paid));
            card_text(f, art, rec, (ox, oy), &t, slip);
        }
        art.ink.set(prev);
        if self.ord.open {
            return;
        }
        let pay_open = self.pay_squad && self.pay_edit.map(|e| e.0) == Some(h);
        let acts = [Btn::Act(Act::ToPool), Btn::Act(Act::Sack), Btn::Act(Act::Kill), Btn::Act(Act::Promote), Btn::HoodPay];
        for (k, (&b, btn)) in c.buttons.iter().zip(acts).enumerate() {
            if btn == Btn::Act(Act::Promote) && self.promotion_blocked(s) {
                crate::org_rec::draw_btn(f, oa, b, 2, ox, oy);
                continue;
            }
            let state = match k {
                1 => u8::from(self.pending == Some(Act::Sack)),
                2 => u8::from(self.pending == Some(Act::Kill)),
                4 => u8::from(pay_open),
                _ => 0,
            };
            let (bx, by, bw, bh) = crate::org_rec::draw_btn(f, oa, b, state, ox, oy);
            crate::org_rec::tip_btn(f, b, (bx, by, bw, bh), ox, oy);
            self.buttons.push((bx, by, bw, bh, btn));
            // the buttons act on the card's hood (record `+0x18`), not the selection (run 78 h)
            self.card_tgt.push((bx, by, bw, bh, h));
        }
        let [jail, captive] = hood_card_flags(w, h, self.hood_overlay_fix);
        for (on, r) in [(jail, c.overlays[0]), (captive, c.overlays[1])] {
            if on {
                crate::org_rec::draw_spr(f, oa, r, 0, ox, oy);
            }
        }
    }

    /// The Lieutenants page's pay editor panels of 0x471280 ([`crate::org_rec::LtPayEd`]): the card's while its
    /// editor is open, the squad hood's while his card is shown with its editor open. The panel takes the clicks
    /// it covers (as the lawyer's, `Btn::PayStep(0)`); Increase / Decrease step the offer (held: [`Self::held`]).
    fn lt_pay_draw(&mut self, f: &mut Frame, s: &Session, card: ObjId, hood: Option<ObjId>) {
        let (Some(oa), Some((_, ed_card, ed_hood))) = (org_art::get(), crate::org_rec::lt_hood()) else { return };
        let Some((e, offer)) = self.pay_edit else { return };
        let ed = if !self.pay_squad && e == card {
            ed_card
        } else if self.pay_squad && hood == Some(e) {
            ed_hood
        } else {
            return;
        };
        let (ox, oy) = (self.ox, self.oy);
        let p = crate::org_rec::draw_spr(f, oa, ed.panel, 0, ox, oy);
        self.buttons.push((p.0, p.1, p.2, p.3, Btn::PayStep(0)));
        for (b, d) in [(ed.up, 1), (ed.down, -1)] {
            let st = u8::from(self.armed == Some(Btn::PayStep(d)));
            let bx = crate::org_rec::draw_btn(f, oa, b, st, ox, oy);
            crate::org_rec::tip_btn(f, b, bx, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::PayStep(d)));
        }
        crate::org_rec::draw_money(f, oa, ed.digits, ed.pos, ed.size, ox, oy, offer);
        crate::org_rec::draw_spr(f, oa, ed.cash_panel, 0, ox, oy);
        let cash = sim::week::gang_data(&s.world, s.player()).cash as i32;
        crate::org_rec::draw_money(f, oa, ed.cash_digits, ed.cash_pos, ed.cash_size, ox, oy, cash);
    }

    /// The skills panel of the card (`+0x12A` panel, 11 labels `+0x130 + 0x18k`, half-star rows `+0x238 + 0x3C k`),
    /// values from `FUN_00601e80`: intelligence (`+0x80 >> 4`) then organisation, business, firearms, fists,
    /// knives, arson, explosives, intimidation, driving, stealth (`>> 2` of the skill bytes `+0xAC..`) through
    /// the table 1 2 2 3 3 4 4 5 6 7 8 8 8 9 10 10 (half stars). Shown when slot flag `+0x32` is set (`FUN_00417390`,
    /// card button zone 0x67 or a tab while organiser `+0x45F9` is 1); the squad panel otherwise (`+0x3E`,
    /// `FUN_00417780`).
    fn lt_skills(&mut self, f: &mut Frame, art: &Art, s: &Session, id: ObjId) {
        let (Some(oa), Some(c)) = (org_art::get(), crate::org_rec::lt_card()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        if sim::hoods::abilities(&s.world, id).is_none() {
            return;
        }
        crate::org_rec::draw_spr(f, oa, c.skill_panel, 0, ox, oy);
        let vals = skill_bars(&s.world, id);
        let prev = art.ink.get();
        for (k, label) in c.skill_labels.iter().enumerate() {
            let (full, half) = &c.stars[k];
            skill_line(f, art, oa, (ox, oy), c.skill_panel, label, k, vals.get(k).copied(), (full, half), self.skill_tips);
        }
        art.ink.set(prev);
    }

    fn recruit(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.recruit_rec(f, art, s) {
            return;
        }
        let w = &s.world;
        let g = player_gang(s);
        let (l, t, cw, r) = (self.l, self.t, self.cw, self.r);
        let ids = w.obj(g).child_list("any").to_vec();
        f.text(art, l, t, &format!("Candidates found by recruit orders: {}", ids.len()));
        if ids.is_empty() {
            f.text(art, l, t + ROW, "(give a lieutenant a Recruit order");
            f.text(art, l, t + 2 * ROW, "to find people for hire)");
        }
        self.people_list(f, art, w, &ids, l, t + 3 * ROW + 4, 2 * cw);
        self.details(f, art, s, r, t);
    }

    /// The Recruit page from the original records (`org_rec::RecruitPage`, right page 6 `Org_draw_recruit_right`
    /// 0x473B40): category tabs (accountants / lawyers / hoods; a tab without candidates is disabled), four
    /// candidate cards from the scroll position (portrait, selection frame, plate, first name / nickname / surname,
    /// pay box with the wage he would demand from the player's gang, `Hood_wage_demand` 0x4607B0), up / down
    /// buttons (by 4), the skills panel (drawn when a card is shown) with the selected candidate's stars (a hood:
    /// the 11 bars of 0x601E80; others: Intelligence only, in the last row) and the recruit buttons (hood: Recruit
    /// as New Lieutenant, Pay Demand, Recruit to Team, Recruit to Pool; others: Pay Demand, Recruit) and the close
    /// button (zone 165, back to the Lieutenants page). The left page stays the whole Lieutenants left page (set_pages
    /// (0, 6) keeps left page 3: drawn by 0x46FD00, its per-frame states 0x5E6C20 and hit test 0x58F810 have no
    /// right-page-6 case), so its card buttons stay live; its tabs choose the shown slot `+0x13C`, the "Recruit to
    /// Team" lieutenant. Button states (0x473B40 / 0x5E8140): new lieutenant `+0x1484`, Pay Demand `+0x1485`, team
    /// `+0x1486`, pool / Recruit `+0x1482`, Hire All `+0x1487` (see the buttons below). `+0x1482` is never 2 here:
    /// 0x5FF5E0 stores 2 only after its `Organiser_set_pages(0, 2)` for an empty pool on page 5, which has already set
    /// `+0x118` = 2.
    fn recruit_rec(&mut self, f: &mut Frame, art: &Art, s: &Session) -> bool {
        let (Some(oa), Some(p)) = (org_art::get(), crate::org_rec::recruit_page()) else { return false };
        use crate::org_rec::{draw_btn, draw_group, draw_spr};
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let g = player_gang(s);
        let go = w.obj(g);
        // Left page: the recruit-team lieutenant.
        let lts: Vec<ObjId> = ["t1f_a", "t1f_b"].iter().flat_map(|l| go.child_list(l).iter().copied()).collect();
        self.lt_sync(s);
        let team = self.lt.or_else(|| lts.first().copied());
        // The left page stays the Lieutenants page (0x418230: set_pages(0, 6)) with report tab 5 pressed; its tabs
        // choose the shown slot `+0x13C`, the recruit-team lieutenant. Run 34: before, a disabled card with
        // front-end lines (the candidates-found line, the recruit-team tab).
        let mut pay_of = None;
        if let Some(l) = team {
            if self.lt_card(f, art, s, l, false) {
                let hood = self.lt_left_rest(f, art, s, l, Btn::TeamLt);
                pay_of = Some((l, hood));
            }
        }
        // run 78 h: `Organiser_draw` 0x46FAD0's left page 3 goes on with the clipboard (`Org_draw_common_b`) and the
        // business panel 0x473A70 under the right page (the clipboard button works here; before, the clipboard
        // opened undrawn)
        self.clip_draw(f, art);
        self.biz_draw(f, art, s);
        let mut lists = rec_lists(s);
        // An empty category falls back to the first one with candidates (`Org_recruit_first_cat` 0x418230).
        if lists[usize::from(self.rec_cat.min(2))].is_empty() {
            self.rec_cat = rec_first_cat(s);
            self.rec_fill = None;
        }
        let cat = usize::from(self.rec_cat.min(2));
        // GU27: the cards may still be those of the category before (no refill after 0x418230)
        let fill = usize::from(self.rec_fill.unwrap_or(self.rec_cat).min(2));
        let sortable = self.rec_sort_enabled && cat == 2 && fill == 2;
        let sort = self.rec_sort.filter(|_| sortable);
        if let Some(k) = sort {
            // Keep ties in their original order. Unlike the pool, never truncate the candidate list.
            lists[fill].sort_by_key(|&id| std::cmp::Reverse(hood_sort_key(w, id, k as usize)));
        }
        let ids = &lists[fill];
        // 0x601760: back by 4 while the position is past the list's end (run 78 h; before, to a multiple of 4)
        while self.rec_scroll > 0 && self.rec_scroll >= ids.len() {
            self.rec_scroll = self.rec_scroll.saturating_sub(4);
        }
        draw_spr(f, oa, p.bg, 0, ox, oy);
        let states = [0, 1, 2].map(|c| if lists[c].is_empty() { 2 } else { u8::from(c == cat) });
        let boxes = draw_group(f, oa, &p.tabs, &states, ox, oy);
        for (c, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            if states.get(c) == Some(&0) {
                self.buttons.push((x, y, bw, bh, Btn::RecCat(c as u8)));
            }
        }
        if cat == 2 {
            let (x, y, bw, bh) = draw_btn(f, oa, p.extra, u8::from(self.armed == Some(Btn::Act(Act::HireAll))), ox, oy);
            self.buttons.push((x, y, bw, bh, Btn::Act(Act::HireAll)));
        }
        let shown: Vec<ObjId> = ids.iter().skip(self.rec_scroll).take(4).copied().collect();
        let prev = art.ink.get();
        let gi = s.player() as u8;
        for (c, &id) in p.cards.iter().zip(&shown) {
            draw_spr(f, oa, c.card, 0, ox, oy);
            let (px, py) = c.portrait.at(f, ox, oy);
            if sort.is_some() {
                self.rec_previews.draw_preview(f, &oa.rgb, w, id, px, py);
            } else {
                self.faces.draw(f, &oa.rgb, w, id, px, py);
            }
            // run 78 h: the card's zone 0xA6 + i is its portrait's box (0x590FD0: 0x62B0F0 with the record at card +0x8E,
            // (484, 56 + 86 i) 80 x 80); the rest of the card is background (before, the whole card selected). Zone
            // 0xDE, the same box, starts drag item 6 (0x5E8140, ltdrag.rs).
            let n = crate::portrait::SIZE;
            self.buttons.push((px, py, n, n, Btn::Person(id)));
            self.lt_drag_src.push((px, py, n, n, 6, id));
            if self.sel == Some(id) {
                draw_spr(f, oa, c.sel, 0, ox, oy);
            }
            draw_spr(f, oa, c.plate, 0, ox, oy);
            draw_spr(f, oa, c.paybox, 0, ox, oy);
            let mut texts = Vec::new();
            if let Some((first, nick, last)) = crate::names::parts(w, id) {
                texts.push((c.names[0], first.to_string()));
                texts.push((c.names[1], format!("`{nick}'")));
                texts.push((c.names[2], last.to_string()));
            }
            let demand = actions::wage_inputs(w, id, gi).map_or(0, |i| sim::hoods::wage_demand(&i));
            texts.push((c.wage, format!("${demand}")));
            for (rec, t) in texts {
                art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                card_text(f, art, rec, (ox, oy), &t, None);
            }
        }
        if self.rec_scroll > 0 {
            let (x, y, bw, bh) = draw_btn(f, oa, p.up, u8::from(self.armed == Some(Btn::RecScroll(-4))), ox, oy);
            self.buttons.push((x, y, bw, bh, Btn::RecScroll(-4)));
        }
        if ids.len() > self.rec_scroll + 4 {
            let (x, y, bw, bh) = draw_btn(f, oa, p.down, u8::from(self.armed == Some(Btn::RecScroll(4))), ox, oy);
            self.buttons.push((x, y, bw, bh, Btn::RecScroll(4)));
        }
        if !shown.is_empty() {
            draw_spr(f, oa, p.panel, 0, ox, oy);
        }
        let selected = self.sel.filter(|id| shown.contains(id));
        // A rival officer can appear here with only a single rating, not the eleven hood labels.
        let full_panel = selected.is_none_or(|id| w.obj(id).class == Class::Hood);
        if sortable && full_panel && !shown.is_empty() && !self.rec_pay {
            // The labels remain clickable before a portrait is selected. Do not cover the pay panel.
            for (k, (rec, name)) in p.labels.iter().enumerate() {
                let (x, y) = rec.at(f, ox, oy);
                let (sx, _) = p.stars[k].0[0].at(f, ox, oy);
                let h = p.labels.get(k + 1).map_or(16, |(next, _)| next.at(f, ox, oy).1 - y);
                let active = sort == Some(k as u8);
                if active {
                    f.fill(x - 2, y + 3, sx - x, h, 0xF2CE83);
                    // A descending marker, clear of the name and the first star.
                    for dy in 0..4 {
                        f.fill(sx - 13 + dy, y + 9 + dy, 7 - dy * 2, 1, 0x583519);
                    }
                }
                if selected.is_none() {
                    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                    f.text(art, x, y, name);
                    if k == 0 {
                        f.text(art, sx, y, if sort.is_some() { "Best first" } else { "Sort by skill" });
                    }
                }
                self.buttons.push((x - 2, y + 3, sx - x, h, Btn::RecSort(k as u8)));
            }
        }
        if let Some(id) = selected {
            let hood = w.obj(id).class == Class::Hood;
            // the button set is the tab's (0x590FD0 / 0x473B40: `+0x36F8` == 2), the skills rows the card's class
            // (0x473B40: class 0x1D); they differ with GU27's stale cards and for a 0x1F candidate (a rival HQ
            // lieutenant won over by a Recruit order) under the Hoods tab. Run 78 j: he gets the four hood buttons
            // (before, the port gave him Pay Demand and a Recruit as lieutenant); their releases (0x5EDC40 / 0x5EDE80 /
            // 0x5EE040) do nothing for his class, so only Hire All (0x681980, GU17) takes him
            let hood_btns = cat == 2;
            let bars = skill_bars(w, id);
            // (label, row): a hood shows the 11 rows; the others Intelligence in the last row.
            let rows: Vec<(usize, usize)> = if hood { (0..11).map(|k| (k, k)).collect() } else { vec![(0, 10)] };
            for (k, row) in rows {
                let rec = p.labels[row].0;
                art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                let label = &p.labels[k].1;
                // Leave a visible gutter between the three compact headings.
                if f.small && org_art::game_dir().is_some_and(|g| g.is_independent())
                    && !art.tip_font.is_empty() && Frame::ctext_width(&art.tip_font, label) + 2 <= rec.r640.w
                {
                    let (x, y) = rec.at(f, ox, oy);
                    let (px, py) = f.map(x, y);
                    f.ctext(&art.tip_font, oa.ink(rec.r800.ink[0].0), px, py, label);
                } else {
                    card_text(f, art, rec, (ox, oy), label, None);
                }
                let Some(&v) = bars.get(k) else { continue };
                if self.skill_tips { crate::order_skills::Topic::Rating(k).label(f, rec, ox, oy); }
                let (full, half) = &p.stars[row];
                rating(f, oa, ox, oy, v, self.skill_tips.then_some(k), full.iter().copied().zip(half.iter().copied()));
            }
            // The page update 0x5E8140: Recruit as New Lieutenant `+0x1484` = 2 with 8 lieutenants (`+0x138`);
            // Recruit to Team `+0x1486` = 2 when the shown slot `+0x13C` has no lieutenant or 9 squad cards (slot
            // `+0x20`, [`squad_rows`]), back to 0 only from 2 (which also ends the GU16 hold).
            let new_lt = (lts.len() < 8).then_some(Act::Hire(Hire::Lieutenant));
            let team_act = team.filter(|&l| squad_rows(w, l).len() < 9).map(|l| Act::Hire(Hire::Team(l)));
            if team_act.is_none() {
                self.rec_team_held = false;
            }
            let btns: Vec<(crate::org_rec::Pair<crate::org_rec::BtnRec>, Option<Act>)> = if hood_btns {
                vec![
                    (p.new_lt, new_lt),
                    (p.pay, None),
                    (p.team, team_act),
                    (p.pool, Some(Act::Hire(Hire::Pool))),
                ]
            } else {
                // `+0x8B2` is zone 0x9B, Recruit to Pool (0x5EE040)
                vec![(p.pay, None), (p.hire, Some(Act::Hire(Hire::Pool)))]
            };
            for (b, a) in btns {
                // Pay Demand (`+0x888`): pressed while its panel is open. Others without an action (no lieutenant
                // for the team): disabled.
                if b.r800 == p.pay.r800 {
                    let (x, y, bw, bh) = draw_btn(f, oa, b, u8::from(self.rec_pay), ox, oy);
                    self.buttons.push((x, y, bw, bh, Btn::RecPay));
                    continue;
                }
                let st = match a {
                    Some(Act::Hire(Hire::Team(_))) if self.rec_team_held => 1,
                    Some(a) => u8::from(self.armed == Some(Btn::Act(a))),
                    None => 2,
                };
                let (x, y, bw, bh) = draw_btn(f, oa, b, st, ox, oy);
                if let Some(a) = a {
                    self.buttons.push((x, y, bw, bh, Btn::Act(a)));
                }
            }
            // 0x473B40: the pay editor of the hood-list records (`+0x13CC + 0x8C8`) shows the candidate's
            // `Hood_wage_demand` towards the player's gang (not the offer `+0x4138`) and the gang's cash; Increase /
            // Decrease are drawn but change nothing that is shown.
            if let (true, Some(hl)) = (self.rec_pay, crate::org_rec::hoodlist_page()) {
                let pr = &hl.pay;
                let (x, y, bw, bh) = draw_spr(f, oa, pr.panel, 0, ox, oy);
                self.buttons.push((x, y, bw, bh, Btn::PayStep(0)));
                for b in [pr.up, pr.down] {
                    let (x, y, bw, bh) = draw_btn(f, oa, b, 0, ox, oy);
                    self.buttons.push((x, y, bw, bh, Btn::PayStep(0)));
                }
                let demand = actions::wage_inputs(w, id, gi).map_or(0, |i| sim::hoods::wage_demand(&i));
                crate::org_rec::draw_money(f, oa, pr.offer_digits, pr.offer_pos, pr.offer_size, ox, oy, i32::from(demand));
                draw_spr(f, oa, pr.cash_panel, 0, ox, oy);
                let cash = sim::week::gang_data(w, s.player()).cash as i32;
                crate::org_rec::draw_money(f, oa, pr.cash_digits, pr.cash_pos, pr.cash_size, ox, oy, cash);
            }
        }
        art.ink.set(prev);
        let (x, y, bw, bh) = draw_btn(f, oa, p.close, 0, ox, oy);
        self.buttons.push((x, y, bw, bh, Btn::Page(Page::Lieutenants)));
        // the pay editors of 0x471280 (`Org_draw_common_left`, after the right page's 0x473B40): the lieutenant's (zone
        // 0x6A) and the hood card's (0x70) open here too
        if let Some((l, hood)) = pay_of {
            self.lt_pay_draw(f, s, l, hood);
        }
        true
    }

    fn accountant(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let gd = sim::week::gang_data(&s.world, s.player());
        let v = |x: u32| x as i32;
        // Front-end text page without the organiser art: the gang record's money fields (formats `Gang` docs; the
        // open meanings of +0x500 / +0x504 / +0x508 are tracked there).
        let lines = [
            format!("Cash (+0x514): ${}", v(gd.cash)),
            String::new(),
            format!("Legal income (+0x4F0): ${}", v(gd.legal_income)),
            format!("Illegal income (+0x4F4): ${}", v(gd.illegal_income)),
            format!("Other income (+0x4F8): ${}", v(gd.other_income)),
            format!("Wages (+0x4FC): ${}", v(gd.wages)),
            format!("Expense E (+0x500): ${}", v(gd.f_500)),
            format!("Expense F (+0x504): ${}", v(gd.f_504)),
            format!("Expense G (+0x508): ${}", v(gd.f_508)),
            format!("Tax due (+0x50C): ${}", v(gd.tax)),
            format!("Tax paid (+0x510): ${}", v(gd.tax_paid)),
            format!("Allowance (+0x518): ${}", v(gd.allowance)),
            format!("Gang size (+0x528): {}", v(gd.size)),
        ];
        let g = player_gang(s);
        let acc = s.world.obj(g).child_list("t1a").first().copied();
        if let (Some(_), Some(_)) = (org_art::get(), accountant::page_recs()) {
            // 0x4747C0 (the card, or the "no accountant" sprite `+0x20`), its tabs / panels, the clipboard; the right
            // page 2 / 4 (map) or 7 (finance sheet) (accountant.rs)
            match (acc, crate::org_rec::accountant_card()) {
                (Some(a), Some(c)) => {
                    self.sel = Some(a);
                    let evade = actions::evade_tax(&s.world, a);
                    self.staff_card(f, art, s, a, c, evade, false);
                }
                _ => self.acc_no_card(f),
            }
            self.acc_right(f, art, s);
            self.acc_panel(f, s);
            self.acc_panels(f, art, s);
            self.clip_draw(f, art);
            // the Audit job card over the left page (0x4735E0 after the page, audit_card.rs) and the pay editor
            // (0x471280, run 80 g)
            self.audit_card_draw(f, art, s, false);
            self.acc_pay_draw(f, s);
            return;
        }
        // Without the book art: the card (org_rec records) is at the top and the finance rows follow below it.
        let y0 = match (acc, crate::org_rec::accountant_card(), org_art::get()) {
            (Some(a), Some(c), Some(_)) => {
                self.sel = Some(a);
                let evade = actions::evade_tax(&s.world, a);
                self.staff_card(f, art, s, a, c, evade, false);
                self.oy + CARD_BOTTOM
            }
            _ => self.t,
        };
        for (i, l) in lines.iter().enumerate() {
            f.text(art, self.l, y0 + ROW * i as i32, l);
        }
        let x = self.r;
        match acc {
            Some(a) => {
                if self.sel != Some(a) {
                    self.sel = Some(a);
                }
                self.details(f, art, s, x, self.t);
            }
            None => {
                f.text(art, x, self.t, "No accountant (hire one on the Recruit page).");
            }
        }
        // 0x4747C0: Reports / Orders, the report tabs (Bribes / Police on Payroll open the clipboard), the clipboard
        // button; then the clipboard itself (clipboard.rs)
        self.acc_panel(f, s);
        self.clip_draw(f, art);
    }

    /// The Gangs (Diplomacy) left page from the original records (`org_rec::DiplomacyPage`, `Org_draw_diplomacy_left`
    /// 0x4785D0): the gang tab group (a gang that is out is disabled), the boss card of the selected gang (portrait,
    /// first name / nickname / surname, header, plate), the information panel with the five stance buttons (zones
    /// 100..104: a click makes the player's offer, kind 0x2D) and two marks: the player's offer to the gang (record
    /// `+0x15E`, the player gang's `+0x4BF + g`, so it moves with a click) and the gang's stance towards the player
    /// (`+0x17C`, in its colour, gang g's `+0x4BB + player`; run 79 k). The player's own gang shows the card
    /// and the panel without marks and buttons that act. The Unattached tab (4) shows the panel and buttons only.
    /// The informer tabs (group `+0x370`, run 12) open the informer view: his card, five gang tick buttons, the
    /// text of 0x751370 ([`snitch_text`]) and, on the right page, the price panel ([`Organiser::price_panel`]).
    /// The right page 0xE (0x478C90) is [`Organiser::gangs_right_rec`], decoded in run 11 (hood-list records).
    /// Texts `+0x42E0..+0x4310` are set by 0x750E00 (first name, `"nick"`, surname, boss `+0x2BC`; the boss object
    /// is the Gang, so `+0x2BC` = `Gang::f_2bc`, the short gang name of `new_game`). Run 49 f4: the arrested overlay
    /// `+0x30` is drawn when the boss's `+0x84` has bit 7, before the plate (which stays).
    /// The Map group `+0x360` (one button, state `+0x4500`, run 49 f6) switches the right page to the Rooftop View
    /// ([`Organiser::gangs_map`]). `+0x4503` and the tick index `+0x4569..` are never written (run 49 f5 / f6, raw
    /// scans of .text: `+0x4503` is read at 0x4786B5, 0x479A25 and 0x592E48 only), so both are heap residue of the
    /// uncleared organiser block; `+0x4503` is taken as on (the informer view shown), the ticks as 0 (bug GU14).
    fn gangs_rec(&mut self, f: &mut Frame, art: &Art, s: &Session) -> bool {
        let (Some(oa), Some(p)) = (org_art::get(), crate::org_rec::diplomacy_page()) else { return false };
        use crate::org_rec::{draw_btn_b4, draw_group, draw_spr, draw_spr_pal};
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let me = s.player();
        let n = w.gang_count();
        let tab = self.ui_tab(w);
        draw_spr(f, oa, p.bg, 0, ox, oy);
        // the tab positions: gangs 0..3 and the unattached hoods (4); Fan, more than four gangs (run 82 aa): one
        // narrow tab per gang and the unattached tab last ([`tab_of_pos`])
        let wide = n > sim::gang_slots::ORIGINAL_GANGS;
        let count = if wide { n + 1 } else { 5 };
        let mut states = vec![0u8; count];
        for (pos, st) in states.iter_mut().enumerate() {
            let t = tab_of_pos(pos, count);
            if t != TAB_UNATTACHED {
                let g = gang_of_tab(w, t);
                if g >= n || !sim::week::gang_alive(w, g) {
                    *st = 2;
                }
            }
        }
        let listed = sim::informer::available(w);
        if self.informer.is_some_and(|i| usize::from(i) >= listed.len()) {
            self.informer = None;
        }
        if self.informer.is_none() {
            if let Some(pos) = (0..count).find(|&pos| tab_of_pos(pos, count) == tab) {
                states[pos] = 1;
            }
        }
        let boxes = if wide {
            let colours: Vec<usize> = (0..n).map(|g| crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, g).gang_index))).collect();
            narrow_tabs(f, oa, &p.tabs, &states, &colours, ox, oy)
        } else {
            draw_group(f, oa, &p.tabs, &states, ox, oy)
        };
        for (pos, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            if states[pos] != 2 {
                self.buttons.push((x, y, bw, bh, Btn::GangTab(tab_of_pos(pos, count))));
            }
            // run 82 ao: the narrow tabs' tooltips (the original tabs' gang names, the unattached-hoods one, for gangs
            // 0..3 and the unattached tab, a text in the colour's name for gangs 4..7)
            if wide {
                let at = f.map(x, y);
                let at = (at.0 + 5, at.1 - 10);
                let rec = if f.small { p.tabs.rec.r640 } else { p.tabs.rec.r800 };
                if pos + 1 == count || pos < 4 {
                    let src = if pos + 1 == count { p.tabs.items.r800.len().saturating_sub(1) } else { pos } as u16;
                    if rec.tip != 0 {
                        crate::org_rec::tip_push(crate::org_rec::RecTip { r: (x, y, bw, bh), id: rec.tip + src, at, help: if rec.help == 0 { 0 } else { rec.help + src } });
                    }
                } else {
                    let c = crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, pos).gang_index));
                    crate::org_rec::tip_push_text((x, y, bw, bh), at, format!("{} Gang", crate::gang_colour::NAMES[c]));
                }
            }
        }
        // the Map button (group `+0x360`, state `+0x4500`; 0x4786A0)
        if let Some(&(x, y, bw, bh)) = draw_group(f, oa, &p.map, &[u8::from(self.gangs_map)], ox, oy).first() {
            self.buttons.push((x, y, bw, bh, Btn::GangsMap));
        }
        draw_spr(f, oa, p.card, 0, ox, oy);
        // Informer view (`+0x4503`, heap residue taken as on, run 49 f6; run 47 v5: no write by displacement, not in the
        // ctor's cleared ranges (0x5FC3B9 / 0x5FC3C7), Organiser_set_pages writes only `+0x4500`, 0x5ECBA0 only
        // `+0x4501` / `+0x4502`; it gates the draw (0x4786BD) and the clicks (0x592E48) of this view): the
        // selected informer's card, tick buttons and text, then the informer tabs (states `+0x4528..+0x452A`: listed
        // 0 by the list builder (0x751295), others never written there; `Org_informer_accept` 0x751820 sets all three to 2; no ctor
        // write, so heap residue until then, taken as 2 (run 49 f6); selected 1).
        if let (Some(rec), Some(sn)) = (p.snitch.as_ref(), self.snitch(w, me)) {
            draw_spr(f, oa, rec.panel, 0, ox, oy);
            draw_spr(f, oa, rec.inner, 0, ox, oy);
            // Fan, more than four gangs (run 82 ac): one narrow tick per gang (gangs 4..7: the gold tick's art,
            // its red shades in the gang's colour; the mark the red one's) and the unattached one last
            if wide {
                let mut slots: Vec<usize> = (0..n).map(sim::informer::gang_slot).collect();
                slots.push(4);
                // (`--fix-bug GU14`: the own slot blank and not clickable, as below)
                let own = |k: usize| sim::informer::slot_gang(k) == me && crate::fixes::global().has("GU14");
                let bands: Vec<(usize, u8, usize, Option<usize>, bool)> = slots
                    .iter()
                    .map(|&k| match k {
                        _ if art.print_ui && k != 4 => {
                            let g = sim::informer::slot_gang(k);
                            let c = crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, g).gang_index));
                            let src = crate::gang_colour::source(c);
                            (src, u8::from(own(k)), src, Some(c), self.ticks[k])
                        }
                        0..=4 => (k, u8::from(own(k)), k, None, self.ticks[k]),
                        _ => {
                            let c = crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, sim::informer::slot_gang(k)).gang_index));
                            (3, u8::from(own(k)), 0, Some(c), self.ticks[k])
                        }
                    })
                    .collect();
                let boxes = narrow_ticks(f, oa, &rec.ticks, &rec.marks, &bands, ox, oy);
                for ((&k, &(x, y, bw, bh)), band) in slots.iter().zip(&boxes).zip(&bands) {
                    if !own(k) {
                        self.buttons.push((x, y, bw, bh, Btn::Tick(k as u8)));
                    }
                    // run 82 ao: the tooltips, the original ticks' gang-information ones for gangs 0..3 and
                    // the unattached hoods, a text in the colour's name for gangs 4..7
                    match band.3.filter(|_| k > 4) {
                        None => {
                            if let Some(&b) = rec.infos.get(k) {
                                crate::org_rec::tip_btn(f, b, (x, y, bw, bh), ox, oy);
                            }
                        }
                        Some(c) => {
                            let at = f.map(x, y);
                            crate::org_rec::tip_push_text((x, y, bw, bh), (at.0 + 5, at.1 - 10), format!("Information on {} Gang", crate::gang_colour::NAMES[c]));
                        }
                    }
                }
            }
            for (k, &t) in rec.ticks.iter().enumerate().filter(|_| !wide) {
                // `+0x4569 + k`: the sprite index (draw 0x47871B..) and, non-zero, state 2 = not clickable (click test
                // 0x592D85..). Never written (run 49 f5: a raw scan of .text for displacements 0x4560..0x456F finds
                // only these reads; the one pointer into the area, 0x5ECC91 `lea [esi+0x4560]` -> `+0x42D8`, is the
                // press state of `+0x4560`), so it is the uncleared heap of the organiser (taken as 0): every gang
                // slot, the player's own too, can be ticked (bug GU14; `--fix-bug GU14`: the own slot index 1, off).
                // 0x751820 resolves the tick's colour to the gang before revealing its hoods.
                let gang = gang_of_tab(w, k as u8);
                let slot = sim::informer::gang_slot(gang);
                let idx = u8::from(gang == usize::MAX || (gang == me && crate::fixes::global().has("GU14")));
                let (x, y, bw, bh) = draw_spr(f, oa, t, idx, ox, oy);
                if idx == 0 {
                    self.buttons.push((x, y, bw, bh, Btn::Tick(slot as u8)));
                }
                if let Some(&b) = rec.infos.get(k) {
                    crate::org_rec::tip_btn(f, b, (x, y, bw, bh), ox, oy);
                }
                if self.ticks.get(slot) == Some(&true) {
                    draw_spr(f, oa, rec.marks[k], 0, ox, oy);
                }
            }
            let (px, py) = p.portrait.at(f, ox, oy);
            self.faces.draw(f, &oa.rgb, w, sn.inf, px, py);
            let prev = art.ink.get();
            let mut texts = vec![(p.names[0], sn.first.clone()), (p.names[1], sn.last.clone())];
            let wrap_w = if art.print_ui && f.small {
                // Leave a little stock inside the compact pad's right edge.
                rec.texts[0].r640.w - 4
            } else {
                rec.texts[0].r800.w
            };
            let lines = pages::wrap(art, &sn.text, wrap_w);
            texts.extend(rec.texts.iter().zip(lines).map(|(&r, l)| (r, l)));
            draw_spr(f, oa, p.plate, 0, ox, oy);
            draw_spr(f, oa, rec.text_panel, 0, ox, oy);
            for (r, t) in texts {
                art.ink.set(Some(oa.ink(r.r800.ink[0].0)));
                let (x, y) = r.at(f, ox, oy);
                f.text(art, x, y, &t);
            }
            art.ink.set(prev);
        }
        let mut inf_states = [2u8; 3];
        for (i, st) in inf_states.iter_mut().enumerate().take(listed.len()) {
            *st = if self.informer == Some(i as u8) { 1 } else { 0 };
        }
        let boxes = draw_group(f, oa, &p.unatt, &inf_states, ox, oy);
        for (i, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            if inf_states.get(i) == Some(&0) {
                self.buttons.push((x, y, bw, bh, Btn::Informer(i as u8)));
            }
        }
        if self.informer.is_some() {
            return true;
        }
        let panel = draw_spr(f, oa, p.panel, 0, ox, oy);
        draw_spr(f, oa, p.panel_inner, 0, ox, oy);
        // The unattached roster has no boss or diplomatic offers. Independent mode labels it and hides the offers;
        // Legacy keeps its panel and buttons as they were.
        if tab == TAB_UNATTACHED && org_art::game_dir().is_some_and(|g| g.is_independent()) {
            let (x, y) = p.header.at(f, ox, oy);
            let prev = art.ink.replace(Some(oa.ink(p.header.r800.ink[0].0)));
            f.text(art, x, y, "Unattached hoods");
            art.ink.set(prev);
            return true;
        }
        let g = self.tab_gang(w);
        for (k, &b) in p.stance.iter().enumerate() {
            let (x, y, bw, bh) = draw_btn_b4(f, oa, b, 0, ox, oy);
            if g != me && g < n {
                self.buttons.push((x, y, bw, bh, Btn::Offer(g as u8, k as u8)));
            } else if g == me {
                self.buttons.push((x, y, bw, bh, Btn::OfferSelf(k as u8)));
            }
        }
        if g >= n {
            return true;
        }
        let boss = w.gangs[g].boss;
        let (px, py) = p.portrait.at(f, ox, oy);
        self.faces.draw(f, &oa.rgb, w, boss, px, py);
        let gd = sim::week::gang_data(w, g);
        let mut texts = Vec::new();
        for (rec, line) in p.names.iter().zip(boss_lines(gd)) {
            texts.push((*rec, line));
        }
        texts.push((p.header, gang_header(&gd.f_2bc)));
        let prev = art.ink.get();
        for (rec, t) in texts {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &t);
        }
        art.ink.set(prev);
        // Boss arrested (person `+0x84` bit 7, 0x4785D0): the overlay `+0x30`, then the plate as always.
        if w.obj(boss).data.hood_base().is_some_and(|h| h.flags & 0x80 != 0) {
            draw_spr(f, oa, p.arrested, 0, ox, oy);
        }
        draw_spr(f, oa, p.plate, 0, ox, oy);
        if g != me {
            if (self.show_personalities || self.enhanced_diplomacy)
                && !w.shared && sim::week::gang_alive(w, g) && sim::week::gang_is_ai(w, g)
            {
                let scores = self.enhanced_diplomacy.then(|| (sim::week::gang_hostility(gd)[me], s.diplomacy.change[g]));
                personality::draw(f, art, panel, self.show_personalities.then_some(gd.personality), scores);
            }
            // run 79 k (owner play-test: the marker did not move with a stance click): 0x4785D0 draws record
            // `+0x15E + 6 * v` at v = 0x74EF10(g) = the player gang's `+0x4BF + g` (the offer the stance buttons
            // write, 0x74EF40 from 0x680xxx), and `+0x17C + 0x1E * g + 6 * v` at v = 0x74EF70(g) = gang g's
            // `+0x4BB + player` (its stance towards us). Before, the port read the two fields the other way round
            // (our stance `+0x4BB` and their offer `+0x4BF`), so a click never moved our marker.
            let (ours, theirs) = stance_marks(w, me, g);
            draw_spr(f, oa, p.ours[ours], 0, ox, oy);
            if let Some(m) = p.theirs.get(usize::from(tab)) {
                draw_spr(f, oa, m[theirs], 0, ox, oy);
            } else if let Some(m) = p.theirs.first() {
                // Fan, gangs 4..7 (run 82 aa): gang 0's mark in the gang's colour (the red art remapped)
                let c = crate::gang_colour::slot(w, usize::from(sim::week::gang_data(w, g).gang_index));
                draw_spr_pal(f, oa, m[theirs], 0, ox, oy, &crate::gang_colour::palette(&oa.rgb, c));
            }
        }
        true
    }

    fn open_informer(&mut self, index: u8) {
        self.informer = Some(index);
        self.clip.open = false;
        // Only the roster draws the offer and registers its Accept and Reject buttons.
        self.gangs_map = false;
        self.gangs_plan = false;
    }

    fn gangs(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.gangs_rec(f, art, s) {
            // 0x46FAD0 draws the common clipboard after the left page, not a second, static roster.
            if self.informer.is_none() {
                if !self.clip.open {
                    self.gang_clipboard(s);
                }
                self.clip_draw(f, art);
            }
            if self.gangs_map && self.gangs_plan {
                // right page 2: the City Plan window (accountant.rs `acc_map`, run 77 b)
                self.acc_map(f, art, s);
            } else if self.gangs_map {
                // right page 4: the Rooftop View window and its tools (ltmap.rs)
                self.roof_page(f, art, s, false);
            } else if !self.gangs_right_rec(f, art, s) {
                self.gangs_right(f, art, s);
            }
            return;
        }
        let w = &s.world;
        let me = s.player();
        let mut y = self.t;
        for i in 0..w.gangs.len() {
            // Two gangs per page of the book (one column without the art).
            let book = org_art::get().is_some();
            let gx = if i >= 2 && book { self.r } else { self.l };
            let edge = if book { gx + 320 } else { self.right_edge };
            if i == 2 && gx == self.r {
                y = self.t;
            }
            let d = sim::week::gang_data(w, i);
            let alive = sim::week::gang_alive(w, i);
            let who = if i == me { "you" } else if sim::week::gang_is_ai(w, i) { "computer" } else { "human" };
            let blocks = sim::week::territory_grid(d).data.iter().map(|b| b.count_ones()).sum::<u32>();
            f.text(
                art,
                gx,
                y,
                &format!("{} [{who}]{}", gang_name(w, i), if alive { "" } else { " (out)" }),
            );
            y += ROW;
            let size = sim::hoods::gang_size(w, w.gangs[i].boss);
            f.text(art, gx + 16, y, &format!("cash ${}  people {size}  blocks {blocks}", d.cash as i32));
            y += ROW;
            if i != me {
                let mine = sim::week::gang_data(w, me);
                let stance = mine.stance[i];
                let theirs = d.stance[me];
                let offer = mine.diplomacy_offer[i];
                let name = |v: u8| STANCES.get(v as usize).copied().unwrap_or("?");
                f.text(art, gx + 16, y, &format!("ours {}, theirs {}; offer:", name(stance), name(theirs)));
                y += ROW + 2;
                let mut x = gx + 16;
                for (k, st) in STANCES.iter().enumerate() {
                    if x + Frame::text_width(art, st) + 14 > edge {
                        x = gx + 16;
                        y += 22;
                    }
                    x += self.button(f, art, x, y, st, offer as usize == k, Btn::Offer(i as u8, k as u8)) + 4;
                }
                y += 30;
            }
            y += 4;
        }
    }

    /// The Gangs right page from the original records (`org_rec::HoodListPage`, `Org_draw_gangs_right` 0x478C90):
    /// the hoods of the selected gang that the player's gang knows ([`gangs_hoods`]), four at a time
    /// (`Org_gangs_cards_build` 0x750EF0) with the selected skill tab (`+0x44F8`, zones 743..753) as stars on each
    /// card; a selected card opens the panel with its 11 skills and the five buttons drawn disabled.
    /// The scroll (zones 231 / 232, on release in 0x5ECBA0 l. ~5738): `+0x44F4` -/+ 4, not below 0 (run 49 f6).
    /// The Unattached tab (gang 4) is the other branch of 0x74FE30 ([`gangs_hoods`]); button `+0x91E` (zone 0xA5,
    /// a second Map button) and the underpaid name ink are in [`Self::hood_list_rec`] (run 49 f7).
    fn gangs_right_rec(&mut self, f: &mut Frame, art: &Art, s: &Session) -> bool {
        if crate::org_rec::hoodlist_page().is_none() || org_art::get().is_none() {
            return false;
        }
        let ids = self.gangs_ids(s);
        let drawn = self.hood_list_rec(f, art, s, ids, false);
        if drawn {
            self.price_panel(f, s);
        }
        drawn
    }

    /// The Gangs page's tab as a [`Btn::GangTab`] value: 0..3 gangs 0..3, [`TAB_UNATTACHED`] (4) the unattached
    /// hoods, 5..=8 gangs 4..7 (Fan, more than four gangs, run 82 aa). In a game of up to four gangs the original's
    /// `+0x42B4` clamped to 4.
    fn ui_tab(&self, w: &World) -> u8 {
        let t = self.gang_tab.unwrap_or(0);
        if w.gang_count() > sim::gang_slots::ORIGINAL_GANGS {
            t.min(w.gang_count() as u8)
        } else {
            t.min(4)
        }
    }

    /// The gang of the Gangs page's tab, or `sim::informer::UNATTACHED` for the unattached tab.
    fn tab_gang(&self, w: &World) -> usize {
        gang_of_tab(w, self.ui_tab(w))
    }

    /// The hood list of the Gangs page's tab and skill (all entries, unscrolled).
    fn gangs_ids(&self, s: &Session) -> Vec<ObjId> {
        let w = &s.world;
        let n = w.gang_count();
        let tab = self.tab_gang(w);
        let skill = usize::from(self.gang_skill.min(10));
        if !(tab < n || self.ui_tab(w) == TAB_UNATTACHED) {
            return Vec::new();
        }
        let keys = gangs_keys(w, tab, s.player(), skill);
        let mut c = self.gang_order.borrow_mut();
        match &*c {
            Some((k, ids)) if *k == keys => ids.clone(),
            _ => {
                let ids = exchange_order(keys.clone());
                *c = Some((keys, ids.clone()));
                ids
            }
        }
    }

    /// The (at most four) hoods on the Gangs page's cards at its scroll.
    fn gangs_shown(&self, s: &Session) -> Vec<ObjId> {
        let ids = self.gangs_ids(s);
        let scroll = list_scroll(self.gang_scroll, ids.len(), false);
        ids.into_iter().skip(scroll).take(4).collect()
    }

    /// The informer's price panel over the right page (0x478C90's tail, records `+0x442..+0x49C`): shown while an
    /// informer is selected and his price is above 0 (`+0x4568`); price and the player's cash as `Org_draw_money`
    /// counters, Accept (state 2 when the cash is short, `+0x4560`) and Reject.
    fn price_panel(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(rec)) = (org_art::get(), crate::org_rec::diplomacy_page().and_then(|p| p.snitch.as_ref())) else {
            return;
        };
        let w = &s.world;
        let me = s.player();
        let Some(sn) = self.snitch(w, me) else { return };
        if sn.price == 0 {
            return;
        }
        use crate::org_rec::{draw_btn, draw_money, draw_spr};
        let (ox, oy) = (self.ox, self.oy);
        let cash = sim::week::gang_data(w, me).cash as i32;
        draw_spr(f, oa, rec.price_panel, 0, ox, oy);
        draw_money(f, oa, rec.price_digits, rec.price_pos, rec.price_size, ox, oy, sn.price);
        draw_spr(f, oa, rec.cash_label, 0, ox, oy);
        draw_money(f, oa, rec.cash_digits, rec.cash_pos, rec.cash_size, ox, oy, cash);
        draw_spr(f, oa, rec.title, 0, ox, oy);
        let short = cash < sn.price;
        let (x, y, bw, bh) = draw_btn(f, oa, rec.accept, if short { 2 } else { 0 }, ox, oy);
        if !short {
            self.buttons.push((x, y, bw, bh, Btn::SnitchAccept));
        }
        let (x, y, bw, bh) = draw_btn(f, oa, rec.reject, 0, ox, oy);
        self.buttons.push((x, y, bw, bh, Btn::SnitchReject));
    }

    /// The selected informer's offer (0x751230 list, 0x6317B0 knowledge, 0x751370 text and price), or `None`.
    fn snitch(&self, w: &World, me: usize) -> Option<Snitch> {
        let listed = sim::informer::available(w);
        let inf = *listed.get(usize::from(self.informer?))?;
        let knows = sim::informer::knowledge(w, inf, me);
        let mut price = 0;
        for g in 0..sim::informer::SLOTS {
            if self.ticks[g] {
                price += sim::informer::price(w, inf, sim::informer::slot_gang(g), me, knows[g]);
            }
        }
        let (first, last) = first_last(w, inf);
        let surnames: Vec<String> = (0..w.gang_count().max(4))
            .map(|g| w.gangs.get(g).map_or_else(String::new, |_| gang_header(&sim::week::gang_data(w, g).second_name)))
            .collect();
        let text = snitch_text(&format!("{first} {last}"), &self.ticks, &knows, &surnames);
        Some(Snitch { inf, listed, knows, price, first, last, text })
    }

    /// Right page 5 (`Org_draw_hoods_right` 0x471AD0) from the same records: the player's own hoods per skill tab,
    /// the selected card with Sack (zone 155) and Kill (156) wired to the existing [`Act`]s (the second click
    /// confirms, as everywhere); Hood's Pay (158) opens the pay editor `+0x8C8`; Promote Hood (157, [`Btn::PromoteHood`])
    /// and Send to Other Team (159, `Org_give_pool_hood`: the hood joins the shown lieutenant, [`Act::Give`]). Reached by the mode group's Pool item (`0x4181C0`, set_pages(0, 5)) or
    /// the front end's pool row. The list is the gang pool only ([`pool_hoods`], 0x602560 / 0x601390), so a hood
    /// sent to a lieutenant leaves it.
    fn hoods_right_rec(&mut self, f: &mut Frame, art: &Art, s: &Session) -> bool {
        if crate::org_rec::hoodlist_page().is_none() || org_art::get().is_none() {
            return false;
        }
        let skill = usize::from(self.hl_skill.min(10));
        let ids = pool_hoods(&s.world, player_gang(s), skill);
        if ids.is_empty() {
            // 0x5FF5E0: an empty pool closes right page 5 (set_pages(0, 2)): the City Plan replaces it (emulated
            // original: right page 2 after the last pool hood is assigned to a lieutenant; the port kept page 4)
            self.pool_on = false;
            self.set_right(2);
            return false;
        }
        self.hood_list_rec(f, art, s, ids, true)
    }

    /// Shared drawing of the hood-list records; `own` wires Sack / Kill for the player's hoods.
    fn hood_list_rec(&mut self, f: &mut Frame, art: &Art, s: &Session, ids: Vec<ObjId>, own: bool) -> bool {
        let (Some(oa), Some(p)) = (org_art::get(), crate::org_rec::hoodlist_page()) else { return false };
        use crate::org_rec::{draw_btn, draw_group, draw_spr};
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let (skill, scroll) = if own { (self.hl_skill, self.hl_scroll) } else { (self.gang_skill, self.gang_scroll) };
        let skill = usize::from(skill.min(10));
        let scroll = list_scroll(scroll, ids.len(), own);
        if own {
            self.hl_scroll = scroll;
        } else {
            self.gang_scroll = scroll;
        }
        draw_spr(f, oa, p.bg, 0, ox, oy);
        let shown: Vec<ObjId> = ids.iter().skip(scroll).take(4).copied().collect();
        let prev = art.ink.get();
        // Name ink mode 2 for an underpaid hood (block `+0x22` = `Hood_underpaid` 0x603030: paid + 20 < demanded):
        // page 5's fill 0x5FF5E0 sets it for every card, the Gangs fill 0x750EF0 only on the player's own gang tab
        // (0x6DDEE0 == `+0x42B4`; disassembly: the flag `[ESP+0x10]` is not the name buffer, run 49 f7).
        let pay_ink = own || (self.ui_tab(w) != TAB_UNATTACHED && self.tab_gang(w) == s.player());
        for (c, &id) in p.cards.iter().zip(&shown) {
            draw_spr(f, oa, c.card, 0, ox, oy);
            let flags = w.obj(id).data.hood_base().map_or(0, |h| h.flags);
            let sel = self.sel == Some(id);
            let (px, py) = c.portrait.at(f, ox, oy);
            // Zones 0xA6..0xA9 use the portrait rectangle on both lists. The text is background.
            let n = crate::portrait::SIZE;
            self.buttons.push((px, py, n, n, Btn::Person(id)));
            // a pool card starts drag item 1 unless arrested / captive (0x5E7990: card flags `+0x23` / `+0x24`)
            if own && self.page == Page::Lieutenants && flags & 0x80080 == 0 {
                self.lt_drag_src.push((px, py, n, n, 1, id));
            }
            // 0x478C90: flags 0x80000 → no portrait (+0x9C); 0x80 → portrait and overlay +0x96; else portrait and
            // plate +0xA8; the selection frame +0xC before the last sprite in the first two cases.
            if flags & 0x80000 != 0 {
                if sel {
                    draw_spr(f, oa, c.sel, 0, ox, oy);
                }
                draw_spr(f, oa, c.no_pic, 0, ox, oy);
            } else if flags & 0x80 != 0 {
                self.faces.draw(f, &oa.rgb, w, id, px, py);
                if sel {
                    draw_spr(f, oa, c.sel, 0, ox, oy);
                }
                draw_spr(f, oa, c.jailed, 0, ox, oy);
            } else {
                self.faces.draw(f, &oa.rgb, w, id, px, py);
                draw_spr(f, oa, c.plate, 0, ox, oy);
                if sel {
                    draw_spr(f, oa, c.sel, 0, ox, oy);
                }
            }
            if let Some((first, nick, last)) = crate::names::parts(w, id) {
                let under = pay_ink && sim::hoods::wage_state(w, id).is_some_and(|ws| ws.paid + 0x14 < ws.demanded);
                // The pool (0x601390) marks wanted nicknames. The Gangs list (0x750EF0) leaves them plain.
                let mark = if own { nick_mark(w, id) } else { "" };
                for (rec, t) in [(c.names[0], first.to_string()), (c.names[1], format!("{mark}`{nick}'")), (c.names[2], last.to_string())] {
                    art.ink.set(Some(oa.ink(rec.r800.ink[if under { 2 } else { 0 }].0)));
                    let (x, y) = rec.at(f, ox, oy);
                    f.text(art, x, y, &t);
                }
            }
            // Wage texts `$%i` (0x601390: demanded +0x9A at +0xB4, paid +0x7E at +0xC8; the open editor's card
            // shows the offer only after closing, 0x680090), own hoods only.
            // Fan edition (docs/fan_qol.md): also on the Gangs page's own gang tab.
            if let (true, Some(ws)) = (own || (self.fan && pay_ink), sim::hoods::wage_state(w, id)) {
                for (rec, v) in [(c.demand, ws.demanded), (c.paid, ws.paid)] {
                    art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
                    let (x, y) = rec.at(f, ox, oy);
                    f.text(art, x, y, &format!("${v}"));
                }
            }
            let v = skill_bars(w, id).get(skill).copied().unwrap_or(0);
            rating(f, oa, ox, oy, v, self.skill_tips.then_some(skill), c.stars.iter().copied().zip(c.half.iter().copied()));
        }
        draw_spr(f, oa, p.panel, 0, ox, oy);
        if scroll > 0 {
            let (x, y, bw, bh) = draw_btn(f, oa, p.up, u8::from(self.armed == Some(Btn::GangScroll(-4))), ox, oy);
            self.buttons.push((x, y, bw, bh, Btn::GangScroll(-4)));
        }
        if ids.len() > scroll + 4 {
            let (x, y, bw, bh) = draw_btn(f, oa, p.down, u8::from(self.armed == Some(Btn::GangScroll(4))), ox, oy);
            self.buttons.push((x, y, bw, bh, Btn::GangScroll(4)));
        }
        // 0x471AD0 draws the skill tabs before the selected card's panel (the pay editor covers the lower tabs).
        let mut states = [0u8; 11];
        states[skill] = 1;
        let boxes = draw_group(f, oa, &p.tabs, &states, ox, oy);
        for (k, &(x, y, bw, bh)) in boxes.iter().enumerate() {
            self.buttons.push((x, y, bw, bh, Btn::GangSkill(k as u8)));
            if self.skill_tips { crate::order_skills::Topic::Rating(k).zone(f, (x, y, bw, bh)); }
        }
        if let Some(id) = self.sel.filter(|id| shown.contains(id)) {
            let bars = skill_bars(w, id);
            for (k, label) in p.labels.iter().enumerate() {
                let (full, half) = &p.stars[k];
                skill_line(f, art, oa, (ox, oy), p.panel, label, k, bars.get(k).copied(), (full, half), self.skill_tips);
            }
            // 0x5E7990: the selected card's +0x23 (hood `+0x84` bit 0x80, arrested, when 0x80000 is clear) or +0x24
            // (bit 0x80000 = kidnapped: the kidnap order sets `+0x84 |= 0x80080` on the victim and his hoods,
            // order_steps4 phase 2; phase 6 needs both bits; the card shows no portrait) disable Kill (`+0x1483`),
            // Promote Hood (`+0x1484`) and Send to Other Team (`+0x1486`) (cards filled by 0x601390).
            let held_hood = own && w.obj(id).data.hood_base().is_some_and(|h| h.flags & 0x80080 != 0);
            for (k, &b) in p.buttons.iter().enumerate() {
                let act = if own { [Some(Act::Sack), Some(Act::Kill)].get(k).copied().flatten() } else { None };
                match act {
                    _ if held_hood && matches!(k, 1 | 2 | 4) => {
                        draw_btn(f, oa, b, 2, ox, oy);
                    }
                    Some(a) => {
                        let (x, y, bw, bh) = draw_btn(f, oa, b, if self.pending == Some(a) { 1 } else { 0 }, ox, oy);
                        self.buttons.push((x, y, bw, bh, Btn::Act(a)));
                        self.list_acts.push((x, y, bw, bh));
                    }
                    // Hood's Pay (zone 158): pressed (`+0x1485` = 1) while the editor is open.
                    None if own && k == 3 => {
                        let open = self.pay_edit.is_some_and(|(e, _)| e == id);
                        let (x, y, bw, bh) = draw_btn(f, oa, b, u8::from(open), ox, oy);
                        self.buttons.push((x, y, bw, bh, Btn::PayEdit));
                    }
                    // Promote Hood (zone 157, `+0x1484`): 2 with 8 lieutenants (`+0x138` = 8, 0x5E7990).
                    None if own && k == 2 => {
                        if self.roster_full(s) {
                            draw_btn(f, oa, b, 2, ox, oy);
                        } else {
                            let st = u8::from(self.pending == Some(Act::Promote) || self.armed == Some(Btn::PromoteHood));
                            let (x, y, bw, bh) = draw_btn(f, oa, b, st, ox, oy);
                            self.buttons.push((x, y, bw, bh, Btn::PromoteHood));
                        }
                    }
                    // Send to Other Team (zone 159, `+0x1486`): 2 while the shown lieutenant slot is empty or its
                    // squad is full (slot `+0x164` = slot +0x20 = the squad's hood cards, at most 9: 0x5E7990).
                    None if own && k == 4 => match self.card_lt(s).filter(|&l| !squad_full(w, l)) {
                        Some(l) => {
                            let (x, y, bw, bh) = draw_btn(f, oa, b, u8::from(self.armed == Some(Btn::Send(l))), ox, oy);
                            self.buttons.push((x, y, bw, bh, Btn::Send(l)));
                        }
                        None => {
                            draw_btn(f, oa, b, 2, ox, oy);
                        }
                    },
                    None => {
                        draw_btn(f, oa, b, 2, ox, oy);
                    }
                }
            }
            if let Some((_, offer)) = self.pay_edit.filter(|&(e, _)| own && e == id) {
                // 0x471AD0: panel +0x8C8, Increase +0x8CE / Decrease +0x8DC (states +0x1490 / +0x1491, pressed
                // only while held), the offer, the cash panel +0x8F2 and the gang's cash (gang +0x514).
                let pr = &p.pay;
                // The panel takes the clicks it covers (`Organiser_hit_regions` returns 10 over +0x8C8).
                let (x, y, bw, bh) = draw_spr(f, oa, pr.panel, 0, ox, oy);
                self.buttons.push((x, y, bw, bh, Btn::PayStep(0)));
                for (b, d) in [(pr.up, 1), (pr.down, -1)] {
                    let (x, y, bw, bh) = draw_btn(f, oa, b, 0, ox, oy);
                    self.buttons.push((x, y, bw, bh, Btn::PayStep(d)));
                }
                crate::org_rec::draw_money(f, oa, pr.offer_digits, pr.offer_pos, pr.offer_size, ox, oy, offer);
                draw_spr(f, oa, pr.cash_panel, 0, ox, oy);
                let cash = sim::week::gang_data(w, s.player()).cash as i32;
                crate::org_rec::draw_money(f, oa, pr.cash_digits, pr.cash_pos, pr.cash_size, ox, oy, cash);
            }
        }
        art.ink.set(prev);
        // Button `+0x91E` (718, 48), zone 0xA5, drawn with state 0 by both draws (0x471AD0, 0x478C90). On the Gangs
        // page 0x5ECBA0 sends zone 0xA5 to the Map button's case (0x2C4): the map on. On page 5 (0x5E7530 /
        // 0x5E7E50) it is `Organiser_set_pages(0, 1)`, the Pool item's own way back (0x5E5E70 in state 1): the
        // pool closes ([`Self::mode_click`] with the item pressed). Run 49 f7.
        let (x, y, bw, bh) = draw_btn(f, oa, p.extra, 0, ox, oy);
        self.buttons.push((x, y, bw, bh, if own { Btn::Mode(0) } else { Btn::GangsMap }));
        true
    }

    /// The right page of the Gangs page without the records: a text summary per gang.
    fn gangs_right(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let w = &s.world;
        let me = s.player();
        let mut y = self.t;
        for i in 0..w.gangs.len() {
            let d = sim::week::gang_data(w, i);
            let alive = sim::week::gang_alive(w, i);
            let blocks = sim::week::territory_grid(d).data.iter().map(|b| b.count_ones()).sum::<u32>();
            f.text(art, self.r, y, &format!("{}{}", gang_name(w, i), if alive { "" } else { " (out)" }));
            y += ROW;
            let size = sim::hoods::gang_size(w, w.gangs[i].boss);
            f.text(art, self.r + 16, y, &format!("cash ${}  people {size}  blocks {blocks}", d.cash as i32));
            y += ROW;
            if i != me {
                let name = |v: u8| STANCES.get(v as usize).copied().unwrap_or("?");
                let mine = sim::week::gang_data(w, me);
                f.text(art, self.r + 16, y, &format!("ours {}, theirs {}", name(mine.stance[i]), name(d.stance[me])));
                y += ROW;
            }
            y += 8;
        }
    }

    /// A sprite of the 800 layout at (x, y) (layout coordinates) as a button; with no art a text button.
    fn spr_btn(&mut self, f: &mut Frame, art: &Art, file: u8, idx: u16, x: i32, y: i32, label: &str, what: Btn) {
        match org_art::get() {
            Some(oa) => {
                let (bx, by, bw, bh) = oa.draw(f, file, idx, self.ox + x, self.oy + y);
                self.buttons.push((bx, by, bw, bh, what));
            }
            None => {
                self.button(f, art, self.ox + x, self.oy + y, label, false, what);
            }
        }
    }

    fn spr(&self, f: &mut Frame, file: u8, idx: u16, x: i32, y: i32) {
        if let Some(oa) = org_art::get() {
            oa.draw(f, file, idx, self.ox + x, self.oy + y);
        }
    }

    /// Lawyer page (left 8, `LawyerLeftScreen`; right 8, `LawyerRightScreen`): the lawyer with pay / sack / kill
    /// (kinds 0x13 / 0x14 / 0x23 like the accountant's), and the bribe list `+0xCC` with Cancel (kind 0x2E).
    /// The lawyer's own orders (the icon column: Bribe Officials, Employ Police, Go Straight, Run for Office …,
    /// zones 0x2CF..0x2D4) are orders (orders.md) and not here.
    fn lawyer(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let w = &s.world;
        let g = player_gang(s);
        let has_art = org_art::get().is_some();
        let law = self.lawyer_of(s);
        if let (true, Some(_)) = (has_art, lawyer::page_recs()) {
            // 0x475570: the card (its backgrounds `+0x10` / `+0x16` come first in the original, then the
            // column; the column does not overlap the card) or the "no lawyer" sprite (the accountant's `+0x20`,
            // 0x475945 `[ESI+0x13E8]`: the empty office photo; run 49 f4: deliberate reuse, not a bug - the lawyer's
            // own `+0x20` is the prison bars and its block has no empty-card record; looked at in a headless render),
            // the column (tabs / categories, clipboard button, mode group), Reports / Orders, the panels;
            // 0x475DA0 / the map page on the right (lawyer.rs)
            if self.law.right == 0 {
                self.law_enter(s);
            }
            match (law, crate::org_rec::lawyer_card()) {
                (Some(l), Some(c)) => {
                    self.sel = Some(l);
                    self.staff_card(f, art, s, l, c, None, false);
                    // the pay editor is the original's (zone 0x6A, lawyer.rs); the Sack / Kill confirmation
                    // stays a front-end second click
                    if self.pending.is_some() && !matches!(self.rep.tab, Some(1 | 5)) {
                        let (ox, oy) = (self.ox, self.oy);
                        f.text(art, ox + 64, oy + 256, "Click again to confirm.");
                    }
                }
                _ => self.acc_no_card(f),
            }
            self.law_column(f, s);
            self.law_buttons(f, s);
            self.law_right(f, art, s);
            // 0x471280 after the right page: the cost panel of the Bribe Officials card (law_card.rs)
            self.law_cost_panel(f, s);
            self.law_panels(f, art, s);
            self.clip_draw(f, art);
            // the lawyer's job card (0x4735E0 after the page, law_card.rs) and the pay editor (its tail)
            self.law_card_draw(f, art, s, false);
            self.law_pay_draw(f, s);
            return;
        }
        let Some(law) = law else {
            f.text(art, self.l, self.t + 20, "No lawyer (hire one on the Recruit page).");
            return;
        };
        if self.sel != Some(law) {
            self.sel = Some(law);
        }
        let (ox, oy) = (self.ox, self.oy);
        if let (true, Some(c)) = (has_art, crate::org_rec::lawyer_card()) {
            // Card, name rows, pay box and the Sack / Kill buttons from the records (+0xC6 / +0xD4 / +0xE2: Sack
            // zone 0x65, Kill 0x66, pay editor 0x6A); the pay editor's +/- keys are front-end buttons.
            self.staff_card(f, art, s, law, c, None, false);
            // The action column (+0x150: (307, 51), file 9 sprite 0, six icons at list 2) over the card.
            if let Some(oa) = org_art::get() {
                oa.draw(f, org_art::file::LAWYER_LEFT, 0, ox + 307, oy + 51);
            }
            if let Some(ws) = sim::hoods::wage_state(w, law) {
                f.text(art, ox + 64, oy + 212, &format!("loyalty {}", ws.loyalty));
            }
            let mut x = ox + 64;
            for (l, d) in [("-10", -10), ("-1", -1), ("+1", 1), ("+10", 10)] {
                x += self.button(f, art, x, oy + 230, l, false, Btn::Act(Act::Pay(d))) + 4;
            }
            if self.pending.is_some() {
                f.text(art, ox + 64, oy + 256, "Click again to confirm.");
            }
        } else {
            self.details(f, art, s, self.l, self.t);
        }
        // Facts for the lower half of the left page.
        let gd = sim::week::gang_data(w, s.player());
        let b = sim::resources::bribes(w, law);
        let y0 = if has_art { oy + 300 } else { self.t + 200 };
        let lines = [
            format!("Weeks with a lawyer: {}", gd.lawyer_weeks),
            format!("Bribes running: {}", b.len()),
            format!("Gang size: {}   cash ${}", sim::hoods::gang_size(w, g), gd.cash as i32),
        ];
        for (i, l) in lines.iter().enumerate() {
            f.text(art, self.l, y0 + ROW * i as i32, l);
        }
        // Right page: the bribes, six per page (boxes at (480, 59 + 86 k)).
        let max = (b.len() as i32 - 6).max(0);
        self.scroll = self.scroll.min(max);
        let (rx, ry) = if has_art { (ox + 569, oy + 69) } else { (self.r, self.t + 120) };
        if b.is_empty() {
            f.text(art, rx, ry, "No bribes.");
        }
        for (k, e) in b.iter().skip(self.scroll as usize).take(6).enumerate() {
            let y = ry + 86 * k as i32;
            let who = e.target.map(|t| short(w, t)).unwrap_or_else(|| "?".into());
            f.text(art, rx, y, &who);
            // `+0` of the entry: the payroll value (0x75D3B0 makes it attitude / 2 + 0x32; 0x75D950 / 0x75DA00 read
            // it for the officer card); `+8` is made 0 and has no decoded writer
            f.text(art, rx, y + 19, &format!("Payroll {}", e.f_0));
            self.button(f, art, rx, y + 37, "Cancel bribe", false, Btn::CancelBribe(e.index));
        }
        if max > 0 {
            let x = if has_art { ox + 300 } else { self.r + 150 };
            f.text(art, x - 70, self.bottom - 17, &format!("{}-{} of {}", self.scroll + 1, (self.scroll + 6).min(b.len() as i32), b.len()));
            self.button(f, art, x, self.bottom - 20, "Up", false, Btn::Scroll(-6));
            self.button(f, art, x + 40, self.bottom - 20, "Down", false, Btn::Scroll(6));
        }
    }

    /// The fixed records and the holder card of `Org_draw_resources_left` 0x4766B0: nav tab of the holder kind
    /// pressed (`+0x3B50`: 0 lieutenant, 1 accountant, 2 lawyer), card background (`+0x10`), action column
    /// `+0x7EA` and button `+0x81A` disabled, mode group `+0x828`, then the card of the holder with every button
    /// in state 2: lieutenant card + tab group, accountant (`+0x13E8`) or lawyer (`+0x13F0`) records.
    /// The mode group (Pool / Vehicles / Weapons) is [`Self::mode_group`].
    fn res_card(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(top), Some(h)) = (org_art::get(), crate::org_rec::res_top(), self.holder) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let kind = match w.obj(h).class {
            Class::T1A => 1usize,
            Class::T1B => 2,
            _ => 0,
        };
        let x = ox + org_art::NAV_X[kind] + 51;
        // The nav strip lies above the page clip.
        f.reset_clip();
        oa.draw(f, org_art::file::LT_LEFT, kind as u16 + 1, x, oy);
        f.set_clip(ox, oy + 48, ox + 800, oy + 574);
        // The nav tabs are pushed by the frame and open their pages from here too; only the pressed one, of the holder's
        // kind, does nothing (0x5E98F0 zones 0x2BC..0x2BE test `+0x3B50`).
        if let Some(sp) = oa.sprite(top.nav.rec.r800.file, u16::from(top.nav.rec.r800.pressed) + kind as u16) {
            let nx = ox + 51 + org_art::NAV_X[kind];
            self.buttons.push((nx + i32::from(sp.x), oy + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h), Btn::Res(Res::Panel)));
        }
        // The card background `+0x10` (55, 48) is the left page art (`page_art`). Run 35 J: the hit test 0x591800
        // tests only the nav group, the lieutenant tabs (holder kind 0), the mode group and the panel's records, so
        // the action column, the clipboard button and the card's buttons (all drawn disabled) give no tooltip.
        let mark = crate::org_rec::tips_mark();
        crate::org_rec::draw_group(f, oa, &top.actions, &[2; 6], ox, oy);
        crate::org_rec::draw_btn(f, oa, top.btn, 2, ox, oy);
        crate::org_rec::tips_drop_since(mark);
        self.mode_group(f, s);
        let mark = crate::org_rec::tips_mark();
        match kind {
            1 => {
                if let Some(c) = crate::org_rec::accountant_card() {
                    self.staff_card(f, art, s, h, c, None, true);
                }
                crate::org_rec::tips_drop_since(mark);
            }
            2 => {
                if let Some(c) = crate::org_rec::lawyer_card() {
                    self.staff_card(f, art, s, h, c, None, true);
                }
                crate::org_rec::tips_drop_since(mark);
            }
            _ => {
                let shown = self.lt_card(f, art, s, h, true);
                crate::org_rec::tips_drop_since(mark);
                if shown {
                    self.lt_tabs(f, s, h, Btn::Holder);
                }
            }
        }
    }

    /// The Resources right page from its records (`Org_draw_resources_right` 0x4772B0, [`crate::org_rec::ResRight`];
    /// run 33 G): the gang's weapon / vehicle pool with Give per row and the black-market / vehicle-purchase jump
    /// buttons, or the market of the panel kind with the pool jump buttons and, for a pressed item,
    /// the price panel (Accept / Reject Price). Before, the page showed front-end vehicle rows and the gang-stock /
    /// black-market text buttons, in weapons mode too. Buttons are registered in the hit-test order of 0x591B10
    /// (weapons: items, the panel's buttons, the panel, the switch; vehicles: the panel's buttons, the panel, the
    /// models, the switch).
    fn res_right(&mut self, f: &mut Frame, s: &Session, rr: &crate::org_rec::ResRight, g: ObjId, h: ObjId) {
        let weapons = self.res_view.0;
        use crate::org_rec::{draw_btn, draw_money, draw_number, draw_spr};
        use sim::resources as res;
        let Some(oa) = org_art::get() else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let kind = usize::from(!weapons);
        let st = |me: &Self, b: Btn| u8::from(me.armed == Some(b));
        let mut hits: Vec<((i32, i32, i32, i32), Btn)> = Vec::new();
        let mut disabled: Vec<Btn> = Vec::new();
        let pics = resdrag::pics();
        if !self.market {
            if weapons {
                draw_spr(f, oa, rr.weapon_panel, 0, ox, oy);
                for k in 0..6 {
                    // 0x5304D0: the picture lit (and draggable) while the pool has one, Give disabled without one;
                    // 0x5306E0: neither while the lieutenant holds 200
                    let full = res::held(w, h, k) >= 200;
                    let lit = res::stock(w, g, k) > 0 && !full;
                    let pr = draw_spr(f, oa, rr.weapon_pic[k], u8::from(lit), ox, oy);
                    if let (true, Some(p)) = (lit, pics) {
                        hits.push((pr, Btn::Res(Res::Pic(p.right_w[k].r800.zone))));
                        self.pic_mask(f, rr.weapon_pic[k], Btn::Res(Res::Pic(p.right_w[k].r800.zone)));
                    }
                    let b = Btn::Res(Res::WeaponIn(k));
                    let state = if full || res::stock(w, g, k) == 0 { 2 } else { st(self, b) };
                    if state == 2 {
                        disabled.push(b);
                    }
                    hits.push((draw_btn(f, oa, rr.weapon_give[k], state, ox, oy), b));
                    draw_number(f, oa, rr.digits, rr.weapon_num[k], rr.num_size, ox, oy, res::stock(w, g, k) as i32);
                }
            } else {
                draw_spr(f, oa, rr.vehicle_panel, 0, ox, oy);
                for m in 0..3 {
                    // 0x5312D0: the picture lit while the pool has one of the model, Give disabled without one
                    let n = res::count_vehicles(w, g, m);
                    let pr = draw_spr(f, oa, rr.vehicle_pic[m], u8::from(n > 0), ox, oy);
                    if let (true, Some(p)) = (n > 0, pics) {
                        hits.push((pr, Btn::Res(Res::Pic(p.right_v[m].r800.zone))));
                        self.pic_mask(f, rr.vehicle_pic[m], Btn::Res(Res::Pic(p.right_v[m].r800.zone)));
                    }
                    let b = Btn::Res(Res::VehicleIn(m));
                    let state = if n == 0 { 2 } else { st(self, b) };
                    if state == 2 {
                        disabled.push(b);
                    }
                    hits.push((draw_btn(f, oa, rr.vehicle_give[m], state, ox, oy), b));
                    draw_number(f, oa, rr.digits, rr.vehicle_num[m], rr.num_size, ox, oy, n as i32);
                }
            }
            let b = Btn::Market(true);
            hits.push((draw_btn(f, oa, rr.to_market[kind], st(self, b), ox, oy), b));
        } else {
            draw_spr(f, oa, rr.market_bg[kind], 0, ox, oy);
            let items: &[crate::org_rec::Pair<crate::org_rec::BtnRec>] = if weapons { &rr.weapon_buy } else { &rr.vehicle_buy };
            // the market items' zones, tested before (weapons) or after (vehicles) the open price panel's (0x591B10)
            let mut item_hits = Vec::new();
            // Every item stays on its record. The printed catalogue's art puts a photograph under each record's
            // place (tools/ui_art/clippings.py), so the hit box, tooltip and picture keep the original's position
            // with both the install's records and the independent book. Moving them to centres of our own (as
            // before) put the middle motor (+21,-47) and a weapon up to 100 px away from the original's.
            for (k, rec) in items.iter().copied().enumerate() {
                // pressed while its buy panel is open (`OrgRes_price_buy`); 0x5306E0: 2 for a weapon the
                // lieutenant holds 200 of (0x62B170 then gives no hit)
                let state = if self.buy == Some(k) && !self.sell {
                    1
                } else if weapons && res::held(w, h, k) >= 200 {
                    2
                } else {
                    0
                };
                if state == 2 {
                    disabled.push(Btn::Res(Res::Pick(k)));
                }
                // An open price panel does not lock the market: 0x591B10 tests every item (0x62B170) with the panel
                // open, and a press on another item opens the panel on that one (0x5EAB70 zones 0x101..0x106 ->
                // `OrgRes_price_buy` 0x530E00). Owner play test 2026-12-18: the port took the items' zones away while
                // a panel was open, so another gun or car could not be chosen before Reject Price.
                item_hits.push((draw_btn(f, oa, rec, state, ox, oy), Btn::Res(Res::Pick(k))));
                self.item_mask(f, rec, Btn::Res(Res::Pick(k)));
            }
            if weapons {
                hits.append(&mut item_hits);
            }
            let back = (draw_btn(f, oa, rr.to_pool[kind], st(self, Btn::Market(false)), ox, oy), Btn::Market(false));
            if let Some(k) = self.buy {
                // run 35 N2: a sale (`OrgRes_price_sell` 0x530EC0) shows half the price
                let full = if weapons { res::WEAPON_PRICES[k] } else { res::VEHICLE_PRICES[k] };
                let price = if self.sell { full / 2 } else { full };
                let cash = sim::week::gang_data(w, s.player()).cash as i32;
                let panel = draw_spr(f, oa, rr.panel, 0, ox, oy);
                for b in rr.steps {
                    draw_btn(f, oa, b, 0, ox, oy);
                }
                draw_money(f, oa, rr.price_digits, rr.price_pos, rr.price_size, ox, oy, price);
                draw_spr(f, oa, rr.cash_bg, 0, ox, oy);
                draw_money(f, oa, rr.cash_digits, rr.cash_pos, rr.cash_size, ox, oy, cash);
                if let Some(bar) = &oa.dealer_bar {
                    // Only the kit's market backing is fitted to the bills. Keep the
                    // shared title sprite and the two live button records untouched.
                    let (x, _) = rr.panel.at(f, ox, oy);
                    let (_, y) = rr.title.at(f, ox, oy);
                    f.sprite(&oa.rgb, bar, x, y);
                } else {
                    draw_spr(f, oa, rr.title, 0, ox, oy);
                }
                let accept = if !self.sell && cash < price { 2 } else { st(self, Btn::Res(Res::Accept)) };
                if accept == 2 {
                    disabled.push(Btn::Res(Res::Accept));
                }
                hits.push((draw_btn(f, oa, rr.accept, accept, ox, oy), Btn::Res(Res::Accept)));
                hits.push((draw_btn(f, oa, rr.reject, st(self, Btn::Res(Res::Reject)), ox, oy), Btn::Res(Res::Reject)));
                hits.push((panel, Btn::Res(Res::Panel)));
            }
            // 0x591B10: the vehicle market tests the price panel (Accept, Reject, then its background, which ends the
            // test) before the three models, the weapon market after its six items
            hits.append(&mut item_hits);
            hits.push(back);
        }
        // the organiser's hit test takes the last registered button first; a button in state 2 is no hit
        // (0x62A6C0), so a click on a disabled Accept Price falls to the panel
        for (r, b) in hits.into_iter().rev().filter(|&(_, b)| !disabled.contains(&b)) {
            self.buttons.push((r.0, r.1, r.2, r.3, b));
        }
    }

    /// Resources page ((10, 10), `sp_resources.spr` / `SP_Resources1.spr`, draw 0x4766B0 / 0x4772B0): the holder's
    /// weapons or vehicles on the left, the gang's stock or the black market on the right. The original drags the
    /// icons across; here the arrow next to each row moves one item (kinds 0x1B–0x22, `sim::resources`).
    fn resources(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        use org_art::file::*;
        use sim::resources as res;
        let w = &s.world;
        let g = player_gang(s);
        let holders = self.holders(s);
        if self.holder.is_none_or(|h| !holders.contains(&h)) {
            self.holder = holders.first().copied();
        }
        let has_art = org_art::get().is_some();
        let (ox, oy) = (self.ox, self.oy);
        let (mut x, mut y) = (self.l, self.t);
        // With the book: the holder card and the page's fixed records (`Org_draw_resources_left`); the original
        // chooses the holder by the nav tabs 0 / 1 / 2 (kind) and the lieutenant tabs, here the zones of the
        // tabs choose the holder. Without the records the front end's holder buttons are used.
        let recs = self.holder.is_some() && has_art && crate::org_rec::res_top().is_some();
        if recs {
            self.res_card(f, art, s);
        }
        for &h in holders.iter().filter(|_| !recs) {
            let label = short(w, h);
            let bw = Frame::text_width(art, &label) + 14;
            if x + bw > self.l + 2 * self.cw + 8 {
                x = self.l;
                y += 22;
            }
            x += self.button(f, art, x, y, &label, self.holder == Some(h), Btn::Holder(h)) + 4;
        }
        let Some(h) = self.holder else {
            f.text(art, self.l, y + 26, "No lieutenants.");
            return;
        };
        // The weapons or the vehicles panel (mode group Vehicles / Weapons, `res_weapons`).
        let weapons = self.res_weapons(w.obj(h).class == Class::T1F);
        y += 26;
        if !recs {
            f.text(art, self.l, y, &format!("{}: {}", short(w, h), if self.market { "outside market" } else { "our stock" }));
        }
        // Layout of 0x4766B0 (left, records 0x1400 + …) and 0x4772B0 (right, 0x1404 + …).
        const WY: [i32; 6] = [225, 291, 347, 412, 457, 515];
        const WX: [i32; 6] = [68, 72, 73, 64, 72, 70];
        const WN: [i32; 6] = [230, 290, 350, 408, 469, 529];
        const WA: [i32; 6] = [224, 283, 343, 401, 461, 521];
        const VY: [i32; 3] = [230, 311, 390];
        const VX: [i32; 3] = [81, 79, 83];
        const VA: [i32; 3] = [237, 318, 402];
        const VN: [i32; 3] = [241, 322, 406];
        const RY: [i32; 6] = [77, 143, 199, 264, 308, 367];
        const RX: [i32; 6] = [514, 519, 520, 511, 519, 517];
        const RA: [i32; 6] = [77, 136, 196, 256, 316, 375];
        const RN: [i32; 6] = [82, 142, 202, 260, 321, 381];
        // The panels need a chosen mode-group item (virtual `+0x828`): measured on the original's own organiser, a bare
        // `Organiser_set_pages(10, 10)` draws the holder card and the page's records but **no** weapon / vehicle panel
        // (the port's mode 0 drew them: 162,667 + 66,638 differing pixels at 800 x 600).
        let panel = self.res_mode_set;
        if !panel {
            // the page's records only: the mode group and the report column stay, the panels' artwork does not
            let Some(oa) = org_art::get() else { return };
            let _ = oa;
            return;
        }
        if let (true, Some(rl), Some(rr), Some(oa)) = (recs, crate::org_rec::res_left(), crate::org_rec::res_right(), org_art::get()) {
            // The original's left panel (0x4766B0, org_rec::ResLeft) and right page (0x4772B0)
            use crate::org_rec::{draw_btn, draw_number, draw_spr};
            // run 35 N2: a holder's arrow is pressed while it is pressed (pool) or its item is up for sale (market)
            let st = |me: &Self, b: Btn, k: usize| u8::from(me.armed == Some(b) || (me.sell && me.buy == Some(k)));
            let pics = resdrag::pics();
            // 0x5306E0 / 0x5308F0: the arrow is disabled (2) while the holder has none or the pool holds more than
            // 199 (in the market too); the picture is lit and draggable (state 1) otherwise
            let rows = if weapons { 6 } else { 3 };
            let mut pic_hits = Vec::new();
            draw_spr(f, oa, if weapons { rl.weapon_panel } else { rl.vehicle_panel }, 0, ox, oy);
            for k in 0..rows {
                let (has, pool) = if weapons {
                    (res::held(w, h, k) as usize, res::stock(w, g, k) as usize)
                } else {
                    (res::count_vehicles(w, h, k), res::count_vehicles(w, g, k))
                };
                let lit = has > 0 && pool <= 199;
                let (pic, out, b) = if weapons {
                    (rl.weapon_pic[k], rl.weapon_out[k], Btn::Res(Res::WeaponOut(k)))
                } else {
                    (rl.vehicle_pic[k], rl.vehicle_out[k], Btn::Res(Res::VehicleOut(k)))
                };
                let pr = draw_spr(f, oa, pic, u8::from(lit), ox, oy);
                if let (true, Some(p)) = (lit, pics) {
                    let z = if weapons { p.left_w[k].r800.zone } else { p.left_v[k].r800.zone };
                    pic_hits.push((pr.0, pr.1, pr.2, pr.3, Btn::Res(Res::Pic(z))));
                    self.pic_mask(f, pic, Btn::Res(Res::Pic(z)));
                }
                let state = if !lit { 2 } else { st(self, b, k) };
                let r = draw_btn(f, oa, out, state, ox, oy);
                if state != 2 {
                    self.buttons.push((r.0, r.1, r.2, r.3, b));
                }
                let (num, size) = if weapons { rl.weapon_num[k] } else { rl.vehicle_num[k] };
                draw_number(f, oa, rl.digits, num, size, ox, oy, has as i32);
            }
            // 0x591800 tests the pictures before the arrows (the organiser's hit test takes the last one first)
            self.buttons.extend(pic_hits);
            self.res_view = (weapons, self.accept_disabled(s, weapons));
            self.res_right(f, s, rr, g, h);
            return;
        }
        if has_art {
            if weapons {
                self.spr(f, SP_RES1, 12, 56, 212);
                for k in 0..6 {
                    self.spr(f, SP_RES, 37 + 2 * k as u16, WX[k], WY[k]);
                    f.text(art, ox + 165, oy + WN[k], &res::held(w, h, k).to_string());
                    self.spr_btn(f, art, SP_RES, 34, 197, WA[k], "<", Btn::Res(Res::WeaponOut(k)));
                }
                // The lieutenant's vehicles as text rows above the weapons (the original switches the panel).
                // With the card they go to the right page (below the weapon stock), else above the weapons.
                for m in (0..3).filter(|_| !recs) {
                    let (tx, bx, y) = (self.l, self.l + 120, y + 22 + 22 * m as i32);
                    f.text(art, tx, y, &format!("{} x{}", res::VEHICLE_NAMES[m], res::count_vehicles(w, h, m)));
                    self.button(f, art, bx, y - 3, if self.market { "Sell" } else { "Return" }, false, Btn::Res(Res::VehicleOut(m)));
                }
            } else {
                self.spr(f, SP_RES1, 14, 57, 211);
                for m in 0..3 {
                    self.spr(f, SP_RES, 49 + 2 * m as u16, VX[m], VY[m]);
                    f.text(art, ox + 186, oy + VN[m], &res::count_vehicles(w, h, m).to_string());
                    self.spr_btn(f, art, SP_RES, 55, 216, VA[m], "<", Btn::Res(Res::VehicleOut(m)));
                }
            }
            if weapons {
                self.spr(f, SP_RES1, 12, 503, 64);
                for k in 0..6 {
                    self.spr(f, SP_RES, 37 + 2 * k as u16, RX[k], RY[k]);
                    let n = if self.market { format!("${}", res::WEAPON_PRICES[k]) } else { res::stock(w, g, k).to_string() };
                    f.text(art, ox + 600, oy + RN[k], &n);
                    self.spr_btn(f, art, SP_RES, 31, 644, RA[k], ">", Btn::Res(Res::WeaponIn(k)));
                }
            }
            let vy0 = match (weapons, recs) {
                (true, _) => 436,
                _ => 80,
            };
            for m in 0..3 {
                let y = oy + vy0 + 26 * m as i32;
                let n = if self.market { format!("${}", res::VEHICLE_PRICES[m]) } else { format!("x{}", res::count_vehicles(w, g, m)) };
                if recs && weapons {
                    // One row: the stock (or price) / what the holder has; Return / Sell and Give / Buy.
                    f.text(art, ox + 470, y, &format!("{} {n}/{}", res::VEHICLE_NAMES[m], res::count_vehicles(w, h, m)));
                    self.button(f, art, ox + 612, y - 3, if self.market { "Sell" } else { "Return" }, false, Btn::Res(Res::VehicleOut(m)));
                    self.button(f, art, ox + 680, y - 3, if self.market { "Buy" } else { "Give" }, false, Btn::Res(Res::VehicleIn(m)));
                    continue;
                }
                f.text(art, ox + 470, y, &format!("{} {n}", res::VEHICLE_NAMES[m]));
                self.button(f, art, ox + 640, y - 3, if self.market { "Buy" } else { "Give" }, false, Btn::Res(Res::VehicleIn(m)));
            }
        } else {
            let mut y = y + 20;
            for k in 0..6 {
                if !weapons {
                    break;
                }
                let n = if self.market { format!("${}", res::WEAPON_PRICES[k]) } else { res::stock(w, g, k).to_string() };
                f.text(art, self.l, y, &format!("{} held {}  stock/price {n}", res::WEAPON_NAMES[k], res::held(w, h, k)));
                self.button(f, art, self.r, y - 3, "In", false, Btn::Res(Res::WeaponIn(k)));
                self.button(f, art, self.r + 40, y - 3, "Out", false, Btn::Res(Res::WeaponOut(k)));
                y += 22;
            }
            for m in 0..3 {
                f.text(art, self.l, y, &format!("{} held {}  gang {}", res::VEHICLE_NAMES[m], res::count_vehicles(w, h, m), res::count_vehicles(w, g, m)));
                self.button(f, art, self.r, y - 3, "In", false, Btn::Res(Res::VehicleIn(m)));
                self.button(f, art, self.r + 40, y - 3, "Out", false, Btn::Res(Res::VehicleOut(m)));
                y += 22;
            }
        }
        // Stock / black market switch (the original's buttons at (684, 492), zones 11 / 12).
        let bx = if has_art { ox + 470 } else { self.r };
        let by = self.bottom - 30;
        let w1 = self.button(f, art, bx, by, "Our stock", !self.market, Btn::Market(false));
        self.button(f, art, bx + w1 + 6, by, "Outside market", self.market, Btn::Market(true));
    }
}

#[cfg(test)]
mod snitch_tests {
    use super::snitch_text;

    /// 0x751370's sentence (code-read, exe strings 0x7C10F0..0x7C11A4).
    #[test]
    fn snitch_text_like_0x751370() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let sn = ["Ace".to_string(), "Boyd".to_string(), "Cole".to_string(), "Dunn".to_string()];
        assert_eq!(snitch_text("Joe Bloggs", &[false; 5], &[0; 5], &sn), "Joe Bloggs asks which gangs you want information on.");
        assert_eq!(snitch_text("J B", &[false, true, false, false, false], &[0, 1, 0, 0, 0], &sn), "I know 1 of Boyd's hoods.");
        assert_eq!(
            snitch_text("J B", &[true, false, true, true, false], &[3, 0, 0, 2, 0], &sn),
            "I know 3 of Ace's hoods, nothing of Cole's hoods and 2 of Dunn's hoods."
        );
        assert_eq!(snitch_text("J B", &[false, true, false, false, true], &[0, 2, 0, 0, 1], &sn), "I know 2 of Boyd's hoods and 1 available hood.");
        assert_eq!(snitch_text("J B", &[false, false, false, false, true], &[0; 5], &sn), "I know no available hoods.");
    }

}

#[cfg(test)]
mod frontend2_tests {
    use super::*;

    /// Increase / Decrease held (0x5E7990): one step per call over the button, clamped to 0..=999; nothing
    /// without an open editor or off the button.
    #[test]
    fn pay_held_steps() {
        let now = 1_000_000;
        let mut o = Organiser::new();
        o.small = false;
        o.buttons.push((428, 504, 20, 20, Btn::PayStep(1)));
        o.buttons.push((565, 504, 20, 20, Btn::PayStep(-1)));
        o.hold = Some((HoldStep::Pay(1), 0));
        o.held(430, 506);
        assert_eq!(o.pay_edit, None);
        o.pay_edit = Some((ObjId(5), 997));
        // no press on the button: holding the mouse over it steps nothing
        o.hold = None;
        o.held(430, 506);
        assert_eq!(o.pay_edit, Some((ObjId(5), 997)));
        // within 300 ms of the press (0x5E4500's gate `+0x2648` shut): no repeat, however many frames
        o.hold = Some((HoldStep::Pay(1), now + HOLD_REPEAT_MS));
        for t in 0..30 {
            o.hold_repeat(now + 10 * t);
        }
        assert_eq!(o.pay_edit, Some((ObjId(5), 997)));
        // after it: one step per frame, clamped
        o.hold = Some((HoldStep::Pay(1), 0));
        for _ in 0..5 {
            o.held(430, 506);
        }
        assert_eq!(o.pay_edit, Some((ObjId(5), 999)));
        // the pressed zone (`+0x94` kept while held), wherever the mouse is: off the button, over the other one
        o.hold = Some((HoldStep::Pay(-1), 0));
        o.held(300, 300);
        o.held(430, 506);
        assert_eq!(o.pay_edit, Some((ObjId(5), 997)));
    }

    /// A click on Increase Pay steps once; holding it repeats only after the 300 ms delay (owner play test
    /// 2026-12-18: one click added several dollars); the release stops it.
    #[test]
    fn pay_click_steps_once() {
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok() else { return };
        if !g.has_executable() {
            return;
        }
        let Some(name) = ["Week 25.011", "Week 10.012", "Week 11.011"].into_iter().find(|n| crate::testdata::has(&g, n)) else { return };
        let Some(mut s) = crate::testdata::session(&g, name) else { return };
        let mut o = Organiser::new();
        o.small = false;
        o.page = Page::Lieutenants;
        o.pay_edit = Some((ObjId(5), 100));
        o.buttons.push((428, 504, 20, 20, Btn::PayStep(1)));
        o.click(&mut s, 430, 506);
        assert_eq!(o.pay_edit, Some((ObjId(5), 101)), "the press steps once");
        let (d, from) = o.hold.expect("the press arms the repeat");
        assert_eq!(d, HoldStep::Pay(1));
        // the frames of an ordinary click (under 300 ms)
        for t in 0..HOLD_REPEAT_MS {
            o.hold_repeat(from - HOLD_REPEAT_MS + t);
        }
        assert_eq!(o.pay_edit, Some((ObjId(5), 101)), "no repeat within the hold delay");
        // held on: one step per frame from 300 ms after the press
        o.hold_repeat(from);
        o.hold_repeat(from + 16);
        assert_eq!(o.pay_edit, Some((ObjId(5), 103)));
        o.release(&mut s, 430, 506);
        assert_eq!(o.hold, None);
        o.hold_repeat(u64::MAX);
        assert_eq!(o.pay_edit, Some((ObjId(5), 103)));
    }

    /// A new Adjust protection job card (`+0x2DCC` with `+0x2E34`): the level panel `+0x3138` at level `level`,
    /// both arrows enabled.
    fn level_card(o: &mut Organiser, level: i32) {
        let none = formats::save::objects::BitGrid { w: 0, h: 0, data: Vec::new().into() };
        o.ord.open = true;
        o.ord.view = None;
        o.ord.sel = Some(cardsel::CardSel {
            class: 5,
            list: None,
            layer1: none.clone(),
            sel: none,
            table: Default::default(),
            mode: cardsel::Mode::Protection,
            needs: false,
            location: false,
            person_mode: false,
            person_needed: false,
            blocks: true,
            recruit: 0,
            person: None,
            price: 0,
            level,
            rows: [None, None, None],
            go_to: None,
            confirm: false,
            cost: false,
            level_panel: true,
            level_states: [0, 0],
            biz: None,
            taken: Vec::new(),
            grid_from: None,
        });
    }

    fn card_level(o: &Organiser) -> (i32, [u8; 2]) {
        let c = o.ord.sel.as_ref().expect("the card");
        (c.level, c.level_states)
    }

    /// The job card's level arrows held (0x5B1600 zones 0xC5 / 0xC6 behind `Organiser_update` 0x5E4500's hold gate
    /// `+0x2648`, as Increase / Decrease Pay): no repeat within 300 ms of the press, then one step per frame on the
    /// pressed arrow wherever the mouse is, until the release; the port stops at 0 / 4 (the arrow there disabled).
    #[test]
    fn level_arrow_held_repeats() {
        let now = 1_000_000;
        let mut o = Organiser::new();
        o.small = false;
        o.level_bound = true;
        level_card(&mut o, 2);
        // within 300 ms of the press: no repeat, however many frames
        o.hold = Some((HoldStep::Level(1), now + HOLD_REPEAT_MS));
        for t in 0..30 {
            o.hold_repeat(now + 10 * t);
        }
        assert_eq!(card_level(&o), (2, [0, 0]));
        // from the delay on: one step per frame, the up arrow disabled at Very high and the repeat stopped there
        o.hold_repeat(now + HOLD_REPEAT_MS);
        assert_eq!(card_level(&o), (3, [0, 0]));
        o.hold_repeat(now + HOLD_REPEAT_MS + 16);
        assert_eq!(card_level(&o), (4, [0, 2]));
        o.hold_repeat(now + HOLD_REPEAT_MS + 32);
        assert_eq!(card_level(&o), (4, [0, 2]));
        // the pressed arrow (`+0x94` kept while held), with the mouse over nothing
        o.hold = Some((HoldStep::Level(-1), 0));
        for _ in 0..3 {
            o.held(300, 300);
        }
        assert_eq!(card_level(&o), (1, [0, 0]));
        // no press held: nothing
        o.hold = None;
        o.held(300, 300);
        assert_eq!(card_level(&o), (1, [0, 0]));
        // the card closed (0x5B1600 returns without `+0x2DCC`): nothing
        o.hold = Some((HoldStep::Level(-1), 0));
        o.ord.open = false;
        o.held(300, 300);
        assert_eq!(card_level(&o), (1, [0, 0]));
    }

    /// GU34 off (`--keep-bug GU34`, the original's 0x5B1600): a held arrow keeps stepping past Zero / Very high, the
    /// arrow disabled only at exactly 0 / 4 and the row 4 text gone outside 0..4; the other arrow comes back.
    #[test]
    fn gu34_off_level_arrow_held_passes_the_ends() {
        let now = 1_000_000;
        let mut o = Organiser::new();
        o.small = false;
        o.level_bound = false;
        level_card(&mut o, 1);
        o.hold = Some((HoldStep::Level(-1), 0));
        o.hold_repeat(now);
        assert_eq!(card_level(&o), (0, [2, 0]));
        o.hold_repeat(now + 16);
        assert_eq!(card_level(&o), (-1, [0, 0]));
        o.hold_repeat(now + 32);
        assert_eq!(card_level(&o).0, -2);
        assert_eq!(o.ord.sel.as_ref().unwrap().rows[2], None);
        // back up through the range, then past Very high
        o.hold = Some((HoldStep::Level(1), 0));
        for _ in 0..6 {
            o.hold_repeat(now);
        }
        assert_eq!(card_level(&o), (4, [0, 2]));
        assert!(o.ord.sel.as_ref().unwrap().rows[2].is_some());
        o.hold_repeat(now);
        o.hold_repeat(now);
        assert_eq!(card_level(&o), (6, [0, 0]));
        // the order would carry it unclamped, as the original's `+0x1C`
        assert_eq!(o.ord.sel.as_ref().unwrap().level, 6);
    }

    /// GU34 on (the default): the same hold stops at 0 / 4.
    #[test]
    fn gu34_on_level_arrow_held_stops_at_the_ends() {
        let now = 1_000_000;
        let mut o = Organiser::new();
        o.small = false;
        o.level_bound = true;
        level_card(&mut o, 1);
        o.hold = Some((HoldStep::Level(-1), 0));
        for _ in 0..5 {
            o.hold_repeat(now);
        }
        assert_eq!(card_level(&o), (0, [2, 0]));
        o.hold = Some((HoldStep::Level(1), 0));
        for _ in 0..9 {
            o.hold_repeat(now);
        }
        assert_eq!(card_level(&o), (4, [0, 2]));
    }

    /// A click on a job card level arrow steps once (the press, 0x5B1600 on the gate's first open frame); held, it
    /// repeats only from 300 ms after the press; the release stops it.
    #[test]
    fn level_arrow_click_steps_once() {
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok() else { return };
        if !g.has_executable() {
            return;
        }
        let Some(name) = ["Week 25.011", "Week 10.012", "Week 11.011"].into_iter().find(|n| crate::testdata::has(&g, n)) else { return };
        let Some(mut s) = crate::testdata::session(&g, name) else { return };
        let mut o = Organiser::new();
        o.small = false;
        o.level_bound = true;
        o.page = Page::Lieutenants;
        level_card(&mut o, 2);
        let up = Btn::Biz(bizcard::BizBtn::Level(1));
        let down = Btn::Biz(bizcard::BizBtn::Level(-1));
        o.buttons.push((600, 504, 20, 20, down));
        o.buttons.push((750, 504, 20, 20, up));
        // a click on Down: one step at the press, none for the frames of an ordinary click, none after the release
        o.click(&mut s, 605, 510);
        assert_eq!(card_level(&o).0, 1, "the press steps once");
        let (step, from) = o.hold.expect("the press arms the repeat");
        assert_eq!(step, HoldStep::Level(-1));
        for t in 0..HOLD_REPEAT_MS {
            o.hold_repeat(from - HOLD_REPEAT_MS + t);
        }
        assert_eq!(card_level(&o).0, 1, "no repeat within the hold delay");
        o.release(&mut s, 605, 510);
        assert_eq!(o.hold, None);
        o.hold_repeat(u64::MAX);
        assert_eq!(card_level(&o).0, 1);
        // Up held: the press, then one step per frame from 300 ms after it, up to Very high
        o.click(&mut s, 755, 510);
        assert_eq!(card_level(&o).0, 2);
        let (step, from) = o.hold.expect("the press arms the repeat");
        assert_eq!(step, HoldStep::Level(1));
        o.hold_repeat(from - 1);
        assert_eq!(card_level(&o).0, 2);
        o.hold_repeat(from);
        o.hold_repeat(from + 16);
        assert_eq!(card_level(&o), (4, [0, 2]));
        o.release(&mut s, 755, 510);
        assert_eq!(o.hold, None);
    }

    /// Which clicks set the wage and close the editor (0x5E7530 / 0x5E7990).
    #[test]
    fn pay_close_rules() {
        assert!(!Organiser::closes_pay(Btn::PayEdit, 0));
        assert!(!Organiser::closes_pay(Btn::PayStep(1), 0));
        assert!(!Organiser::closes_pay(Btn::Person(ObjId(3)), 0));
        assert!(!Organiser::closes_pay(Btn::GangSkill(2), 2));
        assert!(Organiser::closes_pay(Btn::GangSkill(1), 2));
        assert!(Organiser::closes_pay(Btn::GangScroll(4), 0));
        assert!(Organiser::closes_pay(Btn::Mode(0), 0));
        assert!(Organiser::closes_pay(Btn::Nav(1), 0));
    }

    /// Run 79 k (owner play-test: the marker under the stance did not move): a stance button (zones 100..104,
    /// 0x74EF40: the player gang's `+0x4BF + g`) moves our mark at once (0x4785D0 reads it through 0x74EF10); the
    /// gang's mark is its stance towards us (`+0x4BB + me`, 0x74EF70) and does not move.
    #[test]
    fn diplomacy_mark_follows_the_offer_week25() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let me = s.player();
        let other = (0..s.world.gangs.len()).find(|&x| x != me).unwrap();
        let theirs = usize::from(sim::week::gang_data(&s.world, other).stance[me]).min(4);
        let mut o = Organiser::new();
        o.page = Page::Gangs;
        for k in [4u8, 0, 2] {
            o.fire(&mut s, Btn::Offer(other as u8, k), None, 0, 0);
            assert_eq!(stance_marks(&s.world, me, other), (usize::from(k), theirs), "offer {k}");
        }
    }

    /// Run with either the install or an independent art pack. Each fix set needs
    /// a fresh process because the organiser reads the global settings at startup.
    #[test]
    fn wanted_pool_card() {
        let pack = std::env::var_os("OPENGOC_ASSET_PACK");
        let source = std::env::var("OPENGOC_ASSET_MODE").ok();
        let Ok(dir) = crate::game_directory(&[], source.as_deref(), pack.as_deref()) else {
            eprintln!("skipped: pool cards need game data");
            return;
        };
        let Ok(mode) = std::env::var("OPENGOC_TEST_POOL_MODE") else {
            for mode in ["default", "original"] {
                let out = crate::editor_build_tests::hidden_command(std::env::current_exe().unwrap())
                    .args(["organiser::frontend2_tests::wanted_pool_card", "--exact", "--nocapture"])
                    .env("OPENGOC_TEST_POOL_MODE", mode)
                    .output().unwrap();
                let log = String::from_utf8_lossy(&out.stdout);
                assert!(out.status.success() && log.contains("1 passed"), "{mode} {log} {}", String::from_utf8_lossy(&out.stderr));
            }
            return;
        };
        let args = if mode == "original" { vec!["--original-bugs".into()] } else { vec![] };
        crate::fixes::init(&args, crate::edition::Edition::Legacy);
        assert_eq!(crate::fixes::original_mode(), mode == "original");
        let g = crate::asset_source(dir, pack, source.as_deref(), None).unwrap();
        org_art::prepare_layout(&g).unwrap();
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
        let id = pool_hoods(&s.world, player_gang(&s), 0)[0];
        for width in [640, 800, 1024] {
            let mut nickname = |state, pool: bool| {
                let flags = sim::court_week::hood_flags_mut(&mut s.world.obj_mut(id).data).unwrap();
                *flags = (*flags & !0xc0) | state;
                let mut o = Organiser::new();
                o.mode_click(&s, 0);
                let mut f = Frame::new(width, width * 3 / 4);
                o.draw(&mut f, &art, &s);
                let rec = crate::org_rec::hoodlist_page().unwrap().cards[0].names[1];
                f.small = o.small;
                if !pool {
                    // Render the same card at the same position through the Gangs path (0x750EF0).
                    assert!(o.hood_list_rec(&mut f, &art, &s, vec![id], false));
                }
                let (x, y) = rec.at(&f, o.ox, o.oy);
                let (x, y) = f.map(x, y);
                (y..y + 12).flat_map(|row| {
                    let i = (row * width + x) as usize;
                    f.px[i..i + 12].iter().copied()
                }).collect::<Vec<_>>()
            };
            assert_ne!(nickname(0, true), nickname(0x40, true), "missing wanted mark at {width}");
            assert_eq!(nickname(0x80, true), nickname(0xc0, true), "arrested at {width}");
            assert_eq!(nickname(0, false), nickname(0x40, false), "wanted mark on Gangs at {width}");
        }
    }

    /// Right page 5 list (0x602560): only the gang pool, at most 96 per tab, descending by the tab's skill byte; a
    /// hood given to a lieutenant leaves it (Week 25.011: 197 pool hoods).
    #[test]
    fn hoodlist_pool_only() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = player_gang(&s);
        let go = s.world.obj(gang);
        let pool: Vec<ObjId> = go.child_list("hoods_a").iter().chain(go.child_list("hoods_b")).copied().collect();
        let lt = ["t1f_a", "t1f_b"].iter().find_map(|l| go.child_list(l).first().copied()).unwrap();
        assert!(pool.len() > 96, "pool {}", pool.len());
        for skill in 0..11 {
            let ids = pool_hoods(&s.world, gang, skill);
            assert_eq!(ids.len(), 96);
            assert!(ids.iter().all(|id| pool.contains(id)));
            let key = |id: ObjId| {
                let (_, a) = sim::hoods::abilities(&s.world, id).unwrap();
                if skill == 0 { a.intelligence } else { a.skills.unwrap()[[9, 3, 7, 1, 8, 0, 5, 6, 2, 4][skill - 1]] }
            };
            assert!(ids.windows(2).all(|p| key(p[0]) >= key(p[1])));
            // The 96 kept are the best: no left-out pool hood beats the last entry.
            let last = key(ids[95]);
            assert!(pool.iter().filter(|id| !ids.contains(id)).all(|&id| key(id) <= last));
        }
        let first = pool_hoods(&s.world, gang, 0)[0];
        actions::assign(&mut s.world, gang, first, lt).unwrap();
        assert!(!pool_hoods(&s.world, gang, 0).contains(&first));
        let go = s.world.obj(gang);
        assert_eq!(go.child_list("hoods_a").len() + go.child_list("hoods_b").len(), pool.len() - 1);
    }

    /// Owner report 2026-11-10 P7: a pool hood given to a lieutenant (`Org_give_pool_hood` 0x67ED30) and a hood sent
    /// back to the pool (0x67E3F0) recheck the lieutenant's plans (0x5BBB30), which sets the time badge `+0x174`
    /// (Week 25.011).
    #[test]
    fn squad_change_rechecks_time() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = player_gang(&s);
        let go = s.world.obj(gang);
        let lts: Vec<ObjId> = go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().collect();
        let lt = lts.into_iter().find(|&l| !squad_full(&s.world, l)).unwrap();
        let f174 = |s: &crate::session::Session| match &s.world.obj(lt).data {
            ObjData::T1F(t) => t.f_174,
            _ => unreachable!(),
        };
        let set = |s: &mut crate::session::Session, v: u32| {
            if let ObjData::T1F(t) = &mut s.world.obj_mut(lt).data {
                t.f_174 = v;
            }
        };
        // the fresh check's value for the squad after the move
        let hood = pool_hoods(&s.world, gang, 0)[0];
        let mut probe = s.world.clone();
        actions::assign(&mut probe, gang, hood, lt).unwrap();
        let mut ids = s.tick.next_order_id;
        let want = sim::plans::world::recheck_plans(&mut probe, gang, lt, &mut ids);
        set(&mut s, 0xDEAD);
        let mut o = Organiser::new();
        o.sel = Some(hood);
        o.act(&mut s, Act::Give(lt));
        assert!(s.world.obj(lt).child_list("hoods_a").contains(&hood));
        assert_eq!(f174(&s) as i32, want);
        set(&mut s, 0xDEAD);
        o.sel = Some(hood);
        o.act(&mut s, Act::ToPool);
        assert!(!s.world.obj(lt).child_list("hoods_a").contains(&hood));
        assert_ne!(f174(&s), 0xDEAD);
    }

    /// Owner report 2026-11-11 R2: a car given to a lieutenant on the Resources page (`res_do`, the op its drops
    /// run) shows in his card's car counter (0x46FD00: object `+0x22C`, the count of his car list), as do a bought
    /// one and a taken one (Week 25.011).
    #[test]
    fn lt_card_counts_given_cars() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        let mut o = Organiser::new();
        o.page = Page::Resources;
        o.holder = Some(lt);
        let me = s.player();
        sim::week::gang_data_mut(&mut s.world, me).cash = 1_000_000;
        let m = 0;
        let cars = |s: &crate::session::Session| lt_counters(&s.world, lt)[2];
        let n0 = cars(&s);
        o.res_do(&mut s, resdrag::ResOp::BuyVehicle, m);
        assert_eq!(cars(&s), n0 + 1, "bought: {}", o.msg);
        // to the gang's pool and given back
        o.res_do(&mut s, resdrag::ResOp::TakeVehicle, m);
        assert_eq!(cars(&s), n0, "taken: {}", o.msg);
        o.res_do(&mut s, resdrag::ResOp::GiveVehicle, m);
        assert_eq!(cars(&s), n0 + 1, "given: {}", o.msg);
    }

    /// Promote Hood / Send to Other Team (0x5E7530 cases 0x9D / 0x9F, 0x5E7990): the press only arms the button,
    /// the release over it acts; leaving the button while held cancels (Week 25.011).
    #[test]
    fn frontend3_send_on_release() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = player_gang(&s);
        let go = s.world.obj(gang);
        // Squads of 9, 9, 6, 9, 3, 9 hoods: Send is disabled for the full ones.
        let lts: Vec<ObjId> = go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().collect();
        let full: Vec<bool> = lts.iter().map(|&l| squad_full(&s.world, l)).collect();
        assert_eq!(full, [true, true, false, true, false, true]);
        let lt = lts[2];
        let hood = pool_hoods(&s.world, gang, 0)[0];
        let in_squad = |s: &crate::session::Session| s.world.obj(lt).child_list("hoods_a").contains(&hood);
        let mut o = Organiser::new();
        o.small = false;
        o.sel = Some(hood);
        o.buttons.push((100, 100, 40, 20, Btn::Send(lt)));
        // Press, move off, release: nothing.
        o.click(&mut s, 110, 110);
        assert_eq!(o.armed, Some(Btn::Send(lt)));
        o.held(300, 300);
        assert_eq!(o.armed, None);
        o.release(&mut s, 110, 110);
        assert!(!in_squad(&s));
        // Press, release elsewhere: nothing.
        o.click(&mut s, 110, 110);
        o.release(&mut s, 300, 300);
        assert!(!in_squad(&s));
        // Press, release over it: the hood joins the lieutenant.
        o.click(&mut s, 110, 110);
        assert!(!in_squad(&s));
        o.held(120, 105);
        o.release(&mut s, 120, 105);
        assert!(in_squad(&s));
        assert_eq!(o.armed, None);
    }

    /// Recruit release actions (0x5E8140): 0x9D / 0x9F / 0x9B ask first for an accountant / lawyer replacing the
    /// current one and for a hood as New Lieutenant ($50 box), then hire; 0xE9 hires every non-0x1A/0x1B
    /// candidate to the pool without a box (0x6818F0 -> 0x681980). Week 25.011.
    #[test]
    fn frontend2_recruit_release_actions() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = player_gang(&s);
        // Week 25.011 has no candidates (`+0x27C` empty).
        assert!(s.world.obj(gang).child_list("any").is_empty());
        // Two unattached hoods made candidates (the save may have none).
        let free: Vec<ObjId> = s.world.lists.mixed_a.iter().copied().filter(|&h| s.world.obj(h).class == Class::Hood).take(2).collect();
        assert_eq!(free.len(), 2);
        for &h in &free {
            s.world.lists.mixed_a.retain(|&x| x != h);
            actions::attach(&mut s.world, h, gang, "any");
        }
        let mut o = Organiser::new();
        o.small = false;
        o.page = Page::Recruit;
        o.sel = Some(free[0]);
        let lt0 = s.world.obj(gang).child_list("t1f_a").len();
        o.buttons.push((100, 100, 40, 20, Btn::Act(Act::Hire(Hire::Lieutenant))));
        o.click(&mut s, 110, 110);
        o.release(&mut s, 110, 110);
        // the Yes / No box (`+0x13CC +0x8B2`, confirm.rs); Yes runs 0x680DC0
        assert!(o.box_text().is_some_and(|t| t.contains("extra $50")), "{:?}", o.box_text());
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), lt0);
        o.top_answer(&mut s, 2);
        assert!(!o.box_open());
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), lt0 + 1);
        // Hire All: the other candidate (and any hood candidates of the save) join the pool on release.
        let pool0 = s.world.obj(gang).child_list("hoods_a").len();
        o.buttons.push((200, 100, 40, 20, Btn::Act(Act::HireAll)));
        o.click(&mut s, 210, 110);
        assert_eq!(s.world.obj(gang).child_list("hoods_a").len(), pool0);
        o.release(&mut s, 210, 110);
        assert!(s.world.obj(gang).child_list("hoods_a").contains(&free[1]));
        assert!(s.world.obj(gang).child_list("any").iter().all(|&c| matches!(s.world.obj(c).class, Class::T1A | Class::T1B | Class::T1F)));
        // Hood-list / Gangs scroll arrows (0x5E7990 / 0x5ED230): the release scrolls, the press only arms.
        o.page = Page::Gangs;
        o.buttons.push((300, 100, 40, 20, Btn::GangScroll(4)));
        o.click(&mut s, 310, 110);
        assert_eq!((o.gang_scroll, o.armed), (0, Some(Btn::GangScroll(4))));
        o.release(&mut s, 310, 110);
        assert_eq!((o.gang_scroll, o.armed), (4, None));
    }

    /// Swap mode (zone 0x69, `+0x1455`) and its move button (zone 0x71 `+0x145C` -> 0x67F8B0 -> 0x67F9A0): a target
    /// lieutenant is chosen, the card's selected hood moves there on release; no button for a full target squad.
    #[test]
    fn frontend2_swap_move_hood() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let go = s.world.obj(player_gang(&s));
        let lts: Vec<ObjId> = go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().collect();
        let (from, full, to) = (lts[0], lts[1], lts[2]);
        let hood = *s.world.obj(from).child_list("hoods_a").first().unwrap();
        let mut o = Organiser::new();
        o.small = false;
        o.swap_fix = true;
        o.sel = Some(hood);
        assert_eq!(o.move_btn(&s, from), None);
        o.buttons.push((0, 0, 10, 10, Btn::Swap));
        o.click(&mut s, 5, 5);
        assert!(o.swap);
        o.swap_to = Some(full);
        assert_eq!(o.move_btn(&s, from), None);
        o.swap_to = Some(to);
        let b = o.move_btn(&s, from).unwrap();
        assert_eq!(b, Btn::MoveHood(to));
        o.buttons.push((100, 100, 40, 20, b));
        o.click(&mut s, 110, 110);
        assert!(s.world.obj(from).child_list("hoods_a").contains(&hood));
        o.release(&mut s, 110, 110);
        assert!(s.world.obj(to).child_list("hoods_a").contains(&hood));
        assert!(!s.world.obj(from).child_list("hoods_a").contains(&hood));
        o.click(&mut s, 5, 5);
        assert!(!o.swap && o.swap_to.is_none());
    }

    /// Page-5 list rules (0x601390, 0x5E7530): back one page when the list shrinks to the scroll; the current
    /// skill tab keeps the scroll, another tab resets it.
    #[test]
    fn frontend2_hood_list_scroll_rules() {
        assert_eq!(list_scroll(8, 8, true), 4);
        assert_eq!(list_scroll(8, 9, true), 8);
        assert_eq!(list_scroll(4, 0, true), 0);
        assert_eq!(list_scroll(8, 8, false), 8);
        let mut o = Organiser::new();
        o.hl_scroll = 8;
        let k = o.hl_skill;
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        o.small = false;
        o.fire(&mut s, Btn::GangSkill(k), None, 0, 0);
        assert_eq!(o.hl_scroll, 8);
        o.fire(&mut s, Btn::GangSkill((k + 1) % 11), None, 0, 0);
        assert_eq!(o.hl_scroll, 0);
    }

    /// Which buttons wait for the release (0x5E7530 / 0x5E7E50 set `+0x3B70`): Promote / Send everywhere, the
    /// Recruit page's hire buttons and scroll arrows only there; Pay Demand toggles on the press.
    #[test]
    fn frontend3_release_buttons() {
        let mut o = Organiser::new();
        assert!(o.on_release(Btn::PromoteHood));
        assert!(o.on_release(Btn::GangScroll(4)));
        assert!(o.on_release(Btn::Send(ObjId(4))));
        assert!(!o.on_release(Btn::RecScroll(4)));
        o.page = Page::Recruit;
        assert!(o.on_release(Btn::RecScroll(-4)));
        assert!(o.on_release(Btn::Act(Act::Hire(Hire::Pool))));
        assert!(!o.on_release(Btn::RecPay));
        assert!(!o.on_release(Btn::RecCat(1)));
        assert!(!o.on_release(Btn::Act(Act::Sack)));
    }

    /// Resources panel: Vehicles (0x5312D0, `+0x3B11`) shows the vehicles panel even for a lieutenant, Weapons
    /// (0x531030, `+0x3ADF`) the weapons panel; accountants / lawyers only have the vehicles panel.
    #[test]
    fn res_panel_by_mode() {
        let mut o = Organiser::new();
        assert!(o.res_weapons(true));
        assert!(!o.res_weapons(false));
        o.res_mode = 1;
        assert!(!o.res_weapons(true));
        o.res_mode = 2;
        assert!(o.res_weapons(true));
        assert!(!o.res_weapons(false));
    }
}

#[cfg(test)]
mod frontend15_tests {
    use super::*;

    fn week25() -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::testdata::session(&g, "Week 25.011")
    }

    fn lts(s: &Session) -> Vec<ObjId> {
        let go = s.world.obj(player_gang(s));
        go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().collect()
    }

    fn drawn(s: &Session, o: &mut Organiser) -> Option<Frame> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        org_art::get()?;
        let art = Art::load(&g).ok()?;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, s);
        Some(f)
    }

    #[test]
    fn quiet_footer_keeps_the_swap_target() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        let player = s.player();
        for width in [800, 640] {
            let mut o = Organiser::new();
            let mut f = Frame::new(width, width * 3 / 4);
            let footer = |frame: &Frame| {
                let k = |v| (v * width / 800) as usize;
                (k(557)..k(576)).flat_map(|y| {
                    let start = y * width as usize;
                    frame.px[start+k(60)..start+k(372)].iter().copied()
                }).collect::<Vec<_>>()
            };
            o.swap_fix = false;
            o.draw(&mut f, &art, &s);
            let plain = footer(&f);
            sim::week::gang_data_mut(&mut s.world, player).cash += 1;
            o.swap_fix = true;
            o.draw(&mut f, &art, &s);
            assert_eq!(plain, footer(&f), "cash and inactive swap must not print");
            let &(x, y, w, h, _) = o.buttons.iter().find(|b| b.4 == Btn::Swap).unwrap();
            assert_eq!(o.hit((x + w / 2) * width / 800, (y + h / 2) * width / 800), Some(Btn::Swap));
            o.fire(&mut s, Btn::Swap, None, 0, 0);
            o.draw(&mut f, &art, &s);
            assert_ne!(plain, footer(&f), "active swap needs feedback");
        }
    }

    /// Owner play-test 2026-12-20 22:59: "Explosives given." was printed over the book's bottom edge. No action
    /// message is drawn on the book, on any page.
    #[test]
    fn action_message_is_not_drawn_on_the_book() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        if org_art::get().is_none() {
            return;
        }
        let art = Art::load(&g).unwrap();
        let s = Session::new_game(&g, "Scene1.dat").unwrap();
        for page in [Page::Resources, Page::Lieutenants, Page::Recruit, Page::Accountant, Page::Lawyer] {
            let mut o = Organiser::new();
            o.page = page;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            let plain = f.px.clone();
            o.msg = "Explosives given.".into();
            o.draw(&mut f, &art, &s);
            assert!(plain == f.px, "{page:?}: the action message was drawn");
        }
    }

    /// GU3 must not leave a swap target over the right page's map.
    #[test]
    fn gu3_swap_row_on_the_left_status_line() {
        let Some(s) = week25() else { return };
        let l = lts(&s);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        o.swap_fix = true;
        if drawn(&s, &mut o).is_none() {
            return;
        }
        let swaps: Vec<_> = o.buttons.iter().filter(|b| b.4 == Btn::Swap).copied().collect();
        assert_eq!(swaps.len(), 1, "one swap row");
        let (x, y, w, _, _) = swaps[0];
        assert!(x >= o.ox + 60 && x + w <= o.ox + 372, "swap row x {x}..{} off the left page", x + w);
        assert_eq!(y, o.oy + 557);
        // without the fix there is none (the shipped original has no record with zone 0x69)
        let mut o2 = Organiser::new();
        o2.page = Page::Lieutenants;
        o2.lt = Some(l[0]);
        o2.swap_fix = false;
        if drawn(&s, &mut o2).is_some() {
            assert!(!o2.buttons.iter().any(|b| b.4 == Btn::Swap));
        }
    }

    /// Run 34 play-test: the Lieutenants page drew front-end lines ("304 people, wages ...", "Gangster pool (197)",
    /// "Swap mode", "Hood's pay", "Offer $...") in the gap below the card. In the original (0x46FD00 / hit test
    /// 0x58F810) that gap is the squad hood card (`+0x58E`, a squad row clicked) with its five buttons; the pool is
    /// the mode group's Pool item and there is no swap-mode record. The squad panel button goes back from the hood
    /// card to the squad panel (0x5E5E70 case 0x6B), and the hood's pay editor is the 0x471280 panel.
    #[test]
    fn squad_row_shows_hood_card() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let h = s.world.obj(l[0]).child_list("hoods_a")[0];
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        if drawn(&s, &mut o).is_none() {
            return;
        }
        let has = |o: &Organiser, b: Btn| o.buttons.iter().any(|x| x.4 == b);
        assert!(!has(&o, Btn::Group(Group::Pool)) && !has(&o, Btn::Swap) && !has(&o, Btn::HoodPay));
        assert!(has(&o, Btn::Person(h)) && has(&o, Btn::Skills(true)));
        o.fire(&mut s, Btn::Person(h), None, 0, 0);
        assert_eq!(o.shown_card(&s), Some(h));
        drawn(&s, &mut o);
        // the card's buttons at the records' places (0x608.. at y 311), the squad rows gone
        let at = |o: &Organiser, b: Btn| o.buttons.iter().find(|x| x.4 == b).map(|x| (x.0, x.1));
        assert_eq!(at(&o, Btn::Act(Act::ToPool)), Some((62, 311)));
        assert_eq!(at(&o, Btn::HoodPay), Some((218, 311)));
        assert!(!has(&o, Btn::Person(h)) && has(&o, Btn::Skills(false)));
        // Hood's Pay opens the panel (428, 430) with Increase / Decrease
        o.fire(&mut s, Btn::HoodPay, None, 0, 0);
        drawn(&s, &mut o);
        assert!(o.buttons.iter().any(|x| x.4 == Btn::PayStep(1) && (x.0, x.1) == (428, 504)));
        // the panel button: back to the squad panel
        o.fire(&mut s, Btn::Skills(false), None, 0, 0);
        assert_eq!(o.shown_card(&s), None);
        drawn(&s, &mut o);
        assert!(has(&o, Btn::Person(h)));
        // GU3 fixed: the swap rows come back (right page)
        o.swap_fix = true;
        drawn(&s, &mut o);
        assert!(has(&o, Btn::Swap));
    }

    /// Fan edition (docs/fan_qol.md item 1): the squad rows end in the hood's weekly wage; the Legacy frame is
    /// unchanged and the Fan one differs only inside the squad panel's rows.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_squad_wages() {
        let Some(s) = week25() else { return };
        let l = lts(&s);
        let mut o = Organiser::new();
        assert!(!o.fan, "tests run as Legacy");
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        let Some(a) = drawn(&s, &mut o) else { return };
        o.fan = true;
        let b = drawn(&s, &mut o).unwrap();
        let squad = squad_rows(&s.world, l[0]);
        let rows: Vec<(i32, i32, i32, i32)> =
            o.buttons.iter().filter(|x| matches!(x.4, Btn::Person(p) if squad.contains(&p))).map(|x| (x.0, x.1, x.2, x.3)).collect();
        assert_eq!(rows.len(), squad.len());
        let mut n = 0;
        for y in 0..600 {
            for x in 0..800 {
                if a.px[(y * 800 + x) as usize] != b.px[(y * 800 + x) as usize] {
                    n += 1;
                    assert!(rows.iter().any(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 - 4 && y < r.1 + r.3 + 4), "change at {x},{y}");
                }
            }
        }
        assert!(n > 0, "the Fan squad rows show the wages");
        o.fan = false;
        assert!(drawn(&s, &mut o).unwrap().px == a.px);
        // the street popup's abilities panel: a last "Wage" row in the Fan edition only
        let h = squad_rows(&s.world, l[0])[0];
        let legacy = crate::person_popup::stats_rows_fan(&s, h, false);
        let fan = crate::person_popup::stats_rows_fan(&s, h, true);
        assert_eq!(fan.len(), legacy.len() + 1);
        let paid = sim::hoods::wage_state(&s.world, h).unwrap().paid;
        assert_eq!(fan.last().unwrap(), &("Wage", format!("${paid}")));
    }

    /// Run 34 G: the squad hood card's overlays `+0x64E` (prison bars) / `+0x654` (tied to a chair) follow the record
    /// flags `+0x23` / `+0x24`, which the shipped 0x5FF5E0 never sets: off by default even for an arrested or
    /// captive hood; with the GU4 fix `+0x84` bit 7 gives the bars and bit 19 the chair (as 0x601390 / 0x750EF0),
    /// drawn over the portrait (59, 214).
    #[test]
    fn hood_card_overlays_gu4() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let h = s.world.obj(l[0]).child_list("hoods_a")[0];
        assert_eq!(hood_card_flags(&s.world, h, true), [false, false]);
        let set = |s: &mut Session, f: u32| {
            if let Some(fl) = sim::court_week::hood_flags_mut(&mut s.world.obj_mut(h).data) {
                *fl = (*fl & !0x80080) | f;
            }
        };
        set(&mut s, 0x80);
        assert_eq!(hood_card_flags(&s.world, h, false), [false, false]);
        assert_eq!(hood_card_flags(&s.world, h, true), [true, false]);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[0]);
        o.show_card_of(&s, h);
        o.sel = Some(h);
        let Some(plain) = drawn(&s, &mut o) else { return };
        o.hood_overlay_fix = true;
        let bars = drawn(&s, &mut o).unwrap();
        let area = |f: &Frame| (214..294).flat_map(|y| (59..139).map(move |x| (x, y))).map(|(x, y)| f.px[y * 800 + x]).collect::<Vec<_>>();
        let diff = area(&plain).iter().zip(area(&bars)).filter(|(a, b)| **a != *b).count();
        assert!(diff > 1000, "bars over the portrait: {diff} pixels");
        set(&mut s, 0x80080);
        assert_eq!(hood_card_flags(&s.world, h, true), [false, true]);
        let chair = drawn(&s, &mut o).unwrap();
        assert_ne!(area(&chair), area(&bars));
        o.hood_overlay_fix = false;
        assert_eq!(area(&drawn(&s, &mut o).unwrap()), area(&plain).iter().copied().collect::<Vec<_>>(), "off: as the original");
    }

    /// Run 34 G: with the front-end details panel gone, the card's third button (Demote Lieutenant, zone 0x68) demotes
    /// the card's lieutenant on the release (0x5E6C20 -> 0x67D340 -> `Org_demote_lieutenant` 0x67D3D0), also while a
    /// hood of his squad is the selected person.
    #[test]
    fn card_demote_button() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(l[1]);
        o.sel = Some(s.world.obj(l[1]).child_list("hoods_a")[0]);
        if drawn(&s, &mut o).is_none() {
            return;
        }
        let (x, y) = o.buttons.iter().find(|b| b.4 == Btn::LtDemote).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2)).expect(formats::tables::ui_text::tip(121));
        o.click(&mut s, x, y);
        assert_eq!(lts(&s).len(), l.len(), "waits for the release");
        o.release(&mut s, x, y);
        assert_eq!(lts(&s).len(), l.len() - 1);
        assert!(!lts(&s).contains(&l[1]));
    }

    /// Run 34: the Recruit page (right page 6) keeps the Lieutenants left page (0x418230: set_pages(0, 6)): card,
    /// tabs (choosing the recruit-team lieutenant), report column, mode group, squad panel; no front-end lines,
    /// and no person selection that the hire buttons would take. Tab 5 again goes back.
    #[test]
    fn recruit_keeps_lieutenants_left_page() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        if drawn(&s, &mut o).is_none() {
            return;
        }
        let has = |o: &Organiser, f: &dyn Fn(Btn) -> bool| o.buttons.iter().any(|x| f(x.4));
        assert!(has(&o, &|b| b == Btn::TeamLt(l[1])));
        assert!(has(&o, &|b| b == Btn::Mode(0)) && has(&o, &|b| b == Btn::Clip(clipboard::ClipBtn::Open)));
        // no candidates: the only person zones are the squad rows (run 78 h: clickable on this page too)
        let rows = squad_rows(&s.world, l[0]);
        assert!(!rows.is_empty() && has(&o, &|b| b == Btn::Person(rows[0])));
        assert!(!has(&o, &|b| matches!(b, Btn::Person(p) if !rows.contains(&p))));
        o.fire(&mut s, Btn::TeamLt(l[1]), None, 0, 0);
        assert_eq!((o.lt, o.sel), (Some(l[1]), None));
        o.fire(&mut s, Btn::Rep(reports::RepBtn::Tab(5)), None, 0, 0);
        assert_eq!(o.page, Page::Lieutenants);
    }

    #[test]
    fn diplomacy_uses_chosen_boss_names() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let Some(mut s) = crate::testdata::session(&dir, "Week 11.011") else { return };
        let me = s.player();
        let g = sim::week::gang_data_mut(&mut s.world, me);
        g.first_name[..4].copy_from_slice(b"Zed\0");
        g.nick_name[..4].copy_from_slice(b"Zip\0");
        g.second_name[..4].copy_from_slice(b"D\xEDx\0");
        assert_eq!(boss_lines(g), ["Zed", "\"Zip\"", "Díx"]);
    }

    #[test]
    fn every_informer_opens_the_offer_page_from_either_map() {
        for index in 0..3 {
            for plan in [false, true] {
                let mut book = Organiser::new();
                book.gangs_map = true;
                book.gangs_plan = plan;
                book.clip.open = true;
                book.open_informer(index);
                assert_eq!(book.informer, Some(index));
                assert!(!book.gangs_map && !book.gangs_plan && !book.clip.open);
            }
        }
    }

    /// Run 34: the Gangs page card header is the gang's short name `+0x2BC` (0x750E00), "K. Urick" in Week 25.011,
    /// not the front-end "gang N (First Last)".
    #[test]
    fn gangs_header_short_name() {
        let Some(s) = week25() else { return };
        let me = s.player();
        let other = (0..4).find(|&g| g != me).unwrap();
        let t = gang_header(&sim::week::gang_data(&s.world, other).f_2bc);
        assert_eq!(t, "K. Urick");
        for g in 0..s.world.gang_count() {
            let gd = sim::week::gang_data(&s.world, g);
            let h = gang_header(&gd.f_2bc);
            let first: String = gd.first_name.iter().take(1).map(|&c| char::from(c)).collect();
            assert!(h.starts_with(&format!("{first}. ")), "gang {g}: {h:?}");
        }
    }

    /// Swap mode as shipped (GU3 off): nothing sets the target `+0x140` / right page 3, so a tab click in swap mode
    /// changes the card (0x5EE200) and the move button `+0x145C` stays disabled; the fix brings the run-14 target
    /// and move button back.
    #[test]
    fn frontend15_swap_original() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let hood = *s.world.obj(l[0]).child_list("hoods_a").first().unwrap();
        let mut o = Organiser::new();
        o.small = false;
        o.lt = Some(l[0]);
        o.sel = Some(hood);
        o.fire(&mut s, Btn::Swap, None, 0, 0);
        assert!(o.swap);
        o.swap_to = Some(l[2]);
        assert_eq!(o.move_btn(&s, l[0]), None);
        o.fire(&mut s, Btn::Person(l[2]), None, 0, 0);
        assert_eq!((o.lt, o.sel, o.swap), (Some(l[2]), Some(l[2]), true));
        o.swap_fix = true;
        o.lt = Some(l[0]);
        o.sel = Some(hood);
        assert_eq!(o.move_btn(&s, l[0]), Some(Btn::MoveHood(l[2])));
    }

    /// Lieutenants-page pay editors: the card's (zone 0x6A, 0x417E40 / 0x67FC90) and the squad hood's (zone 0x70,
    /// 0x417EB0 / 0x67FE60), offer `+0x4138` stepped by Increase / Decrease held (0xA0..0xA3, 0x5E6C20); opening one
    /// sets the other's wage; a squad row keeps the hood's editor with its record (no Increase for another hood, a
    /// second Hood's Pay does nothing there); a tab change sets the wage and closes it.
    #[test]
    fn frontend15_left_pay_editors() {
        let Some(mut s) = week25() else { return };
        let l = lts(&s);
        let squad: Vec<ObjId> = s.world.obj(l[0]).child_list("hoods_a").to_vec();
        let (h0, h1) = (squad[0], squad[1]);
        let paid = |s: &Session, id| sim::hoods::wage_state(&s.world, id).unwrap().paid;
        let (lt_paid, h0_paid) = (paid(&s, l[0]), paid(&s, h0));
        let mut o = Organiser::new();
        o.small = false;
        o.lt = Some(l[0]);
        o.sel = Some(l[0]);
        o.fire(&mut s, Btn::LtPay, None, 0, 0);
        assert_eq!(o.pay_edit, Some((l[0], i32::from(lt_paid))));
        assert_eq!(o.left_offer(&s), Some(i32::from(lt_paid)));
        o.buttons.push((10, 10, 20, 20, Btn::PayStep(1)));
        // Increase Pay held past the hold delay (0x5E4500 `+0x2648`)
        o.hold = Some((HoldStep::Pay(1), 0));
        for _ in 0..3 {
            o.held(15, 15);
        }
        // A squad row closes the card's editor (0x417AF0 -> 0x67FC90).
        o.fire(&mut s, Btn::Person(h0), None, 0, 0);
        assert_eq!(o.pay_edit, None);
        assert_eq!(paid(&s, l[0]), lt_paid + 3);
        o.fire(&mut s, Btn::HoodPay, None, 0, 0);
        assert_eq!((o.pay_edit, o.pay_squad), (Some((h0, i32::from(h0_paid))), true));
        o.held(15, 15);
        o.fire(&mut s, Btn::Person(h1), None, 0, 0);
        assert_eq!(o.pay_edit.map(|e| e.0), Some(h0));
        assert_eq!(o.left_offer(&s), None);
        o.fire(&mut s, Btn::HoodPay, None, 0, 0);
        assert_eq!(o.pay_edit.map(|e| e.0), Some(h0));
        o.fire(&mut s, Btn::Person(h0), None, 0, 0);
        assert_eq!(o.left_offer(&s), Some(i32::from(h0_paid) + 1));
        // The card's editor opened over the squad one sets the hood's wage first.
        o.fire(&mut s, Btn::LtPay, None, 0, 0);
        assert_eq!(paid(&s, h0), h0_paid + 1);
        assert_eq!((o.pay_edit.map(|e| e.0), o.pay_squad), (Some(l[0]), false));
        o.held(15, 15);
        o.fire(&mut s, Btn::Person(l[1]), None, 0, 0);
        assert_eq!(o.pay_edit, None);
        assert_eq!(paid(&s, l[0]), lt_paid + 4);
    }

    /// Gangs page (0x5ECBA0 / 0x5ED080 / 0x750EF0): the scroll is kept when the list is shorter (no clamp), the shown
    /// gang tab does nothing, another resets the scroll; the Gangs page and right page 5 keep their own tab and
    /// scroll.
    #[test]
    fn frontend15_gangs_list_rules() {
        assert_eq!(list_scroll(8, 8, false), 8);
        assert_eq!(list_scroll(8, 3, false), 8);
        let Some(mut s) = week25() else { return };
        let mut o = Organiser::new();
        o.small = false;
        o.page = Page::Gangs;
        o.fire(&mut s, Btn::GangTab(1), None, 0, 0);
        o.fire(&mut s, Btn::GangScroll(4), None, 0, 0);
        o.fire(&mut s, Btn::GangSkill(3), None, 0, 0);
        o.fire(&mut s, Btn::GangScroll(4), None, 0, 0);
        o.fire(&mut s, Btn::GangTab(1), None, 0, 0);
        assert_eq!((o.gang_skill, o.gang_scroll), (3, 4));
        o.fire(&mut s, Btn::GangTab(2), None, 0, 0);
        assert_eq!(o.gang_scroll, 0);
        o.fire(&mut s, Btn::GangScroll(4), None, 0, 0);
        o.page = Page::Lieutenants;
        o.fire(&mut s, Btn::GangScroll(4), None, 0, 0);
        o.fire(&mut s, Btn::GangScroll(4), None, 0, 0);
        assert_eq!((o.hl_skill, o.hl_scroll, o.gang_skill, o.gang_scroll), (0, 8, 3, 4));
    }

    /// The "extra $50" of Recruit as New Lieutenant (0x5EDC40 box, 0x680E40): no cash is taken; `Gang_add_member`
    /// 0x6D8D10 sets demand `+0x9A` (0x460A20) and wage `+0x7E` with the new class 0x1F (base 100 instead of the
    /// hood's 50), so he costs $50 more a week than the same hood hired to the pool.
    #[test]
    fn frontend15_new_lieutenant_costs_50() {
        let mut wages = Vec::new();
        let mut cash = Vec::new();
        for to in [Hire::Pool, Hire::Lieutenant] {
            let Some(mut s) = week25() else { return };
            let gang = player_gang(&s);
            let h = s.world.lists.mixed_a.iter().copied().find(|&h| s.world.obj(h).class == Class::Hood).unwrap();
            s.world.lists.mixed_a.retain(|&x| x != h);
            actions::attach(&mut s.world, h, gang, "any");
            let before = sim::week::gang_data(&s.world, s.player()).cash as i64;
            let id = actions::hire(&mut s.world, gang, h, to).unwrap();
            wages.push(sim::hoods::wage_state(&s.world, id).unwrap());
            cash.push(sim::week::gang_data(&s.world, s.player()).cash as i64 - before);
        }
        assert_eq!(cash, [0, 0]);
        assert_eq!(wages[1].demanded, wages[0].demanded + 50);
        assert_eq!(wages[1].paid, wages[1].demanded);
    }

    /// The page clip of the book (`draw_pages`) ends where a page's art ends: 48 + 529 = 577. Measured against the
    /// original's own Options page (`tools/render_compare.py --suite`): its art covers rows 574..576, which the clip at
    /// 574 cut away (693 pixels per row differed). Hand-made frame: a fill over the whole frame reaches row 576 and
    /// stops there; row 47 above the art is untouched.
    #[test]
    fn page_clip_covers_the_whole_page_art() {
        let mut f = crate::gfx::Frame::new(800, 600);
        f.set_clip(0, 48, 800, 48 + PAGE_ART_H);
        f.fill(0, 0, 800, 600, 7);
        let row = |y: i32| f.px[(y * 800 + 100) as usize];
        assert_eq!((row(47), row(48), row(576), row(577)), (0, 7, 7, 0));
    }

    /// The Graphs page opens on the bar graph of all gangs: in the original's own organiser, fresh from `Organiser_open`, the
    /// bytes `+0x3C7B..+0x3C7E` (line, bar, your data, all data) are 0, 1, 0, 1 and the page draws bars
    /// (`tools/render_compare.py --suite`, the Graphs page: the port's default was the line graph).
    #[test]
    fn graphs_page_opens_on_bars_of_all_data() {
        let g = pages::Graph::default();
        assert!(g.bar && g.all && g.cat == 0);
    }

    /// A Resources page reached without one of its entries (`o.page` set directly, as the emulator capture of
    /// 2026-11-27 reached it with a bare set_pages(10, 10)) keeps the zeroed tab states `+0x3B3C` of a new organiser:
    /// every slot plain, no disabled faces over the book's printed hoods; the Lieutenants page draws the disabled
    /// faces of the empty slots (`Org_draw_group` 0x629B10 draws `disabled + i` for state 2). That capture measured
    /// 8,060 -> 6,639 for the plain slots. In play the page is always entered through Weapons / Vehicles or their
    /// jump buttons, which set the real states ([`resources_entry_disables_the_empty_tabs`]).
    #[test]
    fn resources_tab_column_has_no_disabled_faces() {
        use crate::gfx::{Art, Frame};
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(mut s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let art = Art::load(&g).unwrap();
        let render = |page: super::Page| {
            let mut o = super::Organiser::new();
            o.page = page;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            f
        };
        let (r, l) = (render(super::Page::Resources), render(super::Page::Lieutenants));
        let diff = |y0: usize, y1: usize| {
            let mut n = 0;
            for y in y0..y1 {
                for x in 11..56usize {
                    n += usize::from(r.px[y * r.w as usize + x] != l.px[y * l.w as usize + x]);
                }
            }
            n
        };
        let (up, low) = (diff(100, 380), diff(383, 566));
        println!("tab column resources against lieutenants: filled slots {up}, empty slots {low}");
        assert!(up < 500, "the five occupied slots are painted the same on both pages ({up})");
        assert!(low > 3_000, "the three empty slots' disabled faces are not on the Resources page ({low})");
    }

    /// The Resources entries' tab states (`+0x3B3C`, 0x531030 / 0x531170 / 0x5312D0 / 0x5315B0): 0 for each
    /// lieutenant slot, 2 for the rest; a new organiser's array is zeroed.
    #[test]
    fn resources_tab_states_follow_the_lieutenant_count() {
        assert_eq!(super::res_tab_states(1), [0, 2, 2, 2, 2, 2, 2, 2]);
        assert_eq!(super::res_tab_states(5), [0, 0, 0, 0, 0, 2, 2, 2]);
        assert_eq!(super::res_tab_states(8), [0; 8]);
        assert_eq!(super::res_tab_states(0), [2; 8]);
        assert_eq!(super::Organiser::new().res_tabs, [0; 8]);
    }

    /// Owner report 2026-12-22 (one lieutenant; the Vehicles and Weapons pages showed a hood on all eight tabs while
    /// the hood view showed one): Vehicles / Weapons from the Lieutenants page set the tab states (`+0x3B3C`) and
    /// 0x4766B0 draws them, so the Resources page's tab column is the Lieutenants page's: the shown lieutenant's tab
    /// pressed with his rank head, the other lieutenants' plain with theirs, the empty slots disabled.
    #[test]
    fn resources_entry_disables_the_empty_tabs() {
        use crate::gfx::{Art, Frame};
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        let column = |f: &Frame| (100..566usize).flat_map(|y| (11..56usize).map(move |x| (x, y))).map(|(x, y)| f.px[y * f.w as usize + x]).collect::<Vec<_>>();
        let mut checked = 0;
        for name in ["Week 10.012", "Week 25.011", "Week 11.011", "Week 12.012"] {
            let Some(s) = crate::testdata::session(&g, name) else { continue };
            let n = super::lt_slot_count(&s);
            if n == 0 || n >= 8 || crate::org_rec::lt_tabs().is_none() {
                continue;
            }
            let mut o = super::Organiser::new();
            o.page = super::Page::Lieutenants;
            let mut lf = Frame::new(800, 600);
            o.draw(&mut lf, &art, &s);
            for mode in [1u8, 2] {
                let mut o = super::Organiser::new();
                o.page = super::Page::Lieutenants;
                o.draw(&mut Frame::new(800, 600), &art, &s);
                o.mode_click(&s, mode);
                assert_eq!((o.page, o.res_tabs), (super::Page::Resources, super::res_tab_states(n)), "{name} mode {mode}");
                let mut rf = Frame::new(800, 600);
                o.draw(&mut rf, &art, &s);
                let (r, l) = (column(&rf), column(&lf));
                let diff = r.iter().zip(&l).filter(|(a, b)| a != b).count();
                println!("{name} ({n} lieutenants) mode {mode}: tab column against the Lieutenants page {diff}");
                assert!(diff < 500, "{name} mode {mode}: the Resources tabs differ from the Lieutenants tabs ({diff})");
                // the plain-painted column of the bare entry differs over the empty slots
                let mut b = super::Organiser::new();
                b.page = super::Page::Resources;
                let mut bf = Frame::new(800, 600);
                b.draw(&mut bf, &art, &s);
                let bare = column(&bf).iter().zip(&l).filter(|(a, b)| a != b).count();
                assert!(bare > diff + 1_000, "{name}: the empty slots are disabled only after an entry ({bare} / {diff})");
            }
            checked += 1;
        }
        if checked == 0 {
            eprintln!("skipped: no saved game with 1..7 lieutenants");
        }
    }

    #[test]
    fn team_strip_accepts_a_first_click_on_the_scenario_card() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        if !g.has_executable() { return; }
        let Some(mut s) = crate::testdata::session(&g, "Scene1.dat") else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        for page in [Page::Lieutenants, Page::Recruit] {
            let mut o = Organiser::new();
            o.page = page;
            o.draw(&mut Frame::new(800, 600), &art, &s);
            let (x, y) = (o.ox + 100, o.oy + 55);
            assert_eq!(o.cursor(x, y), crate::cursor::CROSS);
            o.click(&mut s, x, y);
            assert!(o.wins_focus());
            let lt = o.card_lt(&s).unwrap();
            o.wins_key(&mut s, 0x85); // End
            for _ in 0..teamname::CAP {
                o.wins_key(&mut s, 8);
            }
            o.wins_key(&mut s, u32::from(b'Z'));
            assert_eq!(teamname::stored(&s.world, lt).unwrap(), b"Z");
        }
    }

    /// 0x531030 / 0x531170 populate the static team-name object and 0x4766B0 draws it at record +0x70.
    /// Use installed scenario data and a synthetic name, not an optional private save that silently skips.
    #[test]
    fn resources_card_draws_the_selected_holders_team_text() {
        use crate::gfx::{Art, Frame};
        let Some(g) = formats::test_game_dir() else {
            eprintln!("skipped: needs installed scenario and interface data");
            return;
        };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = crate::session::Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        let gang = super::player_gang(&s);
        let holder = s.world.obj(gang).child_list("t1f_a")[0];
        let art = Art::load(&g).unwrap();
        let render = |s: &crate::session::Session| {
            let mut o = super::Organiser::new();
            o.page = super::Page::Resources;
            o.holder = Some(holder);
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, s);
            f
        };
        if let sim::world::ObjData::T1F(p) = &mut s.world.obj_mut(holder).data {
            p.blob.0.clear();
        }
        let empty = render(&s);
        if let sim::world::ObjData::T1F(p) = &mut s.world.obj_mut(holder).data {
            p.blob.0 = b"Synthetic team\0".to_vec();
        }
        let named = render(&s);
        let rec = super::teamname::res_rec().unwrap().r800;
        let mut changed = 0;
        for (i, (a, b)) in empty.px.iter().zip(&named.px).enumerate() {
            if a != b {
                let (x, y) = ((i % 800) as i32, (i / 800) as i32);
                assert!((rec.x..rec.x + rec.w).contains(&x) && (rec.y..rec.y + rec.h).contains(&y), "unexpected difference at {x},{y}");
                changed += 1;
            }
        }
        assert!(changed > 0, "the original's static team-name record must draw text");
    }

    /// The Resources page's right page is the book picture (the printed page of `Newspaper.bmp`), not the paper
    /// sprite file 3 #0 that the other card pages lay down: measured on the original's own page (hooks on the record
    /// draws 0x629820 / 0x629870 / 0x629B10 and the blits) its draw list has no (409, 48) draw at all, so its right
    /// page keeps the book's printed article. Painting the sprite there cost 158,302 pixels at 800 x 600. The
    /// organiser's draw clears the frame to 0 first, so an untouched right page stays 0 while a page that lays the
    /// paper down (the Gangs page) does not.
    #[test]
    fn resources_page_leaves_the_right_page_to_the_book() {
        use crate::gfx::{Art, Frame};
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(mut s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let art = Art::load(&g).unwrap();
        // the right page's paper rect (record +0x10 / +0x14: (409, 48), 338 x 526), sampled inside its edges; the
        // book picture is drawn first at (0, 0) at 800 x 600, so an untouched pixel equals the book's own
        let oa = crate::org_art::get().unwrap();
        let drawn_over = |page: super::Page| {
            let mut o = super::Organiser::new();
            o.page = page;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            let mut ink = 0;
            for y in 56..566usize {
                for x in 417..739usize {
                    let book = oa.rgb[usize::from(oa.book[y * oa.bw as usize + x])];
                    ink += usize::from(f.px[y * f.w as usize + x] != book);
                }
            }
            ink
        };
        let (res, gangs) = (drawn_over(super::Page::Resources), drawn_over(super::Page::Gangs));
        println!("right page pixels over the book: resources {res}, gangs {gangs}");
        assert!(res < 1_500, "the Resources right page is left to the book picture ({res})");
        assert!(gangs > 20_000, "the Gangs page lays the paper sprite down ({gangs})");
    }
}

/// The organiser action `a` on person `id` as a multiplayer command (recorded only while a multiplayer view
/// captures input).
fn net_action(w: &World, id: ObjId, a: Act) {
    use crate::multiplayer::commands::{emit, HireTo};
    if !crate::multiplayer::commands::capturing() {
        return;
    }
    let who = id.0;
    emit(match a {
        Act::Pay(d) => {
            let cur = sim::hoods::wage_state(w, id).map_or(0, |ws| ws.paid);
            Org::Wage { who, wage: actions::pay_step(cur, d).max(0) as u16 }
        }
        Act::Sack => Org::Sack { who },
        Act::Kill => Org::Kill { who },
        Act::ToPool => Org::ToPool { who },
        Act::Give(lt) => Org::Assign { who, lt: lt.0 },
        Act::Promote => Org::Promote { who },
        Act::Demote => Org::Demote { lt: who },
        Act::Hire(to) => Org::Hire {
            who,
            to: match to {
                Hire::Pool => HireTo::Pool,
                Hire::Team(lt) => HireTo::Team(lt.0),
                Hire::Lieutenant => HireTo::Lieutenant,
            },
        },
        Act::HireAll => Org::HireAll,
        Act::EvadeTax => Org::EvadeTax { acc: who, on: !actions::evade_tax(w, id).unwrap_or(false) },
    });
}

/// Records a multiplayer command for the organiser change about to be made on the view.
pub(crate) fn net(cmd: crate::multiplayer::commands::Org) {
    crate::multiplayer::commands::emit(cmd);
}
