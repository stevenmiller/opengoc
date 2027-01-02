// SPDX-License-Identifier: GPL-3.0-or-later
//! The job card overlay of order placement (`Org_draw_job_card` 0x4735E0, run 25 piece J; docs/systems/ui.md
//! "Job card overlay"). Replaces the front-end job card (orders.rs) on the Lieutenants page in the book layout.
//!
//! The original draws it after the left page when `+0x2DCC` is set (order placement on, `0x5B1B60(1)`), from the
//! records of member `+0x13E4` (800 set 0x7ACC48). Left pages 3 / 7 / 8 (Lieutenants, Accountant, Lawyer) use the
//! records at `+0x00..`, the other pages the same records 0x104 further (`+0x110..`; their card is `+0x10A` at
//! (76, 76), file 8 #25, and they have no clip):
//!
//! | Off | Record | Zone | State |
//! |----:|--------|-----:|-------|
//! | +0x00 | card background, file 8 #3 at (55, 206) | – | – |
//! | +0x0C | Cancel Order (file 7, 0/5/10) | 187 | `+0x2DB4` |
//! | +0x1A | Priority (1/6/11) | 188 | `+0x2DB5` (flag 2) |
//! | +0x28 | Public / Private (2/7/12) when `+0x2DB6` < 2 | 189 | `+0x2DB6` (flag 4) |
//! | +0x44 | Weekly repeat (93/94/95) when `+0x2DB6` = 2 | 189 | `+0x2DB7` (flag 0x200) |
//! | +0x36 | Wait (3/8/13) | 190 | `+0x2DB8` (flag 0x100) |
//! | +0x52 | Confirm Order (4/9/14) | 191 | `+0x2DB9` (2 until a target is chosen) |
//! | +0x60 | Manpower, file 7 sprite 103 + `+0x2DBA` (men − 1) | 192 | left click +1 below `+0x2E30`, right −1 |
//! | +0x6E / +0x7C | Previous / Next Job Card (47.. / 48..) | 193 / 194 | `+0x2E39` / `+0x2E38` |
//! | +0x8A | Repeat Order (55/54/53), never drawn by 0x4735E0 | 195 | `+0x2E36` |
//! | +0x98 | Edit Order (56/57/58) | 196 | `+0x2E37` |
//! | +0xA6 + 0x14·i | four text rows (77, 225 + 17 i), 204×21, ink 87 | – | texts `+0x2DBC..+0x2DC8` |
//! | +0x06 | clip, file 8 #2 at (47, 193), drawn last | – | – |
//!
//! Two modes (`+0x2E34`): placing a new order (1: Cancel, Priority, Private or Repeat, Wait, Confirm, Manpower) and viewing
//! the lieutenant's job cards (0: Edit, Priority, Private or Repeat, Wait, Manpower, Next, Previous). Press handler 0x5B10E0
//! (toggles Priority / Private or Repeat / Wait at the press), release handler 0x5B1600 (Cancel 0xBB closes 0x5B1B60(0),
//! Confirm 0xBF -> 0x5B8DC0, Previous / Next step `+0x2E3C` and 0x5B3440, Repeat 0xC3 goes to the Reports panel,
//! Edit 0xC4 -> 0x5B5340). Rows of a new order (0x5B1D70 / 0x5B6900): `"%s" %s` (nickname, surname of the
//! lieutenant), the order name (0x5AA9B0 of the class `+0x2DD0`), then the target place (0x5B7AD0: "Free site",
//! a building name, "Go to %s" over rows 2..4, a person's name) and row 4 "Cost $%i" / "Level: ...".
//!
//! Here (run 25 piece J, run 26 piece F): both modes. New order: the target row opens the People / Buildings
//! clipboard (clipboard.rs, the original's target lists; the original also picks on the page's map view) for
//! person and building orders, the City Plan for area orders; row 3 shows the prompt (0x5B6DA0 "Select
//! territory", 0x5B6E90 a location prompt, 0x5B6FB0 a person prompt) until a target is chosen, then the person /
//! building name (vt +0xF8); row 4 the price the target gives (`+0x3144`): Buy premises "Cost $%i" (tile vt +0xE0
//! of the player's gang, 0x5B7AD0), Bribe "With $%i" (person vt +0x64, 0x5B8920). Manpower: left click +1 below
//! the count, right click -1 down to one man (0x5B1600 with the right button, `+0x2DBA` > 0). Viewing mode
//! (0x5B3440): the lieutenant's plans `+0x200` one card at a time (`+0x2E3C`, clamped to the count; no plans =
//! the card closes), Previous / Next step it (0x5B3440: `+0x2E39` = 2 on card 0, `+0x2E38` = 2 on the last, else 0), Edit Order
//! (0x5B5340) turns the shown card into a new-order card for that plan, whose Confirm replaces the plan.
//! Ported elsewhere: the map picks and highlights of 0x5B1B60 / 0x5B1D70 (layers 1 / 4, select modes; cardsel.rs),
//! Adjust protection's level panel `+0x3138` with its arrows (zones 0xC5 / 0xC6, "Level: Zero".."Very high";
//! cardsel.rs, `CardSel::level_step` in bizcard.rs), Set up business's type panel, cost panel `+0x3141` and front
//! panel (bizcard.rs); both panels lie over the right page's map window, drawn over it and hit before it (run 34 Z).
//! Options on a viewed card (run 73 l): Priority / Private or Repeat / Wait toggle at the press there too (0x5B10E0
//! has no `+0x2E34` test). Run 77 h: but the hit test 0x590940 gives a viewed card only Previous / Next / Edit, so in
//! the original the press never sees those zones; Legacy draws them only, the Fan edition keeps the toggles
//! ([`Organiser::card_port_zones`], docs/fan_qol.md item 6). The bytes `+0x2DB5..+0x2DB8` are written only by 0x5B1D70 (a new card: 0 / disabled),
//! 0x5B3440 (the shown plan's flags 2 / 4 / 0x200 / 0x100) and that press, and read only by the draw 0x4735E0, the
//! hit test and Confirm 0x5B8DC0 (the new plan's flags). So the toggle changes no plan: Previous / Next (0x5B3440)
//! show the plan's own flags again, while Edit Order (0x5B5340 leaves the bytes) carries the toggled ones into the
//! new-order card, whose Confirm gives them to the replacing plan.
//! Not ported: the max of 0x5B6AE0.

use super::orders::{target_text, OrdBtn};
use formats::save::objects::person::RouteHead;
use sim::order_issue::Target;
use super::{Btn, Organiser};
use crate::gfx::{Art, Frame};
use crate::org_art;
use crate::org_rec::{self, read, BtnRec, Pair, SprRec, TextRec};
use crate::session::Session;
use sim::order_issue::{self as oi, TargetClass};
use sim::plans::flag;
use sim::world::{ObjId, World};
use std::sync::OnceLock;

/// Member `+0x13E4` (800 set).
pub const MEMBER: u32 = 0x7ACC48;
/// The buttons / rows of the pages other than 3 / 7 / 8 lie this far after the Lieutenants ones.
pub const OTHER_PAGES: u32 = 0x104;

/// The overlay's records (one layout).
pub struct Recs {
    pub bg: Pair<SprRec>,
    /// Lieutenants-page layout only.
    pub clip: Option<Pair<SprRec>>,
    pub cancel: Pair<BtnRec>,
    pub priority: Pair<BtnRec>,
    pub private: Pair<BtnRec>,
    pub wait: Pair<BtnRec>,
    pub repeat: Pair<BtnRec>,
    pub confirm: Pair<BtnRec>,
    pub manpower: Pair<SprRec>,
    /// The same record as a button record: its tooltip 317 "Manpower" (zone 192, help 317).
    pub manpower_btn: Pair<BtnRec>,
    pub prev: Pair<BtnRec>,
    pub next: Pair<BtnRec>,
    pub edit: Pair<BtnRec>,
    pub rows: Vec<Pair<TextRec>>,
}

impl Recs {
    pub fn load(exe: &[u8], base: u32) -> Option<Recs> {
        let b = |o: u32| read(exe, MEMBER, base + o, BtnRec::parse);
        let s = |o: u32| read(exe, MEMBER, base + o, SprRec::parse);
        Some(Recs {
            // Other pages: the card at `+0x10A` and no clip.
            bg: if base == 0 { s(0)? } else { s(6)? },
            clip: if base == 0 { Some(s(6)?) } else { None },
            cancel: b(0xC)?,
            priority: b(0x1A)?,
            private: b(0x28)?,
            wait: b(0x36)?,
            repeat: b(0x44)?,
            confirm: b(0x52)?,
            manpower: s(0x60)?,
            manpower_btn: b(0x60)?,
            prev: b(0x6E)?,
            next: b(0x7C)?,
            edit: b(0x98)?,
            rows: (0..4).map(|i| read(exe, MEMBER, base + 0xA6 + 0x14 * i, TextRec::parse)).collect::<Option<_>>()?,
        })
    }
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

/// The Lieutenants-page layout (`+0x00..`).
pub fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| org_art::exe().and_then(|e| Recs::load(&e, 0))).as_ref()
}

static OTHER: OnceLock<Option<Recs>> = OnceLock::new();

/// The other pages' layout (`+0x104..`, the card `+0x10A` at (76, 76), no clip): 0x4735E0 / 0x590940 use it on
/// every left page but 3 / 7 / 8, so on the map spreads (left page 2 / 4: 0x46FAD0 draws `Org_draw_common_c` after
/// the spread's tool groups, `Organiser_hit_regions` tests 0x590940 there; run 77 f).
pub fn other_recs() -> Option<&'static Recs> {
    OTHER.get_or_init(|| org_art::exe().and_then(|e| Recs::load(&e, OTHER_PAGES))).as_ref()
}

/// The Manpower record's tooltip in the new-order mode (the job card's hit test 0x590940 tests it only then, with
/// 0x62B010): 317 "Manpower" on its sprite, shown centred under the record's sprite (x + w / 2, y + h + 5).
fn manpower_tip(f: &Frame, oa: &org_art::OrgArt, r: &Recs, bx: (i32, i32, i32, i32), ox: i32, oy: i32) {
    let b = if f.small { r.manpower_btn.r640 } else { r.manpower_btn.r800 };
    let (x, y) = if f.small { (b.x, b.y) } else { (ox + b.x, oy + b.y) };
    let (w, h) = oa.sprite(b.b4, u16::from(b.sprite[0])).map_or((0, 0), |s| (i32::from(s.w), i32::from(s.h)));
    org_rec::tip_push(org_rec::RecTip { r: bx, id: b.tip, at: (x + (w >> 1), y + h + 5), help: b.help });
}

/// `+0x2E30` (0x5B6900): the Manpower count, the lieutenant's men (`+0x20`) + 1 (the lieutenant himself), lowered
/// to 0x5B6AE0's cap. Run 49 f2: 0x5B6AE0 maps the card's order type `+0x2DD0` (1..30, jump table 0x5B6C64) to a
/// dword `g_game + 0x1700 + 0x20 * c` ([`CLASS_CRIME`]), crime.txt record c's max-manpower column (records at
/// `+0x16F8`, column `+0x08`, filled by the reader 0x4A5290 through a pointer, hence no writer by displacement);
/// other classes: 9. c inverts [`super::reports::card_class`], so it is `kind` for every card kind. (0x602560's
/// `+0x1AE4..+0x1C64` pointer list is of its own `this`, not the game object.) The draw also stops at the last
/// Manpower sprite.
/// 0x5B6AE0's jump table 0x5B6C64: card class `+0x2DD0` 1..30 -> crime.txt record.
pub const CLASS_CRIME: [u8; 30] =
    [6, 9, 2, 7, 5, 31, 8, 1, 14, 12, 15, 0, 17, 19, 18, 21, 20, 27, 24, 28, 25, 26, 23, 36, 41, 38, 39, 40, 43, 42];

pub fn manpower_max(w: &World, lt: ObjId, kind: u8) -> u8 {
    let lo = w.obj(lt);
    let n = ["hoods", "hoods_a", "hoods_b", "type1c"].iter().map(|x| lo.child_list(x).len()).sum::<usize>() + 1;
    let class = usize::from(super::reports::card_class(kind));
    let c = class.checked_sub(1).and_then(|i| CLASS_CRIME.get(i));
    let cap = c.and_then(|&c| w.tables.crimes.get(usize::from(c))).map_or(9, |c| c.max_manpower);
    (n as i32).min(cap).clamp(1, 255) as u8
}

/// A hood row of `lt`'s squad panel (the Lieutenants page's rows, 0x5E5E70 zones 0x79..0x81).
pub(super) fn squad_row(w: &World, lt: ObjId, p: ObjId) -> bool {
    let o = w.obj(p);
    o.class == sim::world::Class::Hood && o.owner.map(|x| x.0) == Some(lt)
}

/// The four rows of a new order: `"nick" Surname` of the lieutenant, the order name, the target, row 4 empty (the
/// card's selection fills it later: "Cost $%i" / "Level: ...", cardsel.rs).
pub fn rows(s: &Session, lt: ObjId, kind: u8, target: Option<oi::Target>) -> [String; 4] {
    let w = &s.world;
    let mut r: [String; 4] = Default::default();
    r[0] = crate::names::parts(w, lt).map(|(_, n, l)| format!("\"{n}\" {l}")).unwrap_or_default();
    r[1] = super::reports::class_name(super::reports::card_class(kind)).to_string();
    if target.is_some() {
        r[2] = target_text(s, target);
    }
    r
}

pub(super) fn area_label(count: u32) -> String {
    if count == 1 { "1 cell".into() } else { format!("{count} cells") }
}

fn viewed_order_rows(s: &Session, who: ObjId, p: &oi::PlanLine, head: Option<&RouteHead>) -> [String; 4] {
    // 0x5B3F18 -> 0x5B82F0: a confirmed setup names the planned business. The tile's
    // news text can still describe a previous occupant of the lot (public issue #28).
    let mut text = if let (9, Some(h)) = (p.kind, head) {
        let mut text = rows(s, who, p.kind, None);
        text[2] = super::bizcard::type_name(&s.world, i32::from(h.f_49), h.f_48);
        text
    } else {
        rows(s, who, p.kind, plan_target(&s.world, p))
    };
    if text[2].is_empty() && p.area_cells > 0 {
        text[2] = area_label(p.area_cells);
    }
    match p.kind {
        5 => text[3] = super::cardsel::level_row(p.money).unwrap_or_default().into(),
        8 if p.money != 0 => text[3] = format!("${}", p.money),
        15 => {
            let (label, prompt) = super::cardsel::recruit_labels(p.recruit_type);
            text[1] = label.into();
            text[3] = prompt.into();
        }
        _ if p.money > 0 => text[3] = format!("{} ${}", if p.kind == 17 { "With" } else { "Cost" }, p.money),
        _ => {}
    }
    text
}

impl Organiser {
    /// Draws the overlay over the left page (after the rolodex, as 0x46FAD0 calls 0x4735E0 after the page) and
    /// registers its buttons. Returns false without the records (the caller then shows the front-end card).
    /// `spread`: on a map spread (left page 2 / 4, run 77 g) in the other pages' layout ([`other_recs`], the card at
    /// (76, 76) over the map). Only what the card's hit test 0x590940 tests is a button: no background (the card's
    /// sprite is not tested, so on a spread a press on it reaches the map window behind the organiser) and no
    /// target-row pick; the Fan edition keeps those two off the spreads ([`Self::card_port_zones`], run 77 h).
    pub(super) fn jobcard_draw(&mut self, f: &mut Frame, art: &Art, s: &Session, spread: bool) -> bool {
        let (Some(oa), Some(r)) = (org_art::get(), if spread { other_recs() } else { recs() }) else { return false };
        // The card's lieutenant (`+0x13C`) gets the order.
        let Some(lt) = self.lt.or_else(|| self.card_lt(s)) else { return false };
        self.lt = Some(lt);
        if self.ord.view.is_some() {
            return self.view_draw(f, art, s, lt, spread);
        }
        let (ox, oy) = (self.ox, self.oy);
        // the card's map selection (cardsel.rs): its kind, rows and Confirm state `+0x2DB9`
        let sel = self.ord.sel.clone().filter(|_| self.ord.order.is_some());
        let kind = match (&sel, self.ord.order) {
            (Some(_), Some(k)) => k,
            _ => oi::CARD_KINDS[self.ord.kind].0,
        };
        let needs_target = sel.is_some() || oi::target_class(kind) != TargetClass::None;
        let target = if sel.is_some() { None } else { self.ord.picked };
        let chosen = match &sel {
            Some(c) => c.confirm,
            None => !needs_target || target.is_some(),
        };
        let flags = self.ord.flags;
        let bg = org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        let port_zones = self.card_port_zones(spread);
        if port_zones {
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Ord(OrdBtn::Card)));
        }
        let btn = |me: &mut Self, f: &mut Frame, b: Pair<BtnRec>, state: u8, what: Option<OrdBtn>| {
            let bx = org_rec::draw_btn_b4(f, oa, b, state, ox, oy);
            if let Some(w) = what.filter(|_| state != 2) {
                me.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Ord(w)));
            }
        };
        let opt = |bit: u16| oi::OPTIONS.iter().position(|o| o.1 == bit).map(OrdBtn::Option);
        btn(self, f, r.cancel, 0, Some(OrdBtn::Open(false)));
        btn(self, f, r.priority, u8::from(flags & flag::PRIORITY != 0), opt(flag::PRIORITY));
        // 0x5B1D70 opens every card with `+0x2DB6` = `+0x2DB7` = 2 (disabled) and enables one of them by the class:
        // Private (`+0x2DB6`, record `+0x28`, flag 4) on Smash up / Torch / Bomb, Repeat (`+0x2DB7`, record
        // `+0x44`, flag 0x200: the plan stays for the next week) on Collect protection / Guard business / Patrol;
        // 0x4735E0 draws `+0x28` while `+0x2DB6` < 2, else `+0x44` (owner report 2026-11-10 P5: every card offered it)
        match option_rec(kind) {
            OptRec::Private => btn(self, f, r.private, u8::from(flags & flag::PRIVATE != 0), opt(flag::PRIVATE)),
            OptRec::Repeat => btn(self, f, r.repeat, u8::from(flags & flag::REPEAT != 0), opt(flag::REPEAT)),
            OptRec::Off => btn(self, f, r.repeat, 2, None),
        }
        btn(self, f, r.wait, u8::from(flags & flag::WAIT != 0), opt(flag::WAIT));
        btn(self, f, r.confirm, if chosen { 0 } else { 2 }, Some(OrdBtn::Give));
        // (the Recruit card's person type group is drawn by [`Self::recruit_type_draw`], after the map window)
        let max = manpower_max(&s.world, lt, kind);
        let mut men = self.ord.men.clamp(1, max);
        while men > 1 && oa.sprite(r.manpower.r800.file, u16::from(r.manpower.r800.sprite + men - 1)).is_none() {
            men -= 1;
        }
        self.ord.men = men;
        let mb = org_rec::draw_spr(f, oa, r.manpower, men - 1, ox, oy);
        manpower_tip(f, oa, r, mb, ox, oy);
        // 0x5B10E0 case 0xC0: +1 while below the count. At the count a left click does nothing (`Men(0)`); the
        // right click still takes a man off ([`Organiser::right_click`]; run 35 N4: 0x5B1600 with the placement
        // `+0x2DCC` on, on the right button's first frame (latch `DAT_007C5E34`), zone 0xC0, `+0x2DBA` (men - 1) != 0:
        // the click sample 0x602FD0 and `+0x2DBA` - 1).
        let more = men < max && oa.sprite(r.manpower.r800.file, u16::from(r.manpower.r800.sprite + men)).is_some();
        self.buttons.push((mb.0, mb.1, mb.2, mb.3, Btn::Ord(OrdBtn::Men(i32::from(more)))));
        let prev_ink = art.ink.get();
        // row 1: the card's person `+0x2E2C` when it has one (0x5B6900)
        let mut rws = rows(s, self.ord.person.unwrap_or(lt), kind, target);
        rws[3] = self.money_row(kind);
        if let Some(c) = &sel {
            // rows `+0x2DC0` / `+0x2DC4` / `+0x2DC8` as 0x5B7AD0 / 0x5B85F0 set them; "Go to <street>" wraps over
            // rows 1..3 (0x6A3910 by the row record's width)
            for (k, t) in c.rows.iter().enumerate() {
                if let Some(t) = t {
                    rws[k + 1] = t.clone();
                }
            }
            if let Some(g) = &c.go_to {
                wrap_destination(f, art, r, &mut rws, g);
            }
        }
        if self.skill_tips { crate::order_skills::Topic::Order(kind).label(f, r.rows[1], ox, oy); }
        for (i, (rec, t)) in r.rows.iter().zip(rws).enumerate() {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            // The target row opens the clipboard / the City Plan pick; the prompt until a target is chosen.
            if i == 2 && needs_target {
                let t = if t.is_empty() { oi::pick_prompt(kind).unwrap_or_default().to_string() } else { t };
                f.text(art, x, y, &t);
                let (w, h) = if f.small { (rec.r640.w, rec.r640.h) } else { (rec.r800.w, rec.r800.h) };
                if port_zones {
                    self.buttons.push((x, y, w, h, Btn::Ord(OrdBtn::Pick)));
                }
            } else {
                f.text(art, x, y, &t);
            }
        }
        art.ink.set(prev_ink);
        if let Some(c) = r.clip {
            org_rec::draw_spr(f, oa, c, 0, ox, oy);
        }
        // No text answer on the card (run 50 f4): `Org_jobcard_confirm` 0x5B9C00 answers a refused order only by the
        // lieutenant's voice (0x5BBEE0: `Samples\<Male|Female>\Not Enough….wav` by the check code, when no speech
        // plays, [`Self::give_voice`]) and a repeat by the the repeat confirmation box (confirm.rs); a given
        // order shows its card in viewing mode (0x5B3440); an empty target list leaves the clipboard closed
        // (0x50ED00(0)). `ord.msg` stays as the headless scripts' status ([`Organiser::order_message`]).
        true
    }
}

impl Organiser {
    /// 0x471280: the Recruit card's person type group `+0x13C8 + 0x2BA` (800: (410, 290), list 9, file 2, bg #114,
    /// pressed #115 + i; zones 0x2F2..0x2F4, tooltips 306..308 "Recruit Accountants / Lawyers / Hoods"), drawn while
    /// a Recruit order is placed (`+0x2DCC`, `+0x316A`, `+0x2E34`) with the current type `+0x3169` pressed. It lies
    /// on the right page's strip, over the map window: 0x46FAD0 calls 0x471280 after the right page's records and
    /// the map window lies behind the organiser (owner report 2026-11-11 R1: the port drew it with the job card,
    /// before the map window, which covered it; only its tooltips were left).
    pub(super) fn recruit_type_draw(&mut self, f: &mut Frame) {
        let Some(c) = self.ord.sel.as_ref().filter(|c| c.class == 0xB && self.card_sel_active()) else { return };
        let (Some(oa), Some(g)) = (org_art::get(), org_rec::common().and_then(|c| c.recruit_type.as_ref())) else { return };
        const TYPES: [u8; 3] = [0x1A, 0x1B, 0x1D];
        let states = TYPES.map(|t| u8::from(c.recruit == t));
        let boxes = org_rec::draw_group(f, oa, g, &states, self.ox, self.oy);
        for (&(x, y, bw, bh), &t) in boxes.iter().zip(&TYPES) {
            self.buttons.push((x, y, bw, bh, Btn::Ord(OrdBtn::RecruitType(t))));
        }
    }

    /// Row 4 of a new order: the price its target gave (`+0x3144`).
    fn money_row(&self, kind: u8) -> String {
        match kind {
            _ if !self.ord.priced => String::new(),
            6 => format!("Cost ${}", self.ord.money),
            17 => format!("With ${}", self.ord.money),
            _ => String::new(),
        }
    }

    /// The price of the picked target (0x5B7AD0 / 0x5B8920): Buy premises = tile vt +0xE0 of the player's gang
    /// ([`sim::tick::order_business::premises_price`], with the optional GO7 land price), Bribe =
    /// the person's vt +0x64 ([`sim::tick::lawyer_orders::bribe_price`]). A zero price keeps the card's money.
    pub(super) fn price_target(&mut self, s: &mut Session) {
        let (kind, _) = oi::CARD_KINDS[self.ord.kind];
        self.ord.priced = false;
        let v = match (kind, self.ord.picked) {
            (6, Some(Target::Building { x, y, .. })) => sim::tick::order_business::premises_price(&mut s.world, i32::from(x), i32::from(y)),
            (17, Some(Target::Person(p))) => sim::tick::lawyer_orders::bribe_price(&s.world, p, s.player() as u8),
            _ => 0,
        };
        if v != 0 {
            self.ord.money = v;
            self.ord.priced = true;
        }
    }

    /// Opens the job card in viewing mode on the lieutenant's plan `i` (0x5B3440); without plans nothing opens.
    pub(super) fn view_open(&mut self, s: &Session, lt: ObjId, i: usize) {
        let n = oi::plan_lines(&s.world, lt).len();
        self.lt = Some(lt);
        if n == 0 {
            // 0x5B3440 without a plan: 0x5B1B60(0), which does nothing without a card up (`+0x2DCC`) and closes the
            // clipboard with it (0x50ED00(0))
            if self.ord.open {
                self.clip.open = false;
                self.clip.card_pending = false;
            }
            self.ord.open = false;
            self.ord.view = None;
            self.ord.msg = "No orders this week.".into();
            return;
        }
        self.ord.open = true;
        // the index is the organiser's `+0x2E3C` (shared with the accountant's Audit card)
        self.card_index = i.min(n - 1);
        self.ord.view = Some(self.card_index);
        // 0x5B3440 sets the card class `+0x2DD0` by the viewed plan's kind (run 35 N2, bug GU9)
        let p = &oi::plan_lines(&s.world, lt)[self.card_index];
        self.card_class = super::reports::card_class(p.kind);
        // 0x5B3440 case 5: `+0x313C` = the plan's `+0x1C` (its level)
        if self.card_class == 5 {
            self.prot_level = p.money;
        }
        // 0x5B3440: the option bytes from the plan's flags (Priority 2, Wait 0x100, the class's Private 4 / Repeat 0x200)
        self.ord.view_flags = p.flags & (flag::PRIORITY | flag::WAIT | flag::PRIVATE | flag::REPEAT);
        // 0x5B3440: a plan with a person `+0x58` shows the squad panel (0x417780(1) clears the shown hood card's row
        // flag) and, when he is one of its rows, the card is his (0x5B6900(1)); a plan without one leaves the card
        // to 0x5B6900(0): the shown hood card's hood, else the lieutenant. Edit Order keeps it (0x5B5340).
        let k = self.card_index;
        self.ord.person = match sim::plans::world::plan_link(&s.world, lt, "plans_a.+0x58", k) {
            Some(p) => {
                self.show_squad(s);
                Some(p).filter(|&p| squad_row(&s.world, lt, p))
            }
            None => self.shown_hood(s, lt),
        };
        self.ord.sel = None;
        self.ord.edit_of = None;
        self.ord.msg.clear();
        // An open clipboard stays, its search box keeping the keys: with a plan to show 0x5B3440 runs 0x5B1B60(1),
        // which only sets `+0x2DCC`. So after a confirmed order the clipboard is still there on another lieutenant
        // with orders, and Space does not swap the map pages.
        // 0x5B3440: the plan's places as the selection `+0x2DF8`, layer 4 of the map windows
        let t = self.targets_for(s);
        self.ord.view_sel = super::cardsel::plan_head(&s.world, lt, self.card_index)
            .map(|head| super::targets::cells(&super::cardsel::plan_view_sel(&s.world, &t, p, head)))
            .unwrap_or_default();
        // ... and 0x5B79B0: the map window centred on them
        let cells = self.ord.view_sel.clone();
        self.centre_cells(&s.world, &cells);
    }

    /// `Org_lt_select_tab` 0x5EE200 on another lieutenant `lt` -> 0x5B68C0: with the Orders panel on (`+0x1462`) the
    /// job card is shown (`+0x2DCC` = 1). A shown new-order card (`+0x2E34`) becomes his (0x5B6900(0): one man
    /// again, no person: the tab switch cleared the shown hood card); otherwise the card views his plans at the
    /// shared index `+0x2E3C` (0x5B3440(-1, 0); none: the card closes, 0x5B1B60(0)). Owner play-test 2026-11-15 B1 /
    /// B6.
    pub(super) fn lt_card_switch(&mut self, s: &Session, lt: ObjId) {
        if self.rep.panel != super::reports::Panel::Orders && !self.ord.open {
            return;
        }
        if self.ord.open && self.ord.view.is_none() {
            self.ord.men = 1;
            self.ord.person = self.shown_card(s);
        } else {
            self.view_open(s, lt, self.card_index);
        }
    }

    /// `Organiser_set_pages` 0x414BA0 entering left page 3: 0x600EF0 resets the button states `+0x1450..` and puts
    /// Reports on (`+0x1461`), or Orders (`+0x1462`) when the job card is shown (`+0x2DCC`); then, once the page
    /// has been left before (`+0x45A4`), the state saved then (`+0x4588..+0x45A0`: Reports / Orders, the report
    /// tab `+0x14CC`, the gang `+0x14D0`, the order category `+0x14D8` / `+0x14E0`) comes back. The tail
    /// ([`Self::lt_pages_tail`]) runs after.
    pub(super) fn lt_pages_enter(&mut self) {
        self.rep.panel = if self.ord.open { super::reports::Panel::Orders } else { super::reports::Panel::Reports };
        if let Some(r) = &self.lt_saved {
            self.rep = super::reports::RepUi { shrunk: None, ..r.clone() };
        }
        self.pages_call = true;
    }

    /// `Organiser_set_pages` 0x414BA0 entering left page 7 / 8, after the page's reset (0x601020 / 0x6011B0, the
    /// port's `acc_enter` / `law_enter`): once the page has been left before (`+0x45C4` / `+0x45E4`) the saved
    /// Reports / Orders bytes (`+0x45A8` / `+0x45A9`, `+0x45C8` / `+0x45C9`) and the order category (`+0x14D8`,
    /// `+0x14DC`, `+0x14E0`) come back; the report tab `+0x14CC` and the gang `+0x14D0` do not (the reset's stay:
    /// none, or Finances / Most Wanted without the accountant / lawyer). The reset first syncs the disabled state 2
    /// into the saved Orders byte: Orders disabled now stays disabled, Orders saved disabled but enabled now comes
    /// back off. So a saved Orders panel with Orders disabled now leaves neither button on ([`Panel::Off`]).
    /// `orders_ok`: Orders is enabled after the reset.
    pub(super) fn staff_pages_restore(&mut self, saved: Option<&super::reports::RepUi>, orders_ok: bool) {
        use super::reports::Panel;
        let Some(r) = saved else { return };
        self.rep.panel = match r.panel {
            Panel::Orders if orders_ok => Panel::Orders,
            Panel::Reports => Panel::Reports,
            _ => Panel::Off,
        };
        self.rep.cat = r.cat;
    }

    /// The tail of every `Organiser_set_pages` 0x414BA0 call: on left page 3 with a lieutenant shown (slot
    /// `+0x13C`'s `+0x158`), the Orders panel on (`+0x1462` = 1), no job card shown (`+0x2DCC` = 0) and plans
    /// (lieutenant `+0x20C`): `Org_jobcard_view` 0x5B3440(-1, 0), the viewing card on his plan `+0x2E3C`. So coming
    /// back to the Lieutenants page with Orders on shows his plans again (run 74 d; the 0x414BA0 tails for pages 7
    /// / 8 are not ported).
    pub(super) fn lt_pages_tail(&mut self, s: &Session) {
        if !std::mem::take(&mut self.pages_call) {
            return;
        }
        if !matches!(self.page, super::Page::Lieutenants | super::Page::Recruit)
            || self.rep.panel != super::reports::Panel::Orders
            || self.ord.open
        {
            return;
        }
        let Some(lt) = self.card_lt(s) else { return };
        if !oi::plan_lines(&s.world, lt).is_empty() {
            self.view_open(s, lt, self.card_index);
        }
    }

    /// Run 78 e: `Org_lieutenants_left_update` 0x5E6C20, every frame on left page 3: with Orders on (`+0x1462` = 1)
    /// and an order category open (`+0x14E0` != -1) the mode group's Pool item is disabled (`+0x3ADC` = 2) and the
    /// hood list on the right page (5) goes: `Organiser_set_pages(0, 2)` (whose tail views the plans when no card is
    /// shown, [`Self::lt_pages_tail`]). Otherwise a disabled Pool comes back once the gang has pool hoods
    /// (`+0x2644`). The state byte is not touched on the other pages, so the latch holds there.
    pub(super) fn lt_cat_update(&mut self, s: &Session) {
        if !matches!(self.page, super::Page::Lieutenants | super::Page::Recruit) {
            return;
        }
        if self.rep.panel == super::reports::Panel::Orders && self.rep.cat.is_some() {
            self.pool_lock = true;
            if self.page == super::Page::Lieutenants && self.pool_on {
                // as the verbs' own set_pages(0, 2) (reports.rs)
                self.pool_on = false;
                self.set_lt_right(2);
            }
        } else if self.pool_lock {
            let go = s.world.obj(super::player_gang(s));
            if !(go.child_list("hoods_a").is_empty() && go.child_list("hoods_b").is_empty()) {
                self.pool_lock = false;
            }
        }
    }

    /// Previous / Next Job Card.

    pub(super) fn view_step(&mut self, s: &Session, d: i32) {
        let (Some(lt), Some(_)) = (self.lt, self.ord.view) else { return };
        let i = (self.card_index as i32 + d).max(0) as usize;
        self.view_open(s, lt, i);
    }

    /// Edit Order (0x5B5340): the shown plan on a new-order card (kind, target, men, flags, money). The plan leaves
    /// the list at once (`+0x2E44` = its id `+0x68`; single player 0x5BA550 -> 0x5BA630: `Lieutenant_remove_plan`
    /// 0x48FAE0, the plans checked again, a bomb given back), so a card closed without Confirm loses it. Kinds the
    /// card does not offer keep the card in viewing mode (and the plan).
    pub(super) fn view_edit(&mut self, s: &mut Session) {
        let (Some(lt), Some(_)) = (self.lt, self.ord.view) else { return };
        let Some(p) = oi::plan_lines(&s.world, lt).into_iter().nth(self.card_index) else { return };
        if !super::reports::VERB_KINDS.iter().any(|verbs| verbs.contains(&p.kind)) {
            self.ord.msg = "This order cannot be edited here.".into();
            return;
        }
        self.ord.view = None;
        if let Some(k) = oi::CARD_KINDS.iter().position(|&(kind, _)| kind == p.kind) {
            self.ord.kind = k;
        }
        self.ord.men = p.men.max(1);
        // the card's option bytes as they are on the viewed card (0x5B5340 leaves `+0x2DB5..+0x2DB8`)
        self.ord.flags = (p.flags & !(flag::PRIORITY | flag::WAIT | flag::PRIVATE | flag::REPEAT)) | self.ord.view_flags;
        self.ord.money = p.money;
        self.ord.priced = matches!(p.kind, 6 | 17) && p.money != 0;
        self.ord.picked = plan_target(&s.world, &p);
        self.ord.edit_of = Some(p.id);
        let area = self.cancel_given_plan(s, lt, self.card_index, &p);
        self.ord.msg.clear();
        // 0x5B5340: the new-order card of the plan's class with its target as the selection (cardsel.rs)
        self.card_open(s, p.kind, Some(&p));
        self.card_restore(s, &p, area.as_ref());
    }

    /// Viewing mode (`+0x2E34` = 0): Edit, Priority, Private or Repeat, Wait, Manpower, Next, Previous, the rows of
    /// the shown plan.
    fn view_draw(&mut self, f: &mut Frame, art: &Art, s: &Session, lt: ObjId, spread: bool) -> bool {
        let (Some(oa), Some(r)) = (org_art::get(), if spread { other_recs() } else { recs() }) else { return false };
        let plans = oi::plan_lines(&s.world, lt);
        let Some(i) = self.ord.view.map(|_| self.card_index.min(plans.len().saturating_sub(1))) else { return false };
        let Some(p) = plans.get(i) else {
            self.ord.open = false;
            self.ord.view = None;
            return false;
        };
        self.ord.view = Some(i);
        let (ox, oy) = (self.ox, self.oy);
        let bg = org_rec::draw_spr(f, oa, r.bg, 0, ox, oy);
        let port_zones = self.card_port_zones(spread);
        if port_zones {
            self.buttons.push((bg.0, bg.1, bg.2, bg.3, Btn::Ord(OrdBtn::Card)));
        }
        let btn = |me: &mut Self, f: &mut Frame, b: Pair<BtnRec>, state: u8, what: Option<OrdBtn>| {
            let bx = org_rec::draw_btn_b4(f, oa, b, state, ox, oy);
            if let Some(w) = what.filter(|_| state != 2) {
                me.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Ord(w)));
            }
        };
        btn(self, f, r.edit, 0, Some(OrdBtn::Edit));
        // the card's option bytes (`+0x2DB5..+0x2DB8`, filled from the plan by 0x5B3440). The viewing card's hit test
        // 0x590940 tests only Previous / Next / Edit (`+0x13E4 + 0x6E / 0x7C / 0x98` on left pages 3 / 7 / 8, `+0x172 /
        // +0x180 / +0x19C` on the others) and no other record of the exe has the zones 0xBC..0xBE (run 77 h), so the
        // press 0x5B10E0's toggles never run on a viewed card: the option records are drawn only and a press there
        // goes on to the page under the card. The Fan edition keeps run 73 l's toggles (not on the spreads).
        let vf = self.ord.view_flags;
        let opt = |bit: u16| if port_zones { oi::OPTIONS.iter().position(|o| o.1 == bit).map(OrdBtn::Option) } else { None };
        btn(self, f, r.priority, u8::from(vf & flag::PRIORITY != 0), opt(flag::PRIORITY));
        // 0x5B3440: `+0x2DB6` / `+0x2DB7` = 2, then the plan's bit for the classes that have the option
        match option_rec(p.kind) {
            OptRec::Private => btn(self, f, r.private, u8::from(vf & flag::PRIVATE != 0), opt(flag::PRIVATE)),
            OptRec::Repeat => btn(self, f, r.repeat, u8::from(vf & flag::REPEAT != 0), opt(flag::REPEAT)),
            OptRec::Off => btn(self, f, r.repeat, 2, None),
        }
        btn(self, f, r.wait, u8::from(vf & flag::WAIT != 0), opt(flag::WAIT));
        let mut men = p.men.max(1);
        while men > 1 && oa.sprite(r.manpower.r800.file, u16::from(r.manpower.r800.sprite + men - 1)).is_none() {
            men -= 1;
        }
        org_rec::draw_spr(f, oa, r.manpower, men - 1, ox, oy);
        btn(self, f, r.next, if i + 1 >= plans.len() { 2 } else { 0 }, Some(OrdBtn::View(1)));
        btn(self, f, r.prev, if i == 0 { 2 } else { 0 }, Some(OrdBtn::View(-1)));
        let head = super::cardsel::plan_head(&s.world, lt, i);
        let mut rws = viewed_order_rows(s, self.ord.person.unwrap_or(lt), p, head);
        if matches!(p.kind, 0 | 0x1E) && matches!(plan_target(&s.world, p), Some(Target::Building { kind: 0, .. })) {
            let text = format!("{} {}", rws[1], rws[2]);
            wrap_destination(f, art, r, &mut rws, &text);
        }
        let prev_ink = art.ink.get();
        if self.skill_tips { crate::order_skills::Topic::Order(p.kind).label(f, r.rows[1], ox, oy); }
        for (rec, t) in r.rows.iter().zip(rws) {
            art.ink.set(Some(oa.ink(rec.r800.ink[0].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &t);
        }
        art.ink.set(prev_ink);
        if let Some(c) = r.clip {
            org_rec::draw_spr(f, oa, c, 0, ox, oy);
        }
        // (no text answer, as on the new-order card above)
        true
    }

    /// The port's own zones on a job card (the lieutenant's, the Audit and the lawyer's card): the card's background,
    /// its target row (the clipboard / City Plan pick again) and a viewed card's option toggles. The card's hit test
    /// 0x590940 tests none of them on any page (only the buttons, Manpower and the level / cost panels; a viewed card
    /// only Previous / Next / Edit), so in the original a press there goes on to the page's other hit tests
    /// (`Organiser_hit_regions`: on left page 3 the clipboard 0x5903D0, the business panel 0x590D40, the page 0x58F810,
    /// ...; on the spreads the map window behind, run 77 g). Run 77 h: Legacy registers them nowhere; the Fan edition
    /// keeps them on left pages 3 / 7 / 8 as conveniences (docs/fan_qol.md).
    pub(super) fn card_port_zones(&self, spread: bool) -> bool {
        self.fan && !spread
    }

    /// Right click (0x5B1600 with the right button): Manpower -1 on a new order, down to one man. True when the
    /// click hit the Manpower button.
    pub fn right_click(&mut self, x: i32, y: i32) -> bool {
        match self.mouse_hit(x, y) {
            Some(Btn::Ord(OrdBtn::Men(_))) if self.ord.open && self.ord.view.is_none() => {
                self.ord.men = self.ord.men.saturating_sub(1).max(1);
                true
            }
            _ => false,
        }
    }
}

/// The target of a plan: its person, else the building at its place (`pos +0x14`, x >= 0), else none (area).
pub(super) fn plan_target(w: &World, p: &oi::PlanLine) -> Option<Target> {
    if let Some(t) = p.target {
        return Some(Target::Person(t));
    }
    if p.x < 0 || p.area_cells > 0 {
        return None;
    }
    // a byte position (run 81 g: u16 on a Fan large city)
    let large = w.map_size().is_large();
    let fit = |v| if large { u16::try_from(v).ok() } else { u8::try_from(v).ok().map(u16::from) };
    let (x, y) = (fit(p.x)?, fit(p.y)?);
    let c = &w.game.city;
    // `Map_tile_at` (run 34 AC: by the block's tile order, not the tiles' position bytes)
    let kind = c.blocks.get((usize::from(y) / 5) * c.blocks_w as usize + usize::from(x) / 5)?.tiles.get(usize::from(y % 5) * 5 + usize::from(x % 5))?.kind;
    Some(Target::Building { x, y, kind })
}

fn wrap_destination(f: &Frame, art: &Art, r: &Recs, rows: &mut [String; 4], text: &str) {
    let width = if f.small { r.rows[1].r640.w } else { r.rows[1].r800.w };
    let mut lines = wrap_text(art, text, width).into_iter();
    for row in &mut rows[1..] {
        *row = lines.next().unwrap_or_default();
    }
}

/// 0x6A3910: the text broken into lines no wider than `width` (at spaces; a word wider than the line stands alone).
fn wrap_text(art: &Art, text: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && Frame::text_width(art, &cand) > width {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The option record of a card (`Org_jobcard_open` 0x5B1D70 by the class `+0x2DD0`, [`super::reports::card_class`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OptRec {
    /// `+0x2DB6` = 0: the Private record `+0x28` (flag 4), classes 0x12 / 0x14 / 0x15 (Smash up, Torch, Bomb).
    Private,
    /// `+0x2DB7` = 0: the Repeat record `+0x44` (flag 0x200, the plan repeats every week), classes 4 / 8 /
    /// 9 (Collect protection, Guard business, Patrol).
    Repeat,
    /// Both 2: the Repeat record, disabled.
    Off,
}

pub(super) fn option_rec(kind: u8) -> OptRec {
    match super::reports::card_class(kind) {
        0x12 | 0x14 | 0x15 => OptRec::Private,
        4 | 8 | 9 => OptRec::Repeat,
        _ => OptRec::Off,
    }
}

/// The option bits a card of `kind` can give (0x5B8DC0 sets bit 4 / 0x200 only from an enabled `+0x2DB6` /
/// `+0x2DB7` = 1; Priority and Wait are on every card).
pub(super) fn allowed_flags(kind: u8) -> u16 {
    flag::PRIORITY
        | flag::WAIT
        | match option_rec(kind) {
            OptRec::Private => flag::PRIVATE,
            OptRec::Repeat => flag::REPEAT,
            OptRec::Off => 0,
        }
}

/// `0x5BBEE0` (code, female): the job card's failed give answers with a speech sample `Samples\Male|Female\<name>.wav`
/// (only while the previous one is done, organiser `+0x33EC` = −1; main.rs / audio.rs): −1 NotEnoughTime,
/// −2 NotEnoughPeople, −3 / −5 NotEnoughCars, −6 NotEnoughBombs, −7 NotEnoughMoney, −8 NotEnoughLand,
/// −10 OnlyThisMuch, −11 CrimesPending, −12 NotEnoughGuns; other codes (0, −4, −9) none. There is no text.
pub fn give_sample(code: i32) -> Option<&'static str> {
    Some(match code {
        -1 => "NotEnoughTime",
        -2 => "NotEnoughPeople",
        -3 | -5 => "NotEnoughCars",
        -6 => "NotEnoughBombs",
        -7 => "NotEnoughMoney",
        -8 => "NotEnoughLand",
        -10 => "OnlyThisMuch",
        -11 => "CrimesPending",
        -12 => "NotEnoughGuns",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_area_uses_singular_only_for_one() {
        assert_eq!(area_label(1), "1 cell");
        assert_eq!(area_label(2), "2 cells");
    }

    /// Owner report 2026-11-10 P5: 0x5B1D70 enables Private (`+0x2DB6`) only on Smash up / Torch / Bomb and
    /// Repeat (`+0x2DB7`) only on Collect protection / Guard business / Patrol.
    #[test]
    fn option_records_by_class() {
        use sim::orders::OrderType as T;
        assert_eq!(oi::OPTIONS[1], ("Private", 4));
        assert_eq!(oi::OPTIONS[3], ("Repeat weekly", 0x200));
        for k in [T::SmashUp, T::Torch, T::Bomb] {
            assert_eq!(allowed_flags(k as u8) & (4 | 0x200), 4);
            assert_eq!(option_rec(k as u8), OptRec::Private, "{k:?}");
        }
        for k in [T::CollectProtection, T::GuardBusiness, T::Patrol] {
            assert_eq!(allowed_flags(k as u8) & (4 | 0x200), 0x200);
            assert_eq!(option_rec(k as u8), OptRec::Repeat, "{k:?}");
        }
        for k in [T::Extort, T::Recruit, T::Intimidate, T::Explore, T::Kill, T::Bribe, T::Goto] {
            assert_eq!(option_rec(k as u8), OptRec::Off, "{k:?}");
            assert_eq!(allowed_flags(k as u8) & (flag::REPEAT | flag::PRIVATE), 0);
        }
    }

    fn scene2_orders() -> (Session, Organiser, ObjId) {
        let game = formats::test_game_dir().expect("select an installed game");
        // Editing consults the organiser records even without a draw. Initialise first so
        // the process-wide executable and record caches don't remember a missing install.
        org_art::init(&game);
        assert!(recs().is_some(), "missing job card records");
        crate::names::init(&game);
        let s = Session::new_game(&game, "Scene2.dat").expect("load Scene2");
        let lt = s.world.obj(super::super::player_gang(&s)).child_list("t1f_a")[0];
        let mut o = Organiser::new();
        o.lt = Some(lt);
        (s, o, lt)
    }

    /// After a Bribe order given from the clipboard, a lieutenant with orders leaves the clipboard open with the keys in
    /// its search box (0x5B3440 with a plan runs 0x5B1B60(1)); one without orders closes it (0x5B1B60(0)). Measured in
    /// the original: Space did not swap the map pages after eight such orders.
    #[test]
    fn clipboard_stays_open_on_a_lieutenant_with_orders() {
        if formats::test_game_dir().is_none() {
            return;
        }
        let (mut s, mut o, lt) = scene2_orders();
        let g = super::super::player_gang(&s);
        for p in oi::plan_lines(&s.world, lt) {
            oi::cancel(&mut s.world, g, lt, p.id, &mut s.tick.next_order_id);
        }
        let card = sim::plans::world::OrderCard::new(7);
        let (index, ..) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        o.clip.open(&s, None, 0);
        assert!(o.clip.open && o.edit_focus(), "the clipboard opens with the keys");
        o.view_open(&s, lt, index);
        assert!(o.ord.open && o.ord.view == Some(index));
        assert!(o.clip.open && o.edit_focus(), "his order leaves the clipboard and its search box");
        assert!(o.keys_box_open() && o.clip_char(' '), "Space goes to the clipboard, not the map");
        let id = oi::plan_lines(&s.world, lt)[index].id;
        oi::cancel(&mut s.world, g, lt, id, &mut s.tick.next_order_id);
        o.view_open(&s, lt, 0);
        assert!(!o.ord.open && !o.clip.open && !o.edit_focus(), "without orders both close");
        // without a card up the close does nothing
        o.clip.open(&s, None, 0);
        o.view_open(&s, lt, 0);
        assert!(o.clip.open);
    }

    /// The page tabs and an open clipboard, as measured in the original from every page to every page: it stays open
    /// with the keys in its search box, on the shown page's own tab too; leaving the Gangs page closes it.
    #[test]
    fn page_tabs_leave_the_clipboard_open() {
        use super::super::{Btn, Page, NAV};
        if formats::test_game_dir().is_none() {
            return;
        }
        let (mut s, mut o, _) = scene2_orders();
        let tab = |p: Page| Btn::Nav(NAV.iter().position(|n| *n == Some(p)).unwrap() as u8);
        o.fire(&mut s, tab(Page::Accountant), None, 0, 0);
        o.fire(&mut s, tab(Page::Lieutenants), None, 0, 0);
        o.clip.open(&s, None, 0);
        for p in [Page::Lieutenants, Page::Accountant, Page::Accountant, Page::News, Page::Graphs, Page::Lawyer, Page::Lawyer, Page::Lieutenants] {
            o.fire(&mut s, tab(p), None, 0, 0);
            assert_eq!(o.page, p);
            assert!(o.clip.open && o.edit_focus(), "{p:?}");
        }
        assert!(o.clip_drop_focus());
        o.hot_key(&mut s, 0x71, false, false);
        assert_eq!(o.page, Page::Accountant, "F2");
        assert!(o.clip.open && !o.edit_focus(), "the tab does not restore dropped focus");
        o.fire(&mut s, tab(Page::Lieutenants), None, 0, 0);
        o.ord_open_kind(&s, 7);
        o.clip.open(&s, None, 0);
        assert!(o.ord.open && o.clip.open);
        o.fire(&mut s, tab(Page::Accountant), None, 0, 0);
        assert!(!o.ord.open && !o.clip.open, "the clipboard closes with the card");
        o.fire(&mut s, tab(Page::Gangs), None, 0, 0);
        o.clip.open(&s, None, 0);
        o.fire(&mut s, tab(Page::Gangs), None, 0, 0);
        assert!(o.clip.open, "the current Gangs tab is not a departure");
        o.fire(&mut s, tab(Page::Lieutenants), None, 0, 0);
        assert!(!o.clip.open && !o.edit_focus(), "leaving the Gangs page");
    }

    #[test]
    #[ignore = "requires an installed game"]
    fn edit_book_orders_uses_the_lieutenants_verbs() {
        let (mut s, mut o, lt) = scene2_orders();
        let mut refused = Vec::new();
        for kind in [5, 8, 0x17, 0x1F] {
            let card = sim::plans::world::OrderCard::new(kind);
            let (index, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
            o.view_open(&s, lt, index);
            o.ord_click(&mut s, OrdBtn::Edit);
            if o.ord.view.is_some() {
                refused.push(kind);
            } else {
                assert_eq!(o.ord.order, Some(kind));
                assert!(oi::plan_lines(&s.world, lt).is_empty(), "the old plan is removed on Edit");
            }
        }
        assert!(refused.is_empty(), "Edit refused order kinds {refused:?}");
    }

    #[test]
    #[ignore = "requires an installed game"]
    fn edit_book_orders_retains_the_recruit_type_and_search_area() {
        let (mut s, mut o, lt) = scene2_orders();
        let targets = o.targets_for(&s);
        for (ty, list) in [(0x1A, 0x10), (0x1B, 0x11), (0x1D, 0xF)] {
            let mut card = sim::plans::world::OrderCard::new(15);
            card.f_24 = ty;
            let mut area = sim::plans::grid(sim::plans::TILES.0, sim::plans::TILES.1);
            let (x, y) = super::super::targets::cells(&targets.grids[list])[0];
            sim::plans::gset(&mut area, x, y);
            super::super::law_card::grow_buildings(&s.world, &mut area);
            sim::plans::world::keep_anchor_tiles(&s.world, &mut area);
            card.area = Some(area);
            let (index, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
            o.view_open(&s, lt, index);
            o.ord_click(&mut s, OrdBtn::Edit);
            let sel = o.ord.sel.as_ref().expect("editable Recruit card");
            assert_eq!((sel.recruit, sel.list), (ty, Some(list)));
            assert_eq!(sel.layer1, targets.grids[list]);
            assert!(sel.confirm, "recruit {ty:#x} at ({x}, {y})");
            o.ord_click(&mut s, OrdBtn::Give);
            let sim::world::ObjData::T1F(l) = &s.world.obj(lt).data else { unreachable!() };
            let head = &l.plans_a[index].head;
            assert_eq!(head.f_24, ty);
            assert_eq!(Some(&head.grid_28), card.area.as_ref());
        }
    }

    #[test]
    #[ignore = "requires an installed game"]
    fn edit_book_orders_retains_the_protection_level() {
        let (mut s, mut o, lt) = scene2_orders();
        let targets = o.targets_for(&s);
        let (x, y) = super::super::targets::cells(&targets.grids[0x16])[0];
        let mut card = sim::plans::world::OrderCard::new(5);
        card.money = 3;
        let mut area = sim::plans::grid(sim::plans::BLOCKS.0, sim::plans::BLOCKS.1);
        sim::plans::gset(&mut area, x / 5, y / 5);
        card.area = Some(area);
        let (index, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        o.view_open(&s, lt, index);
        o.ord_click(&mut s, OrdBtn::Edit);
        let sel = o.ord.sel.as_mut().expect("editable Adjust protection card");
        assert_eq!(sel.level, 3);
        sel.level_step(-1);
        o.ord_click(&mut s, OrdBtn::Give);
        let line = &oi::plan_lines(&s.world, lt)[index];
        assert_eq!((line.kind, line.money, line.area_cells), (5, 2, 1));
    }

    #[test]
    #[ignore = "requires an installed game"]
    fn edit_book_orders_view_shows_the_saved_settings() {
        let (mut s, mut o, lt) = scene2_orders();
        let mut card = sim::plans::world::OrderCard::new(8);
        let recipient = o.targets_for(&s).lists[0xC][0];
        card.target = Some(recipient);
        card.money = 1234;
        let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        let donation = viewed_order_rows(&s, lt, &oi::plan_lines(&s.world, lt)[i], None);

        let mut card = sim::plans::world::OrderCard::new(15);
        card.f_24 = 0x1B;
        let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        let recruit = viewed_order_rows(&s, lt, &oi::plan_lines(&s.world, lt)[i], None);

        let mut card = sim::plans::world::OrderCard::new(5);
        card.money = 0;
        let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        let protection = viewed_order_rows(&s, lt, &oi::plan_lines(&s.world, lt)[i], None);
        assert_eq!(
            (donation[2].as_str(), donation[3].as_str(), recruit[1].as_str(), protection[3].as_str()),
            (target_text(&s, Some(Target::Person(recipient))).as_str(), "$1234", formats::tables::ui_text::exe(0x7A42E0), super::super::cardsel::level_text(0)),
        );
    }

    #[test]
    #[ignore = "requires an installed game"]
    fn edit_book_orders_keeps_quotes_until_a_new_target_is_picked() {
        let (mut s, mut o, lt) = scene2_orders();
        let targets = o.targets_for(&s);
        let mut amounts = Vec::new();
        for (kind, list, quote) in [(6, 4, 1234), (17, 0xD, 1234), (8, 0xC, 0)] {
            let mut card = sim::plans::world::OrderCard::new(kind);
            let (x, y) = super::super::targets::cells(&targets.grids[list])[0];
            card.money = quote;
            if kind == 6 {
                card.pos = sim::behaviour::Pos { x: x as i16, y: y as i16, sx: 48, sy: 48 };
            } else {
                card.target = Some(targets.lists[list][0]);
            }
            let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
            o.view_open(&s, lt, i);
            o.ord_click(&mut s, OrdBtn::Edit);
            if let Some(sel) = &mut o.ord.sel {
                amounts.push((kind, sel.price));
                if let Some(target) = card.target {
                    sel.set_person(&mut s, Some(target));
                } else {
                    sel.changed(&mut s);
                }
                assert_ne!(sel.price, quote, "a new pick obtains the current quote for order {kind}");
            }
        }
        assert_eq!(amounts, [(6, 1234), (17, 1234), (8, 0)]);
    }

    /// 0x5B1D70 does not clear the job card's price `+0x3144`: a Buy premises card opened after another card keeps
    /// that card's price until its own pick sets one, as the emulated original showed (a second Buy premises card
    /// still holding the first card's quote before any pick). Editing a plan still restores the plan's quote.
    #[test]
    #[ignore = "requires an installed game"]
    fn new_job_card_keeps_the_previous_price_until_a_pick() {
        let (mut s, mut o, _lt) = scene2_orders();
        let targets = o.targets_for(&s);
        // first Buy premises card: pick its first target so it obtains a quote
        o.card_open(&s, 6, None);
        let (x, y) = super::super::targets::cells(&targets.grids[4])[0];
        let first = {
            let sel = o.ord.sel.as_mut().expect("Buy premises card");
            assert_eq!(sel.price, 0, "the first card of a visit starts from the organiser's initial price");
            assert!(sel.roof_press(&s.world, x, y), "the pick selects the target");
            sel.changed(&mut s);
            sel.price
        };
        assert_ne!(first, 0, "the pick gives a quote");
        o.keep_card_fields();
        // the card closes, then a new Buy premises card opens: the price is still the last card's
        o.ord.sel = None;
        o.card_open(&s, 6, None);
        assert_eq!(o.ord.sel.as_ref().unwrap().price, first);
        // and stays until the new card's own pick changes it
        o.keep_card_fields();
        assert_eq!(o.card_price, first);
    }

    /// 0x5B1D70 writes the recruit person type `+0x3169` only for a Recruit card: a Buy premises card opened after a
    /// Recruit card still holds the Recruit card's type (emulated original, bot game 8106: 0x1D on the Buy card).
    #[test]
    #[ignore = "requires an installed game"]
    fn a_card_after_a_recruit_card_keeps_its_person_type() {
        let (s, mut o, _lt) = scene2_orders();
        o.card_open(&s, 6, None);
        assert_eq!(o.ord.sel.as_ref().unwrap().recruit, 0, "the first card of a visit");
        let recruit_kind = oi::CARD_KINDS.iter().map(|&(k, _)| k).find(|&k| super::super::reports::card_class(k) == 0xB).expect("a Recruit order");
        o.card_open(&s, recruit_kind, None);
        assert_eq!(o.ord.sel.as_ref().unwrap().recruit, 0x1D);
        o.keep_card_fields();
        o.ord.sel = None;
        o.card_open(&s, 6, None);
        assert_eq!(o.ord.sel.as_ref().unwrap().recruit, 0x1D, "the Buy premises card keeps the Recruit card's type");
    }

    /// A second press edits an unconfirmed area; cancelling a confirmed order releases it.
    /// An optional external planning save exercises the same controls without writing it.
    #[test]
    #[ignore = "requires an installed game; D15_SAVE optionally selects a private planning save"]
    fn planning_area_selection_can_be_revised_and_reused() {
        use sim::plans::{gbit, gcount};
        let g = formats::test_game_dir().expect("copied installation");
        org_art::init(&g);
        crate::names::init(&g);
        crate::portrait::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        let mut f = crate::gfx::Frame::new(800, 600);
        for kind in [0x12, 1, 0xC, 7, 5] {
            let mut s = match std::env::var("D15_SAVE") {
                Ok(file) => Session::load(&g, &file).unwrap(),
                Err(_) => scene2_orders().0,
            };
            let mut o = Organiser::new();
            o.draw(&mut f, &art, &s);
            let lt = o.card_lt(&s).expect("a team leader for the replay");
            o.ord_open_kind(&s, kind);
            o.card_open(&s, kind, None);
            o.set_right(2);
            let c = o.ord.sel.as_mut().unwrap();
            c.sel.data.fill(0);
            let pos = &s.world.obj(lt).data.entity().unwrap().pos;
            let (tx, ty) = c.layer1_cells().into_iter().min_by_key(|&(x, y)| (x - i32::from(pos.x)).abs() + (y - i32::from(pos.y)).abs()).unwrap();
            o.draw(&mut f, &art, &s);
            let mut v = o.acc.view.expect("planner map view");
            v.centre(tx / 5 * crate::plan::BLOCK + 16, ty / 5 * crate::plan::BLOCK + 16, &s.world);
            o.acc.view = Some(v);
            o.draw(&mut f, &art, &s);
            let v = o.acc.view.unwrap();
            let (x, y) = (v.x + tx / 5 * crate::plan::BLOCK - v.sx + 16, v.y + ty / 5 * crate::plan::BLOCK - v.sy + 16);
            for selected in [true, false, true] {
                if o.card_mode().drags() {
                    o.click(&mut s, x, y);
                    o.release(&mut s, x, y);
                } else {
                    // A block with several buildings opens the Rooftop picker.
                    assert!(o.card_roof_press(&mut s, tx, ty));
                }
                let c = o.ord.sel.as_ref().unwrap();
                assert_eq!(gbit(&c.sel, tx, ty), selected, "kind {kind}: second press must remove the area");
                assert_eq!(gcount(&c.sel) != 0, selected);
                eprintln!("selection kind={kind} selected={selected}");
                o.draw(&mut f, &art, &s);
            }
            let before: Vec<_> = oi::plan_lines(&s.world, lt).iter().map(|p| p.id).collect();
            o.ord_click(&mut s, OrdBtn::Give);
            if oi::plan_lines(&s.world, lt).len() == before.len() && o.ord.sel.as_ref().is_some_and(|c| c.confirm) {
                // The original offers a smaller area when the full block will not fit.
                o.ord_click(&mut s, OrdBtn::Give);
            }
            let after = oi::plan_lines(&s.world, lt);
            assert_eq!(after.len(), before.len() + 1, "kind {kind}: {}", o.ord.msg);
            let id = after.iter().find(|p| !before.contains(&p.id)).unwrap().id;
            o.ord_click(&mut s, OrdBtn::Cancel(id));
            o.card_open(&s, kind, None);
            assert!(gbit(&o.ord.sel.as_ref().unwrap().layer1, tx, ty), "kind {kind}: cancelled area is available");
            eprintln!("cancel kind={kind} restored=true");
        }
    }

    /// Public issue #18: the booked area is unavailable, then Edit removes the plan
    /// and Cancel closes the replacement. Check the next card and a fresh visit.
    #[test]
    #[ignore = "requires an installed game"]
    fn cancelled_order_targets() {
        use sim::plans::gbit;
        let (mut s, _, lt) = scene2_orders();
        for kind in GRID_KINDS {
            let class = super::super::reports::card_class(kind);
            let mut o = grid_visit(&s, lt, kind);
            let picked = grid_give(&mut o, &mut s, kind, 1, None);
            assert_eq!(grid_offered(&mut o, &mut s, kind, &picked), 0);
            o.view_open(&s, lt, 0);
            o.ord_click(&mut s, OrdBtn::Edit);
            if class != 2 { // Set up business waits for a new type before showing lots.
                let edit = o.ord.sel.as_ref().unwrap();
                assert!(picked.iter().all(|&(x, y)| gbit(&edit.layer1, x, y)), "Edit: class {class}");
            }
            o.ord_click(&mut s, OrdBtn::Open(false));
            assert!(oi::plan_lines(&s.world, lt).is_empty());
            assert_eq!(grid_offered(&mut o, &mut s, kind, &picked), picked.len());
            assert_eq!(grid_offered(&mut grid_visit(&s, lt, kind), &mut s, kind, &picked), picked.len());
        }
    }

    /// The view shows the confirmed selection. Edit gives the same blocks back to the map tool;
    /// removing one and confirming must change the saved order, not just the highlight.
    #[test]
    #[ignore = "requires an installed game"]
    fn edit_confirmed_extortion_removes_one_block() {
        let (mut s, mut o, lt) = scene2_orders();
        o.ord_open_kind(&s, 0x12);
        o.card_open(&s, 0x12, None);
        let c = o.ord.sel.as_mut().unwrap();
        let tiles = c.layer1_cells();
        let a = tiles[0];
        let block = |(x, y): (i32, i32)| (x / 5, y / 5);
        let b = *tiles.iter().find(|&&t| block(t) != block(a)).unwrap();
        for (x, y) in [block(a), block(b)] {
            assert!(c.plan_release(&s.world, x, y, x, y));
        }
        c.changed(&mut s);
        o.ord_click(&mut s, OrdBtn::Give);
        assert!(o.ord.view.is_some());
        let blocks = |s: &Session| {
            let grid = &super::super::cardsel::plan_head(&s.world, lt, 0).unwrap().grid_28;
            super::super::targets::cells(grid).into_iter().map(block).collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(blocks(&s), [block(a), block(b)].into());
        o.ord_click(&mut s, OrdBtn::Edit);
        let c = o.ord.sel.as_mut().unwrap();
        let (x, y) = block(a);
        assert!(c.plan_release(&s.world, x, y, x, y));
        c.changed(&mut s);
        o.ord_click(&mut s, OrdBtn::Give);
        assert_eq!(oi::plan_lines(&s.world, lt).len(), 1);
        assert_eq!(blocks(&s), [block(b)].into());
    }

    /// The orders of public issue #25's checks: the nine card classes with a target grid (0x5BA630 / 0x687E10).
    const GRID_KINDS: [u8; 9] = [0x12, 6, 7, 5, 0x1F, 1, 0xC, 0x13, 9];

    /// A visit for `cancelled_order_targets` and `automatic_cancels_release_targets`. The scenario has no export
    /// targets or spare single lots: both get the same synthetic warehouse list and three-lot site.
    fn grid_visit(s: &Session, lt: ObjId, kind: u8) -> Organiser {
        use sim::plans::gset;
        let class = super::super::reports::card_class(kind);
        let mut o = Organiser::new();
        o.lt = Some(lt);
        o.targets_for(s);
        let t = std::rc::Rc::make_mut(o.targets.as_mut().unwrap());
        if class == 6 {
            t.grids[0x18] = t.grids[9].clone();
        } else if class == 2 {
            for x in 11..14 {
                gset(&mut t.lots.single, x, 11);
                gset(&mut t.lots.three, x, 11);
            }
            t.lots.sizes = t.lots.compute_max_size();
        }
        o
    }

    /// Public issue #28: after Confirm the card names the plan, not the previous occupant of the lot.
    #[test]
    #[ignore = "requires an installed game"]
    fn confirmed_setup_shows_the_picked_business() {
        use super::super::bizcard::BizBtn;
        let (mut s, _, lt) = scene2_orders();
        let mut o = grid_visit(&s, lt, 9);
        o.ord_open_kind(&s, 9);
        o.card_open(&s, 9, None);
        let panel = &o.ord.sel.as_ref().unwrap().biz.as_ref().unwrap().panel;
        let (row, entry) = panel.list().iter().enumerate().skip(1).find(|(_, e)| e.size == 1).unwrap();
        let expected = entry.clone();
        o.biz_click(&mut s, BizBtn::Row(row as u8));
        let (x, y) = o.ord.sel.as_ref().unwrap().layer1_cells()[0];
        assert!(o.card_roof_press(&mut s, x, y));
        o.ord_click(&mut s, OrdBtn::Give);
        let i = o.ord.view.expect("confirmed plan");
        let head = super::super::cardsel::plan_head(&s.world, lt, i).unwrap();
        assert_eq!((head.f_48, head.f_49), (expected.group, expected.ty as u8));
        let shown = viewed_order_rows(&s, lt, &oi::plan_lines(&s.world, lt)[i], Some(head));
        assert_eq!(shown[2], expected.name);
    }

    /// A new card of `kind` (Set up business: its size-3 row picked).
    fn grid_open(o: &mut Organiser, s: &mut Session, kind: u8) {
        o.ord_open_kind(s, kind);
        o.card_open(s, kind, None);
        if super::super::reports::card_class(kind) == 2 {
            let t = o.order_targets(s, kind);
            let c = o.ord.sel.as_mut().unwrap();
            let panel = &mut c.biz.as_mut().unwrap().panel;
            panel.sel = panel.list().iter().position(|e| e.size == 3).unwrap();
            c.biz_pick_row(s, &t);
        }
    }

    /// Picks the first offered target on a new card of `kind` and gives the order with `men`. Returns the picked
    /// tiles.
    fn grid_give(o: &mut Organiser, s: &mut Session, kind: u8, men: u8, person: Option<ObjId>) -> Vec<(i32, i32)> {
        use super::super::targets::cells;
        let class = super::super::reports::card_class(kind);
        grid_open(o, s, kind);
        let c = o.ord.sel.as_mut().unwrap();
        let (x, y) = cells(&c.layer1)[0];
        c.sel.data.fill(0);
        if class == 2 {
            assert!(c.roof_press6(x + 1, y));
            c.biz_changed(s);
        } else {
            assert!(c.roof_press(&s.world, x, y) || c.roof_release(&s.world, x, y, x, y));
            c.changed(s);
        }
        assert!(c.confirm, "class {class}");
        let picked = cells(&c.sel);
        assert!(!picked.is_empty());
        o.ord.men = men;
        o.ord.person = person;
        o.ord_click(s, OrdBtn::Give);
        assert!(o.ord.view.is_some(), "class {class}: {}", o.ord.msg);
        picked
    }

    /// How many of `picked` a new card of `kind` offers.
    fn grid_offered(o: &mut Organiser, s: &mut Session, kind: u8, picked: &[(i32, i32)]) -> usize {
        grid_open(o, s, kind);
        let grid = &o.ord.sel.as_ref().unwrap().layer1;
        picked.iter().filter(|&&(x, y)| sim::plans::gbit(grid, x, y)).count()
    }

    /// #307. Rebuild the organiser around a real pending order without a private save.
    #[test]
    fn a_fresh_organiser_keeps_the_other_teams_targets_reserved() {
        use super::super::{player_gang, reports::lt_slots};
        if formats::test_game_dir().is_none() {
            return;
        }
        for kind in GRID_KINDS {
            let (mut s, _, lt) = scene2_orders();
            let other = lt_slots(&s.world, player_gang(&s))[1];
            let mut live = grid_visit(&s, lt, kind);
            let picked = grid_give(&mut live, &mut s, kind, 1, None);
            let id = oi::plan_lines(&s.world, lt)[live.card_index].id;
            live.lt = Some(other);
            assert_eq!(grid_offered(&mut live, &mut s, kind, &picked), 0);
            let mut fresh = grid_visit(&s, other, kind);
            assert_eq!(grid_offered(&mut fresh, &mut s, kind, &picked), 0, "order {kind} after reopening");
            fresh.lt = Some(lt);
            assert_eq!(grid_offered(&mut fresh, &mut s, kind, &picked), 0, "order {kind} by the same team");
            // Collect and Adjust share premises, but use independent grids.
            if matches!(kind, 5 | 7) {
                let other_kind = if kind == 5 { 7 } else { 5 };
                assert_eq!(grid_offered(&mut fresh, &mut s, other_kind, &picked), picked.len());
            }
            fresh.lt = Some(lt);
            fresh.ord_click(&mut s, OrdBtn::Cancel(id));
            fresh.lt = Some(other);
            assert_eq!(grid_offered(&mut fresh, &mut s, kind, &picked), picked.len());
        }
    }

    /// No installation or private save needed. A held block belongs to the plan,
    /// so a fresh visit must hide it without deleting it from the visit's base grid.
    #[test]
    fn pending_explore_does_not_erase_the_unreserved_grid() {
        use super::super::{player_gang, reports::lt_slots, targets::cells};
        use sim::plans::{gbit, world::{add_plan, block_area, OrderCard}};
        let Some(f) = crate::multiplayer::checkpoint::tests::fixture("pending-explore") else { return };
        let mut s = Session::shared_city(&f.dir).unwrap();
        let gang = player_gang(&s);
        let lt = lt_slots(&s.world, gang)[0];
        let mut o = Organiser::new();
        let (x, y) = cells(&o.targets_for(&s).grids[0])[0];
        let mut job = OrderCard::new(0xC);
        job.area = Some(block_area(&[(x / 5, y / 5)]));
        let (_, id, _) = s.with_serial(|w, n| add_plan(w, lt, &job, n));
        let mut fresh = Organiser::new();
        assert!(!gbit(&fresh.order_targets(&s, 0xC).grids[0], x, y));
        assert!(gbit(&fresh.targets_for(&s).grids[0], x, y));
        s.with_serial(|w, n| oi::cancel(w, gang, lt, id, n));
        assert!(gbit(&fresh.order_targets(&s, 0xC).grids[0], x, y));
    }

    /// Public issue #25: all nine tile classes on losing a lieutenant (0x687E10).
    #[test]
    #[ignore = "requires an installed game"]
    fn automatic_cancels_release_targets() {
        use super::super::{player_gang, reports::lt_slots, Act};
        let mut failures = Vec::new();
        for action in [Act::Sack, Act::Kill, Act::Demote] {
            for kind in GRID_KINDS {
                let (mut s, _, lt) = scene2_orders();
                let g = player_gang(&s);
                let other = lt_slots(&s.world, g)[1];
                let mut o = grid_visit(&s, lt, kind);
                let picked = grid_give(&mut o, &mut s, kind, 1, None);
                assert_eq!(grid_offered(&mut o, &mut s, kind, &picked), 0);
                o.sel = Some(lt);
                o.act(&mut s, action);
                assert!(!lt_slots(&s.world, g).contains(&lt), "{}", o.msg);
                o.lt = Some(other);
                let back = grid_offered(&mut o, &mut s, kind, &picked);
                if back != picked.len() {
                    failures.push((action, kind, back, picked.len()));
                }
            }
        }
        assert!(failures.is_empty(), "still taken: {failures:?}");
    }

    /// 0x5BBB30: losing one of two men drops the newest order; losing a preferred
    /// hood instead drops his orders, even when a newer one can stay.
    #[test]
    #[ignore = "requires an installed game"]
    fn squad_cancels_release_targets() {
        use super::super::{player_gang, reports::lt_slots, Act};
        use sim::actions;
        let mut failures = Vec::new();
        let mut run = |action: fn(ObjId) -> Act, preferred| {
            let (mut s, mut o, lt) = scene2_orders();
            let g = player_gang(&s);
            let other = lt_slots(&s.world, g)[1];
            let action = action(other);
            let squad = s.world.obj(lt).child_list("hoods_a").to_vec();
            let hood = squad[0];
            let (picked, keep) = if preferred {
                let mut picked = grid_give(&mut o, &mut s, 0x12, 1, Some(hood));
                picked.extend(grid_give(&mut o, &mut s, 0x12, 1, Some(hood)));
                let keep = grid_give(&mut o, &mut s, 0x12, 1, Some(squad[1]));
                (picked, Some(keep))
            } else {
                for &h in &squad[1..] {
                    actions::send_to_pool(&mut s.world, g, h).unwrap();
                }
                (grid_give(&mut o, &mut s, 0x12, 2, None), None)
            };
            assert_eq!(grid_offered(&mut o, &mut s, 0x12, &picked), 0);
            o.sel = Some(hood);
            o.act(&mut s, action);
            assert_eq!(oi::plan_lines(&s.world, lt).len(), usize::from(preferred), "{action:?}: {}", o.msg);
            o.lt = Some(other);
            if let Some(keep) = keep {
                assert_eq!(grid_offered(&mut o, &mut s, 0x12, &keep), 0);
            }
            if grid_offered(&mut o, &mut s, 0x12, &picked) != picked.len() {
                failures.push((action, preferred));
            }
        };
        run(|_| Act::ToPool, false);
        run(Act::Give, false);
        run(|_| Act::Sack, false);
        run(|_| Act::Kill, false);
        run(|_| Act::Promote, false);
        run(|_| Act::ToPool, true);
        assert!(failures.is_empty(), "still taken: {failures:?}");
    }

    /// Synthetic time budget: an export fits by car but not on foot. Both
    /// moving and selling the last vehicle must return its site to the list.
    #[test]
    #[ignore = "requires an installed game"]
    fn vehicle_cancels_release_targets() {
        use super::super::{player_gang, reports::lt_slots, resdrag::ResOp};
        use sim::{plans, resources};
        let mut failures = Vec::new();
        for op in [ResOp::TakeVehicle, ResOp::SellVehicle] {
            let (mut s, _, lt) = scene2_orders();
            let g = player_gang(&s);
            let mut o = grid_visit(&s, lt, 0x1F);
            o.holder = Some(lt);
            let cars = resources::vehicles(&s.world, lt);
            assert_eq!(cars.len(), 1);
            let model = resources::vehicle_model(&s.world, cars[0]).unwrap();
            let picked = grid_give(&mut o, &mut s, 0x1F, 1, Some(lt));
            let (l, a) = plans::world::view(&s.world, g, lt);
            let drive = plans::travel(l.hq, a.plans[0].pos, 0, true);
            s.world.tables.crimes[0x1F].order_time = plans::WEEK - drive - 1;
            s.with_serial(|w, n| plans::world::check_lieutenant(w, g, lt, n)).unwrap();
            assert_eq!(grid_offered(&mut o, &mut s, 0x1F, &picked), 0);
            o.res_do(&mut s, op, model);
            assert!(resources::vehicles(&s.world, lt).is_empty(), "{}", o.msg);
            assert!(oi::plan_lines(&s.world, lt).is_empty(), "{op:?}: {}", o.msg);
            o.lt = Some(lt_slots(&s.world, g)[1]);
            if grid_offered(&mut o, &mut s, 0x1F, &picked) != picked.len() {
                failures.push(op);
            }
        }
        assert!(failures.is_empty(), "still taken: {failures:?}");
    }

    /// Other recheck callers: give each a pending plan whose preferred hood
    /// has left without a recheck. The incoming resource need not itself cause a failure.
    #[test]
    #[ignore = "requires an installed game"]
    fn other_cancels_release_targets() {
        use super::super::{player_gang, resdrag::ResOp::*, Act};
        use sim::{actions::{self, Hire}, resources};
        let stale = || {
            let (mut s, mut o, lt) = scene2_orders();
            let g = player_gang(&s);
            let hood = s.world.obj(lt).child_list("hoods_a")[0];
            let picked = grid_give(&mut o, &mut s, 0x12, 1, Some(hood));
            actions::send_to_pool(&mut s.world, g, hood).unwrap();
            (s, o, lt, g, picked)
        };
        let mut failures = Vec::new();
        for op in [GiveWeapon, TakeWeapon, BuyWeapon, SellWeapon, GiveVehicle, BuyVehicle] {
            let (mut s, mut o, lt, g, picked) = stale();
            if matches!(op, GiveWeapon | TakeWeapon | SellWeapon) {
                resources::buy_weapon(&mut s.world, g, lt, 0).unwrap();
                if op == GiveWeapon {
                    resources::take_weapon(&mut s.world, g, lt, 0).unwrap();
                }
            } else if op == GiveVehicle {
                resources::buy_vehicle(&mut s.world, g, lt, 0).unwrap();
                resources::take_vehicle(&mut s.world, g, lt, 0).unwrap();
            }
            o.holder = Some(lt);
            o.res_do(&mut s, op, 0);
            assert!(oi::plan_lines(&s.world, lt).is_empty(), "{op:?}: {}", o.msg);
            if grid_offered(&mut o, &mut s, 0x12, &picked) != picked.len() {
                failures.push(format!("{op:?}"));
            }
        }
        for hire in [false, true] {
            let (mut s, mut o, lt, g, picked) = stale();
            let new = s.world.obj(lt).child_list("hoods_a")[0];
            actions::attach(&mut s.world, new, g, if hire { "any" } else { "hoods_a" });
            o.sel = Some(new);
            o.act(&mut s, if hire { Act::Hire(Hire::Team(lt)) } else { Act::Give(lt) });
            assert_eq!(actions::squad_of(&s.world, g, new), Some(Some(lt)));
            let left = oi::plan_lines(&s.world, lt).len();
            if left != 0 || grid_offered(&mut o, &mut s, 0x12, &picked) != picked.len() {
                failures.push(format!("hire={hire}: {left} left"));
            }
        }
        assert!(failures.is_empty(), "still taken: {failures:?}");
    }

    /// Unlike a squad edit, a street death or arrest is processed between
    /// visits. A fresh organiser cannot inherit last week's reservations.
    #[test]
    #[ignore = "requires an installed game"]
    fn weekly_cancels_release_targets() {
        use sim::{actions, takings, world::ObjData};
        for arrested in [false, true] {
            let (mut s, mut o, lt) = scene2_orders();
            let hood = s.world.obj(lt).child_list("hoods_a")[0];
            let picked = grid_give(&mut o, &mut s, 0x12, 1, Some(hood));
            assert_eq!(grid_offered(&mut o, &mut s, 0x12, &picked), 0);
            drop(o);
            // Stage the week-end lists, not just the flags: a hood still on
            // the active list gets his life state reset by the member weekly.
            if arrested {
                actions::attach(&mut s.world, hood, lt, "hoods_b");
                let ObjData::Hood(h) = &mut s.world.obj_mut(hood).data else { unreachable!() };
                h.base.flags |= 0x80;
            } else {
                actions::detach(&mut s.world, hood);
                s.world.obj_mut(hood).data.actor_mut().unwrap().bits_24b = actions::KILLED;
            }
            let me = s.player();
            takings::lt_week::lieutenant_week(&mut s.world, me, lt, false, false, &mut Default::default());
            assert!(oi::plan_lines(&s.world, lt).is_empty(), "arrested={arrested}");
            assert_eq!(grid_offered(&mut grid_visit(&s, lt, 0x12), &mut s, 0x12, &picked), picked.len());
        }
    }

    /// A direct Cancel(id) may refer to a different plan than the card on display.
    #[test]
    #[ignore = "requires an installed game"]
    fn cancelling_one_extortion_leaves_the_other_reserved() {
        use sim::plans::gbit;
        let (mut s, mut o, lt) = scene2_orders();
        let give = |o: &mut Organiser, s: &mut Session| {
            o.ord_open_kind(s, 0x12);
            o.card_open(s, 0x12, None);
            let c = o.ord.sel.as_mut().unwrap();
            let (x, y) = c.layer1_cells()[0];
            assert!(c.roof_release(&s.world, x, y, x, y));
            c.changed(s);
            o.ord_click(s, OrdBtn::Give);
            assert!(o.ord.view.is_some(), "{}", o.ord.msg);
            (x, y)
        };
        let (x, y) = give(&mut o, &mut s);
        let id = oi::plan_lines(&s.world, lt)[0].id;
        let (a, b) = give(&mut o, &mut s);
        o.ord_click(&mut s, OrdBtn::Cancel(id));
        o.ord_click(&mut s, OrdBtn::Cancel(id)); // stale
        assert_eq!(oi::plan_lines(&s.world, lt).len(), 1);
        o.card_open(&s, 0x12, None);
        let grid = &o.ord.sel.as_ref().unwrap().layer1;
        assert!(gbit(grid, x, y));
        assert!(!gbit(grid, a, b));
    }

    /// Synthetic setup with two picks before either order is given. A picker opened after
    /// the first Give can no longer select its site (#307). A pending duplicate
    /// still takes the tiles from its own visit's grid only after Yes.
    #[test]
    #[ignore = "requires an installed game"]
    fn repeat_order_takes_tiles_only_on_yes() {
        use sim::plans::gbit;
        let (mut s, mut o, lt) = scene2_orders();
        let (x, y) = super::super::targets::cells(&o.targets_for(&s).grids[2])[0];
        let pick = |o: &mut Organiser, s: &mut Session| {
            o.lt = Some(lt);
            o.ord_open_kind(s, 0x12);
            o.card_open(s, 0x12, None);
            let c = o.ord.sel.as_mut().unwrap();
            assert!(c.roof_release(&s.world, x, y, x, y));
            c.changed(s);
        };
        let mut next = Organiser::new();
        pick(&mut o, &mut s);
        pick(&mut next, &mut s);
        o.ord_click(&mut s, OrdBtn::Give);
        assert!(o.ord.view.is_some());
        for answer in [3, 2] {
            next.ord_click(&mut s, OrdBtn::Give);
            assert!(next.box_text().is_some());
            assert!(gbit(&next.targets_for(&s).grids[2], x, y));
            next.top_answer(&mut s, answer);
            assert_eq!(gbit(&next.targets_for(&s).grids[2], x, y), answer == 3);
            assert_eq!(oi::plan_lines(&s.world, lt).len(), if answer == 3 { 1 } else { 2 });
        }
    }

    /// A given Buy premises order takes its picked tiles out of list 4's grid while booked, so the next
    /// Buy premises card no longer offers them (emulated original, edge tape 7020: 564 of 572 tiles). The verb states
    /// stay as 0x5AB220 stored them when the lists were built.
    #[test]
    #[ignore = "requires an installed game"]
    fn a_given_buy_order_leaves_the_next_card_without_its_tiles() {
        let (mut s, mut o, _lt) = scene2_orders();
        let targets = o.targets_for(&s);
        let verbs = targets.verb_states();
        let before = super::super::targets::cells(&targets.grids[4]);
        o.card_open(&s, 6, None);
        let (x, y) = before[0];
        let picked = {
            let sel = o.ord.sel.as_mut().expect("Buy premises card");
            assert!(sel.roof_press(&s.world, x, y), "the pick selects the target");
            sel.changed(&mut s);
            assert!(sel.confirm, "Confirm enabled after a pick");
            super::super::targets::cells(&sel.sel)
        };
        assert!(!picked.is_empty());
        o.ord_click(&mut s, OrdBtn::Give);
        let after = o.targets_for(&s);
        let left = super::super::targets::cells(&after.grids[4]);
        assert_eq!(left.len(), before.len() - picked.len(), "the given order's tiles leave the grid");
        assert!(picked.iter().all(|c| !left.contains(c)));
        assert_eq!(after.verb_states(), verbs, "the verbs stay as stored for the visit");
        o.ord.sel = None;
        o.card_open(&s, 6, None);
        let next = super::super::targets::cells(&o.ord.sel.as_ref().unwrap().layer1);
        assert!(picked.iter().all(|c| !next.contains(c)), "the next card does not offer them");
    }

    /// 0x5FF5E0: when the pool list (right page 5) has no hood left, the original calls set_pages(0, 2), so the City
    /// Plan replaces it. Seen in the emulated original: assigning the only pool hood to a lieutenant leaves right
    /// page 2. The port used to hide the pool but keep the Rooftop View (right page 4).
    #[test]
    #[ignore = "requires an installed game"]
    fn an_empty_pool_list_gives_way_to_the_city_plan() {
        let (s, mut o, _lt) = scene2_orders();
        assert!(super::super::pool_hoods(&s.world, super::super::player_gang(&s), 10).is_empty(), "Scene 2 starts with an empty pool");
        let game = formats::test_game_dir().unwrap();
        let art = crate::gfx::Art::load(&game).unwrap();
        o.page = super::super::Page::Lieutenants;
        o.set_lt_right(4);
        o.pool_on = true;
        let mut f = crate::gfx::Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert!(!o.pool_on, "the empty pool list closes");
        assert_eq!(o.right_page(), 2, "and the City Plan takes the right page");
    }

    /// The squad rows' zones on the Lieutenants page (emulated original, zone scan at x 222, y 352..511, a squad of
    /// five): row 0 (0x79) 359..380, then 16 lines a row from 381 (0x7A 381..396, .., 0x7D 429..444). The rows overlap
    /// and the first one wins; the port gave the shared lines to the lower row, so a click there took the next hood.
    #[test]
    #[ignore = "requires an installed game"]
    fn squad_row_zones_match_the_original() {
        let (s, mut o, _) = scene2_orders();
        let game = formats::test_game_dir().unwrap();
        crate::org_art::init(&game);
        let art = crate::gfx::Art::load(&game).unwrap();
        let gang = super::super::player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a").iter().copied().find(|&l| super::super::squad_rows(&s.world, l).len() >= 2);
        let lt = lt.expect("a lieutenant with two hoods in Scene 2");
        o.small = false;
        o.page = super::super::Page::Lieutenants;
        o.lt = Some(lt);
        let mut f = crate::gfx::Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let rows = super::super::squad_rows(&s.world, lt);
        let last = 380 + 16 * (rows.len() as i32 - 1);
        for y in 352..=last + 6 {
            let want = match y {
                359..=380 => Some(super::super::Btn::Person(rows[0])),
                381.. if y <= last => Some(super::super::Btn::Person(rows[((y - 381) / 16 + 1) as usize])),
                _ => None,
            };
            let got = o.hit(222, y).filter(|b| matches!(b, super::super::Btn::Person(p) if rows.contains(p)));
            assert_eq!(got, want, "y {y}");
        }
    }

    fn exe() -> Option<Vec<u8>> {
        formats::test_game_dir().and_then(|game| game.read_executable().ok())
    }

    /// 0x5B6AE0's class -> crime record table inverts the card classes: every card kind's cap is its own crime.txt
    /// row (run 49 f2).
    #[test]
    fn manpower_cap_class_table() {
        for &(kind, _) in oi::CARD_KINDS.iter() {
            let class = super::super::reports::card_class(kind);
            assert_eq!(CLASS_CRIME[usize::from(class) - 1], kind, "kind {kind} class {class}");
        }
    }

    /// The overlay records (800 set) and their zones (`+8`), as read from 0x4735E0 / 0x5B10E0.
    #[test]
    fn job_card_records_from_exe() {
        let Some(e) = exe() else { return };
        let r = Recs::load(&e, 0).unwrap();
        let p = |b: Pair<BtnRec>| (b.r800.x, b.r800.y, b.r800.b4, b.r800.sprite);
        assert_eq!((r.bg.r800.x, r.bg.r800.y, r.bg.r800.file, r.bg.r800.sprite), (55, 206, 8, 3));
        let c = r.clip.unwrap().r800;
        assert_eq!((c.x, c.y, c.file, c.sprite), (47, 193, 8, 2));
        assert_eq!(p(r.cancel), (277, 208, 7, [0, 5, 10]));
        assert_eq!(p(r.priority), (104, 294, 7, [1, 6, 11]));
        assert_eq!(p(r.private), (58, 291, 7, [2, 7, 12]));
        assert_eq!(p(r.wait), (193, 294, 7, [3, 8, 13]));
        assert_eq!(p(r.repeat), (58, 291, 7, [93, 94, 95]));
        assert_eq!(p(r.confirm), (277, 291, 7, [4, 9, 14]));
        assert_eq!((r.manpower.r800.x, r.manpower.r800.y, r.manpower.r800.file, r.manpower.r800.sprite), (146, 291, 7, 103));
        // run 35 G: the same record's zone / tooltip (0x62B010 in the new-order hit test 0x590940)
        assert_eq!((r.manpower_btn.r800.zone, r.manpower_btn.r800.tip, r.manpower_btn.r640.tip), (192, 317, 317));
        assert_eq!(p(r.prev), (280, 224, 7, [47, 49, 51]));
        assert_eq!(p(r.next), (280, 268, 7, [48, 50, 52]));
        assert_eq!(p(r.edit), (237, 294, 7, [56, 57, 58]));
        let rows: Vec<_> = r.rows.iter().map(|t| (t.r800.x, t.r800.y, t.r800.w, t.r800.h, t.r800.ink[0].0)).collect();
        assert_eq!(rows, [(77, 225, 204, 21, 87), (77, 242, 204, 21, 87), (77, 259, 204, 21, 87), (77, 276, 204, 21, 87)]);
        // Zones 187..196 at +8 of the button records.
        let zone = |o: u32| i16::from_le_bytes(org_art::pe_slice(&e, MEMBER + o + 8, 2).unwrap().try_into().unwrap());
        let zones: Vec<i16> = [0xC, 0x1A, 0x28, 0x36, 0x52, 0x60, 0x6E, 0x7C, 0x8A, 0x98].iter().map(|&o| zone(o)).collect();
        assert_eq!(zones, [187, 188, 189, 190, 191, 192, 193, 194, 195, 196]);
        assert_eq!(zone(0x44), 189);
        // The other pages' layout: the same records 0x104 further, the card at (76, 76).
        let o = Recs::load(&e, OTHER_PAGES).unwrap();
        for card in [&r, &o] {
            for (record, id) in [(card.private, 314), (card.repeat, 320)] {
                for button in [record.r800, record.r640] {
                    assert_eq!((button.zone, button.tip, button.help), (189, id, id));
                }
            }
        }
        assert_eq!((o.bg.r800.x, o.bg.r800.y, o.bg.r800.sprite), (76, 76, 25));
        assert_eq!((o.cancel.r800.x, o.cancel.r800.y), (295, 76));
        assert_eq!((o.rows[0].r800.x, o.rows[0].r800.y), (95, 93));
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::organiser::reports::RepBtn;

    /// Run alone per asset source. The scale, layout and art caches are process-wide.
    #[test]
    #[ignore = "requires a complete pack or install and exclusive UI scale"]
    fn scripted_order_destinations() {
        use crate::organiser::{cardsel, reports};
        use crate::uiscale::{self, Scale};
        let pack = std::env::var_os("OPENGOC_ASSET_PACK");
        let mode = std::env::var("OPENGOC_ASSET_MODE").ok();
        let dir = crate::game_directory(&[], mode.as_deref(), pack.as_deref()).unwrap();
        let g = crate::asset_source(dir, pack, mode.as_deref(), None).unwrap();
        org_art::prepare_layout(&g).unwrap();
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let scene = formats::tables::Tables::load(&g).unwrap().scenarios[0].file.clone();
        let size = (1920, 1200);
        let old = uiscale::runtime();
        for scale in [Scale::new(size, 1), Scale::auto(size), Scale::new(size, 2)] {
            uiscale::set_runtime(scale);
            let mut f = Frame::new(size.0, size.1);
            // Start each case with the whole squad available.
            for (cat, verb, kind) in [(1, 4, 0), (1, 0, 1), (3, 1, 24), (1, 3, 15), (3, 4, 26)] {
                let mut s = Session::new_game(&g, &scene).unwrap();
                let mut ui = crate::shell_tests::ui(&g, &art, &s, scale.k);
                let mut marks = crate::plan::markers(&s.world);
                let mut play = |s: &mut Session, ui: &mut crate::Ui, text: &str| {
                    crate::playscript::run_text(&g, &art, s, ui, &mut f, &mut marks, text).unwrap();
                };
                play(&mut s, &mut ui, &format!("org lieutenants\nframes 2\npress Rep(Orders)\npress Rep(Cat({cat}))\npress Rep(Verb({verb}))"));
                let o = ui.organiser.as_ref().unwrap();
                let lt = o.lt.unwrap();
                let before = oi::plan_lines(&s.world, lt).len();
                let n = o.card_pick_near(&s).unwrap();
                let tile = o.ord.sel.as_ref().unwrap().layer1_cells()[n];
                play(&mut s, &mut ui, "pick near");
                let c = ui.organiser.as_ref().unwrap().ord.sel.as_ref().unwrap();
                assert!(c.confirm && c.sel_cells().contains(&tile), "{scale:?} kind {kind} missed {tile:?}");
                assert_eq!(reports::VERB_KINDS[cat][verb], kind);
                let person = c.person;
                if kind == 26 {
                    // Kill can require weapons. Assault below checks the issued person plan.
                    assert!(person.is_some());
                    continue;
                }
                let picked = c.go_to.clone().or_else(|| c.rows[1].clone()).unwrap();
                play(&mut s, &mut ui, "press Ord(Give)\nframes 2");
                let lines = oi::plan_lines(&s.world, lt);
                assert_eq!(lines.len(), before + 1, "{scale:?} kind {kind}");
                let p = &lines[before];
                assert_eq!((p.kind, p.area_cells, p.target), (kind, u32::from(kind == 15), person));
                let head = cardsel::plan_head(&s.world, lt, before).unwrap();
                let shown = viewed_order_rows(&s, lt, p, Some(head));
                match kind {
                    0 => {
                        assert_eq!((i32::from(p.x), i32::from(p.y)), tile);
                        assert_eq!(format!("{} {}", shown[1], shown[2]), picked);
                    }
                    1 => {
                        assert_eq!((i32::from(p.x), i32::from(p.y)), cardsel::anchor(&s.world, tile.0, tile.1));
                        assert!(!shown[2].is_empty());
                        assert_eq!(shown[2], sim::news::Ctx::new(&s.world, crate::names::all()).building_phrase(p.x.into(), p.y.into(), 1));
                    }
                    24 => {
                        assert!(person.is_some());
                        assert_eq!(shown[2], picked);
                    }
                    15 => assert!(sim::plans::gbit(&head.grid_28, tile.0, tile.1)),
                    _ => unreachable!(),
                }
                // Every order uses the same target row, including the specialist cards.
                if let Some(target) = plan_target(&s.world, p) {
                    for &k in &CLASS_CRIME {
                        let label = &rows(&s, lt, k, Some(target))[2];
                        assert!(!label.trim().is_empty() && !label.contains('#') && !label.contains("kind ") && !label.contains("Unknown"), "{k}: {label}");
                        assert!(!label.as_bytes().windows(3).any(|b| b[0].is_ascii_digit() && b[1] == b',' && b[2].is_ascii_digit()), "{k}: {label}");
                    }
                }
            }
        }
        uiscale::set_runtime(old);
    }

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
    #[ignore = "needs a private install copy; run alone for the book art caches"]
    fn gu31_order_and_rating_hover() {
        use crate::order_skills::Topic;
        let g = formats::GameDir::locate(&[]).unwrap();
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let s = Session::new_game(&g, "Scene3.dat").unwrap();
        let gang = super::super::player_gang(&s);
        let lt = super::super::reports::lt_slots(&s.world, gang)[0];
        for (w, h) in [(800, 600), (640, 480)] {
            let mut f = Frame::new(w, h);
            f.small = org_art::select(w, h);
            let mut o = Organiser::new();
            o.small = f.small;
            o.lt = Some(lt);
            o.ord.kind = oi::CARD_KINDS.iter().position(|k| k.0 == 21).unwrap();
            for enabled in [false, true] {
                o.skill_tips = enabled;
                org_rec::tips_begin();
                assert!(o.jobcard_draw(&mut f, &art, &s, false));
                o.lt_skills(&mut f, &art, &s, lt);
                o.acc.tips = org_rec::tips_end();
                o.acc.tip_texts = org_rec::tip_texts_take();
                let row = recs().unwrap().rows[1];
                let (x, y) = row.at(&f, o.ox, o.oy);
                let card = org_rec::lt_card().unwrap();
                let (sx, sy) = card.stars[2].0[0].at(&f, o.ox, o.oy);
                for (topic, (mx, my)) in [(Topic::Order(21), f.map(x + 4, y + 4)),
                                          (Topic::Rating(2), f.map(sx + 4, sy + 4))] {
                    let (tip, help) = topic.tip().unwrap();
                    let found = o.org_tooltip(mx, my).and_then(|t| t.1);
                    assert_eq!(found.as_ref() == Some(&tip), enabled, "{w} {topic:?}: {found:?}");
                    assert_eq!(o.org_help(mx, my) == i32::from(help), enabled);
                }
            }
        }
    }

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    /// Headless: Orders -> Violent Crimes -> Kill opens the overlay in the original layout (card art at (55, 206)
    /// in place of the front-end panel), Repeat is disabled and Confirm needs a target, the target row
    /// asks for the City Plan pick, Priority / Wait toggle the order flags, Manpower steps the men, a City Plan pick
    /// of a rival hood enables Confirm, Confirm gives the order (the lieutenant's plans grow), Cancel closes.
    /// Writes `jobcard_*.png` to the temp dir.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn job_card_overlay_render() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        // run 77 h: the target row / background / viewed-card toggles are Fan zones (`card_port_zones`)
        o.fan = true;
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, s: &Session, f: &mut Frame, name: &str| {
            o.draw(f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("jobcard_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, &mut f, "closed");
        let rep = |o: &Organiser, b: RepBtn| find(o, Btn::Rep(b));
        let (x, y) = rep(&o, RepBtn::Orders).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "orders");
        let (x, y) = rep(&o, RepBtn::Cat(3)).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "violent");
        let (x, y) = rep(&o, RepBtn::Verb(4)).unwrap();
        o.click(&mut s, x, y);
        assert!(o.ord.open);
        draw(&mut o, &s, &mut f, "kill");
        let lt = o.lt.unwrap();
        // Overlay drawn: Cancel and the target row are buttons, Confirm (disabled) is not.
        assert!(find(&o, Btn::Ord(OrdBtn::Open(false))).is_some());
        assert!(find(&o, Btn::Ord(OrdBtn::Pick)).is_some());
        assert!(find(&o, Btn::Ord(OrdBtn::Give)).is_none());
        let rws = rows(&s, lt, 0x1A, None);
        assert_eq!(rws[1], "Kill");
        assert!(rws[0].starts_with('"'), "{rws:?}");
        // The card art covers (55, 206)..: the background pixel there is no longer the book's.
        let (bx, by, bw, bh, _) = o.buttons.iter().find(|b| b.4 == Btn::Ord(OrdBtn::Card)).copied().unwrap();
        assert_eq!((bx, by), (o.ox + 55, o.oy + 206));
        assert!(bw > 200 && bh > 80, "{bw}x{bh}");
        // Priority and Wait toggle.
        let pri = Btn::Ord(OrdBtn::Option(oi::OPTIONS.iter().position(|p| p.1 == flag::PRIORITY).unwrap()));
        let (x, y) = find(&o, pri).unwrap();
        o.click(&mut s, x, y);
        assert_ne!(o.ord.flags & flag::PRIORITY, 0);
        draw(&mut o, &s, &mut f, "priority");
        // Manpower +1 when the lieutenant has men.
        let max = manpower_max(&s.world, lt, 0x1A);
        let kill = s.world.tables.crimes[0x1A].max_manpower;
        assert!(i32::from(max) <= kill, "{max} > crime.txt Kill max manpower {kill}");
        if let Some((x, y)) = find(&o, Btn::Ord(OrdBtn::Men(1))) {
            o.click(&mut s, x, y);
            assert_eq!(o.ord.men, 2.min(max));
        }
        // The card's selection (cardsel.rs): Kill is a person card in select mode 5 on the Kill target list.
        let c = o.ord.sel.clone().expect("the Kill card's selection");
        assert_eq!((c.class, c.mode), (0x16, crate::organiser::cardsel::Mode::Person));
        // A person of the list (as 0x5B85F0 gets it from the map's target table or a clipboard row).
        let t = o.targets.clone().unwrap();
        let Some(&p) = t.lists[0x14].iter().find(|&&p| (0x1A..=0x1F).contains(&s.world.obj(p).class.type_id().unwrap_or(0))) else { return };
        assert!(o.card_person(&mut s, p));
        draw(&mut o, &s, &mut f, "picked");
        let name = crate::names::person(&s.world, p).unwrap_or_default();
        assert_eq!(o.ord.sel.as_ref().unwrap().rows[1].as_deref(), Some(name.as_str()));
        let before = oi::plan_lines(&s.world, lt).len();
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Give)).expect("Confirm enabled after the pick");
        o.click(&mut s, x, y);
        draw(&mut o, &s, &mut f, "given");
        let after = oi::plan_lines(&s.world, lt).len();
        assert!(after > before || !o.ord.msg.is_empty(), "plans {before} -> {after}, msg {:?}", o.ord.msg);
        // given: the card shows the new plan in viewing mode (0x5B9C00 → 0x5B3440); Cancel closes a new card
        if after > before {
            assert!(o.ord.view.is_some() && o.ord.sel.is_none());
            o.ord_click(&mut s, OrdBtn::Open(false));
        } else {
            let (x, y) = find(&o, Btn::Ord(OrdBtn::Open(false))).unwrap();
            o.click(&mut s, x, y);
        }
        assert!(!o.ord.open);
        draw(&mut o, &s, &mut f, "cancelled");
        assert!(find(&o, Btn::Ord(OrdBtn::Card)).is_none());
    }

    /// Run 73 l: Priority / Wait (and the class's Private / Repeat) on a **viewed** card toggle its bytes at the press
    /// (0x5B10E0) and change no plan; Previous / Next show the plan's own flags again (0x5B3440); Edit Order carries
    /// the toggled bytes into the new-order card (0x5B5340), whose Confirm writes them (0x5B8DC0).
    #[test]
    #[cfg(feature = "fan-edition")]
    fn viewed_card_options() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        // run 77 h: the target row / background / viewed-card toggles are Fan zones (`card_port_zones`)
        o.fan = true;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let Some(&lt) = lts.iter().find(|&&l| oi::plan_lines(&s.world, l).len() >= 2) else { return };
        let plans = oi::plan_lines(&s.world, lt);
        let k = plans.iter().position(|p| oi::CARD_KINDS.iter().any(|c| c.0 == p.kind)).unwrap_or(0);
        o.view_open(&s, lt, k);
        o.draw(&mut f, &art, &s);
        let pri = Btn::Ord(OrdBtn::Option(oi::OPTIONS.iter().position(|p| p.1 == flag::PRIORITY).unwrap()));
        let wait = Btn::Ord(OrdBtn::Option(oi::OPTIONS.iter().position(|p| p.1 == flag::WAIT).unwrap()));
        let p0 = plans[k].flags;
        assert_eq!(o.ord.view_flags & flag::PRIORITY, p0 & flag::PRIORITY);
        let (x, y) = find(&o, pri).expect("Priority on the viewed card");
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert_eq!(o.ord.view_flags & flag::PRIORITY, (p0 ^ flag::PRIORITY) & flag::PRIORITY);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, wait).expect("Wait on the viewed card");
        o.click(&mut s, x, y);
        assert_eq!(o.ord.view_flags & flag::WAIT, (p0 ^ flag::WAIT) & flag::WAIT);
        // no plan changed
        assert_eq!(oi::plan_lines(&s.world, lt)[k].flags, p0);
        assert_eq!(o.ord.view, Some(k));
        // Next / Previous: the plan's own bytes again
        let d = if k + 1 < plans.len() { 1 } else { -1 };
        o.view_step(&s, d);
        o.view_step(&s, -d);
        assert_eq!(o.ord.view, Some(k));
        assert_eq!(o.ord.view_flags, p0 & (flag::PRIORITY | flag::WAIT | flag::PRIVATE | flag::REPEAT));
        // toggled, then Edit Order: the new-order card has the toggled Priority
        if !oi::CARD_KINDS.iter().any(|c| c.0 == plans[k].kind) {
            return;
        }
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, pri).unwrap();
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Edit)).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.ord.view, None);
        assert_eq!(o.ord.flags & flag::PRIORITY, (p0 ^ flag::PRIORITY) & flag::PRIORITY);
        assert_eq!(o.ord.flags & flag::WAIT, p0 & flag::WAIT);
    }

    /// Headless: viewing mode over the lieutenant's plans (Previous disabled on the first card, Next steps, Edit
    /// turns the card into a new order for that plan and Confirm replaces it), the prices of Buy premises
    /// ("Cost $%i") and Bribe ("With $%i") from a clipboard pick, and the right click on Manpower.
    /// Writes `jobcard_view*.png` / `jobcard_money*.png` to the temp dir.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn job_card_view_and_money() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::organiser::clipboard::recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        // run 77 h: the target row / background / viewed-card toggles are Fan zones (`card_port_zones`)
        o.fan = true;
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, s: &Session, f: &mut Frame, name: &str| {
            o.draw(f, &art, s);
            let _ = std::fs::write(std::env::temp_dir().join(format!("jobcard_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        draw(&mut o, &s, &mut f, "view0");
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let Some(&lt) = lts.iter().find(|&&l| oi::plan_lines(&s.world, l).len() >= 2) else { return };
        let plans = oi::plan_lines(&s.world, lt);
        o.view_open(&s, lt, 0);
        draw(&mut o, &s, &mut f, "view");
        assert_eq!(o.ord.view, Some(0));
        assert!(find(&o, Btn::Ord(OrdBtn::Edit)).is_some());
        assert!(find(&o, Btn::Ord(OrdBtn::View(-1))).is_none(), "Previous disabled on the first card");
        assert!(find(&o, Btn::Ord(OrdBtn::Give)).is_none() && find(&o, Btn::Ord(OrdBtn::Open(false))).is_none());
        let (x, y) = find(&o, Btn::Ord(OrdBtn::View(1))).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.ord.view, Some(1));
        draw(&mut o, &s, &mut f, "view1");
        assert!(find(&o, Btn::Ord(OrdBtn::View(-1))).is_some());
        // Past the end the index stays on the last card.
        o.view_step(&s, 100);
        assert_eq!(o.ord.view, Some(plans.len() - 1));
        o.view_open(&s, lt, 0);
        draw(&mut o, &s, &mut f, "view");
        // Edit an editable plan.
        if let Some(k) = plans.iter().position(|p| oi::CARD_KINDS.iter().any(|c| c.0 == p.kind)) {
            o.view_open(&s, lt, k);
            draw(&mut o, &s, &mut f, "view_edit0");
            let (x, y) = find(&o, Btn::Ord(OrdBtn::Edit)).unwrap();
            o.click(&mut s, x, y);
            assert_eq!(o.ord.view, None);
            assert_eq!(o.ord.edit_of, Some(plans[k].id));
            assert_eq!(oi::CARD_KINDS[o.ord.kind].0, plans[k].kind);
            draw(&mut o, &s, &mut f, "view_edit");
            if let Some((x, y)) = find(&o, Btn::Ord(OrdBtn::Give)) {
                o.click(&mut s, x, y);
                // the card equal to the edited plan: the repeat confirmation (`+0x3178`, run 34 AF); Yes
                if o.box_text() == Some(crate::organiser::audit_card::again_text()) {
                    o.top_answer(&mut s, 2);
                }
                let after = oi::plan_lines(&s.world, lt);
                // Replaced (or kept, or refused): never one more plan of the edited one.
                assert!(after.len() <= plans.len(), "{} -> {}: {:?}", plans.len(), after.len(), o.ord.msg);
                draw(&mut o, &s, &mut f, "view_edited");
            }
        }
        // Buy premises: the Buildings clipboard and the price.
        o.ord_open_kind(&s, 6);
        o.ord.view = None;
        draw(&mut o, &s, &mut f, "money0");
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Pick)).unwrap();
        o.click(&mut s, x, y);
        assert!(o.clip.open && o.clip.mode == 1);
        draw(&mut o, &s, &mut f, "money0");
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(0))).unwrap();
        o.click(&mut s, x, y);
        assert!(matches!(o.ord.picked, Some(Target::Building { .. })));
        draw(&mut o, &s, &mut f, "money_buy");
        if o.ord.priced {
            assert_eq!(o.money_row(6), format!("Cost ${}", o.ord.money));
        }
        // Bribe: a person and "With $%i".
        o.ord_open_kind(&s, 17);
        draw(&mut o, &s, &mut f, "money1");
        if let Some((x, y)) = find(&o, Btn::Ord(OrdBtn::Pick)) {
            o.click(&mut s, x, y);
            if o.clip.open {
                assert_eq!(o.clip.mode, 0);
                draw(&mut o, &s, &mut f, "money1");
                let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(0))).unwrap();
                o.click(&mut s, x, y);
                assert!(matches!(o.ord.picked, Some(Target::Person(_))));
                assert!(o.ord.priced, "a bribe has a price");
                assert_eq!(o.money_row(17), format!("With ${}", o.ord.money));
                draw(&mut o, &s, &mut f, "money_bribe");
            }
        }
        // Right click on Manpower: -1, not below one man.
        o.ord.men = 2;
        draw(&mut o, &s, &mut f, "men");
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Men(0))).or_else(|| find(&o, Btn::Ord(OrdBtn::Men(1)))).unwrap();
        if o.ord.men == 2 {
            assert!(o.right_click(x, y));
            assert_eq!(o.ord.men, 1);
        }
        assert!(o.right_click(x, y));
        assert_eq!(o.ord.men, 1);
        assert!(!o.right_click(0, 0));
    }

    /// Owner report 2026-11-11 R1, through the click path: Orders -> Hood Crimes -> Recruit opens the Recruit card;
    /// its person type group (0x471280, right page strip (410, 290)) is drawn over the map window and is what the
    /// hit test finds at its items (the port drew it before the map window, which covered it and took the presses);
    /// a press on the Lawyer item makes the card a lawyer recruit, the Accountant item an accountant one.
    #[test]
    fn recruit_type_group_clicks() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || org_rec::common().and_then(|c| c.recruit_type.as_ref()).is_none() {
            return;
        }
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        for b in [RepBtn::Orders, RepBtn::Cat(1), RepBtn::Verb(3)] {
            let (x, y) = find(&o, Btn::Rep(b)).unwrap();
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        assert_eq!(o.ord.sel.as_ref().map(|c| (c.class, c.recruit)), Some((0xB, 0x1D)), "a Recruit card for hoods");
        for ty in [0x1B, 0x1A, 0x1D] {
            let (x, y) = find(&o, Btn::Ord(OrdBtn::RecruitType(ty))).expect("the type group's item");
            assert!(x >= o.ox + 410, "on the right page's strip: {x}");
            assert_eq!(o.hit(x, y), Some(Btn::Ord(OrdBtn::RecruitType(ty))), "the item is on top at {x},{y}");
            // the item is visible: its pixels change when it becomes the pressed type (the map covered both states)
            let area = |f: &Frame| (y - 10..y + 10).flat_map(|py| (x - 10..x + 10).map(move |px| (px, py))).map(|(px, py)| f.px[(py * 800 + px) as usize]).collect::<Vec<_>>();
            let before = area(&f);
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            assert_eq!(o.ord.sel.as_ref().map(|c| c.recruit), Some(ty));
            assert_ne!(before, area(&f), "the pressed item is drawn at {x},{y}");
        }
        let _ = std::fs::write(std::env::temp_dir().join("jobcard_recruit_type.png"), platform::png::encode(&f.px, 800, 600));
    }

    /// Owner play-test 3 P13 / P1: a viewed plan shows its places on the side map (0x5B3440: the selection
    /// `+0x2DF8` as layer 4), for a tile / person plan and for an area (block) plan; Edit Order keeps that
    /// selection on the new-order card (0x5B5340 keeps `+0x2DF8`; the port looked the area up after removing the
    /// plan and came up empty).
    #[test]
    fn view_shows_and_edit_keeps_the_selection() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let mut f = Frame::new(800, 600);
        let mut seen_area = false;
        let mut seen_tile = false;
        for &lt in &lts {
            for (k, p) in oi::plan_lines(&s.world, lt).iter().enumerate() {
                let mut o = Organiser::new();
                o.view_open(&s, lt, k);
                let want = o.ord.view_sel.clone();
                let layers = o.map_layers(&s.world);
                assert_eq!(layers.l4, want, "layer 4 = the viewed plan's selection (plan kind {})", p.kind);
                if p.area_cells > 0 && p.target.is_none() {
                    assert!(!want.is_empty(), "area plan kind {} shows its blocks", p.kind);
                    if !seen_area && oi::CARD_KINDS.iter().any(|c| c.0 == p.kind) {
                        seen_area = true;
                        o.draw(&mut f, &art, &s);
                        let _ = std::fs::write(std::env::temp_dir().join("jobcard_view_area.png"), platform::png::encode(&f.px, 800, 600));
                        o.view_edit(&mut s);
                        let c = o.ord.sel.as_ref().expect("the edit card's selection");
                        let got = c.sel_cells();
                        assert!(!got.is_empty(), "Edit Order keeps the plan's blocks (kind {})", p.kind);
                        assert!(got.iter().all(|t| want.contains(t)), "the kept blocks are the viewed ones");
                        assert_eq!(o.map_layers(&s.world).l4, got);
                    }
                } else if p.x >= 0 || p.target.is_some() {
                    seen_tile |= !want.is_empty();
                }
            }
        }
        assert!(seen_area && seen_tile, "Week 25.011 has area and tile plans (area {seen_area}, tile {seen_tile})");
    }

    /// Owner play-test 2026-11-15 (run 74 b) on Week 25.011. B6: the Orders button (zone 0x77, 0x5E5E70 ->
    /// `Org_jobcard_view` 0x5B3440(-1, 0)) shows the lieutenant's plans on the viewed job card; another lieutenant's
    /// tab with the Orders panel on views his plans (0x5EE200 -> 0x5B68C0), none closes the card. B1: every new card
    /// starts at one man (0x5B1D70 -> `JobCard_set_manpower` 0x5B6900(0)); another lieutenant's tab takes a new-order
    /// card back to one man (0x5B68C0 -> 0x5B6900(0)); a squad row clicked on a new-order card makes that hood the
    /// card's person `+0x2E2C` with one man (0x5B6900(1)), named in row 1, and Confirm gives him to the plan as its
    /// person `+0x58` (0x5B9C00 -> 0x48F860).
    /// Run 74 d: `Organiser_set_pages` 0x414BA0 on the Lieutenants page. Another page's tab closes the card
    /// (0x5B1B60(0)) and keeps the Orders panel (`+0x4589`); coming back puts it on again and its tail views the
    /// lieutenant's plans (0x5B3440(-1, 0)). With Reports on it stays Reports; a map switch (set_pages(0, right))
    /// views them again after a Cancel.
    #[test]
    fn set_pages_tail_views_plans_on_return() {
        use crate::organiser::{reports::Panel, Page};
        let Some((_art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let Some(&lt) = lts.iter().find(|&&l| oi::plan_lines(&s.world, l).len() >= 2) else { return };
        let mut o = Organiser::new();
        o.lt = Some(lt);
        o.rep_click(&mut s, RepBtn::Orders);
        o.view_step(&s, 1);
        assert_eq!((o.ord.open, o.ord.view), (true, Some(1)));
        // the Accountant's tab (0x2BD), then back on the Lieutenants tab (0x2BC)
        for away in [1u8, 3, 6] {
            o.fire(&mut s, Btn::Nav(away), None, 0, 0);
            assert!(o.page != Page::Lieutenants && !o.ord.open, "nav {away}: the card closes");
            o.fire(&mut s, Btn::Nav(0), None, 0, 0);
            assert_eq!(o.page, Page::Lieutenants);
            assert_eq!(o.rep.panel, Panel::Orders, "nav {away}: Orders comes back");
            assert_eq!((o.ord.open, o.ord.view, o.lt), (true, Some(1), Some(lt)), "nav {away}: his plan 1 viewed");
        }
        // a new-order card is closed by the tab and not brought back as a new card: the plans are viewed
        o.ord_open_kind(&s, 7);
        o.fire(&mut s, Btn::Nav(1), None, 0, 0);
        o.fire(&mut s, Btn::Nav(0), None, 0, 0);
        assert_eq!((o.ord.open, o.ord.view), (true, Some(1)));
        // Cancel keeps Orders on; a map switch is a set_pages call: the plans again
        o.ord_click(&mut s, OrdBtn::Open(false));
        assert!(!o.ord.open && o.rep.panel == Panel::Orders);
        o.space();
        o.lt_pages_tail(&s);
        assert_eq!((o.ord.open, o.ord.view), (true, Some(1)), "set_pages(0, right) views the plans");
        // Reports on: no card on the way back
        o.rep_click(&mut s, RepBtn::Reports);
        assert!(!o.ord.open && o.rep.panel == Panel::Reports);
        o.fire(&mut s, Btn::Nav(2), None, 0, 0);
        o.fire(&mut s, Btn::Nav(0), None, 0, 0);
        assert_eq!((o.rep.panel, o.ord.open), (Panel::Reports, false));
    }

    #[test]
    fn orders_button_views_plans_and_manpower_resets() {
        let Some((_art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let Some(&lt) = lts.iter().find(|&&l| !oi::plan_lines(&s.world, l).is_empty()) else { return };
        let mut o = Organiser::new();
        o.lt = Some(lt);
        o.rep_click(&mut s, RepBtn::Orders);
        assert!(o.ord.open, "Orders shows the plans");
        assert_eq!(o.ord.view, Some(0));
        if let Some(&l2) = lts.iter().find(|&&l| oi::plan_lines(&s.world, l).is_empty()) {
            o.fire(&mut s, Btn::Person(l2), None, 0, 0);
            assert!(!o.ord.open, "a lieutenant without plans: the card closes");
            o.fire(&mut s, Btn::Person(lt), None, 0, 0);
            assert!(o.ord.open && o.ord.view == Some(0), "back: his plans again");
        }
        // B1: a new card after a card of three men starts at one
        o.ord_open_kind(&s, 7);
        assert_eq!((o.ord.view, o.ord.men, o.ord.person), (None, 1, None));
        o.ord.men = 3;
        o.ord_open_kind(&s, 7);
        assert_eq!(o.ord.men, 1);
        // run 82 m (player report): a Repeat (Priority, Wait) card does not make the next new card a Repeat card
        // (0x5B1D70 clears `+0x2DB5..+0x2DB8`)
        o.ord.flags = flag::PRIVATE | flag::PRIORITY | flag::WAIT | flag::REPEAT;
        o.ord_open_kind(&s, 7);
        assert_eq!(o.ord.flags, 0, "a new card starts as a single order");
        if let Some(&l3) = lts.iter().find(|&&l| l != lt) {
            o.ord.men = 3;
            o.fire(&mut s, Btn::Person(l3), None, 0, 0);
            assert!(o.ord.open && o.ord.view.is_none(), "the new-order card stays, now his");
            assert_eq!(o.ord.men, 1);
            o.fire(&mut s, Btn::Person(lt), None, 0, 0);
        }
        // the squad row part on the lieutenant with a squad hood and the fewest plans (time left for one more)
        let w = &s.world;
        let squad = |l: ObjId| -> Option<ObjId> {
            ["hoods", "hoods_a", "hoods_b"].iter().flat_map(|k| w.obj(l).child_list(k).to_vec()).find(|&h| squad_row(w, l, h))
        };
        let Some((lt, h)) = lts.iter().filter_map(|&l| squad(l).map(|h| (l, h))).min_by_key(|&(l, _)| oi::plan_lines(w, l).len()) else { return };
        // (his week cleared: Week 25.011's lieutenants have no time left for another order)
        for p in oi::plan_lines(&s.world, lt) {
            oi::cancel(&mut s.world, g, lt, p.id, &mut s.tick.next_order_id);
        }
        o.fire(&mut s, Btn::Person(lt), None, 0, 0);
        o.ord_open_kind(&s, 7);


        o.ord.men = 2;
        o.fire(&mut s, Btn::Person(h), None, 0, 0);
        assert_eq!((o.ord.person, o.ord.men, o.shown_card(&s)), (Some(h), 1, None), "his card, one man, no hood card");
        let name = crate::names::parts(&s.world, h).map(|(_, n, l)| format!("\"{n}\" {l}")).unwrap_or_default();
        assert_eq!(rows(&s, o.ord.person.unwrap_or(lt), 7, None)[0], name);
        // Confirm: the first card kind the lieutenant has time for
        let mut new = Vec::new();
        for &(kind, _) in oi::CARD_KINDS.iter() {
            o.ord_open_kind(&s, kind);
            o.fire(&mut s, Btn::Person(h), None, 0, 0);
            assert_eq!(o.ord.person, Some(h));
            let before: Vec<i32> = oi::plan_lines(&s.world, lt).iter().map(|p| p.id).collect();
            o.ord_click(&mut s, OrdBtn::Give);
            if o.box_text() == Some(crate::organiser::audit_card::again_text()) {
                o.top_answer(&mut s, 2);
            }
            new = oi::plan_lines(&s.world, lt).iter().enumerate().filter(|(_, p)| !before.contains(&p.id)).map(|(k, _)| k).collect();
            if !new.is_empty() {
                break;
            }
        }
        assert_eq!(new.len(), 1, "one plan given: {:?}", o.ord.msg);

        assert_eq!(sim::plans::world::plan_link(&s.world, lt, "plans_a.+0x58", new[0]), Some(h), "the plan's person");
        // the viewed card of that plan is his again (0x5B3440 finds his row)
        o.view_open(&s, lt, new[0]);
        assert_eq!(o.ord.person, Some(h));
    }

    /// Run 77 h: on the Lieutenants page the card's hit test 0x590940 tests neither the card's background nor its
    /// rows, nor (viewing mode) its option records; `Organiser_hit_regions` goes on to the clipboard 0x5903D0 and the
    /// page 0x58F810. Legacy: no background / target-row zones, a press on the card where the open clipboard lies
    /// under it hits the clipboard's background (zone 9), on a lieutenant tab the tab; a viewed card's Priority does
    /// not toggle. The Fan edition keeps the port's zones and the toggles.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn card_background_click_through() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.fan = false;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // run 78 i: the clipboard button after the card (its picker does not open the clipboard)
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(3)), Btn::Rep(RepBtn::Verb(4)), Btn::Clip(super::super::clipboard::ClipBtn::Open)] {
            let (x, y) = find(&o, b).unwrap();
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        assert!(o.ord.open && o.ord.view.is_none() && o.clip_is_open());
        let r = recs().unwrap();
        let sp = org_art::get().unwrap().sprite(r.bg.r800.file, u16::from(r.bg.r800.sprite)).unwrap();
        let (bx, by, bw, bh) = (o.ox + r.bg.r800.x, o.oy + r.bg.r800.y, i32::from(sp.w), i32::from(sp.h));
        let scan = |o: &Organiser| {
            let mut hits = Vec::new();
            for y in (by..by + bh).step_by(3) {
                for x in (bx..bx + bw).step_by(3) {
                    hits.push(((x, y), o.hit(x, y)));
                }
            }
            hits
        };
        let hits = scan(&o);
        assert!(!hits.iter().any(|h| matches!(h.1, Some(Btn::Ord(OrdBtn::Card | OrdBtn::Pick)))), "Legacy: no background / row zones");
        assert!(hits.iter().any(|h| matches!(h.1, Some(Btn::Ord(OrdBtn::Option(_))))), "placement: the options are zones");
        let clip = hits.iter().find(|h| h.1 == Some(Btn::Clip(super::super::clipboard::ClipBtn::Bg))).expect("the clipboard under the card").0;
        assert!(hits.iter().any(|h| matches!(h.1, Some(Btn::Person(_)))), "a lieutenant tab under the card's left edge");
        // the press on the clipboard's background under the card changes nothing
        let (flags, men) = (o.ord.flags, o.ord.men);
        o.click(&mut s, clip.0, clip.1);
        o.release(&mut s, clip.0, clip.1);
        assert!(o.ord.open && o.clip_is_open() && o.ord.flags == flags && o.ord.men == men);
        // Fan: the port's background and target row
        o.fan = true;
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Ord(OrdBtn::Card)).is_some() && find(&o, Btn::Ord(OrdBtn::Pick)).is_some());
        o.fan = false;
        // a viewed card: only Previous / Next / Edit
        let g = super::super::player_gang(&s);
        let lts = crate::organiser::reports::lt_slots(&s.world, g);
        let Some(&lt) = lts.iter().find(|&&l| !oi::plan_lines(&s.world, l).is_empty()) else { return };
        o.view_open(&s, lt, 0);
        o.draw(&mut f, &art, &s);
        let hits = scan(&o);
        assert!(hits.iter().all(|h| !matches!(h.1, Some(Btn::Ord(b)) if !matches!(b, OrdBtn::Edit | OrdBtn::View(_)))), "viewing: only Edit / Next / Previous");
        // Priority's place (from the Fan frame's zone): Legacy's press there does not toggle
        let p = Btn::Ord(OrdBtn::Option(oi::OPTIONS.iter().position(|p| p.1 == flag::PRIORITY).unwrap()));
        o.fan = true;
        o.draw(&mut f, &art, &s);
        let (px, py) = find(&o, p).expect("Fan: the toggles");
        o.fan = false;
        o.draw(&mut f, &art, &s);
        let vf = o.ord.view_flags;
        o.click(&mut s, px, py);
        o.release(&mut s, px, py);
        assert_eq!(o.ord.view_flags, vf, "Legacy: Priority on a viewed card does not toggle");
        assert_eq!(o.ord.view, Some(0));
    }

    /// Run 78 e: a press that `Organiser_hit_test` gives no zone reaches no window in the original (nothing lies
    /// behind the organiser in its layer), so the port drops it, and in help mode the help stays on there
    /// (main.rs, [`Organiser::takes_mouse`]): under a placing job card a spot without a record does not take the
    /// mouse, the card's Cancel and the clipboard under the card do.
    #[test]
    fn press_on_nothing_takes_no_window() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.fan = false;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        for b in [RepBtn::Orders, RepBtn::Cat(3), RepBtn::Verb(4)] {
            let (x, y) = find(&o, Btn::Rep(b)).unwrap();
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        assert!(o.placing_order());
        // the card's rectangle (55, 206)-(312, 330): a spot above the clipboard (y < 272) between the buttons
        let bare = (60..300).flat_map(|x| (215..265).map(move |y| (x, y))).find(|&(x, y)| o.hit(x, y).is_none()).expect("a bare spot on the card");
        assert!(!o.takes_mouse(&art, &s, bare.0, bare.1));
        let (cx, cy) = find(&o, Btn::Ord(OrdBtn::Open(false))).expect("Cancel");
        assert!(o.takes_mouse(&art, &s, cx, cy));
        let before = (o.ord.open, o.ord.flags, o.ord.men, o.clip_is_open());
        o.click(&mut s, bare.0, bare.1);
        o.release(&mut s, bare.0, bare.1);
        assert_eq!((o.ord.open, o.ord.flags, o.ord.men, o.clip_is_open()), before, "the press reaches nothing");
    }

    /// Run 78 e: 0x5E6C20 with Orders on and an order category open: the Pool item of the mode group is disabled
    /// (`+0x3ADC` = 2) and a hood list on the right page (5) gives way to the City Plan (its own
    /// `Organiser_set_pages(0, 2)`); without a category the Pool item comes back.
    #[test]
    fn order_category_closes_hood_list() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let press = |o: &mut Organiser, s: &mut Session, f: &mut Frame, b: Btn| {
            let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(s, x, y);
            o.release(s, x, y);
            o.draw(f, &art, s);
        };
        press(&mut o, &mut s, &mut f, Btn::Rep(RepBtn::Orders));
        press(&mut o, &mut s, &mut f, Btn::Mode(0));
        assert!(o.pool_on, "the hood list with Orders on (no category)");
        press(&mut o, &mut s, &mut f, Btn::Rep(RepBtn::Cat(0)));
        assert!(!o.pool_on && o.lt_right() == 2, "the category takes the hood list off (set_pages(0, 2))");
        assert!(find(&o, Btn::Mode(0)).is_none(), "Pool disabled while a category is open");
        // the latch holds on another page (the mode group is drawn there too) and goes once no category is open
        press(&mut o, &mut s, &mut f, Btn::Rep(RepBtn::Reports));
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Mode(0)).is_some(), "Pool back without a category");
    }
}
