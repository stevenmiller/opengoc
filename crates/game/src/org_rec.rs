// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed organiser layout records read from `selected executable` (docs/systems/ui.md "Layout tables",
//! `re/notes/run10_organiser_handover.md`). `Organiser_ctor` 0x5FC220 points the members `+0x13C4..+0x1414` at
//! static structs of the 800 set (0x7AA7B0..) or the 640 set (0x7A5AC0.., each member [`org_art::SET_LEN`] lower);
//! a page draw function reads records at fixed offsets inside a member. Two kinds are typed here:
//!
//! - **sprite record** (0x629820): `i16 x, i16 y, u8 file, u8 sprite` (6 bytes);
//! - **text record** (`Org_text_new` 0x629CF0 makes the text object, `Org_draw_text_rec` 0x6298E0 draws it):
//!   `i16 x, i16 y, u16 w, u16 h`, then (fg, bg) palette indices for draw modes 0 / 1 / 2 at +8 / +0xA / +0xC
//!   (0x14 bytes; the 0x629FC0 variant adds a string pointer at +0x14). At 640×480 the original draws a text
//!   3 pixels higher than its record (`DAT_007c0028 == 0x280`: y − 3).
//!
//! Positions are relative to the organiser origin `+0x45FC/+0x4600`.

use crate::gfx::Frame;
use crate::org_art::{self, pe_slice, SET_LEN};
use std::sync::OnceLock;

/// Member `+0x13C4` (800 set 0x7AA7B0): the left Lieutenants page (`Org_draw_lieutenants_left` 0x46FD00) and the
/// lieutenant card. Texts made by `Org_lt_slots_build` 0x5FF5E0 per lieutenant slot (`+0x144 + 0x214·slot`).
pub mod lt {
    pub const MEMBER800: u32 = 0x7AA7B0;
    /// Card background, file 1 sprite 29 at (56, 48) (drawn when the slot holds a lieutenant).
    pub const CARD: u32 = 0x16;
    /// Portrait position (i16 x, y only): (59, 73), `Portrait_draw` 0x53E610.
    pub const PORTRAIT: u32 = 0x1C;
    /// Name plate, file 1 sprite 1 at (43, 69).
    pub const PLATE: u32 = 0x20;
    /// First name (`%s`, vtable +0x70(0xF)) at (146, 78).
    pub const FIRST: u32 = 0x34;
    /// Nickname (`` `%s' ``, vtable +0x12C; `%c`%s'` with char 0x8D when flag 0x40 without 0x80) at (146, 96).
    pub const NICK: u32 = 0x48;
    /// Last name (`%s`, vtable +0x74(0xF)) at (146, 114).
    pub const LAST: u32 = 0x5C;
    /// Pay box, file 1 sprite 65 at (252, 163).
    pub const PAYBOX: u32 = 0x90;
    /// `$%i` wage demanded (`i16 +0x9A`) at (258, 163).
    pub const DEMANDED: u32 = 0x96;
    /// `$%i` wage paid (`i16 +0x7E`) at (258, 179).
    pub const PAID: u32 = 0xAA;
    /// Rank badge, file 1 sprite 30 + `slot[0xB]` (`Org_draw_rec_sprite_idx`) at (268, 82).
    pub const BADGE: u32 = 0x26;
    /// Digit record of `FUN_0062b810` (only `file` / `sprite` are used: file 1, first digit sprite 43).
    pub const DIGITS: u32 = 0xBE;
    /// Position records (i16 x, y) / size records (u16 w, h) of the three digit counters.
    pub const DIGIT_POS: [u32; 3] = [0xCC, 0xD0, 0xD4];
    pub const DIGIT_SIZE: [u32; 3] = [0xD8, 0xDC, 0xE0];
    /// Action buttons in draw order: Sack (zone 0x65), Kill (0x66), 0x68 (a held button: `Org_lt_left_click`
    /// 0x5E5E70 sets the press pointer `+0x3B6C` to its state `+0x1454`), the skills / squad toggle (0x67, state
    /// `+0x1453`: 1 -> squad 0x417780, else skills 0x417390, `+0x45F9`), the lieutenant's pay editor (0x6A, state
    /// `+0x1456`: 1 -> close and commit 0x416A70, else close the other editors and open it 0x417E40) (run 49 f5).
    pub const BUTTONS: [u32; 5] = [0xE4, 0xF2, 0x100, 0x10E, 0x11C];
    /// Skills panel background, file 1 sprite 2 at (44, 340).
    pub const SKILL_PANEL: u32 = 0x12A;
    /// 11 label text records (0x629FC0 variant, string pointer at +0x14), 0x18 apart.
    pub const SKILL_LABEL: u32 = 0x130;
    pub const SKILL_LABEL_STRIDE: u32 = 0x18;
    /// Star rows: 11 rows 0x3C apart, each 5 full-star records (6 bytes, file 1 #3) then 5 half-star records
    /// (file 1 #4); a bar value `v` draws `v / 2` full stars and, with `v & 1`, one half star at slot `v / 2`.
    pub const STARS: u32 = 0x238;
    pub const STAR_ROW: u32 = 0x3C;
    pub const STAR_HALF: u32 = 0x1E;
}

/// A sprite record (0x629820).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SprRec {
    pub x: i32,
    pub y: i32,
    pub file: u8,
    pub sprite: u8,
}

/// A text record (0x6298E0 / 0x629CF0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRec {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// (fg, bg) palette indices of draw modes 0 / 1 / 2.
    pub ink: [(u8, u8); 3],
    /// Help id (`+0x10`) and tooltip id (`+0x12`) that the text hit test `Org_rec_text_hit` 0x62A800 sets (0 when the
    /// record is shorter than 0x14 bytes); the zone `+0xE` is not kept.
    pub help: u16,
    pub tip: u16,
}

/// A button record (`Org_draw_button_rec` 0x629870, thunk 0x403189): `i16 x, i16 y, u8 file, u8 sprite for state
/// 0 / 1 / 2` (state 0 normal, 1 pressed, else the third), then zone data. The draw takes the sprite bank of the
/// file in `b4` (`MOV AL,[ESI+4]; MOV ECX,[ECX+EAX*4+0x12EC]`, Ghidra copy 17): file 0 (the left-page buttons) for
/// most records, 13 for the accountant's Evade Tax, 2 for the Recruit page's Hoods-tab button `+0x13FC +0x9A4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BtnRec {
    pub x: i32,
    pub y: i32,
    pub b4: u8,
    pub sprite: [u8; 3],
    /// Zone (`+8`), help id (`+0xA`) and tooltip id (`+0xC`): the hit test 0x62A6C0 sets the organiser's tooltip
    /// `+0x13BC` = tooltip and help `+0x13BE` = help id whenever the mouse is on the sprite (even in state 2) and
    /// returns the zone unless the state is 2.
    pub zone: u16,
    pub help: u16,
    pub tip: u16,
}

/// Two `i16` / `u16` values: a position record (x, y) or a size record (w, h).
pub type Xy = (i32, i32);

fn xy(b: &[u8]) -> Option<Xy> {
    (b.len() >= 4).then(|| (i16at(b, 0), i16at(b, 2)))
}

fn i16at(b: &[u8], o: usize) -> i32 {
    i32::from(i16::from_le_bytes([b[o], b[o + 1]]))
}

impl SprRec {
    pub fn parse(b: &[u8]) -> Option<SprRec> {
        (b.len() >= 6).then(|| SprRec { x: i16at(b, 0), y: i16at(b, 2), file: b[4], sprite: b[5] })
    }
}

impl BtnRec {
    pub fn parse(b: &[u8]) -> Option<BtnRec> {
        let u = |o: usize| b.get(o..o + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]));
        (b.len() >= 8).then(|| BtnRec { x: i16at(b, 0), y: i16at(b, 2), b4: b[4], sprite: [b[5], b[6], b[7]], zone: u(8), help: u(0xA), tip: u(0xC) })
    }

    /// The sprite of a draw state (0 normal, 1 pressed, 2 and others the third).
    pub fn sprite_for(&self, state: u8) -> u8 {
        self.sprite[usize::from(state.min(2))]
    }
}

impl TextRec {
    pub fn parse(b: &[u8]) -> Option<TextRec> {
        (b.len() >= 14).then(|| TextRec {
            x: i16at(b, 0),
            y: i16at(b, 2),
            w: i32::from(u16::from_le_bytes([b[4], b[5]])),
            h: i32::from(u16::from_le_bytes([b[6], b[7]])),
            ink: [(b[8], b[9]), (b[10], b[11]), (b[12], b[13])],
            help: if b.len() >= 0x14 { u16::from_le_bytes([b[0x10], b[0x11]]) } else { 0 },
            tip: if b.len() >= 0x14 { u16::from_le_bytes([b[0x12], b[0x13]]) } else { 0 },
        })
    }
}

/// One record in both sets: the 800 one and its 640 twin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair<T> {
    pub r800: T,
    pub r640: T,
}

/// Reads the record at `member800 + off` of the 800 set and its 640 twin.
pub fn read<T>(exe: &[u8], member800: u32, off: u32, parse: fn(&[u8]) -> Option<T>) -> Option<Pair<T>> {
    let va = member800 + off;
    Some(Pair { r800: parse(pe_slice(exe, va, 0x14)?)?, r640: parse(pe_slice(exe, va - SET_LEN, 0x14)?)? })
}

/// The virtual (800×600) position that a `small` frame maps onto the 640 pixel `p` exactly
/// (`Frame::map` floors × 4/5, so this is ⌈p · 5/4⌉).
pub fn virt_640(p: i32) -> i32 {
    (p * 5 + 3).div_euclid(4)
}

impl Pair<TextRec> {
    /// The text's top-left in the frame's drawing coordinates (virtual on the 640 frame), with the organiser
    /// origin `(ox, oy)` (0 at 640).
    pub fn at(&self, f: &Frame, ox: i32, oy: i32) -> (i32, i32) {
        if log_draws() {
            let (r, x, y) = if f.small { (self.r640, 0, -3) } else { (self.r800, ox, oy) };
            eprintln!("BOX {} {} {} {}", x + r.x, y + r.y, r.w, r.h);
        }
        if f.small {
            (virt_640(self.r640.x), virt_640(self.r640.y - 3))
        } else {
            (ox + self.r800.x, oy + self.r800.y)
        }
    }
}

impl Pair<SprRec> {
    /// The record's (x, y) in drawing coordinates (for positions such as the portrait's; sprites themselves go
    /// through `OrgArt::draw` with the 800 position, which finds the 640 twin).
    pub fn at(&self, f: &Frame, ox: i32, oy: i32) -> (i32, i32) {
        if f.small {
            (virt_640(self.r640.x), virt_640(self.r640.y))
        } else {
            (ox + self.r800.x, oy + self.r800.y)
        }
    }
}

/// Draws the record's sprite (+ `add`, the `Org_draw_rec_sprite_idx` index) on the frame: the 800 record at the
/// organiser origin `(ox, oy)`, or on the 640 frame the 640 twin (its own sprite number: e.g. the staff card is #85
/// at 800 and #84 at 640) at its exact pixel. Returns the sprite's box (x, y, w, h) in virtual coordinates.
/// `GOC_ORG_DRAWS=1`: print every record draw (`SPR` / `BTN` / `GRP` with its file, sprite, position and states) -
/// the port's side of the same list the render oracle hooks out of the original (0x629820 / 0x629870 / 0x629B10), for
/// comparing two frames draw by draw. A measuring aid; off by default.
fn log_draws() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("GOC_ORG_DRAWS").is_some())
}

/// 0x629C20 zero-extends both bytes before adding. In particular, GU34's unbounded level contributes its low
/// byte, not a clamped level or a byte-wrapped sum. OrgArt's bounded lookup safely omits a nonexistent sprite.
fn sprite_index(base: u8, add: u8) -> u16 {
    u16::from(base) + u16::from(add)
}

pub fn draw_spr(f: &mut Frame, oa: &org_art::OrgArt, r: Pair<SprRec>, add: u8, ox: i32, oy: i32) -> (i32, i32, i32, i32) {
    if log_draws() {
        let q = if f.small { r.r640 } else { r.r800 };
        eprintln!("SPR file {} sprite {} at {},{}", q.file, sprite_index(q.sprite, add), ox + q.x, oy + q.y);
    }
    if f.small {
        let r = r.r640;
        oa.draw(f, r.file, sprite_index(r.sprite, add), virt_640(r.x), virt_640(r.y))
    } else {
        let r = r.r800;
        oa.draw(f, r.file, sprite_index(r.sprite, add), ox + r.x, oy + r.y)
    }
}

/// [`draw_spr`] through palette `rgb` (Fan, run 82 aa: gang colour slots 4..7 from the red art).
pub fn draw_spr_pal(f: &mut Frame, oa: &org_art::OrgArt, r: Pair<SprRec>, add: u8, ox: i32, oy: i32, rgb: &[u32; 256]) -> (i32, i32, i32, i32) {
    if f.small {
        let r = r.r640;
        oa.draw_pal(f, r.file, sprite_index(r.sprite, add), virt_640(r.x), virt_640(r.y), rgb)
    } else {
        let r = r.r800;
        oa.draw_pal(f, r.file, sprite_index(r.sprite, add), ox + r.x, oy + r.y, rgb)
    }
}

/// Draws a button record in draw state `state` like [`draw_spr`], from the bank of its file `b4` (run 33: this used
/// file 0 for every record, so the Recruit page's Hoods-tab button (file 2 #125) was not drawn and had a 0×0 zone,
/// and Evade Tax showed file 0 #14 instead of file 13 #14); see [`draw_btn_b4`].
pub fn draw_btn(f: &mut Frame, oa: &org_art::OrgArt, b: Pair<BtnRec>, state: u8, ox: i32, oy: i32) -> (i32, i32, i32, i32) {
    if log_draws() {
        let q = if f.small { b.r640 } else { b.r800 };
        eprintln!("BTN b4 {} sprite {:?} state {} at {},{}", q.b4, q.sprite, state, ox + q.x, oy + q.y);
    }
    draw_btn_b4(f, oa, b, state, ox, oy)
}

/// A tooltip zone of a record drawn by the organiser: the box (x, y, w, h) in drawing coordinates (virtual on the
/// 640 frame), the tooltip id and its position in frame pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecTip {
    pub r: (i32, i32, i32, i32),
    pub id: u16,
    pub at: (i32, i32),
    /// The record's help id (`+0x13BE`, the organiser's slot 30 0x5FDEF0 for help mode).
    pub help: u16,
}

thread_local! {
    /// The tooltip zones collected while the organiser draws ([`tips_begin`] .. [`tips_end`]).
    static TIPS: std::cell::RefCell<Option<Vec<RecTip>>> = const { std::cell::RefCell::new(None) };
}

/// Starts collecting the tooltip zones of the records drawn from now on.
///
/// The organiser's hit tests (`Organiser_hit_regions` 0x58F100 and the page tests it calls) test the same button
/// and group records that the page draws, and each hit sets the tooltip id from the record (0x62A6C0: button
/// `+0xC` at (x + 5, y - 10); 0x62ACA0: group `+0xE` + item, position by the coordinate list). Collecting them
/// while drawing gives every drawn record its tooltip; the last one drawn wins where they overlap.
pub fn tips_begin() {
    TIPS.with(|t| *t.borrow_mut() = Some(Vec::new()));
    TIP_TEXTS.with(|t| t.borrow_mut().clear());
}

/// Fan (run 82 ao): the first tooltip id of a text tooltip ([`tip_push_text`]): id `FAN_TIP + i` shows text i of
/// [`tip_texts_take`] (no `Tooltips.dat` entry; the ids of the original's records are far below).
pub const FAN_TIP: u16 = 0xF000;

thread_local! {
    /// The texts of the Fan text tooltips collected since [`tips_begin`].
    static TIP_TEXTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Fan (run 82 ao): a tooltip zone with its own text (the Fan parts of the original's records: the clipboard's
/// sub-tabs and the informer ticks of colour slots 4..7), at `at` (frame pixels), while collecting.
pub fn tip_push_text(r: (i32, i32, i32, i32), at: (i32, i32), text: String) {
    tip_push_guide(r, at, text, 0);
}

/// A text tooltip with an optional context-help topic.
pub fn tip_push_guide(r: (i32, i32, i32, i32), at: (i32, i32), text: String, help: u16) {
    if TIPS.with(|v| v.borrow().is_none()) {
        return;
    }
    let i = TIP_TEXTS.with(|t| {
        let mut t = t.borrow_mut();
        t.push(text);
        t.len() - 1
    });
    tip_push(RecTip { r, id: FAN_TIP + i as u16, at, help });
}

/// The texts of the Fan text tooltips of the last collection ([`tip_push_text`]).
pub fn tip_texts_take() -> Vec<String> {
    TIP_TEXTS.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

/// The tooltip zones collected since [`tips_begin`], in draw order; collecting stops.
pub fn tips_end() -> Vec<RecTip> {
    TIPS.with(|t| t.borrow_mut().take().unwrap_or_default())
}

/// Adds a tooltip zone (neither a tooltip nor a help id: not added) while collecting.
pub fn tip_push(t: RecTip) {
    if t.id != 0 || t.help != 0 {
        TIPS.with(|v| {
            if let Some(v) = v.borrow_mut().as_mut() {
                v.push(t);
            }
        });
    }
}

/// The tooltip zone of a button record (0x62A6C0): its `+0xC` at (record x + 5, record y - 10) on the box `bx`.
pub fn tip_btn(f: &Frame, b: Pair<BtnRec>, bx: (i32, i32, i32, i32), ox: i32, oy: i32) {
    let (r, x, y) = if f.small { (b.r640, b.r640.x, b.r640.y) } else { (b.r800, ox + b.r800.x, oy + b.r800.y) };
    tip_push(RecTip { r: bx, id: r.tip, at: (x + 5, y - 10), help: r.help });
}

/// The tooltip zone of a text record that its page hit-tests with `Org_rec_text_hit` 0x62A800 (the Lieutenants
/// page's squad rows, the Save / Load slots; the clipboard / CD rows have none): the mouse in x..=x+w, y..=y+h (edges
/// included), its tooltip `+0x12` and help `+0x10`, the tooltip at (record x, record y + h + 5).
pub fn tip_text(f: &Frame, t: Pair<TextRec>, ox: i32, oy: i32) {
    let (r, at) = if f.small {
        let r = t.r640;
        let (x0, y0) = (virt_640(r.x), virt_640(r.y));
        ((x0, y0, virt_640(r.x + r.w + 1) - x0, virt_640(r.y + r.h + 1) - y0), (r.x, r.y + r.h + 5))
    } else {
        let r = t.r800;
        ((ox + r.x, oy + r.y, r.w + 1, r.h + 1), (ox + r.x, oy + r.y + r.h + 5))
    };
    let rec = if f.small { t.r640 } else { t.r800 };
    tip_push(RecTip { r, id: rec.tip, at, help: rec.help });
}

/// The number of tooltip zones collected so far (0 when not collecting): with [`tips_drop_since`] the zones of
/// records a page draws but its hit test does not test (run 35 J: the Resources page's report column, clipboard
/// button and card buttons, 0x591800; the lawyer's mode group under the crime / legal card, 0x591450).
pub fn tips_mark() -> usize {
    TIPS.with(|v| v.borrow().as_ref().map_or(0, Vec::len))
}

/// Drops the tooltip zones collected since `mark` ([`tips_mark`]).
pub fn tips_drop_since(mark: usize) {
    TIPS.with(|v| {
        if let Some(v) = v.borrow_mut().as_mut() {
            v.truncate(mark);
        }
    });
}

/// A zone that the page's hit test finds before the records under it but that sets no tooltip or help id (the
/// Volume panel's knobs, 0x62A670 in `OrgOptions_hit` 0x592450): no tooltip there, whatever lies below.
pub fn tip_block(r: (i32, i32, i32, i32)) {
    TIPS.with(|v| {
        if let Some(v) = v.borrow_mut().as_mut() {
            v.push(RecTip { r, id: 0, at: (0, 0), help: 0 });
        }
    });
}

/// The button and group records of the 800 set by what they draw, for the pages that draw from fixed positions
/// (pages.rs): button key (file `+4`, normal sprite `+5`, x, y), group key (file `+5`, background `+6`, x, y); the
/// first record of a key in set order (the same key in other members carries the same tooltip where checked: the
/// map pages' close button (718, 48) is tooltip 160 in all of them).
struct ByPlace {
    btn: std::collections::HashMap<(u8, u8, i32, i32), Pair<BtnRec>>,
    group: std::collections::HashMap<(u8, u8, i32, i32), u32>,
    exe: Vec<u8>,
}

static BY_PLACE: OnceLock<Option<ByPlace>> = OnceLock::new();

/// Every record table of this file read (organiser.rs `warm_up`, run 80 b).
pub fn warm_up() {
    let _ = (by_place(), lt_card(), lt_hood(), lt_tabs(), common(), res_top(), res_left(), res_right(), bld_pay_recs());
    let _ = (diplomacy_page(), recruit_page(), hoodlist_page(), staff(&ACC, &ACCOUNTANT), staff(&LAW, &LAWYER));
}

fn by_place() -> Option<&'static ByPlace> {
    BY_PLACE
        .get_or_init(|| {
            let exe = org_art::exe()?;
            let set = pe_slice(&exe, org_art::SET800, SET_LEN)?.to_vec();
            let mut btn = std::collections::HashMap::new();
            let mut group = std::collections::HashMap::new();
            let mut o = 0;
            while o + 0x10 <= set.len() {
                let (x, y) = (i16at(&set, o), i16at(&set, o + 2));
                if (0..800).contains(&x) && (0..600).contains(&y) {
                    let va = org_art::SET800 + o as u32;
                    if let Some(p) = read(&exe, va, 0, BtnRec::parse) {
                        btn.entry((set[o + 4], set[o + 5], x, y)).or_insert(p);
                    }
                    group.entry((set[o + 5], set[o + 6], x, y)).or_insert(va);
                }
                o += 2;
            }
            Some(ByPlace { btn, group, exe: exe.to_vec() })
        })
        .as_ref()
}

/// The button record that draws normal sprite `sprite` of `file` at the 800 position (x, y).
pub fn btn_at(file: u8, sprite: u8, x: i32, y: i32) -> Option<Pair<BtnRec>> {
    by_place()?.btn.get(&(file, sprite, x, y)).copied()
}

/// The group record with background `bg` of `file` at the 800 position (x, y).
pub fn group_at(file: u8, bg: u8, x: i32, y: i32) -> Option<Group> {
    let b = by_place()?;
    Group::load(&b.exe, *b.group.get(&(file, bg, x, y))?, 0)
}

/// The tooltip position of item `i` of a group (0x62ACA0) in frame pixels: group origin (gx, gy), item offset
/// (dx, dy), (w, h) of the group's first pressed sprite (0x6A08C0 / 0x6A08D0).
pub fn group_tip_at(list: u8, (gx, gy): Xy, (dx, dy): Xy, (w, h): Xy) -> (i32, i32) {
    match list {
        0 | 10 => (gx + w + 10, gy + dy + (h >> 1)),
        1 | 2 | 6 | 7 | 8 => (gx - 0x37, gy + dy),
        3 | 9 => (gx + dx + w + 5, gy + dy),
        4 => (gx + dx, gy + h + 5),
        5 => (gx - 0x2D, gy + dy),
        _ => (gx, gy),
    }
}

/// The tooltip zones of a group's items on their boxes (0x62ACA0: id `+0xE` + item, also for disabled items).
pub fn tip_group(f: &Frame, oa: &org_art::OrgArt, g: &Group, boxes: &[(i32, i32, i32, i32)], ox: i32, oy: i32) {
    let (r, items) = if f.small { (g.rec.r640, &g.items.r640) } else { (g.rec.r800, &g.items.r800) };
    if r.tip == 0 && r.help == 0 {
        return;
    }
    let (gx, gy) = if f.small { (r.x, r.y) } else { (ox + r.x, oy + r.y) };
    let wh = oa.sprite(r.file, u16::from(r.pressed)).map_or((0, 0), |s| (i32::from(s.w), i32::from(s.h)));
    for (i, (&bx, &d)) in boxes.iter().zip(items.iter()).enumerate() {
        let k = i as u16;
        tip_push(RecTip { r: bx, id: if r.tip == 0 { 0 } else { r.tip + k }, at: group_tip_at(r.list, (gx, gy), d, wh), help: if r.help == 0 { 0 } else { r.help + k } });
    }
}

/// The lieutenant card records.
pub struct LtCard {
    pub card: Pair<SprRec>,
    pub portrait: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    pub paybox: Pair<SprRec>,
    pub first: Pair<TextRec>,
    pub nick: Pair<TextRec>,
    pub last: Pair<TextRec>,
    pub demanded: Pair<TextRec>,
    pub paid: Pair<TextRec>,
    pub badge: Pair<SprRec>,
    pub digits: Pair<SprRec>,
    pub digit_pos: [Pair<Xy>; 3],
    pub digit_size: [Pair<Xy>; 3],
    pub buttons: [Pair<BtnRec>; 5],
    pub skill_panel: Pair<SprRec>,
    /// The 11 skill labels: record and its text (the exe string at the record's +0x14 pointer).
    pub skill_labels: Vec<(Pair<TextRec>, String)>,
    /// `stars[row] = (full, half)`: five full-star and five half-star records per row.
    pub stars: Vec<([Pair<SprRec>; 5], [Pair<SprRec>; 5])>,
}

/// The C string at the pointer in the text record `va + 0x14` (0x629FC0 variant).
fn rec_string(exe: &[u8], va: u32) -> Option<String> {
    if let Some(s) = formats::tables::ui_text::independent_word(va) {
        return Some(s.into());
    }
    let p = pe_slice(exe, va + 0x14, 4)?;
    let ptr = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    let b = pe_slice(exe, ptr, 40)?;
    let n = b.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&b[..n]).into_owned())
}

impl LtCard {
    pub fn load(exe: &[u8]) -> Option<LtCard> {
        let s = |o| read(exe, lt::MEMBER800, o, SprRec::parse);
        let t = |o| read(exe, lt::MEMBER800, o, TextRec::parse);
        Some(LtCard {
            card: s(lt::CARD)?,
            portrait: s(lt::PORTRAIT)?,
            plate: s(lt::PLATE)?,
            paybox: s(lt::PAYBOX)?,
            first: t(lt::FIRST)?,
            nick: t(lt::NICK)?,
            last: t(lt::LAST)?,
            demanded: t(lt::DEMANDED)?,
            paid: t(lt::PAID)?,
            badge: s(lt::BADGE)?,
            digits: s(lt::DIGITS)?,
            digit_pos: [0, 1, 2].map(|i| read(exe, lt::MEMBER800, lt::DIGIT_POS[i], xy)).into_iter().collect::<Option<Vec<_>>>()?.try_into().ok()?,
            digit_size: [0, 1, 2].map(|i| read(exe, lt::MEMBER800, lt::DIGIT_SIZE[i], xy)).into_iter().collect::<Option<Vec<_>>>()?.try_into().ok()?,
            buttons: lt::BUTTONS.map(|o| read(exe, lt::MEMBER800, o, BtnRec::parse)).into_iter().collect::<Option<Vec<_>>>()?.try_into().ok()?,
            skill_panel: s(lt::SKILL_PANEL)?,
            skill_labels: (0..11)
                .map(|k| {
                    let o = lt::SKILL_LABEL + lt::SKILL_LABEL_STRIDE * k;
                    Some((t(o)?, rec_string(exe, lt::MEMBER800 + o)?))
                })
                .collect::<Option<_>>()?,
            stars: (0..11)
                .map(|row| {
                    let base = lt::STARS + lt::STAR_ROW * row;
                    let five = |b: u32| -> Option<[Pair<SprRec>; 5]> {
                        (0..5).map(|i| s(b + 6 * i)).collect::<Option<Vec<_>>>()?.try_into().ok()
                    };
                    Some((five(base)?, five(base + lt::STAR_HALF)?))
                })
                .collect::<Option<_>>()?,
        })
    }
}

/// `FUN_0062b810` (digit counter): the decimal digits of `|v|` (sprite `digits.sprite + digit` of `digits.file`),
/// each advancing by its width + 2, centred in the `size` box at `pos`, vertically centred per digit. `ox/oy` is
/// the organiser origin (ignored on the 640 frame, which uses the 640 twins of the records). Sprite widths are
/// the sprites' `w` / `h` (`Sprite_width` / `Sprite_height` 0x6A08C0 / 0x6A08D0 return the bank record's `+0` / `+2`, w / h).
pub fn draw_number(f: &mut Frame, oa: &org_art::OrgArt, digits: Pair<SprRec>, pos: Pair<Xy>, size: Pair<Xy>, ox: i32, oy: i32, v: i32) {
    let small = f.small;
    let (d, p, sz) = if small { (digits.r640, pos.r640, size.r640) } else { (digits.r800, pos.r800, size.r800) };
    let mut ds: Vec<u8> = v.unsigned_abs().to_string().bytes().map(|c| c - b'0').collect();
    if ds.is_empty() {
        ds.push(0);
    }
    let spr: Vec<Option<(i32, i32)>> = ds
        .iter()
        .map(|&k| oa.sprite(d.file, u16::from(d.sprite + k)).map(|s| (i32::from(s.w), i32::from(s.h))))
        .collect();
    let total: i32 = spr.iter().map(|s| s.map_or(0, |s| s.0) + 2).sum::<i32>() - 2;
    let mut x = p.0 + (sz.0 - total) / 2;
    for (&k, s) in ds.iter().zip(&spr) {
        let Some(&(w, h)) = s.as_ref() else { continue };
        let y = p.1 + (sz.1 - h) / 2;
        let idx = u16::from(d.sprite + k);
        if small {
            oa.draw(f, d.file, idx, virt_640(x), virt_640(y));
        } else {
            oa.draw(f, d.file, idx, ox + x, oy + y);
        }
        x += w + 2;
    }
}

static LT: OnceLock<Option<LtCard>> = OnceLock::new();

/// The lieutenant card records of the game folder's exe (None without the exe or the book art).
pub fn lt_card() -> Option<&'static LtCard> {
    LT.get_or_init(|| org_art::exe().and_then(|e| LtCard::load(&e)))
        .as_ref()
}

/// The squad hood card of `Org_draw_lieutenants_left` 0x46FD00 (member `+0x13C4`), drawn while the shown squad
/// record has its flag `+0x20` (a squad row, zones 0x79..0x81 -> 0x417AF0(1)), in the place of the squad panel:
/// card `+0x58E` (56, 212) file 1 #54, the skills panel `+0x12A` with the panel button `+0x4CC`, the portrait at
/// `+0x594` (59, 214), plate `+0x598`, first name / nickname / surname `+0x59E` / `+0x5B2` / `+0x5C6`, pay box
/// `+0x5DA` (252, 309) with the demanded `+0x5E0` (y 309) and paid `+0x5F4` (y 325) wages (mode 2 for a low
/// wage, record flag `+0x22`), then (not while an order is being placed, `+0x2DCC`) the buttons Send Hood to Pool
/// `+0x608` (zone 0x6C, release 0x67E330), Sack Hood `+0x616` (0x6D), Kill Hood `+0x624` (0x6E), Promote Hood
/// `+0x632` (0x6F, release 0x5EDB40), Hood's Pay `+0x640` (0x70, 0x417EB0) and the overlays `+0x64E` / `+0x654`
/// (file 0 #28 / #29 over the portrait, record flags `+0x23` / `+0x24`), then the 11 skill labels and the hood's
/// star rows (the lieutenant card's records).
pub struct LtHoodCard {
    pub card: Pair<SprRec>,
    pub portrait: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    pub names: [Pair<TextRec>; 3],
    pub paybox: Pair<SprRec>,
    pub demanded: Pair<TextRec>,
    pub paid: Pair<TextRec>,
    /// Send to Pool, Sack, Kill, Promote, Hood's Pay.
    pub buttons: [Pair<BtnRec>; 5],
    /// `+0x64E` (file 0 #28, prison bars) / `+0x654` (#29, tied to a chair) at the portrait (59, 214), for the
    /// record flags `+0x23` / `+0x24`, which the shipped game never sets for squad records (organiser.rs
    /// `hood_card_flags`, BUGS.md GU4).
    pub overlays: [Pair<SprRec>; 2],
}

/// The two pay editors of the Lieutenants page, drawn by 0x471280 (member `+0x13C8`) on the right page: the card's
/// (slot flag `+0x31`, 0x417E40) and the squad hood's (record flag `+0x30`, 0x417EB0). Each: panel (428, 430) file 0
/// #97, Increase / Decrease (zones 0xA0 / 0xA1, resp. 0xA2 / 0xA3; tooltips 143 / 144, held states `+0x145D` /
/// `+0x145E` resp. `+0x145F` / `+0x1460`), the offer `+0x4138` (`Org_draw_money` 0x62B3B0 with the size record of
/// member `+0x13C4` `+0x716` resp. `+0x78C`), the cash panel and the gang's cash `+0x514`.
#[derive(Clone, Copy)]
pub struct LtPayEd {
    pub panel: Pair<SprRec>,
    pub up: Pair<BtnRec>,
    pub down: Pair<BtnRec>,
    pub pos: Pair<Xy>,
    pub size: Pair<Xy>,
    pub digits: Pair<SprRec>,
    pub cash_panel: Pair<SprRec>,
    pub cash_pos: Pair<Xy>,
    pub cash_size: Pair<Xy>,
    pub cash_digits: Pair<SprRec>,
}

impl LtHoodCard {
    pub fn load(exe: &[u8]) -> Option<LtHoodCard> {
        let m = lt::MEMBER800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let t = |o| read(exe, m, o, TextRec::parse);
        let b = |o| read(exe, m, o, BtnRec::parse);
        Some(LtHoodCard {
            card: s(0x58E)?,
            portrait: s(0x594)?,
            plate: s(0x598)?,
            names: [t(0x59E)?, t(0x5B2)?, t(0x5C6)?],
            paybox: s(0x5DA)?,
            demanded: t(0x5E0)?,
            paid: t(0x5F4)?,
            buttons: [b(0x608)?, b(0x616)?, b(0x624)?, b(0x632)?, b(0x640)?],
            overlays: [s(0x64E)?, s(0x654)?],
        })
    }
}

impl LtPayEd {
    /// `squad` false: the card's editor (`+0x13C8 + 0x10..`), true: the squad hood's (`+0x86..`).
    pub fn load(exe: &[u8], squad: bool) -> Option<LtPayEd> {
        let c = COMMON800;
        let o = if squad { 0x76 } else { 0 };
        let s = |o| read(exe, c, o, SprRec::parse);
        let b = |o| read(exe, c, o, BtnRec::parse);
        let p = |m, o| read(exe, m, o, xy);
        Some(LtPayEd {
            panel: s(0x10 + o)?,
            up: b(0x16 + o)?,
            down: b(0x24 + o)?,
            pos: p(c, 0x32 + o)?,
            size: p(lt::MEMBER800, if squad { 0x78C } else { 0x716 })?,
            digits: s(0x3A)?,
            cash_panel: s(0x48 + if squad { 0x68 } else { 0 })?,
            cash_pos: p(c, 0x4E + if squad { 0x68 } else { 0 })?,
            cash_size: p(c, 0x52 + if squad { 0x68 } else { 0 })?,
            cash_digits: s(0x56 + if squad { 0x68 } else { 0 })?,
        })
    }
}

static LT_HOOD: OnceLock<Option<(LtHoodCard, LtPayEd, LtPayEd)>> = OnceLock::new();

/// The squad hood card and the two pay editors (card, squad hood) of the Lieutenants page.
pub fn lt_hood() -> Option<&'static (LtHoodCard, LtPayEd, LtPayEd)> {
    LT_HOOD
        .get_or_init(|| {
            let e = org_art::exe()?;
            Some((LtHoodCard::load(&e)?, LtPayEd::load(&e, false)?, LtPayEd::load(&e, true)?))
        })
        .as_ref()
}

/// Record offsets of a staff card (accountant: member `+0x13E8` = 0x7AD758, lawyer: `+0x13F0` = 0x7ACEE8). Both
/// have the card background `+0x10` (55, 48) file 1 #0 and `+0x16` (56, 48) #85; they differ in the offsets.
#[derive(Clone, Copy)]
pub struct StaffOffs {
    pub member800: u32,
    pub portrait: u32,
    pub plate: u32,
    pub badge: u32,
    /// First / nickname / surname text records.
    pub names: [u32; 3],
    pub paybox: u32,
    /// `$` wage paid (y 179) and demanded (y 163) text records.
    pub paid: u32,
    pub demanded: u32,
    /// The action buttons: Sack, Kill, pay editor, and (accountant only) the Evade Tax switch `+0xF6`.
    pub buttons: [Option<u32>; 4],
    /// Buttons only the Resources page draws (lawyer `+0x134` / `+0x142`, state 2).
    pub res_extra: [Option<u32>; 2],
    pub digits: u32,
    pub digit_pos: u32,
    pub digit_size: u32,
    /// Drawn instead of the plate when the card flag `+0x25` (arrested, person `+0x84` bit 7) is set: file 0 #28
    /// prison bars over the portrait.
    pub arrested: u32,
    /// Drawn instead of portrait and plate when `+0x26` (captive, `+0x84` bit 19) is set: file 0 #29.
    pub captive: u32,
    /// Five full-star records (6 bytes apart) and five half-star records of the intelligence bar `+0x24`.
    pub stars: u32,
    pub half: u32,
}

/// `Org_draw_accountant_left` 0x4747C0 (member 0x7AD758).
pub const ACCOUNTANT: StaffOffs = StaffOffs {
    member800: 0x7AD758,
    portrait: 0x1C,
    plate: 0x38,
    badge: 0x3E,
    names: [0x62, 0x76, 0x8A],
    paybox: 0x9E,
    paid: 0xB8,
    demanded: 0xA4,
    buttons: [Some(0xCC), Some(0xDA), Some(0xE8), Some(0xF6)],
    res_extra: [None, None],
    digits: 0x4C,
    digit_pos: 0x5A,
    digit_size: 0x5E,
    arrested: 0x26,
    captive: 0x2C,
    stars: 0x104,
    half: 0x122,
};

/// `Org_draw_lawyer_left` 0x475570 (member 0x7ACEE8). Records +0x134 / +0x142 (buttons at (337, 50) / (306, 49),
/// zones 0x76 / 0x77) are the Reports / Orders buttons, drawn with the states `+0x1461` / `+0x1462` (0x4758AD /
/// 0x4758C7) by the lawyer page (organiser/lawyer.rs `LawPage::reports` / `orders`), not here. The paid text is +0xB2 (y 179), the demanded +0x9E (y 163),
/// as on the lieutenant card (`0x38FC` / `0x3900` are built in that order).
pub const LAWYER: StaffOffs = StaffOffs {
    member800: 0x7ACEE8,
    portrait: 0x1C,
    plate: 0x32,
    badge: 0x38,
    names: [0x5C, 0x70, 0x84],
    paybox: 0x98,
    paid: 0xB2,
    demanded: 0x9E,
    buttons: [Some(0xC6), Some(0xD4), Some(0xE2), None],
    res_extra: [Some(0x134), Some(0x142)],
    digits: 0x46,
    digit_pos: 0x54,
    digit_size: 0x58,
    arrested: 0x20,
    captive: 0x26,
    stars: 0xF0,
    half: 0x10E,
};

/// A staff card's records of both sets.
pub struct StaffCard {
    pub bg: [Pair<SprRec>; 2],
    pub portrait: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    pub badge: Pair<SprRec>,
    pub paybox: Pair<SprRec>,
    pub names: [Pair<TextRec>; 3],
    pub paid: Pair<TextRec>,
    pub demanded: Pair<TextRec>,
    pub buttons: Vec<Pair<BtnRec>>,
    pub res_extra: Vec<Pair<BtnRec>>,
    pub digits: Pair<SprRec>,
    pub digit_pos: Pair<Xy>,
    pub digit_size: Pair<Xy>,
    pub arrested: Pair<SprRec>,
    pub captive: Pair<SprRec>,
    /// `stars[i] = (full, half)`, i 0..5.
    pub stars: Vec<(Pair<SprRec>, Pair<SprRec>)>,
}

impl StaffCard {
    pub fn load(exe: &[u8], o: &StaffOffs) -> Option<StaffCard> {
        let m = o.member800;
        let s = |off| read(exe, m, off, SprRec::parse);
        let t = |off| read(exe, m, off, TextRec::parse);
        Some(StaffCard {
            bg: [s(0x10)?, s(0x16)?],
            portrait: s(o.portrait)?,
            plate: s(o.plate)?,
            badge: s(o.badge)?,
            paybox: s(o.paybox)?,
            names: [t(o.names[0])?, t(o.names[1])?, t(o.names[2])?],
            paid: t(o.paid)?,
            demanded: t(o.demanded)?,
            buttons: o.buttons.iter().flatten().map(|&b| read(exe, m, b, BtnRec::parse)).collect::<Option<_>>()?,
            res_extra: o.res_extra.iter().flatten().map(|&b| read(exe, m, b, BtnRec::parse)).collect::<Option<_>>()?,
            digits: s(o.digits)?,
            digit_pos: read(exe, m, o.digit_pos, xy)?,
            digit_size: read(exe, m, o.digit_size, xy)?,
            arrested: s(o.arrested)?,
            captive: s(o.captive)?,
            stars: (0..5).map(|i| Some((s(o.stars + 6 * i)?, s(o.half + 6 * i)?))).collect::<Option<_>>()?,
        })
    }
}

/// A group record (`Org_draw_group_rec` 0x629B10): `i16 x, i16 y, u8 list, u8 file, u8 bg, u8 pressed,
/// u8 disabled, u8 count` (10 bytes). The draw puts the background sprite `bg` at (x, y), then for each item
/// `i < count` in state 1 the sprite `pressed + i`, in state 2 `disabled + i` (state 0 draws nothing: the
/// background shows the normal item) at (x + xs[i], y + ys[i]) of coordinate list `list` ([`coord_list`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupRec {
    pub x: i32,
    pub y: i32,
    pub list: u8,
    pub file: u8,
    pub bg: u8,
    pub pressed: u8,
    pub disabled: u8,
    pub count: u8,
    /// Zone of item 0 (`+0xA`), help id (`+0xC`) and tooltip id (`+0xE`) (0x62ACA0: + the item index).
    pub zone: u16,
    pub help: u16,
    pub tip: u16,
}

impl GroupRec {
    pub fn parse(b: &[u8]) -> Option<GroupRec> {
        let u = |o: usize| b.get(o..o + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]));
        (b.len() >= 10).then(|| GroupRec {
            zone: u(0xA),
            help: u(0xC),
            tip: u(0xE),
            x: i16at(b, 0),
            y: i16at(b, 2),
            list: b[4],
            file: b[5],
            bg: b[6],
            pressed: b[7],
            disabled: b[8],
            count: b[9],
        })
    }

    /// The sprite of item `i` in `state` (None for state 0, which draws nothing).
    pub fn item_sprite(&self, i: usize, state: u8) -> Option<u8> {
        match state {
            1 => Some(self.pressed.wrapping_add(i as u8)),
            2 => Some(self.disabled.wrapping_add(i as u8)),
            _ => None,
        }
    }
}

/// The 11 coordinate lists of the organiser (`Organiser_ctor` 0x5FC220): organiser `+0x1390 + 4k` points at the
/// `u16` x offsets of list k, `+0x1364 + 4k` at the y offsets (800 set addresses; the 640 lists are
/// [`SET_LEN`] lower like the members). The lists overlap in memory; a group record reads `count` entries.
pub const COORD_X800: [u32; 11] = [
    0x7AB2D0, 0x7AB300, 0x7AB340, 0x7AB370, 0x7AB3A0, 0x7AB3E8, 0x7AB408, 0x7AB3C8, 0x7AB438, 0x7AB440, 0x7AB450,
];
pub const COORD_Y800: [u32; 11] = [
    0x7AB2E8, 0x7AB320, 0x7AB358, 0x7AB388, 0x7AB3B0, 0x7AB3F8, 0x7AB418, 0x7AB3D8, 0x7AB43C, 0x7AB448, 0x7AB458,
];

/// The first `n` (x, y) offsets of coordinate list `k` (800 set, or the 640 set with `small`).
pub fn coord_list(exe: &[u8], k: u8, n: usize, small: bool) -> Option<Vec<Xy>> {
    let k = usize::from(k);
    let d = if small { SET_LEN } else { 0 };
    let xs = pe_slice(exe, COORD_X800.get(k)? - d, 2 * n as u32)?;
    let ys = pe_slice(exe, COORD_Y800.get(k)? - d, 2 * n as u32)?;
    let u = |b: &[u8], i: usize| i32::from(u16::from_le_bytes([b[2 * i], b[2 * i + 1]]));
    (xs.len() >= 2 * n && ys.len() >= 2 * n).then(|| (0..n).map(|i| (u(xs, i), u(ys, i))).collect())
}

/// A group record of both sets with the item offsets of its coordinate list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub rec: Pair<GroupRec>,
    pub items: Pair<Vec<Xy>>,
}

impl Group {
    pub fn load(exe: &[u8], member800: u32, off: u32) -> Option<Group> {
        let rec = read(exe, member800, off, GroupRec::parse)?;
        let items = Pair {
            r800: coord_list(exe, rec.r800.list, usize::from(rec.r800.count), false)?,
            r640: coord_list(exe, rec.r640.list, usize::from(rec.r640.count), true)?,
        };
        Some(Group { rec, items })
    }
}

/// The click boxes of a group's items (`Org_group_hit` 0x62ACA0), relative to the group's position: item i takes
/// x ..= x + w, y ..= y + h from its place in the coordinate list, with (w, h) the size of the group's first pressed
/// sprite (0x6A08C0 / 0x6A08D0). The sprites' own offsets do not count there. The first item that holds the mouse
/// wins, so a later one loses the line it shares with an earlier one. Before that the mouse must be on a painted pixel
/// of the background (0x6A1420): its unpainted edge lines are taken off the boxes (what is left inside them is at most
/// five corner pixels of a whole clipboard group).
fn group_boxes(bg: &formats::spr::Sprite, (w, h): Xy, items: &[Xy]) -> Vec<(i32, i32, i32, i32)> {
    let painted = |x: i32, y: i32| {
        let (cx, cy) = (x - i32::from(bg.x), y - i32::from(bg.y));
        cx >= 0 && cy >= 0 && cx < i32::from(bg.w) && cy < i32::from(bg.h) && bg.pixels[(cy * i32::from(bg.w) + cx) as usize] != 0
    };
    let mut out: Vec<(i32, i32, i32, i32)> = Vec::new();
    for (i, &(x, y)) in items.iter().enumerate() {
        let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
        for &(ex, ey) in &items[..i] {
            if (x - ex).abs() <= w && (y - ey).abs() <= h {
                // a neighbour below or above, or beside
                if (x - ex).abs() <= (y - ey).abs() {
                    if ey <= y { y0 = y0.max(ey + h + 1) } else { y1 = y1.min(ey - 1) }
                } else if ex <= x {
                    x0 = x0.max(ex + w + 1);
                } else {
                    x1 = x1.min(ex - 1);
                }
            }
        }
        let col = |x: i32, y0: i32, y1: i32| (y0..=y1).any(|y| painted(x, y));
        let row = |y: i32, x0: i32, x1: i32| (x0..=x1).any(|x| painted(x, y));
        while x0 <= x1 && !col(x0, y0, y1) {
            x0 += 1;
        }
        while x0 <= x1 && !col(x1, y0, y1) {
            x1 -= 1;
        }
        while y0 <= y1 && !row(y0, x0, x1) {
            y0 += 1;
        }
        while y0 <= y1 && !row(y1, x0, x1) {
            y1 -= 1;
        }
        out.push((x0, y0, (x1 + 1 - x0).max(0), (y1 + 1 - y0).max(0)));
    }
    out
}

/// Draws a group (`Org_draw_group_rec` 0x629B10) with the item `states` (0 normal, 1 pressed, 2 disabled) like
/// [`draw_spr`]; returns each item's click box ([`group_boxes`]) in virtual coordinates.
pub fn draw_group(f: &mut Frame, oa: &org_art::OrgArt, g: &Group, states: &[u8], ox: i32, oy: i32) -> Vec<(i32, i32, i32, i32)> {
    let small = f.small;
    let (r, items) = if small { (g.rec.r640, &g.items.r640) } else { (g.rec.r800, &g.items.r800) };
    let at = |x: i32, y: i32| if small { (virt_640(x), virt_640(y)) } else { (ox + x, oy + y) };
    let (bx, by) = at(r.x, r.y);
    if log_draws() {
        eprintln!("GRP file {} bg {} count {} at {},{} states {:?}", r.file, r.bg, r.count, bx, by, states);
    }
    oa.draw(f, r.file, u16::from(r.bg), bx, by);
    for (i, &(dx, dy)) in items.iter().enumerate() {
        let (vx, vy) = at(r.x + dx, r.y + dy);
        if let Some(sp) = r.item_sprite(i, states.get(i).copied().unwrap_or(0)) {
            oa.draw(f, r.file, u16::from(sp), vx, vy);
        }
    }
    let boxes = match (oa.sprite(r.file, u16::from(r.bg)), oa.sprite(r.file, u16::from(r.pressed))) {
        (Some(bg), Some(p)) => group_boxes(bg, (i32::from(p.w), i32::from(p.h)), items),
        _ => items.iter().map(|&(x, y)| (x, y, 0, 0)).collect(),
    };
    let boxes: Vec<_> = boxes
        .into_iter()
        .map(|(x, y, w, h)| {
            let ((x0, y0), (x1, y1)) = (at(r.x + x, r.y + y), at(r.x + x + w, r.y + y + h));
            (x0, y0, x1 - x0, y1 - y0)
        })
        .collect();
    if log_draws() {
        for (i, &(x, y, _, _)) in boxes.iter().enumerate() {
            let (left, top) = f.map(x, y);
            eprintln!("CONTROL g{}-{}-{i} {left} {top}", r.file, r.bg);
        }
    }
    tip_group(f, oa, g, &boxes, ox, oy);
    boxes
}

/// Records of the lieutenant tab group and the squad panel of `Org_draw_lieutenants_left` 0x46FD00.
pub mod lt_tabs {
    /// Tab group (11, 48): list 0, file 0, background #30, pressed #63 + i, disabled #71 + i, 8 tabs.
    pub const GROUP: u32 = 0x660;
    /// Head sprite of tab i: `+0x670 + 0xE·i` (22, 82 + 65 i) file 1 #67 + rank (`slot +0x2C`), drawn when the tab
    /// is not disabled.
    pub const HEAD: u32 = 0x670;
    pub const HEAD_STRIDE: u32 = 0xE;
    /// Panel button (58, 525) file 0 #21 (zone 0x6B), drawn with the skills panel, the squad panel and the member
    /// card.
    pub const PANEL_BTN: u32 = 0x4CC;
    /// Squad rows: 9 text records `+0x4DA + 0x14·i` (88, 359 + 16 i), ink 136 / 181 / 176.
    pub const ROWS: u32 = 0x4DA;
    pub const ROW_STRIDE: u32 = 0x14;
    pub const NROWS: u32 = 9;
}

/// The lieutenant tab group, tab heads, panel button and squad rows.
pub struct LtTabs {
    pub group: Group,
    pub heads: Vec<Pair<SprRec>>,
    pub panel_btn: Pair<BtnRec>,
    pub rows: Vec<Pair<TextRec>>,
}

impl LtTabs {
    pub fn load(exe: &[u8]) -> Option<LtTabs> {
        let m = lt::MEMBER800;
        let group = Group::load(exe, m, lt_tabs::GROUP)?;
        let n = u32::from(group.rec.r800.count);
        Some(LtTabs {
            heads: (0..n).map(|i| read(exe, m, lt_tabs::HEAD + lt_tabs::HEAD_STRIDE * i, SprRec::parse)).collect::<Option<_>>()?,
            group,
            panel_btn: read(exe, m, lt_tabs::PANEL_BTN, BtnRec::parse)?,
            rows: (0..lt_tabs::NROWS).map(|i| read(exe, m, lt_tabs::ROWS + lt_tabs::ROW_STRIDE * i, TextRec::parse)).collect::<Option<_>>()?,
        })
    }
}

static TABS: OnceLock<Option<LtTabs>> = OnceLock::new();

/// The lieutenant tab / squad panel records of the game folder's exe.
pub fn lt_tabs() -> Option<&'static LtTabs> {
    TABS.get_or_init(|| org_art::exe().and_then(|e| LtTabs::load(&e)))
        .as_ref()
}

static ACC: OnceLock<Option<StaffCard>> = OnceLock::new();
static LAW: OnceLock<Option<StaffCard>> = OnceLock::new();

fn staff(cell: &'static OnceLock<Option<StaffCard>>, o: &StaffOffs) -> Option<&'static StaffCard> {
    cell.get_or_init(|| org_art::exe().and_then(|e| StaffCard::load(&e, o)))
        .as_ref()
}

/// The accountant card records of the game folder's exe.
pub fn accountant_card() -> Option<&'static StaffCard> {
    staff(&ACC, &ACCOUNTANT)
}

/// The lawyer card records of the game folder's exe.
pub fn lawyer_card() -> Option<&'static StaffCard> {
    staff(&LAW, &LAWYER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_offsets_widen_before_the_addition() {
        assert_eq!(sprite_index(250, (-1i32) as u8), 505);
        assert_eq!(sprite_index(250, 5), 255);
        assert_eq!(sprite_index(250, 256i32 as u8), 250);
        for base in 0..=u8::MAX {
            for add in 0..=u8::MAX {
                let index = sprite_index(base, add);
                assert!(index >= u16::from(base) && index >= u16::from(add));
                assert_eq!(index - u16::from(base), u16::from(add));
                assert!(index <= 510);
            }
        }
    }

    #[test]
    fn parse_records() {
        let b = [0x92, 0, 0x4E, 0, 0x73, 0, 0x15, 0, 0x15, 0, 0xB0, 0, 0xB0, 0];
        let t = TextRec::parse(&b).unwrap();
        assert_eq!(t, TextRec { x: 146, y: 78, w: 115, h: 21, ink: [(21, 0), (176, 0), (176, 0)], help: 0, tip: 0 });
        assert_eq!(SprRec::parse(&[0x38, 0, 0x30, 0, 1, 29]), Some(SprRec { x: 56, y: 48, file: 1, sprite: 29 }));
        assert_eq!(TextRec::parse(&b[..13]), None);
    }

    /// 0x62ACA0: an item takes its own place in the list and w + 1 by h + 1 pixels, whatever the offsets of its sprite;
    /// the first item keeps the line two of them share; unpainted edges of the background take no click.
    #[test]
    fn group_click_boxes() {
        // 40 x 80, the right column and the two lowest rows not painted
        let (w, h) = (40, 80);
        let pixels = (0..w * h).map(|i| u8::from(i % w < w - 1 && i / w < h - 2)).collect();
        let bg = formats::spr::Sprite { w: w as i16, h: h as i16, x: 0, y: 0, frame_w: w as i16, frame_h: h as i16, pixels };
        let b = group_boxes(&bg, (31, 31), &[(2, 4), (2, 36), (2, 67)]);
        assert_eq!(b, [(2, 4, 32, 32), (2, 36, 32, 32), (2, 68, 32, 10)]);
        // beside each other
        assert_eq!(group_boxes(&bg, (19, 9), &[(0, 0), (19, 0)]), [(0, 0, 20, 10), (20, 0, 19, 10)]);
    }

    /// The clipboard's sub-tabs: the click on the first row of a cell counts (the original's zone starts there; the
    /// port's started a row lower with the sprite's offset).
    #[test]
    fn a_clipboard_sub_tab_starts_at_its_record() {
        let Ok(game) = formats::GameDir::locate(&[]) else { return };
        if !game.has_executable() {
            return;
        }
        org_art::init(&game);
        let (Some(oa), Some(r)) = (org_art::get(), crate::organiser::clipboard::recs()) else { return };
        let g = &r.subs[0][0];
        let boxes = draw_group(&mut Frame::new(800, 600), oa, g, &vec![0; g.items.r800.len()], 0, 0);
        assert_eq!(boxes[5].1, g.rec.r800.y + g.items.r800[5].1);
        assert!(boxes[5].1 <= 496 && boxes[5].0 <= 100);
    }

    #[test]
    fn virt_640_maps_back() {
        let mut f = Frame::new(640, 480);
        f.small = true;
        for p in 0..640 {
            assert_eq!(f.map(virt_640(p), 0).0, p);
        }
    }

    /// The card records of the shipped exe (skips without an install copy in `re/original`).
    #[test]
    fn lt_card_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let c = LtCard::load(&exe).unwrap();
        assert_eq!(c.card.r800, SprRec { x: 56, y: 48, file: 1, sprite: 29 });
        assert_eq!((c.card.r640.x, c.card.r640.y), (45, 38));
        assert_eq!((c.portrait.r800.x, c.portrait.r800.y, c.portrait.r640.x, c.portrait.r640.y), (59, 73, 47, 62));
        assert_eq!(c.plate.r800, SprRec { x: 43, y: 69, file: 1, sprite: 1 });
        assert_eq!(c.paybox.r800, SprRec { x: 252, y: 163, file: 1, sprite: 65 });
        let t = |p: Pair<TextRec>| (p.r800.x, p.r800.y, p.r800.w, p.r800.h, p.r640.x, p.r640.y, p.r640.w, p.r640.h);
        assert_eq!(t(c.first), (146, 78, 115, 21, 120, 63, 90, 16));
        assert_eq!(t(c.nick), (146, 96, 115, 21, 120, 78, 90, 16));
        assert_eq!(t(c.last), (146, 114, 115, 21, 120, 93, 90, 16));
        assert_eq!(t(c.demanded), (258, 163, 37, 21, 208, 132, 35, 16));
        assert_eq!(t(c.paid), (258, 179, 37, 21, 208, 146, 35, 16));
        for p in [c.first, c.nick, c.last, c.demanded, c.paid] {
            assert_eq!(p.r800.ink, [(21, 0), (176, 0), (176, 0)]);
            assert_eq!(p.r640.ink, p.r800.ink);
        }
    }

    #[test]
    fn parse_button_and_xy() {
        let b = [0x3E, 0, 0xA5, 0, 0, 6, 7, 8, 0x65, 0];
        let r = BtnRec::parse(&b).unwrap();
        assert_eq!(r, BtnRec { x: 62, y: 165, b4: 0, sprite: [6, 7, 8], ..r });
        assert_eq!((r.sprite_for(0), r.sprite_for(1), r.sprite_for(2), r.sprite_for(9)), (6, 7, 8, 8));
        assert_eq!(xy(&[0xAD, 0, 0x8F, 0]), Some((173, 143)));
        assert_eq!(xy(&[1, 2, 3]), None);
    }

    /// Rank badge, buttons, counters, skills panel of the lieutenant card (800 values and 640 twins).
    #[test]
    fn lt_card_extras_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let c = LtCard::load(&exe).unwrap();
        assert_eq!(c.badge.r800, SprRec { x: 268, y: 82, file: 1, sprite: 30 });
        assert_eq!(c.badge.r640, SprRec { x: 216, y: 65, file: 1, sprite: 30 });
        assert_eq!(c.digits.r800.file, 1);
        assert_eq!(c.digits.r800.sprite, 43);
        assert_eq!(c.digit_pos.map(|p| p.r800), [(173, 143), (223, 143), (272, 143)]);
        assert!(c.digit_size.iter().all(|p| p.r800 == (18, 13)));
        assert_eq!(c.buttons.map(|b| (b.r800.x, b.r800.y)), [(62, 165), (101, 165), (140, 165), (179, 165), (218, 165)]);
        assert_eq!(c.buttons[0].r800.sprite, [6, 7, 8]);
        assert_eq!(c.buttons[1].r800.sprite, [9, 10, 11]);
        assert_eq!(c.buttons[0].r640, BtnRec { x: 54, y: 132, b4: 0, sprite: [6, 7, 8], ..c.buttons[0].r640 });
        assert_eq!((c.skill_panel.r800.x, c.skill_panel.r800.y, c.skill_panel.r800.sprite), (44, 340, 2));
        let names: Vec<&str> = c.skill_labels.iter().map(|l| l.1.as_str()).collect();
        assert_eq!(
            names,
            [
                formats::tables::ui_text::exe(0x79BFDC),
                formats::tables::ui_text::exe(0x79BFFC),
                formats::tables::ui_text::exe(0x79C00C),
                formats::tables::ui_text::exe(0x79C018),
                formats::tables::ui_text::exe(0x79C024),
                formats::tables::ui_text::exe(0x79C02C),
                formats::tables::ui_text::exe(0x79C034),
                formats::tables::ui_text::exe(0x79C03C),
                formats::tables::ui_text::exe(0x79C048),
                formats::tables::ui_text::exe(0x79C058),
                formats::tables::ui_text::exe(0x79C060),
            ]
        );
        // Label rows 16 px apart from (88, 359); star rows 16 px apart from (202, 358), full #3, half #4.
        for (k, (l, _)) in c.skill_labels.iter().enumerate() {
            assert_eq!((l.r800.x, l.r800.y), (88, 359 + 16 * k as i32));
            assert_eq!(l.r800.ink[0], (21, 0));
            let (full, half) = &c.stars[k];
            assert_eq!((full[0].r800.x, full[0].r800.y, full[0].r800.sprite), (202, 358 + 16 * k as i32, 3));
            assert_eq!((full[1].r800.x, full[4].r800.x), (221, 278));
            assert_eq!((half[0].r800.x, half[0].r800.sprite), (202, 4));
        }
    }

    #[test]
    fn parse_group() {
        let g = GroupRec::parse(&[11, 0, 48, 0, 0, 0, 30, 63, 71, 8]).unwrap();
        assert_eq!(g, GroupRec { x: 11, y: 48, list: 0, file: 0, bg: 30, pressed: 63, disabled: 71, count: 8, ..g });
        assert_eq!((g.item_sprite(2, 0), g.item_sprite(2, 1), g.item_sprite(2, 2)), (None, Some(65), Some(73)));
        assert_eq!(GroupRec::parse(&[0; 9]), None);
    }

    /// The tab group of the Lieutenants page, its coordinate list 0, the heads and the squad rows (800 and 640).
    #[test]
    fn lt_tabs_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let t = LtTabs::load(&exe).unwrap();
        assert_eq!(t.group.rec.r800, GroupRec { x: 11, y: 48, list: 0, file: 0, bg: 30, pressed: 63, disabled: 71, count: 8, ..t.group.rec.r800 });
        assert_eq!((t.group.rec.r640.x, t.group.rec.r640.y, t.group.rec.r640.count), (11, 41, 8));
        assert_eq!(t.group.items.r800, [(2, 4), (2, 68), (2, 134), (2, 199), (2, 264), (2, 329), (2, 394), (2, 459)]);
        assert_eq!(t.group.items.r640, [(5, 6), (5, 58), (5, 110), (5, 162), (5, 214), (5, 266), (5, 318), (5, 370)]);
        assert_eq!(coord_list(&exe, 4, 8, false).unwrap(), [(0, 0), (86, 0), (171, 0), (255, 0), (357, 0), (442, 0), (526, 0), (611, 0)]);
        assert_eq!(t.heads.len(), 8);
        assert_eq!(t.heads[0].r800, SprRec { x: 22, y: 82, file: 1, sprite: 67 });
        assert_eq!(t.heads[7].r800, SprRec { x: 22, y: 536, file: 1, sprite: 67 });
        assert_eq!(t.heads[0].r640, SprRec { x: 17, y: 64, file: 1, sprite: 66 });
        assert_eq!(t.panel_btn.r800, BtnRec { x: 58, y: 525, b4: 0, sprite: [21, 21, 21], ..t.panel_btn.r800 });
        assert_eq!(t.rows.len(), 9);
        for (i, r) in t.rows.iter().enumerate() {
            assert_eq!((r.r800.x, r.r800.y, r.r800.w), (88, 359 + 16 * i as i32, 206));
            assert_eq!((r.r640.x, r.r640.y, r.r640.w), (71, 282 + 13 * i as i32, 164));
            assert_eq!(r.r800.ink, [(136, 0), (181, 0), (176, 0)]);
        }
    }

    /// The accountant and lawyer cards: same card art, names at y 78 / 96 / 114, paid y 179 below demanded y 163.
    #[test]
    fn staff_cards_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        for (o, plate, badge, nbtn) in [(&ACCOUNTANT, (43, 69), (268, 82), 4), (&LAWYER, (43, 69), (268, 82), 3)] {
            let c = StaffCard::load(&exe, o).unwrap();
            assert_eq!(c.bg[0].r800, SprRec { x: 55, y: 48, file: 1, sprite: 0 });
            assert_eq!(c.bg[1].r800, SprRec { x: 56, y: 48, file: 1, sprite: 85 });
            // The 640 twin of the card is sprite 84.
            assert_eq!((c.bg[1].r640.x, c.bg[1].r640.y, c.bg[1].r640.sprite), (45, 38, 84));
            assert_eq!((c.plate.r800.x, c.plate.r800.y, c.plate.r800.sprite), (plate.0, plate.1, 1));
            assert_eq!((c.badge.r800.x, c.badge.r800.y, c.badge.r800.sprite), (badge.0, badge.1, 30));
            assert_eq!((c.portrait.r800.x, c.portrait.r800.y), (59, 73));
            assert_eq!(c.names.map(|n| (n.r800.x, n.r800.y)), [(146, 78), (146, 96), (146, 114)]);
            assert_eq!((c.demanded.r800.x, c.demanded.r800.y), (258, 163));
            assert_eq!((c.paid.r800.x, c.paid.r800.y), (258, 179));
            assert_eq!(c.paid.r800.ink, [(101, 0), (177, 0), (3, 0)]);
            assert_eq!((c.paybox.r800.x, c.paybox.r800.y, c.paybox.r800.sprite), (252, 163, 65));
            assert_eq!(c.buttons.len(), nbtn);
            assert_eq!(c.buttons.iter().take(3).map(|b| b.r800.x).collect::<Vec<_>>(), [62, 101, 140]);
            assert_eq!(c.buttons[0].r800.sprite, [6, 7, 8]);
            assert_eq!((c.digit_pos.r800, c.digit_size.r800), ((272, 143), (18, 13)));
            assert_eq!((c.digits.r800.file, c.digits.r800.sprite), (1, 43));
            // run 49 f3: prison bars / tied to a chair over the portrait, five full / half stars from (147, 139)
            assert_eq!(c.arrested.r800, SprRec { x: 59, y: 73, file: 0, sprite: 28 });
            assert_eq!(c.captive.r800, SprRec { x: 59, y: 73, file: 0, sprite: 29 });
            assert_eq!(c.stars.len(), 5);
            assert_eq!(c.stars[0].0.r800, SprRec { x: 147, y: 139, file: 1, sprite: 3 });
            assert_eq!(c.stars[0].1.r800, SprRec { x: 147, y: 139, file: 1, sprite: 4 });
        }
        // The accountant's Evade Tax switch: (179, 165), sprites 14 / 15 / 16.
        let a = StaffCard::load(&exe, &ACCOUNTANT).unwrap();
        assert_eq!((a.buttons[3].r800.x, a.buttons[3].r800.y, a.buttons[3].r800.sprite), (179, 165, [14, 15, 16]));
    }
}

/// The records of the Resources left page (`Org_draw_resources_left` 0x4766B0) that live in the lieutenant member
/// `+0x13C4` besides the card: the top nav group `+0` (list 4, tabs 0 / 1 / 2 pressed for holder kind lieutenant /
/// accountant / lawyer, `+0x3B50`), the action column `+0x7EA` (all six items disabled), button `+0x81A` (state 2)
/// and the mode group `+0x828` (file 16, Pool / Vehicles / Weapons, states `+0x3ADC..+0x3ADE`, zones 0x2E3..0x2E5;
/// `Organiser::mode_click`).
pub struct ResTop {
    pub nav: Group,
    pub actions: Group,
    pub btn: Pair<BtnRec>,
    pub mode: Group,
}

impl ResTop {
    pub fn load(exe: &[u8]) -> Option<ResTop> {
        let m = lt::MEMBER800;
        Some(ResTop {
            nav: Group::load(exe, m, 0)?,
            actions: Group::load(exe, m, 0x7EA)?,
            btn: read(exe, m, 0x81A, BtnRec::parse)?,
            mode: Group::load(exe, m, 0x828)?,
        })
    }
}

static RESTOP: OnceLock<Option<ResTop>> = OnceLock::new();

/// The organiser's common records (the lieutenant members `+0x13C4` / `+0x13C8`, 800 set 0x7AA7B0 / 0x7AB000): the
/// nav groups (left `+0x13C4 + 0` (51, 0) and right `+0x13C8 + 0` (408, 0), list 4, zones 700.. / 704.., tooltips
/// 100.. / 104.., states `+0x38E8..`), the streets button's record `+0x13C8 + 0x15E` (747, 555; file 2 #123, tooltip 109;
/// 0x58F100 returns zone 400 for it) and Help `+0x13C8 + 0x16C` (748, 0; file 2 #121, tooltip 108, zone 0x1B6).
pub struct Common {
    pub nav_left: Group,
    pub nav_right: Group,
    pub streets: Pair<BtnRec>,
    pub help: Pair<BtnRec>,
    /// The Recruit card's person type `+0x13C8 + 0x2BA` (0x471280 while the card is placing a Recruit order,
    /// `+0x316A`): accountant / lawyer / hood (zones 0x2F2..0x2F4, the current type pressed).
    pub recruit_type: Option<Group>,
}

/// Member `+0x13C8` of the 800 set.
pub const COMMON800: u32 = 0x7AB000;

impl Common {
    pub fn load(exe: &[u8]) -> Option<Common> {
        Some(Common {
            nav_left: Group::load(exe, lt::MEMBER800, 0)?,
            nav_right: Group::load(exe, COMMON800, 0)?,
            streets: read(exe, COMMON800, 0x15E, BtnRec::parse)?,
            help: read(exe, COMMON800, 0x16C, BtnRec::parse)?,
            recruit_type: Group::load(exe, COMMON800, 0x2BA),
        })
    }
}

static COMMON: OnceLock<Option<Common>> = OnceLock::new();

pub fn common() -> Option<&'static Common> {
    COMMON.get_or_init(|| org_art::exe().and_then(|e| Common::load(&e))).as_ref()
}

pub fn res_top() -> Option<&'static ResTop> {
    RESTOP
        .get_or_init(|| org_art::exe().and_then(|e| ResTop::load(&e)))
        .as_ref()
}

/// The records of the Resources right page (right page 10, `Org_draw_resources_right` 0x4772B0, member `+0x1404` =
/// 0x7AE410 / 0x7A9720; hit test 0x591B10, update `Org_resources_right_update` 0x5EAB70; run 33 G, Ghidra copy 17).
/// Four modes, one at a time:
///
/// - **weapon pool** (`+0x3ADF`): background `+0`, panel `+6` (503, 64) file 17 #12, per weapon k a picture
///   `+0xC + 0x1C k` (file 16 #37 + 2k), Give `+0x1A + 0x1C k` (zones 0xF6 + 2k, tooltip 424) and the stock count
///   (0x62B810 at `+0xB4` / `+0xCA + 8 (k − 1)`, size 26 × 26, digits `+0xBC` file 17 #1); then "Go to 'Black
///   Market'" `+0xF2` (684, 492; zone 0x10B, tooltip 425 -> 0x531170);
/// - **black market** (`+0x3AE0`): `+0x100` (430, 59) file 17 #0, the six weapon buttons (zones 0x101..0x106 =
///   weapons 1, 3, 2, 0, 5, 4; state `+0x3AF9 + k`), the weapon-pool jump `+0x1D0` (zone 0x10C -> 0x531030);
/// - **vehicle pool** (`+0x3B11`): panel `+0x1EC` (468, 68) file 17 #15, per model m a picture `+0x1F2 + 0xE m`,
///   Give `+0x242 + 0xE m` (zones 0xF6 + 2m, tooltip 428), the count at `+0x22A + 8 m` (digits `+0xBC`); "Go to
///   'Vehicle Purchase Screen'" `+0x26C` (zone 0x10B -> 0x5315B0);
/// - **vehicle purchase** (`+0x3B12`): `+0x27A` (445, 74) file 17 #13, the three model buttons `+0x280 + 0xE m`
///   (zones 0x101..0x103, state `+0x3B1F + m`), the vehicle-pool jump `+0x2AA` (zone 0x10C -> 0x5312D0).
///
/// In the two market modes a click on an item (`OrgRes_price_buy` 0x530E00) presses it, sets the price `+0x3B28` =
/// game `+0x2542` / `+0x254E` and opens the price panel: `+0x15A` (428, 430) file 0 #97, Increase / Decrease Pay
/// `+0x160` / `+0x16E` (drawn, not in the hit test 0x591B10), the price (0x62B3B0 at `+0x17C`, size `+0x180`,
/// digits member `+0x13F8` (0x7A5A68, both sets) `+0x2A` file 27 #5), `+0x184`, the gang's cash `+0x514` (at
/// `+0x18A`, size `+0x18E`, digits `+0x192`), `+0x1A0`, Accept Price `+0x1A6` (zone 0x109, state 2 when the cash is
/// short: buys one for the holder, 0x683760 / 0x684560) and Reject Price `+0x1B4` (zone 0x10A: the panel closes).
/// The panel takes the clicks it covers.
pub struct ResRight {
    pub weapon_panel: Pair<SprRec>,
    pub weapon_pic: [Pair<SprRec>; 6],
    pub weapon_give: [Pair<BtnRec>; 6],
    pub weapon_num: [Pair<Xy>; 6],
    pub num_size: Pair<Xy>,
    pub digits: Pair<SprRec>,
    pub vehicle_panel: Pair<SprRec>,
    pub vehicle_pic: [Pair<SprRec>; 3],
    pub vehicle_give: [Pair<BtnRec>; 3],
    pub vehicle_num: [Pair<Xy>; 3],
    /// Weapons, vehicles: the black-market / vehicle-purchase jump (zone 0x10B).
    pub to_market: [Pair<BtnRec>; 2],
    /// Weapons, vehicles: the weapon-pool / vehicle-pool jump (zone 0x10C).
    pub to_pool: [Pair<BtnRec>; 2],
    /// Weapons, vehicles: the market backgrounds `+0x100` / `+0x27A`.
    pub market_bg: [Pair<SprRec>; 2],
    /// The market buttons by weapon k / vehicle model m.
    pub weapon_buy: [Pair<BtnRec>; 6],
    pub vehicle_buy: [Pair<BtnRec>; 3],
    pub panel: Pair<SprRec>,
    pub steps: [Pair<BtnRec>; 2],
    pub price_pos: Pair<Xy>,
    pub price_size: Pair<Xy>,
    pub price_digits: Pair<SprRec>,
    pub cash_bg: Pair<SprRec>,
    pub cash_pos: Pair<Xy>,
    pub cash_size: Pair<Xy>,
    pub cash_digits: Pair<SprRec>,
    pub title: Pair<SprRec>,
    pub accept: Pair<BtnRec>,
    pub reject: Pair<BtnRec>,
}

/// Member `+0x1404` of the 800 set.
pub const RES_RIGHT800: u32 = 0x7AE410;
/// Member `+0x13F8` (one record set for both resolutions).
pub const MEMBER_13F8: u32 = 0x7A5A68;

impl ResRight {
    pub fn load(exe: &[u8]) -> Option<ResRight> {
        let m = RES_RIGHT800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let b = |o| read(exe, m, o, BtnRec::parse);
        let p = |o| read(exe, m, o, xy);
        let arr = |offs: &[u32], f: &dyn Fn(u32) -> Option<Pair<SprRec>>| offs.iter().map(|&o| f(o)).collect::<Option<Vec<_>>>();
        let barr = |offs: &[u32]| offs.iter().map(|&o| b(o)).collect::<Option<Vec<_>>>();
        let parr = |offs: &[u32]| offs.iter().map(|&o| p(o)).collect::<Option<Vec<_>>>();
        let d = SprRec::parse(pe_slice(exe, MEMBER_13F8 + 0x2A, 6)?)?;
        Some(ResRight {
            weapon_panel: s(6)?,
            weapon_pic: arr(&[0xC, 0x28, 0x44, 0x60, 0x7C, 0x98], &s)?.try_into().ok()?,
            weapon_give: barr(&[0x1A, 0x36, 0x52, 0x6E, 0x8A, 0xA6])?.try_into().ok()?,
            weapon_num: parr(&[0xB4, 0xCA, 0xD2, 0xDA, 0xE2, 0xEA])?.try_into().ok()?,
            num_size: p(0xB8)?,
            digits: s(0xBC)?,
            vehicle_panel: s(0x1EC)?,
            vehicle_pic: arr(&[0x1F2, 0x200, 0x20E], &s)?.try_into().ok()?,
            vehicle_give: barr(&[0x242, 0x250, 0x25E])?.try_into().ok()?,
            vehicle_num: parr(&[0x22A, 0x232, 0x23A])?.try_into().ok()?,
            to_market: barr(&[0xF2, 0x26C])?.try_into().ok()?,
            to_pool: barr(&[0x1D0, 0x2AA])?.try_into().ok()?,
            market_bg: arr(&[0x100, 0x27A], &s)?.try_into().ok()?,
            weapon_buy: barr(&[0x130, 0x106, 0x122, 0x114, 0x14C, 0x13E])?.try_into().ok()?,
            vehicle_buy: barr(&[0x280, 0x28E, 0x29C])?.try_into().ok()?,
            panel: s(0x15A)?,
            steps: barr(&[0x160, 0x16E])?.try_into().ok()?,
            price_pos: p(0x17C)?,
            price_size: p(0x180)?,
            price_digits: Pair { r800: d, r640: d },
            cash_bg: s(0x184)?,
            cash_pos: p(0x18A)?,
            cash_size: p(0x18E)?,
            cash_digits: s(0x192)?,
            title: s(0x1A0)?,
            accept: b(0x1A6)?,
            reject: b(0x1B4)?,
        })
    }
}

/// The weapon / vehicle panel of the Resources left page (`Org_draw_resources_left` 0x4766B0, member `+0x1400` =
/// 0x7AE6E0, both sets): weapons (`+0x3ADF` / `+0x3AE0`) panel `+0` (56, 212) file 17 #12, per weapon k a picture
/// `+6 + 0x1C k`, the arrow to the gang `+0x14 + 0x1C k` (zones 0xEA + 2k, tooltip 423) and the holder's count
/// (0x62B810 at `+0xAE` / `+0xC4 + 8 (k − 1)`, digits `+0xB6` file 17 #1); vehicles (`+0x3B11` / `+0x3B12`) panel
/// `+0xEC` (57, 211) file 17 #14, pictures `+0xF2 + 0xE m`, arrows `+0x11C + 0xE m` (tooltip 427), counts at
/// `+0x146 + 8 m` (run 33 G: the counts were front-end text, the vehicle count half under the picture).
pub struct ResLeft {
    pub weapon_panel: Pair<SprRec>,
    pub weapon_pic: [Pair<SprRec>; 6],
    pub weapon_out: [Pair<BtnRec>; 6],
    pub weapon_num: [(Pair<Xy>, Pair<Xy>); 6],
    pub digits: Pair<SprRec>,
    pub vehicle_panel: Pair<SprRec>,
    pub vehicle_pic: [Pair<SprRec>; 3],
    pub vehicle_out: [Pair<BtnRec>; 3],
    pub vehicle_num: [(Pair<Xy>, Pair<Xy>); 3],
}

/// Member `+0x1400` of the 800 set.
pub const RES_LEFT800: u32 = 0x7AE6E0;

impl ResLeft {
    pub fn load(exe: &[u8]) -> Option<ResLeft> {
        let m = RES_LEFT800;
        let s = |o: &u32| read(exe, m, *o, SprRec::parse);
        let b = |o: &u32| read(exe, m, *o, BtnRec::parse);
        let n = |o: &(u32, u32)| Some((read(exe, m, o.0, xy)?, read(exe, m, o.1, xy)?));
        Some(ResLeft {
            weapon_panel: read(exe, m, 0, SprRec::parse)?,
            weapon_pic: [6, 0x22, 0x3E, 0x5A, 0x76, 0x92].iter().map(s).collect::<Option<Vec<_>>>()?.try_into().ok()?,
            weapon_out: [0x14, 0x30, 0x4C, 0x68, 0x84, 0xA0].iter().map(b).collect::<Option<Vec<_>>>()?.try_into().ok()?,
            weapon_num: [(0xAE, 0xB2), (0xC4, 0xC8), (0xCC, 0xD0), (0xD4, 0xD8), (0xDC, 0xE0), (0xE4, 0xE8)]
                .iter()
                .map(n)
                .collect::<Option<Vec<_>>>()?
                .try_into()
                .ok()?,
            digits: read(exe, m, 0xB6, SprRec::parse)?,
            vehicle_panel: read(exe, m, 0xEC, SprRec::parse)?,
            vehicle_pic: [0xF2, 0x100, 0x10E].iter().map(s).collect::<Option<Vec<_>>>()?.try_into().ok()?,
            vehicle_out: [0x11C, 0x12A, 0x138].iter().map(b).collect::<Option<Vec<_>>>()?.try_into().ok()?,
            vehicle_num: [(0x146, 0x14A), (0x14E, 0x152), (0x156, 0x15A)].iter().map(n).collect::<Option<Vec<_>>>()?.try_into().ok()?,
        })
    }
}

static RESLEFT: OnceLock<Option<ResLeft>> = OnceLock::new();

pub fn res_left() -> Option<&'static ResLeft> {
    RESLEFT
        .get_or_init(|| org_art::exe().and_then(|e| ResLeft::load(&e)))
        .as_ref()
}

static RESRIGHT: OnceLock<Option<ResRight>> = OnceLock::new();

pub fn res_right() -> Option<&'static ResRight> {
    RESRIGHT
        .get_or_init(|| org_art::exe().and_then(|e| ResRight::load(&e)))
        .as_ref()
}

#[cfg(test)]
mod res_tests {
    use super::*;

    /// Resources left page records: nav group (list 4), disabled action column, button, mode group.
    #[test]
    fn res_top_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let r = ResTop::load(&exe).unwrap();
        assert_eq!(r.nav.rec.r800, GroupRec { x: 51, y: 0, list: 4, file: 0, bg: 0, pressed: 1, disabled: 92, count: 4, ..r.nav.rec.r800 });
        assert_eq!(r.nav.items.r640, [(0, 2), (68, 2), (136, 2), (204, 2)]);
        assert_eq!(r.actions.rec.r800, GroupRec { x: 307, y: 51, list: 2, file: 0, bg: 82, pressed: 41, disabled: 47, count: 6, ..r.actions.rec.r800 });
        assert_eq!(r.btn.r800, BtnRec { x: 323, y: 355, b4: 0, sprite: [99, 100, 99], ..r.btn.r800 });
        assert_eq!(r.mode.rec.r800, GroupRec { x: 326, y: 409, list: 7, file: 16, bg: 0, pressed: 1, disabled: 4, count: 3, ..r.mode.rec.r800 });
        // Lawyer: the two extra buttons only this page draws.
        let l = StaffCard::load(&exe, &LAWYER).unwrap();
        assert_eq!(l.res_extra.len(), 2);
        assert_eq!((l.res_extra[0].r800.x, l.res_extra[0].r800.y), (337, 50));
        assert_eq!((l.res_extra[1].r800.x, l.res_extra[1].r800.y), (306, 49));
    }

    /// Resources right page records (run 33 G): the pool / market switches, the market buttons by item, the price
    /// panel (values read from the exe, 800 and 640 sets).
    #[test]
    fn res_right_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let r = ResRight::load(&exe).unwrap();
        let z = |b: Pair<BtnRec>| (b.r800.x, b.r800.y, b.r800.zone, b.r800.tip);
        assert_eq!(z(r.to_market[0]), (684, 492, 0x10B, 425));
        assert_eq!(z(r.to_market[1]), (684, 492, 0x10B, 429));
        assert_eq!(z(r.to_pool[0]), (684, 492, 0x10C, 426));
        assert_eq!(z(r.to_pool[1]), (684, 492, 0x10C, 430));
        assert_eq!((r.to_market[0].r640.x, r.to_market[0].r640.y), (550, 394));
        // the market buttons by weapon k: zones 0x104, 0x101, 0x103, 0x102, 0x106, 0x105 (0x5EAB70)
        assert_eq!(r.weapon_buy.map(|b| b.r800.zone), [0x104, 0x101, 0x103, 0x102, 0x106, 0x105]);
        assert_eq!(r.vehicle_buy.map(|b| b.r800.zone), [0x101, 0x102, 0x103]);
        assert_eq!(r.weapon_give.map(|b| b.r800.zone), [0xF6, 0xF8, 0xFA, 0xFC, 0xFE, 0x100]);
        assert_eq!(r.vehicle_give.map(|b| (b.r800.zone, b.r800.tip)), [(0xF6, 428), (0xF8, 428), (0xFA, 428)]);
        assert_eq!(r.weapon_num.map(|p| p.r800), [(612, 82), (612, 142), (612, 202), (612, 260), (612, 321), (612, 381)]);
        assert_eq!((r.digits.r800.file, r.digits.r800.sprite), (17, 1));
        assert_eq!((r.panel.r800.x, r.panel.r800.y, r.panel.r800.file, r.panel.r800.sprite), (428, 430, 0, 97));
        assert_eq!((r.price_digits.r800.file, r.price_digits.r800.sprite), (27, 5));
        assert_eq!((z(r.accept), z(r.reject)), ((450, 415, 0x109, 431), (537, 415, 0x10A, 432)));
        assert_eq!(r.steps.map(|b| b.r800.tip), [143, 144]);
        let l = ResLeft::load(&exe).unwrap();
        assert_eq!(l.weapon_out.map(|b| (b.r800.x, b.r800.y, b.r800.zone, b.r800.tip))[1], (197, 283, 0xEC, 423));
        assert_eq!(l.weapon_num.map(|n| n.0.r800), [(165, 230), (165, 290), (165, 350), (165, 408), (165, 469), (165, 529)]);
        assert_eq!(l.vehicle_num.map(|n| n.0.r800), [(186, 241), (186, 322), (186, 406)]);
        assert_eq!(l.vehicle_out.map(|b| b.r800.tip), [427; 3]);
    }
}

/// Records of the Recruit right page (right page 6, `Org_draw_recruit_right` 0x473B40, member `+0x13FC` =
/// 0x7ABDE8 / 0x7A70F8; texts built by `Org_recruit_build` 0x601760). The rolodex shows four candidate cards of
/// the chosen category (tab group `+0x940`: accountants / lawyers / hoods, organiser `+0x36F8`, tab states
/// `+0x3B54..+0x3B56`, 2 = no candidates, `Org_recruit_first_cat` 0x418230), scrolled in steps of 4 (`+0x3B58`,
/// buttons `+0x950` / `+0x95E`, zones 231 / 232). Card k (records `+0xD6·k`, state block `+0x3628 + 0x34·k`):
/// background `+6` (480, 59 + 86 k) file 3 #4, portrait at `+0x12`, selection frame `+0xC` file 1 #55 (block
/// `+0x20`), plate `+0xA8` file 1 #23, first name / nickname / surname `+0x16/+0x2A/+0x3E`, pay box `+0xAE`
/// file 1 #63 and `$%i` of `Hood_wage_demand` 0x4607B0 towards the player's gang at `+0xC8` (ink mode 2 when block
/// `+0x22`, always 0 here). The selected card opens the panel `+0x4AE` (481, 386) file 1 #53 with skill labels
/// `+0x4B4 + 0x18 i` and star rows `+0x5BC + 0x3C i` (half stars `+0x1E`): a hood (type 0x1D) shows the 11 bars of
/// 0x601E80, the others only Intelligence (`>> 4` table) in the last row (`+0x5A4` / `+0x814`).
pub mod recruit {
    pub const MEMBER800: u32 = 0x7ABDE8;
    pub const BG: u32 = 0;
    pub const CARD_STRIDE: u32 = 0xD6;
    pub const CARD: u32 = 6;
    pub const SEL: u32 = 0xC;
    pub const PORTRAIT: u32 = 0x12;
    pub const NAMES: [u32; 3] = [0x16, 0x2A, 0x3E];
    pub const PLATE: u32 = 0xA8;
    pub const PAYBOX: u32 = 0xAE;
    pub const WAGE: u32 = 0xC8;
    pub const PANEL: u32 = 0x4AE;
    pub const LABEL: u32 = 0x4B4;
    pub const LABEL_STRIDE: u32 = 0x18;
    pub const STARS: u32 = 0x5BC;
    /// Hood buttons (zone, tooltip): Recruit as New Lieutenant `+0x87A` (157, 416), Pay Demand `+0x888` (158, 418),
    /// Recruit to Team `+0x896` (159, 417), Recruit to Pool `+0x8A4` (155, 415); accountant / lawyer: Pay Demand
    /// and Recruit `+0x8B2` (155, 419). States `+0x1484`, `+0x1485`, `+0x1486`, `+0x1482`.
    pub const NEW_LT: u32 = 0x87A;
    pub const PAY: u32 = 0x888;
    pub const TEAM: u32 = 0x896;
    pub const POOL: u32 = 0x8A4;
    pub const HIRE: u32 = 0x8B2;
    /// Close (718, 48) file 0 #62, zone 165 (`Organiser_set_pages(0, 1)`).
    pub const CLOSE: u32 = 0x92C;
    /// Category tabs (410, 51): list 3, file 2, background #107, pressed #108 + i, disabled #111 + i, 3 tabs.
    pub const TABS: u32 = 0x940;
    pub const UP: u32 = 0x950;
    pub const DOWN: u32 = 0x95E;
    /// Hoods tab only: button (435, 489) file 0 #125 / #126, zone 233, tooltip 70, state `+0x1487` = the button's
    /// own state byte: 0 from the page setters (Organiser_set_pages, 0x416A70..0x417AF0), 1 when pressed (zone 0xE9
    /// in 0x5E7E50, with the release pointer `+0x3B70`) and from 0x417E40(0) (with the hood's `+0x175` flag).
    pub const EXTRA: u32 = 0x9A4;
}

/// Records of the Gangs (Diplomacy) left page (page 0xE, `Org_draw_diplomacy_left` 0x4785D0, member `+0x1414` =
/// 0x7AEBC8). Drawn in this order: nav group `+0`, background `+0x10`, gang tab group `+0x16` (list 0, file 24,
/// 5 items: the four gangs and the unattached hoods; the selected tab is pressed), group `+0x360` (Map /
/// Gangsters switch of the right page), boss card `+0x26`; with the unattached view (`+0x4503`) the group
/// `+0x370`; with the info panel (`+0x42B8`, a gang tab): panel `+0xCC` and `+0xC6`, five stance buttons
/// `+0xD2 + 0xE k` (zones 100..104), and for a gang other than the player's (`+0x42CC[g] != -1`): portrait `+0x2C`,
/// first name / nickname / surname `+0x3C / +0x50 / +0x64`, header `+0x78`, the boss-arrested overlay `+0x30`
/// (`flags & 0x80`), plate `+0x36`, the mark of the player's stance towards the gang (`+0x15E + 6 s`,
/// `FUN_0074ef10`: gang byte `+0x4BF + g`) and the mark of the stance the gang offers (`+0x17C + 0x1E g + 6 o`,
/// `FUN_0074ef70`: gang g's byte `+0x4BB + player`).
pub mod diplomacy {
    pub const MEMBER800: u32 = 0x7AEBC8;
    pub const BG: u32 = 0x10;
    pub const TABS: u32 = 0x16;
    pub const MAP_GROUP: u32 = 0x360;
    pub const CARD: u32 = 0x26;
    pub const PORTRAIT: u32 = 0x2C;
    pub const ARRESTED: u32 = 0x30;
    pub const PLATE: u32 = 0x36;
    pub const NAMES: [u32; 3] = [0x3C, 0x50, 0x64];
    pub const HEADER: u32 = 0x78;
    pub const PANEL_INNER: u32 = 0xC6;
    pub const PANEL: u32 = 0xCC;
    pub const STANCE: u32 = 0xD2;
    pub const STANCE_STRIDE: u32 = 0xE;
    pub const MARK_OURS: u32 = 0x15E;
    pub const MARK_THEIRS: u32 = 0x17C;
    pub const MARK_THEIRS_STRIDE: u32 = 0x1E;
    pub const UNATT_GROUP: u32 = 0x370;
    /// Informer view (`+0x455C` = informer tab 0..2, run 12): panel file 25 #0 and inner #2.
    pub const INF_PANEL: u32 = 0x230;
    pub const INF_INNER: u32 = 0x22A;
    /// The five gang tick buttons (`Org_draw_rec_sprite_idx`, sprite 22 + 2k + `+0x4569 + k`; the 5th, the
    /// unattached hoods, always index 0), 0xE apart, at the stance buttons' places (zones 100..104).
    pub const INF_TICK: u32 = 0x236;
    pub const INF_TICK_STRIDE: u32 = 0xE;
    /// The buttons that the informer view's hit test (0x592C60 while `+0x455C` != -1) finds at the same places:
    /// `+0x118 + 0xE k`, zones 100..104, tooltips 473..477, the gangs' information lines, the last on the unattached hoods
    /// (also the disabled one of the player's gang).
    pub const INF_INFO: u32 = 0x118;
    /// Tick marks drawn when `+0x4548 + k` is set: file 24 #11 + k, 0x24 apart.
    pub const INF_MARK: u32 = 0x29A;
    pub const INF_MARK_STRIDE: u32 = 0x24;
    /// Text panel file 25 #3 and its 7 text lines (0x14 apart, width 237 = the wrap width of 0x6A3910).
    pub const INF_TEXT_PANEL: u32 = 0x3B0;
    pub const INF_TEXT: u32 = 0x3B6;
    /// Price panel on the right page (file 0 #97), price `$` counter (pos / size, digits = lieutenant member
    /// `+0x71A`), cash label (file 12 #0), cash counter (pos / size, digits lt `+0x736`), title (file 1 #27),
    /// Accept (zone 0x74, state `+0x4560`) / Reject (zone 0x75, state `+0x4561`).
    pub const PRICE_PANEL: u32 = 0x442;
    pub const PRICE_POS: u32 = 0x464;
    pub const PRICE_SIZE: u32 = 0x468;
    pub const CASH_LABEL: u32 = 0x46C;
    pub const CASH_POS: u32 = 0x472;
    pub const CASH_SIZE: u32 = 0x476;
    pub const PRICE_TITLE: u32 = 0x488;
    pub const ACCEPT: u32 = 0x48E;
    pub const REJECT: u32 = 0x49C;
    /// Digit records in the lieutenant member (`+0x13C4`) used by `Org_draw_money` here.
    pub const PRICE_DIGITS_LT: u32 = 0x71A;
    pub const CASH_DIGITS_LT: u32 = 0x736;
}

/// The informer ("snitch") view records of the Gangs left page and its price panel (run 12).
pub struct SnitchRecs {
    pub panel: Pair<SprRec>,
    pub inner: Pair<SprRec>,
    pub ticks: Vec<Pair<SprRec>>,
    pub infos: Vec<Pair<BtnRec>>,
    pub marks: Vec<Pair<SprRec>>,
    pub text_panel: Pair<SprRec>,
    pub texts: Vec<Pair<TextRec>>,
    pub price_panel: Pair<SprRec>,
    pub price_pos: Pair<Xy>,
    pub price_size: Pair<Xy>,
    pub price_digits: Pair<SprRec>,
    pub cash_label: Pair<SprRec>,
    pub cash_pos: Pair<Xy>,
    pub cash_size: Pair<Xy>,
    pub cash_digits: Pair<SprRec>,
    pub title: Pair<SprRec>,
    pub accept: Pair<BtnRec>,
    pub reject: Pair<BtnRec>,
}

impl SnitchRecs {
    pub fn load(exe: &[u8]) -> Option<SnitchRecs> {
        use diplomacy as d;
        let m = d::MEMBER800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let p = |o| read(exe, m, o, xy);
        Some(SnitchRecs {
            panel: s(d::INF_PANEL)?,
            inner: s(d::INF_INNER)?,
            ticks: (0..5u32).map(|k| s(d::INF_TICK + d::INF_TICK_STRIDE * k)).collect::<Option<_>>()?,
            infos: (0..5u32).map(|k| read(exe, m, d::INF_INFO + d::INF_TICK_STRIDE * k, BtnRec::parse)).collect::<Option<_>>()?,
            marks: (0..5u32).map(|k| s(d::INF_MARK + d::INF_MARK_STRIDE * k)).collect::<Option<_>>()?,
            text_panel: s(d::INF_TEXT_PANEL)?,
            texts: (0..7u32).map(|i| read(exe, m, d::INF_TEXT + 0x14 * i, TextRec::parse)).collect::<Option<_>>()?,
            price_panel: s(d::PRICE_PANEL)?,
            price_pos: p(d::PRICE_POS)?,
            price_size: p(d::PRICE_SIZE)?,
            price_digits: read(exe, lt::MEMBER800, d::PRICE_DIGITS_LT, SprRec::parse)?,
            cash_label: s(d::CASH_LABEL)?,
            cash_pos: p(d::CASH_POS)?,
            cash_size: p(d::CASH_SIZE)?,
            cash_digits: read(exe, lt::MEMBER800, d::CASH_DIGITS_LT, SprRec::parse)?,
            title: s(d::PRICE_TITLE)?,
            accept: read(exe, m, d::ACCEPT, BtnRec::parse)?,
            reject: read(exe, m, d::REJECT, BtnRec::parse)?,
        })
    }
}

/// `Org_draw_money` 0x62B3B0: `$` (digit sprite + 10) then the digits of `v` (0 when `v <= 0`), each advancing by
/// its width + 2, centred in the `size` box at `pos` (as [`draw_number`]).
#[allow(clippy::too_many_arguments)]
pub fn draw_money(f: &mut Frame, oa: &org_art::OrgArt, digits: Pair<SprRec>, pos: Pair<Xy>, size: Pair<Xy>, ox: i32, oy: i32, v: i32) {
    let small = f.small;
    let (d, p, sz) = if small { (digits.r640, pos.r640, size.r640) } else { (digits.r800, pos.r800, size.r800) };
    let mut ks: Vec<u8> = vec![10];
    ks.extend(v.max(0).to_string().bytes().map(|c| c - b'0'));
    let spr: Vec<Option<(i32, i32)>> =
        ks.iter().map(|&k| oa.sprite(d.file, u16::from(d.sprite + k)).map(|s| (i32::from(s.w), i32::from(s.h)))).collect();
    let total: i32 = spr.iter().map(|s| s.map_or(0, |s| s.0) + 2).sum::<i32>() - 2;
    let mut x = p.0 + (sz.0 - total) / 2;
    for (&k, s) in ks.iter().zip(&spr) {
        let Some(&(w, h)) = s.as_ref() else { continue };
        let y = p.1 + (sz.1 - h) / 2;
        let idx = u16::from(d.sprite + k);
        if small {
            oa.draw(f, d.file, idx, virt_640(x), virt_640(y));
        } else {
            oa.draw(f, d.file, idx, ox + x, oy + y);
        }
        x += w + 2;
    }
}

/// The building window's pay editor `0x4765C0` (run 71 a): the organiser's record set `+0x13F8` (0x7A5A68, one set
/// for both resolutions, 0x54 bytes copied and shifted by the window's point): the panel `+0`, Increase / Decrease
/// Pay `+6` / `+0x14` (button records drawn in the window's states `+0x127` / `+0x128`), the wage (0x62B3B0: position
/// `+0x22`, size `+0x26`, digits `+0x2A`), the cash panel `+0x38` and the gang's cash `+0x514` (position `+0x3E`,
/// size `+0x42`, digits `+0x46`).
#[derive(Clone, Copy, Debug)]
pub struct BldPayRecs {
    pub panel: SprRec,
    pub up: BtnRec,
    pub down: BtnRec,
    pub pos: Xy,
    pub size: Xy,
    pub digits: SprRec,
    pub cash_panel: SprRec,
    pub cash_pos: Xy,
    pub cash_size: Xy,
    pub cash_digits: SprRec,
}

impl BldPayRecs {
    pub fn load(exe: &[u8]) -> Option<BldPayRecs> {
        let m = MEMBER_13F8;
        let s = |o: u32| SprRec::parse(pe_slice(exe, m + o, 6)?);
        let b = |o: u32| BtnRec::parse(pe_slice(exe, m + o, 0xE)?);
        let p = |o: u32| xy(pe_slice(exe, m + o, 4)?);
        Some(BldPayRecs {
            panel: s(0)?,
            up: b(6)?,
            down: b(0x14)?,
            pos: p(0x22)?,
            size: p(0x26)?,
            digits: s(0x2A)?,
            cash_panel: s(0x38)?,
            cash_pos: p(0x3E)?,
            cash_size: p(0x42)?,
            cash_digits: s(0x46)?,
        })
    }
}

static BLD_PAY: OnceLock<Option<BldPayRecs>> = OnceLock::new();

/// The pay editor records of the game folder's exe.
pub fn bld_pay_recs() -> Option<&'static BldPayRecs> {
    BLD_PAY.get_or_init(|| org_art::exe().and_then(|e| BldPayRecs::load(&e))).as_ref()
}

/// `Org_draw_money` 0x62B3B0 at a window point (`ox`, `oy` + the record's position; no 640 twin: the building
/// window's records are one set), as [`draw_money`].
#[allow(clippy::too_many_arguments)]
pub fn draw_money_at(f: &mut Frame, oa: &org_art::OrgArt, d: SprRec, p: Xy, sz: Xy, ox: i32, oy: i32, v: i32) {
    let mut ks: Vec<u8> = vec![10];
    ks.extend(v.max(0).to_string().bytes().map(|c| c - b'0'));
    let spr: Vec<Option<(i32, i32)>> =
        ks.iter().map(|&k| oa.sprite(d.file, u16::from(d.sprite + k)).map(|s| (i32::from(s.w), i32::from(s.h)))).collect();
    let total: i32 = spr.iter().map(|s| s.map_or(0, |s| s.0) + 2).sum::<i32>() - 2;
    let mut x = p.0 + (sz.0 - total) / 2;
    for (&k, s) in ks.iter().zip(&spr) {
        let Some(&(w, h)) = s.as_ref() else { continue };
        let y = p.1 + (sz.1 - h) / 2;
        oa.draw(f, d.file, u16::from(d.sprite + k), ox + x, oy + y);
        x += w + 2;
    }
}

/// The Gangs left page records.
pub struct DiplomacyPage {
    pub bg: Pair<SprRec>,
    pub tabs: Group,
    pub map: Group,
    pub card: Pair<SprRec>,
    pub portrait: Pair<SprRec>,
    pub arrested: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    pub names: [Pair<TextRec>; 3],
    pub header: Pair<TextRec>,
    pub panel: Pair<SprRec>,
    pub panel_inner: Pair<SprRec>,
    /// Stance buttons Alliance .. War (the sprite bank is the record's `b4`: file 24).
    pub stance: Vec<Pair<BtnRec>>,
    /// Marks for the player's stance, per stance 0..4.
    pub ours: Vec<Pair<SprRec>>,
    /// Marks for the stance a gang offers: `theirs[gang][stance]`.
    pub theirs: Vec<Vec<Pair<SprRec>>>,
    pub unatt: Group,
    /// The informer view and its price panel (`None` if the records do not parse).
    pub snitch: Option<SnitchRecs>,
}

impl DiplomacyPage {
    pub fn load(exe: &[u8]) -> Option<DiplomacyPage> {
        use diplomacy as d;
        let m = d::MEMBER800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let t = |o| read(exe, m, o, TextRec::parse);
        Some(DiplomacyPage {
            bg: s(d::BG)?,
            tabs: Group::load(exe, m, d::TABS)?,
            map: Group::load(exe, m, d::MAP_GROUP)?,
            card: s(d::CARD)?,
            portrait: s(d::PORTRAIT)?,
            arrested: s(d::ARRESTED)?,
            plate: s(d::PLATE)?,
            names: [t(d::NAMES[0])?, t(d::NAMES[1])?, t(d::NAMES[2])?],
            header: t(d::HEADER)?,
            panel: s(d::PANEL)?,
            panel_inner: s(d::PANEL_INNER)?,
            stance: (0..5u32).map(|k| read(exe, m, d::STANCE + d::STANCE_STRIDE * k, BtnRec::parse)).collect::<Option<_>>()?,
            ours: (0..5u32).map(|k| s(d::MARK_OURS + 6 * k)).collect::<Option<_>>()?,
            theirs: (0..4u32)
                .map(|g| (0..5u32).map(|k| s(d::MARK_THEIRS + d::MARK_THEIRS_STRIDE * g + 6 * k)).collect::<Option<Vec<_>>>())
                .collect::<Option<_>>()?,
            unatt: Group::load(exe, m, d::UNATT_GROUP)?,
            snitch: SnitchRecs::load(exe),
        })
    }
}

static DIPLOMACY: OnceLock<Option<DiplomacyPage>> = OnceLock::new();

/// The Gangs left page records of the game folder's exe.
pub fn diplomacy_page() -> Option<&'static DiplomacyPage> {
    DIPLOMACY
        .get_or_init(|| org_art::exe().and_then(|e| DiplomacyPage::load(&e)))
        .as_ref()
}

/// Draws a button record in draw state `state` from the sprite bank in the record's `b4` (`Org_draw_button_rec`
/// 0x629870 reads file `rec + 4`; the Gangs page buttons use file 24), like [`draw_spr`].
pub fn draw_btn_b4(f: &mut Frame, oa: &org_art::OrgArt, b: Pair<BtnRec>, state: u8, ox: i32, oy: i32) -> (i32, i32, i32, i32) {
    let (r, x, y) = if f.small {
        (b.r640, virt_640(b.r640.x), virt_640(b.r640.y))
    } else {
        (b.r800, ox + b.r800.x, oy + b.r800.y)
    };
    let bx = oa.draw(f, r.b4, u16::from(r.sprite_for(state)), x, y);
    if log_draws() {
        let (left, top) = f.map(bx.0, bx.1);
        eprintln!("CONTROL b{}-{} {left} {top}", r.b4, r.sprite[0]);
    }
    tip_btn(f, b, bx, ox, oy);
    bx
}

#[cfg(test)]
mod diplomacy_tests {
    use super::*;

    /// Run 35 G: the tooltip / help ids of the text records that `Org_rec_text_hit` 0x62A800 tests (the squad rows of
    /// 0x58F810: 124, a lieutenant's hood; the Save / Load slots of 0x592450: 458, a game slot; the clipboard rows and
    /// the CD tracks: none) and of the informer view's buttons `+0x118 + 0xE k` (473..477), both sets.
    #[test]
    fn text_record_and_informer_tooltips() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let t = |m: u32, o: u32| read(&exe, m, o, TextRec::parse).unwrap();
        for k in 0..9 {
            let r = t(lt::MEMBER800, lt_tabs::ROWS + lt_tabs::ROW_STRIDE * k);
            assert_eq!((r.r800.tip, r.r800.help, r.r640.tip), (124, 124, 124), "squad row {k}");
        }
        for k in 0..12 {
            assert_eq!((t(0x7AF078, 0x1BC + 0x14 * k).r800.tip, t(0x7AF078, 0x2AC + 0x14 * k).r640.tip), (458, 458), "slot {k}");
        }
        assert_eq!(t(0x7AF078, 0x3B0).r800.tip, 0);
        // the Set up business front list rows (`Org_hit_front_panel` 0x590E10): "North" .. "Northwest"
        assert_eq!((0..8).map(|k| t(0x7AB000, 0x21A + 0x14 * k).r800.tip).collect::<Vec<_>>(), (196..204).collect::<Vec<u16>>());
        assert_eq!(t(0x7AC8E0, 0x202).r800.tip, 0);
        let s = SnitchRecs::load(&exe).unwrap();
        assert_eq!(s.infos.iter().map(|b| (b.r800.x, b.r800.zone, b.r800.tip)).collect::<Vec<_>>(),
            [(73, 100, 473), (122, 101, 474), (171, 102, 475), (220, 103, 476), (269, 104, 477)]);
        assert_eq!(s.infos[4].r640.tip, 477);
    }

    /// Gangs left page records (800 and 640): tab group, boss card, stance buttons and marks.
    #[test]
    fn diplomacy_page_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let p = DiplomacyPage::load(&exe).unwrap();
        assert_eq!(p.bg.r800, SprRec { x: 55, y: 48, file: 1, sprite: 0 });
        assert_eq!(p.tabs.rec.r800, GroupRec { x: 11, y: 50, list: 0, file: 24, bg: 0, pressed: 1, disabled: 6, count: 5, ..p.tabs.rec.r800 });
        assert_eq!(p.tabs.items.r800.len(), 5);
        assert_eq!(p.map.rec.r800, GroupRec { x: 307, y: 51, list: 2, file: 24, bg: 32, pressed: 33, disabled: 34, count: 1, ..p.map.rec.r800 });
        assert_eq!(p.unatt.rec.r800, GroupRec { x: 11, y: 379, list: 10, file: 24, bg: 35, pressed: 39, disabled: 42, count: 3, ..p.unatt.rec.r800 });
        assert_eq!(p.card.r800, SprRec { x: 56, y: 48, file: 1, sprite: 29 });
        assert_eq!((p.portrait.r800.x, p.portrait.r800.y), (59, 73));
        assert_eq!(p.arrested.r800, SprRec { x: 59, y: 73, file: 0, sprite: 28 });
        assert_eq!(p.plate.r800, SprRec { x: 56, y: 77, file: 1, sprite: 23 });
        assert_eq!(p.names.map(|n| (n.r800.x, n.r800.y)), [(146, 78), (146, 96), (146, 114)]);
        assert_eq!((p.header.r800.x, p.header.r800.y, p.header.r800.w), (95, 50, 195));
        assert_eq!(p.panel.r800, SprRec { x: 56, y: 176, file: 25, sprite: 0 });
        assert_eq!(p.panel_inner.r800, SprRec { x: 70, y: 183, file: 25, sprite: 1 });
        assert_eq!(p.stance.iter().map(|b| (b.r800.x, b.r800.y, b.r800.b4, b.r800.sprite[0])).collect::<Vec<_>>(),
            [(73, 250, 24, 17), (122, 250, 24, 18), (171, 250, 24, 19), (220, 250, 24, 20), (269, 250, 24, 21)]);
        assert_eq!((p.ours[0].r800, p.ours[4].r800.x), (SprRec { x: 66, y: 237, file: 24, sprite: 16 }, 262));
        assert_eq!(p.theirs[0][0].r800, SprRec { x: 66, y: 269, file: 24, sprite: 11 });
        assert_eq!((p.theirs[3][4].r800.x, p.theirs[3][4].r800.sprite), (262, 14));
        // 640 twins exist and differ.
        assert_ne!(p.stance[0].r640.x, p.stance[0].r800.x);
    }

    /// Informer view records (0x4785D0 / 0x478C90, run 12).
    #[test]
    fn snitch_recs_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let s = SnitchRecs::load(&exe).unwrap();
        assert_eq!(s.panel.r800, SprRec { x: 56, y: 176, file: 25, sprite: 0 });
        assert_eq!(s.inner.r800, SprRec { x: 70, y: 183, file: 25, sprite: 2 });
        assert_eq!(s.ticks.iter().map(|t| (t.r800.x, t.r800.sprite)).collect::<Vec<_>>(), [(73, 22), (122, 24), (171, 26), (220, 28), (269, 30)]);
        assert_eq!(s.marks[4].r800, SprRec { x: 262, y: 269, file: 24, sprite: 15 });
        assert_eq!(s.text_panel.r800, SprRec { x: 55, y: 348, file: 25, sprite: 3 });
        assert_eq!((s.texts[0].r800.x, s.texts[0].r800.y, s.texts[0].r800.w), (74, 351, 237));
        assert_eq!(s.texts[6].r800.y, 447);
        assert_eq!(s.price_panel.r800, SprRec { x: 535, y: 430, file: 0, sprite: 97 });
        assert_eq!((s.price_pos.r800, s.price_size.r800), ((563, 506), (105, 23)));
        assert_eq!((s.cash_pos.r800, s.cash_size.r800), ((564, 540), (105, 28)));
        assert_eq!((s.price_digits.r800.file, s.price_digits.r800.sprite), (1, 5));
        assert_eq!((s.cash_digits.r800.file, s.cash_digits.r800.sprite), (12, 1));
        assert_eq!(s.cash_label.r800, SprRec { x: 552, y: 473, file: 12, sprite: 0 });
        assert_eq!(s.title.r800, SprRec { x: 543, y: 407, file: 1, sprite: 27 });
        assert_eq!((s.accept.r800.x, s.accept.r800.y, s.accept.r800.sprite), (557, 415, [0x65, 0x66, 0x67]));
        assert_eq!((s.reject.r800.x, s.reject.r800.sprite), (644, [0x68, 0x69, 0x6A]));
    }
}

/// One candidate card of the Recruit page.
#[derive(Clone, Debug)]
pub struct RecruitCard {
    pub card: Pair<SprRec>,
    pub sel: Pair<SprRec>,
    pub portrait: Pair<SprRec>,
    pub names: [Pair<TextRec>; 3],
    pub plate: Pair<SprRec>,
    pub paybox: Pair<SprRec>,
    pub wage: Pair<TextRec>,
}

/// The Recruit right page records.
pub struct RecruitPage {
    pub bg: Pair<SprRec>,
    pub cards: Vec<RecruitCard>,
    pub panel: Pair<SprRec>,
    /// The 11 skill labels (record, string): Intelligence, Organization, … Stealth.
    pub labels: Vec<(Pair<TextRec>, String)>,
    /// Per row: 5 full-star and 5 half-star records.
    pub stars: Vec<(Vec<Pair<SprRec>>, Vec<Pair<SprRec>>)>,
    pub new_lt: Pair<BtnRec>,
    pub pay: Pair<BtnRec>,
    pub team: Pair<BtnRec>,
    pub pool: Pair<BtnRec>,
    pub hire: Pair<BtnRec>,
    pub close: Pair<BtnRec>,
    pub tabs: Group,
    pub up: Pair<BtnRec>,
    pub down: Pair<BtnRec>,
    pub extra: Pair<BtnRec>,
}

impl RecruitPage {
    pub fn load(exe: &[u8]) -> Option<RecruitPage> {
        use recruit as r;
        let m = r::MEMBER800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let t = |o| read(exe, m, o, TextRec::parse);
        let b = |o| read(exe, m, o, BtnRec::parse);
        let cards = (0..4u32)
            .map(|k| {
                let o = r::CARD_STRIDE * k;
                Some(RecruitCard {
                    card: s(o + r::CARD)?,
                    sel: s(o + r::SEL)?,
                    portrait: s(o + r::PORTRAIT)?,
                    names: [t(o + r::NAMES[0])?, t(o + r::NAMES[1])?, t(o + r::NAMES[2])?],
                    plate: s(o + r::PLATE)?,
                    paybox: s(o + r::PAYBOX)?,
                    wage: t(o + r::WAGE)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let labels = (0..11u32)
            .map(|i| {
                let o = r::LABEL + r::LABEL_STRIDE * i;
                Some((t(o)?, rec_string(exe, m + o)?))
            })
            .collect::<Option<Vec<_>>>()?;
        let stars = (0..11u32)
            .map(|i| {
                let o = r::STARS + lt::STAR_ROW * i;
                let full = (0..5u32).map(|j| s(o + 6 * j)).collect::<Option<Vec<_>>>()?;
                let half = (0..5u32).map(|j| s(o + lt::STAR_HALF + 6 * j)).collect::<Option<Vec<_>>>()?;
                Some((full, half))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(RecruitPage {
            bg: s(r::BG)?,
            cards,
            panel: s(r::PANEL)?,
            labels,
            stars,
            new_lt: b(r::NEW_LT)?,
            pay: b(r::PAY)?,
            team: b(r::TEAM)?,
            pool: b(r::POOL)?,
            hire: b(r::HIRE)?,
            close: b(r::CLOSE)?,
            tabs: Group::load(exe, m, r::TABS)?,
            up: b(r::UP)?,
            down: b(r::DOWN)?,
            extra: b(r::EXTRA)?,
        })
    }
}

static RECRUIT: OnceLock<Option<RecruitPage>> = OnceLock::new();

/// The Recruit right page records of the game folder's exe.
pub fn recruit_page() -> Option<&'static RecruitPage> {
    RECRUIT
        .get_or_init(|| org_art::exe().and_then(|e| RecruitPage::load(&e)))
        .as_ref()
}

#[cfg(test)]
mod recruit_tests {
    use super::*;

    /// Recruit right page records (800 and 640): four cards 86 px apart, tabs, panel, labels, stars, buttons.
    #[test]
    fn recruit_page_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let p = RecruitPage::load(&exe).unwrap();
        assert_eq!(p.bg.r800, SprRec { x: 409, y: 48, file: 3, sprite: 0 });
        assert_eq!(p.bg.r640, SprRec { x: 323, y: 40, file: 3, sprite: 0 });
        assert_eq!(p.cards.iter().map(|c| (c.card.r800.x, c.card.r800.y)).collect::<Vec<_>>(), [(480, 59), (480, 145), (480, 231), (480, 317)]);
        assert_eq!(p.cards.iter().map(|c| c.card.r640.y).collect::<Vec<_>>(), [49, 118, 187, 256]);
        let c = &p.cards[0];
        assert_eq!(c.sel.r800, SprRec { x: 479, y: 51, file: 1, sprite: 55 });
        assert_eq!(c.plate.r800, SprRec { x: 479, y: 52, file: 1, sprite: 23 });
        assert_eq!(c.paybox.r800, SprRec { x: 669, y: 88, file: 1, sprite: 63 });
        assert_eq!(c.names.map(|n| (n.r800.x, n.r800.y)), [(569, 69), (569, 88), (569, 108)]);
        assert_eq!(c.names.map(|n| (n.r640.x, n.r640.y)), [(460, 58), (460, 73), (460, 89)]);
        assert_eq!((c.wage.r800.x, c.wage.r800.y, c.wage.r800.w), (676, 106, 37));
        assert_eq!(c.wage.r800.ink, [(21, 0), (176, 0), (176, 0)]);
        assert_eq!(p.panel.r800, SprRec { x: 481, y: 386, file: 1, sprite: 53 });
        assert_eq!(p.labels[0].1, formats::tables::ui_text::exe(0x79BFDC));
        assert_eq!(p.labels[10].1, "Stealth");
        assert_eq!((p.labels[10].0.r800.x, p.labels[10].0.r800.y), (494, 549));
        assert_eq!((p.stars[0].0[0].r800.x, p.stars[0].0[0].r800.y, p.stars[0].0[0].r800.sprite), (615, 388, 3));
        assert_eq!((p.stars[0].1[0].r800.sprite, p.stars[10].0[0].r800.y), (4, 549));
        assert_eq!(p.tabs.rec.r800, GroupRec { x: 410, y: 51, list: 3, file: 2, bg: 107, pressed: 108, disabled: 111, count: 3, ..p.tabs.rec.r800 });
        assert_eq!(p.tabs.items.r800.len(), 3);
        assert_eq!(p.pool.r800, BtnRec { x: 711, y: 503, b4: 0, sprite: [22, 23, 111], ..p.pool.r800 });
        assert_eq!(p.pool.r640.sprite, [22, 23, 24]);
        assert_eq!([p.new_lt, p.pay, p.team, p.hire].map(|b| b.r800.y), [395, 431, 467, 539]);
        assert_eq!((p.up.r800.x, p.up.r800.y, p.down.r800.y), (723, 163, 232));
        assert_eq!((p.close.r800.x, p.close.r800.y, p.close.r800.sprite[0]), (718, 48, 62));
        assert_eq!((p.extra.r800.x, p.extra.r800.y), (435, 489));
    }
}

/// Records of the hood-list right page (member `+0x13CC` = 0x7AB460 / 0x7A6770): drawn by right page 5 (0x471AD0,
/// the player's hoods with Sack / Kill) and by the Gangs (Diplomacy) right page 0xE (`Org_draw_gangs_right`
/// 0x478C90) with the hoods of the selected gang that the player knows. Card k (records `+0xD6 k`, state block
/// `+0x4420 + 0x34 k`, built by `Org_gangs_cards_build` 0x750EF0): background `+6`, selection frame `+0xC`
/// (block `+0x20`), portrait at `+0x12`, first name / nickname / surname `+0x16 / +0x2A / +0x3E` (ink mode 2 when
/// block `+0x22`: underpaid, only for the player's gang), the selected skill as stars `+0x52 + 6 i` / half
/// `+0x70`, and by the hood's flags `+0x84`: `0x80000` no portrait, sprite `+0x9C`; `0x80` portrait and overlay
/// `+0x96`; otherwise portrait and plate `+0xA8`. Panel `+0x4AE`, the selected card's 11 labels `+0x4B4 + 0x18 i`
/// and star rows `+0x5BC + 0x3C i`, five buttons `+0x85E + 0xE k` (drawn disabled on the Gangs page), skill tab
/// group `+0x90E` (11 tabs, zones 743..753), button `+0x91E`, scroll up / down `+0x932 / +0x940` (zones 231 /
/// 232, hidden when state 2).
pub mod hoodlist {
    pub const MEMBER800: u32 = 0x7AB460;
    pub const BG: u32 = 0;
    pub const CARD_STRIDE: u32 = 0xD6;
    pub const CARD: u32 = 6;
    pub const SEL: u32 = 0xC;
    pub const PORTRAIT: u32 = 0x12;
    pub const NAMES: [u32; 3] = [0x16, 0x2A, 0x3E];
    pub const STAR: u32 = 0x52;
    pub const HALF: u32 = 0x70;
    pub const JAILED: u32 = 0x96;
    pub const NO_PIC: u32 = 0x9C;
    pub const PLATE: u32 = 0xA8;
    /// Card texts `$%i` (exe 0x7BA978): wage demanded `+0x9A` and wage paid `+0x7E` (`Org_hoods_build` 0x601390).
    pub const DEMAND: u32 = 0xB4;
    pub const PAID: u32 = 0xC8;
    pub const PANEL: u32 = 0x4AE;
    pub const LABEL: u32 = 0x4B4;
    pub const LABEL_STRIDE: u32 = 0x18;
    pub const STARS: u32 = 0x5BC;
    pub const BUTTONS: u32 = 0x85E;
    pub const TABS: u32 = 0x90E;
    pub const EXTRA: u32 = 0x91E;
    pub const UP: u32 = 0x932;
    pub const DOWN: u32 = 0x940;
    /// Pay editor (0x471AD0 when card block `+0x10` is set): panel, Increase Pay (zone 162, tooltip 143, state
    /// `+0x1490`), Decrease Pay (163, tooltip 144, `+0x1491`), the offer `+0x4138` via `Org_draw_money` (pos,
    /// size, digits), the cash panel and the gang's cash (gang `+0x514`).
    pub const PAY_PANEL: u32 = 0x8C8;
    pub const PAY_UP: u32 = 0x8CE;
    pub const PAY_DOWN: u32 = 0x8DC;
    pub const OFFER_POS: u32 = 0x8EA;
    pub const OFFER_SIZE: u32 = 0x8EE;
    pub const OFFER_DIGITS: u32 = 0x8BA;
    pub const CASH_PANEL: u32 = 0x8F2;
    pub const CASH_POS: u32 = 0x8F8;
    pub const CASH_SIZE: u32 = 0x8FC;
    pub const CASH_DIGITS: u32 = 0x900;
}

/// The pay editor records of the hood-list page. 0x471AD0 draws them inside its highlighted-card branch (block
/// byte `+0x4440 + 0x34·i`, at most one card: 0x417100 clears the old one) when that block's `+0x10` is set, with
/// the one offer `+0x4138`; a card click (0x418170) leaves the editor flag on the old block, so it shows again when
/// that card is selected again. The scroll and tab buttons close the editor first (0x5E7530 / 0x5E7990), so a
/// block never changes its hood while its flag is on: the port's editor keyed by person (shown when it is the
/// selected shown hood) is the same (run 49 f7).
#[derive(Clone, Debug)]
pub struct PayRecs {
    pub panel: Pair<SprRec>,
    pub up: Pair<BtnRec>,
    pub down: Pair<BtnRec>,
    pub offer_pos: Pair<Xy>,
    pub offer_size: Pair<Xy>,
    pub offer_digits: Pair<SprRec>,
    pub cash_panel: Pair<SprRec>,
    pub cash_pos: Pair<Xy>,
    pub cash_size: Pair<Xy>,
    pub cash_digits: Pair<SprRec>,
}

/// One hood card of the hood-list page.
#[derive(Clone, Debug)]
pub struct HoodCard {
    pub card: Pair<SprRec>,
    pub sel: Pair<SprRec>,
    pub portrait: Pair<SprRec>,
    pub names: [Pair<TextRec>; 3],
    pub stars: Vec<Pair<SprRec>>,
    pub half: Vec<Pair<SprRec>>,
    pub jailed: Pair<SprRec>,
    pub no_pic: Pair<SprRec>,
    pub plate: Pair<SprRec>,
    pub demand: Pair<TextRec>,
    pub paid: Pair<TextRec>,
}

/// The hood-list right page records.
pub struct HoodListPage {
    pub bg: Pair<SprRec>,
    pub cards: Vec<HoodCard>,
    pub panel: Pair<SprRec>,
    pub labels: Vec<(Pair<TextRec>, String)>,
    pub stars: Vec<(Vec<Pair<SprRec>>, Vec<Pair<SprRec>>)>,
    pub buttons: Vec<Pair<BtnRec>>,
    pub tabs: Group,
    pub extra: Pair<BtnRec>,
    pub up: Pair<BtnRec>,
    pub down: Pair<BtnRec>,
    pub pay: PayRecs,
}

impl HoodListPage {
    pub fn load(exe: &[u8]) -> Option<HoodListPage> {
        use hoodlist as h;
        let m = h::MEMBER800;
        let s = |o| read(exe, m, o, SprRec::parse);
        let t = |o| read(exe, m, o, TextRec::parse);
        let b = |o| read(exe, m, o, BtnRec::parse);
        let cards = (0..4u32)
            .map(|k| {
                let o = h::CARD_STRIDE * k;
                Some(HoodCard {
                    card: s(o + h::CARD)?,
                    sel: s(o + h::SEL)?,
                    portrait: s(o + h::PORTRAIT)?,
                    names: [t(o + h::NAMES[0])?, t(o + h::NAMES[1])?, t(o + h::NAMES[2])?],
                    stars: (0..5u32).map(|j| s(o + h::STAR + 6 * j)).collect::<Option<_>>()?,
                    half: (0..5u32).map(|j| s(o + h::HALF + 6 * j)).collect::<Option<_>>()?,
                    jailed: s(o + h::JAILED)?,
                    no_pic: s(o + h::NO_PIC)?,
                    plate: s(o + h::PLATE)?,
                    demand: t(o + h::DEMAND)?,
                    paid: t(o + h::PAID)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let labels = (0..11u32)
            .map(|i| {
                let o = h::LABEL + h::LABEL_STRIDE * i;
                Some((t(o)?, rec_string(exe, m + o)?))
            })
            .collect::<Option<Vec<_>>>()?;
        let stars = (0..11u32)
            .map(|i| {
                let o = h::STARS + lt::STAR_ROW * i;
                let full = (0..5u32).map(|j| s(o + 6 * j)).collect::<Option<Vec<_>>>()?;
                let half = (0..5u32).map(|j| s(o + lt::STAR_HALF + 6 * j)).collect::<Option<Vec<_>>>()?;
                Some((full, half))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(HoodListPage {
            bg: s(h::BG)?,
            cards,
            panel: s(h::PANEL)?,
            labels,
            stars,
            buttons: (0..5u32).map(|k| b(h::BUTTONS + 0xE * k)).collect::<Option<_>>()?,
            tabs: Group::load(exe, m, h::TABS)?,
            extra: b(h::EXTRA)?,
            up: b(h::UP)?,
            down: b(h::DOWN)?,
            pay: PayRecs {
                panel: s(h::PAY_PANEL)?,
                up: b(h::PAY_UP)?,
                down: b(h::PAY_DOWN)?,
                offer_pos: read(exe, m, h::OFFER_POS, xy)?,
                offer_size: read(exe, m, h::OFFER_SIZE, xy)?,
                offer_digits: s(h::OFFER_DIGITS)?,
                cash_panel: s(h::CASH_PANEL)?,
                cash_pos: read(exe, m, h::CASH_POS, xy)?,
                cash_size: read(exe, m, h::CASH_SIZE, xy)?,
                cash_digits: s(h::CASH_DIGITS)?,
            },
        })
    }
}

static HOODLIST: OnceLock<Option<HoodListPage>> = OnceLock::new();

/// The hood-list right page records of the game folder's exe.
pub fn hoodlist_page() -> Option<&'static HoodListPage> {
    HOODLIST
        .get_or_init(|| org_art::exe().and_then(|e| HoodListPage::load(&e)))
        .as_ref()
}

#[cfg(test)]
mod hoodlist_tests {
    use super::*;

    /// Hood-list right page records (Gangs right page 0x478C90): cards, card stars, panel, labels, tabs, buttons.
    #[test]
    fn hoodlist_page_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let p = HoodListPage::load(&exe).unwrap();
        let c = &p.cards;
        assert_eq!(p.bg.r800, SprRec { x: 409, y: 48, file: 3, sprite: 0 });
        assert_eq!(c.iter().map(|k| k.card.r800.y).collect::<Vec<_>>(), [59, 145, 231, 317]);
        assert_eq!(c[0].card.r800, SprRec { x: 480, y: 59, file: 3, sprite: 4 });
        assert_eq!(c[0].sel.r800, SprRec { x: 479, y: 51, file: 1, sprite: 55 });
        assert_eq!((c[1].portrait.r800.x, c[1].portrait.r800.y), (484, 142));
        assert_eq!(c[3].names.map(|n| (n.r800.x, n.r800.y)), [(569, 327), (569, 346), (569, 366)]);
        assert_eq!((c[0].stars[0].r800, c[0].half[0].r800.sprite), (SprRec { x: 567, y: 52, file: 1, sprite: 3 }, 4));
        assert_eq!(c[0].jailed.r800, SprRec { x: 484, y: 56, file: 0, sprite: 28 });
        assert_eq!(c[0].no_pic.r800, SprRec { x: 484, y: 56, file: 0, sprite: 29 });
        assert_eq!(c[0].plate.r800, SprRec { x: 479, y: 52, file: 1, sprite: 23 });
        assert_eq!(p.panel.r800, SprRec { x: 481, y: 386, file: 1, sprite: 53 });
        assert_eq!((p.labels[0].1.as_str(), p.labels[10].1.as_str()), (formats::tables::ui_text::exe(0x79BFDC), formats::tables::ui_text::exe(0x79C060)));
        assert_eq!((p.labels[10].0.r800.x, p.labels[10].0.r800.y), (494, 549));
        assert_eq!((p.stars[0].0[0].r800, p.stars[10].1[0].r800.y), (SprRec { x: 615, y: 388, file: 1, sprite: 3 }, 549));
        assert_eq!(p.buttons.iter().map(|b| (b.r800.x, b.r800.y, b.r800.sprite[0])).collect::<Vec<_>>(),
            [(711, 395, 6), (711, 431, 9), (711, 467, 25), (711, 503, 18), (711, 539, 79)]);
        assert_eq!(p.tabs.rec.r800, GroupRec { x: 410, y: 51, list: 3, file: 2, bg: 66, pressed: 67, disabled: 78, count: 11, ..p.tabs.rec.r800 });
        assert_eq!(p.tabs.items.r800.len(), 11);
        assert_eq!((p.extra.r800.x, p.extra.r800.y, p.extra.r800.sprite[0]), (718, 48, 62));
        assert_eq!((p.up.r800.x, p.up.r800.y, p.down.r800.y), (723, 163, 232));
        assert_eq!(c[0].card.r640, SprRec { x: 387, y: 49, file: 3, sprite: 4 });
        // Card wage texts (demanded / paid) and the pay editor (0x471AD0, run 13).
        assert_eq!(c.iter().map(|k| (k.demand.r800.x, k.demand.r800.y, k.paid.r800.y)).collect::<Vec<_>>(),
            [(676, 87, 106), (676, 173, 192), (676, 259, 278), (676, 345, 364)]);
        let pay = &p.pay;
        assert_eq!(pay.panel.r800, SprRec { x: 428, y: 430, file: 0, sprite: 97 });
        assert_eq!((pay.up.r800.x, pay.up.r800.y, pay.up.r800.sprite), (428, 504, [31, 32, 119]));
        assert_eq!((pay.down.r800.x, pay.down.r800.y, pay.down.r800.sprite), (565, 504, [33, 34, 122]));
        assert_eq!((pay.offer_pos.r800, pay.offer_size.r800), ((456, 506), (105, 23)));
        assert_eq!((pay.offer_digits.r800.file, pay.offer_digits.r800.sprite), (1, 5));
        assert_eq!(pay.cash_panel.r800, SprRec { x: 445, y: 473, file: 12, sprite: 0 });
        assert_eq!((pay.cash_pos.r800, pay.cash_size.r800), ((457, 540), (105, 28)));
        assert_eq!((pay.cash_digits.r800.file, pay.cash_digits.r800.sprite), (12, 1));
    }
}
