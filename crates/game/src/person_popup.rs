// SPDX-License-Identifier: GPL-3.0-or-later
//! The person popup (window type 6, ctor 0x4A89E0, vtable 0x77EBC8; docs/systems/ui.md "Person popup"): a small
//! street view that follows one person, opened by `Popups_add_person` 0x752820 (placement in popups.rs, at most
//! 10). In the original the street view opens it on a **double click** on a person (0x708470, order mode none or
//! Go to); this front end opens it on a click on a person while no order mode is active (no double click, no name
//! balloons).
//!
//! Layout (frame 0x736FA0 with corner style 2, `+0x44` = 2; client 124 x 155 for the first popup):
//! - title `"%c%c. %s"` (0x4A91C0 / 0x4A97F0 → `Window_set_title` 0x7389C0(text, 0xFF, 0)): a marker (0x8D for a
//!   hood 0x1C..0x1F of the player's gang with `+0x84` bit 0x40 and not arrested, else a space), the first name's
//!   initial (virtual `+0x70`), ". ", the surname (virtual `+0x74`); drawn by 0x736FA0 in the font's own pixels,
//!   centred between frame x + width(corner frame) − 0x29 and frame x + 4 + client w, at y + (21 − line) / 2 + 2;
//! - own hoods (classes 0x1B..0x1F of the player's gang) get a status line at the client top (0x4AB250): the text
//!   of `Person_order_text` 0x68E120 without its leading tab, colour 0x88 on 0xFB, one line high, centred when
//!   narrower than the client; the map starts below it (`+0x174`). Font: the tooltip object's `TooltipFont.spr`
//!   (`[0x7C003C] + 0x10`), CText metrics (`Frame::ctext`). A text wider than the client is rendered into a
//!   surface of its own width but blitted (0x4A8D10 -> 0x5CF7C0) only `+0x170` = client width wide from x 0, so
//!   the original cuts it at the client's right edge too;
//! - the map: `StreetDraw_region` 0x5C5400 at (client x, client y + status) with the full client size, clipped to
//!   the client (region `+0x194`), scroll from 0x4A9380 (below);
//! - flipped (`+0x13C`): `WindowIcons.spr` frame 0x4F at (client x + w − its width − 10, map top + 5);
//! - the abilities panel (`+0x198`, made by 0x4AB480 / 0x4AB670): toggled by a **right** press on the client
//!   (zone 9; 0x4A97F0 with `DAT_007B3B74`) for the player's own people 0x1A..0x1F; drawn at client + (2, 2).
//!
//! Hit test 0x4A90F0 = `Window_hit_test` 0x735820 (zones 100..0x68 of the strip below the title bar, `+0x40` = 4 set
//! by `Popups_add_person` through `Window_set_strip` 0x62EA80, run 70 f; runs 50 f / 66 c had missed that setter).
//! Zone 400 (close box) closes the popup; a double click on the client (zone 9 + `DAT_007B3B78`) centres the main
//! view on the person (virtual +0x74 of the front window); here a left click on the client does that.
//! The "tagged" bit `+0x84 | 0x800000` (run 26 piece K): the set-person 0x4A91C0 sets it on a hood 0x1B..0x1F of
//! a computer gang (`GangIsAi` of `+0x84 & 0x1F`, single player only), the close 0x4A8C90 clears it on any hood
//! class 0x1A..0x1F ([`tag`], [`untag`]).
//! The ctor sets `+0x2C` = 1 and `+0x30` = 1: the title bar (zone 0x192) drags the popup and its edges resize it
//! (base slots 12..17, windrag.rs); slot 9 `PersonPopup_moved` 0x4A9C20 (base 0x736B90, then the status line, the
//! map region and the tile counts `+0x164/+0x168` for the new client) is the canvas rebuilt at the next draw here.
//! The strip's Change View (zone 0x65) toggles the rooftop mode `+0x14C` (run 71 a): the map is drawn by 0x4A9F60 as
//! the Rooftop view's 20-pixel roofs ([`crate::rooftop::Roof`]) scrolled by 0x4A9380's second branch, with a 2-pixel
//! box round the person. Cancel Order sends message 0xE (`Gangster_cancel_order` 0x4DBF10, run 71 a).

use crate::gfx::{Art, Frame};
use crate::popups::{self, Dims, Kind, Place};
use crate::session::Session;
use crate::street::StreetView;
use crate::street_draw::{draw, Canvas};
use crate::street_ui::Street;
use crate::winframe;
use sim::person::PlaceMap;
use sim::world::{ObjId, World};

/// `Popups_add_person` keeps at most 10 person popups (count `+0xF8`).
pub use crate::popups::MAX;
/// Corner style `+0x44` of the popup (ctor `param_1[0x11] = 2`).
const STYLE: i32 = 2;
/// Status line colours (0x4AB250: fill 0x738650(.., 0xFB), text 0x6A29A0 fg 0x88).
const STATUS_FILL: usize = 0xFB;
const STATUS_INK: usize = 0x88;
/// Abilities panel colours (0x4AB670: fill 3, 2-pixel border 0xA8, text fg 0). The popup draw 0x4A8D10 (0x4A8EB4,
/// while `+0x198`) blits surface `+0x1A0` at client + (2, 2) through 0x5CF7C0 = `BltFast` flags 0x10
/// (`DDBLTFAST_WAIT` only): no colour key, the panel is opaque.
const STATS_FILL: usize = 3;
const STATS_EDGE: usize = 0xA8;
const STATS_INK: usize = 0;
/// `WindowIcons.spr` frame drawn while the popup's view is flipped.
const FLIP_ICON: usize = 0x4F;
/// The button strip `+0x40` = 4 (`WindowIcons.spr` frame 3, 128 x 24: Center, Change View, Cancel Order, Wait /
/// Continue, Get out of Vehicle) below the title bar. The ctor 0x4A89E0 writes `+0x40` = 0, but `Popups_add_person`
/// 0x752820 then calls `Window_set_strip` 0x62EA80(window, 4) at 0x752ABA: it stores through 0x7357C0 (which
/// returns window + 8) at `[EAX + 0x38]` = window `+0x40` and calls slot 9 (0x4A9C20, the client below the strip).
/// Run 66 c / 36 G read that store as `+0x38` and took the strip for cut; the owner's picture of the original
/// (2026-11-13 Q2, "L. Weldman") shows it. `--no-popup-strip` hides it (test aid only).
static STRIP_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
const STRIP: usize = 4;

/// `--no-popup-strip`: the popups without their button strip (test aid; the original always has it).
pub fn set_strip(on: bool) {
    STRIP_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn strip_on() -> bool {
    STRIP_ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// The strip's size (0 x 0 without it).
fn strip_size(art: &Art) -> (i32, i32) {
    if !strip_on() {
        return (0, 0);
    }
    art.icons.get(STRIP - 1).map_or((128, 24), |s| (i32::from(s.w), i32::from(s.h)))
}

/// The strip's height for the layout (frame 3's, 24; 0 without the strip).
fn strip_h() -> i32 {
    if strip_on() {
        24
    } else {
        0
    }
}

/// Star glyphs of the abilities panel (0x4ABAF0): 0x8E a whole star, 0x8D a half one.
const STAR: char = '\u{8E}';
const HALF: char = '\u{8D}';

/// One open person popup.
pub struct PersonPopup {
    pub id: ObjId,
    /// Frame top-left and client size (`Window_open`).
    pub place: Place,
    /// `+0x13C`: the view turned by 180° (0x4A9380 keeps the person out of the buildings' shadow).
    pub flip: bool,
    /// `+0x198`: the abilities panel is shown.
    pub stats: bool,
    canvas: Canvas,
    /// The drag limits of the ctor (`Window_base_ctor` 0x736DA0 with the first client size).
    pub lim: crate::windrag::Limits,
    /// `+0x14C`: the rooftop mode (the strip's Change View, 0x4A97F0 case 0x65 toggles it; the ctor leaves it 0).
    pub roof: bool,
    /// The strip buttons' states `+0x15C..+0x15E` (Cancel Order, Wait / Continue, Get out of Vehicle; 0 up, 1 lit,
    /// 2 disabled), refreshed by [`strip_states`] at each draw (the update 0x4A97F0 calls 0x4A9DA0).
    pub states: [u8; 3],
    /// The place in the order of opening: the lowest is the one 0x752B2B reuses.
    born: u32,
}

/// What a click on the popups did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Not on any popup.
    Miss,
    /// On a popup, nothing to do.
    Inside,
    /// The close box (zone 400): the popup was closed.
    Closed,
    /// The client: centre the main view on this map point.
    Centre(i32, i32),
}

/// The open person popups, the front one last. The popup manager's slots `+0x08 + 12 i` keep the opening order
/// ([`PersonPopup::born`]) whatever window a press brings to the front.
#[derive(Default)]
pub struct Popups {
    pub list: Vec<PersonPopup>,
    opened: u32,
}

fn kind(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

fn f84(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

fn link(w: &World, id: ObjId, field: &str) -> Option<ObjId> {
    sim::patrol::officer::link_obj(w, id, field)
}

fn player_gang(s: &Session) -> u32 {
    u32::from(sim::week::gang_data(&s.world, s.player()).gang_index)
}

/// The player's own person of classes `lo..=0x1F` (`(+0x84 & 0x1F)` = game `+0x505`).
fn own(s: &Session, id: ObjId, lo: u8) -> bool {
    (lo..=0x1F).contains(&kind(&s.world, id)) && f84(&s.world, id) & 0x1F == player_gang(s)
}

/// Map units of an object's position (`+4` / `+6` tile, `+8` / `+9` signed sub-tile), `None` off the map.
fn map_point(w: &World, id: ObjId) -> Option<(i16, i16, i32, i32)> {
    let p = &w.obj(id).data.entity()?.pos;
    (p.x >= 0 && p.y >= 0).then(|| (p.x, p.y, crate::street::map_units(p.x, p.f_4), crate::street::map_units(p.y, p.f_5)))
}

/// `+0x158` (0x4A9DA0): the squad leader whose order the popup shows — a gangster (0x1C) himself, a hood (0x1D)
/// his gangster `+0xBC`, a 0x1F his `+0xBC` unless his `+0xC0` is himself; nobody for the other classes.
fn leader(w: &World, id: ObjId) -> Option<ObjId> {
    match kind(w, id) {
        0x1C => Some(id),
        0x1D => link(w, id, "+0xBC"),
        0x1F if link(w, id, "+0xC0") != Some(id) => link(w, id, "+0xBC"),
        0x1F => Some(id),
        _ => None,
    }
}

/// The position the popup follows (0x4A9380): the person's, or the car `+0x154` of his leader when that leader is
/// alive, has an order and the head of his goal list is a vehicle goal (kind 10) in phase 2 (`+0xC`).
fn followed(w: &World, id: ObjId) -> Option<(i16, i16, i32, i32)> {
    if let Some(l) = leader(w, id).filter(|&l| w.obj(l).data.life_state() == Some(0)) {
        if let Some(p) = sim::tick::people::Person::load(w, l) {
            if p.has_order() && p.goals.front().is_some_and(|g| g.kind() == 10 && g.b[0xC] == 2) {
                if let Some(car) = link(w, l, "+0x154") {
                    if let Some(m) = map_point(w, car) {
                        return Some(m);
                    }
                }
            }
        }
    }
    map_point(w, id)
}

/// The optional HUD docks a compact live street preview; it neither opens/tags a person nor
/// writes to the session. Reuse the popup's projection, flip and follow rules. The full original
/// window (including its view toggle and abilities) is still available on demand.
#[cfg(feature = "mods")]
pub struct HudPortrait {
    id: ObjId,
    flip: bool,
    canvas: Canvas,
}

#[cfg(feature = "mods")]
impl HudPortrait {
    pub fn new(id: ObjId) -> Self {
        Self { id, flip: false, canvas: Canvas::new(72, 76) }
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session, st: &Street, id: ObjId, x: i32, y: i32) {
        if self.id != id { self.id = id; self.flip = false; }
        let Some((tx, ty, mx, my)) = followed(&s.world, id) else { return };
        self.flip = flip_for(&st.map.map, i32::from(tx), i32::from(ty), self.flip);
        let (sx, sy) = scroll(mx, my, self.canvas.w, self.canvas.h, self.flip);
        let view = StreetView { sx, sy, w: self.canvas.w, h: self.canvas.h, flip: self.flip };
        let opts = st.opts_for(s, &view, false);
        draw(&mut self.canvas, &st.art, &s.world, &st.map, &view, &opts);
        let pal = st.art.palette(&art.rgb, opts.fan_colours.is_some());
        for cy in 0..self.canvas.h {
            for cx in 0..self.canvas.w {
                let (fx, fy) = (x + cx, y + cy);
                if fx >= 0 && fy >= 0 && fx < f.w && fy < f.h {
                    f.px[(fy * f.w + fx) as usize] = pal[usize::from(self.canvas.px[(cy * self.canvas.w + cx) as usize])];
                    f.cover((fy * f.w + fx) as usize);
                }
            }
        }
    }
}

/// The flip rule of 0x4A9380: a building (tile virtual `+0x20` ≠ 0) at x − 1 or y + 1 turns the view (flip), one
/// at x + 1 or y − 1 turns it back, checked in the order x − 1, x + 1, y + 1, y − 1 (the last one found wins);
/// only when none of them is a building the same four at distance 2; else the view keeps its side.
pub fn flip_for(map: &impl PlaceMap, x: i32, y: i32, flip: bool) -> bool {
    let b = |dx: i32, dy: i32| map.tile_kind(x + dx, y + dy).is_some_and(|k| k != 0);
    let mut f = flip;
    let mut any = false;
    for (d, to) in [((-1, 0), true), ((1, 0), false), ((0, 1), true), ((0, -1), false)] {
        if b(d.0, d.1) {
            f = to;
            any = true;
        }
    }
    if !any {
        for (d, to) in [((-2, 0), true), ((2, 0), false), ((0, 2), true), ((0, -2), false)] {
            if b(d.0, d.1) {
                f = to;
            }
        }
    }
    f
}

/// The scroll of 0x4A9380 (street mode) for map point (X, Y) in a `w` x `h` client: not flipped
/// (X + Y − w / 2, (Y − X) / 2 − h / 2 − 0x60), flipped (X + Y + w / 2, (Y − X) / 2 + h / 2 + 0xC0); x rounded down to
/// even (C division, as the `CDQ / SUB / SAR` pairs).
pub fn scroll(x: i32, y: i32, w: i32, h: i32, flip: bool) -> (i32, i32) {
    let (sx, sy) = if flip { (x + y + w / 2, (y - x) / 2 + h / 2 + 0xC0) } else { (x + y - w / 2, (y - x) / 2 - h / 2 - 0x60) };
    (sx & !1, sy)
}

/// The title `"%c%c. %s"` of 0x4A91C0 / 0x4A97F0.
pub fn title(s: &Session, id: ObjId) -> String {
    let w = &s.world;
    let f = f84(w, id);
    let mark = if (0x1C..=0x1F).contains(&kind(w, id)) && f & 0x40 != 0 && f & 0x80 == 0 && f & 0x1F == player_gang(s) { '\u{8D}' } else { ' ' };
    // virtuals +0x70 / +0x74 ignore their gang argument (0x5A3A10 / 0x5A3A40, hoods 0x461A90 / 0x461AC0): the plain
    // first name / surname
    let n = crate::names::person(w, id).unwrap_or_default();
    let (first, last) = n.split_once(' ').unwrap_or(("", n.as_str()));
    format!("{mark}{}. {last}", first.chars().next().unwrap_or(' '))
}

/// A person's "F.Surname" (0x68E120's target form: the first name with its second byte overwritten by '.', the
/// surname written from the third byte on).
fn short_name(w: &World, id: ObjId) -> String {
    let n = crate::names::person(w, id).unwrap_or_default();
    let (first, last) = n.split_once(' ').unwrap_or(("", n.as_str()));
    format!("{}.{last}", first.chars().next().unwrap_or(' '))
}

/// `Person_order_text` 0x68E120: what the person is doing (the leading tab of the original's "\t%s …" formats is
/// dropped as 0x4AB250 does).
pub fn status_text(s: &Session, map: &impl PlaceMap, id: ObjId) -> String {
    let w = &s.world;
    let o = w.obj(id);
    if o.data.life_state() == Some(2) {
        return "Dead".into();
    }
    if (0x1A..=0x1F).contains(&kind(w, id)) && f84(w, id) & 0x80 != 0 {
        return crate::org_art::exe_text_at(0x79_B914, 64).unwrap_or("").into();
    }
    let who = if kind(w, id) == 0x1D { link(w, id, "+0xBC").unwrap_or(id) } else { id };
    let Some(p) = sim::tick::people::Person::load(w, who) else { return formats::tables::ui_text::exe(0x7BAAD4).into() };
    let Some(h) = &p.order else { return formats::tables::ui_text::exe(0x7BAAD4).into() };
    let flags = sim::tick::people::order_flags(h);
    if flags & 0x8000 != 0 {
        return formats::tables::ui_text::exe(0x7BAB98).into();
    }
    enum Arg {
        None,
        Person,
        Place,
        Recruit,
        GoTo,
        SetUp,
    }
    let (verb, arg) = match h.f_10 {
        // The direct Flee order (0x70D680) shares type zero with Go to.
        // Its automatic destination is not a place chosen by the player.
        0 if flags & 0x112 == 0x112 => ("Fleeing", Arg::None),
        0 if h.pos_14.x == -1 => ("Waiting", Arg::None),
        0 => ("Go to", Arg::GoTo),
        1 => ("Guard", Arg::Place),
        2 => ("Run", Arg::Place),
        3 => ("Kill", Arg::Person),
        6 => ("Buying", Arg::Place),
        7 => (formats::tables::ui_text::exe(0x7A3EA4), Arg::None),
        8 => (formats::tables::ui_text::exe(0x7BABEC), Arg::Place),
        9 => ("Set up", Arg::SetUp),
        0xC => (formats::tables::ui_text::exe(0x7BAC00), Arg::None),
        0xE => (formats::tables::ui_text::exe(0x7BAC0C), Arg::None),
        0xF => (formats::tables::ui_text::exe(0x7BAC18), Arg::Recruit),
        0x10 => (formats::tables::ui_text::exe(0x7BAC24), Arg::None),
        0x11 => ("Bribing", Arg::Person),
        0x12 => (formats::tables::ui_text::exe(0x7BAC40), Arg::None),
        0x13 => (formats::tables::ui_text::exe(0x7BAC4C), Arg::Person),
        0x14 => (formats::tables::ui_text::exe(0x7BAC5C), Arg::None),
        0x15 => ("Raiding", Arg::Place),
        0x17 => (formats::tables::ui_text::exe(0x7BAC70), Arg::None),
        0x18 => (formats::tables::ui_text::exe(0x7BAC7C), Arg::Person),
        0x19 => ("Bombing", Arg::Place),
        0x1A => ("Killing", Arg::Person),
        0x1B => (formats::tables::ui_text::exe(0x7BAC98), Arg::Place),
        0x1C => (formats::tables::ui_text::exe(0x7BACA4), Arg::Place),
        0x1D => ("Tailing", Arg::Person),
        0x1E => ("Waiting", Arg::None),
        0x1F => (formats::tables::ui_text::exe(0x7BACC0), Arg::None),
        0x24 => (formats::tables::ui_text::exe(0x7BACD0), Arg::None),
        0x25 => (formats::tables::ui_text::exe(0x7BACDC), Arg::None),
        0x26 => (formats::tables::ui_text::exe(0x7BACE8), Arg::None),
        0x27 => (formats::tables::ui_text::exe(0x7BACFC), Arg::None),
        0x28 => (formats::tables::ui_text::exe(0x7BAD0C), Arg::None),
        0x29 => ("Bribing", Arg::Person),
        _ => ("Waiting", Arg::None),
    };
    let (tx, ty) = (i32::from(h.pos_14.x), i32::from(h.pos_14.y));
    // Tile virtual +0xF8 (0x5268E0, run 49 f3) of a business tile (kinds 1..=10): its economics record's name
    // ("Unknown" for kinds 4 / 5), not a phrase.
    let place = || -> Option<String> {
        let k = map.tile_kind(tx, ty)?;
        (1..=10).contains(&k).then(|| sim::news::tile_name(w, tx, ty))
    };
    match arg {
        Arg::None => verb.into(),
        Arg::Person => match w.obj(who).links.iter().find(|l| l.field == "route.+0x1C" && l.at[0] == 0).and_then(|l| l.target.obj()) {
            Some(t) if !w.is_removed(t) => format!("{verb} {}", short_name(w, t)),
            _ => verb.into(),
        },
        Arg::Place => place().map_or_else(|| verb.into(), |p| format!("{verb} {p}")),
        Arg::GoTo => place().map_or_else(|| format!("{verb} road"), |p| format!("{verb} {p}")),
        Arg::Recruit => match h.f_24 {
            0x1A => format!("{verb} an accountant"),
            0x1B => format!("{verb} a lawyer"),
            0x1D => format!("{verb} a hood"),
            _ => verb.into(),
        },
        // 0x68E6D0(order +0x48 kind, +0x49 type) (run 49 f3): the economics record name of the business set up.
        Arg::SetUp => format!("{verb} {}", setup_name(w, h.f_48, h.f_49)),
    }
}

/// 0x68E6D0(kind, t): the record name of a business to set up (route head `+0x48` = tile kind, `+0x49` = type):
/// kind 2 the illegal record t, 3 the legal record t, 6 / 10 / 7 / 8 the legal record t after the group firsts
/// `+0x9C8` / `+0x9CC` / `+0x9D0` / `+0x9D4`; any other kind the empty string.
fn setup_name(w: &World, kind: u8, t: u8) -> String {
    let t = usize::from(t);
    let legal = |i: usize| w.tables.economics.businesses.get(i).map(|b| b.name.clone());
    let first = |slot: usize| w.game.economy.group_first[slot] as usize;
    match kind {
        2 => w.tables.illegal_economics.get(t).map(|b| b.name.clone()),
        3 => legal(t),
        6 => legal(first(3) + t),
        7 => legal(first(5) + t),
        8 => legal(first(6) + t),
        10 => legal(first(4) + t),
        _ => None,
    }
    .unwrap_or_default()
}

/// The rows of the abilities panel (0x4AB480 / 0x4AB670): (label, stars text). Own people 0x1A / 0x1B: only
/// Intelligence; own 0x1C..0x1F: Intelligence (`+0x80 >> 4`) and the ten skills (`+0xAC + i >> 2`) in the order
/// Organization 9, Business 3, Firearms 7, Fists 1, Knives 8, Arson 0, Explosives 5, Intimidation 6, Driving 2,
/// Stealth 4, each through 1 2 2 3 3 4 4 5 6 7 8 8 8 9 10 10 into whole / half stars (0x4ABAF0). Empty: no panel.
pub fn stats_rows(s: &Session, id: ObjId) -> Vec<(&'static str, String)> {
    stats_rows_fan(s, id, crate::edition::running_fan())
}

/// [`stats_rows`]; the Fan edition (`fan`, docs/fan_qol.md) adds the weekly wage `+0x7E` as a last row "Wage".
pub fn stats_rows_fan(s: &Session, id: ObjId, fan: bool) -> Vec<(&'static str, String)> {
    const TBL: [u8; 16] = [1, 2, 2, 3, 3, 4, 4, 5, 6, 7, 8, 8, 8, 9, 10, 10];
    let labels: [(&str, usize); 10] = [(formats::tables::ui_text::exe(0x79BFFC), 9), (formats::tables::ui_text::exe(0x79C00C), 3), (formats::tables::ui_text::exe(0x79C018), 7), ("Fists", 1), ("Knives", 8), ("Arson", 0), (formats::tables::ui_text::exe(0x79C03C), 5), (formats::tables::ui_text::exe(0x79C048), 6), ("Driving", 2), ("Stealth", 4)];
    let stars = |n: u8| {
        let mut t: String = std::iter::repeat_n(STAR, usize::from(n / 2)).collect();
        if n & 1 == 1 {
            t.push(HALF);
        }
        t
    };
    if !own(s, id, 0x1A) {
        return Vec::new();
    }
    let Some((_, a)) = sim::hoods::abilities(&s.world, id) else { return Vec::new() };
    let mut rows = vec![(formats::tables::ui_text::exe(0x79BFDC), stars(TBL[usize::from(a.intelligence >> 4)]))];
    if kind(&s.world, id) >= 0x1C {
        if let Some(sk) = a.skills {
            rows.extend(labels.iter().map(|&(l, i)| (l, stars(TBL[usize::from(sk[i] >> 2).min(15)]))));
        }
    }
    if fan {
        if let Some(ws) = sim::hoods::wage_state(&s.world, id) {
            rows.push(("Wage", format!("${}", ws.paid)));
        }
    }
    rows
}

/// The status line's font: 0x4AB250 measures and draws with the tooltip object's font (`[0x7C003C] + 0x10`,
/// `TooltipFont.spr`, ctor 0x42AD10), not the window font; `TextFont.spr` when the file is missing.
fn status_font(art: &Art) -> &[formats::spr::Sprite] {
    if art.tip_font.is_empty() {
        &art.font
    } else {
        &art.tip_font
    }
}

/// `PersonPopup_strip_states` 0x4A9DA0: all three disabled (2), then for the followed person's leader `+0x158`
/// ([`leader`]) of the player's gang without `+0x84` bit 0x80 and with a current order `+0x54`: Cancel Order up
/// unless the order type `+0x10` is 0x10, Wait / Continue lit (1) for type 4 else up, Get out of Vehicle up when
/// the head of the order's goal list (`GoalList_head` of order `+0x54`) is a vehicle goal (kind `+5` = 10).
pub fn strip_states(s: &Session, id: ObjId) -> [u8; 3] {
    let mut st = [2u8; 3];
    let w = &s.world;
    let Some(l) = leader(w, id).filter(|&l| !w.is_removed(l)) else { return st };
    let f = f84(w, l);
    if f & 0x1F != player_gang(s) || f & 0x80 != 0 {
        return st;
    }
    let Some(p) = sim::tick::people::Person::load(w, l) else { return st };
    let Some(o) = p.order.as_ref() else { return st };
    if o.f_10 != 0x10 {
        st[0] = 0;
    }
    st[1] = u8::from(o.f_10 == 4);
    if p.goals.front().is_some_and(|g| g.kind() == 10) {
        st[2] = 0;
    }
    st
}

/// The optional HUD's direct counterpart of the tagged window's three order buttons. Check the live
/// window states again at dispatch time (selection/order can change between draw and press), then use
/// exactly the same leader and message path as `Popups::click`. Never modify the world for a grey button.
#[cfg(feature = "mods")]
pub fn press_hud_control(s: &mut Session, id: ObjId, button: u8) -> bool {
    if button > 2 || strip_states(s, id)[button as usize] == 2 {
        return false;
    }
    let Some(l) = leader(&s.world, id) else { return false };
    order_message(s, l, button + 0xE);
    true
}

/// The strip's order messages (0x4A97F0 -> `Net_send` 0x487EF0; single player takes the leader pointer at `+8` of
/// the 12-byte message) for the leader `l`: 0xF (zone 0x67) alive (`+0x24 & 0x38000000` = 0) with an order -> for
/// order type 0x1E `Gangster_continue` 0x4DC2E0 (bit 7 clear: order flags | 1, its goal list cleared,
/// `Gangster_next_order` 0x4C5D70), else `Gangster_wait_order` 0x4DC130; 0x10 (zone 0x68) alive with an order whose
/// goal head is a vehicle goal (kind 10) -> 0x4DC320 = 0x4DC130 (which checks bit 7 / life again); 0xE (zone 0x66,
/// Cancel Order) -> `Gangster_cancel_order` 0x4DBF10 ([`sim::tick::order_steps4::cancel_order`]).
pub fn order_message(s: &mut Session, l: ObjId, msg: u8) {
    use sim::tick::people::{order_flags, set_order_flags, PeopleRun, TickData};
    if s.world.is_removed(l) {
        return;
    }
    let w = &mut s.world;
    let sim::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } = &mut s.tick;
    let d = TickData { map, anims, actions, sin, vehicle_anims };
    *next_order_id = w.order_serial;
    let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    let Some(mut p) = r.load(w, l) else { return };
    let alive = p.body.life == 0;
    match msg {
        0xF if alive && p.order.is_some() => {
            if p.order.as_ref().is_some_and(|o| o.f_10 == 0x1E) {
                if p.body.f_84 & 0x80 == 0 {
                    if let Some(o) = p.order.as_mut() {
                        let f = order_flags(o) | 1;
                        set_order_flags(o, f);
                    }
                    p.goals.clear();
                    sim::tick::order_steps::next_order(&mut p, w, &mut r);
                }
            } else {
                sim::tick::order_steps4::wait_order(&mut p, w, &mut r);
            }
        }
        0x10 if alive && p.order.is_some() && p.goals.front().is_some_and(|g| g.kind() == 10) => {
            sim::tick::order_steps4::wait_order(&mut p, w, &mut r);
        }
        // 0xE -> `Gangster_cancel_order` 0x4DBF10 (its own early outs: bit 7, life, no order, return to base)
        0xE => sim::tick::order_steps4::cancel_order(&mut p, w, &mut r),
        _ => {}
    }
    r.store(w, &p);
    w.order_serial = *r.next_order_id;
}

/// The rooftop mode's scroll (0x4A9380 second branch, disassembly 0x4A96C3..0x4A9724) for the followed tile (tx, ty)
/// with signed sub-tile (sx, sy) in a `w` x `h` client: (tx · 20 + sx / 5 − w / 2, ty · 20 + sy / 5 − h / 2), the
/// sub-tile divided by `IDIV` (towards zero), the halves by `CDQ / SUB / SAR` (towards zero).
pub fn roof_scroll(tx: i32, ty: i32, sx: i8, sy: i8, w: i32, h: i32) -> (i32, i32) {
    (tx * crate::rooftop::CELL + i32::from(sx / 5) - w / 2, ty * crate::rooftop::CELL + i32::from(sy / 5) - h / 2)
}

/// The box round the popup's person in the rooftop mode (0x4A9F60, 0x5D0430(rect, colour, 2)): the window's flashing
/// frame colour `+0xDC[+0xD8]` (0xB1 / 0xB6, stepped every 400 ms by the window update 0x7368C0).
const ROOF_BOX: [usize; 2] = [0xB1, 0xB6];

fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

impl PersonPopup {
    /// The rooftop mode's map (0x4A9F60) in the client rectangle `r` (below the status line), following map point
    /// `m` ([`followed`]): the Rooftop view's draw without overlays (roofs of `mediumroofs.tyl`, the business icons, the
    /// people dots and vehicles, the elevated railway; 0x4A9F60 is a copy of those parts of 0x756FE0, its icon and dot
    /// rules not compared one by one), then a 2-pixel box from (px − 4, py − 4) to (px + 4, py + 4) round the person
    /// himself (his tile corner + sub-tile / 5).
    fn draw_roof(&self, f: &mut Frame, art: &Art, s: &Session, m: (i16, i16, i32, i32), r: (i32, i32, i32, i32)) {
        let (tx, ty, mx, my) = m;
        let sub = |u: i32, t: i16| (u - i32::from(t) * 0x60) as i8;
        let (sx, sy) = roof_scroll(i32::from(tx), i32::from(ty), sub(mx, tx), sub(my, ty), r.2, r.3);
        let mut roof = crate::rooftop::Roof::new(&s.world, r);
        (roof.sx, roof.sy) = (sx, sy);
        let now = now_ms();
        roof.draw(f, art, s, crate::plan::Overlays(0), now);
        if let Some((px, py, pmx, pmy)) = map_point(&s.world, self.id) {
            let cell = crate::rooftop::CELL;
            let x = r.0 + i32::from(px) * cell - sx + i32::from(sub(pmx, px) / 5);
            let y = r.1 + i32::from(py) * cell - sy + i32::from(sub(pmy, py) / 5);
            let c = art.rgb[ROOF_BOX[(now / 400 % 2) as usize]];
            f.set_clip(r.0, r.1, r.0 + r.2, r.1 + r.3);
            f.rect(x - 4, y - 4, 8, 8, c);
            f.rect(x - 3, y - 3, 6, 6, c);
        }
    }

    /// Client top-left: frame + (4, 21) and, with the strip, below it. The base draw 0x736FA0 (called first by the
    /// popup's draw 0x4A8D10) sets the drawing origin `+0xBC` to the frame top + title + the strip sprite's height
    /// when `+0x40` is set, and 0x4A8D10 draws the status line and the map from there; the base layout 0x736B90 puts
    /// the client top `+0xAC` there too (d15 round 9, static reading). The 2026-11-25 render-oracle round had
    /// measured its popup with the map at the title bar's bottom: that harness popup drew no strip buttons (the
    /// strip was not in effect there), so its measurement does not describe a popup opened by `Popups_add_person`.
    /// With the client at the title bar's bottom the status line and the map covered the strip's buttons (player
    /// report: no Cancel Order or Wait / Continue button visible).
    pub fn client(&self) -> (i32, i32) {
        (self.place.x + winframe::LEFT, self.place.y + winframe::TOP + strip_h())
    }

    /// The client height (slot 0x6C = 0x737E30: the client height `+0x5C` minus the strip sprite's height when
    /// `+0x40` is set); the scroll 0x4A9380 centres on it.
    fn content_h(&self) -> i32 {
        self.place.h - strip_h()
    }

    fn strip_states(&self) -> [u8; 3] {
        self.states
    }

    /// The close box (zone 400 of 0x735820, as the building window's): below the top edge (height of `Sprites.spr`
    /// frame 7), above the client, 0x19 wide from the left border.
    pub fn close_box(&self, art: &Art) -> (i32, i32, i32, i32) {
        let edge = art.sprites.get(7).map_or(4, |sp| i32::from(sp.h));
        (self.place.x + winframe::LEFT, self.place.y + edge, 0x19, winframe::TOP - edge)
    }

    /// Frame top-left, client size and limits (windrag.rs).
    pub fn geom(&self) -> crate::windrag::Geom {
        crate::windrag::Geom { x: self.place.x, y: self.place.y, w: self.place.w, h: self.place.h, lim: self.lim }
    }

    /// After a drag / resize step (slot 9): the new place.
    pub fn set_geom(&mut self, g: crate::windrag::Geom) {
        self.lim = g.lim;
        self.place = Place { x: g.x, y: g.y, w: g.w, h: g.h };
    }

    /// The base hit test with the strip (0x735820) at (fx, fy): zones 100..0x68 are the strip's buttons.
    fn strip_zone(&self, art: &Art, fx: i32, fy: i32) -> Option<u32> {
        if !strip_on() {
            return None;
        }
        let g = self.geom();
        let z = crate::windrag::hit_test_strip((g.x, g.y, g.w, g.h), crate::windrag::Borders::of(art), STYLE, strip_size(art), fx, fy);
        (100..0x69).contains(&z).then_some(z)
    }

    /// `PersonPopup_hit_test` 0x4A90F0: the base 0x735820 (with the strip when shown); a strip button whose state
    /// is 2 gives 0xB (also every one while 0x5C5FD0, "the week has run 5 s", is false: taken as true here).
    fn hit(&self, art: &Art, fx: i32, fy: i32) -> u32 {
        let g = self.geom();
        let b = crate::windrag::Borders::of(art);
        if !strip_on() {
            return g.hit(b, STYLE, fx, fy);
        }
        let z = crate::windrag::hit_test_strip((g.x, g.y, g.w, g.h), b, STYLE, strip_size(art), fx, fy);
        let st = self.strip_states();
        match z {
            0x66..=0x68 if st[(z - 0x66) as usize] == 2 => 0xB,
            _ => z,
        }
    }

    fn frame_rect(&self, art: &Art) -> (i32, i32, i32, i32) {
        let (x0, y0, x1, y1) = self.place.frame_rect(Dims::from_sprites(&art.sprites, &art.icons));
        (x0, y0, x1 - x0, y1 - y0)
    }

    /// The status line height (`+0x174`): one line of the tooltip font (0x6A3260 of the font at `[0x7C003C] +
    /// 0x10`, `TooltipFont.spr`) for own hoods 0x1B..0x1F, else 0.
    fn status_h(&self, art: &Art, s: &Session) -> i32 {
        if own(s, self.id, 0x1B) {
            crate::msgbox::line_height(status_font(art))
        } else {
            0
        }
    }

    /// Draws the popup (0x4A8D10): frame and title, status line, the followed street view, the flip icon and the
    /// abilities panel.
    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session, st: &Street) {
        self.states = strip_states(s, self.id);
        let (fx, fy) = (self.place.x, self.place.y);
        let (cw, ch) = (self.place.w, self.content_h());
        let (cx, cy) = self.client();
        f.fill(cx, cy, cw, ch, 0);
        if art.sprites.len() > 0x12 {
            winframe::draw(f, &art.rgb, &art.sprites, fx, fy, cw, self.place.h, STYLE);
        }
        if strip_on() {
            // 0x736FA0's strip, then 0x4A8D10's buttons: Change View lit (0x65) while the view is the street one
            // (`+0x14C` = 0), Cancel disabled (0x6B), Wait disabled (0x6C) / lit (0x67), Get out disabled (0x6D)
            winframe::draw_strip(f, &art.rgb, &art.icons, STRIP, fx, fy, cw, None);
            let st = self.strip_states();
            let mut lit: Vec<u32> = (!self.roof).then_some(0x65).into_iter().collect();
            lit.extend((st[0] == 2).then_some(0x6B));
            lit.extend(match st[1] {
                2 => Some(0x6C),
                1 => Some(0x67),
                _ => None,
            });
            lit.extend((st[2] == 2).then_some(0x6D));
            let saved = f.clip;
            f.clip = (saved.0, saved.1, saved.2.min(cx + cw), saved.3);
            for p in lit {
                if let Some((fr, slot)) = winframe::strip_button(STRIP, p) {
                    if let Some(sp) = art.icons.get(fr) {
                        f.sprite(&art.rgb, sp, fx + winframe::LEFT + 24 * slot, fy + winframe::TOP);
                    }
                }
            }
            f.clip = saved;
        }
        // Title (0x736FA0): centred between x + width(corner) - 0x29 and x + 4 + client w, in palette colour 0xFF
        // (0x4A97F0 -> `Window_set_title` 0x7389C0(text, 0xFF, 0); light in the owner's picture of the original).
        let t = title(s, self.id);
        winframe::draw_title(f, art, fx, fy, cw, STYLE, &t, 0xFF, 0);
        f.set_clip(cx, cy, cx + cw, cy + ch);
        // Status line (0x4AB250).
        let sh = self.status_h(art, s);
        if sh > 0 {
            let text = status_text(s, &st.map.map, self.id);
            f.fill(cx, cy, cw, sh, art.rgb[STATUS_FILL]);
            let font = status_font(art);
            let w = Frame::ctext_width(font, &text);
            let x = if w < cw { (cw - w) >> 1 } else { 0 };
            f.ctext(font, art.rgb[STATUS_INK], cx + x, cy, &text);
        }
        // The rooftop mode (`+0x14C`): 0x4A9380's second branch, then 0x4A9F60.
        if self.roof {
            if let Some(m) = followed(&s.world, self.id) {
                self.draw_roof(f, art, s, m, (cx, cy + sh, cw, ch));
                f.set_clip(cx, cy, cx + cw, cy + ch);
            }
        }
        // The map (0x4A9380 + StreetDraw_region with the full client size from (cx, cy + status)).
        else if let Some((tx, ty, mx, my)) = followed(&s.world, self.id) {
            self.flip = flip_for(&st.map.map, i32::from(tx), i32::from(ty), self.flip);
            let (sx, sy) = scroll(mx, my, cw, ch, self.flip);
            if self.canvas.w != cw || self.canvas.h != ch {
                self.canvas = Canvas::new(cw, ch);
            }
            let view = StreetView { sx, sy, w: cw, h: ch, flip: self.flip };
            let opts = st.opts_for(s, &view, false);
            draw(&mut self.canvas, &st.art, &s.world, &st.map, &view, &opts);
            let c = &self.canvas;
            // Fan, more than four gangs (run 82 aa): the street palette with the colours of slots 4..7
            let pal = st.art.palette(&art.rgb, opts.fan_colours.is_some());
            for yy in 0..c.h {
                for xx in 0..c.w {
                    let v = c.px[(yy * c.w + xx) as usize];
                    let (px, py) = (cx + xx, cy + sh + yy);
                    if px >= f.clip.0 && py >= f.clip.1 && px < f.clip.2 && py < f.clip.3 {
                        f.px[(py * f.w + px) as usize] = pal[usize::from(v)];
                        f.cover((py * f.w + px) as usize);
                    }
                }
            }
            if self.flip {
                if let Some(sp) = art.icons.get(FLIP_ICON) {
                    f.sprite(&art.rgb, sp, cx + cw - i32::from(sp.w) - 10, cy + sh + 5);
                }
            }
        }
        // Abilities panel (0x4AB480 sizes, 0x4AB670 draws) at client + (2, 2), in the tooltip object's font as the
        // status line (both load `[0x7C003C]`, 0x4AB4D2 / 0x4AB676): its glyphs 0x8E / 0x8D are the whole and half
        // stars (TextFont.spr has a 1-pixel dot and a shield there; owner play-test 3 P10, run 66 c).
        if self.stats {
            let rows = stats_rows(s, self.id);
            if !rows.is_empty() {
                let font = status_font(art);
                let lh = crate::msgbox::line_height(font);
                let ink = art.rgb[STATS_INK];
                let lw = rows.iter().map(|(l, _)| Frame::ctext_width(font, l)).max().unwrap_or(0);
                let col = lw + Frame::ctext_width(font, " ");
                let five: String = std::iter::repeat_n(STAR, 5).collect();
                let (pw, ph) = (col + 6 + Frame::ctext_width(font, &five), lh * rows.len() as i32 + 6);
                let (px, py) = (cx + 2, cy + sh + 2);
                f.fill(px, py, pw, ph, art.rgb[STATS_EDGE]);
                f.fill(px + 2, py + 2, pw - 4, ph - 4, art.rgb[STATS_FILL]);
                for (i, (label, stars)) in rows.iter().enumerate() {
                    let y = py + 3 + lh * i as i32;
                    f.ctext(font, ink, px + 3, y, label);
                    f.ctext(font, ink, px + col + 3, y, stars);
                }
            }
        }
        f.reset_clip();
    }
}

/// 0x4A91C0's tag: a hood 0x1B..0x1F of another gang that the computer plays (single player: gangs 0..3 other
/// than the player's; `GangIsAi` 0x46C4B0 = players byte `+0x5FC + g`, written only for g 0..3 by 0x46AB20 /
/// Net_lobby_setup / SetAiGang (run 49 f2: no writer of `+0x5FD..+0x60B` by displacement), so the hire gang 0xF
/// is never AI) gets `+0x84 | 0x800000`. Fan, more than four gangs (run 82 am): the computer's gangs 4..7 too (every
/// gang but the player's is the computer's; with up to four gangs the bound stays the original's 4).
pub fn tag(w: &mut World, id: ObjId, player_gang: u8) {
    let g = (f84(w, id) & 0x1F) as u8;
    let gangs = w.gang_bytes().max(sim::gang_slots::ORIGINAL_GANGS);
    if (0x1B..=0x1F).contains(&kind(w, id)) && g != player_gang && usize::from(g) < gangs {
        if let Some(hb) = sim::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
            hb.flags |= 0x80_0000;
        }
    }
}

/// 0x4A8C90's untag: `+0x84 &= ~0x800000` on a hood class (0x1A..0x1F, `Person_is_hood_class`).
pub fn untag(w: &mut World, id: ObjId) {
    if !w.is_removed(id) && (0x1A..=0x1F).contains(&kind(w, id)) {
        if let Some(hb) = sim::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
            hb.flags &= !0x80_0000;
        }
    }
}

/// The person a popup shows after 0x4A8D10's first step: a person (class byte `+0x0A` > 0xF) in life state 3
/// (`+0x24 & 0x38000000` = 0x18000000: replaced by a new object with his id, e.g. a hood made gangster when his
/// gangster dies, or a promoted / demoted hood) is looked up by his id `+0x40` (`Game_object_by_id` 0x664E30);
/// `None` = not found, the popup closes. A person the port has removed (its memory freed in the original) is
/// looked up the same way. Any other person (alive, dead in state 2) stays.
pub fn follow(w: &World, id: ObjId) -> Option<ObjId> {
    let replaced = kind(w, id) > 0xF && w.obj(id).data.life_state() == Some(sim::lifecycle::STATE_REPLACED);
    if !replaced && !w.is_removed(id) {
        return Some(id);
    }
    w.obj(id).game_id.and_then(|g| w.lookup_live(g)).filter(|&n| !w.is_removed(n))
}

/// The duplicate test of 0x752820: the same game id `+0x40` (the same object when there is none).
fn same_person(w: &World, a: ObjId, b: ObjId) -> bool {
    a == b || matches!((w.obj(a).game_id, w.obj(b).game_id), (Some(x), Some(y)) if x == y)
}

impl Popups {
    /// `Popups_close_all` (toolbar the clear-tagged-windows action, zone 0x6B): every popup closes (0x4A8C90 each).
    pub fn close_all(&mut self, w: &mut World) {
        for p in std::mem::take(&mut self.list) {
            untag(w, p.id);
        }
    }

    /// `Popups_add_person` 0x752820: no second popup for the same person; a free place (popups.rs, walking these
    /// popups then `others`, the location popups), else the popup opened first is reused for him (its slot moves to the
    /// end). With [`MAX`] open there is none for him.
    /// Returns whether a popup now shows him (only printed headless; the original returns 1 for a new popup and 0
    /// on the reuse path and when refused, and none of its callers reads it: 0x708497 x2, `UI_enter_city`
    /// 0x738C50 x4 in self-running mode `[0x7C0084]`, Tagged Characters 0x68E7C0; run 76 c).
    /// The person is tagged ([`tag`]); a reused popup does not untag its old person (run 49 f2: the
    /// reuse path 0x752B2B rotates the list and calls 0x4A91C0, which overwrites the popup's person `+0x148`).
    pub fn open(&mut self, art: &Art, s: &mut Session, id: ObjId, others: &[Place], screen: (i32, i32)) -> bool {
        // 0x752820 compares the game ids `+0x40` (of the slot's person `+0x10`), not the objects: a person replaced
        // by a new object with his id (a hood made gangster or lieutenant: vt `+8`, state 3) still has his popup
        // (owner report 2026-11-16, run 75 a)
        if self.list.iter().any(|p| same_person(&s.world, p.id, id)) {
            return false;
        }
        if kind(&s.world, id) <= 0xE || s.world.is_removed(id) {
            return false;
        }
        let d = Dims::from_sprites(&art.sprites, &art.icons);
        // with ten open 0x752B1F tests a local that only the search for a place sets. It was never 0 after a click on
        // the street (42 of 42 in the original) or on a row of Tagged Characters (11 of 11), so nothing opens
        if self.list.len() >= MAX {
            return false;
        }
        self.opened += 1;
        let open: Vec<Option<Place>> = self.places().into_iter().chain(others.iter().copied()).map(Some).collect();
        if let Some(place) = popups::place(Kind::Person, &open, screen, d) {
            let lim = crate::windrag::Limits::new(place.w, place.h, screen);
            self.list.push(PersonPopup { id, place, flip: false, roof: false, stats: false, canvas: Canvas::new(place.w, place.h), lim, states: [2; 3], born: self.opened });
            let gang = player_gang(s) as u8;
            tag(&mut s.world, id, gang);
            return true;
        }
        let Some(oldest) = (0..self.list.len()).min_by_key(|&i| self.list[i].born) else { return false };
        let mut p = self.list.remove(oldest);
        p.born = self.opened;
        // the rooftop mode `+0x14C` stays (written only by the ctor 0x4A89E0 and the toggle 0x4A97F0; run 72 e)
        (p.id, p.flip, p.stats) = (id, false, false);
        self.list.push(p);
        let gang = player_gang(s) as u8;
        tag(&mut s.world, id, gang);
        true
    }

    /// The first step of every popup's draw 0x4A8D10 ([`follow`]): a replaced person's popup moves to the object
    /// that now has his id; a popup whose person is no longer found closes (`+0x148` = NULL first, so the close
    /// 0x4A8C90 untags nobody; event 1 to the popup manager, whose 0x753000 calls `Popups_forget`).
    pub fn prune(&mut self, w: &World) {
        self.list.retain_mut(|p| match follow(w, p.id) {
            Some(n) => {
                p.id = n;
                true
            }
            None => false,
        });
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session, st: &Street) {
        self.prune(&s.world);
        for p in &mut self.list {
            p.draw(f, art, s, st);
        }
    }

    /// The zone of `Window_hit_test` 0x735820 (0x4A90F0) on the front popup under (fx, fy), for the cursor
    /// (cursor.rs: 0x4A91A0 is 0x735F80 unless `+0x160`) and the drags: None off every popup.
    pub fn zone(&self, art: &Art, fx: i32, fy: i32) -> Option<(usize, u32)> {
        self.list.iter().enumerate().rev().find_map(|(i, p)| match p.hit(art, fx, fy) {
            0 => None,
            z => Some((i, z)),
        })
    }

    /// The tooltip 0x4A90F0 requests for the front popup's strip under (fx, fy): zone − 0x25 (Center 0x3F ..
    /// Get out of Vehicle 0x43) at the strip position.
    pub fn tooltip(&self, art: &Art, fx: i32, fy: i32) -> Option<(u16, (i32, i32))> {
        let p = self.list.iter().rev().find(|p| p.hit(art, fx, fy) != 0)?;
        let z = p.strip_zone(art, fx, fy)?;
        let g = p.geom();
        Some(((z - 0x25) as u16, crate::windrag::strip_tip_pos(g.x, g.y, crate::windrag::Borders::of(art), strip_size(art).1, z)))
    }

    /// A popup is under (fx, fy) (it is then the hovered window, not the view below).
    pub fn covers(&self, art: &Art, fx: i32, fy: i32) -> bool {
        self.at(art, fx, fy).is_some()
    }

    /// The front-most popup under (fx, fy).
    fn at(&self, art: &Art, fx: i32, fy: i32) -> Option<usize> {
        self.list.iter().rposition(|p| {
            let (x, y, w, h) = p.frame_rect(art);
            fx >= x && fy >= y && fx < x + w && fy < y + h
        })
    }

    /// The popup under a press comes to the front (`Window_update`, either button); its place in the list.
    fn raise(&mut self, art: &Art, fx: i32, fy: i32) -> Option<usize> {
        let i = self.at(art, fx, fy)?;
        Some(self.to_front(i))
    }

    /// Where the popups are, in the order they opened.
    pub fn places(&self) -> Vec<Place> {
        let mut l: Vec<_> = self.list.iter().collect();
        l.sort_by_key(|p| p.born);
        l.iter().map(|p| p.place).collect()
    }

    /// Brings popup `i` to the front; its new place in the list.
    pub fn to_front(&mut self, i: usize) -> usize {
        self.list[i..].rotate_left(1);
        self.list.len() - 1
    }

    /// A left press: the close box closes the popup; a double click on the client centres the main view on the
    /// followed person (0x4A9B2C: zone 9 with `DAT_007B3B78`), a single one does nothing there.
    pub fn click(&mut self, art: &Art, s: &mut Session, fx: i32, fy: i32, double: bool) -> Hit {
        let Some(i) = self.raise(art, fx, fy) else { return Hit::Miss };
        let p = &self.list[i];
        let (bx, by, bw, bh) = p.close_box(art);
        if fx >= bx && fy >= by && fx < bx + bw && fy < by + bh {
            let p = self.list.remove(i);
            untag(&mut s.world, p.id);
            return Hit::Closed;
        }
        // the strip (0x4A97F0 on the press): Center = the client's double click; Change View toggles the rooftop
        // mode `+0x14C`; Cancel Order, Wait / Continue and Get out of Vehicle send their order messages 0xE / 0xF /
        // 0x10 to the leader `+0x158` ([`order_message`])
        if let Some(z) = p.strip_zone(art, fx, fy).filter(|_| p.hit(art, fx, fy) != 0xB) {
            if let (0x66..=0x68, Some(l)) = (z, leader(&s.world, p.id)) {
                order_message(s, l, (z - 0x66) as u8 + 0xE);
                return Hit::Inside;
            }
            if z == 0x65 {
                self.list[i].roof = !self.list[i].roof;
                return Hit::Inside;
            }
            if z == 100 {
                if let Some((tx, ty, _, _)) = followed(&s.world, p.id) {
                    let (_, _, mx, my) = map_point(&s.world, p.id).unwrap_or((tx, ty, i32::from(tx) * 0x60, i32::from(ty) * 0x60));
                    return Hit::Centre(mx, my);
                }
            }
            return Hit::Inside;
        }
        let (cx, cy) = p.client();
        if double && fx >= cx && fy >= cy && fx < cx + p.place.w && fy < cy + p.content_h() {
            if let Some((tx, ty, _, _)) = followed(&s.world, p.id) {
                // vt +0x74 of the front window with tile · 0x60 + sub (0x4A97F0).
                let (_, _, mx, my) = map_point(&s.world, p.id).unwrap_or((tx, ty, i32::from(tx) * 0x60, i32::from(ty) * 0x60));
                return Hit::Centre(mx, my);
            }
        }
        Hit::Inside
    }

    /// A right press: on a client (zone 9) it toggles the abilities panel (only people that have one).
    pub fn right_click(&mut self, art: &Art, s: &Session, fx: i32, fy: i32) -> bool {
        let Some(i) = self.raise(art, fx, fy) else { return false };
        let p = &mut self.list[i];
        let (cx, cy) = p.client();
        if fx >= cx && fy >= cy && fx < cx + p.place.w && fy < cy + p.content_h() && (p.stats || !stats_rows(s, p.id).is_empty()) {
            p.stats = !p.stats;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(Vec<(i32, i32)>);
    impl PlaceMap for Flat {
        fn blocks(&self) -> (i32, i32) {
            (40, 32)
        }
        fn tile_kind(&self, x: i32, y: i32) -> Option<i8> {
            Some(i8::from(self.0.contains(&(x, y))))
        }
        fn land_value(&self, _: i32, _: i32) -> u8 {
            0
        }
        fn street_door(&self, _: i32, _: i32, _: &mut sim::rng::GameRng) -> bool {
            false
        }
    }

    /// A HUD control must not send a disabled message. When a real order exists, the HUD
    /// button and the original popup message must serialize the same resulting world.
    #[cfg(feature = "mods")]
    #[test]
    fn hud_control_revalidates_and_uses_the_original_message() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(mut hud) = Session::load(&g, "Week 11.011") else { return };
        let gang = player_gang(&hud);
        let Some(id) = (0..hud.world.objects.len()).map(|n| ObjId(n as u32))
            .filter(|&id| !hud.world.is_removed(id) && (0x1C..=0x1F).contains(&kind(&hud.world, id))
                && f84(&hud.world, id) & 0x1F == gang && hud.world.obj(id).data.life_state() == Some(0))
            .max_by_key(|&id| strip_states(&hud, id).iter().filter(|&&state| state != 2).count()) else { return };
        let original = crate::save_out::file_bytes(&mut hud).unwrap();
        assert!(!press_hud_control(&mut hud, id, 3), "out of range");
        assert_eq!(crate::save_out::file_bytes(&mut hud).unwrap(), original);
        if let Some(button) = (0..3u8).find(|&i| strip_states(&hud, id)[i as usize] == 2) {
            assert!(!press_hud_control(&mut hud, id, button));
            assert_eq!(crate::save_out::file_bytes(&mut hud).unwrap(), original, "disabled buttons are inert");
        }
        if let Some(button) = (0..3u8).find(|&i| strip_states(&hud, id)[i as usize] != 2) {
            let mut popup = Session::load(&g, "Week 11.011").unwrap();
            let l = leader(&popup.world, id).unwrap();
            order_message(&mut popup, l, button + 0xE);
            assert!(press_hud_control(&mut hud, id, button));
            assert_eq!(crate::save_out::file_bytes(&mut hud).unwrap(), crate::save_out::file_bytes(&mut popup).unwrap());
        }
    }

    /// Player report (d15 round 9): the hood window showed no Cancel Order or Wait / Continue button because the
    /// status line and the map were drawn over the button strip. The base draw 0x736FA0 starts the client below the
    /// strip (`+0xBC`) and 0x737E30 gives the client height minus the strip, so: the strip's lit Change View face is
    /// still on screen after the popup's draw, and the status line starts right below the strip. Runs on any install
    /// save or scenario with one of the player's hoods on the map; skips without an install.
    #[test]
    fn strip_stays_visible_above_the_status_line() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(name) = ["Week 11.011", "Scene1.dat", "Tutorial1.dat"].into_iter().find(|n| crate::testdata::has(&g, n)) else {
            let _ = crate::testdata::absent("no saved game or scenario in the install");
            return;
        };
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, name) else { return };
        let st = Street::new(&g, &s, 800, 575).unwrap();
        let w = &s.world;
        let gang = player_gang(&s);
        let Some(id) = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .find(|&id| !w.is_removed(id) && (0x1C..=0x1F).contains(&kind(w, id)) && w.obj(id).data.life_state() == Some(0) && f84(w, id) & 0x1F == gang && f84(w, id) & 0x80 == 0 && map_point(w, id).is_some())
        else {
            let _ = crate::testdata::absent("no hood of the player's gang on the map");
            return;
        };
        set_strip(true);
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, id, &[], (800, 600)));
        let mut f = Frame::new(800, 600);
        pp.draw(&mut f, &art, &s, &st);
        let p = &pp.list[0];
        let (fx, fy) = (p.place.x, p.place.y);
        let (_, sh) = strip_size(&art);
        assert_eq!(p.client(), (fx + winframe::LEFT, fy + winframe::TOP + sh), "the client starts below the strip");
        assert_eq!(p.content_h(), p.place.h - sh);
        // the lit Change View face (street mode) is still there after the status line and the map were drawn
        let lit = winframe::strip_button(STRIP, 0x65).unwrap();
        let sp = &art.icons[lit.0];
        let mut only = Frame::new(800, 600);
        let (bx, by) = (fx + winframe::LEFT + 24 * lit.1, fy + winframe::TOP);
        only.sprite(&art.rgb, sp, bx, by);
        let (mut drawn, mut kept) = (0, 0);
        for y in by..by + i32::from(sp.h) {
            for x in bx..bx + i32::from(sp.w) {
                let v = only.px[(y * 800 + x) as usize];
                if v != 0 {
                    drawn += 1;
                    kept += usize::from(f.px[(y * 800 + x) as usize] == v);
                }
            }
        }
        assert!(drawn > 0 && kept * 10 >= drawn * 9, "Change View face: {kept} of {drawn} pixels on screen");
        // the status line (own hood) fills the client's first row, below the strip
        let (cx, cy) = p.client();
        let fill = (cx..cx + p.place.w).filter(|&x| f.px[(cy * 800 + x) as usize] == art.rgb[STATUS_FILL]).count();
        assert!(fill * 2 > p.place.w as usize, "status line fill in the client's first row: {fill}");
        eprintln!("{name}: Change View face {kept} of {drawn} pixels kept, status fill {fill}");
    }

    /// 0x4A9380's flip rule and scroll.
    #[test]
    fn flip_and_scroll() {
        assert!(flip_for(&Flat(vec![(9, 10)]), 10, 10, false));
        assert!(!flip_for(&Flat(vec![(11, 10)]), 10, 10, true));
        // y + 1 is checked after x + 1: the later one wins
        assert!(flip_for(&Flat(vec![(11, 10), (10, 11)]), 10, 10, false));
        // distance 2 only when nothing is next to him
        assert!(flip_for(&Flat(vec![(8, 10)]), 10, 10, false));
        assert!(!flip_for(&Flat(vec![(11, 10), (8, 10)]), 10, 10, false));
        assert!(flip_for(&Flat(vec![]), 10, 10, true));
        assert_eq!(scroll(1000, 2000, 124, 155, false), (3000 - 62, 500 - 77 - 0x60));
        assert_eq!(scroll(1001, 2000, 124, 155, true), ((3001 + 62) & !1, (999 / 2) + 77 + 0xC0));
        assert_eq!(scroll(2000, 1001, 124, 155, false).1, -999 / 2 - 77 - 0x60);
    }

    /// `Week 25.011`: the set-up order's record name 0x68E6D0 (route head `+0x48` kind, `+0x49` type): kind 2 an
    /// illegal record, 3 a legal record by type, 6 / 7 / 8 / 10 after the group firsts, other kinds empty.
    #[test]
    fn setup_record_names() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let w = &s.world;
        let (legal, illegal) = (&w.tables.economics.businesses, &w.tables.illegal_economics);
        let first = |slot: usize| w.game.economy.group_first[slot] as usize;
        assert_eq!(setup_name(w, 2, 1), illegal[1].name);
        assert_eq!(setup_name(w, 3, 2), legal[2].name);
        assert_eq!(setup_name(w, 6, 0), legal[first(3)].name);
        assert_eq!(setup_name(w, 7, 1), legal[first(5) + 1].name);
        assert_eq!(setup_name(w, 8, 0), legal[first(6)].name);
        assert_eq!(setup_name(w, 10, 0), legal[first(4)].name);
        for k in [0, 1, 4, 5, 9, 11] {
            assert_eq!(setup_name(w, k, 0), "");
        }
        eprintln!("{:?}", [2u8, 3, 6, 7, 8, 10].map(|k| setup_name(w, k, 0)));
    }

    /// Headless render on `Week 25.011`: a popup for one of the player's lieutenants at the first place (4, 47)
    /// with client 124 x 155, frame pieces, title pixels, the status line in 0xFB / 0x88, a non-empty map; the
    /// right click shows the abilities panel; a second person goes right of the first; the client click centres,
    /// the close box closes. Writes `person_popup.png` to the temp dir.
    #[test]
    fn render_lieutenant_popup() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let st = Street::new(&g, &s, 800, 575).unwrap();
        let w = &s.world;
        let gang = player_gang(&s);
        let mut lts: Vec<ObjId> = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && kind(w, id) == 0x1C && w.obj(id).data.life_state() == Some(0) && f84(w, id) & 0x1F == gang && f84(w, id) & 0x80 == 0 && map_point(w, id).is_some())
            .collect();
        lts.sort_by_key(|id| id.index());
        let Some(&lt) = lts.first() else { panic!("no lieutenant on the map") };
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, lt, &[], (800, 600)));
        assert!(!pp.open(&art, &mut s, lt, &[], (800, 600)), "one popup per person");
        let p = &pp.list[0];
        assert_eq!((p.place.x, p.place.y, p.place.w, p.place.h), (4, 47, 124, 47 + 0x4C + i32::from(art.icons[4].h)));
        let mut f = Frame::new(800, 600);
        pp.list[0].stats = false;
        pp.draw(&mut f, &art, &s, &st);
        let px = |f: &Frame, x: i32, y: i32| f.px[(y * f.w + x) as usize];
        let (cx, cy) = pp.list[0].client();
        // owner report 2026-11-13 Q2: the button strip (24 high) between the title bar and the status line
        assert_eq!((cx, cy), (8, 68 + 24));
        let icons = &art.icons[STRIP - 1];
        assert_eq!((icons.w, icons.h), (128, 24));
        let mut strip: Vec<u32> = (8..8 + 124).flat_map(|x| (68..92).map(move |y| (x, y))).map(|(x, y)| px(&f, x, y)).collect();
        strip.sort_unstable();
        strip.dedup();
        assert!(strip.len() > 12, "strip colours {}", strip.len());
        // Change View lit (0x65, street mode) and the three order buttons as 0x4A9DA0 gives them for this leader
        let lit = winframe::strip_button(STRIP, 0x65).unwrap();
        let sp = &art.icons[lit.0];
        let mut fl = Frame::new(800, 600);
        fl.sprite(&art.rgb, sp, 8 + 24 * lit.1, 68);
        let same = (0..i32::from(sp.w)).flat_map(|x| (0..i32::from(sp.h)).map(move |y| (x, y))).filter(|&(x, y)| {
            let (gx, gy) = (8 + 24 * lit.1 + x, 68 + y);
            fl.px[(gy * 800 + gx) as usize] != 0 && fl.px[(gy * 800 + gx) as usize] == px(&f, gx, gy)
        }).count();
        assert!(same > 200, "Change View lit pixels {same}");
        assert_eq!(pp.list[0].states, strip_states(&s, lt));
        // frame pieces left of the client, nothing right of the frame
        assert_ne!(px(&f, 5, 120), 0);
        assert_eq!(px(&f, 4 + 132 + 2, 120), 0);
        // the title: glyph pixels in the title bar
        let title_px = (4 + 27..4 + 128).flat_map(|x| (47..68).map(move |y| (x, y))).filter(|&(x, y)| px(&f, x, y) == art.rgb[0xFF]).count();
        assert!(title_px > 20, "title pixels {title_px} (palette colour 0xFF)");
        // the status line
        let lh = crate::msgbox::line_height(&art.font);
        let line: Vec<u32> = (cx..cx + 124).flat_map(|x| (cy..cy + lh).map(move |y| (x, y))).map(|(x, y)| px(&f, x, y)).collect();
        assert!(line.iter().filter(|&&c| c == art.rgb[STATUS_FILL]).count() > 500);
        assert!(line.iter().filter(|&&c| c == art.rgb[STATUS_INK]).count() > 20, "status text: {}", status_text(&s, &st.map.map, lt));
        // the map below it is drawn (more than a few distinct colours)
        let mut cols: Vec<u32> = (cx..cx + 124).flat_map(|x| (cy + lh..cy + 155 - 24).map(move |y| (x, y))).map(|(x, y)| px(&f, x, y)).collect();
        cols.sort_unstable();
        cols.dedup();
        assert!(cols.len() > 8, "map colours {}", cols.len());
        // right click on the client: the abilities panel (11 rows for a lieutenant)
        let _ = std::fs::write(std::env::temp_dir().join("person_popup_plain.png"), platform::png::encode(&f.px, 800, 600));
        assert_eq!(stats_rows(&s, lt).len(), 11);
        assert!(pp.right_click(&art, &s, cx + 60, cy + 80));
        assert!(pp.list[0].stats);
        let mut f2 = Frame::new(800, 600);
        pp.draw(&mut f2, &art, &s, &st);
        assert_eq!(px(&f2, cx + 2, cy + lh + 2), art.rgb[STATS_EDGE]);
        assert_eq!(px(&f2, cx + 4, cy + lh + 4), art.rgb[STATS_FILL]);
        // owner play-test 3 P10 (run 66 c): the stars are the tooltip font's glyphs 0x8E / 0x8D (TextFont.spr has a
        // 1-pixel dot at 0x8E): the Intelligence row's star column has real star pixels
        let star = &status_font(&art)[usize::from(STAR as u8)];
        assert!(star.w >= 5 && star.h >= 5);
        let font = status_font(&art);
        let col = stats_rows(&s, lt).iter().map(|(l, _)| Frame::ctext_width(font, l)).max().unwrap() + Frame::ctext_width(font, " ");
        let ink = (cx + 2 + col + 3..cx + 2 + col + 3 + 12).flat_map(|x| (cy + lh + 5..cy + lh + 5 + crate::msgbox::line_height(font)).map(move |y| (x, y))).filter(|&(x, y)| px(&f2, x, y) == art.rgb[STATS_INK]).count();
        assert!(ink >= 8, "star pixels {ink}");
        let _ = std::fs::write(std::env::temp_dir().join("person_popup.png"), platform::png::encode(&f2.px, 800, 600));
        // a second person goes right of the first (popups.rs walk)
        if let Some(&other) = lts.get(1) {
            assert!(pp.open(&art, &mut s, other, &[], (800, 600)));
            // its frame starts one pixel past the first one's, rounded down to a multiple of 4
            assert_eq!((pp.list[1].place.x, pp.list[1].place.w), (4 + 132, 120));
        }
        // the client centres, the close box closes
        assert!(matches!(pp.click(&art, &mut s, cx + 60, cy + 80, true), Hit::Centre(..)));
        assert_eq!(pp.click(&art, &mut s, cx + 60, cy + 80, false), Hit::Inside);
        let (bx, by, _, _) = pp.list[0].close_box(&art);
        assert_eq!(pp.click(&art, &mut s, bx + 2, by + 2, false), Hit::Closed);
        assert_eq!(pp.list.len(), lts.len().min(2) - 1);
        assert_eq!(pp.click(&art, &mut s, 700, 500, false), Hit::Miss);
        // the tag bit: an own lieutenant is not tagged, a rival hood is while his popup is open (0x4A91C0 /
        // 0x4A8C90 / Popups_close_all)
        assert_eq!(f84(&s.world, lt) & 0x80_0000, 0);
        let w = &s.world;
        let rival = (0..w.objects.len()).map(|i| ObjId(i as u32)).find(|&id| {
            !w.is_removed(id) && (0x1B..=0x1F).contains(&kind(w, id)) && f84(w, id) & 0x1F != gang && f84(w, id) & 0x1F < 4 && f84(w, id) & 0x80_0000 == 0
        });
        let rival = rival.expect("a rival hood");
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, rival, &[], (800, 600)));
        assert_ne!(f84(&s.world, rival) & 0x80_0000, 0);
        pp.close_all(&mut s.world);
        assert!(pp.list.is_empty());
        assert_eq!(f84(&s.world, rival) & 0x80_0000, 0);
        // owner play-test 3 P14 (run 66 c): the week's end closes every person popup before the weekly turn
        // (`Week_end` 0x65FA00 -> `Popups_close_all` 0x753150), untagging the rival again
        assert!(pp.open(&art, &mut s, rival, &[], (800, 600)));
        assert!(pp.open(&art, &mut s, lt, &[], (800, 600)));
        s.skip_to_week_end();
        let mut tagged_at_turn = None;
        let mut ended = false;
        for _ in 0..10 {
            if s.tick_with(|w| {
                pp.close_all(w);
                tagged_at_turn = Some(f84(w, rival) & 0x80_0000);
            }) {
                ended = true;
                break;
            }
            assert_eq!(pp.list.len(), 2);
        }
        assert!(ended);
        assert!(pp.list.is_empty());
        assert_eq!(tagged_at_turn, Some(0));
    }
    /// Run 72 e, the rooftop mode's details: 0x4A9F60 (as 0x756FE0) draws the people, vehicles and elevated
    /// trains only while the end-of-week flag game `+0x16E8` is clear; and only the ctor 0x4A89E0 and the Change View
    /// toggle 0x4A97F0 write `+0x14C` (FieldUses), so a popup reused for another person (0x752820's reuse path ->
    /// 0x4A91C0) keeps its rooftop mode.
    #[test]
    fn rooftop_week_over_and_reuse() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        // a 400 x 300 Rooftop client over the middle of the city, drawn while the week runs and after its end
        let mut roof = crate::rooftop::Roof::new(&s.world, (0, 0, 400, 300));
        (roof.sx, roof.sy) = (60 * crate::rooftop::CELL, 30 * crate::rooftop::CELL);
        let draw = |s: &Session| {
            let mut f = Frame::new(400, 300);
            roof.draw(&mut f, &art, s, crate::plan::Overlays(0), 0);
            f.px
        };
        let running = draw(&s);
        s.tick.clock.end_of_week = true;
        assert!(crate::rooftop::week_over(&s));
        let over = draw(&s);
        s.tick.clock.end_of_week = false;
        let differ = running.iter().zip(&over).filter(|(a, b)| a != b).count();
        assert!(differ > 50, "people / vehicles drawn while the week runs, not after it: {differ} pixels");
        assert_eq!(draw(&s), running);
        // reuse: the oldest popup (in rooftop mode) is given the next person and stays in rooftop mode
        let w = &s.world;
        let people: Vec<ObjId> = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && kind(w, id) > 0xE && map_point(w, id).is_some())
            .take(MAX + 2)
            .collect();
        assert_eq!(people.len(), MAX + 2);
        let mut pp = Popups::default();
        let mut reused = None;
        for &id in &people {
            let n = pp.list.len();
            if n == 1 {
                pp.list[0].roof = true;
            }
            assert!(pp.open(&art, &mut s, id, &[], (640, 480)), "a small screen is full before the tenth popup");
            if pp.list.len() == n {
                reused = Some(id);
                break;
            }
        }
        let id = reused.expect("a popup reused");
        let p = pp.list.last().unwrap();
        assert_eq!(p.id, id);
        assert!(p.roof, "the reused popup keeps its rooftop mode");
        assert!(!pp.list[..pp.list.len() - 1].iter().any(|p| p.roof));
    }

    /// `Popups_add_person` 0x752820: a press brings a popup to the front, but the one opened first is still the next to
    /// be reused; with [`MAX`] open the next person gets none. A single click on the picture does nothing.
    #[test]
    fn pressed_popup_in_front_and_ten_at_most() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let (Ok(art), Ok(mut s)) = (Art::load(&g), Session::new_game(&g, "Scene2.dat")) else { return };
        let w = &s.world;
        let people: Vec<ObjId> = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && kind(w, id) > 0xE && map_point(w, id).is_some())
            .take(MAX + 2)
            .collect();
        assert_eq!(people.len(), MAX + 2);
        let mut pp = Popups::default();
        for &id in &people[..3] {
            assert!(pp.open(&art, &mut s, id, &[], (640, 480)));
        }
        let place = pp.list[0].place;
        assert_eq!(pp.click(&art, &mut s, place.x + 60, place.y + 100, false), Hit::Inside);
        assert_eq!(pp.list.iter().map(|p| p.id).collect::<Vec<_>>(), [people[1], people[2], people[0]]);
        assert_eq!(pp.places()[0], place);
        for &id in &people[3..] {
            let n = pp.list.len();
            assert!(pp.open(&art, &mut s, id, &[], (640, 480)));
            if pp.list.len() == n {
                assert!(!pp.list.iter().any(|p| p.id == people[0]), "the first one opened is reused");
                assert_eq!(pp.list.last().unwrap().place, place);
                break;
            }
        }
        // with ten open the next person gets none
        let mut pp = Popups::default();
        let opened = people.iter().filter(|&&id| pp.open(&art, &mut s, id, &[], (1024, 768))).count();
        assert_eq!((opened, pp.list.len()), (MAX, MAX));
        assert!(pp.list.iter().zip(&people).all(|(p, &id)| p.id == id));
        let (cx, cy) = (pp.list[0].place.x + 60, pp.list[0].place.y + 100);
        assert!(matches!(pp.click(&art, &mut s, cx, cy, true), Hit::Centre(..)), "a double click");
    }

    /// Run 71 a: the strip's Change View and Cancel Order on `Week 25.011`. Change View toggles the rooftop mode
    /// `+0x14C` (0x4A97F0 case 0x65): the button is no longer drawn lit, the client shows the 20-pixel roofs scrolled
    /// by 0x4A9380's second branch (other pixels than the street view) with the box round the person, and a second
    /// press goes back. Cancel Order (zone 0x66) on a lieutenant with a plan order sends message 0xE:
    /// `Gangster_cancel_order` 0x4DBF10 deletes the order (none queued: no order after) and reports it done (one
    /// message). Both did nothing before.
    #[test]
    fn change_view_and_cancel_order() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let st = Street::new(&g, &s, 800, 575).unwrap();
        let gang = player_gang(&s);
        let w = &s.world;
        let lt = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && kind(w, id) == 0x1C && w.obj(id).data.life_state() == Some(0) && f84(w, id) & 0x1F == gang && f84(w, id) & 0x80 == 0 && map_point(w, id).is_some())
            .min_by_key(|id| id.index())
            .expect("a lieutenant on the map");
        // a plan order (type 7 Collect protection, flags 0x422: bit 0x20 plan, bit 2 reported), nothing queued
        let mut p = sim::tick::people::Person::load(&s.world, lt).unwrap();
        let mut next = s.world.order_serial;
        let mut o = sim::tick::people::new_order(&mut next);
        s.world.order_serial = next;
        o.f_10 = 7;
        sim::tick::people::set_order_flags(&mut o, 0x422);
        p.order = Some(o);
        p.goals.clear();
        p.store(&mut s.world);
        assert!(s.world.obj(lt).data.hood_base().unwrap().routes.is_empty());
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, lt, &[], (800, 600)));
        let mut f = Frame::new(800, 600);
        pp.draw(&mut f, &art, &s, &st);
        assert_eq!(pp.list[0].states[0], 0, "Cancel Order up for a leader with an order");
        let (fx, fy) = (pp.list[0].place.x, pp.list[0].place.y);
        let (cx, cy) = pp.list[0].client();
        let at = |slot: i32| (fx + winframe::LEFT + 24 * slot + 12, fy + winframe::TOP + 12);
        let client: Vec<u32> = (cx..cx + 124).flat_map(|x| (cy + 20..cy + 131).map(move |y| (x, y))).map(|(x, y)| f.px[(y * 800 + x) as usize]).collect();
        // Change View: rooftop mode
        let (x, y) = at(1);
        assert_eq!(pp.click(&art, &mut s, x, y, false), Hit::Inside);
        assert!(pp.list[0].roof);
        let mut f2 = Frame::new(800, 600);
        pp.draw(&mut f2, &art, &s, &st);
        let roof: Vec<u32> = (cx..cx + 124).flat_map(|x| (cy + 20..cy + 131).map(move |y| (x, y))).map(|(x, y)| f2.px[(y * 800 + x) as usize]).collect();
        let differ = client.iter().zip(&roof).filter(|(a, b)| a != b).count();
        assert!(differ > client.len() / 2, "the rooftop map differs from the street view ({differ} pixels)");
        let mut cols = roof.clone();
        cols.sort_unstable();
        cols.dedup();
        assert!(cols.len() > 8, "roof colours {}", cols.len());
        // the box round him: client centre (his tile at w / 2 − sub / 5 ...) has the flash colours
        let boxc = [art.rgb[0xB1], art.rgb[0xB6]];
        let boxed = (cx..cx + 124).flat_map(|x| (cy..cy + 155 - 24).map(move |y| (x, y))).filter(|&(x, y)| boxc.contains(&f2.px[(y * 800 + x) as usize])).count();
        assert!(boxed >= 24, "box pixels {boxed}");
        // Change View no longer drawn lit
        let lit = winframe::strip_button(STRIP, 0x65).unwrap();
        let sp = &art.icons[lit.0];
        let mut fl = Frame::new(800, 600);
        fl.sprite(&art.rgb, sp, fx + winframe::LEFT + 24 * lit.1, fy + winframe::TOP);
        let same = |fr: &Frame| (0..i32::from(sp.w)).flat_map(|x| (0..i32::from(sp.h)).map(move |y| (x, y))).filter(|&(x, y)| {
            let (gx, gy) = (fx + winframe::LEFT + 24 * lit.1 + x, fy + winframe::TOP + y);
            let v = fl.px[(gy * 800 + gx) as usize];
            v != 0 && v == fr.px[(gy * 800 + gx) as usize]
        }).count();
        assert!(same(&f) > same(&f2) + 50, "lit {} / rooftop {}", same(&f), same(&f2));
        let _ = std::fs::write(std::env::temp_dir().join("person_popup_roof.png"), platform::png::encode(&f2.px, 800, 600));
        assert_eq!(pp.click(&art, &mut s, x, y, false), Hit::Inside);
        assert!(!pp.list[0].roof);
        // the order-cancel row
        let msgs = s.world.message_log.next_id;
        let (x, y) = at(2);
        assert_eq!(pp.click(&art, &mut s, x, y, false), Hit::Inside);
        let p = sim::tick::people::Person::load(&s.world, lt).unwrap();
        assert!(p.order.is_none(), "the order is cancelled");
        assert_eq!(s.world.message_log.next_id, msgs + 1, "the done report");
        pp.draw(&mut f, &art, &s, &st);
        assert_eq!(pp.list[0].states, [2, 2, 2]);
        // disabled now: a press gives 0xB and does nothing
        assert_eq!(pp.list[0].hit(&art, x, y), 0xB);
    }

    /// Owner report 2026-11-16 (run 75 a, "tracking windows open more than once for the same character and look
    /// different"): a hood replaced by a new object with his id (here the promote action, 0x499F80: the old object
    /// retired in state 3) keeps one popup. 0x4A8D10 follows his id `+0x40` to the new object (`Game_object_by_id`
    /// 0x664E30) and 0x752820 refuses a second popup for the same id; the port kept the frozen old copy and opened
    /// a second popup for the new one. A state-3 person whose id finds nothing closes his popup.
    #[test]
    fn replaced_person_keeps_one_popup() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = s.world.gangs[s.player()].boss;
        let w = &s.world;
        let lt = w.obj(gang).child_list("t1f_a")[0];
        let hood = w.obj(lt).child_list("hoods_a").first().copied().or_else(|| w.obj(gang).child_list("hoods_a").first().copied()).expect("a hood");
        let gid = w.obj(hood).game_id;
        assert!(gid.is_some());
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, hood, &[], (800, 600)));
        assert!(pp.open(&art, &mut s, lt, &[], (800, 600)));
        let new = sim::actions::promote(&mut s.world, gang, hood).unwrap();
        assert_ne!(new, hood);
        assert_eq!(s.world.obj(new).game_id, gid);
        assert_eq!(s.world.obj(hood).data.life_state(), Some(3));
        // before the next draw: the new object is refused (same id), nothing moves
        assert!(!pp.open(&art, &mut s, new, &[], (800, 600)));
        assert_eq!(pp.list.len(), 2);
        // the draw's first step: the popup now shows the new lieutenant, in the same place; still refused
        let place = pp.list[0].place;
        pp.prune(&s.world);
        assert_eq!((pp.list.len(), pp.list[0].id, pp.list[0].place), (2, new, place));
        assert_eq!(pp.list[1].id, lt);
        assert!(!pp.open(&art, &mut s, new, &[], (800, 600)));
        assert!(!pp.open(&art, &mut s, hood, &[], (800, 600)));
        assert_eq!(pp.list.len(), 2);
        assert_eq!(title(&s, pp.list[0].id), title(&s, new));
        // an alive person stays; once no object has his id any more, his popup closes and the other one stays
        assert_eq!(follow(&s.world, lt), Some(lt));
        s.world.remove_object(new);
        s.world.remove_object(hood);
        assert_eq!(follow(&s.world, new), None);
        pp.prune(&s.world);
        assert_eq!(pp.list.len(), 1);
        assert_eq!(pp.list[0].id, lt);
    }

    /// Run 76 c, emulator (EmuSteps on Week 25.011, Ghidra copy 17; re/notes/run76_c_handover.md): gang 0's first
    /// lieutenant's first squad hood 0x13B8 killed with `Gang_kill_member` 0x6D8360 is retired in state 3 without a
    /// successor (`+0x24` 0x245E -> 0x1800245E); `Game_object_by_id` 0x664E30 then returns that retired copy
    /// itself, so 0x4A8D10 keeps his popup (`+0x148` unchanged, no close). An object given his id afterwards (here
    /// his squad mate, found before the retired copy) takes the popup over; a state-3 person whose id finds nothing
    /// closes it (`+0x148` = 0, `+0x94` = 0x190, `+0x34` = `+0x10` = 1).
    #[test]
    fn killed_squad_hood_keeps_his_popup() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let gang = s.world.gangs[0].boss;
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        let hoods = s.world.obj(lt).child_list("hoods_a").to_vec();
        let (hood, mate) = (hoods[0], hoods[1]);
        assert_eq!(s.world.obj(hood).game_id, Some(0x13B8), "the emulator's hood");
        let mut pp = Popups::default();
        assert!(pp.open(&art, &mut s, hood, &[], (800, 600)));
        assert!(sim::actions::kill(&mut s.world, gang, hood));
        assert_eq!(s.world.obj(hood).data.life_state(), Some(3));
        assert!(!s.world.obj(lt).child_list("hoods_a").contains(&hood));
        // the lookup finds the retired copy itself, with the id index stale (right after the kill) or refreshed
        assert_eq!(follow(&s.world, hood), Some(hood));
        pp.prune(&s.world);
        assert_eq!((pp.list.len(), pp.list[0].id), (1, hood));
        s.world.refresh_index();
        assert_eq!(follow(&s.world, hood), Some(hood));
        // still one popup per id
        assert!(!pp.open(&art, &mut s, hood, &[], (800, 600)));
        // an object given his id is found first: the popup moves to it
        s.world.obj_mut(mate).game_id = Some(0x13B8);
        s.world.mark_index_stale();
        pp.prune(&s.world);
        assert_eq!((pp.list.len(), pp.list[0].id), (1, mate));
    }
}
