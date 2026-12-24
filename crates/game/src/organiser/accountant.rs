// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accountant page (left page 7) beyond the staff card and the report tabs (run 29 piece F; docs/systems/ui.md
//! "Accountant page", ui_clipboard_lists.md).
//!
//! - **Right pages** (`Organiser_set_pages` 0x414BA0, field `+0x118`): the page opens as (7, 2) with an accountant,
//!   (7, 7) without one. Right page 2 (0x472AD0, records `+0x13D0` = 0x7AC7F0) and right page 4 (0x472E20, records
//!   `+0x13D8` = 0x7AC890, the same values) are the map page: the map view window (410, 51) 335×523, the tool group
//!   `+8` (City Plan / Rooftop View / Centre on HQ, zones 0x30B.., tooltips 217..), the overlay group `+0x18`
//!   (zones 0x30E.., tooltips 220..; item 1 disabled without lieutenants) and the button `+0x28` (718, 48) zone
//!   0xAC, which opens the map spread (0x414BA0(2, 2) / (4, 4); here the City Maps page). Right page 7 is the
//!   finance sheet (0x474F80, records `+0x13EC` = 0x7ADFB0; texts made by 0x51FA90).
//! - **Tab effects** (0x5E84B0, closing 0x5207F0): with an accountant every tab click first closes the open tab
//!   (0x5207F0: Finances → `+0x38DC` = 0 and right page 2; Bribes → clipboard closed; Police on Payroll → clipboard
//!   closed and the filter reset 0x50B660; Tax Evasion → `+0x38DE` = 0; Audit → `+0x38DB` = 0), then the same tab
//!   stays closed, another opens: Finances → right page 7 and `+0x38DC` = 1; Bribes / Police on Payroll → the
//!   clipboard and right page 4; Tax Evasion → `+0x38DE` = 1; Audit → `+0x38DB` = 1. Without an accountant 0x5207F0
//!   is not called (the Finances sheet stays shown when its tab is clicked again). Orders (zone 0x77) closes the tab
//!   with 0x5207F0 and clears `+0x38DC` / `+0x38DE` (not `+0x38DB`). The finance sheet's button (zone 0x92) and the
//!   Tax Evasion panel's button (zone 0x6E) close the open tab (with an accountant).
//! - **Tab states** (0x6004C0): Tax Evasion and Audit only for an accountant who is not arrested (`+0x84` bit 7, or
//!   bit 19 `+0x372E`); Audit only while his `+0xF4` (the audit target, set by the audit order's phase 2) is set. The
//!   Audit order (`+0x38E5`): 2 without an accountant or without lieutenants (`+0x138` = 0) and buildings
//!   (0x4125F0 at 0x6008AA: every byte of list 0x17's grid `+0x2F88` is 0, our buildings). Orders (`+0x1462`) is 2 without an accountant (0x601020).
//! - **Panels** on the left page (0x4747C0): Tax Evasion (`+0x38DE`, texts 0x51F450): "WEEK 1".."WEEK 8" with the
//!   accountant's tax cut history `+0xB0` walked back from `+0xF0`, "Not Covered" = gang `+0x830` (not below 0),
//!   button `+0x2DA` (zone 0x6E); Audit (`+0x38DB`, texts 0x51F620): the target's card (portrait `+0x44E`, plate
//!   `+0x452`, nickname, surname, the building at his home tile `+0x3E/+0x3F`, his wage `+0x7E`) and TAKINGS
//!   (`+0x138`), DECLARED (`+0x138 − +0x13C`), SHORTFALL (`+0x13C`). Nickname, surname and wage in mode 2 when
//!   `+0x37B4` (fear < hostility − 0x40 of the target towards the player's gang, 0x5A42B0 / 0x5A2AB0). The Police
//!   on Payroll officer card `+0x38DF` (0x51F1A0) and the Audit job card: audit_card.rs.
//! - **Tooltips** (the hit tests 0x62A6C0 / 0x62ACA0 set `+0x13BC` and the position `+0x104/+0x108`; `Organiser_update`
//!   0x58EFD0 requests it with 0x42B4C0): a button record's tooltip is its `+0xC` word at (x + 5, y − 10); a group's
//!   is `+0xE` + item at a position by the coordinate list (`org_rec::group_tip_at`). Disabled items keep their
//!   tooltip. Every page's drawn records give their tooltips (`org_rec::tips_begin`, run 31 piece H); the lieutenant
//!   tabs (tooltips `+0x13C4 + 0x66E` .. + 8) of a filled slot show the text `%s "%s" %s\n%s` instead (first name,
//!   nickname, surname, the team name `+0x160`; 0x42B510).

use super::reports::{Panel, RepUi};
use super::{clipboard::ClipBtn, Btn, Organiser, Page};
use crate::gfx::{Art, Frame};
use crate::org_art::{self, pe_slice};
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec, TextRec, Xy};
use crate::plan;
use crate::session::Session;
use sim::world::{ObjData, ObjId, World};
use std::sync::OnceLock;

/// Member `+0x13E8` (accountant left page, 800 set).
pub const ACC: u32 = 0x7AD758;
/// Member `+0x13EC` (finance sheet, right page 7).
pub const FIN: u32 = 0x7ADFB0;
/// Member `+0x13D0` (right page 2, 0x7AC7F0); right page 4's member `+0x13D8` (0x7AC890) holds the same values.
pub const MAP2: u32 = org_art::MAP_REC800_RIGHT;

/// Right page numbers (`+0x118`).
pub const RIGHT_MAP: u8 = 2;
pub const RIGHT_CLIP: u8 = 4;
pub const RIGHT_FIN: u8 = 7;

/// The finance sheet's value records in the order of the values ([`Sheet::vals`]) and their labels in draw order.
const FIN_VALS: [u32; 17] = [0x154, 0x180, 0x1AC, 0x1D8, 0x1EC, 0x218, 0x244, 0x270, 0x2F4, 0x320, 0x3BC, 0x3E8, 0x414, 0x34C, 0x378, 0x440, 0x29C];
const FIN_LABELS: [u32; 19] = [0x124, 0x13C, 0x168, 0x194, 0x1C0, 0x200, 0x22C, 0x258, 0x2DC, 0x308, 0x38C, 0x3A4, 0x3D0, 0x3FC, 0x334, 0x360, 0x428, 0x284, 0x2B0];
/// Risk levels of 0x51FA90.
static RISK: std::sync::LazyLock<[&str; 5]> = std::sync::LazyLock::new(|| ["None", "Low", "Medium", "High", formats::tables::ui_text::exe(0x79CFC0)]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AccBtn {
    /// Map page tool item 0..2 (zones 0x30B..0x30D) and overlay item 0..9 (0x30E..).
    MapTool(u8),
    MapOverlay(u8),
    /// The map page's button `+0x28` (zone 0xAC): the map spread.
    MapExpand,
    /// A click in the right page's map view.
    MapClick,
    /// Finance sheet button (zone 0x92) / Tax Evasion button (zone 0x6E): close the open tab.
    CloseTab,
    /// The Orders panel's Audit order (zone 0x2D9): the Audit job card, class 0x18 (0x5B1D70; audit_card.rs),
    /// whose target pick opens the clipboard in mode 2 with the filter 4 (People / Buildings off): "Your
    /// Lieutenants" / the businesses tab.
    AuditOrder,
    /// The Audit job card (audit_card.rs): its background / disabled parts (take the click), Cancel (zone 0xBB),
    /// an option bit (Priority / Wait), Confirm (0xBF), the target row (the pick again).
    Card,
    CardCancel,
    CardOption(u16),
    CardConfirm,
    CardPick,
    /// Viewing mode (`+0x2E34` = 0): Previous / Next Job Card (`+0x2E3C` ∓ 1, 0x5B1600 → 0x5B3440) and Edit Order.
    CardView(i32),
    CardEdit,
    /// The officer card's fire button (zone 0x6D, on the release: 0x5E8BA0 → 0x686B90).
    Fire,
    /// Yes / No of the Audit card's the repeat box box (on the release).
    BoxYes,
    BoxNo,
    /// The mode group's Vehicles (zone 0x2E4, 0x5E84B0 with `+0x3ADD` = 0): the accountant's vehicles on the
    /// Resources page (`+0x3B50` = 1, 0x5312D0; run 35 J).
    Vehicles,
    /// Fan edition: the business sheet's button and the sheet (bizsheet.rs).
    Biz(super::bizsheet::BizBtn),
    /// Run 80 g: the card's pay button (zone 0x6A, state `+0x1456`): the accountant's pay editor (0x418290 opens,
    /// 0x4172C0 commits with 0x680250).
    Pay,
}

/// A tooltip zone: (x, y, w, h) in drawing coordinates, the tooltip id and its position in frame pixels.
pub(super) type Tip = org_rec::RecTip;

/// The finance sheet values (organiser `+0x388C..+0x38D0`, 0x51FA90) and texts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Sheet {
    /// Legal, illegal, sales income, income total, outgoings total, profit, tax due, tax paid, total profit, money in
    /// safe, wages, bribes, purchases, assets (net worth − cash), total wealth (net worth), other costs, risky money.
    pub vals: [i32; 17],
    /// FBI suspicion of the player (`+0x38D0`) and the risk level text.
    pub fbi: i32,
    pub risk: &'static str,
    pub week: String,
    /// Gang `+0x51C` (0: the "unpaid" sprite `+0x454`, 1: `+0x45A`).
    pub wage_mode: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct AccUi {
    /// Right page `+0x118` (2, 4 or 7; 0 = not set yet).
    pub right: u8,
    /// `+0x38DC` finance sheet shown, `+0x38DE` Tax Evasion panel, `+0x38DB` Audit panel.
    pub fin: bool,
    pub tax: bool,
    pub audit: bool,
    /// The right page's map view.
    pub view: Option<plan::View>,
    /// The finance sheet of this visit (0x51FA90 runs on entering the page, 0x6004C0).
    pub sheet: Option<Sheet>,
    /// The map marks `+0x2D7C` (tiles, 0x50F3C0 / 0x50F050).
    pub marks: Vec<(i32, i32)>,
    /// Tooltip zones of the last draw (every page, in draw order).
    pub tips: Vec<Tip>,
    /// The lieutenant tab texts of the slots (0x58EFD0's `%s "%s" %s\n%s`), made at the last draw.
    pub lt_texts: Vec<String>,
    /// Fan (run 82 ao): the texts of the tooltip ids `org_rec::FAN_TIP + i` of the last draw.
    pub tip_texts: Vec<String>,
    /// The Audit job card (order placement with class 0x18, audit_card.rs).
    pub card: Option<super::audit_card::AuditCard>,
    /// The Police on Payroll officer card `+0x38DF` (its person `+0x374C`, 0x51F1A0).
    pub officer: Option<ObjId>,
    /// `+0x3728`: the accountant card's badge frame (record `+0x3E`, 0x629C20 in 0x4747C0): the rank 0x602FE0 of
    /// his `+0x10C` on entering the page (0x6004C0), the rank of the week (game `+0x86E8`, so 12) after a given
    /// Audit order, 0 after a failed one (0x5B9C00).
    pub badge: u8,
    /// Fan edition: the business sheet over right page 7 (bizsheet.rs).
    pub biz: super::bizsheet::BizUi,
    /// Orders (`+0x1462`) set to 2 (disabled) by the page's entry 0x601020 for an accountant who is arrested
    /// (`+0x372D` / `+0x372E`) or when there are no lieutenants (`+0x138` = 0) and no buildings of ours (0x4125F0);
    /// without an accountant it is disabled as well (drawn from [`accountant`]).
    pub orders_off: bool,
    /// Run 80 g: the pay editor `+0x38D9` (0x418290: the offer `+0x4138` = his wage paid `+0x7E`, button `+0x1456`
    /// pressed); closed by its own button (0x4172C0) and by leaving the page (0x414BA0 case 7), both commit it.
    pub pay: bool,
}

/// `Rank_of_time` 0x602FE0: `(t · 64 / (week length +0x86E4 / 60)) · 13 / 64` (the shift in 32 bits), at most 12,
/// at least 1 for a non-zero `t`.
pub fn rank_of_time(t: u32) -> u8 {
    let v = u64::from(t << 6) / u64::from(720_000u32 / 0x3C);
    let r = ((v * 13) >> 6).min(12) as u8;
    if t != 0 && r == 0 {
        1
    } else {
        r
    }
}

/// The page's records.
pub struct AccPage {
    pub no_acc: Pair<SprRec>,
    pub tips_btn: Vec<(Pair<BtnRec>, u16)>,
    pub tax_bg: [Pair<SprRec>; 2],
    pub tax_close: Pair<BtnRec>,
    pub tax_weeks: Vec<(Pair<TextRec>, String, Pair<TextRec>)>,
    pub tax_total: (Pair<TextRec>, String, Pair<TextRec>),
    pub audit_spr: [Pair<SprRec>; 4],
    pub audit_portrait: Pair<SprRec>,
    pub audit_plate: Pair<SprRec>,
    pub audit_labels: Vec<(Pair<TextRec>, String)>,
    pub audit_vals: [Pair<TextRec>; 3],
    /// Nickname, surname, building, wage.
    pub audit_texts: [Pair<TextRec>; 4],
    /// The officer card (0x4747C0 with `+0x38DF`): sprite `+0x22C`, portrait position `+0x232`, plate `+0x236`,
    /// texts first name `+0x23C`, surname `+0x250`, his payment `+0x264`, the lawyer's total `+0x278`, the fire
    /// button `+0x28C` (zone 0x6D).
    pub officer_spr: Pair<SprRec>,
    pub officer_portrait: Pair<SprRec>,
    pub officer_plate: Pair<SprRec>,
    pub officer_texts: [Pair<TextRec>; 4],
    pub officer_fire: Pair<BtnRec>,
    pub fin_bg: Pair<SprRec>,
    pub fin_close: Pair<BtnRec>,
    pub fin_frame: Pair<SprRec>,
    pub fin_head: Pair<SprRec>,
    pub fin_week: Pair<TextRec>,
    pub fin_wage: [Pair<SprRec>; 2],
    pub fin_labels: Vec<(Pair<TextRec>, String)>,
    pub fin_vals: Vec<Pair<TextRec>>,
    pub fin_risk: Pair<TextRec>,
    /// Map page records: tool group, overlay group, button, and the view rectangle (800, 640).
    pub map_tools: Group,
    pub map_overlays: Group,
    pub map_btn: Pair<BtnRec>,
    pub map_rect: ([i32; 4], [i32; 4]),
    /// Tooltip ids of the groups (`+0xE`): report tabs, Audit order, map tools, overlays.
    pub tip_tabs: u16,
    pub tip_audit: u16,
    pub tip_tools: u16,
    pub tip_overlays: u16,
    pub tip_map_btn: u16,
    pub tip_fin_close: u16,
    /// Run 80 g: the pay editor (member `+0x13EC`, drawn by 0x471280 under `+0x38D9`): panel `+0x32`, Increase
    /// `+0x38` (zone 0x9E), Decrease `+0x46` (0x9F), the offer (pos `+0x54`, size `+0x58`, digits `+0x5C`), the
    /// cash panel `+0xB6` and the cash (`+0xBC` / `+0xC0` / `+0xC4`): the lawyer's layout 0x2C further on.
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

fn xy(b: &[u8]) -> Option<Xy> {
    (b.len() >= 4).then(|| (i32::from(i16::from_le_bytes([b[0], b[1]])), i32::from(i16::from_le_bytes([b[2], b[3]]))))
}

fn u16_at(exe: &[u8], va: u32) -> Option<u16> {
    pe_slice(exe, va, 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

/// The C string at the pointer `va + 0x14` of a label record (0x629FC0).
fn label(exe: &[u8], va: u32) -> Option<String> {
    if let Some(s) = formats::tables::ui_text::independent_word(va) {
        return Some(s.into());
    }
    let p = pe_slice(exe, va + 0x14, 4)?;
    let ptr = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    let b = pe_slice(exe, ptr, 40)?;
    let n = b.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&b[..n]).into_owned())
}

impl AccPage {
    pub fn load(exe: &[u8]) -> Option<AccPage> {
        let s = |m: u32, o: u32| read(exe, m, o, SprRec::parse);
        let t = |m: u32, o: u32| read(exe, m, o, TextRec::parse);
        let b = |m: u32, o: u32| read(exe, m, o, BtnRec::parse);
        let lab = |m: u32, o: u32| Some((t(m, o)?, label(exe, m + o)?));
        let p = |m: u32, o: u32| read(exe, m, o, xy);
        let rect = |va: u32| -> Option<[i32; 4]> {
            let b = pe_slice(exe, va, 8)?;
            Some([0, 2, 4, 6].map(|o| i32::from(i16::from_le_bytes([b[o], b[o + 1]]))))
        };
        let tips_btn = [0x1C2u32, 0x1D0, 0xCC, 0xDA, 0xE8, 0xF6]
            .iter()
            .map(|&o| Some((b(ACC, o)?, u16_at(exe, ACC + o + 0xC)?)))
            .chain([(org_rec::lt::MEMBER800, 0x81Au32)].iter().map(|&(m, o)| Some((b(m, o)?, u16_at(exe, m + o + 0xC)?))))
            .collect::<Option<Vec<_>>>()?;
        Some(AccPage {
            no_acc: s(ACC, 0x20)?,
            tips_btn,
            tax_bg: [s(ACC, 0x29A)?, s(ACC, 0x2D4)?],
            tax_close: b(ACC, 0x2DA)?,
            tax_weeks: (0..8).map(|k| Some((t(ACC, 0x2E8 + 0x18 * k)?, label(exe, ACC + 0x2E8 + 0x18 * k)?, t(ACC, 0x3A8 + 0x14 * k)?))).collect::<Option<_>>()?,
            tax_total: (t(ACC, 0x2A8)?, label(exe, ACC + 0x2A8)?, t(ACC, 0x2C0)?),
            audit_spr: [s(ACC, 0x4D6)?, s(ACC, 0x4DC)?, s(ACC, 0x4E2)?, s(ACC, 0x4E8)?],
            audit_portrait: s(ACC, 0x44E)?,
            audit_plate: s(ACC, 0x452)?,
            audit_labels: [0x4F0, 0x508, 0x520].iter().map(|&o| lab(ACC, o)).collect::<Option<_>>()?,
            audit_vals: [t(ACC, 0x538)?, t(ACC, 0x54C)?, t(ACC, 0x560)?],
            audit_texts: [t(ACC, 0x46C)?, t(ACC, 0x480)?, t(ACC, 0x4C2)?, t(ACC, 0x4AE)?],
            officer_spr: s(ACC, 0x22C)?,
            officer_portrait: s(ACC, 0x232)?,
            officer_plate: s(ACC, 0x236)?,
            officer_texts: [t(ACC, 0x23C)?, t(ACC, 0x250)?, t(ACC, 0x264)?, t(ACC, 0x278)?],
            officer_fire: b(ACC, 0x28C)?,
            fin_bg: s(FIN, 0x2C)?,
            fin_close: b(FIN, 0xF4)?,
            fin_frame: s(FIN, 0x11C)?,
            fin_head: s(FIN, 0x102)?,
            fin_week: t(FIN, 0x108)?,
            fin_wage: [s(FIN, 0x454)?, s(FIN, 0x45A)?],
            fin_labels: FIN_LABELS.iter().map(|&o| lab(FIN, o)).collect::<Option<_>>()?,
            fin_vals: FIN_VALS.iter().map(|&o| t(FIN, o)).collect::<Option<_>>()?,
            fin_risk: t(FIN, 0x2C8)?,
            map_tools: Group::load(exe, MAP2, 8)?,
            map_overlays: Group::load(exe, MAP2, 0x18)?,
            map_btn: b(MAP2, 0x28)?,
            map_rect: (rect(MAP2)?, rect(MAP2 - org_art::SET_LEN)?),
            tip_tabs: u16_at(exe, ACC + 0x1DE + 0xE)?,
            tip_audit: u16_at(exe, ACC + 0x1EE + 0xE)?,
            tip_tools: u16_at(exe, MAP2 + 8 + 0xE)?,
            tip_overlays: u16_at(exe, MAP2 + 0x18 + 0xE)?,
            tip_map_btn: u16_at(exe, MAP2 + 0x28 + 0xC)?,
            tip_fin_close: u16_at(exe, FIN + 0xF4 + 0xC)?,
            pay_panel: s(FIN, 0x32)?,
            pay_up: b(FIN, 0x38)?,
            pay_down: b(FIN, 0x46)?,
            pay_pos: p(FIN, 0x54)?,
            pay_size: p(FIN, 0x58)?,
            pay_digits: s(FIN, 0x5C)?,
            cash_panel: s(FIN, 0xB6)?,
            cash_pos: p(FIN, 0xBC)?,
            cash_size: p(FIN, 0xC0)?,
            cash_digits: s(FIN, 0xC4)?,
        })
    }
}

pub(super) fn page_recs() -> Option<&'static AccPage> {
    static R: OnceLock<Option<AccPage>> = OnceLock::new();
    R.get_or_init(|| org_art::exe().and_then(|e| AccPage::load(&e))).as_ref()
}

/// The player's accountant (gang `+0x488`).
pub(super) fn accountant(s: &Session) -> Option<ObjId> {
    s.world.obj(super::player_gang(s)).child_list("t1a").first().copied()
}

/// `+0x372D` / `+0x372E` (0x6004C0): the accountant is arrested (`+0x84` bit 7) or has bit 19.
pub(super) fn acc_out(w: &World, acc: ObjId) -> bool {
    w.obj(acc).data.hood_base().is_some_and(|h| h.flags & 0x80080 != 0)
}

/// The accountant's audit target (`+0xF4`, set by the audit order's phase 2, `sim::tick::accountant_orders`).
pub(super) fn audit_target(w: &World, acc: ObjId) -> Option<ObjId> {
    w.obj(acc).link("+0xF4").and_then(|r| r.obj()).filter(|&t| !w.is_removed(t))
}

/// `0x6DEB20`: the gang's "risky money": 0 without the FBI, with illegal income `+0x4F4` < 0 or without FBI
/// suspicion of the gang (`+0x190 + 4 · +0xF8`); else with k = 16 / 8 / 10 for a human gang at difficulty 0 / 2 /
/// other (a computer gang: 14 at 2, else 10), c = max(legal `+0x4F0` · k / 10, 100), s = the accountant's
/// intelligence · 2 / 3 (none or 0: 1): `trunc(c · (illegal / c − (s · 0.12 + 9.88)))`, not below 0.
pub fn risky_money(w: &World, slot: usize) -> i32 {
    let gd = sim::week::gang_data(w, slot);
    let gi = usize::from(gd.gang_index);
    let Some(fbi) = sim::gang_ai_officials::fbi_suspicion(w, gi) else { return 0 };
    let illegal = gd.illegal_income as i32;
    if illegal < 0 || fbi <= 0 {
        return 0;
    }
    let diff = sim::week::difficulty_byte(w);
    let k = if !sim::week::gang_is_ai(w, gi) {
        match diff {
            0 => 16,
            2 => 8,
            _ => 10,
        }
    } else if diff == 2 {
        14
    } else {
        10
    };
    let c = ((gd.legal_income as i32).wrapping_mul(k) / 10).max(100);
    let acc = w.obj(w.gangs[slot].boss).child_list("t1a").first().copied();
    let mut sk = acc.and_then(|a| w.obj(a).data.hood_base()).map_or(0, |h| i32::from(h.intelligence) * 2 / 3);
    if sk == 0 {
        sk = 1;
    }
    let x = f64::from(sk) * 0.12 + 9.88;
    let r = f64::from(c) * (f64::from(illegal / c) - x);
    (r as i32).max(0)
}

/// The risk level of 0x51FA90 from the FBI suspicion `v` and the gang's own suspicion `+0x7C`.
pub fn risk_level(v: i32, sus: i16) -> usize {
    let b = match v {
        0 => 0,
        v if v < 0x15 => 1,
        v if v <= 0x28 => 2,
        v if v <= 0x3C => 3,
        _ => 4,
    };
    match sus {
        s if s < 50 => 0,
        s if s < 100 => b.max(1),
        s if s < 150 => b.max(2),
        s if s < 200 => b.max(3),
        _ => 4,
    }
}

/// The finance sheet (0x51FA90) of the player's gang. The net worth (0x6DD2A0) is taken on a copy of the World
/// (the original's net worth leaves `+0x56` changes on the businesses; the sheet is made when the page opens).
pub(super) fn sheet(w: &World, slot: usize) -> Sheet {
    let gd = sim::week::gang_data(w, slot);
    let v = |x: u32| x as i32;
    let income = v(gd.legal_income).wrapping_add(v(gd.illegal_income)).wrapping_add(v(gd.other_income));
    let outgo = v(gd.f_500).wrapping_add(v(gd.f_504)).wrapping_add(v(gd.f_508)).wrapping_add(v(gd.wages));
    let profit = income.wrapping_sub(outgo);
    let cash = v(gd.cash);
    let worth = sim::week::net_worth(&mut w.clone(), slot).total();
    let fbi = sim::gang_ai_officials::fbi_suspicion(w, usize::from(w.values.g_505)).unwrap_or(0);
    let sus = w.obj(w.gangs[slot].boss).data.hood_base().map_or(0, |h| h.suspicion as i16);
    let set = &w.game.settings.g_25a8;
    let week = if set[0] as u8 == 3 { format!("Week {} of {}", w.week() + 1, set[3] as i32) } else { format!("Week {}", w.week() + 1) };
    Sheet {
        vals: [
            v(gd.legal_income),
            v(gd.illegal_income),
            v(gd.other_income),
            income,
            outgo,
            profit,
            v(gd.tax),
            v(gd.tax_paid),
            profit.wrapping_sub(v(gd.tax_paid)),
            cash,
            v(gd.wages),
            v(gd.f_500),
            v(gd.f_508),
            worth.wrapping_sub(cash),
            worth,
            v(gd.f_504),
            risky_money(w, slot),
        ],
        fbi,
        risk: RISK[risk_level(fbi, sus)],
        week,
        wage_mode: gd.wage_mode.0,
    }
}

/// The eight weeks of the Tax Evasion panel (0x51F450): the accountant's tax cut history `+0xB0` (16 × i32) from
/// the index `+0xF0` backwards.
pub fn tax_weeks(w: &World, acc: ObjId) -> [i32; 8] {
    let ObjData::T1A(a) = &w.obj(acc).data else { return [0; 8] };
    let h = |i: usize| i32::from_le_bytes(a.tax_cut_history[4 * i..4 * i + 4].try_into().unwrap());
    std::array::from_fn(|k| h((usize::from(a.tax_cut_index) + 16 - k % 16) % 16))
}

/// A text record drawn in mode `mode` (`Org_draw_text_rec` 0x6298E0).
fn text(f: &mut Frame, art: &Art, oa: &org_art::OrgArt, rec: Pair<TextRec>, mode: usize, ox: i32, oy: i32, t: &str) {
    let prev = art.ink.get();
    art.ink.set(Some(oa.ink(rec.r800.ink[mode.min(2)].0)));
    let (x, y) = rec.at(f, ox, oy);
    f.text(art, x, y, t);
    art.ink.set(prev);
}

impl Organiser {
    /// Entering the page (0x414BA0 → 0x601020 / 0x6004C0): Reports on, no tab; without an accountant Finances open
    /// with the sheet on right page 7, Orders disabled. Then 0x414BA0's restore (run 76 a): the Reports / Orders
    /// panel and the order category saved when the page was left before come back (jobcard.rs
    /// `staff_pages_restore`), and its tail: with an accountant, Orders on and no job card shown, a non-empty queue
    /// (`OrderQueue_count` 0x569220 of `+0x88`) gets `Org_jobcard_view` 0x5B3440(−1, 0): the viewing card on his
    /// first queued order ([`Self::audit_view`]; an index `+0x2E3C` at or past the count closes it).
    pub(super) fn acc_enter(&mut self, s: &Session) {
        self.acc_entry(s, None);
    }

    /// Back from the map spreads (run 77 b): the City Plan spread's / Rooftop spread's Close Page
    /// (`Organiser_set_pages(1, 2)` / `(1, 4)`, 0x5E52D0 / 0x5E5920) with the previous left page `+0x11C` = 7. Only
    /// 0x414BA0's own entry runs (0x601020, the restore, the tail), not the nav tabs' 0x6004C0 / 0x5B1B60(0): the
    /// job card stays (`+0x2DCC`: Orders on, and the report tab `+0x14CC` kept from the leave, which did not reset
    /// it for left page 2 / 4), the gang `+0x14D0` stays, the finance sheet and badge of the visit stay, and the
    /// right page is the spread's (`right` 2 / 4). Without an accountant 0x601020 still opens Finances (`+0x38DC`,
    /// tab 0) but the right page stays 2 / 4, since 0x414BA0 forces right page 7 only for a call with left page 7
    /// itself, before 1 becomes `+0x11C` (BUGS.md GU22; the fix shows the sheet as the nav tab does).
    pub(super) fn acc_back(&mut self, s: &Session, right: u8) {
        self.acc_entry(s, Some(right));
    }

    fn acc_entry(&mut self, s: &Session, back: Option<u8>) {
        let has = accountant(s).is_some();
        let out = accountant(s).is_some_and(|a| acc_out(&s.world, a));
        let live = self.rep.clone();
        let card = if back.is_some() { self.acc.card.take() } else { None };
        // 0x601020: Orders 2 for an arrested accountant, or (no card shown) without lieutenants and buildings
        let orders_off = match accountant(s) {
            None => true,
            Some(_) if out => true,
            Some(_) if card.is_some() => false,
            Some(_) => {
                let lts = !s.world.obj(super::player_gang(s)).child_list("t1f_a").is_empty();
                !lts && sim::plans::gcount(&self.targets_for(s).grids[0x17]) == 0
            }
        };
        self.rep = RepUi::default();
        // 0x601020 opens Finances (`+0x38DC` = 1) on every entry, with or without an accountant (docs/systems/ui.md
        // "Accountant page": "0x601020: Reports on, Orders 2, Finances open"), so right page 7 shows the sheet with
        // the Finances tab pressed; measured against the original's own organiser, docs/ui-parity.md fourth round.
        self.acc.fin = true;
        if has { self.rep.tab = Some(0) }
        if let Some(right) = back {
            // the leave (0x5207F0) closed the tab's effects; 0x601020 touches only the buttons and Finances
            self.acc.right = if !has && crate::fixes::global().has("GU22") { RIGHT_FIN } else { right };
            self.rep.gang = live.gang;
        } else {
            self.acc.tax = false;
            self.acc.audit = false;
            self.acc.pay = false;
            // `Organiser_set_pages` 0x414BA0 forces right page 7 for a call with left page 7 (docs/systems/ui.md
            // "Accountant page": "(0x414BA0 forces right 7)"; measured on the original's own organiser: entering left
            // page 7 from page 0xB leaves `+0x118` = 7 whether the call passed 7 or 2, docs/ui-parity.md fourth
            // round). The map page is the Close Page button's state, not the entry's.
            self.acc.right = RIGHT_FIN;
            self.acc.sheet = None;
            self.acc.marks.clear();
            self.acc.card = None;
            self.acc.officer = None;
            self.acc.biz = Default::default();
            self.acc.badge = accountant(s).map_or(0, |a| match &s.world.obj(a).data {
                sim::world::ObjData::T1A(t) => rank_of_time(t.f_10c),
                _ => 0,
            });
        }
        if !has {
            self.rep.tab = Some(0);
        }
        // the job card shown: 0x601020 puts Orders on and leaves the tab (an accountant who is not arrested)
        if let Some(c) = card {
            self.acc.card = Some(c);
            if has && !out {
                self.rep.panel = Panel::Orders;
                self.rep.tab = live.tab;
            }
        }
        self.acc.orders_off = orders_off;
        let saved = self.acc_saved.clone();
        self.staff_pages_restore(saved.as_ref(), !orders_off);
        // the tail (`+0x371C`, `+0x1462` = 1, `+0x2DCC` = 0, 0x569220 != 0)
        if let Some(a) = accountant(s) {
            if self.rep.panel == Panel::Orders && self.acc.card.is_none() && !sim::order_issue::accountant_queue(&s.world, a).is_empty() {
                self.audit_view(s, self.card_index);
            }
        }
    }

    /// Run 80 g: the accountant's pay editor (`+0x38D9`, 0x471280 from member `+0x13EC`), as the lawyer's
    /// ([`Organiser::law_pay_draw`]): the panel (it takes the clicks it covers, zone 10), Increase / Decrease (zones
    /// 0x9E / 0x9F, held), the offer `+0x4138`, the cash panel and the gang's cash `+0x514`.
    pub(super) fn acc_pay_draw(&mut self, f: &mut Frame, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        if !self.acc.pay {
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

    /// 0x5207F0: closes the effects of the open report tab.
    pub(super) fn acc_close_tab(&mut self) {
        match self.rep.tab {
            Some(0) => {
                self.acc.fin = false;
                self.acc.biz.open = false;
                self.acc.right = RIGHT_MAP;
            }
            Some(1) => self.clip.open = false,
            Some(2) => {
                self.clip.open = false;
                self.clip.payroll_stale = false;
                self.acc.officer = None;
            }
            Some(3) => self.acc.tax = false,
            Some(4) => self.acc.audit = false,
            _ => {}
        }
    }

    /// A click on the accountant panel (0x5E84B0).
    pub(super) fn acc_click(&mut self, s: &Session, b: ClipBtn) {
        let has = accountant(s).is_some();
        match b {
            ClipBtn::AccReports if self.rep.panel != Panel::Reports => self.rep = RepUi::default(),
            ClipBtn::AccOrders if self.rep.panel != Panel::Orders && has && !self.acc.orders_off => {
                self.acc_close_tab();
                self.acc.fin = false;
                self.acc.tax = false;
                self.rep = RepUi { panel: Panel::Orders, ..Default::default() };
                // 0x5E84B0 case 0x77 ends with 0x5B3440(−1, 0): the viewing card on the queue (run 76 a)
                self.audit_view(s, self.card_index);
            }
            ClipBtn::AccTab(t) => {
                if has {
                    self.acc_close_tab();
                }
                if self.rep.tab == Some(t) {
                    self.rep.tab = None;
                    return;
                }
                self.rep.tab = Some(t);
                match t {
                    0 => {
                        self.acc.right = RIGHT_FIN;
                        self.acc.fin = true;
                    }
                    1 | 2 => {
                        if t == 1 {
                            self.clip_hold();
                            self.clip.open(s, None, 3);
                        } else {
                            self.clip.open_payroll(s);
                        }
                        if self.clip.open {
                            self.acc.right = RIGHT_CLIP;
                        }
                    }
                    3 => self.acc.tax = true,
                    _ => self.acc.audit = true,
                }
            }
            _ => {}
        }
    }

    pub(super) fn acc_btn(&mut self, s: &mut Session, b: AccBtn, x: i32, y: i32) -> super::Click {
        match b {
            AccBtn::CloseTab => {
                if accountant(s).is_some() {
                    self.acc_close_tab();
                    self.rep.tab = None;
                }
            }
            AccBtn::MapExpand => {
                // (2, 2): the City Plan spread
                self.page = Page::Maps;
                self.ltmap.spread = false;
                self.clip.open = false;
            }
            AccBtn::MapTool(2) => {
                let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
                if let (Some(v), true) = (&mut self.acc.view, p.x >= 0) {
                    v.centre(plan::plan_px(p.x, 48), plan::plan_px(p.y, 48), &s.world);
                }
            }
            AccBtn::AuditOrder => self.audit_open(s),
            // run 80 g, zone 0x6A (0x5E84B0): 0x418290 opens (offer = his wage paid), 0x4172C0 commits (0x680250)
            AccBtn::Pay => {
                if self.acc.pay {
                    self.acc.pay = false;
                    self.pay_close(s);
                } else if let Some(a) = accountant(s) {
                    self.pay_close(s);
                    let paid = sim::hoods::wage_state(&s.world, a).map_or(0, |ws| ws.paid);
                    self.pay_edit = Some((a, i32::from(paid)));
                    self.acc.pay = true;
                }
            }
            AccBtn::Biz(b) => self.bsheet_btn(s, b),
            AccBtn::Vehicles => {
                if let Some(a) = accountant(s) {
                    self.staff_vehicles(a, Page::Accountant);
                }
            }
            // the lawyer's job card uses the same records (law_card.rs)
            AccBtn::Card | AccBtn::CardCancel | AccBtn::CardOption(_) | AccBtn::CardConfirm | AccBtn::CardPick | AccBtn::CardView(_) | AccBtn::CardEdit | AccBtn::BoxYes | AccBtn::BoxNo
                if self.law_card_shown() =>
            {
                // run 77 f: also on the map spreads (0x590940 / 0x5B10E0 / 0x5B1600 run on left pages 2 / 4)
                self.law_card_btn(s, b)
            }
            AccBtn::Card | AccBtn::CardCancel | AccBtn::CardOption(_) | AccBtn::CardConfirm | AccBtn::CardPick | AccBtn::CardView(_) | AccBtn::CardEdit | AccBtn::Fire | AccBtn::BoxYes | AccBtn::BoxNo => self.audit_btn(s, b),
            // 0x5E5690 zone 0x30C: the plan's pick for the Rooftop View on / off; its press opens right page 4 there
            // (the Rooftop View window on every left page, ltmap.rs)
            AccBtn::MapTool(1) => self.plan_pick_toggle(false),
            // 0x30B: the pick off (0x4000000)
            AccBtn::MapTool(_) => self.ltmap.pick = None,
            // 0x5E5690: 0x4EBF00, Lieutenant's Area with the card's lieutenant (message 0x11 / 8)
            AccBtn::MapOverlay(i) => self.overlay_press(s, i, false),
            AccBtn::MapClick => {
                let small = self.small;
                let frame = move |x: i32, y: i32| if small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
                let (fx, fy) = frame(x, y);
                // the Rooftop View pick's press (message 0x16, ltmap.rs): right page 4 centred there. First (run 77 g):
                // 0x4EC770 runs the select press 0x4ED9B0 and the drag 0x4ED310 only while the pick `+0x128` is off
                if self.plan_pick_press(s, fx, fy, false) {
                    self.law.drag = None;
                    return super::Click::None;
                }
                // the Employ Police card in placement: the release paints the dragged blocks (law_card.rs)
                if self.page == Page::Lawyer && self.law_placing_police() {
                    let anchor = self.law.drag.take().map(|(x, y)| frame(x, y));
                    self.law_plan_click(s, fx, fy, anchor, false);
                    return super::Click::None;
                }
                // the job card's select modes (cardsel.rs): 1 / 5 on the press, 3 / 4 / 7 on the drag's release
                let anchor = self.law.drag.take().map(|(x, y)| frame(x, y));
                if self.card_plan_click(s, fx, fy, anchor, false) {
                    return super::Click::None;
                }
                // the job card's select mode 1 on the plan (0x4ED9B0; ltmap.rs `card_map_pick`): the target building
                let tile = self.acc.view.and_then(|v| v.to_plan(fx, fy)).map(|(px, py)| (px * 5 / plan::BLOCK, py * 5 / plan::BLOCK));
                if let Some(t) = tile {
                    if self.card_map_pick(s, t) {
                        return super::Click::None;
                    }
                }
                // a plain press: the original (0x4EC770) only shows the block label (run 76 a); the Fan edition also
                // centres the plan on the pressed point (docs/fan_hires.md, front end only)
                if self.fan {
                    if let Some(v) = &mut self.acc.view {
                        if let Some((px, py)) = v.to_plan(fx, fy) {
                            v.centre(px, py, &s.world);
                        }
                    }
                }
            }
        }
        super::Click::None
    }

    /// A button's tooltip zone with tooltip `id` on the box `r` (0x62A6C0; the drawn records add their own,
    /// `org_rec::draw_btn`).
    pub(super) fn tip_btn(&mut self, f: &Frame, b: Pair<BtnRec>, id: u16, r: (i32, i32, i32, i32)) {
        let (x, y) = if f.small { (b.r640.x, b.r640.y) } else { (self.ox + b.r800.x, self.oy + b.r800.y) };
        let help = if f.small { b.r640.help } else { b.r800.help };
        org_rec::tip_push(Tip { r, id, at: (x + 5, y - 10), help });
    }

    /// A group's tooltip zones with tooltips `id` + item on the item boxes (0x62ACA0).
    pub(super) fn tip_group(&mut self, f: &Frame, g: &Group, id: u16, boxes: &[(i32, i32, i32, i32)]) {
        let (r, items) = if f.small { (g.rec.r640, &g.items.r640) } else { (g.rec.r800, &g.items.r800) };
        let (gx, gy) = if f.small { (r.x, r.y) } else { (self.ox + r.x, self.oy + r.y) };
        let wh = org_art::get().and_then(|oa| oa.sprite(r.file, u16::from(r.pressed))).map_or((0, 0), |s| (i32::from(s.w), i32::from(s.h)));
        for (i, (&bx, &d)) in boxes.iter().zip(items.iter()).enumerate() {
            let help = if r.help == 0 { 0 } else { r.help + i as u16 };
            org_rec::tip_push(Tip { r: bx, id: id + i as u16, at: org_rec::group_tip_at(r.list, (gx, gy), d, wh), help });
        }
    }

    /// The help id under (mx, my) (frame coordinates): `+0x13BE` of the record hit, 0x5FDEF0 (help mode).
    pub fn org_help(&self, mx: i32, my: i32) -> i32 {
        let (x, y) = if self.small { Frame::unmap(mx, my) } else { (mx, my) };
        self.acc.tips.iter().rev().find(|t| x >= t.r.0 && y >= t.r.1 && x < t.r.0 + t.r.2 && y < t.r.1 + t.r.3).map_or(0, |t| i32::from(t.help))
    }

    /// The tooltip under (mx, my) (frame coordinates): `Organiser_update` 0x58EFD0 with the hit tests' `+0x13BC` /
    /// `+0x104`: the id and its position (frame pixels), or for a lieutenant tab of a filled slot (tooltip ids
    /// `+0x13C4 + 0x66E` .. + 8) the text of 0x58EFD0 (0x42B510).
    pub fn org_tooltip(&self, mx: i32, my: i32) -> Option<(u16, Option<String>, (i32, i32))> {
        let (x, y) = if self.small { Frame::unmap(mx, my) } else { (mx, my) };
        let t = self.acc.tips.iter().rev().find(|t| x >= t.r.0 && y >= t.r.1 && x < t.r.0 + t.r.2 && y < t.r.1 + t.r.3).filter(|t| t.id != 0)?;
        let lt0 = org_rec::lt_tabs().map(|l| if self.small { l.group.rec.r640.tip } else { l.group.rec.r800.tip });
        let text = lt0.filter(|&b| (b..b + 8).contains(&t.id)).and_then(|b| self.acc.lt_texts.get(usize::from(t.id - b))).cloned();
        // In the independent book a blank Pool key can look like an empty roster.
        // Explain the temporary order lock without changing which keys take a click.
        if t.id == 399 && self.pool_lock && self.page == Page::Lieutenants && org_art::game_dir().is_some_and(|g| g.is_independent()) {
            return Some((t.id, Some("Hood pool: switch to Reports first".into()), t.at));
        }
        // Fan text tooltips (run 82 ao)
        let text = text.or_else(|| t.id.checked_sub(org_rec::FAN_TIP).and_then(|i| self.acc.tip_texts.get(usize::from(i))).cloned());
        Some((t.id, text, t.at))
    }

    /// The accountant page without its card: the "no accountant" sprite `+0x20`.
    pub(super) fn acc_no_card(&mut self, f: &mut Frame) {
        if let (Some(oa), Some(r)) = (org_art::get(), page_recs()) {
            org_rec::draw_spr(f, oa, r.no_acc, 0, self.ox, self.oy);
        }
    }

    /// Tooltips of the card's buttons, Reports / Orders and the clipboard button (records of 0x4747C0).
    pub(super) fn acc_tips(&mut self, f: &Frame, s: &Session) {
        let Some(r) = page_recs() else { return };
        let has = accountant(s).is_some();
        for (k, &(b, id)) in r.tips_btn.iter().enumerate() {
            // the card's four buttons only with the card
            if (2..6).contains(&k) && !has {
                continue;
            }
            let bb = if f.small { b.r640 } else { b.r800 };
            let (x, y) = if f.small { (org_rec::virt_640(bb.x), org_rec::virt_640(bb.y)) } else { (self.ox + bb.x, self.oy + bb.y) };
            let size = org_art::get().and_then(|oa| oa.sprite(org_art::file::LT_LEFT, u16::from(bb.sprite[0]))).map_or((24, 24), |sp| (i32::from(sp.x) + i32::from(sp.w), i32::from(sp.y) + i32::from(sp.h)));
            self.tip_btn(f, b, id, (x, y, size.0, size.1));
        }
    }

    /// The left page's panels (0x4747C0): Tax Evasion and Audit.
    pub(super) fn acc_panels(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        let Some(acc) = accountant(s) else { return };
        if self.acc.tax {
            for &sp in &r.tax_bg {
                org_rec::draw_spr(f, oa, sp, 0, ox, oy);
            }
            for ((lrec, l, vrec), v) in r.tax_weeks.iter().zip(tax_weeks(w, acc)) {
                text(f, art, oa, *lrec, 0, ox, oy, l);
                text(f, art, oa, *vrec, 0, ox, oy, &sim::building_window::text::money(v));
            }
            let hidden = sim::week::gang_data(w, s.player()).hidden_tax.0.unwrap_or(0) as i32;
            text(f, art, oa, r.tax_total.0, 0, ox, oy, &r.tax_total.1);
            text(f, art, oa, r.tax_total.2, 0, ox, oy, &sim::building_window::text::money(hidden.max(0)));
            let bx = org_rec::draw_btn_b4(f, oa, r.tax_close, 0, ox, oy);
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(AccBtn::CloseTab)));
        }
        if self.acc.audit {
            if let Some(t) = audit_target(w, acc) {
                org_rec::draw_spr(f, oa, r.audit_spr[0], 0, ox, oy);
                for &sp in &r.audit_spr[1..] {
                    org_rec::draw_spr(f, oa, sp, 0, ox, oy);
                }
                for (lrec, l) in &r.audit_labels {
                    text(f, art, oa, *lrec, 0, ox, oy, l);
                }
                let (a, b) = match &w.obj(t).data {
                    ObjData::T1F(p) => (p.base.f_138 as i32, p.base.f_13c as i32),
                    ObjData::T1C(p) => (p.f_138 as i32, p.f_13c as i32),
                    _ => (0, 0),
                };
                for (rec, v) in r.audit_vals.iter().zip([a, a.wrapping_sub(b), b]) {
                    text(f, art, oa, *rec, 0, ox, oy, &sim::building_window::text::money(v));
                }
                let (px, py) = r.audit_portrait.at(f, ox, oy);
                self.faces.draw(f, &oa.rgb, w, t, px, py);
                org_rec::draw_spr(f, oa, r.audit_plate, 0, ox, oy);
                // `+0x37B4` (0x51F620): fear < hostility − 0x40 → mode 2 for nickname, surname and wage
                let m = if super::audit_card::hostile_mode(w, t, s.player()) { 2 } else { 0 };
                if let Some((_, nick, last)) = crate::names::parts(w, t) {
                    text(f, art, oa, r.audit_texts[0], m, ox, oy, &nick);
                    text(f, art, oa, r.audit_texts[1], m, ox, oy, &last);
                }
                if let Some(a) = w.obj(t).data.actor() {
                    let c = super::clipboard::building_name_at(w, s.player(), i32::from(a.f_3e), i32::from(a.f_3f));
                    text(f, art, oa, r.audit_texts[2], 0, ox, oy, &c);
                }
                let wage = w.obj(t).data.hood_base().map_or(0, |h| i32::from(h.wage_paid as i16));
                text(f, art, oa, r.audit_texts[3], m, ox, oy, &sim::building_window::text::money(wage));
            }
        }
        self.officer_draw(f, art, s);
    }

    /// The right page: 2 the City Plan map page, 4 the Rooftop View window (the Bribes / Police on Payroll tabs open
    /// it with the clipboard, 0x414BA0(0, 4); ltmap.rs), 7 the finance sheet.
    pub(super) fn acc_right(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.acc.right == 0 {
            self.acc_enter(s);
        }
        match self.acc.right {
            RIGHT_FIN => self.acc_finance(f, art, s),
            RIGHT_CLIP => self.roof_page(f, art, s, false),
            _ => self.acc_map(f, art, s),
        }
    }

    fn acc_finance(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        org_rec::draw_spr(f, oa, r.fin_bg, 0, ox, oy);
        let bx = org_rec::draw_btn(f, oa, r.fin_close, 0, ox, oy);
        self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(AccBtn::CloseTab)));
        self.tip_btn(f, r.fin_close, r.tip_fin_close, bx);
        if !self.acc.fin {
            return;
        }
        // Fan edition: the business sheet instead of the finance sheet (bizsheet.rs)
        if self.acc.biz.open {
            self.bsheet_draw(f, art, s);
            return;
        }
        let sh = self.acc.sheet.get_or_insert_with(|| sheet(&s.world, s.player())).clone();
        org_rec::draw_spr(f, oa, r.fin_frame, 0, ox, oy);
        let money = sim::building_window::text::money;
        let mode = |k: usize, v: i32| -> usize {
            match k {
                7 => if v == 0 { 2 } else { 0 },
                // `+0x38D8` (via `[EDI + 0x1D0]`, EDI = organiser + 0x3708): only zeroed by 0x51E310 in the
                // organiser ctor 0x5FC8F0 (run 30: no other byte / dword write in the exe), so always mode 0
                10 => 0,
                _ => if v < 0 { 2 } else { 0 },
            }
        };
        // The compact finance records at 0x474F80 were set for the proportional
        // window face (also the installed 640 book font). The pack's fixed-width
        // card letters run into the amounts. Keep the record positions unchanged.
        let compact = art.use_compact_font.replace(false);
        // The printed rings project into both header rows. Keep the slip
        // outside their tips and align both headings on its inset.
        let mut head = r.fin_head;
        let mut week = r.fin_week;
        if art.print_ui {
            head.r800.x = 438;
            head.r640.x = 346;
            week.r800.x = head.r800.x + 6;
            week.r640.x = head.r640.x + 5;
        }
        // label / value pairs in the draw order of 0x474F80
        let order: [(usize, Option<usize>); 19] = [
            (0, None), (1, Some(0)), (2, Some(1)), (3, Some(2)), (4, Some(3)), (4, Some(4)), (5, Some(5)), (6, Some(6)), (7, Some(7)),
            (8, Some(8)), (9, Some(9)), (10, None), (11, Some(10)), (12, Some(11)), (13, Some(12)), (14, Some(13)), (15, Some(14)),
            (16, Some(15)), (17, Some(16)),
        ];
        let mut last_label = usize::MAX;
        for (l, v) in order {
            if l != last_label {
                let (mut rec, ref t) = r.fin_labels[l];
                if art.print_ui && l == 0 {
                    rec.r800.x = week.r800.x;
                    rec.r640.x = week.r640.x;
                }
                text(f, art, oa, rec, 0, ox, oy, t);
                last_label = l;
            }
            if let Some(k) = v {
                text(f, art, oa, r.fin_vals[k], mode(k, sh.vals[k]), ox, oy, &money(sh.vals[k]));
            }
        }
        text(f, art, oa, r.fin_labels[18].0, 0, ox, oy, &r.fin_labels[18].1);
        text(f, art, oa, r.fin_risk, if sh.fbi < 0 { 2 } else { 0 }, ox, oy, sh.risk);
        org_rec::draw_spr(f, oa, head, 0, ox, oy);
        text(f, art, oa, week, 0, ox, oy, &sh.week);
        art.use_compact_font.set(compact);
        match sh.wage_mode {
            Some(0) => {
                org_rec::draw_spr(f, oa, r.fin_wage[0], 0, ox, oy);
            }
            Some(1) => {
                org_rec::draw_spr(f, oa, r.fin_wage[1], 0, ox, oy);
            }
            _ => {}
        }
        self.bsheet_open_button(f, art, s);
    }

    pub(super) fn acc_map(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let (Some(oa), Some(r)) = (org_art::get(), page_recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        // the view rectangle: the 800 record at the origin, or the 640 one in frame pixels
        let (mut rx, mut ry, mut rw, mut rh) = if f.small {
            let q = r.map_rect.1;
            (q[0], q[1], q[2], q[3])
        } else {
            let q = r.map_rect.0;
            (ox + q[0], oy + q[1], q[2], q[3])
        };
        // the window opens on the organiser's map point (the HQ at first, then the centre of the last map window;
        // set_pages' slot 29 on `DAT_007C4724`, ltmap.rs)
        let v = self.plan_window(s, false, (rx, ry, rw, rh));
        (rx, ry, rw, rh) = (v.x, v.y, v.w, v.h);
        let small = f.small;
        f.small = false;
        // the clipboard row's marks (layer 2, `+0x2D7C`), the viewing card's target, the lawyer page's crime / legal
        // card places and its Employ Police card's layers 1 / 4 / 0x1000 (ltmap.rs `map_layers`)
        let layers = self.map_layers(w);
        plan::draw_layers(f, art, w, &v, self.map.overlay, &layers);
        // the Rooftop View pick's rectangle (0x4EE5B0, ltmap.rs) and the block label
        self.plan_pick_draw(f, art, false);
        self.plan_label_draw(f, art, w, &v, false);
        f.small = small;
        // the left page's binder rings lie over the map window (it is behind the organiser, ltmap.rs)
        self.rings_over_map(f, (rx, ry, rw, rh));
        self.plan_drawn(&v, super::ltmap::DRAWN_PLAN);
        f.reset_clip();
        let vb = if small { (crate::org_rec::virt_640(rx), crate::org_rec::virt_640(ry), crate::org_rec::virt_640(rx + rw) - crate::org_rec::virt_640(rx), crate::org_rec::virt_640(ry + rh) - crate::org_rec::virt_640(ry)) } else { (rx, ry, rw, rh) };
        self.buttons.push((vb.0, vb.1, vb.2, vb.3, Btn::Acc(AccBtn::MapClick)));
        // 0x472AD0: tool group, overlay group (item 1 disabled without lieutenants), the button `+0x28`; 0x472C60
        // presses City Plan, and Rooftop View while the plan's pick is on (ltmap.rs).
        let tools = org_rec::draw_group(f, oa, &r.map_tools, &[1, u8::from(self.ltmap.pick.is_some()), 0], ox, oy);
        for (i, &(x, y, bw, bh)) in tools.iter().enumerate() {
            self.buttons.push((x, y, bw, bh, Btn::Acc(AccBtn::MapTool(i as u8))));
        }
        self.tip_group(f, &r.map_tools, r.tip_tools, &tools);
        // run 77 h: `Org_draw_map_right` 0x406037 and the hit test (`Organiser_hit_regions` right page 2) give item 1
        // (Lieutenant's Area) state 2 while the gang has no lieutenant (`+0x138` < 1) or a job card places an order
        // (`+0x2E34`): its disabled face, no zone. `Org_map_tool_state` then draws the pressed frame of a set flag
        // over it.
        let no_lts = s.world.obj(super::player_gang(s)).child_list("t1f_a").is_empty();
        let lt_area_off = no_lts || self.card_placing();
        let mut st = super::ltmap::overlay_states(self.map.overlay, false);
        if lt_area_off && st[1] != 1 {
            st[1] = 2;
        }
        let ov = org_rec::draw_group(f, oa, &r.map_overlays, &st, ox, oy);
        for (i, &(x, y, bw, bh)) in ov.iter().enumerate() {
            if st[i] != 2 && !(i == 1 && lt_area_off) {
                self.buttons.push((x, y, bw, bh, Btn::Acc(AccBtn::MapOverlay(i as u8))));
            }
        }
        self.tip_group(f, &r.map_overlays, r.tip_overlays, &ov);
        let bx = org_rec::draw_btn(f, oa, r.map_btn, 0, ox, oy);
        self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Acc(AccBtn::MapExpand)));
        self.tip_btn(f, r.map_btn, r.tip_map_btn, bx);
    }

    /// 0x50F3C0 (a person row) / 0x50F050 (a building row): the map marks `+0x2D7C` cleared, the row's tile(s)
    /// marked and the right page's map centred on them. A person: his tile, when it is a building (kind 1..10) and,
    /// for a hood (0x712D30), known to the player (tile vt `+0x90(+0x2C8C)`); centred on his block (`(x / 5) · 480`
    /// sub-units). A building: every tile of the candidate grid `+0x2D60` (inside the card's selectable grid) of
    /// kind 1..10 with the same name (vt `+0xF8`) and business group (vt `+0x40`) as the row's, see
    /// [`Organiser::clip_scan`]; centred on their mean tile (clipboard open) when their count equals the tile count
    /// (0x528500) of the first one, i.e. one building of that name, not several.
    pub(super) fn clip_mark(&mut self, s: &Session, t: sim::order_issue::Target, list: &[sim::order_issue::Target]) {
        use sim::order_issue::Target;
        self.acc.marks.clear();
        let w = &s.world;
        let me = s.player();
        // the tile the open map window centres on
        let centre = match t {
            Target::Person(p) => {
                let Some(pos) = w.obj(p).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y))) else { return };
                let Some(kind) = super::clipboard::tile_kind(w, pos.0, pos.1) else { return };
                let hood = (0x1A..=0x1F).contains(&w.obj(p).class.type_id().unwrap_or(0));
                if !(1..=10).contains(&kind) || (hood && !super::clipboard::tile_known_here(w, me, pos.0, pos.1)) {
                    return;
                }
                self.acc.marks.push(pos);
                Some(pos)
            }
            Target::Building { x, y, .. } => {
                let key = super::clipboard::building_key(w, me, i32::from(x), i32::from(y));
                self.clip_scan(s, list, Some(&key))
            }
            Target::Block { .. } => None,
        };
        // the open map window (0x50F3C0 / 0x50F050: the City Plan `+0x4574` first, else the Rooftop window `+0x4578`)
        // centres there: the plan on the block's corner (`(x / 5) · 0x1E0` map units, mode 4), the Rooftop window on
        // the tile's corner (`x · 0x60`, mode 3)
        let Some((tx, ty)) = centre else { return };
        if let Some(v) = self.acc.view.as_mut() {
            v.centre((tx / 5) * plan::BLOCK, (ty / 5) * plan::BLOCK, w);
        } else if let Some(r) = self.ltmap.roof.as_mut() {
            r.centre_on(tx * 0x60, ty * 0x60, 3, crate::street_balloons::now_ms());
        }
    }
}

impl Organiser {
    /// 0x50F050(−1) at a card's opening (Collect protection, Explore: the clipboard on its Buildings tab, 0x5B1D70):
    /// the marks = every tile of the shown list's candidate grid `+0x2D60` inside the card's selectable grid
    /// `+0x2E08` ([`Organiser::clip_scan`]); the open map window centred on their mean when their count equals the
    /// tile count (0x528500) of the first marked building.
    pub(super) fn clip_mark_all(&mut self, s: &Session) {
        let list: Vec<sim::order_issue::Target> = self.clip.list().iter().map(|it| it.target).collect();
        let Some((tx, ty)) = self.clip_scan(s, &list, None) else { return };
        let w = &s.world;
        if let Some(v) = self.acc.view.as_mut() {
            v.centre((tx / 5) * plan::BLOCK, (ty / 5) * plan::BLOCK, w);
        } else if let Some(r) = self.ltmap.roof.as_mut() {
            r.centre_on(tx * 0x60, ty * 0x60, 3, crate::street_balloons::now_ms());
        }
    }

    /// The scan of 0x50F050: the marks `+0x2D7C` cleared, then the candidate grid `+0x2D60` (the tiles of the shown
    /// list's buildings, [`super::law_card::building_tiles`]) inside the card's selectable grid `+0x2E08`, row by
    /// row: with no `key` (row −1) every such tile is marked; with a row's `key` only the tiles of kind 1..10 with
    /// that name (vt `+0xF8`) and business group (vt `+0x40`). The tile count 0x528500 is taken from the first
    /// marked building tile. Returns the marks' mean tile when the clipboard is open (`+0x2CB4`) and their count
    /// equals that tile count (one whole building), else `None` (no centring).
    fn clip_scan(&mut self, s: &Session, list: &[sim::order_issue::Target], key: Option<&(String, u8)>) -> Option<(i32, i32)> {
        use sim::order_issue::Target;
        self.acc.marks.clear();
        let w = &s.world;
        let me = s.player();
        let (tw, th) = super::targets::tile_dims(w);
        let mut cand = super::targets::tile_grid(w);
        for t in list {
            if let Target::Building { x, y, .. } = *t {
                for (cx, cy) in super::law_card::building_tiles(w, i32::from(x), i32::from(y)) {
                    sim::plans::gset(&mut cand, cx, cy);
                }
            }
        }
        let layer1 = self.ord.sel.as_ref().filter(|_| self.ord.view.is_none()).map(|c| c.layer1.clone());
        let (mut size, mut sx, mut sy) = (0, 0, 0);
        for y in 0..th {
            for x in 0..tw {
                if !sim::plans::gbit(&cand, x, y) || layer1.as_ref().is_some_and(|l| !sim::plans::gbit(l, x, y)) {
                    continue;
                }
                let building = (1..=10).contains(&super::cardsel::kind(w, x, y));
                if key.is_some_and(|k| !building || super::clipboard::building_key(w, me, x, y) != *k) {
                    continue;
                }
                self.acc.marks.push((x, y));
                if size == 0 && building {
                    size = super::cardsel::building_size(w, x, y);
                }
                sx += x;
                sy += y;
            }
        }
        let n = self.acc.marks.len() as i32;
        (self.clip.open && n > 0 && size == n).then(|| (sx / n, sy / n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The finance sheet uses signed weekly ledger totals, not cash movement.
    #[test]
    fn synthetic_finance_totals_and_losses_balance() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        let mut s = Session::new_game(&game, "Scene2.dat").unwrap();
        let me = s.player();
        let g = sim::week::gang_data_mut(&mut s.world, me);
        g.legal_income = 400;
        g.illegal_income = 150;
        g.other_income = 50;
        g.wages = 80;
        g.f_500 = 20;
        g.f_504 = 10;
        g.f_508 = 30;
        g.tax = 100;
        g.tax_paid = 60;
        g.cash = 500;
        let sh = sheet(&s.world, me);
        assert_eq!(sh.vals[..13], [400, 150, 50, 600, 140, 460, 100, 60, 400, 500, 80, 20, 30]);
        assert_eq!(sh.vals[15], 10);
        assert_eq!(sh.vals[13].wrapping_add(sh.vals[9]), sh.vals[14]);
        let g = sim::week::gang_data_mut(&mut s.world, me);
        g.legal_income = (-200i32) as u32;
        g.illegal_income = 0;
        g.other_income = 0;
        g.wages = 0;
        g.f_500 = 0;
        g.f_504 = 0;
        g.f_508 = 0;
        g.tax = 0;
        g.tax_paid = 0;
        let sh = sheet(&s.world, me);
        assert_eq!((sh.vals[0], sh.vals[3], sh.vals[5], sh.vals[8]), (-200, -200, -200, -200));
    }

    #[test]
    fn risk_levels() {
        assert_eq!(risk_level(0, 300), 4);
        assert_eq!(risk_level(70, 10), 0);
        assert_eq!(risk_level(0, 60), 1);
        assert_eq!(risk_level(30, 60), 2);
        assert_eq!(risk_level(50, 120), 3);
        assert_eq!(risk_level(61, 120), 4);
        assert_eq!(risk_level(-5, 160), 3);
    }

    fn exe() -> Option<Vec<u8>> {
        org_art::game_dir().and_then(|g| g.read_executable().ok())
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

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    fn draw(o: &mut Organiser, art: &Art, s: &Session, f: &mut Frame, name: &str) {
        o.draw(f, art, s);
        if !name.is_empty() {
            let _ = std::fs::write(std::env::temp_dir().join(format!("accountant_{name}.png")), platform::png::encode(&f.px, 800, 600));
        }
    }

    /// Headless on Week 25 (the gang has an accountant): the page opens on right page 2 (the map); Finances shows
    /// the sheet (right page 7) and again goes back to the map; another tab closes the open one first; Tax Evasion
    /// shows its panel and its button closes the tab; the tab tooltips; Police on Payroll opens the clipboard with
    /// right page 4, a row marks / centres, Close leaves the filter (the clipboard button then opens nothing) until
    /// the tab's own close; the Audit tab is enabled by the accountant's `+0xF4`. Writes `accountant_*.png`.
    #[test]
    fn accountant_right_pages_and_tabs() {
        let Some((art, mut s)) = setup() else { return };
        if page_recs().is_none() || accountant(&s).is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        // the entry: 0x414BA0 forces right page 7 and 0x601020 opens Finances (observed on the original's organiser:
        // entering left page 7 from page 0xB leaves `+0x118` = 7 and the frame is the money table)
        draw(&mut o, &art, &s, &mut f, "sheet");
        assert_eq!((o.acc.right, o.acc.fin, o.rep.tab), (RIGHT_FIN, true, Some(0)));
        assert!(find(&o, Btn::Acc(AccBtn::MapClick)).is_none());
        let tab = |o: &Organiser, t: u8| find(o, Btn::Clip(ClipBtn::AccTab(t)));
        // Finances again: closed, back to the map
        let (x, y) = tab(&o, 0).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.acc.right, o.acc.fin, o.rep.tab), (RIGHT_MAP, false, None));
        draw(&mut o, &art, &s, &mut f, "map");
        assert!(find(&o, Btn::Acc(AccBtn::MapClick)).is_some());
        // Finances: the sheet again, with the values of the gang record
        let (x, y) = tab(&o, 0).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.acc.right, o.acc.fin, o.rep.tab), (RIGHT_FIN, true, Some(0)));
        draw(&mut o, &art, &s, &mut f, "acc_sheet");
        let sh = o.acc.sheet.clone().expect("sheet made by the draw");
        let gd = sim::week::gang_data(&s.world, s.player());
        assert_eq!(sh.vals[3], gd.legal_income as i32 + gd.illegal_income as i32 + gd.other_income as i32);
        assert_eq!(sh.vals[14] - sh.vals[13], gd.cash as i32);
        assert_eq!(sh.week, format!("Week {}", s.world.week() + 1));
        // the tooltip of tab 3 (Tax Evasion, 360 + 3) left of the column
        let (x, y) = tab(&o, 3).unwrap();
        let (id, _, (tx, _)) = o.org_tooltip(x, y).expect("tab tooltip");
        assert_eq!(id, 363);
        assert!(tx < x);
        // Finances again: closed, back to the map
        let (x, y) = tab(&o, 0).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.acc.right, o.acc.fin, o.rep.tab), (RIGHT_MAP, false, None));
        draw(&mut o, &art, &s, &mut f, "");
        // Finances, then Tax Evasion: the sheet closes first
        let (x, y) = tab(&o, 0).unwrap();
        o.click(&mut s, x, y);
        draw(&mut o, &art, &s, &mut f, "");
        let (x, y) = tab(&o, 3).unwrap();
        o.click(&mut s, x, y);
        assert_eq!((o.acc.right, o.acc.fin, o.acc.tax, o.rep.tab), (RIGHT_MAP, false, true, Some(3)));
        draw(&mut o, &art, &s, &mut f, "tax");
        let (x, y) = find(&o, Btn::Acc(AccBtn::CloseTab)).expect("the Tax Evasion button");
        o.click(&mut s, x, y);
        assert_eq!((o.acc.tax, o.rep.tab), (false, None));
        draw(&mut o, &art, &s, &mut f, "");
        // the payroll police list
        if let Some((x, y)) = tab(&o, 2) {
            o.click(&mut s, x, y);
            assert!(o.clip.open && o.acc.right == RIGHT_CLIP);
            draw(&mut o, &art, &s, &mut f, "");
            let (x, y) = find(&o, Btn::Clip(ClipBtn::Row(0))).unwrap();
            o.click(&mut s, x, y);
            draw(&mut o, &art, &s, &mut f, "payroll_row");
            let (x, y) = find(&o, Btn::Clip(ClipBtn::Close)).unwrap();
            o.click(&mut s, x, y);
            assert!(!o.clip.open && o.clip.payroll_stale && o.rep.tab.is_none());
            draw(&mut o, &art, &s, &mut f, "");
            let (x, y) = find(&o, Btn::Clip(ClipBtn::Open)).unwrap();
            o.click(&mut s, x, y);
            assert!(!o.clip.open, "the clipboard button finds no mode with the payroll filter");
            draw(&mut o, &art, &s, &mut f, "");
            let (x, y) = tab(&o, 2).unwrap();
            o.click(&mut s, x, y);
            draw(&mut o, &art, &s, &mut f, "");
            let (x, y) = tab(&o, 2).unwrap();
            o.click(&mut s, x, y);
            assert!(!o.clip.open && !o.clip.payroll_stale);
            draw(&mut o, &art, &s, &mut f, "");
            let (x, y) = find(&o, Btn::Clip(ClipBtn::Open)).unwrap();
            o.click(&mut s, x, y);
            assert!(o.clip.open);
            o.clip.open = false;
            draw(&mut o, &art, &s, &mut f, "");
        }
        // Audit: disabled until the accountant has an audit target `+0xF4`
        assert!(tab(&o, 4).is_none());
        let acc = accountant(&s).unwrap();
        let lt = s.world.obj(super::super::player_gang(&s)).child_list("t1f_a")[0];
        s.world.obj_mut(acc).links.retain(|l| l.field != "+0xF4");
        s.world.obj_mut(acc).links.push(sim::world::Link { field: "+0xF4", at: [0; 3], target: sim::world::Ref::To(lt) });
        draw(&mut o, &art, &s, &mut f, "");
        let (x, y) = tab(&o, 4).expect("Audit enabled");
        o.click(&mut s, x, y);
        assert!(o.acc.audit);
        draw(&mut o, &art, &s, &mut f, "audit");
    }

    /// Run 35 J (hit tests 0x591250 / 0x591800 record by record): the accountant page draws the mode group
    /// `+0x828` (Pool / Weapons disabled, Vehicles with tooltip 400); Vehicles opens the Resources page for the
    /// accountant with Pool / Weapons still disabled, Vehicles pressed, and again goes back. On the Resources page
    /// (a lieutenant) the disabled report column, clipboard button and card buttons give no tooltip (not in
    /// 0x591800); the lieutenant tabs and the mode group do.
    #[test]
    fn mode_group_and_resources_tooltips() {
        let Some((art, mut s)) = setup() else { return };
        if page_recs().is_none() || accountant(&s).is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        draw(&mut o, &art, &s, &mut f, "");
        let (x, y) = find(&o, Btn::Acc(AccBtn::Vehicles)).expect("the accountant's Vehicles");
        assert_eq!(o.org_tooltip(x, y).map(|t| t.0), Some(400));
        assert!(find(&o, Btn::Mode(0)).is_none() && find(&o, Btn::Mode(2)).is_none());
        o.click(&mut s, x, y);
        assert_eq!((o.page, o.holder, o.res_mode), (Page::Resources, accountant(&s), 1));
        draw(&mut o, &art, &s, &mut f, "resources_vehicles");
        assert_eq!(o.mode_states(&s), [2, 1, 2]);
        let (x, y) = find(&o, Btn::Mode(1)).expect("Vehicles pressed");
        o.click(&mut s, x, y);
        assert_eq!(o.page, Page::Accountant);
        // the Resources page of the first lieutenant
        o.page = Page::Resources;
        o.holder = None;
        o.res_mode = 0;
        draw(&mut o, &art, &s, &mut f, "");
        let (ox, oy) = (o.ox, o.oy);
        // card button Sack (62, 165), report column (327, 102), clipboard button (323, 355): no tooltip
        for (x, y) in [(62 + 15, 165 + 15), (327 + 20, 102 + 20), (323 + 25, 355 + 25)] {
            assert_eq!(o.org_tooltip(ox + x, oy + y), None, "no tooltip at ({x}, {y})");
        }
        assert_eq!(o.org_tooltip(ox + 13 + 20, oy + 52 + 30).map(|t| t.0), Some(132), "{}", formats::tables::ui_text::tip(132));
        assert_eq!(o.org_tooltip(ox + 328 + 19, oy + 501 + 19).map(|t| t.0), Some(401), "Weapons");
    }

    /// Run 35 N (bug GU8): without an accountant the original's hit test 0x591250 still tests the card's Sack /
    /// Kill records by pixel (their states `+0x1451` / `+0x1452` are 0 after 0x601020) and the release 0x5E84B0
    /// case 0x65 / 0x66 calls through `+0x371C` = 0 (emulator: a jump to address 4). The port draws no card and
    /// takes no click there: a click on the Sack / Kill places asks nothing and changes nothing.
    #[test]
    fn no_accountant_sack_and_kill_are_inert() {
        let Some((art, mut s)) = setup() else { return };
        let (Some(acc), Some(c)) = (accountant(&s), crate::org_rec::accountant_card()) else { return };
        if page_recs().is_none() {
            return;
        }
        sim::actions::detach(&mut s.world, acc);
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        draw(&mut o, &art, &s, &mut f, "no_accountant");
        assert!(o.buttons.iter().all(|b| !matches!(b.4, Btn::Act(super::super::Act::Sack | super::super::Act::Kill))));
        let before = s.world.obj(super::super::player_gang(&s)).child_list("hoods_a").len();
        for b in &c.buttons[..2] {
            let (x, y) = (o.ox + b.r800.x + 8, o.oy + b.r800.y + 8);
            o.click(&mut s, x, y);
            draw(&mut o, &art, &s, &mut f, "");
            assert!(o.pending.is_none(), "no question asked");
        }
        assert_eq!(s.world.obj(super::super::player_gang(&s)).child_list("hoods_a").len(), before);
    }

    /// A building row marks every candidate tile with its name and group; the right page's view is centred on them
    /// only when they are one building (count = 0x528500 of the first), else it stays.
    #[test]
    fn clipboard_row_marks() {
        let Some((art, s)) = setup() else { return };
        if page_recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        draw(&mut o, &art, &s, &mut f, "");
        o.clip.open(&s, None, 1);
        assert!(o.clip.open && o.clip.mode == 1);
        let list: Vec<sim::order_issue::Target> = o.clip.list().iter().map(|it| it.target).collect();
        let t = list[0];
        let before = o.acc.view.unwrap();
        o.clip_mark(&s, t, &list);
        assert!(!o.acc.marks.is_empty());
        let size = super::super::cardsel::building_size(&s.world, o.acc.marks[0].0, o.acc.marks[0].1);
        // Week 25: row 0's name has 8 one-tile buildings, so no centring
        assert_eq!((o.acc.marks.len(), size), (8, 1));
        let me = s.player();
        let sim::order_issue::Target::Building { x, y, .. } = t else { panic!("a building row") };
        let key = super::super::clipboard::building_key(&s.world, me, i32::from(x), i32::from(y));
        assert!(o.acc.marks.iter().all(|&(mx, my)| super::super::clipboard::building_key(&s.world, me, mx, my) == key));
        // centred on the marks' mean tile's block corner (0x50F050: `((x / n) / 5) · 0x1E0` map units, mode 4)
        let n = o.acc.marks.len() as i32;
        let (sx, sy) = o.acc.marks.iter().fold((0, 0), |a, m| (a.0 + m.0, a.1 + m.1));
        let mut want = before;
        if n == size {
            want.centre((sx / n / 5) * plan::BLOCK, (sy / n / 5) * plan::BLOCK, &s.world);
        }
        let v = o.acc.view.unwrap();
        assert_eq!((v.sx, v.sy), (want.sx, want.sy));
        // a row whose name is one building: the view centres on its block corner
        let keys: Vec<_> = list
            .iter()
            .map(|t| match *t {
                sim::order_issue::Target::Building { x, y, .. } => Some(super::super::clipboard::building_key(&s.world, me, i32::from(x), i32::from(y))),
                _ => None,
            })
            .collect();
        let one = list.iter().zip(&keys).filter(|(_, k)| k.is_some() && keys.iter().filter(|o| o == k).count() == 1).find_map(|(&t, _)| {
            o.clip_mark(&s, t, &list);
            let m = o.acc.marks.first().copied()?;
            (o.acc.marks.len() as i32 == super::super::cardsel::building_size(&s.world, m.0, m.1)).then_some(o.acc.marks.clone())
        });
        let m = one.expect("a single-building row");
        let n = m.len() as i32;
        let (sx, sy) = m.iter().fold((0, 0), |a, m| (a.0 + m.0, a.1 + m.1));
        let mut want = before;
        want.centre((sx / n / 5) * plan::BLOCK, (sy / n / 5) * plan::BLOCK, &s.world);
        let v = o.acc.view.unwrap();
        assert_eq!((v.sx, v.sy), (want.sx, want.sy));
        draw(&mut o, &art, &s, &mut f, "marks");
    }

    /// The page's records read from the exe (positions / labels seen with tools in run 29 piece F).
    #[test]
    fn accountant_page_records_from_exe() {
        let Some(e) = exe() else { return };
        let r = AccPage::load(&e).expect("records");
        let labels: Vec<&str> = r.fin_labels.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(&labels[..5], ["INCOME", "Legal:", formats::tables::ui_text::exe(0x7AF68C), "Sales:", "TOTAL:"]);
        assert_eq!(labels[18], "Risk:");
        assert_eq!(r.tax_weeks[7].1, "WEEK 8");
        assert_eq!(r.tax_total.1, formats::tables::ui_text::exe(0x7AF610));
        let al: Vec<&str> = r.audit_labels.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(al, ["TAKINGS", formats::tables::ui_text::exe(0x7AF664), formats::tables::ui_text::exe(0x7AF670)]);
        assert_eq!((r.fin_vals[0].r800.x, r.fin_vals[0].r800.y), (467, 115));
        assert_eq!(r.map_rect.0, [410, 51, 335, 523]);
        assert_eq!((r.tip_tabs, r.tip_audit, r.tip_tools, r.tip_overlays, r.tip_map_btn, r.tip_fin_close), (360, 365, 217, 220, 160, 160));
        let ids: Vec<u16> = r.tips_btn.iter().map(|b| b.1).collect();
        assert_eq!(ids, [145, 146, 356, 357, 358, 359, 114]);
    }

    /// Run 79 l (owner report "lag on the accountant tab"): the report tabs' list tests without building the rows
    /// give the old answer (rows built from the visit's lists, and from new sorted lists as with `--fix-bug GU25`),
    /// and the Gangs page's hood order with the keys taken once is the old order for every tab and skill.
    #[test]
    fn per_frame_list_tests_match_the_rows() {
        let Some((_art, s)) = setup() else { return };
        let old = |raw: &[Vec<sim::order_issue::Target>]| {
            let lists = super::super::clipboard::tests_build(&s, raw);
            (lists[3].iter().flatten().any(|l| !l.is_empty()), !lists[0][1][1].is_empty())
        };
        let mut o = Organiser::new();
        // no visit lists (GU25 fixed / before the first draw): new lists
        assert!(o.clip.visit.is_none());
        let fresh = o.clip.raw(&s);
        assert_eq!(o.clip.tab_lists(&s), old(&fresh));
        o.clip.visit_start(&s);
        if let Some(v) = o.clip.visit.clone() {
            assert_eq!(o.clip.tab_lists(&s), old(&v));
        }
        // the Gangs page's order: the old exchange pass with the key looked up in every comparison
        let w = &s.world;
        let me = s.player();
        let old_order = |g: usize, skill: usize| -> Vec<ObjId> {
            const ORDER: [usize; 10] = [9, 3, 7, 1, 8, 0, 5, 6, 2, 4];
            let key = |id: ObjId| -> u8 {
                let Some((_, a)) = sim::hoods::abilities(w, id) else { return 0 };
                match skill {
                    0 => a.intelligence,
                    k => a.skills.map_or(0, |sk| sk[ORDER[(k - 1).min(9)]]),
                }
            };
            let mut out: Vec<ObjId> = Vec::new();
            for id in sim::informer::gang_walk(w, g) {
                if !w.obj(id).data.hood_base().is_some_and(|h| (h.flags >> 8) & 0xF & (1 << me) != 0) {
                    continue;
                }
                out.push(id);
                for i in 0..out.len() {
                    for j in i..out.len() {
                        if key(out[i]) < key(out[j]) {
                            out.swap(i, j);
                        }
                    }
                }
            }
            out
        };
        let mut n = 0;
        for g in (0..w.gang_count()).chain([sim::informer::UNATTACHED]) {
            for skill in 0..11 {
                let new = super::super::gangs_hoods(w, g, me, skill);
                n += new.len();
                assert_eq!(new, old_order(g, skill), "gang {g} skill {skill}");
            }
        }
        assert!(n > 0);
    }

    /// Run 79 l: the accountant page's draw time per right page (map, Finances, Tax Evasion, Police on Payroll) at
    /// 800 x 600; prints the button places for `--click` runs. `cargo test --release -- --ignored accountant_draw_time
    /// --nocapture`.
    #[test]
    #[ignore]
    fn accountant_draw_time() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        let time = |o: &mut Organiser, s: &Session, f: &mut Frame, what: &str| {
            o.draw(f, &art, s);
            let t = std::time::Instant::now();
            for _ in 0..20 {
                o.draw(f, &art, s);
            }
            println!("{what}: {:.2} ms per frame", t.elapsed().as_secs_f64() * 1e3 / 20.0);
        };
        time(&mut o, &s, &mut f, "map");
        for t in 0..5 {
            println!("tab {t} at {:?}", find(&o, Btn::Clip(ClipBtn::AccTab(t))));
        }
        let (x, y) = find(&o, Btn::Clip(ClipBtn::AccTab(0))).unwrap();
        o.click(&mut s, x, y);
        time(&mut o, &s, &mut f, "finances");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::Clip(ClipBtn::AccTab(3))).unwrap();
        o.click(&mut s, x, y);
        time(&mut o, &s, &mut f, "acc_tax");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        if let Some((x, y)) = find(&o, Btn::Clip(ClipBtn::AccTab(2))) {
            o.click(&mut s, x, y);
            time(&mut o, &s, &mut f, "acc_payroll");
        }
        o.page = Page::Gangs;
        time(&mut o, &s, &mut f, "gangs");
    }
}
