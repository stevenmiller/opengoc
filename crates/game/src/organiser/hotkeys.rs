// SPDX-License-Identifier: GPL-3.0-or-later
//! The organiser's hot keys (run 73 n): `Org_hit_keys` 0x593080, the first test of the per-page hit test
//! `Organiser_hit_regions` 0x58F100 on left pages 2 / 3 / 4 / 7 / 8 / 10 / 0xB..0xE (every page of the organiser).
//!
//! It reads the DirectInput key table 0x8FCC10 (by scan code, so by key position: the port's virtual keys are the
//! US-layout codes of those positions, platform `key_by_position`) and returns a zone that `Organiser_update`
//! 0x5E4500 then acts on as a press (the zone's own click handler; `+0x45F0` stands in for the held mouse button,
//! `+0x2564` = 0 so the zone counts as newly pressed). The keys, later tests winning:
//! - **nothing at all while an edit box has the focus** (`DAT_007B3B80`: the clipboard's search box, the Set up
//!   business panel's box, the team name box, the Save panel's name, the map legend's box): typing a name or a
//!   search never fires a hot key;
//! - `/` (scan 0x35): Help 0x1B6 (ported earlier, main.rs);
//! - **F1..F8** (scans 0x3B..0x42): the nav tabs 700..707 (Lieutenants, Accountant, Lawyer, Diplomacy, Newspaper,
//!   Graphs, City Maps, Game Options), each only while its tab's state `+0x38E8 + i` is 0 (not the current page's
//!   tab, which is drawn pressed);
//! - **Ctrl+L / Ctrl+S / Ctrl+Q** (scans 0x26 / 0x1F / 0x10 with 0x1D or 0x9D): zones 0x1A2 / 0x1A3 / 0x1A4, on every
//!   page. 0x5E4500: 0x1A2 / 0x1A3 close an order placement (0x5B1B60(0)), go to the Game Options page
//!   (`Organiser_set_pages(0xD, 0xD)` unless it is shown) and press Load 0x65 / Save 0x64 unless that button is
//!   already down (`+0x41AD` / `+0x41AC`; `+0x45F1` makes 0x5EC440 release it again); 0x1A4 sets `+0x4298` = 4 and
//!   the quit flag `+0x45F8`, as Yes on the quit confirmation (0x704530): the saving box, the autosave and
//!   the main menu, no question;
//! - left page 3 (the Lieutenants page with any right page: here Lieutenants and Recruit) and 10 (Resources):
//!   **1..8** (scans 2..9) the lieutenant tabs 0x2C5..0x2CC for slot i when i is not the shown one (`+0x13C`, on
//!   Resources the holder slot `+0x3B44`) and the gang has more than i lieutenants (`+0x138`); **C** (0x2E) the
//!   clipboard button 0xE6 (state `+0x2D74` != 2), **H** (0x23) Pool 0x2E3, **V** (0x2F) Vehicles 0x2E4, **W**
//!   (0x11) Weapons 0x2E5 (mode group states `+0x3ADC..+0x3ADE` != 2);
//! - left pages 7 / 8 (Accountant, Lawyer): only C and V.
//!
//! Ctrl does not matter for the other keys (Ctrl+C is C). The zone is returned while the key is held, but the
//! latch `DAT_0079D90C` stops it after the first frames; the port acts once per key press (auto-repeat key-downs,
//! platform `KEY_REPEAT`, do nothing). `Organiser_update` acts only while the organiser is the hovered window (`+0xC`,
//! `UI_frame`'s front-to-back hit test): not while a modal box is open, nor with the mouse over a window in front
//! of the organiser (the map windows of the map pages, a building window, the lieutenant list, the legend)
//! ([`Organiser::keys_covered`]).
//!
//! The port acts through the same button as a click on the zone ([`Organiser::fire`]): the lieutenant tabs, the
//! clipboard button and the mode group items are taken from the buttons the last draw registered, so a key does
//! nothing where the port draws no such button (e.g. the clipboard button is not one on the Resources page).
//!
//! **Fan edition (run 79 k, owner play-test; docs/fan_qol.md):** five order verb keys on the Lieutenants page (and
//! the Recruit page, whose Orders button goes back to it): **R** Recruit, **E** Extort, **I** Intimidate, **A**
//! Assault and **P** Collect protection (C is the original's clipboard key). 0x593080 reads none of these letters
//! (the port's street-view keys for them, E skip to the week end, R / P overlays and pause, are not organiser
//! keys). Each key does what the clicks do: Orders (zone 0x77) unless the Orders column is on, the verb's
//! category (zones 0x2D9..0x2DC) unless it is open, then the verb (zones 0x2E7..), only while the verb's state
//! (0x5AB220 `+0x3118 + 8 * cat`) is not 2: a greyed verb takes no key, as it takes no click (the Orders column and
//! the category still open, as the clicks before it would). Only where the Orders button is drawn (a lieutenant on
//! the card). Legacy: none of these keys.

use super::accountant::AccBtn;
use super::clipboard::ClipBtn;
use super::lawyer::LawBtn;
use super::pages::{OptPanel, PgBtn};
use super::{Btn, Click, Organiser, Page, NAV};
use crate::gfx::Art;
use crate::session::Session;

/// An organiser hot key of 0x593080.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotKey {
    /// F1..F8: nav tab 0..7 (zones 700..707).
    Nav(u8),
    /// 1..8: lieutenant tab 0..7 (zones 0x2C5..0x2CC).
    Tab(u8),
    /// C: the clipboard button (zone 0xE6).
    Clip,
    /// H: Pool (zone 0x2E3).
    Pool,
    /// V: Vehicles (zone 0x2E4).
    Vehicles,
    /// W: Weapons (zone 0x2E5).
    Weapons,
    /// Ctrl+L: the Load panel (zone 0x1A2).
    Load,
    /// Ctrl+S: the Save panel (zone 0x1A3).
    Save,
    /// Ctrl+Q: quit at once (zone 0x1A4).
    Quit,
    /// Fan edition: order verb `i` of category `c` (R / E / I / A / P; zones 0x2D9 + c, then 0x2E7 + i).
    Verb(u8, u8),
}

/// Fan edition: the order verb keys (virtual key, category, verb index in [`super::reports::VERB_KINDS`]).
pub const FAN_VERB_KEYS: [(u32, u8, u8); 5] = [
    // R: Recruit (category 1 Business support, kind 0xF)
    (0x52, 1, 3),
    // E: Extort (category 2, kind 0x12)
    (0x45, 2, 2),
    // I: Intimidate (category 2, kind 0x13)
    (0x49, 2, 1),
    // A: Assault (category 3 Violent crimes, kind 0x18)
    (0x41, 3, 1),
    // P: Collect protection (category 0 Business, kind 7); C is the original's clipboard key
    (0x50, 0, 3),
];

impl HotKey {
    /// The hot key of virtual key `vk` (the US-layout code of the key's position), Ctrl held or not.
    #[cfg(test)]
    pub fn of(vk: u32, ctrl: bool) -> Option<HotKey> {
        Self::of_ed(vk, ctrl, false)
    }

    /// [`Self::of`] with the Fan edition's order verb keys when `fan` ([`FAN_VERB_KEYS`]).
    pub fn of_ed(vk: u32, ctrl: bool, fan: bool) -> Option<HotKey> {
        if fan {
            if let Some(&(_, c, i)) = FAN_VERB_KEYS.iter().find(|k| k.0 == vk) {
                return Some(HotKey::Verb(c, i));
            }
        }
        Some(match vk {
            0x70..=0x77 => HotKey::Nav((vk - 0x70) as u8),
            0x31..=0x38 => HotKey::Tab((vk - 0x31) as u8),
            0x4C if ctrl => HotKey::Load,
            0x53 if ctrl => HotKey::Save,
            0x51 if ctrl => HotKey::Quit,
            0x43 => HotKey::Clip,
            0x48 => HotKey::Pool,
            0x56 => HotKey::Vehicles,
            0x57 => HotKey::Weapons,
            _ => return None,
        })
    }

    /// The zone 0x593080 returns for it.
    #[cfg(test)]
    pub fn zone(self) -> i32 {
        match self {
            HotKey::Nav(i) => 700 + i32::from(i),
            HotKey::Tab(i) => 0x2C5 + i32::from(i),
            HotKey::Clip => 0xE6,
            HotKey::Pool => 0x2E3,
            HotKey::Vehicles => 0x2E4,
            HotKey::Weapons => 0x2E5,
            HotKey::Load => 0x1A2,
            HotKey::Save => 0x1A3,
            HotKey::Quit => 0x1A4,
            HotKey::Verb(_, i) => 0x2E7 + i32::from(i),
        }
    }
}

impl Organiser {
    /// An edit box has the focus (`DAT_007B3B80`: one focus for all of them): the clipboard's search box, the Set up
    /// business panel's box, the team name box, the Save panel's name box, the map legend's box.
    pub fn edit_focus(&self) -> bool {
        self.edit_focus_but_biz() || self.biz_focus()
    }

    pub(crate) fn incident_blocked(&self) -> bool {
        self.busy() || self.modal_box().is_some() || self.box_up()
    }

    /// [`Self::edit_focus`] without the Set up business panel's own box.
    pub(super) fn edit_focus_but_biz(&self) -> bool {
        self.wins_focus() || (self.clip.open && self.clip.focus)
    }

    /// The organiser is not the hovered window (`+0xC` = 0) with the mouse at frame (mx, my): a modal box is open
    /// (only it is hit-tested), the Audit card's Yes / No box is up, or a window in front of the organiser (a map
    /// window's client, the windows over the organiser, a message box) is under the mouse.
    pub fn keys_covered(&self, art: &Art, mx: i32, my: i32) -> bool {
        use super::accountant::AccBtn as A;
        self.modal_box().is_some()
            || self.box_up()
            || self.wins_at(art, mx, my)
            || matches!(
                self.hit(mx, my),
                Some(Btn::BoxBtn(..) | Btn::BoxClose(_) | Btn::BoxFrame(_) | Btn::LtMap(super::ltmap::MapBtn::Client) | Btn::Pg(PgBtn::MapClick) | Btn::Acc(A::MapClick))
            )
    }

    /// The left page `+0x114` as far as 0x593080 tells them apart: 3 (Lieutenants, Recruit), 10 (Resources),
    /// 7 (Accountant), 8 (Lawyer), else 0 (the pages with only the nav and Ctrl keys).
    fn key_page(&self) -> u8 {
        match self.page {
            Page::Lieutenants | Page::Recruit => 3,
            Page::Resources => 10,
            Page::Accountant => 7,
            Page::Lawyer => 8,
            _ => 0,
        }
    }

    /// A button the last draw registered.
    fn drawn(&self, f: impl Fn(Btn) -> bool) -> Option<Btn> {
        self.buttons.iter().map(|b| b.4).find(|&b| f(b))
    }

    /// The button hot key `k` presses on this page, None where 0x593080 returns no zone for it (or the port draws no
    /// such button). The Ctrl keys are not buttons ([`Self::hot_key`]).
    pub(super) fn hot_key_btn(&self, k: HotKey) -> Option<Btn> {
        let page = self.key_page();
        let lt_page = matches!(page, 3 | 10);
        match k {
            // `+0x38E8 + i` = 0: not the current page's tab
            HotKey::Nav(i) => (NAV[usize::from(i)] != Some(self.page)).then_some(Btn::Nav(i)),
            HotKey::Tab(i) if lt_page => self.key_tabs.iter().find(|t| t.0 == i).map(|t| t.1),
            HotKey::Clip if page != 0 => self.drawn(|b| b == Btn::Clip(ClipBtn::Open)),
            HotKey::Pool if lt_page => self.drawn(|b| b == Btn::Mode(0)),
            HotKey::Vehicles if page != 0 => self.drawn(|b| matches!(b, Btn::Mode(1) | Btn::Acc(AccBtn::Vehicles) | Btn::Law(LawBtn::Vehicles))),
            HotKey::Weapons if lt_page => self.drawn(|b| b == Btn::Mode(2)),
            _ => None,
        }
    }

    /// A hot key press (not an auto-repeat) while the organiser is up: None when `vk` is no organiser hot key or an
    /// edit box has the focus (the key goes on to the box); else what the press decided (`Click::None` when it does
    /// nothing here). `covered`: [`Self::keys_covered`] at the mouse.
    pub fn hot_key(&mut self, s: &mut Session, vk: u32, ctrl: bool, covered: bool) -> Option<Click> {
        let k = self.hot_key_of(vk, ctrl)?;
        if self.edit_focus() {
            return None;
        }
        if covered {
            return Some(Click::None);
        }
        // rival_view.rs: no saving, loading, leaving or new orders
        if self.watch && matches!(k, HotKey::Quit | HotKey::Load | HotKey::Save | HotKey::Verb(..)) {
            return Some(Click::None);
        }
        let panel = match k {
            // 0x1A4: `+0x4298` = 4 and the quit flag; the update saves (the saving box, the autosave) and leaves
            HotKey::Quit => {
                self.flow.leave = 4;
                self.flow.quit = true;
                return Some(Click::None);
            }
            HotKey::Load => OptPanel::Load,
            HotKey::Save => OptPanel::Save,
            HotKey::Verb(c, i) => return Some(self.verb_key(s, c, i)),
            _ => {
                let Some(b) = self.hot_key_btn(k) else { return Some(Click::None) };
                self.armed = None;
                let pending = self.pending.take();
                return Some(self.fire(s, b, pending, 0, 0));
            }
        };
        // 0x1A2 / 0x1A3: 0x5B1B60(0), set_pages(0xD, 0xD) unless shown, the button pressed unless it is down
        self.placement_close(s);
        let mut out = Click::None;
        if self.page != Page::Options {
            out = self.fire(s, Btn::Nav(7), None, 0, 0);
        }
        if self.opts.panel != panel {
            out = self.fire(s, Btn::Pg(PgBtn::OptPanel(panel)), None, 0, 0);
        }
        Some(out)
    }

    /// The organiser's hot key of virtual key `vk` in this edition ([`HotKey::of_ed`]).
    pub fn hot_key_of(&self, vk: u32, ctrl: bool) -> Option<HotKey> {
        HotKey::of_ed(vk, ctrl, self.fan)
    }

    /// Fan edition: an order verb key = the clicks Orders, category `c`, verb `i` (module doc); nothing without the
    /// Orders button, the verb refused while greyed (state 2).
    fn verb_key(&mut self, s: &mut Session, c: u8, i: u8) -> Click {
        use super::reports::{RepBtn, VERB_KINDS};
        if !matches!(self.page, Page::Lieutenants | Page::Recruit) || self.drawn(|b| b == Btn::Rep(RepBtn::Orders)).is_none() {
            return Click::None;
        }
        if VERB_KINDS.get(usize::from(c)).and_then(|v| v.get(usize::from(i))).is_none() {
            return Click::None;
        }
        self.armed = None;
        self.pending = None;
        let mut out = Click::None;
        if self.rep.panel != super::reports::Panel::Orders {
            out = self.fire(s, Btn::Rep(RepBtn::Orders), None, 0, 0);
        }
        if self.rep.cat != Some(c) {
            out = self.fire(s, Btn::Rep(RepBtn::Cat(c)), None, 0, 0);
        }
        // the verbs' states as rep_draw_right draws them (a disabled verb is not hit)
        if self.targets_for(s).verb_states()[usize::from(c)].get(usize::from(i)).copied().unwrap_or(2) == 2 {
            return out;
        }
        self.fire(s, Btn::Rep(RepBtn::Verb(i)), None, 0, 0)
    }

    /// `Org_set_order_pick` 0x5B1B60(0) while an order is placed (`+0x2DCC`): the placement off, the job card and the
    /// clipboard closed (as the card's Cancel; the lawyer's / accountant's cards too).
    pub(super) fn placement_close(&mut self, s: &mut Session) {
        if self.ord.open || self.ord.sel.is_some() || self.ord.order.is_some() {
            self.ord_click(s, super::orders::OrdBtn::Open(false));
        }
        self.law_card_close();
        if self.acc.card.take().is_some() {
            self.clip.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Frame;

    #[test]
    fn keys_and_zones() {
        assert_eq!(HotKey::of(0x70, false).map(HotKey::zone), Some(700));
        assert_eq!(HotKey::of(0x77, true).map(HotKey::zone), Some(707), "Ctrl does not matter for F8");
        assert_eq!(HotKey::of(0x31, false).map(HotKey::zone), Some(0x2C5));
        assert_eq!(HotKey::of(0x38, false).map(HotKey::zone), Some(0x2CC));
        assert_eq!(HotKey::of(0x39, false), None, "9 is no tab key");
        assert_eq!([0x43, 0x48, 0x56, 0x57].map(|k| HotKey::of(k, false).map(HotKey::zone)), [Some(0xE6), Some(0x2E3), Some(0x2E4), Some(0x2E5)]);
        assert_eq!([0x4C, 0x53, 0x51].map(|k| HotKey::of(k, true).map(HotKey::zone)), [Some(0x1A2), Some(0x1A3), Some(0x1A4)]);
        assert_eq!([0x4C, 0x53, 0x51].map(|k| HotKey::of(k, false)), [None, None, None], "L / S / Q need Ctrl");
        assert_eq!(HotKey::of(0x78, false), None, "F9");
        assert_eq!(HotKey::of(0x44, false), None, "D (the port's people dots) is not the organiser's");
    }

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        crate::org_art::get()?;
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn lts(s: &Session) -> Vec<sim::world::ObjId> {
        let go = s.world.obj(super::super::player_gang(s));
        go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().take(8).collect()
    }

    /// Week 25.011: F1..F8 go to the nav pages (the current page's key does nothing); 1..8 pick a lieutenant tab on
    /// the Lieutenants and Resources pages (not the shown one, not past the last lieutenant), not on other pages.
    #[test]
    fn nav_and_tab_keys_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        // F2 .. F8, then F1 back
        for (i, p) in [(1u8, Page::Accountant), (2, Page::Lawyer), (3, Page::Gangs), (4, Page::News), (5, Page::Graphs), (6, Page::Maps), (7, Page::Options), (0, Page::Lieutenants)] {
            assert!(o.hot_key(&mut s, 0x70 + u32::from(i), false, false).is_some());
            assert_eq!(o.page, p, "F{}", i + 1);
            o.draw(&mut f, &art, &s);
        }
        // the current page's tab is pressed (`+0x38E8` = 1): no zone
        assert_eq!(o.hot_key_btn(HotKey::Nav(0)), None);
        let l = lts(&s);
        assert!(l.len() >= 2, "Week 25 has lieutenants");
        let shown = o.card_lt(&s);
        assert_eq!(shown, Some(l[0]));
        assert_eq!(o.hot_key_btn(HotKey::Tab(0)), None, "the shown lieutenant's tab");
        assert_eq!(o.hot_key_btn(HotKey::Tab(l.len() as u8)), None, "past the last lieutenant");
        o.hot_key(&mut s, 0x32, false, false);
        assert_eq!(o.lt, Some(l[1]), "2: the second lieutenant");
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x31, false, false);
        assert_eq!(o.lt, Some(l[0]), "1: the first again");
        // covered (a modal box, a window in front under the mouse): nothing
        o.draw(&mut f, &art, &s);
        assert!(matches!(o.hot_key(&mut s, 0x32, false, true), Some(Click::None)));
        assert_eq!(o.lt, Some(l[0]));
        // the Gangs page has gang tabs at the same zones, but 0x593080 has no 1..8 there
        o.hot_key(&mut s, 0x73, false, false);
        o.draw(&mut f, &art, &s);
        assert_eq!(o.page, Page::Gangs);
        assert_eq!(o.hot_key_btn(HotKey::Tab(1)), None);
        // Resources (Vehicles from the Lieutenants page): the tabs pick the holder
        o.hot_key(&mut s, 0x70, false, false);
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x56, false, false);
        assert_eq!((o.page, o.res_mode), (Page::Resources, 1), "V: Vehicles");
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x32, false, false);
        assert_eq!(o.holder, Some(l[1]), "2 on Resources: the second lieutenant's resources");
    }

    /// Week 25.011: C opens the clipboard, H the pool, V / W the Resources page and back (as their buttons); the
    /// Accountant / Lawyer pages take C and V only; an edit box with the focus takes every key (typing a search
    /// or a team name).
    #[test]
    fn letter_keys_and_focus_week25() {
        let Some((art, mut s)) = setup() else { return };
        if super::super::clipboard::recs().is_none() {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        // H: Pool (disabled, so no key, while the gang pool is empty)
        if o.hot_key_btn(HotKey::Pool).is_some() {
            o.hot_key(&mut s, 0x48, false, false);
            assert!(o.pool_on, "H: the pool");
            o.draw(&mut f, &art, &s);
            o.hot_key(&mut s, 0x48, false, false);
            assert!(!o.pool_on, "H again: back (the item is pressed)");
            o.draw(&mut f, &art, &s);
        }
        o.hot_key(&mut s, 0x57, false, false);
        assert_eq!((o.page, o.res_mode), (Page::Resources, 2), "W: Weapons");
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x57, false, false);
        assert_eq!(o.page, Page::Lieutenants, "W again: back");
        o.draw(&mut f, &art, &s);
        // C: the clipboard opens with its box focused; now every key is the box's
        o.hot_key(&mut s, 0x43, false, false);
        assert!(o.clip.open && o.clip.focus, "C: the clipboard");
        assert!(o.edit_focus());
        o.draw(&mut f, &art, &s);
        for vk in [0x43, 0x48, 0x56, 0x57, 0x31, 0x32, 0x71] {
            assert!(o.hot_key(&mut s, vk, false, false).is_none(), "{vk:#x} goes to the focused box");
        }
        assert!(o.hot_key(&mut s, 0x51, true, false).is_none(), "Ctrl+Q too");
        assert!(o.clip.open && o.page == Page::Lieutenants && o.flow.leave == 0);
        // Enter drops the focus: the keys are hot keys again (C on the open clipboard: its button does nothing)
        assert!(o.clip_drop_focus());
        o.hot_key(&mut s, 0x43, false, false);
        assert!(o.clip.open);
        o.hot_key(&mut s, 0x71, false, false);
        assert_eq!(o.page, Page::Accountant, "F2 with the box unfocused");
        assert!(o.clip.open && !o.clip.focus, "F2 leaves the unfocused clipboard open");
        o.draw(&mut f, &art, &s);
        assert_eq!(o.hot_key_btn(HotKey::Pool), None, "no H on the Accountant page");
        assert_eq!(o.hot_key_btn(HotKey::Weapons), None, "no W on the Accountant page");
        assert_eq!(o.hot_key_btn(HotKey::Tab(1)), None, "no 1..8 on the Accountant page");
        assert!(o.hot_key_btn(HotKey::Clip).is_some(), "C on the Accountant page");
        // the team name box with the focus (Lieutenants page): typing a digit is no tab key
        o.hot_key(&mut s, 0x70, false, false);
        o.draw(&mut f, &art, &s);
        if let Some(e) = o.team.as_mut() {
            e.focus = true;
            assert!(o.hot_key(&mut s, 0x32, false, false).is_none());
            assert_eq!(o.lt, None, "no tab chosen");
        }
    }

    /// Ctrl+L / Ctrl+S: the Game Options page with the Load / Save panel (pressed again: stays open); Ctrl+Q: the
    /// leave states with the quit flag at once (autosave, then the main menu), no box.
    #[test]
    fn ctrl_keys_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x4C, true, false);
        assert_eq!((o.page, o.opts.panel), (Page::Options, OptPanel::Load), "Ctrl+L");
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x4C, true, false);
        assert_eq!(o.opts.panel, OptPanel::Load, "Load is down: not pressed again (no toggle)");
        o.hot_key(&mut s, 0x53, true, false);
        assert_eq!(o.opts.panel, OptPanel::Save, "Ctrl+S");
        o.hot_key(&mut s, 0x70, false, false);
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x53, true, false);
        assert_eq!((o.page, o.opts.panel), (Page::Options, OptPanel::Save), "Ctrl+S from another page");
        // without Ctrl, L / S / Q are no organiser keys
        assert!(o.hot_key(&mut s, 0x51, false, false).is_none());
        assert_eq!(o.flow.leave, 0);
        assert!(!o.box_open());
        o.hot_key(&mut s, 0x51, true, false);
        assert_eq!((o.flow.leave, o.flow.quit), (4, true), "Ctrl+Q: quit at once");
        assert!(!o.box_open(), "no question");
        // the next update: the saving box and the autosave states, then the leave with the quit flag
        let (mut saved, mut quit) = (false, false);
        for _ in 0..8 {
            match o.update(&mut s) {
                Click::Autosave => {
                    saved = true;
                    o.autosave_done(true);
                }
                Click::Quit => quit = true,
                _ => {}
            }
        }
        assert!(saved, "the autosave is asked");
        assert!(quit, "then the main menu");
    }
}
/// Run 79 k (owner play-test of the Fan edition): the Pool across a lieutenant tab, the Fan order verb keys.
#[cfg(test)]
mod r79k {
    use super::super::reports::{Panel, RepBtn};
    use super::*;
    use crate::gfx::Frame;

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        crate::org_art::get()?;
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn lts(s: &Session) -> Vec<sim::world::ObjId> {
        let go = s.world.obj(super::super::player_gang(s));
        go.child_list("t1f_a").iter().chain(go.child_list("t1f_b")).copied().take(8).collect()
    }

    /// Item 2: `Org_lt_select_tab` 0x5EE200 keeps right page 5. EmuOrg on Week 25.011 (Lieutenants, Pool at
    /// (347, 438), tabs 2 and 3 at (35, 148) / (35, 215)): right page 5 and Pool `+0x3ADC` = 1 after each tab. Both
    /// editions (a port bug: the port closed the Pool).
    #[test]
    fn pool_stays_open_across_a_lieutenant_tab_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        let l = lts(&s);
        assert!(l.len() >= 3);
        assert!(o.hot_key_btn(HotKey::Pool).is_some(), "Week 25 has pool hoods");
        o.hot_key(&mut s, 0x48, false, false);
        assert!(o.pool_on);
        o.draw(&mut f, &art, &s);
        // a click on the second lieutenant's tab
        let (x, y) = o.buttons.iter().find(|b| b.4 == Btn::Person(l[1]) && b.0 < 50).map(|b| (b.0 + 5, b.1 + 5)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.lt, Some(l[1]));
        assert!(o.pool_on, "the Pool stays open (right page 5)");
        o.draw(&mut f, &art, &s);
        assert_eq!(o.mode_states(&s)[0], 1, "Pool still pressed");
        // the 3 key (the same tab zone)
        o.hot_key(&mut s, 0x33, false, false);
        assert_eq!(o.lt, Some(l[2]));
        assert!(o.pool_on);
        o.draw(&mut f, &art, &s);
        assert!(o.buttons.iter().any(|b| b.4 == Btn::Mode(0)));
    }

    /// Item 4, Legacy: R / E / I / A / P are no organiser keys (0x593080 has none of them).
    #[test]
    fn verb_keys_not_in_legacy() {
        for (vk, ..) in FAN_VERB_KEYS {
            assert_eq!(HotKey::of(vk, false), None);
            assert_eq!(HotKey::of_ed(vk, false, false), None);
        }
        assert_eq!(HotKey::of_ed(0x52, false, true), Some(HotKey::Verb(1, 3)));
        assert_eq!(HotKey::of_ed(0x43, false, true), Some(HotKey::Clip), "C stays the clipboard");
        // the verb kinds of the keys: Recruit, Extort, Intimidate, Assault, Collect protection
        let kinds: Vec<u8> = FAN_VERB_KEYS.iter().map(|&(_, c, i)| super::super::reports::VERB_KINDS[usize::from(c)][usize::from(i)]).collect();
        assert_eq!(kinds, [0xF, 0x12, 0x13, 0x18, 7]);
        let names: Vec<&str> = kinds.iter().map(|&k| super::super::reports::class_name(super::super::reports::card_class(k))).collect();
        assert_eq!(names, ["Recruit", "Extort", formats::tables::ui_text::exe(0x7A3F28), "Assault", formats::tables::ui_text::exe(0x7A3EA4)]);
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.fan = false;
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        assert!(o.hot_key(&mut s, 0x52, false, false).is_none());
        assert!(!o.ord.open && o.rep.panel == Panel::Reports);
    }

    /// Item 4, Fan: each key opens its verb's new-order card for the shown lieutenant as the clicks Orders /
    /// category / verb do; from the Pool too (Orders closes it, set_pages(0, 2)).
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_verb_keys_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.fan = true;
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        let l = lts(&s);
        o.hot_key(&mut s, 0x48, false, false);
        assert!(o.pool_on);
        o.draw(&mut f, &art, &s);
        for (vk, c, kind) in [(0x52, 1, 0xF), (0x45, 2, 0x12), (0x49, 2, 0x13), (0x41, 3, 0x18), (0x50, 0, 7)] {
            assert!(o.hot_key(&mut s, vk, false, false).is_some());
            assert!(o.rep.panel == Panel::Orders && o.rep.cat == Some(c), "key {vk:#x}: category {c}");
            assert!(o.ord.open && o.ord.view.is_none(), "key {vk:#x}: a new-order card");
            assert_eq!(o.ord.order, Some(kind), "key {vk:#x}");
            assert!(!o.pool_on);
            assert_eq!(o.card_lt(&s), Some(l[0]));
            o.draw(&mut f, &art, &s);
        }
        // the same as the clicks: the card the Assault key opens equals the clicked one
        let mut o2 = Organiser::new();
        o2.page = Page::Lieutenants;
        o2.draw(&mut f, &art, &s);
        for b in [RepBtn::Orders, RepBtn::Cat(3), RepBtn::Verb(1)] {
            let (x, y) = o2.buttons.iter().find(|x| x.4 == Btn::Rep(b)).map(|x| (x.0 + 3, x.1 + 3)).unwrap();
            o2.click(&mut s, x, y);
            o2.draw(&mut f, &art, &s);
        }
        let mut o3 = Organiser::new();
        o3.fan = true;
        o3.page = Page::Lieutenants;
        o3.draw(&mut f, &art, &s);
        o3.hot_key(&mut s, 0x41, false, false);
        o3.draw(&mut f, &art, &s);
        assert_eq!((o3.ord.order, o3.card_class, o3.ord.men), (o2.ord.order, o2.card_class, o2.ord.men));
        assert_eq!(o3.ord.sel.is_some(), o2.ord.sel.is_some());
        assert_eq!(o3.rep.cat, o2.rep.cat);
    }

    /// Item 4, Fan: a greyed verb (state 2) takes no key; other pages none; an edit box with the focus takes the
    /// letter.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_verb_keys_refused_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.fan = true;
        o.page = Page::Lieutenants;
        // list 2 empty: Intimidate greyed (0x5AB220 reads list 2 for the second verb; Extort, the third, is never 2)
        let mut t = super::super::targets::TargetLists::build(&s.world, s.player());
        t.lists[2].clear();
        t.grids[2] = super::super::targets::tile_grid(&s.world);
        t.verbs = t.compute_verb_states();
        assert_eq!(t.verb_states()[2][1..3], [2, 0]);
        o.targets = Some(std::rc::Rc::new(t));
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x49, false, false);
        // Orders shows the viewing card of his plans (0x5B3440) as its click does; no new Intimidate card
        assert!((!o.ord.open || o.ord.view.is_some()) && o.ord.order != Some(0x13), "I refused");
        assert!(o.rep.panel == Panel::Orders && o.rep.cat == Some(2), "the clicks before the verb still happen");
        o.draw(&mut f, &art, &s);
        assert!(!o.buttons.iter().any(|b| b.4 == Btn::Rep(RepBtn::Verb(1))), "the greyed verb takes no click either");
        // E still works
        o.hot_key(&mut s, 0x45, false, false);
        assert!(o.ord.open && o.ord.order == Some(0x12));
        // other pages: nothing
        let mut o = Organiser::new();
        o.fan = true;
        o.page = Page::Gangs;
        o.draw(&mut f, &art, &s);
        assert!(matches!(o.hot_key(&mut s, 0x52, false, false), Some(Click::None)));
        assert!(!o.ord.open);
        // the clipboard's box with the focus takes R
        let mut o = Organiser::new();
        o.fan = true;
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        if super::super::clipboard::recs().is_some() {
            o.hot_key(&mut s, 0x43, false, false);
            assert!(o.edit_focus());
            assert!(o.hot_key(&mut s, 0x52, false, false).is_none());
            assert!(!o.ord.open);
        }
    }
}
