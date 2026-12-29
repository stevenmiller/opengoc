// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accountant page's two cards (run 30 piece D; docs/systems/ui.md "Accountant page"):
//!
//! - **The Audit job card** (class 0x18, card mode `+0x3170` = 2). The Orders panel's Audit order (zone 0x2D9,
//!   0x5E84B0) sets `+0x14D8` = 0x18, turns the order placement on (0x5B1B60(1)) and opens the card (0x5B1D70):
//!   the job card overlay of the Lieutenants page with the same records (member `+0x13E4` `+0x00..`, left page
//!   7), Private / Repeat `+0x2DB6` / `+0x2DB7` = 2 (the Repeat record drawn off), Priority / Wait off,
//!   Confirm 2 until a target is chosen, the Manpower count 1 (0x5B6900 for mode 2), row 1 `"%s" %s` of the
//!   accountant (`+0x371C`, vt +0x74 / +0x12C), row 2 the class name (0x5AA9B0(0x18) "Audit"), row 3 "Select
//!   person" (0x5B6FB0, `+0x3161` = 1, `+0x3168` = 1) and the clipboard in mode 2 with the filter 4 (0x50B600 /
//!   0x508220: the lieutenants / businesses tabs, People / Buildings off). The map shows our buildings, but
//!   only their 0x1C controllers enter the target table (0x5AF4A3..0x5AF507, 0x5B2F59). A map or row pick (0x5B85F0:
//!   `+0x3168` set) goes to `+0x3164`, row 3 = "%s %s" (vt +0x70 / +0x74, 0x5B8920) and Confirm is enabled.
//!   Confirm (0x5B9C00 mode 2): the head of 0x5B8DC0 case 0x18 (type 36, target `+0x1C`, the option bits) goes
//!   to `Accountant_give_order` 0x4C0390 ([`sim::order_issue::issue_audit`]); an equal order already queued →
//!   the repeat-order box (`+0x3178`;
//!   the order is queued already; its Yes 0x5BC030 sets `+0x3174` and confirms again without a second call, its
//!   No keeps the card); else the placement closes (`+0x2DCC` part of 0x5B9C00: 0x50B660, the card off).
//!   Cancel (zone 0xBB) closes the placement and the clipboard (0x5B1B60(0)). The box is a modal Yes / No message
//!   box over the card (its buttons act on the release).
//! - **The Police on Payroll officer card** (`+0x38DF`, 0x51F1A0, drawn by 0x4747C0 from member `+0x13E8`): a
//!   clipboard row on the accountant page with the Police on Payroll tab open (`+0x114` = 7, `+0x14CC` = 2;
//!   0x5B85F0 calls 0x51F1A0 instead of the job card pick) shows the card: sprite `+0x22C`, the person's portrait
//!   at `+0x232` (0x53F130 / 0x53E610), plate `+0x236`, first name `+0x23C` and surname `+0x250` ("%s", vt +0x70 /
//!   +0x74, mode `+0x3744` = fear < hostility − 0x40 towards the player's gang, `Actor_fear` 0x5A42B0 /
//!   `Actor_hostility` 0x5A2AB0), his payment `+0x264` (0x75D950 on the lawyer `+0x3904`, `Money_format`) and the
//!   lawyer's total `+0x278` (0x75DA00), the fire button `+0x28C` (zone 0x6D, state `+0x1458`: 2 without a lawyer,
//!   1 while pressed). The fire acts on the release (0x5E8BA0 → 0x686B90): `Lawyer_cancel_bribe` 0x75D6E0 of the
//!   person ([`sim::resources::cancel_bribe_of`]), the card closes (0x5207B0(0)), the payroll list is made again
//!   (0x5083A0); empty → the clipboard closes with the filter reset (0x50ED00(0) / 0x50B660), no tab (`+0x14CC`
//!   = −1), Police on Payroll off (`+0x38E2` = 2). Closing the tab (0x5207F0 case 2) closes the card. The network
//!   game's message (0x5F9C70 kind 0x2E) is not ported.

use super::accountant::{accountant, page_recs, AccBtn};
use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::msgbox::MsgBox;
use crate::org_art;
use crate::org_rec::{self, BtnRec, Pair, TextRec};
use crate::session::Session;
use sim::order_issue as oi;
use sim::plans::flag;
use sim::world::{ObjId, World};

/// The box text of a repeated order (0x7A43C4).
pub fn again_text() -> &'static str {
    crate::org_art::exe_text_at(0x7A_43C4, 128).unwrap_or("")
}

/// The accountant's job card (class 0x18).
#[derive(Debug, Clone)]
pub(super) struct AuditCard {
    pub acc: ObjId,
    pub survey: Option<super::survey::Pick>,
    /// Placement only. Drawing a card snapshot should not copy the map grids.
    pub selection: Option<std::rc::Rc<super::cardsel::CardSel>>,
    /// `+0x3164`: the picked person.
    pub target: Option<ObjId>,
    /// Priority (`+0x2DB5`) / Wait (`+0x2DB8`) as order flag bits.
    pub flags: u16,
    /// The repeat box is up (`+0x3178`): the next Confirm is its Yes (0x5BC030).
    pub asked: bool,
    pub msg: String,
    /// Viewing mode (`+0x2E34` = 0) after a given order, with the index `+0x2E3C` (see [`Organiser::audit_view`]).
    pub view: Option<usize>,
}

/// The tile marked for the viewing card's target (BitGrid `+0x2DF8`, map message (9, 4) of 0x5B3440 case 0x24):
/// the target's position when the card is shown.
pub(super) fn view_mark(acc: &super::accountant::AccUi, w: &World) -> Option<(i32, i32)> {
    let c = acc.card.as_ref()?;
    c.view?;
    let t = c.target.filter(|&t| !w.is_removed(t))?;
    let e = w.obj(t).data.entity()?;
    Some((i32::from(e.pos.x), i32::from(e.pos.y)))
}

/// The officer card's name text mode `+0x3744` (and the Audit panel's `+0x37B4`, 0x51F620): fear < hostility −
/// 0x40 of `p` towards gang slot `g`. Fan, more than four gangs (run 82 am): gangs 4..7 read their own bytes (the
/// original's four-byte arrays give 0 past gang 3, so a game of up to four gangs reads exactly as before).
pub fn hostile_mode(w: &World, p: ObjId, g: usize) -> bool {
    let Some(a) = w.obj(p).data.actor() else { return false };
    let (h, f) = if g < w.gang_bytes().max(sim::gang_slots::ORIGINAL_GANGS) { (a.hostility[g], a.fear[g]) } else { (0, 0) };
    i32::from(f) < i32::from(h) - 0x40
}

fn text(f: &mut Frame, art: &Art, oa: &org_art::OrgArt, rec: Pair<TextRec>, mode: usize, ox: i32, oy: i32, t: &str) {
    let prev = art.ink.get();
    art.ink.set(Some(oa.ink(rec.r800.ink[mode.min(2)].0)));
    let (x, y) = rec.at(f, ox, oy);
    f.text(art, x, y, t);
    art.ink.set(prev);
}

/// The player's lawyer (gang `+0x48C`, organiser `+0x3904`).
pub(super) fn lawyer(s: &Session) -> Option<ObjId> {
    s.world.obj(super::player_gang(s)).child_list("t1b").first().copied()
}

impl Organiser {
    /// The Audit order (zone 0x2D9): the card opens with the clipboard's mode-2 pick (0x5B1D70 case 0x18).
    pub(super) fn audit_open(&mut self, s: &Session) {
        let Some(acc) = accountant(s) else { return };
        // 0x5B1D70 case 0x18: the card class `+0x2DD0` (run 35 N2, for 0x5B9C00's bomb test)
        self.card_class = 0x18;
        let selection = self.staff_selection(s, 0x18);
        self.acc.card = Some(AuditCard { acc, survey: None, selection, target: None, flags: 0, asked: false, msg: String::new(), view: None });
        // 0x5BAF80 prepares the lists but does not open a closed clipboard.
        let was_open = self.clip.open;
        self.audit_pick_open(s);
        self.clip.keep_closed(was_open);
    }

    /// The Audit order as the player gives it: the card, a row of its clipboard, Confirm (and Yes on the "already
    /// doing that" question). Returns the audited person.
    #[cfg(test)]
    pub(crate) fn stress_audit(&mut self, s: &mut Session, pick: usize) -> Option<ObjId> {
        self.page = super::Page::Accountant;
        self.rep.tab = None;
        self.audit_open(s);
        let people = self.clip.stress_people(2);
        let p = *people.get(pick % people.len().max(1))?;
        self.acc_row_pick(s, p);
        self.audit_btn(s, AccBtn::CardConfirm);
        if self.acc.card.as_ref().is_some_and(|c| c.asked) {
            self.audit_btn(s, AccBtn::BoxYes);
        }
        self.acc.card = None;
        self.clip.open = false;
        Some(p)
    }

    /// The card's person pick: the clipboard in mode 2, People / Buildings off (0x50B600 filter 4, 0x508220 /
    /// 0x50AA60 / 0x50F3C0(−1)).
    fn audit_pick_open(&mut self, s: &Session) {
        self.clip_hold();
        self.clip.open(s, None, 2);
        // Filter 4 replaces even the filter left by closing Police on Payroll.
        self.clip.payroll_stale = false;
        self.clip.kinds_off = true;
        if self.clip.open {
            self.acc.marks.clear();
        }
        // Nothing to pick: the original only closes the clipboard (0x50ED00(0)), no text (run 38 F).
    }

    /// A clipboard row's person on the accountant page: the officer card with Police on Payroll open (0x5B85F0 →
    /// 0x51F1A0), else the Audit card's target (0x5B85F0 with `+0x3168`). Returns whether the row was taken.
    pub(super) fn acc_row_pick(&mut self, s: &Session, p: ObjId) -> bool {
        // the lawyer page's Employed Police (tab 5) routes it to 0x51F1A0 as well (0x5B85F0)
        if self.page == super::Page::Lawyer && self.rep.tab == Some(5) {
            self.acc.officer = Some(p);
            return true;
        }
        if self.page != super::Page::Accountant {
            return false;
        }
        if self.rep.tab == Some(2) {
            self.acc.officer = Some(p);
            return true;
        }
        if let Some(c) = &mut self.acc.card {
            if c.survey.is_some() { return false; }
            let Some(sel) = c.selection.as_mut().map(std::rc::Rc::make_mut) else { return false };
            sel.set_person(s, Some(p));
            c.target = sel.person;
            c.asked = false;
            c.msg.clear();
            return true;
        }
        false
    }

    /// The card's buttons and the officer card's fire button.
    pub(super) fn audit_btn(&mut self, s: &mut Session, b: AccBtn) {
        // the box is modal over the card
        if self.acc.card.as_ref().is_some_and(|c| c.asked) && !matches!(b, AccBtn::BoxYes | AccBtn::BoxNo | AccBtn::Fire) {
            return;
        }
        match b {
            // Yes 0x5BC030: `+0x3174` = 1 and Confirm again (no second order); No: the box closes, the card stays
            AccBtn::BoxYes => self.audit_confirm(s),
            AccBtn::BoxNo => {
                if let Some(c) = &mut self.acc.card {
                    c.asked = false;
                    c.msg.clear();
                }
            }
            AccBtn::CardCancel => {
                self.acc.card = None;
                self.clip.open = false;
            }
            AccBtn::CardOption(bit) => {
                if let Some(c) = &mut self.acc.card {
                    c.flags ^= bit;
                }
            }
            AccBtn::CardPick => self.audit_pick_open(s),
            AccBtn::CardConfirm if self.acc.card.as_ref().is_some_and(|c| c.survey.is_some()) => self.survey_confirm(s),
            AccBtn::CardConfirm => self.audit_confirm(s),
            // 0x5B1600 zones 0xC1 / 0xC2: `+0x2E3C` ∓ 1, then 0x5B3440(−1, 0)
            AccBtn::CardView(d) => {
                if self.acc.card.as_ref().is_some_and(|c| c.view.is_some()) {
                    self.audit_view(s, (self.card_index as i32 + d).max(0) as usize);
                }
            }
            AccBtn::CardEdit => self.audit_edit(s),
            AccBtn::Fire => self.officer_fire(s),
            _ => {}
        }
    }

    fn audit_confirm(&mut self, s: &mut Session) {
        let Some(mut c) = self.acc.card.clone() else { return };
        let Some(t) = c.target else { return };
        let done = if c.asked {
            true
        } else {
            crate::organiser::net(crate::multiplayer::commands::Org::Audit { acc: c.acc.0, target: t.0, flags: c.flags });
            let r = s.with_serial(|w, n| oi::issue_audit(w, c.acc, t, c.flags, n));
            if !r.queued {
                // 0x5BBEE0(`DAT_007C5E2C` = 0, sex): the give result 0 has no speech sample, so the original says
                // nothing (the message is the front end's); `+0x3728` = 0
                c.msg = "The accountant cannot do that.".into();
                self.acc.badge = 0;
                false
            } else if r.duplicate {
                c.asked = true;
                false
            } else {
                true
            }
        };
        if done {
            // the give succeeded (`DAT_007C5E2C` != 0): `+0x3728` = 0x602FE0(game `+0x86E8`); the placement part
            // (`+0x2DCC`): the map's mark layers 1 and 4 off (message (0x1800000, 5) to the map view), the filter
            // reset (0x50B660), then 0x5B3440(−1, 0): viewing mode on the accountant's queue
            self.acc.badge = super::accountant::rank_of_time(12_000);
            self.acc.marks.clear();
            self.clip.open = false;
            self.msg = "Audit order given.".into();
            self.acc.card = Some(c);
            // 0x5B3440(−1, 0) with the shared index `+0x2E3C` as it stands
            self.audit_view(s, self.card_index);
        } else {
            self.acc.card = Some(c);
        }
    }

    /// 0x5B3440(−1, 0) on the accountant page (`+0x114` = 7 / card mode 2): with no more orders in his queue
    /// (`OrderQueue_count` 0x569220 of `+0x88`) than the index `+0x2E3C` the placement closes (0x5B1B60(0));
    /// else the card shows in viewing mode the queue's **first** order (`OrderQueue_first` 0x5691E0: the index
    /// only moves the Previous / Next states, the card stays on the first order, as the original): case 0x24
    /// target `+0x3164` = the order's `+0x1C` (its tile marked), class 0x18 (row 2 "Audit"), rows 0x5B6900 /
    /// 0x5B8920, Priority / Wait from its flags, Previous off at index 0 (`+0x2E39`), Next off at the last
    /// (`+0x2E38`). The index is the organiser's `+0x2E3C` ([`Organiser::card_index`]), shared with the
    /// Lieutenants page's card and never reset.
    /// Without a card shown (the Orders button 0x5E84B0 case 0x77, the page entry's tail in 0x414BA0) 0x5B1B60(1)
    /// shows it for the accountant (run 76 a).
    pub(super) fn audit_view(&mut self, s: &Session, i: usize) {
        self.card_index = i;
        if self.acc.card.is_none() {
            let Some(acc) = accountant(s) else { return };
            if oi::accountant_queue(&s.world, acc).len() <= i {
                return;
            }
            self.acc.card = Some(AuditCard { acc, survey: None, selection: None, target: None, flags: 0, asked: false, msg: String::new(), view: None });
        }
        let Some(c) = self.acc.card.as_mut() else { return };
        let q = oi::accountant_queue(&s.world, c.acc);
        if q.len() <= i {
            self.acc.card = None;
            return;
        }
        let head = s.world.obj(c.acc).data.hood_base().and_then(|h| h.routes.first()).map(|r| r.head.clone());
        c.survey = head.as_ref().filter(|h| h.f_10 == sim::block_survey::ORDER && sim::block_survey::enabled(&s.world))
            .map(|h| super::survey::Pick { tile: Some((h.pos_4a.x,h.pos_4a.y)), ..Default::default() });
        let f = head.as_ref().map_or(0, sim::tick::people::order_flags);
        c.selection = None;
        c.view = Some(i);
        c.target = q[0].1;
        c.flags = f & (flag::PRIORITY | flag::WAIT);
        c.asked = false;
        c.msg.clear();
    }

    /// Edit Order (0x5B5340 in mode 2): `+0x2E44` = −1 (no order replaced), 0x5BA550 → 0x5BA630 (single player):
    /// `Accountant_clear_orders` 0x4C0E00 and `+0x3728` = 0, then a new Audit card in placement mode (case 0x18).
    /// Also This Week's Edit Order on an accountant card (0x4AEC50, reports.rs), with no card open yet.
    pub(super) fn audit_edit(&mut self, s: &mut Session) {
        let Some(acc) = self.acc.card.as_ref().map(|c| c.acc).or_else(|| accountant(s)) else { return };
        crate::organiser::net(crate::multiplayer::commands::Org::ClearAudits { acc: acc.0 });
        sim::tick::accountant_orders::clear_orders(&mut s.world, acc);
        self.acc.badge = 0;
        if self.acc.card.as_ref().is_some_and(|c| c.survey.is_some()) {
            self.survey_open(s);
        } else {
            self.audit_open(s);
        }
    }

    /// 0x686B90 (single player): the officer's bribe cancelled, the card closed, the payroll list made again.
    fn officer_fire(&mut self, s: &mut Session) {
        let (Some(o), Some(l)) = (self.acc.officer, lawyer(s)) else { return };
        crate::organiser::net(crate::multiplayer::commands::Org::CancelBribe { lawyer: l.0, person: o.0 });
        sim::resources::cancel_bribe_of(&mut s.world, l, o);
        self.acc.officer = None;
        self.clip.open_payroll(s);
        if !self.clip.open {
            self.clip.payroll_stale = false;
            self.rep.tab = None;
        }
        // the lawyer page (0x5E9640 case 0x6D): Employed Police disabled when the payroll list 8 is empty
        if self.page == super::Page::Lawyer && !self.clip.open {
            self.law.states[5] = 2;
        }
    }

    /// The Audit job card over the left page (0x4735E0 with the class 0x18 card). `spread`: on a map spread (left
    /// page 2 / 4, run 77 g: the right page's map button keeps the card, 0x46FAD0 draws it in the other pages' layout
    /// [`super::jobcard::other_recs`] at (76, 76) over the map); there only what 0x590940 tests is a button (no
    /// background, so a press on the card's sprite reaches the map window behind; in viewing mode only Edit / Next /
    /// Previous) and the target row is no pick (the clipboard's handlers do not run on the spreads).
    pub(super) fn audit_card_draw(&mut self, f: &mut Frame, art: &Art, s: &Session, spread: bool) {
        let card_index = self.card_index;
        let recs = if spread { super::jobcard::other_recs() } else { super::jobcard::recs() };
        let (Some(oa), Some(r)) = (org_art::get(), recs) else { return };
        let Some(c) = self.acc.card.clone() else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let bg = org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        // run 77 h: the background, the target row and a viewed card's options are no zones of 0x590940 (Legacy)
        let port_zones = self.card_port_zones(spread);
        if port_zones {
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Acc(AccBtn::Card)));
        }
        let btn = |me: &mut Self, f: &mut Frame, b: Pair<BtnRec>, state: u8, what: AccBtn| {
            let bx = org_rec::draw_btn_b4(f, oa, b, state, ox, oy);
            if state != 2 && (port_zones || what != AccBtn::Card) {
                me.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(what)));
            }
        };
        if let Some(i) = c.view.map(|_| card_index) {
            // viewing mode (0x4735E0 with `+0x2E34` = 0): Edit, Priority / Repeat / Wait shown only, Next, Previous
            let n = oi::accountant_queue(w, c.acc).len();
            btn(self, f, r.edit, 0, AccBtn::CardEdit);
            btn(self, f, r.priority, u8::from(c.flags & flag::PRIORITY != 0), AccBtn::Card);
            btn(self, f, r.repeat, 2, AccBtn::Card);
            btn(self, f, r.wait, u8::from(c.flags & flag::WAIT != 0), AccBtn::Card);
            btn(self, f, r.next, if i + 1 >= n { 2 } else { 0 }, AccBtn::CardView(1));
            btn(self, f, r.prev, if i == 0 { 2 } else { 0 }, AccBtn::CardView(-1));
        } else {
            btn(self, f, r.cancel, 0, AccBtn::CardCancel);
            if c.survey.is_none() {
                btn(self, f, r.priority, u8::from(c.flags & flag::PRIORITY != 0), AccBtn::CardOption(flag::PRIORITY));
                btn(self, f, r.repeat, 2, AccBtn::Card);
                btn(self, f, r.wait, u8::from(c.flags & flag::WAIT != 0), AccBtn::CardOption(flag::WAIT));
            }
            let ready = c.target.is_some() || c.survey.as_ref().is_some_and(|p| p.tile.is_some());
            btn(self, f, r.confirm, if ready { 0 } else { 2 }, AccBtn::CardConfirm);
        }
        // `+0x2E30` = 1: one man, the click does nothing (0x590940 tests the Manpower record only in placement)
        let mb = org_rec::draw_spr(f, oa, r.manpower, 0, ox, oy);
        if c.view.is_none() || port_zones {
            self.buttons.push((mb.0, mb.1, mb.2, mb.3, Btn::Acc(AccBtn::Card)));
        }
        let mut rows = [
            crate::names::parts(w, c.acc).map(|(_, n, l)| format!("\"{n}\" {l}")).unwrap_or_default(),
            super::reports::class_name(oi::AUDIT_CLASS).to_string(),
            c.target.and_then(|t| crate::names::person(w, t)).unwrap_or_else(|| formats::tables::ui_text::exe(0x7A4078).into()),
            String::new(),
        ];
        let prev = art.ink.get();
        self.survey_rows(&c, &mut rows);
        if self.skill_tips && c.survey.is_none() { crate::order_skills::Topic::Order(36).label(f, r.rows[1], ox, oy); }
        for (i, (rec, t)) in r.rows.iter().zip(rows).enumerate() {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &t);
            if i == 2 && c.view.is_none() && port_zones && c.survey.is_none() {
                let (rw, rh) = if f.small { (rec.r640.w, rec.r640.h) } else { (rec.r800.w, rec.r800.h) };
                self.buttons.push((x, y, rw, rh, Btn::Acc(AccBtn::CardPick)));
            }
        }
        art.ink.set(prev);
        if let Some(cl) = r.clip {
            org_rec::draw_spr(f, oa, cl, 0, ox, oy);
        }
        if c.asked {
            self.again_box(f, art);
        }
        // No text answer on the card (owner play-test 2026-12-21, as the job card, run 50 f4): `c.msg` stays for the
        // tests; a refused audit has no speech sample in the original (result 0), so nothing is heard either.
    }

    /// The repeat box of 0x5B9C00: `Window_open(0, 0, 200, 100)` (a message box window, corner style 2
    /// as the quit box), `MessageBox_set` 0x4A5800 with the button set 4 (Yes / No), then `Window_center`
    /// 0x4A6010: frame at ((screen w − client w) >> 1, (screen h − client h) >> 1), drawn in screen pixels (640 or
    /// 800 wide). A window over the organiser: every organiser click goes to it while it is up ([`box_up`]).
    pub(super) fn again_box(&mut self, f: &mut Frame, art: &Art) {
        let small = f.small;
        let (sw, sh) = if small { (640, 480) } else { (800, 600) };
        let mut mb = MsgBox::new(art, 0, 0, 200, 2, again_text(), 4);
        let (fw, fh) = (mb.w + 2 * crate::winframe::LEFT, mb.h + crate::winframe::TOP + crate::winframe::LEFT);
        let (x, y) = mb.centred(art, (sw, sh));
        mb.x = x.max(0);
        mb.y = y.max(0);
        mb.pressed = match self.armed {
            Some(Btn::Acc(AccBtn::BoxYes)) => Some(0),
            Some(Btn::Acc(AccBtn::BoxNo)) => Some(1),
            _ => None,
        };
        f.small = false;
        mb.draw(f, art);
        f.small = small;
        // the zones in the organiser's virtual (800) coordinates
        let v = |x: i32, y: i32, w: i32, h: i32| {
            if small {
                use crate::org_rec::virt_640 as vt;
                (vt(x), vt(y), vt(x + w) - vt(x), vt(y + h) - vt(y))
            } else {
                (x, y, w, h)
            }
        };
        let r = v(mb.x, mb.y, fw, fh);
        self.buttons.push((r.0, r.1, r.2, r.3, Btn::Acc(AccBtn::Card)));
        let (cx, cy) = mb.client();
        for (i, &(fr, bx)) in mb.buttons.iter().enumerate() {
            let Some(sp) = art.buttons.get(fr) else { continue };
            let what = if i == 0 { AccBtn::BoxYes } else { AccBtn::BoxNo };
            let r = v(cx + bx + i32::from(sp.x), cy + mb.button_y + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h));
            self.buttons.push((r.0, r.1, r.2, r.3, Btn::Acc(what)));
        }
    }

    /// The Yes / No box is up: the organiser's clicks other than its buttons do nothing.
    pub(super) fn box_up(&self) -> bool {
        (self.page == super::Page::Accountant && self.acc.card.as_ref().is_some_and(|c| c.asked))
            || (self.page == super::Page::Lawyer && self.law.card.as_ref().is_some_and(|c| c.asked.is_some()))
    }

    /// The officer card (0x4747C0 with `+0x38DF`).
    pub(super) fn officer_draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let Some(p) = self.acc.officer.filter(|&p| !s.world.is_removed(p)) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        org_rec::draw_spr(f, oa, r.officer_spr, 0, ox, oy);
        let (px, py) = r.officer_portrait.at(f, ox, oy);
        self.faces.draw(f, &oa.rgb, w, p, px, py);
        org_rec::draw_spr(f, oa, r.officer_plate, 0, ox, oy);
        let mode = usize::from(hostile_mode(w, p, s.player()));
        let (first, last) = crate::names::first_last(w, p).unwrap_or_default();
        text(f, art, oa, r.officer_texts[0], mode, ox, oy, &first);
        text(f, art, oa, r.officer_texts[1], mode, ox, oy, &last);
        let law = lawyer(s);
        let (one, all) = law.map_or((0, 0), |l| (sim::resources::payroll_of(w, l, p), sim::resources::payroll_total(w, l)));
        text(f, art, oa, r.officer_texts[2], 0, ox, oy, &sim::building_window::text::money(one));
        text(f, art, oa, r.officer_texts[3], 0, ox, oy, &sim::building_window::text::money(all));
        let st = if law.is_none() {
            2
        } else if self.armed == Some(Btn::Acc(AccBtn::Fire)) {
            1
        } else {
            0
        };
        let bx = org_rec::draw_btn_b4(f, oa, r.officer_fire, st, ox, oy);
        if st != 2 {
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(AccBtn::Fire)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organiser::clipboard::ClipBtn;
    use crate::organiser::Page;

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

    fn draw(o: &mut Organiser, art: &Art, s: &Session, f: &mut Frame, name: &str) {
        o.draw(f, art, s);
        let _ = std::fs::write(std::env::temp_dir().join(format!("audit_{name}.png")), platform::png::encode(&f.px, 800, 600));
    }

    fn press(o: &mut Organiser, s: &mut Session, b: Btn) {
        let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?} not drawn"));
        o.click(s, x, y);
        o.release(s, x, y);
    }

    /// Week 25: Orders → Audit order opens the card with the mode-2 pick (a person prompt, Confirm off); a row
    /// picks the target; Priority toggles; Confirm queues type 36 for the accountant, the badge `+0x3728` = 12, the
    /// marks go and the card turns to viewing mode on his first queued order (0x5B3440); the same order again asks
    /// The repeat box (queued already; the box takes every organiser click), Yes shows the viewing card; Next /
    /// Previous step the index; Edit clears his orders (0x4C0E00) and opens a new card. Writes `audit_*.png`.
    #[test]
    fn audit_job_card() {
        let Some((art, mut s)) = setup() else { return };
        let Some(acc) = accountant(&s) else { return };
        if page_recs().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        // run 80 g: the card leaves a closed clipboard closed; the clipboard button opens its mode-2 list
        press(&mut o, &mut s, Btn::Clip(ClipBtn::Open));
        assert!(o.acc.card.as_ref().is_some_and(|c| c.acc == acc && c.target.is_none()));
        assert!(o.clip.open && o.clip.mode == 2 && o.clip.kinds_off);
        draw(&mut o, &art, &s, &mut f, "card");
        assert!(find(&o, Btn::Acc(AccBtn::CardConfirm)).is_none(), "Confirm off until a person is picked");
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        let t = o.acc.card.as_ref().and_then(|c| c.target).expect("target picked");
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardOption(flag::PRIORITY)));
        draw(&mut o, &art, &s, &mut f, "picked");
        let before = oi::accountant_queue(&s.world, acc).len();
        o.acc.marks.push((1, 1));
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        let q = oi::accountant_queue(&s.world, acc);
        assert_eq!(q.len(), before + 1);
        assert_eq!(*q.last().unwrap(), (oi::AUDIT_ORDER, Some(t)));
        assert!(!o.clip.open && o.acc.marks.is_empty() && o.acc.badge == 12);
        let c = o.acc.card.clone().expect("viewing card");
        assert_eq!((c.view, c.target), (Some(0), q[0].1));
        draw(&mut o, &art, &s, &mut f, "view");
        assert!(find(&o, Btn::Acc(AccBtn::CardView(-1))).is_none(), "Previous off on the first card");
        assert_eq!(find(&o, Btn::Acc(AccBtn::CardView(1))).is_some(), q.len() > 1);
        assert!(find(&o, Btn::Acc(AccBtn::CardConfirm)).is_none() && find(&o, Btn::Acc(AccBtn::CardEdit)).is_some());
        // the same again: the box, queued already; the second Confirm (its Yes) closes without another order
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        o.acc_row_pick(&s, t);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert!(o.acc.card.as_ref().is_some_and(|c| c.asked));
        assert_eq!(oi::accountant_queue(&s.world, acc).len(), before + 2);
        draw(&mut o, &art, &s, &mut f, "again");
        // the box is a window over the organiser: other buttons take no click
        let clip_open = o.clip.open;
        let others: Vec<(i32, i32, Btn)> = o
            .buttons
            .iter()
            .filter(|x| !matches!(x.4, Btn::Acc(AccBtn::Card | AccBtn::BoxYes | AccBtn::BoxNo)))
            .map(|&(x, y, w, h, b)| (x + w / 2, y + h / 2, b))
            .filter(|&(x, y, b)| o.hit(x, y) == Some(b))
            .collect();
        assert!(!others.is_empty());
        for (x, y, _) in others {
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
        }
        assert!(o.page == Page::Accountant && o.clip.open == clip_open);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.asked && c.view.is_none()));
        // No: the box closes, the card stays; Confirm again asks again (and queues a third)
        press(&mut o, &mut s, Btn::Acc(AccBtn::BoxNo));
        assert!(o.acc.card.as_ref().is_some_and(|c| !c.asked));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert_eq!(oi::accountant_queue(&s.world, acc).len(), before + 3);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::BoxYes));
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view == Some(0) && !c.asked));
        assert_eq!(oi::accountant_queue(&s.world, acc).len(), before + 3);
        // Next steps the index (the card stays on the first order), at the end it is off
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardView(1)));
        assert_eq!(o.acc.card.as_ref().and_then(|c| c.view), Some(1));
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Acc(AccBtn::CardView(-1))).is_some());
        // Edit: his orders cleared, a new placement card
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardEdit));
        assert!(oi::accountant_queue(&s.world, acc).is_empty() && o.acc.badge == 0);
        // run 80 g: the new card's picker leaves the closed clipboard closed (its lists wait for the button)
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_none() && c.target.is_none()) && (o.clip.open || o.clip.card_pending));
        // Cancel closes the card and the clipboard
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardCancel));
        assert!(o.acc.card.is_none() && !o.clip.open);
    }

    /// Week 25: Police on Payroll, a row → the officer card (his payment 0x75D950 and the lawyer's total
    /// 0x75DA00); the fire button (on the release) cancels his bribe, closes the card and refills the list without
    /// him. Writes `audit_officer.png`.
    #[test]
    fn officer_card_and_fire() {
        let Some((art, mut s)) = setup() else { return };
        let Some(law) = lawyer(&s) else { return };
        if page_recs().is_none() || accountant(&s).is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccTab(2)));
        assert!(o.clip.open);
        o.draw(&mut f, &art, &s);
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        let p = o.acc.officer.expect("officer card");
        let pay = sim::resources::payroll_of(&s.world, law, p);
        let total = sim::resources::payroll_total(&s.world, law);
        assert!(pay > 0 && total >= pay, "{pay} {total}");
        assert_eq!(total, sim::resources::bribes(&s.world, law).iter().map(|b| b.f_0 as i32).sum::<i32>());
        draw(&mut o, &art, &s, &mut f, "officer");
        let n = sim::resources::bribes(&s.world, law).len();
        // the fire acts on the release only
        let (x, y) = find(&o, Btn::Acc(AccBtn::Fire)).expect("fire button");
        o.click(&mut s, x, y);
        assert_eq!(o.acc.officer, Some(p));
        o.release(&mut s, x, y);
        assert_eq!(o.acc.officer, None);
        assert_eq!(sim::resources::bribes(&s.world, law).len(), n - 1);
        assert_eq!(sim::resources::payroll_of(&s.world, law, p), 0);
        assert!(o.clip.open, "the list still has people");
        // closing the tab closes the card
        o.draw(&mut f, &art, &s);
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        assert!(o.acc.officer.is_some());
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccTab(2)));
        assert_eq!(o.acc.officer, None);
    }

    /// Run 76 a: `Organiser_set_pages` 0x414BA0 on the Accountant / Lawyer page. Leaving saves Reports / Orders
    /// (`+0x45A8` / `+0x45C8`); coming back (F2 / F3 after F4, and back from Resources) puts it back after the reset
    /// 0x601020 / 0x6011B0, and the tail views the queue / job list with Orders on (0x5B3440(−1, 0)). The report tab
    /// is not restored. Orders saved on but disabled now leaves neither button on (`Panel::Off`).
    #[test]
    fn staff_pages_restore_orders_on_return() {
        use crate::organiser::reports::Panel;
        let Some((art, mut s)) = setup() else { return };
        let Some(acc) = accountant(&s) else { return };
        if page_recs().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        o.draw(&mut f, &art, &s);
        let away_back = |o: &mut Organiser, s: &mut Session, f: &mut Frame, back: u32| {
            o.hot_key(s, 0x73, false, false);
            assert_eq!(o.page, Page::Gangs);
            o.draw(f, &art, s);
            o.hot_key(s, back, false, false);
            o.draw(f, &art, s);
        };
        // Orders on with an empty queue: Orders comes back, no card
        assert!(oi::accountant_queue(&s.world, acc).is_empty(), "Week 25: the accountant has no queued order");
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        assert_eq!((o.rep.panel, o.acc.card.is_none()), (Panel::Orders, true));
        away_back(&mut o, &mut s, &mut f, 0x71);
        assert_eq!((o.page, o.rep.panel, o.acc.card.is_none()), (Page::Accountant, Panel::Orders, true));
        // an Audit order given: the card views it; away and back it views it again (0x569220 != 0)
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        // run 80 g: the card leaves a closed clipboard closed; the clipboard button opens its mode-2 list
        press(&mut o, &mut s, Btn::Clip(ClipBtn::Open));
        o.draw(&mut f, &art, &s);
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert_eq!(oi::accountant_queue(&s.world, acc).len(), 1);
        o.card_index = 0;
        away_back(&mut o, &mut s, &mut f, 0x71);
        assert_eq!(o.rep.panel, Panel::Orders);
        assert_eq!(o.acc.card.as_ref().map(|c| c.view), Some(Some(0)), "the tail views the queued order");
        draw(&mut o, &art, &s, &mut f, "restored");
        assert!(find(&o, Btn::Acc(AccBtn::CardEdit)).is_some());
        // Reports pressed again: no card, no view on return
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.draw(&mut f, &art, &s);
        // the Orders press views the queue as well (0x5E84B0 case 0x77)
        assert!(o.acc.card.is_some());
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccReports));
        o.draw(&mut f, &art, &s);
        // a report tab is not kept
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccTab(3)));
        assert_eq!(o.rep.tab, Some(3));
        away_back(&mut o, &mut s, &mut f, 0x71);
        assert_eq!((o.rep.panel, o.rep.tab, o.acc.card.is_none()), (Panel::Reports, None, true));
        // the shared index past the queue: Orders back, the card closed (0x5B1B60(0))
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.card_index = 3;
        away_back(&mut o, &mut s, &mut f, 0x71);
        assert_eq!((o.rep.panel, o.acc.card.is_none()), (Panel::Orders, true));
        // back from the Resources page (Vehicles pressed again) is an entry too
        o.card_index = 0;
        press(&mut o, &mut s, Btn::Acc(AccBtn::Vehicles));
        assert_eq!(o.page, Page::Resources);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Mode(1));
        assert_eq!((o.page, o.rep.panel), (Page::Accountant, Panel::Orders));
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view == Some(0)), "viewed after Resources");
        o.draw(&mut f, &art, &s);
        // Orders saved on, the accountant arrested meanwhile: neither button on, Orders disabled, Reports turns it back
        away_back(&mut o, &mut s, &mut f, 0x73);
        if let Some(h) = sim::tick::people::hood_base_mut(&mut s.world.obj_mut(acc).data) {
            h.flags |= 0x80;
        }
        o.hot_key(&mut s, 0x71, false, false);
        o.draw(&mut f, &art, &s);
        assert_eq!((o.rep.panel, o.acc.orders_off), (Panel::Off, true));
        assert!(find(&o, Btn::Clip(ClipBtn::AccOrders)).is_none() && find(&o, Btn::Clip(ClipBtn::AccTab(0))).is_none());
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccReports));
        assert_eq!(o.rep.panel, Panel::Reports);
    }

    /// Run 76 a: the Lawyer page's restore and tail (0x414BA0 case 8 → 0x6011B0; tail on lawyer `+0xFC`).
    #[test]
    fn lawyer_page_restore_orders_on_return() {
        use crate::organiser::reports::Panel;
        let Some((art, mut s)) = setup() else { return };
        let Some(law) = lawyer(&s) else { return };
        if super::super::lawyer::page_recs().is_none() {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        o.draw(&mut f, &art, &s);
        let away_back = |o: &mut Organiser, s: &mut Session, f: &mut Frame| {
            o.hot_key(s, 0x73, false, false);
            o.draw(f, &art, s);
            o.hot_key(s, 0x72, false, false);
            o.draw(f, &art, s);
        };
        press(&mut o, &mut s, Btn::Law(super::super::lawyer::LawBtn::Orders));
        assert_eq!(o.rep.panel, Panel::Orders);
        let had = !oi::lawyer_jobs(&s.world, law).is_empty();
        away_back(&mut o, &mut s, &mut f);
        assert_eq!((o.page, o.rep.panel, o.law.card.is_some()), (Page::Lawyer, Panel::Orders, had));
        // a job given (0x760A70): away and back, the card views it
        let mut h = oi::lawyer_head(&s.world, 0x1E, 0, None, 0, &mut s.tick.next_order_id);
        let r = oi::lawyer_give(&mut s.world, law, &mut h, None, &mut s.tick.next_order_id);
        o.law_card_close();
        o.card_index = 9;
        away_back(&mut o, &mut s, &mut f);
        let n = oi::lawyer_jobs(&s.world, law).len();
        let c = o.law.card.clone().expect("the tail views the lawyer's jobs");
        assert_eq!(c.view, Some(n - 1), "the index is clamped to the last job");
        assert_eq!(o.card_index, n - 1);
        oi::lawyer_job_remove(&mut s.world, law, r.handle);
        // Reports kept on, the card not viewed
        press(&mut o, &mut s, Btn::Law(super::super::lawyer::LawBtn::Reports));
        away_back(&mut o, &mut s, &mut f);
        assert_eq!((o.rep.panel, o.law.card.is_none()), (Panel::Reports, true));
    }

    /// Run 76 a: a plain press on the organiser's City Plan windows (right page 2, the City Plan spread; no card
    /// mode, Lieutenant's Area off) only makes the block label in the original (`CityPlanView_update` 0x4EC770 →
    /// 0x4EC3D0; 0x4ED9B0 acts in view modes 1 / 2 / 5 only). Legacy: the plan stays put; Fan: it centres there.
    #[test]
    fn city_plan_plain_press_label_not_centre() {
        use super::super::pages::PgBtn;
        let Some((art, mut s)) = setup() else { return };
        if accountant(&s).is_none() || page_recs().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let blk = crate::plan::BLOCK;
        for fan in [false, true] {
            let mut f = Frame::new(800, 600);
            let mut o = Organiser::new();
            o.fan = fan;
            o.page = Page::Accountant;
            o.draw(&mut f, &art, &s);
            o.draw(&mut f, &art, &s);
            for spread in [false, true] {
                if spread {
                    press(&mut o, &mut s, Btn::Acc(AccBtn::MapExpand));
                    assert_eq!(o.page, Page::Maps);
                    o.draw(&mut f, &art, &s);
                    o.draw(&mut f, &art, &s);
                }
                let v = if spread { o.map.view } else { o.acc.view }.expect("a City Plan window");
                // a block two blocks right of the window's centre, inside it
                let (x, y) = (v.x + v.w / 2 + 2 * blk, v.y + v.h / 2);
                let (px, py) = v.to_plan(x, y).expect("on the plan");
                let b = if spread { Btn::Pg(PgBtn::MapClick) } else { Btn::Acc(AccBtn::MapClick) };
                assert_eq!(o.hit(x, y), Some(b));
                o.click(&mut s, x, y);
                o.release(&mut s, x, y);
                let after = if spread { o.map.view } else { o.acc.view }.unwrap();
                let l = o.ltmap.plan_label.expect("the block label");
                assert_eq!((l.spread, l.px, l.py), (spread, px, py));
                if fan {
                    assert_ne!((after.sx, after.sy), (v.sx, v.sy), "Fan: the plan centres on the press (spread {spread})");
                } else {
                    assert_eq!((after.sx, after.sy), (v.sx, v.sy), "Legacy: no centring (spread {spread})");
                }
                // held over another block: the label follows
                o.held(x + blk, y);
                assert_eq!(o.ltmap.plan_label.map(|l| l.px), after.to_plan(x + blk, y).map(|p| p.0));
                draw(&mut o, &art, &s, &mut f, &format!("plan_label_{}_{}", u8::from(fan), u8::from(spread)));
            }
        }
    }

    /// Run 77 b: the map spreads' Close Page (`Organiser_set_pages(1, 2)` / `(1, 4)`) goes back to the previous left
    /// page `+0x11C`. From the Accountant / Lawyer / Gangs page the City Maps nav tab and the right page's map
    /// button go to the spread directly, so Close Page comes back there (it used to go to the Lieutenants page), only
    /// through 0x414BA0's entry: the job card stays (Orders on), the report tab does not (0x601020 without a card),
    /// the gang `+0x14D0` does (not reset for a spread), the right page is the spread's. Leaving for another page
    /// resets the tab, gang and category. Other pages' City Maps go through (3, 2): back to the Lieutenants.
    #[test]
    fn map_spread_close_returns_to_previous_left_page() {
        use super::super::accountant::{RIGHT_CLIP, RIGHT_FIN, RIGHT_MAP};
        use super::super::ltmap::MapBtn;
        use super::super::pages::PgBtn;
        use crate::organiser::reports::Panel;
        let Some((art, mut s)) = setup() else { return };
        let Some(acc) = accountant(&s) else { return };
        if page_recs().is_none() || super::super::ltmap::recs().is_none() || super::super::lawyer::page_recs().is_none() {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        // the Audit card in placement, then the right page's map button: the card stays over the spread and back
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        assert!(o.acc.card.is_some());
        o.rep.gang = 2;
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapExpand));
        assert_eq!((o.page, o.prev_left), (Page::Maps, Page::Accountant));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.acc.right, o.rep.panel), (Page::Accountant, RIGHT_MAP, Panel::Orders));
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_none()), "the placement card stays");
        assert_eq!(o.rep.gang, 2, "the gang is kept for a spread");
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardCancel));
        // Reports with Tax Evasion open, City Maps (F7, (2, 2) straight): the tab's panel closes on leaving; back,
        // no tab (0x601020), Reports
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccReports));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccTab(3)));
        assert!(o.acc.tax);
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x76, false, false);
        assert_eq!((o.page, o.prev_left, o.acc.tax, o.rep.tab), (Page::Maps, Page::Accountant, false, Some(3)));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.rep.panel, o.rep.tab, o.acc.right), (Page::Accountant, Panel::Reports, None, RIGHT_MAP));
        // the Rooftop right page (Space), its map button: the Rooftop spread; its Close Page: right page 4
        o.draw(&mut f, &art, &s);
        o.space();
        assert_eq!(o.acc.right, RIGHT_CLIP);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        assert_eq!((o.page, o.ltmap.spread), (Page::Maps, true));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        assert_eq!((o.page, o.acc.right), (Page::Accountant, RIGHT_CLIP));
        draw(&mut o, &art, &s, &mut f, "back_from_roof_spread");
        // another page resets the gang
        o.hot_key(&mut s, 0x73, false, false);
        assert_eq!((o.page, o.rep.gang, o.rep.tab), (Page::Gangs, 0, None));
        // Gangs: City Maps straight to the spread; back with right page 2 (the City Plan) and the Map button on
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x76, false, false);
        assert_eq!(o.prev_left, Page::Gangs);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.gangs_map, o.right_page()), (Page::Gangs, true, 2));
        draw(&mut o, &art, &s, &mut f, "gangs_city_plan");
        assert!(find(&o, Btn::Acc(AccBtn::MapExpand)).is_some(), "the City Plan's tools on the Gangs page");
        o.space();
        assert_eq!(o.right_page(), 4);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::GangsMap);
        assert_eq!(o.right_page(), 0xE);
        // the Lawyer page, then the News page (City Maps through (3, 2)): back to the Lawyer / the Lieutenants
        o.hot_key(&mut s, 0x72, false, false);
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x76, false, false);
        assert_eq!(o.prev_left, Page::Lawyer);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.law.right), (Page::Lawyer, super::super::lawyer::RIGHT_MAP));
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x74, false, false);
        o.draw(&mut f, &art, &s);
        o.hot_key(&mut s, 0x76, false, false);
        assert_eq!(o.prev_left, Page::Lieutenants);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.lt_right()), (Page::Lieutenants, 2));
        // GU22 (Legacy): no accountant, City Maps and back: Finances pressed (tab 0), the map on the right
        sim::actions::detach(&mut s.world, acc);
        o.hot_key(&mut s, 0x71, false, false);
        o.draw(&mut f, &art, &s);
        assert_eq!((o.acc.right, o.rep.tab), (RIGHT_FIN, Some(0)));
        o.hot_key(&mut s, 0x76, false, false);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!((o.page, o.rep.tab, o.acc.fin), (Page::Accountant, Some(0), true));
        assert_eq!(o.acc.right, if crate::fixes::global().has("GU22") { RIGHT_FIN } else { RIGHT_MAP });
        draw(&mut o, &art, &s, &mut f, "gu22");
    }

    /// Run 77 g: the Audit card taken to the City Plan spread by right page 2's map button (the card `+0x2DCC` kept):
    /// drawn in the other pages' layout at (76, 76) (0x4735E0), only its buttons are zones (0x590940: not the card's
    /// sprite, so a press on its text reaches the map; no target-row pick); Confirm queues the order and the card shows
    /// it in viewing mode on the spread (Edit / Next / Previous the only buttons); Close Page back with the card.
    /// Writes `audit_spread*.png`.
    #[test]
    fn audit_card_on_map_spread() {
        use super::super::pages::PgBtn;
        let Some((art, mut s)) = setup() else { return };
        let Some(acc) = accountant(&s) else { return };
        if page_recs().is_none() || super::super::jobcard::other_recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        // run 80 g: the card leaves a closed clipboard closed; the clipboard button opens its mode-2 list
        press(&mut o, &mut s, Btn::Clip(ClipBtn::Open));
        // a person picked on the accountant page (the clipboard's row)
        o.draw(&mut f, &art, &s);
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.target.is_some()));
        o.acc.right = super::super::accountant::RIGHT_MAP;
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapExpand));
        assert_eq!((o.page, o.prev_left), (Page::Maps, Page::Accountant));
        draw(&mut o, &art, &s, &mut f, "spread");
        let (ox, oy) = (o.ox, o.oy);
        let cancel = o.buttons.iter().find(|b| b.4 == Btn::Acc(AccBtn::CardCancel)).copied().expect("Cancel on the spread");
        assert_eq!((cancel.0 - ox, cancel.1 - oy), (295, 76));
        assert!(find(&o, Btn::Acc(AccBtn::CardPick)).is_none(), "no target-row pick on the spread");
        let r = super::super::jobcard::other_recs().unwrap();
        let (rx, ry) = r.rows[1].at(&f, ox, oy);
        assert_eq!(o.hit(rx + 4, ry + 4), Some(Btn::Pg(PgBtn::MapClick)), "the card's text over the map is the map's");
        // the Manpower record is tested in placement (0x62B010): it takes the press
        let mb = o.buttons.iter().rev().find(|b| b.4 == Btn::Acc(AccBtn::Card)).copied().expect(formats::tables::ui_text::exe(0x79AF90));
        assert_eq!(o.hit(mb.0 + mb.2 / 2, mb.1 + mb.3 / 2), Some(Btn::Acc(AccBtn::Card)));
        // Confirm on the spread
        let before = oi::accountant_queue(&s.world, acc).len();
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        assert_eq!(oi::accountant_queue(&s.world, acc).len(), before + 1);
        assert_eq!(o.page, Page::Maps);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_some()));
        draw(&mut o, &art, &s, &mut f, "spread_view");
        assert!(find(&o, Btn::Acc(AccBtn::CardEdit)).is_some());
        assert!(find(&o, Btn::Acc(AccBtn::Card)).is_none(), "viewing: Priority / Wait / Manpower are no zones");
        press(&mut o, &mut s, Btn::Pg(PgBtn::ClosePage));
        assert_eq!(o.page, Page::Accountant);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_some()));
    }

    /// Run 77 h: on the accountant page (left page 7) the card's hit test 0x590940 tests the buttons and Manpower in
    /// placement, only Previous / Next / Edit in viewing mode, never the background or the target row. Legacy: in
    /// placement the only `AccBtn::Card` zone is Manpower and the target row is no pick, the open clipboard under the
    /// card's lower rows takes the press there (zone 9); a viewed card has no Card zone (its Priority / Wait records are drawn
    /// only). The Fan edition keeps the background and the target row.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn audit_card_click_through() {
        let Some((art, mut s)) = setup() else { return };
        if accountant(&s).is_none() || page_recs().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.fan = false;
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::AuditOrder));
        // run 80 g: the card leaves a closed clipboard closed; the clipboard button opens its mode-2 list
        press(&mut o, &mut s, Btn::Clip(ClipBtn::Open));
        o.draw(&mut f, &art, &s);
        let cards: Vec<_> = o.buttons.iter().filter(|b| b.4 == Btn::Acc(AccBtn::Card)).collect();
        assert_eq!(cards.len(), 1, "Legacy placement: Manpower only");
        assert!(find(&o, Btn::Acc(AccBtn::CardPick)).is_none());
        let r = super::super::jobcard::recs().unwrap();
        let (x, y) = r.rows[2].at(&f, o.ox, o.oy);
        assert!(!matches!(o.hit(x + 4, y + 4), Some(Btn::Acc(_))), "the target row is no card zone");
        let (x, y) = r.rows[3].at(&f, o.ox, o.oy);
        // run 80 j: (81, 280) is over the clipboard sprite's see-through top: zone 0 in the emulated original's grid
        // (re/notes/r80g/item4.txt case accclip; 0x62A670 tests the mask)
        assert_eq!(o.hit(x + 4, y + 4), None, "row 4 lies over the clipboard's transparent top (zone 0)");
        o.fan = true;
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Acc(AccBtn::CardPick)).is_some());
        assert_eq!(o.buttons.iter().filter(|b| b.4 == Btn::Acc(AccBtn::Card)).count(), 2, "Fan: background and Manpower");
        o.fan = false;
        let row = o.buttons.iter().rev().find_map(|x| matches!(x.4, Btn::Clip(ClipBtn::Row(_))).then_some(x.4)).expect("a row");
        press(&mut o, &mut s, row);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
        o.draw(&mut f, &art, &s);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_some()));
        assert!(find(&o, Btn::Acc(AccBtn::Card)).is_none(), "viewing: no background / option / Manpower zones");
        assert!(find(&o, Btn::Acc(AccBtn::CardEdit)).is_some());
    }
}
