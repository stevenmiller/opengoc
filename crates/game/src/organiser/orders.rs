// SPDX-License-Identifier: GPL-3.0-or-later
//! The Orders panel of the Lieutenants page: the selected lieutenant's plans (his `+0x200` list, with Cancel) and
//! the job card (order kind, target, men, options, money / area) with "Give order" (0x5B9C00 -> `sim::order_issue`).
//!
//! This text panel is the port's fallback only (run 50 f4): the original's job card (overlay 0x4735E0 with its
//! records, targets picked on the clipboard / the map windows) is jobcard.rs / cardsel.rs, drawn whenever the
//! organiser records and art load ([`Organiser::jobcard_draw`]); without them (no install art) this panel lists the
//! targets nearest to the HQ first, stepped with < >, and shows the answers as text.

use super::targets::TileChange;
use super::{Btn, Organiser, ROW};
use crate::gfx::{Art, Frame};
use crate::session::Session;
use formats::save::objects::person::RouteHead;
use sim::order_issue::{self as oi, Target, TargetClass};
use sim::plans::world::Given;
use sim::plans::CheckError;
use sim::world::{ObjId, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OrdBtn {
    Open(bool),
    Kind(i32),
    Target(i32),
    /// "Map": pick the target on the City Plan.
    Pick,
    Men(i32),
    Radius(i32),
    Money(i32),
    Option(usize),
    Give,
    Cancel(i32),
    /// The job card overlay's background (jobcard.rs): takes the click so the page under it does not.
    Card,
    /// Viewing mode: Previous (-1, zone 193) / Next (+1, zone 194) Job Card (0x5B1600: `+0x2E3C` -= / += 1, then
    /// 0x5B3440).
    View(i32),
    /// Viewing mode: Edit Order (zone 196, 0x5B5340): the shown card becomes a new-order card for its plan.
    Edit,
    /// The Recruit card's person type (zones 0x2F2..0x2F4 -> 0x1A accountant, 0x1B lawyer, 0x1D hood; 0x5B10E0).
    RecruitType(u8),
}

pub(super) struct OrdUi {
    pub open: bool,
    pub(super) kind: usize,
    target: usize,
    /// The target clicked on the City Plan (replaces the listed one until < > or the kind changes).
    pub(super) picked: Option<Target>,
    radius: u8,
    pub(super) men: u8,
    /// The card's preferred person `+0x2E2C` (`JobCard_set_manpower` 0x5B6900): a squad hood of the card's
    /// lieutenant whose row was clicked while the new-order card is shown (0x5E5E70 zones 0x79..0x81 ->
    /// 0x5B6900(1)), or whose card was shown when the card opened (0x5B6900(0): the row flag `+0x20` of 0x417AF0).
    /// Row 1 of the card names him; Confirm gives him to the plan as its person `+0x58` (0x5B9C00 ->
    /// `Lieutenant_add_plan` 0x48F860). None: the lieutenant's own card.
    pub(super) person: Option<ObjId>,
    pub(super) flags: u16,
    pub(super) money: i32,
    /// The money comes from the target (`+0x3144`: buy premises tile vt +0xE0, bribe person vt +0x64), shown in row 4.
    pub(super) priced: bool,
    /// Viewing mode (`+0x2E34` = 0): the shown job card `+0x2E3C` among the lieutenant's plans.
    pub(super) view: Option<usize>,
    /// Viewing mode: the shown plan's places, the selection `+0x2DF8` that 0x5B3440 sends to the map windows as
    /// layer 4 (message (9, 4)); Edit Order keeps it as the new card's selection (0x5B5340, owner play-test 3 P1 / P13).
    pub(super) view_sel: Vec<(i32, i32)>,
    /// Edit Order: the plan this new-order card replaces when confirmed.
    pub(super) edit_of: Option<i32>,
    /// Viewing mode: the card's option bytes Priority `+0x2DB5`, Private `+0x2DB6`, Repeat `+0x2DB7`, Wait `+0x2DB8`
    /// as plan flags (2 / 4 / 0x200 / 0x100): 0x5B3440 fills them from the shown plan, the press 0x5B10E0 toggles
    /// them, Edit Order (0x5B5340) keeps them for the new-order card (jobcard.rs).
    pub(super) view_flags: u16,
    pub(super) msg: String,
    /// The book-layout card's order kind (`crime.txt` type, also the kinds [`oi::CARD_KINDS`] lacks: Adjust
    /// protection 5, Donate 8, Ambush 0x17, Export 0x1F), set by an order verb (reports.rs).
    pub(super) order: Option<u8>,
    /// The card's map selection (0x5B1D70 .. 0x5B8DC0, cardsel.rs); `None` for the cards it does not run.
    pub(super) sel: Option<super::cardsel::CardSel>,
}

impl Default for OrdUi {
    fn default() -> OrdUi {
        OrdUi {
            open: false,
            kind: 0,
            target: 0,
            picked: None,
            radius: 0,
            men: 1,
            person: None,
            flags: 0,
            money: oi::MONEY_STEP,
            priced: false,
            view: None,
            view_sel: Vec::new(),
            edit_of: None,
            view_flags: 0,
            msg: String::new(),
            order: None,
            sel: None,
        }
    }
}

/// The card's names of the order kinds.
fn label(kind: u8) -> &'static str {
    match kind {
        0 => "Go to",
        1 => formats::tables::ui_text::exe(0x7A3F08),
        2 => "Own place",
        6 => formats::tables::ui_text::exe(0x7A3E94),
        7 => formats::tables::ui_text::exe(0x7A3EA4),
        9 => formats::tables::ui_text::exe(0x7A3EC8),
        12 => "Explore",
        14 => "Patrol",
        15 => "Recruit",
        17 => "Bribe",
        18 => "Extort",
        19 => formats::tables::ui_text::exe(0x7A3F28),
        20 => "Kidnap",
        21 => "Raid",
        24 => "Assault",
        25 => "Bomb",
        26 => "Kill",
        27 => formats::tables::ui_text::exe(0x7A3F64),
        28 => "Torch",
        _ => "Order",
    }
}

pub(super) fn target_text(s: &Session, t: Option<Target>) -> String {
    match t {
        None => "(none)".into(),
        // vt +0xF8 of the tile (0x5B7AD0 row 3): the building's name.
        Some(Target::Building { x, y, kind }) => {
            let (x, y) = (i32::from(x), i32::from(y));
            if kind != 0 {
                let name = sim::news::Ctx::new(&s.world, crate::names::all()).building_phrase(x, y, 1);
                if !matches!(name.trim(), "" | "Unknown") {
                    return name;
                }
            }
            super::cardsel::street_text(&s.world, x, y)
        }
        Some(Target::Person(p)) => crate::names::person(&s.world, p).filter(|name| !name.trim().is_empty()).unwrap_or_else(|| "Unnamed person".into()),
        Some(Target::Block { bx, by }) => super::cardsel::street_text(&s.world, i32::from(bx) * 5 + 2, i32::from(by) * 5 + 2),
    }
}

/// The give result code of a refused check (the value 0x5BBEE0 gets).
fn check_code(e: &CheckError) -> i32 {
    match e {
        CheckError::Time => -1,
        CheckError::Men => -2,
        CheckError::Person => -4,
        CheckError::Bombs => -6,
        CheckError::Money => -7,
        CheckError::Weapons => -12,
        CheckError::Other(c) => *c,
    }
}

impl Organiser {
    /// 0x5BBEE0(code, the lieutenant's sex `+0x28` bit 0): the speech sample of a failed give.
    pub(super) fn give_voice(&mut self, s: &Session, who: ObjId, code: i32) {
        let w = &s.world;
        let female = w.obj(who).data.actor().and_then(|a| sim::new_game::sex_and_group(w.layout, a)).is_some_and(|(x, _)| x == 1);
        if let Some(n) = super::jobcard::give_sample(code) {
            self.voice = Some((n, female));
        }
    }
}

fn error_text(e: &CheckError) -> &'static str {
    match e {
        CheckError::Time => "Not enough time this week.",
        CheckError::Men => "Not enough men.",
        CheckError::Person => "The preferred person is not in the squad.",
        CheckError::Bombs => "No bombs left.",
        CheckError::Money => "The gang cannot pay for that.",
        CheckError::Weapons => "Not enough weapons.",
        CheckError::Other(_) => "The lieutenant cannot do that.",
    }
}

impl Organiser {
    /// Draws the panel in the right column; `x`, `y0` = its top left.
    pub(super) fn orders_panel(&mut self, f: &mut Frame, art: &Art, s: &Session, x: i32, y0: i32) {
        let Some(lt) = self.lt else {
            f.text(art, x, y0, "Select a lieutenant first.");
            self.button(f, art, x, y0 + 20, "Back", false, Btn::Ord(OrdBtn::Open(false)));
            return;
        };
        let w = &s.world;
        let g = super::player_gang(s);
        let mut y = y0;
        f.text(art, x, y, &format!("Orders for {}", super::short(w, lt)));
        y += ROW + 2;
        // The plans of the week.
        let plans = oi::plan_lines(w, lt);
        if plans.is_empty() {
            f.text(art, x, y, "No orders this week.");
            y += ROW;
        }
        for p in &plans {
            let place = if p.area_cells > 0 {
                super::jobcard::area_label(p.area_cells)
            } else {
                super::jobcard::plan_target(w, p).map(|t| target_text(s, Some(t))).unwrap_or_default()
            };
            let t = format!("{} x{} {place}", label(p.kind), p.men);
            f.text(art, x, y, &t);
            if self.skill_tips {
                crate::order_skills::Topic::Order(p.kind).zone(f, (x, y, Frame::text_width(art, label(p.kind)), ROW));
            }
            self.button(f, art, self.right_edge - 62, y - 3, "Cancel", false, Btn::Ord(OrdBtn::Cancel(p.id)));
            y += 20;
        }
        y += 6;
        // The job card.
        let u = &self.ord;
        let (kind, class) = oi::CARD_KINDS[u.kind];
        let cands = oi::candidates(w, g, kind, 40);
        let target = u.picked.or_else(|| cands.get(u.target.min(cands.len().saturating_sub(1))).copied());
        let (men, radius, money, flags) = (u.men, u.radius, u.money, u.flags);
        f.text(art, x, y, "New order");
        y += ROW + 2;
        let arrows = |me: &mut Self, f: &mut Frame, y: i32, label: &str, minus: OrdBtn, plus: OrdBtn| {
            let a = me.button(f, art, x, y - 3, "<", false, Btn::Ord(minus));
            let tw = Frame::text_width(art, label);
            f.text(art, x + a + 6, y, label);
            if me.skill_tips && matches!(minus, OrdBtn::Kind(_)) {
                crate::order_skills::Topic::Order(kind).zone(f, (x + a + 6, y, tw, ROW));
            }
            me.button(f, art, x + a + tw + 12, y - 3, ">", false, Btn::Ord(plus));
        };
        arrows(self, f, y, label_of(kind), OrdBtn::Kind(-1), OrdBtn::Kind(1));
        y += 22;
        if class != TargetClass::None {
            let t = target_text(s, target);
            arrows(self, f, y, &t, OrdBtn::Target(-1), OrdBtn::Target(1));
            let tw = Frame::text_width(art, &t);
            self.button(f, art, x + tw + 60, y - 3, "Map", false, Btn::Ord(OrdBtn::Pick));
            y += 22;
        }
        arrows(self, f, y, &format!("Men: {men}"), OrdBtn::Men(-1), OrdBtn::Men(1));
        y += 22;
        if matches!(class, TargetClass::Blocks | TargetClass::Tiles) {
            arrows(self, f, y, &format!("Area: {}x{} blocks", 2 * radius + 1, 2 * radius + 1), OrdBtn::Radius(-1), OrdBtn::Radius(1));
            y += 22;
        }
        if matches!(kind, 6 | 9 | 17) {
            arrows(self, f, y, &format!("Money: ${money}"), OrdBtn::Money(-1), OrdBtn::Money(1));
            y += 22;
        }
        let mut bx = x;
        let allowed = super::jobcard::allowed_flags(kind);
        for (i, (name, bit)) in oi::OPTIONS.iter().enumerate().filter(|(_, o)| allowed & o.1 != 0) {
            let on = flags & bit != 0;
            let label = format!("{name}: {}", if on { "ON" } else { "off" });
            let wdt = Frame::text_width(art, &label) + 14;
            if bx + wdt > self.right_edge {
                bx = x;
                y += 22;
            }
            bx += self.button(f, art, bx, y, &label, on, Btn::Ord(OrdBtn::Option(i))) + 4;
        }
        y += 26;
        let gw = self.button(f, art, x, y, "Give order", false, Btn::Ord(OrdBtn::Give));
        self.button(f, art, x + gw + 6, y, "Back", false, Btn::Ord(OrdBtn::Open(false)));
        y += 26;
        if !self.ord.msg.is_empty() {
            f.text(art, x, y, &self.ord.msg.clone());
        }
    }

    /// Opens the job card (reports.rs: an order verb of the Orders panel, or Edit Order) on order `kind` when the
    /// card offers it (`u8::MAX`: keep the kind).
    pub(super) fn ord_open_kind(&mut self, s: &Session, kind: u8) {
        self.ord.open = true;
        self.ord.view = None;
        // 0x5B1D70 -> `JobCard_set_manpower` 0x5B6900(0): every new card starts at one man (`+0x2DBA` = 0; owner
        // play-test 2026-11-15 B1: the last card's count stayed), its person the hood whose card is shown
        self.ord.men = 1;
        // 0x5B1D70 also clears the option bytes: Priority `+0x2DB5` / Wait `+0x2DB8` = 0, Private `+0x2DB6` /
        // Repeat `+0x2DB7` = 2 until the class enables them (off). Run 82 m (player report: "a Repeat order makes the
        // next order a Repeat order too"): the last card's options stayed on the next new card.
        self.ord.flags = 0;
        self.ord.person = self.shown_card(s);
        // a new card: the last order's answer ("Order given.") is not this one's (run 34)
        self.ord.msg.clear();
        self.ord.target = 0;
        self.ord.picked = None;
        self.ord.priced = false;
        self.ord.edit_of = None;
        if let Some(i) = oi::CARD_KINDS.iter().position(|&(k, _)| k == kind) {
            self.ord.kind = i;
        }
    }

    /// The order kind on the card and the prompt the City Plan shows while the player picks its target.
    pub fn pick_request(&self) -> Option<(u8, &'static str)> {
        let (kind, _) = oi::CARD_KINDS[self.ord.kind];
        oi::pick_prompt(kind).map(|p| (kind, p))
    }

    /// The click on the City Plan (`tile` = the clicked tile, `person` = the person marker under it) in pick mode:
    /// the target goes on the card; a click that is no valid target leaves a message and keeps the old one.
    pub fn picked(&mut self, s: &Session, tile: (i32, i32), person: Option<ObjId>) {
        let g = super::player_gang(s);
        let (kind, _) = oi::CARD_KINDS[self.ord.kind];
        match oi::target_at(&s.world, g, kind, tile.0, tile.1, person) {
            Some(t) => {
                self.ord.picked = Some(t);
                self.ord.msg = "Target picked on the map.".into();
            }
            None => self.ord.msg = "That is not a valid target for this order.".into(),
        }
    }

    pub(super) fn ord_click(&mut self, s: &mut Session, b: OrdBtn) {
        let n = oi::CARD_KINDS.len() as i32;
        match b {
            OrdBtn::Open(o) => {
                self.ord.open = o;
                self.ord.view = None;
                self.ord.edit_of = None;
                self.ord.msg.clear();
                // Cancel closes the order placement (0x5B1B60(0)) and with it the clipboard (0x50ED00(0)); the map
                // windows lose layers 1 / 4 and the select mode (0x5B7700)
                if !o {
                    self.clip.open = false;
                    self.clip.card_pending = false;
                    self.ord.sel = None;
                    self.ord.order = None;
                }
            }
            OrdBtn::Kind(d) => {
                self.ord.kind = (self.ord.kind as i32 + d).rem_euclid(n) as usize;
                self.ord.target = 0;
                self.ord.picked = None;
                self.ord.priced = false;
                self.ord.msg.clear();
            }
            OrdBtn::Target(d) => {
                self.ord.picked = None;
                self.ord.target = (self.ord.target as i32 + d).clamp(0, 39) as usize;
            }
            // handled by `Organiser::click` (the clipboard, or `Click::PickTarget`)
            OrdBtn::Pick | OrdBtn::Card => {}
            OrdBtn::View(d) => self.view_step(s, d),
            OrdBtn::Edit => self.view_edit(s),
            OrdBtn::RecruitType(ty) => {
                let t = self.targets_for(s);
                let changed = self.ord.sel.as_mut().is_some_and(|c| c.set_recruit(&s.world, &t, ty));
                // 0x5B10E0 zones 0x2F2..0x2F4 -> `Recruit_type_filter` 0x5BB160: the clipboard picker shows the new
                // type's list (0x50B600 on the type's template / list, People tab 0x507B00; empty -> closed 0x50ED00(0))
                if changed && super::clipboard::recs().is_some() && crate::org_art::get().is_some() {
                    self.clip_open_card(s);
                }
            }
            OrdBtn::Men(d) => self.ord.men = (i32::from(self.ord.men) + d).clamp(1, 12) as u8,
            OrdBtn::Radius(d) => self.ord.radius = (i32::from(self.ord.radius) + d).clamp(0, 3) as u8,
            OrdBtn::Money(d) => self.ord.money = (self.ord.money + d * oi::MONEY_STEP).max(0),
            // 0x5B10E0: on a viewed card (`+0x2E34` = 0) only the card's bytes change (jobcard.rs `view_draw`)
            OrdBtn::Option(i) if self.ord.view.is_some() => self.ord.view_flags ^= oi::OPTIONS[i].1,
            OrdBtn::Option(i) => self.ord.flags ^= oi::OPTIONS[i].1,
            OrdBtn::Cancel(id) => {
                if let Some(lt) = self.lt {
                    if let Some((index, p)) = oi::plan_lines(&s.world, lt).iter().enumerate().find(|(_, p)| p.id == id) {
                        self.cancel_given_plan(s, lt, index, p);
                        self.ord.msg = "Order cancelled.".into();
                    }
                }
            }
            OrdBtn::Give => {
                let Some(lt) = self.lt else { return };
                let g = super::player_gang(s);
                // the book-layout card with a map selection (cardsel.rs): Confirm only when enabled, the order head
                // of 0x5B8DC0 from the selection
                if self.ord.view.is_none() {
                    if let (Some(c), Some(kind)) = (&self.ord.sel, self.ord.order) {
                        if !c.confirm {
                            return;
                        }
                        let mut card = c.order_card(&s.world, kind, self.ord.men, self.ord.flags & super::jobcard::allowed_flags(kind), self.ord.money);
                        // 0x5B9C00: `Lieutenant_add_plan` 0x48F860(card, `+0x2E2C`)
                        card.person = self.ord.person;
                        // 0x5B8DC0: an Own business card (class 3) on a place someone else runs asks first
                        // (0x5BC050, confirm.rs), its Yes goes on with 0x5B9A00
                        if let Some(text) = super::confirm::running_text(s, &card) {
                            self.open_box(super::confirm::Ask::Running(lt, card), text, super::confirm::W_QUIT, 4, None);
                            return;
                        }
                        self.card_give(s, g, lt, card);
                        return;
                    }
                }
                let (kind, _) = oi::CARD_KINDS[self.ord.kind];
                let cands = oi::candidates(&s.world, g, kind, 40);
                let target = self.ord.picked.or_else(|| cands.get(self.ord.target.min(cands.len().saturating_sub(1))).copied());
                let mut card = oi::card_in(s.world.rule_size(), kind, target, self.ord.radius, self.ord.money, self.ord.men, self.ord.flags & super::jobcard::allowed_flags(kind));
                card.person = self.ord.person;
                let edit_of = self.ord.edit_of.take();
                crate::organiser::net(crate::multiplayer::commands::Org::Issue { lt: lt.0, card: crate::multiplayer::commands::Card::of(&card) });
                self.ord.msg = match s.with_serial(|w, n| oi::issue(w, g, lt, &card, n)) {
                    Given::Added { .. } => {
                        // Edit Order: the edited plan already left the list when Edit was pressed (jobcard.rs
                        // `view_edit`, 0x5B5340 -> 0x5BA630)
                        // between weeks the week processing starts every lieutenant at the streets button
                        // (`Gang_human_turn`); an order given in the week starts at once (only the `--organiser` / script `org` debug
                        // routes open the organiser mid-week since run 58 j: the O key and the original do not)
                        if !s.processing_due {
                            sim::tick::week_turn::start_week(&mut s.world, &mut s.tick, lt);
                        }
                        if edit_of.is_some() { "Order changed.".into() } else { "Order given.".into() }
                    } // the badge: 0x5BBE60 refreshes slot `+0x170` = 0x602FE0(`+0x174`); `lt_rank` reads it live (run 49 f7)
                    // `id` is the new plan (add_plan appends it before the equality test)
                    Given::Duplicate { id } => {
                        // The original asks the repeat confirmation; here a repeat is accepted.
                        let r = s.with_serial(|w, n| sim::plans::world::confirm_plan(w, g, lt, id, n));
                        match r {
                            Given::Added { .. } => {
                                if !s.processing_due {
                                    sim::tick::week_turn::start_week(&mut s.world, &mut s.tick, lt);
                                }
                                if edit_of.is_some() { "Order changed.".into() } else { "Order given again.".into() }
                            }
                            Given::Refused(e) => error_text(&e).into(),
                            _ => "The lieutenant cannot do that.".into(),
                        }
                    }
                    Given::Refused(e) => {
                        self.give_voice(s, lt, check_code(&e));
                        error_text(&e).into()
                    }
                    Given::Smaller { error, code, .. } => {
                        self.give_voice(s, lt, code);
                        format!("{} A smaller area would fit.", error_text(&error))
                    }
                };
            }
        }
    }
}

impl Organiser {
    /// Confirm of the book-layout card with a map selection (0x5B9A00 → `Org_jobcard_confirm` 0x5B9C00): the order
    /// head goes to the lieutenant; given, the map windows lose layers 1 / 4 and the select mode (0x1800000 / 5) and
    /// the card shows the new plan in viewing mode (0x5B3440(plan, 0)); an area order that does not fit (−1 / −2)
    /// gets the largest area that does as the new selection (`Lieutenant_shrink_area` 0x492E80, then the card's
    /// grids) and the lieutenant answers (0x5BBEE0).
    pub(super) fn card_give(&mut self, s: &mut Session, g: ObjId, lt: ObjId, card: sim::plans::world::OrderCard) {
        self.card_give_bomb(s, g, lt, card, None, None);
    }

    /// [`Self::card_give`] with 0x5B9C00's bomb decision given (`None`: by the order's kind; run 35 N2, Retry
    /// Order: by the stale card class, bug GU9). `retry`: Last Week's Orders entry of a Retry Order (run 35 N3): the
    /// order placement `+0x2DCC` is off then, so a give that worked does not view the new plan (0x5B3440) but clears
    /// the shown rolodex entry's flag bit 0 (0x5B9C00's tail), also after the repeat box's Yes.
    pub(super) fn card_give_bomb(&mut self, s: &mut Session, g: ObjId, lt: ObjId, card: sim::plans::world::OrderCard, bomb: Option<bool>, retry: Option<usize>) {
        let edit_of = self.ord.edit_of.take();
        // (a Retry Order is one command of its own, reports.rs)
        if retry.is_none() {
            crate::organiser::net(crate::multiplayer::commands::Org::Give { lt: lt.0, card: crate::multiplayer::commands::Card::of(&card), bomb });
        }
        match s.with_serial(|w, n| sim::plans::world::give_order_with(w, g, lt, &card, n, bomb)) {
            Given::Added { id, .. } => self.card_added(s, g, lt, id, edit_of, retry),
            // 0x5B9C00 mode 1 (single player): the plan equals a queued one (0x48F860's flag): it stays queued and
            // the box the repeat-order question asks
            // (`+0x3178`, confirm.rs; Yes 0x5BC030, No 0x5BA550)
            Given::Duplicate { id } => {
                self.ord.edit_of = edit_of;
                self.open_box(super::confirm::Ask::Again { g, lt, id, edit_of, bomb, retry }, super::audit_card::again_text(), super::confirm::W_BEGIN, 4, None);
            }
            Given::Refused(e) => {
                self.give_voice(s, lt, check_code(&e));
                self.ord.msg = error_text(&e).into();
            }
            Given::Smaller { error, code, area, .. } => {
                // run 35 N4: a Retry Order (placement off, the rolodex card shown) leaves the shrunken area in the
                // selection `+0x2DF8`, which the map windows show as layer 4 (no message: they hold the grid since
                // the card's (9, 4)); layer 1 is all set then (0x4AEF30's 0x5AAD00)
                match retry {
                    Some(k) => {
                        let cells = super::cardsel::shrunk_grid(&s.world, &area, None).map(|g| super::targets::cells(&g));
                        if let Some(c) = cells {
                            self.rep.shrunk = Some((k, c));
                        }
                    }
                    None => self.card_shrunk(s, &area),
                }
                self.give_voice(s, lt, code);
                self.ord.msg = format!("{} A smaller area would fit.", error_text(&error));
            }
        }
    }
}

impl Organiser {
    /// Confirm reaches the grid switch only after a successful plan check, including Yes
    /// to the repeat question. A refusal leaves the picker and its targets alone.
    fn drop_given_tiles(&mut self) {
        self.change_card_tiles(TileChange::Reserve);
    }

    pub(super) fn change_card_tiles(&mut self, change: TileChange) {
        if let (Some(c), Some(t)) = (&self.ord.sel, &mut self.targets) {
            std::rc::Rc::make_mut(t).change_tiles(c.class, &c.sel, change);
        }
    }

    /// Keep enough to restore a dropped plan after a squad change. The grid bytes
    /// are shared; only reconstruct a selection if its plan actually disappears.
    pub(super) fn plans_before_change(&self, w: &World, lt: ObjId) -> Vec<(oi::PlanLine, RouteHead)> {
        if self.targets.is_none() {
            return Vec::new();
        }
        oi::plan_lines(w, lt).into_iter().enumerate()
            .filter_map(|(k, p)| Some((p, super::cardsel::plan_head(w, lt, k)?.clone())))
            .collect()
    }

    /// Automatic removal (0x687E10) and Cancel (0x5BA630) restore the same nine
    /// grids. Use the removed order, not the card that happens to be on screen.
    pub(super) fn release_plan_tiles(&mut self, w: &World, p: &oi::PlanLine, head: &RouteHead) {
        if let Some(t) = &mut self.targets {
            let class = super::reports::card_class(p.kind);
            let sel = if class == 14 && !crate::fixes::original_mode() {
                let Some(held) = std::rc::Rc::make_mut(t).intimidate_tiles.remove(&p.id) else { return };
                held
            } else {
                super::cardsel::plan_view_sel(w, t, p, head)
            };
            std::rc::Rc::make_mut(t).change_tiles(class, &sel, TileChange::Release);
        }
    }

    /// 0x5BA550 -> 0x5BA630: return the shown plan's selection to its grid before
    /// Edit opens a replacement card. Keep the old area for that card.
    pub(super) fn cancel_given_plan(&mut self, s: &mut Session, lt: ObjId, index: usize, p: &oi::PlanLine) -> Option<formats::save::objects::BitGrid> {
        let head = super::cardsel::plan_head(&s.world, lt, index)?;
        self.release_plan_tiles(&s.world, p, head);
        let area = head.grid_28.clone();
        let g = super::player_gang(s);
        crate::organiser::net(crate::multiplayer::commands::Org::Cancel { lt: lt.0, plan: p.id, bomb: None });
        s.with_serial(|w, n| oi::cancel(w, g, lt, p.id, n));
        Some(area)
    }
}

impl Organiser {
    /// A given plan `id` (an Edit Order's old plan left the list when Edit was pressed, jobcard.rs `view_edit`): the
    /// lieutenant started in the week, the card in viewing mode on the new plan (0x5B3440(plan, 0)).
    fn card_added(&mut self, s: &mut Session, _g: ObjId, lt: ObjId, id: i32, edit_of: Option<i32>, retry: Option<usize>) {
        if let (Some(c), Some(t)) = (&self.ord.sel, &mut self.targets) {
            if c.class == 14 && !crate::fixes::original_mode() {
                std::rc::Rc::make_mut(t).intimidate_tiles.insert(id, c.sel.clone());
            }
        }
        self.drop_given_tiles();
        if !s.processing_due {
            sim::tick::week_turn::start_week(&mut s.world, &mut s.tick, lt);
        }
        // 0x5B9C00 clears the category on acceptance, before showing the new plan.
        self.rep.cat = None;
        if let Some(k) = retry {
            // 0x5B9C00 with the placement off and the rolodex card shown: no card view, Retry disabled
            super::reports::retry_done(&mut s.world, k);
            self.ord.msg = "Order given.".into();
            return;
        }
        self.ord.sel = None;
        self.ord.order = None;
        self.ord.edit_of = None;
        let i = oi::plan_lines(&s.world, lt).iter().position(|p| p.id == id).unwrap_or(0);
        self.view_open(s, lt, i);
        self.ord.msg = if edit_of.is_some() { "Order changed.".into() } else { "Order given.".into() };
    }

    /// Yes on the repeat confirmation (0x5BC030: `+0x3174` = 1, Confirm again without a second add): the
    /// queued plan is checked and kept.
    pub(super) fn card_again_yes(&mut self, s: &mut Session, g: ObjId, lt: ObjId, id: i32, edit_of: Option<i32>, bomb: Option<bool>, retry: Option<usize>) {
        if retry.is_none() {
            crate::organiser::net(crate::multiplayer::commands::Org::Again { lt: lt.0, plan: id, bomb });
        }
        match s.with_serial(|w, n| sim::plans::world::confirm_plan_with(w, g, lt, id, n, bomb)) {
            Given::Added { id, .. } => self.card_added(s, g, lt, id, edit_of, retry),
            Given::Refused(e) => self.ord.msg = error_text(&e).into(),
            _ => self.ord.msg = "The lieutenant cannot do that.".into(),
        }
    }
}

fn label_of(kind: u8) -> &'static str {
    label(kind)
}

#[cfg(test)]
mod serial_tests {
    use super::*;
    use sim::world::ObjData;

    /// #88. Giving a plan clears the category before the next team is selected.
    #[test]
    #[ignore = "requires installed scenario data"]
    fn accepted_plan_clears_the_category() {
        use super::super::{player_gang, reports, targets};
        let g = formats::test_game_dir().expect("select installed game");
        crate::org_art::init(&g);
        crate::names::init(&g);
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        let gang = player_gang(&s);
        let teams = reports::lt_slots(&s.world, gang);
        let mut o = Organiser::new();
        o.lt = Some(teams[0]);
        o.rep.panel = reports::Panel::Orders;
        o.rep.cat = Some(1);
        let kind = reports::VERB_KINDS[1][3];
        o.ord_open_kind(&s, kind);
        o.card_open(&s, kind, None);
        let area = o.ord.sel.as_ref().unwrap();
        let tile = targets::cells(&area.layer1)[0];
        let mut card = oi::card_in(s.world.rule_size(), kind, None, 0, 0, 1, 0);
        card.area = Some(sim::plans::world::tile_area(&[tile]));
        assert_eq!(o.rep.cat, Some(1));
        o.card_give(&mut s, gang, teams[0], card);
        assert!(o.ord.view.is_some());
        assert_eq!(o.rep.cat, None);
        o.lt_card_switch(&s, teams[1]);
        assert_eq!(o.rep.cat, None);
        assert!(oi::plan_lines(&s.world, teams[1]).is_empty());
    }

    /// Run 77 c: an organiser order takes its serials from the global 0x79D59C (`World::order_serial` outside the
    /// tick, `Session::with_serial`), as `Org_jobcard_confirm` 0x5B9C00 does: the card's order takes the first
    /// (the plan's `Order_copy` keeps it), the plan and the plan check take more. Before, the organiser counted on
    /// `TickState::next_order_id`, which is stale after the weekly turn (here: 100 behind) and is overwritten by
    /// the next tick, so the plan got an old id and its serials were lost.
    #[test]
    fn organiser_order_takes_the_worlds_serial() {
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok() else { return };
        if !g.has_executable() {
            return;
        }
        crate::org_art::init(&g);
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, gang);
        let Some(&lt) = lts.first() else { return };
        for p in oi::plan_lines(&s.world, lt) {
            s.with_serial(|w, n| oi::cancel(w, gang, lt, p.id, n));
        }
        let heads = |s: &Session| -> Vec<(i32, i16)> {
            let ObjData::T1F(f) = &s.world.obj(lt).data else { return vec![] };
            f.plans_a.iter().map(|p| (sim::plans::world::plan_id(p), p.head.f_04)).collect()
        };
        let mut o = Organiser::new();
        o.lt = Some(lt);
        let mut given = None;
        for k in 0..oi::CARD_KINDS.len() {
            let before = s.world.order_serial;
            s.tick.next_order_id = before.wrapping_sub(100);
            let old: Vec<i32> = heads(&s).iter().map(|h| h.0).collect();
            o.ord.kind = k;
            o.ord_click(&mut s, OrdBtn::Give);
            if let Some(&(_, id)) = heads(&s).iter().find(|h| !old.contains(&h.0)) {
                given = Some((before, id));
                break;
            }
            assert_eq!(s.tick.next_order_id, s.world.order_serial, "kind {k}: the tick's copy follows the World");
        }
        let (before, id) = given.expect("an order given");
        assert_eq!(id, before, "the plan's order id is the card order's serial");
        let after = s.world.order_serial;
        assert!(after.wrapping_sub(before) >= 2, "card order + plan: {before} -> {after}");
        assert_eq!(s.tick.next_order_id, after);
        // the next tick goes on from there
        s.tick();
        assert!(s.world.order_serial >= after, "{after} -> {}", s.world.order_serial);
    }
}

#[cfg(test)]
mod given_target_tests {
    use super::super::cardsel::GridFrom;
    use super::super::targets::cells;
    use super::*;

    /// The end of `Org_jobcard_confirm` 0x5B9C00: which classes' given orders take their tiles out of the visit's grid.
    #[test]
    fn a_given_order_takes_its_tiles_out_of_the_visits_grid_by_class() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        crate::org_art::init(&g);
        crate::names::init(&g);
        let s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for (kind, _) in sim::order_issue::CARD_KINDS {
            let mut o = Organiser::new();
            o.lt = Some(s.world.obj(super::super::player_gang(&s)).child_list("t1f_a")[0]);
            o.card_open(&s, kind, None);
            let Some(sel) = o.ord.sel.as_mut() else { continue };
            let (class, Some(GridFrom::List(n))) = (sel.class, sel.grid_from) else { continue };
            // one tile of the list is selected (a list that is empty in this scenario gets one)
            let t = std::rc::Rc::make_mut(o.targets.as_mut().unwrap());
            sim::plans::gset(&mut t.grids[n], 7, 8);
            sel.sel.data.iter_mut().for_each(|b| *b = 0);
            sim::plans::gset(&mut sel.sel, 7, 8);
            let before = cells(&t.grids[n]).len();
            o.drop_given_tiles();
            let left = cells(&o.targets.as_ref().unwrap().grids[n]).len();
            let leaves = matches!(class, 1 | 4 | 5 | 6 | 8 | 10 | 14 | 15);
            assert_eq!(before - left, usize::from(leaves), "class {class}");
            seen.insert((class, leaves));
        }
        assert!(seen.iter().filter(|c| c.1).count() > 1, "{seen:?}");
    }

    /// Set up business takes its lot from the City Plan window too (0x4ED9B0's mode 6): a press on a block with as many
    /// lots as the business needs selects them, on one with more it opens the Rooftop View there. The press went past
    /// the card, so a lot could be picked on the Rooftop window only.
    #[test]
    fn a_city_plan_press_takes_the_lot_for_set_up_business() {
        use super::super::cardsel::Mode;
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.page = super::super::Page::Lieutenants;
        let mut f = crate::gfx::Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let &(kind, _) = sim::order_issue::CARD_KINDS.iter().find(|&&(k, _)| super::super::reports::card_class(k) == 2).unwrap();
        o.card_open(&s, kind, None);
        o.ord.open = true;
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        // one lot in block (8, 8), two in block (9, 8)
        let c = o.ord.sel.as_mut().unwrap();
        c.mode = Mode::Business(1);
        c.layer1.data.iter_mut().for_each(|b| *b = 0);
        for (x, y) in [(42, 41), (46, 41), (47, 41)] {
            sim::plans::gset(&mut c.layer1, x, y);
        }
        // a legal business: it needs no front
        let b = c.biz.as_mut().unwrap();
        (b.panel.open, b.group, b.ty) = (false, 3, 1);
        let block = crate::plan::BLOCK;
        let v = o.acc.view.as_mut().unwrap();
        (v.sx, v.sy) = (4 * block, 4 * block);
        o.draw(&mut f, &art, &s);
        let v = o.acc.view.unwrap();
        let mut press = |o: &mut Organiser, bx: i32, by: i32, down: i32| {
            let (x, y) = (v.x + bx * block - v.sx + block / 2, v.y + by * block - v.sy + down);
            assert_eq!((o.hit(x, y), o.card_mode()), (Some(super::super::Btn::Acc(super::super::accountant::AccBtn::MapClick)), Mode::Business(1)), "on the map");
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
        };
        press(&mut o, 8, 8, block / 2);
        assert_eq!(cells(&o.ord.sel.as_ref().unwrap().sel), [(42, 41)]);
        assert_eq!(o.right_page(), 2);
        // the row is taken three pixels lower than the mouse (0x4ED9F1)
        o.ord.sel.as_mut().unwrap().sel.data.iter_mut().for_each(|b| *b = 0);
        press(&mut o, 8, 7, block - 3);
        assert_eq!(cells(&o.ord.sel.as_ref().unwrap().sel), [(42, 41)], "three pixels above the block");
        press(&mut o, 9, 8, block / 2);
        assert_eq!(o.right_page(), 4, "the Rooftop View on the block");
    }

    /// A given Set up business order's lots leave every size (0x5BA1E0..0x5BA28B, then 0x5AF9B0).
    #[test]
    fn a_given_set_up_order_leaves_no_larger_lot_over_its_own() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        crate::org_art::init(&g);
        crate::names::init(&g);
        let s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.lt = Some(s.world.obj(super::super::player_gang(&s)).child_list("t1f_a")[0]);
        let &(kind, _) = sim::order_issue::CARD_KINDS.iter().find(|&&(k, _)| super::super::reports::card_class(k) == 2).unwrap();
        o.card_open(&s, kind, None);
        // a block with its eight lots free: three sizes are offered there
        let ring: Vec<(i32, i32)> = (11..14).flat_map(|y| (11..14).map(move |x| (x, y))).filter(|&c| c != (12, 12)).collect();
        let t = std::rc::Rc::make_mut(o.targets.as_mut().unwrap());
        let lots = &mut t.lots;
        for g in [&mut lots.centre, &mut lots.single, &mut lots.three, &mut lots.ring, &mut lots.nine] {
            g.data.iter_mut().for_each(|b| *b = 0);
        }
        for g in [&mut lots.single, &mut lots.three, &mut lots.ring] {
            ring.iter().for_each(|&(x, y)| sim::plans::gset(g, x, y));
        }
        // the row of three at the top is taken
        let sel = o.ord.sel.as_mut().unwrap();
        sel.grid_from = Some(GridFrom::Lot(3));
        sel.sel = t.lots.three.clone();
        sel.sel.data.iter_mut().for_each(|b| *b = 0);
        (11..14).for_each(|x| sim::plans::gset(&mut sel.sel, x, 11));
        o.drop_given_tiles();
        let lots = &o.targets.as_ref().unwrap().lots;
        let left: Vec<_> = ring.iter().copied().filter(|c| c.1 != 11).collect();
        assert_eq!(cells(&lots.single), left);
        assert_eq!(cells(&lots.three), [(11, 13), (12, 13), (13, 13)]);
        assert!(cells(&lots.ring).is_empty(), "eight lots are no longer free");
    }
}
