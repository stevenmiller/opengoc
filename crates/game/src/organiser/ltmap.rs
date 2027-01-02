// SPDX-License-Identifier: GPL-3.0-or-later
//! The organiser's map pages beside the cards (run 34 piece G): the Lieutenants page's right page and the Rooftop
//! spread. The original shows no text there but a **map window** (docs/systems/ui.md "Map pages").
//!
//! - **Right page 4** (the Lieutenants page's nav tab, zone 700, gives pages (3, 2), the City Plan; right page 4 by
//!   Space, the Rooftop tool or the Rooftop spread's tab): `Organiser_set_pages` 0x414BA0 opens a
//!   window of **type 1, the Rooftop View** (rooftop.rs) at the `+0x13D8` rectangle (410, 51) 335×523 (window
//!   `+0x128`, object `+0x4578`), takes away its frame, strip and resizing (`+0x38` / `+0x40` / `+0x30` = 0 through
//!   0x62EA80 / 0x62E5E0 / 0x62EA60; the first two re-layout it with slot 9, which recomputes the margins), hands it
//!   the organiser's overlay flags `+0x4570` and centres it (slot 29, mode 3) on the organiser's map point
//!   `DAT_007C4724 / DAT_007C4728`: the HQ tile · 0x60 + 0x30 at the first set_pages, then the centre of the last
//!   map window that closed. Its draw 0x472E20: the tool group `+8` (746, 52) (City Plan / Rooftop View / Centre on
//!   Headquarters, zones 0x30B..0x30D, tooltips 217..), the overlay group `+0x18` (747, 175) (zones 0x30E..0x317,
//!   tooltips 220..; item 1 disabled while the gang has no lieutenant, `+0x138` < 1) and the button `+0x28`
//!   (718, 48) (zone 0xAC); then 0x472FA0 reads the view's flags (message 0x4000) into `+0x4570` and puts the
//!   frame `+0x36` (file 4 #28, 0x629C70) on the pressed items: Rooftop View always, Centre on Headquarters while
//!   held (`+0x1496`), the overlay of each set flag (0x800, 8, 0x20, 0x10, 0x80, 0x200, 0x100, 0x400, 0x40 = items
//!   0..8).
//! - Its hit test (0x58F100): the button, the tool group, and the overlay group of `+0x13DC + 0x18` (the same
//!   values) with item 1 disabled also while an order is being placed (`+0x2E34`).
//! - Its clicks (0x5E5C40, on the press): City Plan → right page 2; Rooftop View nothing; Centre on Headquarters
//!   presses `+0x1496` (pointer `+0x3B70`) and the update 0x5E5050 centres the view on the HQ (mode 1: the
//!   2-second frame) when the mouse comes up over it; the overlays toggle the view's flags (0x754960; Lieutenant's
//!   Area with the card's lieutenant `+0x158`, message 0x11, instead of opening the lieutenant list); 0xAC the
//!   spread (4, 4); 400 Hit the streets.
//! - The view window itself (0x754E30 in the organiser layer): its map click 0x754420 (the place's name label for
//!   4 s; a double click or a press on the label opens the building window over the organiser, mapwins.rs
//!   `building_open`), the right-button drag scroll (slot 19) and, with the Lieutenant's Area overlay on, the drag rectangle
//!   0x755DA0 and its paint 0x755FF0 on the release; its keys are the city layer's only. Not ported: the
//!   organiser's select modes (`+0x210`, 0x7564E0 / 0x756790 / 0x756A60, the job card's map pick; the Rust job card
//!   picks on the full-screen City Plan) and the layers (`+0x1C0..`, the clipboard's marks).
//! - Space (`DAT_008FCC49` in 0x5E5050, no text focus): right page 4 ↔ 2, the spread 4 ↔ 2, the new window centred
//!   on the old one's centre (mode 3 for the City Plan, 4 for the Rooftop View).
//! - **Right page 2** (the City Plan tool or Space; Orders or an order verb while the hood list was shown,
//!   0x5E5E70): the City Plan window (type 0, `+0x4574`) at `+0x13D0` with 0x472AD0 / 0x472C60 (drawn by
//!   accountant.rs `acc_map`). Its Rooftop View tool (0x5E5690: 0x8000000 asks the plan, then 0x2000000 /
//!   0x4000000) toggles the plan's pick; the pick's press posts message 0x16 with the rectangle's centre (0x4EB9C0
//!   without a strip), and the organiser (0x5FF120 → `+0x457C` / `+0x4580`, 0x5E5050) goes to right page 4 (or the
//!   spread from the City Plan spread) centred there (mode 4). The City Plan tool ends the pick (0x4000000).
//! - **The spread** (zone 0xAC): left page 4 (0x472ED0, records `+0x13DC`; set_pages moves and resizes the window to
//!   (56, 51) 689×523), handler 0x5E5920: the nav tabs (Lieutenants → (3, 4), the only (3, 4)), City Plan → the City Plan spread
//!   (2, 2), the overlays (its Lieutenant's Area opens the lieutenant list window: `TODO`, the card's lieutenant
//!   here), 0xAC Close Page → the previous left page with right page 4 (`Organiser_set_pages(1, 4)`).

use super::{Btn, Click, Organiser, Page};
use crate::gfx::{Art, Frame};
use crate::org_art::{self, pe_slice};
use crate::org_rec::{self, read, BtnRec, Group, Pair, SprRec};
use crate::plan::{self, Overlay, Overlays};
use crate::rooftop::Roof;
use crate::session::Session;
use sim::world::{ObjId, World};
use std::sync::OnceLock;

/// Member `+0x13D8` (right page 4, 800 set; the 640 set [`org_art::SET_LEN`] lower).
pub const RIGHT4: u32 = 0x7AC890;
/// Member `+0x13DC` (the spread, left page 4).
pub const SPREAD4: u32 = 0x7AC840;

/// The records of the Rooftop map pages.
pub struct Recs {
    /// The window rectangles (x, y, w, h) of the 800 and 640 sets: `+0x13D8` (right page) and `+0x13DC` (spread).
    pub right: ([i32; 4], [i32; 4]),
    pub spread: ([i32; 4], [i32; 4]),
    /// `+8` / `+0x18` / `+0x28` (the spread's `+0x13DC` records hold the same values).
    pub tools: Group,
    pub overlays: Group,
    pub btn: Pair<BtnRec>,
    /// `+0x36`: the frame 0x629C70 puts on a pressed item (its file and sprite: 4 #28).
    pub press: Pair<SprRec>,
}

impl Recs {
    pub fn load(exe: &[u8]) -> Option<Recs> {
        let rect = |va: u32| -> Option<[i32; 4]> {
            let b = pe_slice(exe, va, 8)?;
            Some([0, 2, 4, 6].map(|o| i32::from(i16::from_le_bytes([b[o], b[o + 1]]))))
        };
        Some(Recs {
            right: (rect(RIGHT4)?, rect(RIGHT4 - org_art::SET_LEN)?),
            spread: (rect(SPREAD4)?, rect(SPREAD4 - org_art::SET_LEN)?),
            tools: Group::load(exe, RIGHT4, 8)?,
            overlays: Group::load(exe, RIGHT4, 0x18)?,
            btn: read(exe, RIGHT4, 0x28, BtnRec::parse)?,
            press: read(exe, RIGHT4, 0x36, SprRec::parse)?,
        })
    }
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

/// The records from the game folder's exe (None without it).
pub fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| org_art::exe().and_then(|e| Recs::load(&e))).as_ref()
}

/// What a press on a Rooftop map page hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MapBtn {
    /// Tool item 0..2 (zones 0x30B..0x30D): City Plan, Rooftop View, Centre on Headquarters.
    Tool(u8),
    /// Overlay item 0..9 (zones 0x30E..0x317).
    Overlay(u8),
    /// The button `+0x28` (zone 0xAC): the spread from right page 4, Close Page on the spread.
    Expand,
    /// The view window's client (its zone 9).
    Client,
}

/// The map state of the pages beside the cards.
#[derive(Debug, Clone, Default)]
pub(super) struct LtMap {
    /// The Lieutenants page's right page `+0x118`: 4 (the Rooftop View, also 0 = not set yet) or 2 (the City Plan).
    pub right: u8,
    /// The Rooftop View window `+0x4578` (right page 4 or the spread), None while closed.
    pub roof: Option<Roof>,
    /// Page record used for the last layout, before the opening alignment.
    roof_layout: Option<(i32, i32, i32, i32)>,
    /// The page record the City Plan window was opened at or moved to ([`Organiser::plan_window`]).
    plan_record: Option<(i32, i32, i32, i32)>,
    /// The City Maps page shows the Rooftop spread (left page 4) instead of the City Plan spread (left page 2).
    pub spread: bool,
    /// The City Plan window's pick for the Rooftop View (its flag 0x2000000), on right page 2 and the City Plan
    /// spread.
    pub pick: Option<plan::Pick>,
    /// The organiser's map point `DAT_007C4724 / DAT_007C4728` (map units, 0x60 a tile): set to the HQ at the
    /// first set_pages, then to the centre of each map window that closes.
    pub centre: Option<(i32, i32)>,
    /// A left press on the Rooftop client is being dragged: the Lieutenant's Area rectangle or a select-mode
    /// rectangle (the view's `+0x1B0`, 0x755DA0).
    pub drag: Option<Drag>,
    /// A press on the Rooftop client that wants the place's name label (0x754570: frame pixels and the tile), made at
    /// the next draw (its size needs the font).
    pub label_at: Option<(i32, i32, i32, i32)>,
    /// The press is a double click (the latch `DAT_007B3B78`, set by the caller before [`Organiser::click`]).
    pub double: bool,
    /// The map windows drawn this frame: the Rooftop window, the right page's City Plan (`AccUi::view`), the City
    /// Plan spread (`MapPage::view`). A window not drawn in a frame is closed after it ([`Organiser::map_frame_end`]),
    /// like set_pages closes the window of a page that goes, so the next one opens on the map point.
    pub drawn: [bool; 3],
    /// Run 58 c (owner play-test M1): the right button was pressed on a City Plan window (right page 2 or the spread)
    /// and is held: the last mouse point of its drag scroll (`CityPlan` slot 19 0x4EB4E0).
    pub plan_drag: Option<(i32, i32)>,
    /// The mouse at the last [`Organiser::hover`] (frame pixels), for the City Plan drag rectangle (run 58 c).
    pub mouse: Option<(i32, i32)>,
    /// Run 74 e (owner play-test 2 B2): a left press on a City Plan window (the spread: `true`, right page 2:
    /// `false`) while Lieutenant's Area is on with a lieutenant selected (the draw 0x4EE5B0 sets `+0x194` = 1 under
    /// flag 8, which lets `CityPlanView_update` 0x4EC770 start `CityPlan_area_drag` 0x4ED310): the drag's anchor, in
    /// the coordinates of `law.drag`. The release paints the rectangle's blocks (`CityPlan_paint_area` 0x4ED4F0
    /// flag 8, [`Organiser::plan_area_release`]).
    pub plan_area: Option<(bool, i32, i32)>,
    /// Last point over the City Plan during a left drag, in frame pixels (0x4EC770).
    pub plan_end: Option<(i32, i32)>,
    /// Run 76 a: the City Plan windows' block label (0x4EC3D0: `CityPlanView_update` 0x4EC770 makes it every frame
    /// the left button is held over the client while no drag has the mouse, `DAT_007B3B7C` = 0, so also in the
    /// press's first frame of a drag or a card pick; shown until 4 s after the last frame, `+0x1F8`, drawn by
    /// 0x4EE5B0). The window (the spread: `true`), the plan point under the mouse, the time it goes.
    pub plan_label: Option<PlanLabel>,
}

/// [`LtMap::plan_label`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PlanLabel {
    pub spread: bool,
    pub px: i32,
    pub py: i32,
    pub until: u64,
}

/// What a left drag on the Rooftop client does (0x755DA0, then 0x755FF0 on the release).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drag {
    /// Lieutenant's Area (flag 8): the blocks of the rectangle toggle in the lieutenant's grid.
    Area,
    /// Select mode 3 (the lawyer's Employ Police card, 0x5B6DA0): the tiles of the rectangle in layer 1 toggle in
    /// layer 4.
    Select,
    /// The job card's select modes 3 / 4 / 7 (cardsel.rs; with Lieutenant's Area also on, 0x755FF0 paints too).
    Card,
}

/// [`LtMap::drawn`] indices.
pub(super) const DRAWN_ROOF: usize = 0;
pub(super) const DRAWN_PLAN: usize = 1;
pub(super) const DRAWN_SPREAD: usize = 2;

/// The overlay group's item states of the flags (0x472FA0 / 0x472C60 put the pressed frame on every set flag):
/// 1 pressed, 2 disabled (Lieutenant's Area while the gang has no lieutenant, `+0x138` < 1).
pub(super) fn overlay_states(flags: Overlays, no_lts: bool) -> Vec<u8> {
    (0..10).map(|i| if i == 1 && no_lts { 2 } else { u8::from(Overlay::ITEMS.get(i).is_some_and(|&o| flags.has(o))) }).collect()
}

/// The overlay of item `i` (9 = Clear).
pub(super) fn item_overlay(i: u8) -> Overlay {
    Overlay::ITEMS.get(usize::from(i)).copied().unwrap_or(Overlay::None)
}

/// Window_moved (0x736B90) aligns a new map window (Rooftop View and City Plan), including a newly opened spread.
/// Moving an existing window between pages uses the record without this rounding.
fn opening_rect((x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (x & !3, y, w & !3, h)
}

/// The HQ's centre in map units (gang `+0x2D0` · 0x60 + 0x30), or the map's middle without one.
pub(super) fn hq_point(s: &Session) -> (i32, i32) {
    let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
    if p.x >= 0 {
        (i32::from(p.x) * 0x60 + 0x30, i32::from(p.y) * 0x60 + 0x30)
    } else {
        let c = &s.world.game.city;
        (c.blocks_w as i32 * 240, c.blocks_h as i32 * 240)
    }
}

/// 0x629C70: the frame record's sprite at item `i` of group `g` (a pressed item).
fn press(f: &mut Frame, oa: &org_art::OrgArt, g: &Group, p: Pair<SprRec>, i: usize, ox: i32, oy: i32) {
    let small = f.small;
    let (r, items, pr) = if small { (g.rec.r640, &g.items.r640, p.r640) } else { (g.rec.r800, &g.items.r800, p.r800) };
    let Some(&(dx, dy)) = items.get(i) else { return };
    let (x, y) = (r.x + dx, r.y + dy);
    let (vx, vy) = if small { (org_rec::virt_640(x), org_rec::virt_640(y)) } else { (ox + x, oy + y) };
    oa.draw(f, pr.file, u16::from(pr.sprite), vx, vy);
}

impl Organiser {
    /// The organiser's map point (map units), set to the HQ the first time (`Organiser_set_pages` with `+0x460C` =
    /// 0); every map window drawn makes its centre the map point (what set_pages reads from the window it closes,
    /// slot 24 / vt `+0x60`).
    pub(super) fn map_point(&mut self, s: &Session) -> (i32, i32) {
        *self.ltmap.centre.get_or_insert_with(|| hq_point(s))
    }

    /// The map point as a City Plan pixel (32 a block).
    pub(super) fn map_point_px(&mut self, s: &Session) -> (i32, i32) {
        let (ux, uy) = self.map_point(s);
        (ux * plan::BLOCK / 480, uy * plan::BLOCK / 480)
    }

    /// The City Plan window of this frame on the right page or on the spread, at the page's record `rect`. It is one
    /// window: a new one is aligned ([`opening_rect`]) and opens on the map point, and turning between the right page
    /// and the spread moves it to the other record as it is, with its scroll kept. Measured in the original on the
    /// three screen sizes. (The 640 spread keeps its record: its points are the 800 set's, `pages::small_view`.)
    pub(super) fn plan_window(&mut self, s: &Session, spread: bool, rect: (i32, i32, i32, i32)) -> plan::View {
        let aligned = if spread && self.small { rect } else { opening_rect(rect) };
        let (own, other) = if spread { (self.map.view, self.acc.view) } else { (self.acc.view, self.map.view) };
        let at = |(x, y, w, h): (i32, i32, i32, i32), sx, sy| plan::View { x, y, w, h, sx, sy };
        let v = match (own, other) {
            // the same record as when it was opened or moved here
            (Some(v), _) if self.ltmap.plan_record == Some(rect) => v,
            (Some(v), _) | (None, Some(v)) => {
                let mut v = at(rect, v.sx, v.sy);
                v.clamp(&s.world);
                v
            }
            (None, None) => {
                let centre = self.map_point_px(s);
                let mut v = at(aligned, 0, 0);
                v.centre(centre.0, centre.1, &s.world);
                v
            }
        };
        self.ltmap.plan_record = Some(rect);
        *(if spread { &mut self.map.view } else { &mut self.acc.view }) = Some(v);
        v
    }

    /// A City Plan window was drawn: its centre is the map point.
    pub(super) fn plan_drawn(&mut self, v: &plan::View, which: usize) {
        let c = |p: i32| p * 480 / plan::BLOCK;
        self.ltmap.centre = Some((c(v.sx + v.w / 2), c(v.sy + v.h / 2)));
        self.ltmap.drawn[which] = true;
    }

    /// After a frame: the map windows not drawn in it close (set_pages closes the window of a page that goes; the
    /// next window opens on the map point), and the City Plan's pick ends with its window.
    pub(super) fn map_frame_end(&mut self) {
        let d = std::mem::take(&mut self.ltmap.drawn);
        if !d[DRAWN_ROOF] {
            self.ltmap.roof = None;
            self.ltmap.roof_layout = None;
            self.ltmap.drag = None;
            self.ltmap.label_at = None;
        }
        if !d[DRAWN_PLAN] {
            self.acc.view = None;
        }
        if !d[DRAWN_SPREAD] {
            self.map.view = None;
        }
        if !(d[DRAWN_PLAN] || d[DRAWN_SPREAD]) {
            self.ltmap.pick = None;
            self.ltmap.plan_drag = None;
        }
        // the map windows' own windows (mapwins.rs) go with the last map window
        self.wins_frame_end(d.iter().any(|&x| x));
    }

    /// The Lieutenants page's right page: 4 (also before any choice) or 2.
    pub(super) fn lt_right(&self) -> u8 {
        if self.ltmap.right == 2 {
            2
        } else {
            4
        }
    }

    /// The right page `+0x118` of the left page shown: the Lieutenants page's 4 / 2, the accountant's 2 / 4 / 7 and
    /// the lawyer's 2 / 4 / 8 (right page 4 is the Rooftop View window and right page 2 the City Plan on every left
    /// page: 0x414BA0 opens them by the right page alone).
    pub(super) fn right_page(&self) -> u8 {
        match self.page {
            Page::Accountant => self.acc.right,
            Page::Lawyer => self.law.right,
            Page::Gangs if !self.gangs_map => 0xE,
            Page::Gangs if self.gangs_plan => 2,
            Page::Gangs => 4,
            _ => self.lt_right(),
        }
    }

    /// `Organiser_set_pages(0, right)` with map page 2 or 4 on the left page shown.
    pub(super) fn set_right(&mut self, right: u8) {
        match self.page {
            Page::Accountant => {
                self.ltmap.pick = None;
                self.acc.right = right;
            }
            Page::Lawyer => {
                self.ltmap.pick = None;
                self.law.right = right;
            }
            // run 77 b: the Gangs page's map (`+0x4500` stays on; right page 2 is the City Plan)
            Page::Gangs => {
                self.ltmap.pick = None;
                self.gangs_map = true;
                self.gangs_plan = right == 2;
            }
            _ => self.set_lt_right(right),
        }
    }

    /// The press is a double click (main.rs's latch, before [`Organiser::click`]).
    pub fn set_double(&mut self, double: bool) {
        self.ltmap.double = double;
    }

    /// The layers of the organiser's map windows: layer 2 = the map marks `+0x2D7C` (the clipboard row's, the Audit
    /// card's target, the lawyer's crime card places), on the lawyer page the Employ Police card's layers 1 / 4 /
    /// 0x1000 (law_card.rs), the job card's layers 1 / 4 (cardsel.rs). 0x414BA0 hands the flags `+0x4570` and the
    /// grids of layers 2 / 4 / 1 to every new map window (the City Plan also layer 0x1000; the Rooftop window never,
    /// it tests 0x20000000: `roof_page`); the cards send their layers to the open windows as they change, so the
    /// layers follow the organiser's state every frame here.
    pub(super) fn map_layers(&self, w: &World) -> plan::Layers {
        // Layer 2 is on only while the clipboard is open (owner V1.11 Q1b, run 70 e): 0x50ED00(1) sends (5, 2) =
        // layer 2 on with the grid `+0x2D7C`, 0x50ED00(0) sends (0x800000, 2) = layer 2 off (the grid itself is not
        // cleared; 0x5B1B60(0), the card's Cancel / give, closes the clipboard). The organiser's `+0x4570` mirrors
        // the window's flags (0x472C60 / 0x5B1B60 query 0x4000), so a map window made later (0x414BA0) has no
        // layer 2 either.
        let mut marks = if self.clip.open { self.acc.marks.clone() } else { Vec::new() };
        marks.extend(super::audit_card::view_mark(&self.acc, w));
        let mut layers = plan::Layers::default();
        // run 77 f: the Employ Police card's layers stay with the window moved to a map spread (law_card.rs
        // `law_card_shown`)
        if self.law_card_shown() {
            layers = self.law_card_layers();
        }
        if self.page == Page::Lawyer {
            // run 35 N3: the crime / legal card's places are the selection `+0x2DF8` (0x6C8710: message (9, 4)),
            // layer 4 as `law.marks` says (they were drawn as layer 2)
            layers.l4.extend(self.law.marks.iter().copied());
        }
        layers.l2 = marks;
        // run 35 N2 / N3: the open report card's places (reports.rs `rep_layers`, layer 4)
        if let Some(l4) = if self.page == Page::Lieutenants { self.rep_layers(w) } else { None }.filter(|r| !r.is_empty()) {
            layers.l4 = l4;
        }
        // the job card in viewing mode: the shown plan's places (0x5B3440, message (9, 4); owner play-test 3 P13)
        if self.ord.open && self.ord.view.is_some() && matches!(self.page, Page::Lieutenants | Page::Maps) {
            layers.l4 = self.ord.view_sel.clone();
        }
        // the job card's map selection (cardsel.rs): layer 1 = the selectable grid `+0x2E08` (message 3 / 1), layer 4
        // = the selection `+0x2DF8`, select mode 7 colours layer 1 by the protection level
        if let Some(c) = self.map_selection() {
            layers.l1 = c.layer1_cells();
            layers.l4 = c.sel_cells();
            layers.mode7 = c.mode == super::cardsel::Mode::Protection;
            layers.taken = c.taken.clone();
            return layers;
        }
        if let Some((x, y)) = self.acc.card.as_ref().filter(|c| c.view.is_some()).and_then(|c| c.survey.as_ref()?.tile) {
            let (bx, by) = (i32::from(x / 5) * 5, i32::from(y / 5) * 5);
            layers.l4.extend((1..=3).flat_map(|i| (1..=3).map(move |j| (bx + i, by + j))));
        }
        // the front-end card's picked building (0x7564E0 → tile vt `+0x70`)
        if let (Page::Lieutenants, true, None, Some(sim::order_issue::Target::Building { x, y, .. })) = (self.page, self.ord.open, self.ord.view, self.ord.picked) {
            layers.l4 = super::law_card::building_tiles(w, i32::from(x), i32::from(y));
        }
        layers
    }

    /// A press on overlay item `i` of a map page: right page 4 (0x5E5C40) or 2 (0x5E5690) give Lieutenant's Area
    /// the card's lieutenant (message 0x11 / 8 with the slot's `+0x158`; a set flag goes off, 0x800000 / 8), the
    /// spreads (0x5E5920 → 0x754960, 0x5E52D0 → 0x4EBF00, `list`) open the lieutenant list window for it (type 3,
    /// only with lieutenants: gang `+0x108`); the other items toggle their flag (with the exclusions of
    /// [`Overlays::set`]); Controlled Businesses / Building Types bring their legend window (mapwins.rs), item 9
    /// clears every flag.
    pub(super) fn overlay_press(&mut self, s: &Session, i: u8, list: bool) {
        let to = item_overlay(i);
        if to != Overlay::LieutenantArea {
            self.map.overlay.toggle(to);
            return;
        }
        if self.map.overlay.has(to) {
            self.map.overlay.clear(to);
            return;
        }
        let w = &s.world;
        let slot = usize::from(w.values.g_505);
        if list {
            if crate::overlays::lieutenants(w, slot).is_empty() {
                return;
            }
            self.map.overlay.set(to);
            // the list's selection starts on the first lieutenant (0x700B30 on a new list: row 0)
            crate::overlays::set_lieutenant(0);
            self.lt_list_open(s);
            return;
        }
        if let Some(lt) = self.card_lt(s) {
            select_lieutenant(w, slot, lt);
        }
        self.map.overlay.set(to);
    }

    /// The frame rectangle of the Rooftop window: the right page's `+0x13D8` or the spread's `+0x13DC` (the 800
    /// record at the organiser origin, or the 640 one in frame pixels).
    fn roof_rect(&self, small: bool, spread: bool) -> Option<(i32, i32, i32, i32)> {
        let r = recs()?;
        let q = if spread { r.spread } else { r.right };
        Some(if small { (q.1[0], q.1[1], q.1[2], q.1[3]) } else { (self.ox + q.0[0], self.oy + q.0[1], q.0[2], q.0[3]) })
    }

    /// Shows right page 2 or 4 on the Lieutenants page (`Organiser_set_pages(0, right)`); the old window closes
    /// after the frame and the new one opens on the map point.
    pub(super) fn set_lt_right(&mut self, right: u8) {
        if right != 2 {
            self.ltmap.pick = None;
        }
        self.ltmap.right = right;
        // set_pages' tail (jobcard.rs `lt_pages_tail`)
        self.pages_call = true;
    }

    /// The Lieutenants page's nav tab (700): pages (3, 2), the City Plan on the right page, from every page
    /// (0x5EB600, 0x5E84B0, 0x5E8D70, 0x5ECBA0, 0x5EB900, 0x5EBCF0, 0x5E98F0, the City Plan spread 0x5E52D0) except
    /// the Rooftop spread (0x5E5920: (3, 4)). Run 78 i, emulator (EmuOrg.java, Week 25.011): the tab from the
    /// Newspaper gives `+0x118` = 2 (was (3, 4) here, a misread of 0x5E84B0). So the Pool (right page 5) does not come
    /// back with the page: the City Plan is there again and the Pool button is up.
    pub(super) fn lt_enter(&mut self, from: Page) {
        if !matches!(from, Page::Lieutenants | Page::Recruit) {
            self.pool_on = false;
        }
        match from {
            Page::Maps => self.set_lt_right(if self.ltmap.spread { 4 } else { 2 }),
            Page::Lieutenants | Page::Recruit => {}
            _ => self.set_lt_right(2),
        }
    }

    /// The map spreads' Close Page (run 77 b): `Organiser_set_pages(1, right)`, the City Plan spread's (0x5E52D0
    /// zone 0xAC, right 2) and the Rooftop spread's (0x5E5920, right 4), back to the previous left page `+0x11C`
    /// ([`Organiser::prev_left`]) with that right page, through 0x414BA0's entry of the page only. Not modelled: the
    /// handlers' "`+0x11C` is the other spread and no order is being placed: Hit the Streets" (`+0x4298` = 4), as
    /// 0x414BA0 never stores a spread in `+0x11C`.
    pub(super) fn maps_close(&mut self, s: &Session, right: u8) {
        self.ltmap.pick = None;
        match self.prev_left {
            Page::Accountant => {
                self.page = Page::Accountant;
                self.acc_back(s, right);
            }
            Page::Lawyer => {
                self.page = Page::Lawyer;
                self.law_back(s, right);
            }
            // left page 0xE's entry: `+0x4500` = 0, then the tail sets it to 1 (right page 2 / 4, not 0xE)
            Page::Gangs => {
                self.page = Page::Gangs;
                self.gangs_map = true;
                self.gangs_plan = right == 2;
            }
            _ => {
                self.page = Page::Lieutenants;
                if right == 4 {
                    self.ltmap.right = 4;
                } else {
                    self.set_lt_right(2);
                }
            }
        }
    }

    /// The City Maps nav tab (706, 0x5EB600 / 0x5EB900): (3, 2) then (2, 2), the City Plan spread.
    pub(super) fn maps_enter(&mut self) {
        self.ltmap.spread = false;
        self.ltmap.pick = None;
    }

    /// Draws the Lieutenants page's right page: the Rooftop View (right page 4) or the City Plan (right page 2,
    /// accountant.rs `acc_map`).
    pub(super) fn lt_right_map(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.lt_right() == 2 {
            self.acc_map(f, art, s);
        } else {
            self.roof_page(f, art, s, false);
        }
    }

    /// Right page 4 (0x472E20 + 0x472FA0) or the spread's left page 4 (0x472ED0 + 0x472FA0): the Rooftop window,
    /// then the tool group, the overlay group and the button `+0x28`, then the frames on the pressed items.
    pub(super) fn roof_page(&mut self, f: &mut Frame, art: &Art, s: &Session, spread: bool) {
        let (Some(oa), Some(r)) = (org_art::get(), recs()) else { return };
        let (ox, oy) = (self.ox, self.oy);
        let Some(rect) = self.roof_rect(f.small, spread) else { return };
        let now = crate::street_balloons::now_ms();
        let centre = self.map_point(s);
        let w = &s.world;
        let label_at = self.ltmap.label_at.take();
        let previous = self.ltmap.roof_layout.replace(rect);
        let resize = self.ltmap.roof.is_some() && previous != Some(rect);
        let v = self.ltmap.roof.get_or_insert_with(|| {
            let mut v = Roof::new(w, opening_rect(rect));
            v.centre_on(centre.0, centre.1, 3, now);
            v
        });
        // set_pages moves / resizes the window between the right page and the spread (slots 32 / 31, then slot 9's
        // margins and the clamp of slot 16)
        if resize {
            (v.x, v.y, v.w, v.h) = rect;
            v.margin = (crate::rooftop::margin(rect.2), crate::rooftop::margin(rect.3));
            v.pick_size = crate::rooftop::street_size(rect.2, rect.3);
            v.clamp();
        }
        let rect = (v.x, v.y, v.w, v.h);
        v.tick(now);
        // the window's update: a single press on a place of its client shows the place's name label for 4 s
        // (0x754420 → 0x754570)
        if let Some((fx, fy, tx, ty)) = label_at {
            v.make_label(s, art, fx, fy, tx, ty, now);
        }
        let mut layers = self.map_layers(&s.world);
        // 0x414BA0 hands a new Rooftop window the layer-0x1000 grid `+0x2E18` only when `+0x4570 & 0x20000000` (the
        // map message's command bit, never one of the flags; the City Plan's case tests 0x1000): never. The flag
        // itself is handed over, so the original's draw 0x756FE0 then reads the null grid `+0x1FC` (BitGrid_get,
        // an access violation: a suspected crash in the game). Decided (run 50 f6): the port never shows the layer
        // there (no crash to copy); whether a play path reaches it (the lawyer's Employ Police layer 0x1000 still on
        // when the Lieutenants page opens the Rooftop window: the Rooftop case masks `+0x4570` with 0xFFFFFED7) is a
        // question about the original only (re/notes/run50_f6_handover.md).
        layers.l1000.clear();
        let small = f.small;
        f.small = false;
        let v = self.ltmap.roof.as_ref().expect("the Rooftop window");
        v.draw_layers(f, art, s, self.map.overlay, &layers, now);
        f.small = small;
        self.ltmap.centre = Some(v.centre());
        self.ltmap.drawn[DRAWN_ROOF] = true;
        if !spread {
            self.rings_over_map(f, rect);
        }
        // the tool strips stand out past the page's edge (as accountant.rs `acc_map` draws them)
        f.reset_clip();
        let vb = if small {
            let m = org_rec::virt_640;
            (m(rect.0), m(rect.1), m(rect.0 + rect.2) - m(rect.0), m(rect.1 + rect.3) - m(rect.1))
        } else {
            rect
        };
        self.buttons.push((vb.0, vb.1, vb.2, vb.3, Btn::LtMap(MapBtn::Client)));
        // 0x472E20 / 0x472ED0: the groups in state 0 (the overlay item 1 disabled without lieutenants)
        let tools = org_rec::draw_group(f, oa, &r.tools, &[0, 0, 0], ox, oy);
        for (i, &(x, y, bw, bh)) in tools.iter().enumerate() {
            self.buttons.push((x, y, bw, bh, Btn::LtMap(MapBtn::Tool(i as u8))));
        }
        let no_lts = s.world.obj(super::player_gang(s)).child_list("t1f_a").is_empty();
        let states: Vec<u8> = (0..10).map(|i| if i == 1 && no_lts { 2 } else { 0 }).collect();
        let ov = org_rec::draw_group(f, oa, &r.overlays, &states, ox, oy);
        // the hit test 0x58F100 also disables Lieutenant's Area while an order is being placed (`+0x2E34`; run 77 g:
        // any card in placement, not one in viewing mode, as the Rooftop spread's 0x58F6E0)
        let placing = self.card_placing();
        for (i, &(x, y, bw, bh)) in ov.iter().enumerate() {
            if !(i == 1 && (no_lts || placing)) {
                self.buttons.push((x, y, bw, bh, Btn::LtMap(MapBtn::Overlay(i as u8))));
            }
        }
        let b = org_rec::draw_btn(f, oa, r.btn, 0, ox, oy);
        org_rec::tip_btn(f, r.btn, b, ox, oy);
        self.buttons.push((b.0, b.1, b.2, b.3, Btn::LtMap(MapBtn::Expand)));
        // 0x472FA0: the frames of the pressed items (the overlay of every set flag)
        press(f, oa, &r.tools, r.press, 1, ox, oy);
        if self.armed == Some(Btn::LtMap(MapBtn::Tool(2))) {
            press(f, oa, &r.tools, r.press, 2, ox, oy);
        }
        for (i, st) in overlay_states(self.map.overlay, false).into_iter().enumerate() {
            if st == 1 {
                press(f, oa, &r.overlays, r.press, i, ox, oy);
            }
        }
    }

    /// A press on a Rooftop map page (0x5E5C40 right page 4, 0x5E5920 the spread). (x, y): frame coordinates.
    pub(super) fn ltmap_click(&mut self, s: &mut Session, b: MapBtn, x: i32, y: i32) -> Click {
        let spread = self.page == Page::Maps;
        match b {
            // 0x30B: right page 2 (0x414BA0(0, 2)), on the spread the City Plan spread (2, 2)
            MapBtn::Tool(0) => {
                if spread {
                    self.ltmap.spread = false;
                } else {
                    self.set_right(2);
                }
            }
            // 0x30D on the release (the update 0x5E5050): centre on the HQ, mode 1
            MapBtn::Tool(2) => {
                let (hx, hy) = hq_point(s);
                if let Some(v) = &mut self.ltmap.roof {
                    v.centre_on(hx, hy, 1, crate::street_balloons::now_ms());
                }
            }
            MapBtn::Tool(_) => {}
            // 0x5E5C40: 0x754960 / message 0x11 for Lieutenant's Area; the spread 0x5E5920: 0x754960 (the list)
            MapBtn::Overlay(i) => self.overlay_press(s, i, spread),
            MapBtn::Expand => {
                if spread {
                    // 0x5E5920 case 0xAC: `Organiser_set_pages(1, 4)`, the previous left page `+0x11C`
                    self.ltmap.spread = false;
                    self.maps_close(s, 4);
                } else {
                    // 0x5E5C40 case 0xAC: (4, 4), the window moves to the spread
                    self.page = Page::Maps;
                    self.ltmap.spread = true;
                    self.clip.open = false;
                }
            }
            MapBtn::Client => {
                let small = self.small;
                let (fx, fy) = if small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
                let now = crate::street_balloons::now_ms();
                let double = std::mem::take(&mut self.ltmap.double);
                // select mode 3 (the lawyer's Employ Police card in placement, `+0x1B0` = 1): the press anchors the
                // selection rectangle (0x755DA0); zone 9's 0x754420 still runs below (the label), as with Lieutenant's
                // Area
                let police = self.law_police_map();
                if police {
                    if let Some(v) = &mut self.ltmap.roof {
                        v.area = None;
                        v.area_drag(fx, fy);
                        self.ltmap.drag = Some(Drag::Select);
                    }
                }
                // the job card's select modes 1 / 5 (0x7564E0 on the new press, cardsel.rs); the front-end card's
                // building pick otherwise
                if police {
                } else if self.map_selection().is_some() {
                    if let Some(t) = self.ltmap.roof.as_ref().map(|v| v.select_tile_at(fx, fy)) {
                        self.card_roof_press(s, t.0, t.1);
                    }
                } else if let Some(t) = self.ltmap.roof.as_ref().map(|v| v.tile_at(fx, fy)) {
                    self.card_map_pick(s, t);
                }
                // with Lieutenant's Area on or the card's select modes 3 / 4 / 7 (`+0x1B0`) the press anchors the drag
                // rectangle (0x755DA0)
                let lieutenant_area = self.map.overlay.has(Overlay::LieutenantArea) && crate::overlays::selected_lieutenant(&s.world).is_some();
                let card = self.card_mode().drags();
                if let (Some(v), true, false) = (&mut self.ltmap.roof, lieutenant_area || card, police) {
                    v.area = None;
                    v.area_drag(fx, fy);
                    self.ltmap.drag = Some(if card { Drag::Card } else { Drag::Area });
                }
                // 0x754420 on every press on zone 9: a click on the label or a second click on the labelled place
                // opens its building window (`Popups_add_location` 0x752BD0, mapwins.rs), another place gets the
                // label (made at the next draw)
                let Some(v) = &mut self.ltmap.roof else { return Click::None };
                match v.press(s, fx, fy, double, now) {
                    crate::rooftop::Press::Label(tx, ty) => self.ltmap.label_at = Some((fx, fy, tx, ty)),
                    crate::rooftop::Press::Done(crate::rooftop::Click::Building(tx, ty)) => {
                        // the label of the double click's first press goes with it (0x754420 clears `+0x184`)
                        self.ltmap.label_at = None;
                        // 0x752BD0 uses the main tile (0x5C4610). Two labels on parts
                        // of the same shop must not open two different windows.
                        let (tx, ty) = sim::gang_intel::tile_anchor_own(&s.world, tx, ty);
                        self.building_open(s, tx, ty);
                    }
                    crate::rooftop::Press::Done(_) => {}
                }
            }
        }
        Click::None
    }

    /// The left button held over the organiser at frame (x, y): the drag rectangle follows it (0x755DA0).
    pub(super) fn roof_held(&mut self, x: i32, y: i32) {
        if self.ltmap.drag.is_none() {
            return;
        }
        if let Some(v) = &mut self.ltmap.roof {
            v.area_drag(x, y);
        }
    }

    /// The left button comes up (0x755FF0): Lieutenant's Area paints the rectangle's blocks
    /// (`overlays::paint_area`); select mode 3 toggles its tiles in the selection (law_card.rs).
    pub(super) fn roof_release(&mut self, s: &mut Session) {
        let Some(drag) = self.ltmap.drag.take() else { return };
        let Some(v) = self.ltmap.roof.as_mut() else { return };
        match drag {
            Drag::Area => {
                let Some(rect) = v.area_release() else { return };
                if let Some(lt) = crate::overlays::selected_lieutenant(&s.world) {
                    crate::organiser::net(crate::multiplayer::commands::Org::Area { lt: lt.0, blocks: [rect.0, rect.1, rect.2, rect.3] });
                    crate::overlays::paint_area(&mut s.world, lt, rect.0, rect.1, rect.2, rect.3);
                }
            }
            Drag::Select => {
                let Some(rect) = v.area_tiles() else { return };
                self.law_roof_select(&s.world, rect.0, rect.1, rect.2, rect.3);
            }
            Drag::Card => {
                let Some(rect) = v.area_tiles() else { return };
                // 0x755FF0: flag 8 first (the lieutenant's blocks), then the select mode
                if self.map.overlay.has(Overlay::LieutenantArea) {
                    if let Some(lt) = crate::overlays::selected_lieutenant(&s.world) {
                        let blocks = [rect.0 / 5, rect.1 / 5, rect.2 / 5, rect.3 / 5];
                        // a multiplayer game: the same painting on the host (commands.rs `Area`); a reversed
                        // rectangle paints nothing
                        if blocks[0] <= blocks[2] && blocks[1] <= blocks[3] {
                            crate::organiser::net(crate::multiplayer::commands::Org::Area { lt: lt.0, blocks });
                        }
                        crate::overlays::paint_area(&mut s.world, lt, blocks[0], blocks[1], blocks[2], blocks[3]);
                    }
                }
                self.card_roof_release(s, rect.0, rect.1, rect.2, rect.3);
            }
        }
    }

    /// Start only on a right press on the exposed map. The order buttons and popups can cover it.
    pub fn begin_map_pan(&mut self, art: &Art, x: i32, y: i32) -> bool {
        self.cancel_map_pan();
        if self.box_up() || self.wins_at(art, x, y) {
            return false;
        }
        match self.mouse_hit(x, y) {
            Some(Btn::LtMap(MapBtn::Client)) => {
                let Some(v) = &mut self.ltmap.roof else { return false };
                v.right_drag(true, x, y);
                v.drag.is_some()
            }
            Some(Btn::Acc(super::accountant::AccBtn::MapClick) | Btn::Pg(super::PgBtn::MapClick)) => {
                let Some(v) = self.pick_view(self.page == Page::Maps) else { return false };
                self.ltmap.plan_drag = v.to_plan(x, y).map(|_| (x, y));
                self.ltmap.plan_drag.is_some()
            }
            _ => false,
        }
    }

    pub fn map_panning(&self) -> bool {
        self.ltmap.plan_drag.is_some() || self.ltmap.roof.as_ref().is_some_and(|v| v.drag.is_some())
    }

    pub fn cancel_map_pan(&mut self) {
        self.ltmap.plan_drag = None;
        if let Some(v) = &mut self.ltmap.roof {
            v.drag = None;
        }
    }

    /// Slot 19 (0x753C80 / 0x4EB4E0). Keep the press across the map edge. The last movement can arrive
    /// with button-up alone, so apply that point before dropping the capture.
    pub fn move_map_pan(&mut self, w: &World, held: bool, x: i32, y: i32) {
        if !self.map_panning() {
            return;
        }
        if self.box_up() || self.modal_box().is_some() {
            self.cancel_map_pan();
            return;
        }
        if let Some(v) = self.ltmap.roof.as_mut().filter(|v| v.drag.is_some()) {
            v.right_drag(true, x, y);
        } else if let Some((px, py)) = self.ltmap.plan_drag {
            let view = if self.page == Page::Maps { &mut self.map.view } else { &mut self.acc.view };
            if let Some(v) = view {
                v.sx += x - px;
                v.sy += y - py;
                v.clamp(w);
                self.ltmap.plan_drag = Some((x, y));
            }
        }
        if !held {
            self.cancel_map_pan();
        }
    }

    /// Space (`DAT_008FCC49` in 0x5E5050, not while a text has the focus): the Rooftop View and the City Plan
    /// swap on the right page or the spread, centred on the old window's centre.
    pub fn space(&mut self) {
        match self.page {
            Page::Lieutenants if !self.pool_on => {
                let to = if self.lt_right() == 4 { 2 } else { 4 };
                self.set_lt_right(to);
            }
            Page::Accountant | Page::Lawyer | Page::Gangs if matches!(self.right_page(), 2 | 4) => {
                let to = if self.right_page() == 4 { 2 } else { 4 };
                self.set_right(to);
            }
            Page::Maps => {
                self.ltmap.spread = !self.ltmap.spread;
                self.ltmap.pick = None;
            }
            _ => {}
        }
    }

    /// The mouse wheel over a map window at frame (x, y) (wheel_zoom.rs; an OpenGOC addition, the original reads no
    /// wheel): `dir` > 0 zooms the City Plan window in to the Rooftop window, < 0 the Rooftop window out to the City
    /// Plan window, on the right page or the spread, centred on the map point under the mouse (the same page switches
    /// as the windows' City Plan tool and the plan's Rooftop pick). Returns whether the window changed.
    pub fn map_wheel(&mut self, s: &Session, x: i32, y: i32, dir: i32) -> bool {
        use super::accountant::AccBtn;
        use super::pages::PgBtn;
        if self.box_up() || self.ltmap.drag.is_some() || self.ltmap.plan_area.is_some() || self.map_panning() {
            return false;
        }
        let spread = self.page == Page::Maps;
        match self.mouse_hit(x, y) {
            // the Rooftop window (right page 4 or the spread's left page 4) out to the City Plan
            Some(Btn::LtMap(MapBtn::Client)) if dir < 0 => {
                let Some(at) = self.ltmap.roof.as_ref().map(|v| v.map_at(x, y)) else { return false };
                if spread {
                    self.ltmap.spread = false;
                    self.ltmap.pick = None;
                } else {
                    self.set_right(2);
                }
                // the new plan opens on the map point (`plan_window`); the old windows go with this frame
                self.ltmap.roof = None;
                self.acc.view = None;
                self.map.view = None;
                self.ltmap.centre = Some(at);
                true
            }
            // the City Plan window (right page 2 or the spread) in to the Rooftop window
            Some(Btn::Acc(AccBtn::MapClick) | Btn::Pg(PgBtn::MapClick)) if dir > 0 => {
                let Some(v) = self.pick_view(spread) else { return false };
                let Some((px, py)) = v.to_plan(x, y) else { return false };
                self.ltmap.pick = None;
                self.plan_zoom(s, px * 480 / plan::BLOCK, py * 480 / plan::BLOCK, spread);
                true
            }
            _ => false,
        }
    }

    /// The City Plan window the pick works on (frame pixels: at 640 × 480 the spread's view through `small_view`).
    pub(super) fn pick_view(&self, spread: bool) -> Option<plan::View> {
        if spread {
            self.map.view.map(|v| if self.small { super::pages::small_view(&v) } else { v })
        } else {
            self.acc.view
        }
    }

    /// The block label of a City Plan window (run 76 a, [`LtMap::plan_label`]): the left button is down at frame
    /// (x, y) over the window (`spread`: the City Plan spread, else right page 2). Off the client nothing changes.
    pub(super) fn plan_label_at(&mut self, x: i32, y: i32, spread: bool) {
        let Some(v) = self.pick_view(spread) else { return };
        let Some((px, py)) = v.to_plan(x, y) else { return };
        self.ltmap.plan_label = Some(PlanLabel { spread, px, py, until: crate::street_balloons::now_ms() + 4000 });
    }

    /// The left button held at frame (x, y): the label follows the mouse while no drag rectangle has it.
    pub(super) fn plan_label_held(&mut self, x: i32, y: i32) {
        let Some(l) = self.ltmap.plan_label else { return };
        if self.ltmap.plan_area.is_some() || self.law.drag.is_some() || self.ltmap.pick.is_some() {
            return;
        }
        self.plan_label_at(x, y, l.spread);
    }

    /// 0x4EE5B0 draws the label (after the overlays) while it lasts: the text of the block under the point, placed
    /// and drawn as on the main City Plan (main.rs `plan_label_make`, rooftop.rs `draw_label`). `v`: the window in
    /// frame pixels.
    pub(super) fn plan_label_draw(&self, f: &mut Frame, art: &Art, w: &sim::world::World, v: &plan::View, spread: bool) {
        let Some(l) = self.ltmap.plan_label.filter(|l| l.spread == spread && crate::street_balloons::now_ms() <= l.until) else { return };
        let Some(lb) = crate::plan_label_make(w, art, v, l.px, l.py) else { return };
        let small = std::mem::replace(&mut f.small, false);
        f.set_clip(v.x, v.y, v.x + v.w, v.y + v.h);
        crate::rooftop::draw_label(f, art, v.x + lb.x - v.sx, v.y + lb.y - v.sy, &lb);
        f.reset_clip();
        f.small = small;
    }

    /// Run 78 l: [`Self::hover`] with the mouse at frame (x, y) of a `fw` x `fh` frame, which may lie outside it: the
    /// original's cursor (DirectInput's relative one, clamped to the screen by 0x765550) stops at the edge, so a
    /// mouse leaving the window hovers what is at the frame's edge (no squad row: `squad_hover` off, as 0x5E6C20
    /// clears record `+0x21` every frame).
    pub fn hover_window(&mut self, x: i32, y: i32, fw: i32, fh: i32) {
        self.hover(x.clamp(0, fw - 1), y.clamp(0, fh - 1));
    }

    /// The mouse at frame (x, y) (every frame): the City Plan pick's rectangle (0x4EB9C0).
    pub fn hover(&mut self, x: i32, y: i32) {
        // the Save / Load slot under the mouse (`+0x94` = zone 0x6D + k: 0x5EC440 draws its texts in mode 1)
        let hit = self.hit(x, y);
        self.streets_hover = hit == Some(Btn::HitStreets);
        self.opts.hover = match hit {
            Some(Btn::Pg(super::PgBtn::Slot(k))) => Some(k),
            _ => None,
        };
        // run 78 j: the squad row under the mouse (0x5E6C20: record `+0x21` of the hovered zone 0x79..0x81, drawn in
        // ink mode 1 by 0x46FD00)
        self.squad_hover = match hit {
            Some(Btn::Person(p)) => Some(p),
            _ => None,
        };
        self.ltmap.mouse = Some((x, y));
        let spread = self.page == Page::Maps;
        let v = self.pick_view(spread);
        let Some(p) = &mut self.ltmap.pick else { return };
        if let Some(v) = v {
            let on = x >= v.x && y >= v.y && x < v.x + v.w && y < v.y + v.h;
            p.hover(on, x, y);
        }
    }

    /// The City Plan's Rooftop View tool (0x5E5690 / 0x5E52D0 zone 0x30C): its pick on or off (0x8000000, then
    /// 0x2000000 / 0x4000000). The rectangle's size comes from the plan window's client (0x4EBCD0 mode 3), at
    /// 640 × 480 the 640 record's window.
    pub(super) fn plan_pick_toggle(&mut self, spread: bool) {
        let v = self.pick_view(spread);
        self.ltmap.pick = match (self.ltmap.pick, v) {
            (Some(_), _) | (None, None) => None,
            (None, Some(v)) => plan::Pick::toggle(None, true, &v),
        };
    }

    /// A press on the City Plan with the pick on (0x4EB9C0 → message 0x16 → 0x5FF120 / 0x5E5050): the Rooftop View
    /// on right page 4 (the spread from the City Plan spread) centred on the rectangle's centre, mode 4. Returns
    /// false without the pick.
    pub(super) fn plan_pick_press(&mut self, s: &Session, fx: i32, fy: i32, spread: bool) -> bool {
        let Some(p) = self.ltmap.pick.take() else { return false };
        let Some(v) = self.pick_view(spread) else { return false };
        let (ux, uy) = p.target(&v, fx, fy);
        self.plan_zoom(s, ux, uy, spread);
        true
    }

    /// Message 0x16 (0x5FF120 → 0x5E5050): the City Plan closes and the Rooftop View opens on right page 4 (the
    /// Rooftop spread from the City Plan spread) centred on (ux, uy) map units, mode 4.
    pub(super) fn plan_zoom(&mut self, s: &Session, ux: i32, uy: i32, spread: bool) {
        let v = self.pick_view(spread);
        if spread {
            self.ltmap.spread = true;
        } else {
            self.set_right(4);
        }
        // the plan closes after this frame; the Rooftop window opens centred on the point (slot 29, mode 4)
        let rect = self.roof_rect(self.small, spread).or(v.map(|v| (v.x, v.y, v.w, v.h))).unwrap_or((0, 0, 1, 1));
        self.ltmap.roof_layout = Some(rect);
        let mut r = Roof::new(&s.world, opening_rect(rect));
        r.centre_on(ux, uy, 4, crate::street_balloons::now_ms());
        self.ltmap.roof = Some(r);
        self.ltmap.centre = Some((ux, uy));
    }

    /// The job card on a City Plan window (right page 2 `acc.view`, the spread `map.view`): a press in select modes
    /// 1 / 5 / 6 (0x4ED9B0: the block's building, or message 0x16 → [`Self::plan_zoom`]) or the release of the drag in
    /// modes 3 / 4 / 7 (0x4ED4F0 over the blocks between `anchor`, the press, and (fx, fy)). Frame pixels. Returns
    /// whether the card took the click (no centring then).
    pub(super) fn card_plan_click(&mut self, s: &mut Session, fx: i32, fy: i32, anchor: Option<(i32, i32)>, spread: bool) -> bool {
        let mode = self.card_mode();
        if !(mode.drags() || mode.picks() || matches!(mode, super::cardsel::Mode::Business(_))) {
            return false;
        }
        let Some(v) = self.pick_view(spread) else { return false };
        if mode.drags() {
            let (ax, ay) = anchor.unwrap_or((fx, fy));
            if let (Some(a), Some(b)) = (v.drag_anchor(ax, ay), v.drag_block(fx, fy)) {
                self.card_plan_release(s, a, b);
            }
            return true;
        }
        // 0x4ED9F1: the row is taken three pixels lower than the mouse, as in a drag
        if let Some((bx, by)) = v.drag_block(fx, fy) {
            if let super::cardsel::PlanPress::Zoom(ux, uy) = self.card_plan_press(s, bx, by) {
                self.plan_zoom(s, ux, uy, spread);
            }
        }
        true
    }

    /// Lieutenant's Area is on with a lieutenant to paint for: the City Plan draw 0x4EE5B0 sets `+0x194` = 1 (the
    /// left drag is on) when flag 8 is set and the selected lieutenant `+0x1A4` (the list's, 0x700B30) is not 0.
    pub(super) fn plan_area_on(&self, w: &sim::world::World) -> bool {
        self.map.overlay.has(Overlay::LieutenantArea) && crate::overlays::selected_lieutenant(w).is_some()
    }

    /// The left button comes up after a press on a City Plan window with Lieutenant's Area on (`CityPlanView_update`
    /// 0x4EC770 → `CityPlan_paint_area` 0x4ED4F0, flag 8 part): the blocks of the rectangle from the press's block to
    /// the last block under the pointer in the window (0x4ED310) toggle in the selected
    /// lieutenant's grid `+0x164` unless another lieutenant has them, where the gang is present
    /// ([`crate::overlays::paint_area`]). A job card's select mode 3 / 4 / 7 then toggles the same rectangle in
    /// its selection (0x4ED4F0's second part, [`Self::card_plan_click`] on the same release). `(x, y)` as the release
    /// receives them, in frame pixels. Returns the blocks toggled.
    pub(super) fn plan_area_release(&mut self, s: &mut Session, x: i32, y: i32) -> usize {
        let Some((spread, ax, ay)) = self.ltmap.plan_area.take() else { return 0 };
        let Some(v) = self.pick_view(spread) else { return 0 };
        let Some(lt) = crate::overlays::selected_lieutenant(&s.world) else { return 0 };
        if !self.map.overlay.has(Overlay::LieutenantArea) {
            return 0;
        }
        let small = self.small;
        let frame = move |x: i32, y: i32| if small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        let (ax, ay) = frame(ax, ay);
        let (fx, fy) = (x.clamp(v.x, v.x + v.w - 1), y.clamp(v.y, v.y + v.h - 1));
        let (Some(a), Some(b)) = (v.drag_anchor(ax, ay), v.drag_block(fx, fy)) else { return 0 };
        let blocks = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        crate::organiser::net(crate::multiplayer::commands::Org::Area { lt: lt.0, blocks });
        crate::overlays::paint_area(&mut s.world, lt, blocks[0], blocks[1], blocks[2], blocks[3])
    }

    /// The held button on a City Plan window while no rectangle has started ([`plan::View::drag_anchor`]): the drag
    /// starts at the first point where one can.
    pub(super) fn plan_anchor_held(&mut self, x: i32, y: i32) {
        let small = self.small;
        let frame = move |x: i32, y: i32| if small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        let at = if small { Frame::unmap(x, y) } else { (x, y) };
        for spread in [false, true] {
            let Some(v) = self.pick_view(spread) else { continue };
            let starts = |(ax, ay): (i32, i32)| {
                let (fx, fy) = frame(ax, ay);
                v.drag_anchor(fx, fy).is_some()
            };
            if v.to_plan(x, y).is_none() {
                continue;
            }
            // The map takes part as soon as the mouse is over it, also when the press was on something else (the
            // order buttons lie over the map's left side): the window's update 0x4EC770 only asks for a held button.
            let map = if spread { Btn::Pg(super::PgBtn::MapClick) } else { Btn::Acc(super::accountant::AccBtn::MapClick) };
            let selects = self.card_mode().drags() || self.law_police_map();
            if self.law.drag.is_none() && selects && self.ltmap.pick.is_none() && self.hit(x, y) == Some(map) && starts(at) {
                self.law.drag = Some(at);
                self.ltmap.plan_end = Some((x, y));
                self.armed = Some(map);
            }
            if self.law.drag.is_some_and(|d| !starts(d)) {
                self.law.drag = Some(at);
            }
            if let Some((sp, ax, ay)) = self.ltmap.plan_area {
                if sp == spread && !starts((ax, ay)) {
                    self.ltmap.plan_area = Some((sp, at.0, at.1));
                }
            }
        }
    }

    /// The pick's rectangle on the City Plan (the draw 0x4EE5B0: palette 0xBC, one pixel, clipped to the client;
    /// frame pixels, so drawn with the frame's 640 mapping off).
    pub(super) fn plan_pick_draw(&self, f: &mut Frame, art: &Art, spread: bool) {
        let Some(v) = self.pick_view(spread) else { return };
        let small = std::mem::replace(&mut f.small, false);
        if let Some(p) = self.ltmap.pick {
            p.draw(f, art, &v);
        }
        // Run 58 c (owner play-test M2): the drag rectangle of the job card's select modes 3 / 4 / 7 and of the
        // Employ Police placement while the button is held: `CityPlan_area_drag` 0x4ED310 keeps the rectangle of
        // whole 32-pixel blocks from the press's block to the cursor's (`+0x178..+0x184`, `+0x190` = 1) and
        // `CityPlanView_draw` 0x4EE5B0 outlines it (palette 0xFF, one pixel, clipped to the client), as the main City
        // Plan's Lieutenant's Area drag (main.rs).
        // Run 74 e: also Lieutenant's Area's drag (flag 8, `+0x194`).
        let police = self.law_police_map();
        let area = self.ltmap.plan_area.filter(|a| a.0 == spread).map(|a| (a.1, a.2));
        let anchor = self.law.drag.filter(|_| self.card_mode().drags() || police).or(area);
        if let (Some((ax, ay)), Some((mx, my))) = (anchor, self.ltmap.plan_end.or(self.ltmap.mouse)) {
            let (ax, ay) = if self.small { ((ax * 4).div_euclid(5), (ay * 4).div_euclid(5)) } else { (ax, ay) };
            let (mx, my) = (mx.clamp(v.x, v.x + v.w - 1), my.clamp(v.y, v.y + v.h - 1));
            if let (Some((b0x, b0y)), Some((b1x, b1y))) = (v.drag_anchor(ax, ay), v.drag_block(mx, my)) {
                let (x0, y0) = (v.x + b0x.min(b1x) * plan::BLOCK - v.sx, v.y + b0y.min(b1y) * plan::BLOCK - v.sy);
                let (bw, bh) = (((b0x - b1x).abs() + 1) * plan::BLOCK, ((b0y - b1y).abs() + 1) * plan::BLOCK);
                f.set_clip(v.x, v.y, v.x + v.w, v.y + v.h);
                f.rect(x0, y0, bw, bh, art.rgb[0xFF]);
                f.reset_clip();
            }
        }
        f.small = small;
    }

    /// The lieutenant job card's map pick on the organiser's map window. A new order's card sets the open map
    /// window's select mode (0x5B1D70 per class; messages to `+0x124` / `+0x128`): a location prompt 0x5B6E90 =
    /// mode 1 (command 0x109, the selection `+0x2DF8` as layer 4), a person prompt 0x5B6FB0 = mode 5 (0x1009),
    /// a territory prompt 0x5B6DA0 = mode 3 / 4 / 7 (0x409 / 0x809 / 0x40000009), with the class's selectable grid
    /// `+0x2E08` as layer 1. A press on a tile of layer 1 in mode 1 / 5 (0x7564E0; 0x4ED9B0 on the City Plan) makes
    /// it the selection (its building's tiles, tile vt `+0x70`) and message 0xC runs 0x5B7AD0, which reads the target
    /// from the selection. Ported for the building orders (mode 1): the tile under the press, checked by
    /// `sim::order_issue::target_at`: a front-end fallback for a card without a select mode; the original's
    /// selectable grids (the target lists `+0x3314 + 8 n` of 0x5AB500, targets.rs) and their picks are cardsel.rs. Persons (mode 5 reads the tile's person from the table
    /// `+0x33DC`) and territories (the tile / block grids of modes 3 / 4 / 7) stay on the clipboard / City Plan
    /// pick. Returns whether the press was the card's.
    pub(super) fn card_map_pick(&mut self, s: &Session, tile: (i32, i32)) -> bool {
        if self.page != Page::Lieutenants || !self.ord.open || self.ord.view.is_some() {
            return false;
        }
        let (_, class) = sim::order_issue::CARD_KINDS[self.ord.kind];
        if class != sim::order_issue::TargetClass::Building {
            return false;
        }
        self.picked(s, tile, None);
        true
    }

    /// The left page's background record (file 1 #0 at (55, 48), 378 × 527: transparent right of x 410 but for the
    /// binder rings, x 410..432 at y 60..93, 295..323 and 525..559) drawn again over a right page's map window
    /// (frame rectangle `rect`). 0x414BA0 sends the organiser and then the new map window to the back of the window
    /// list (0x62E620 on `Window_index_of()` and on `+0x124` / `+0x128`; 0x62E830 brings a window to the front), so
    /// the map window lies behind the organiser, and the left pages draw that record every frame (0x46FD00
    /// `+0x13C4 + 0x10`, the accountant's / lawyer's card backgrounds): the rings lie over the map's left edge. The
    /// spreads' map windows have no left page record over them.
    pub(super) fn rings_over_map(&self, f: &mut Frame, rect: (i32, i32, i32, i32)) {
        let Some(oa) = org_art::get() else { return };
        let saved = f.clip;
        f.clip = (rect.0.max(0), rect.1.max(0), (rect.0 + rect.2).min(f.w), (rect.1 + rect.3).min(f.h));
        oa.draw(f, org_art::file::LT_LEFT1, 0, self.ox + 55, self.oy + 48);
        f.clip = saved;
    }

    /// Select mode 3 on the Rooftop window (0x755FF0 on the release): every tile of the rectangle (x0, y0)..(x1, y1)
    /// that is in layer 1 (the selectable grid `+0x2E08`, every tile for Employ Police) toggles in layer 4 (the
    /// selection `+0x2DF8`), row by row; then, in the same order, each toggled building tile (vt `+0x20` 1..10) adds
    /// its building's other tiles (vt `+0x70`, [`super::law_card::building_vt70`]) when now selected, else takes
    /// them (0x528930); then message 0xE → 0x5B7AD0 (territory picked / a territory prompt, Confirm). Unlike
    /// the City Plan's 0x4ED4F0 (law_card.rs `law_map_paint`) it toggles tiles, not paints them.
    pub(super) fn law_roof_select(&mut self, w: &World, x0: i32, y0: i32, x1: i32, y1: i32) {
        let Some(c) = self.law.card.as_mut().filter(|c| c.class == 0x1A && c.view.is_none()) else { return };
        let (gw, gh) = (c.tiles.w as i32, c.tiles.h as i32);
        let mut toggled = Vec::new();
        for y in y0.max(0)..=y1.min(gh - 1) {
            for x in x0.max(0)..=x1.min(gw - 1) {
                let on = !sim::plans::gbit(&c.tiles, x, y);
                if on {
                    sim::plans::gset(&mut c.tiles, x, y);
                } else {
                    sim::plans::gclear(&mut c.tiles, x, y);
                }
                toggled.push((x, y, on));
            }
        }
        for (x, y, on) in toggled {
            if !(1..=10).contains(&super::cardsel::kind(w, x, y)) {
                continue;
            }
            for (tx, ty) in super::law_card::building_vt70(w, x, y) {
                if on {
                    sim::plans::gset(&mut c.tiles, tx, ty);
                } else {
                    sim::plans::gclear(&mut c.tiles, tx, ty);
                }
            }
        }
        c.msg.clear();
    }

    /// The help id of the organiser's map window under frame (x, y) (the windows' slot 30): the Rooftop window's
    /// client 0x1F5 (0x754800 zone 9), a City Plan window's client 500 (`help_win::plan_help`), else None.
    pub(super) fn map_help(&self, x: i32, y: i32) -> Option<i32> {
        let inside = |r: (i32, i32, i32, i32)| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3;
        // the windows' rectangles in frame pixels (the 640 views are kept in frame pixels, `pick_view`)
        if let Some(v) = self.ltmap.roof.as_ref().filter(|_| self.ltmap.drawn_roof_page()) {
            if inside((v.x, v.y, v.w, v.h)) {
                return Some(crate::rooftop::help(9));
            }
        }
        let plan = match self.page {
            Page::Maps if !self.ltmap.spread => self.pick_view(true),
            Page::Maps => None,
            _ if self.right_page() == 2 => self.acc.view,
            _ => None,
        };
        plan.filter(|v| inside((v.x, v.y, v.w, v.h))).map(|_| crate::help_win::plan_help(9))
    }
}

impl Organiser {
    /// The map pages' state for the headless status line: the right page, the overlays on, the Rooftop window's
    /// rectangle and centre, the windows over the organiser.
    pub fn map_summary(&self, s: &Session) -> String {
        let ov: Vec<&str> = self.map.overlay.iter().map(Overlay::name).collect();
        let roof = self.ltmap.roof.as_ref().map(|v| format!("roof {},{} {}x{} centre {:?}", v.x, v.y, v.w, v.h, v.centre())).unwrap_or_default();
        let card = match &self.ord.sel {
            Some(c) => format!(
                " card class {:#x} mode {} selected {} layer1 {} rows {:?} person {:?} confirm {} men {}",
                c.class,
                c.mode.number(),
                c.sel_cells().len(),
                c.layer1_cells().len(),
                c.rows.iter().flatten().collect::<Vec<_>>(),
                c.person.and_then(|p| crate::names::person(&s.world, p)),
                c.confirm,
                self.ord.men
            ),
            None => String::new(),
        };
        format!("[right {} overlays {:?} {} {}{card}]", self.right_page(), ov, roof, self.wins_summary(s))
    }
}

impl LtMap {
    /// The Rooftop window is on the page shown (right page 4 or the Rooftop spread).
    pub(super) fn drawn_roof_page(&self) -> bool {
        self.roof.is_some()
    }
}

/// The Lieutenant's Area overlay's lieutenant (the view's `+0x1A4`): `lt`'s place in the gang's list `+0xFC`.
fn select_lieutenant(w: &World, slot: usize, lt: ObjId) {
    if let Some(i) = crate::overlays::lieutenants(w, slot).iter().position(|&l| l == lt) {
        crate::overlays::set_lieutenant(i);
    }
}

#[cfg(test)]
mod tests {
    use super::super::accountant::AccBtn;
    use super::*;

    fn exe() -> Option<Vec<u8>> {
        formats::test_game_dir().and_then(|game| game.read_executable().ok())
    }

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn find(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
        o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
    }

    fn press(o: &mut Organiser, s: &mut Session, b: Btn) {
        let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?} not drawn"));
        o.click(s, x, y);
        o.release(s, x, y);
    }

    fn png(f: &Frame, name: &str) {
        let _ = std::fs::write(std::env::temp_dir().join(format!("ltmap_{name}.png")), platform::png::encode(&f.px, 800, 600));
    }

    #[test]
    fn opening_alignment_uses_frame_pixels() {
        assert_eq!(opening_rect((39, 19, 107, 75)), (36, 19, 104, 75));
        assert_eq!(opening_rect((40, 21, 108, 73)), (40, 21, 108, 73));
    }

    /// The Lieutenants tab from another page is pages (3, 2): the City Plan, also when the Pool was shown before.
    #[test]
    fn the_pool_does_not_come_back_with_the_page() {
        for from in [Page::Graphs, Page::Accountant, Page::Maps] {
            let mut o = Organiser::new();
            o.pool_on = true;
            o.lt_enter(from);
            assert!(!o.pool_on && o.ltmap.right == 2, "{from:?}");
        }
        let mut o = Organiser::new();
        o.pool_on = true;
        o.lt_enter(Page::Lieutenants);
        assert!(o.pool_on, "the page's own tab changes nothing");
    }

    /// The City Plan is one window: a new one is aligned, and turning to the spread and back moves it with its scroll.
    #[test]
    fn the_city_plan_keeps_its_place_between_the_page_and_the_spread() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        let v = o.acc.view.unwrap();
        assert_eq!((v.x % 4, v.w % 4), (0, 0), "a new window is aligned");
        // scrolled somewhere the two sizes both allow
        let at = (101, 203);
        let view = o.acc.view.as_mut().unwrap();
        (view.sx, view.sy) = at;
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(super::super::accountant::AccBtn::MapExpand));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.page, Page::Maps);
        let w = o.map.view.expect("the spread's City Plan");
        assert_eq!((w.sx, w.sy), at, "the spread shows the same place");
        assert_eq!((w.x, w.y, w.w, w.h), (56, 51, 689, 523), "a moved window is not aligned");
        press(&mut o, &mut s, Btn::Pg(super::super::PgBtn::ClosePage));
        o.draw(&mut f, &art, &s);
        let back = o.acc.view.expect("the City Plan on the right page");
        assert_eq!((back.sx, back.sy), at, "and so does the page after it");
        assert_ne!((back.x, back.w), (v.x, v.w), "the page's own record, not aligned again");
    }

    /// The drag on the City Plan (0x4ED310): the row is taken three pixels lower than the mouse, and no rectangle
    /// starts on a block whose left edge is scrolled out; the held button starts it at the first point it can.
    #[test]
    fn a_city_plan_drag_takes_the_blocks_the_original_takes() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // an Extort card, from its verb
        use super::super::reports::RepBtn;
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(2)), Btn::Rep(RepBtn::Verb(2))] {
            press(&mut o, &mut s, b);
            o.draw(&mut f, &art, &s);
        }
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        assert!(o.card_mode().drags());
        let view = o.acc.view.as_mut().unwrap();
        // the first column is cut in half
        (view.sx, view.sy) = (4 * plan::BLOCK + 16, 4 * plan::BLOCK);
        o.draw(&mut f, &art, &s);
        let v = o.acc.view.unwrap();
        let mut blocks = |from: (i32, i32), to: (i32, i32)| {
            let c = o.ord.sel.as_mut().unwrap();
            c.layer1.data.iter_mut().for_each(|b| *b = 0xFF);
            c.sel.data.iter_mut().for_each(|b| *b = 0);
            let at = |(x, y): (i32, i32)| (v.x + x - v.sx, v.y + y - v.sy);
            let (a, b) = (at(from), at(to));
            o.hover(a.0, a.1);
            o.click(&mut s, a.0, a.1);
            o.held(a.0, a.1);
            o.hover(b.0, b.1);
            o.held(b.0, b.1);
            o.release(&mut s, b.0, b.1);
            let mut out: Vec<_> = o.ord.sel.as_ref().unwrap().sel_cells().iter().map(|&(x, y)| (x / 5, y / 5)).collect();
            out.sort();
            out.dedup();
            out
        };
        let px = |x: i32, y: i32| (x * plan::BLOCK + 20, y * plan::BLOCK);
        let (x, y) = px(8, 8);
        assert_eq!(blocks((x, y + 10), (x, y + 10)), [(8, 8)]);
        assert_eq!(blocks((x, y + 29), (x, y + 29)), [(8, 9)], "three pixels above the next row");
        assert_eq!(blocks((x, y + 28), (x, y + 28)), [(8, 8)]);
        let (cut, _) = px(4, 8);
        assert_eq!(blocks((cut, y + 10), (x, y + 10)), [(8, 8)], "the cut column does not start it");

        // A held frame off the page used to disarm the release but leave the rectangle attached.
        let (x, y) = (v.x + x - v.sx, v.y + y + 10 - v.sy);
        for back in [false, true] {
            let outside = v.x + v.w + 1;
            o.click(&mut s, x + plan::BLOCK, y);
            o.held(x + 2 * plan::BLOCK, y);
            o.held(outside, y);
            let end = if back { x + 3 * plan::BLOCK } else { outside };
            o.held(end, y);
            o.release(&mut s, end, y);
            assert!(o.law.drag.is_none() && o.ltmap.plan_end.is_none());
            let mut selected: Vec<_> = o.ord.sel.as_ref().unwrap().sel_cells().iter().map(|&(x, y)| (x / 5, y / 5)).collect();
            selected.sort();
            selected.dedup();
            let want = if back { vec![(8, 8), (11, 8)] } else { vec![(8, 8), (9, 8), (10, 8)] };
            assert_eq!(selected, want);
        }

        // A press on a building window over the map, dragged off it: the rectangle starts where the mouse reaches the
        // map (a recorded campaign: from (490, 200) on a window to (660, 400), one block selected).
        let mut tiles = Vec::new();
        for (x, y) in (0..150).flat_map(|y| (0..150).map(move |x| (x, y))) {
            if tiles.len() < 3 && !crate::building_win::BuildingWin::open(&mut s, x, y).is_none_or(|b| b.header_text(&s).is_empty() || tiles.contains(&b.tile())) {
                let b = crate::building_win::BuildingWin::open(&mut s, x, y).unwrap();
                tiles.push(b.tile());
                o.building_open(&mut s, i32::from(x), i32::from(y));
                o.draw(&mut f, &art, &s);
            }
        }
        let (on, off) = ((490, 70), (660, 560));
        assert!(o.wins_at(&art, on.0, on.1) && !o.wins_at(&art, off.0, off.1));
        o.ord.sel.as_mut().unwrap().sel.data.iter_mut().for_each(|b| *b = 0);
        assert!(o.wins_press(&art, &mut s, on.0, on.1));
        for (x, y) in [on, off, off] {
            o.held_over(&art, x, y);
        }
        o.wins_release(&art, &mut s, off.0, off.1);
        o.release(&mut s, off.0, off.1);
        let mut selected: Vec<_> = o.ord.sel.as_ref().unwrap().sel_cells().iter().map(|&(x, y)| (x / 5, y / 5)).collect();
        selected.sort();
        selected.dedup();
        assert_eq!(selected, [v.drag_block(off.0, off.1).unwrap()]);
    }

    /// The strip the order verbs lie on covers the City Plan: a press beside a verb is not one on the map.
    #[test]
    fn the_order_verbs_strip_covers_the_map() {
        use super::super::reports::RepBtn;
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.set_right(2);
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(1))] {
            press(&mut o, &mut s, b);
            o.draw(&mut f, &art, &s);
        }
        let map = Btn::Acc(super::super::accountant::AccBtn::MapClick);
        let verbs: Vec<_> = o.buttons.iter().filter(|b| matches!(b.4, Btn::Rep(RepBtn::Verb(_)))).copied().collect();
        assert!(verbs.len() > 1);
        let (top, bottom) = (verbs.iter().map(|b| b.1).min().unwrap(), verbs.iter().map(|b| b.1 + b.3).max().unwrap());
        let (first, last) = (verbs.iter().map(|b| b.0).min().unwrap() - 12, verbs.iter().map(|b| b.0 + b.2).max().unwrap());
        let through: Vec<_> = (top..bottom).flat_map(|y| (first..last).map(move |x| (x, y))).filter(|&(x, y)| o.hit(x, y) == Some(map)).take(3).collect();
        assert!(through.is_empty(), "the map is hit at {through:?}");
        assert_eq!(o.hit(last + 60, (top + bottom) / 2), Some(map), "beside the strip it is the map");
    }

    #[test]
    fn right_pan_on_an_order_card_uses_the_release_and_keeps_the_selection() {
        use super::super::reports::RepBtn;
        let Some(g) = formats::test_game_dir() else {
            eprintln!("skipped: map pan needs scenario data");
            return;
        };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        for b in [RepBtn::Orders, RepBtn::Cat(2), RepBtn::Verb(2)] {
            press(&mut o, &mut s, Btn::Rep(b));
            o.draw(&mut f, &art, &s);
        }
        assert!(o.card_mode().drags());
        let (tx, ty) = o.map_selection().unwrap().layer1_cells()[0];
        let block = (tx / 5, ty / 5);
        o.card_plan_release(&mut s, block, block);
        let selected = o.map_selection().unwrap().sel_cells();
        assert!(!selected.is_empty());
        let scroll = |o: &Organiser| match &o.ltmap.roof {
            Some(v) => (v.sx, v.sy),
            None => o.acc.view.map(|v| (v.sx, v.sy)).unwrap(),
        };
        for page in [2, 4] {
            o.set_right(page);
            o.draw(&mut f, &art, &s);
            // Leave room to scroll in either direction.
            if let Some(v) = &mut o.ltmap.roof {
                (v.sx, v.sy) = (300, 300);
            } else {
                let v = o.acc.view.as_mut().unwrap();
                (v.sx, v.sy) = (300, 300);
            }
            o.draw(&mut f, &art, &s);
            let (x, y) = find(&o, Btn::Rep(RepBtn::Verb(2))).unwrap();
            assert!(!o.begin_map_pan(&art, x, y), "verb over map");
            o.move_map_pan(&s.world, true, 550, 300);
            o.move_map_pan(&s.world, false, 600, 300);
            assert_eq!(scroll(&o), (300, 300), "entering the map cannot grab it");

            assert!(o.begin_map_pan(&art, 550, 300));
            o.move_map_pan(&s.world, true, 570, 290);
            assert_eq!(scroll(&o), (320, 290));
            assert!(!o.map_wheel(&s, 570, 290, if page == 2 { 1 } else { -1 }));
            o.move_map_pan(&s.world, false, 630, 260);
            assert_eq!(scroll(&o), (380, 260));
            assert!(!o.map_panning());
            o.move_map_pan(&s.world, false, 650, 310);
            assert_eq!(scroll(&o), (380, 260), "free motion after release");

            assert!(o.begin_map_pan(&art, 630, 260));
            o.move_map_pan(&s.world, false, 550, 300);
            assert_eq!(scroll(&o), (300, 300), "no intermediate move");
            assert!(o.begin_map_pan(&art, 550, 300));
            o.cancel_map_pan();
            o.move_map_pan(&s.world, false, 500, 200);
            assert_eq!(scroll(&o), (300, 300), "lost focus");
            assert_eq!(o.map_selection().unwrap().sel_cells(), selected);
        }

        // At 640 the right page already stores frame pixels. Scaling it twice excluded its right edge.
        o.set_right(2);
        o.draw(&mut Frame::new(640, 480), &art, &s);
        let v = o.acc.view.unwrap();
        let (x, y) = (v.x + v.w - 32, v.y + v.h / 2);
        assert!(o.begin_map_pan(&art, x, y));
        o.move_map_pan(&s.world, false, x - 12, y);
        assert_eq!(scroll(&o), (v.sx - 12, v.sy));
    }

    /// #85. Opening, drawing again, expanding and returning are different operations.
    #[test]
    #[ignore = "requires installed map and scenario data"]
    fn new_roof_aligns_once_before_picking() {
        let g = formats::test_game_dir().expect("select installed game");
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        let [x, y, w, h] = recs().unwrap().right.0;
        let rect = |o: &Organiser| {
            let v = o.ltmap.roof.as_ref().unwrap();
            (v.x, v.y, v.w, v.h)
        };
        for _ in 0..2 {
            o.draw(&mut f, &art, &s);
            assert_eq!(rect(&o), (x & !3, y, w & !3, h));
        }
        let v = o.ltmap.roof.as_ref().unwrap();
        let (hx, hy) = hq_point(&s);
        let col = hx / 96;
        let left = (x & !3) + (w & !3) / 2 - crate::rooftop::CELL / 2;
        assert_eq!(v.select_tile_at(left - 1, y + h / 2).0, col - 1);
        assert_eq!(v.select_tile_at(left, y + h / 2), (col, hy / 96));
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        o.draw(&mut f, &art, &s);
        let [sx, sy, sw, sh] = recs().unwrap().spread.0;
        assert_eq!(rect(&o), (sx, sy, sw, sh));
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        o.draw(&mut f, &art, &s);
        assert_eq!(rect(&o), (x, y, w, h));
    }

    /// Run 34 G (the play-test's "Lieutenants right page: front-end details text"): the Lieutenants page's right
    /// page is the aligned Rooftop View window on the HQ with the map page's tools, no front-end
    /// details or action buttons. City Plan → right page 2 (the City Plan, the Rooftop window closed); Space → back
    /// on the plan's centre; the overlays toggle; Centre on Headquarters acts on the release (mode 1 frame); a
    /// press on the client shows the place's label; the button `+0x28` opens the spread (56, 51) 689×523 and
    /// closes it again to right page 4; the right-button drag scrolls. Writes `ltmap_*.png`.
    #[test]
    fn lieutenants_right_page_is_the_rooftop_view() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        png(&f, "right4");
        let v = o.ltmap.roof.as_ref().expect("the Rooftop window");
        assert_eq!((v.x, v.y, v.w, v.h), opening_rect((410, 51, 335, 523)));
        assert_eq!(v.margin, (10, 15));
        // centred on the HQ (slot 29 mode 3 on DAT_007C4724; within the clamp)
        let (hx, hy) = hq_point(&s);
        let (cx, cy) = v.centre();
        assert!((cx - hx).abs() <= 96 && (cy - hy).abs() <= 96, "centre {cx},{cy} vs HQ {hx},{hy}");
        // no front-end details / action buttons on the right page any more
        assert!(!o.buttons.iter().any(|b| b.0 >= 405 && matches!(b.4, Btn::Act(_) | Btn::Ord(_) | Btn::Person(_))), "front-end right page");
        for b in [MapBtn::Client, MapBtn::Tool(0), MapBtn::Tool(1), MapBtn::Tool(2), MapBtn::Overlay(0), MapBtn::Overlay(9), MapBtn::Expand] {
            assert!(find(&o, Btn::LtMap(b)).is_some(), "{b:?}");
        }
        // the map is drawn: many colours on the right page
        let mut cols = std::collections::HashSet::new();
        for y in 60..560 {
            for x in 420..740 {
                cols.insert(f.px[y * 800 + x]);
            }
        }
        assert!(cols.len() > 40, "{} colours", cols.len());

        // the overlays toggle (0x754960) and the frame #28 marks the pressed one
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(0)));
        assert_eq!(o.map.overlay, Overlay::Territory.into());
        o.draw(&mut f, &art, &s);
        png(&f, "territory");
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(0)));
        assert_eq!(o.map.overlay, Overlays::NONE);
        o.draw(&mut f, &art, &s);
        // Lieutenant's Area (message 0x11 with the card's lieutenant): a drag on the client paints his blocks
        // (0x755DA0 / 0x755FF0); Clear (item 9) ends the overlay
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(1)));
        assert_eq!(o.map.overlay, Overlay::LieutenantArea.into());
        let lt = o.card_lt(&s).unwrap();
        assert_eq!(crate::overlays::selected_lieutenant(&s.world), Some(lt));
        let grid = |s: &Session| match &s.world.obj(lt).data {
            sim::world::ObjData::T1F(p) => p.grid.data.clone(),
            _ => Vec::new().into(),
        };
        let before = grid(&s);
        // a block of `overlays::paint_area`'s rule: the gang present, no other lieutenant's
        let w = &s.world;
        let slot = usize::from(w.values.g_505);
        let others: Vec<ObjId> = crate::overlays::lieutenants(w, slot).into_iter().filter(|&l| l != lt).collect();
        let bw = w.game.city.blocks_w as i32;
        let free = (0..w.game.city.blocks.len() as i32).find(|&i| {
            let (x, y) = (i % bw, i / bw);
            let taken = others.iter().any(|&l| matches!(&w.obj(l).data, sim::world::ObjData::T1F(p) if sim::territory::bit(&p.grid, x, y)));
            w.game.city.blocks[i as usize].v_6a[slot & 3] != 0 && !taken
        });
        let (bx, by) = free.map(|i| (i % bw, i / bw)).expect("a free block");
        let now = crate::street_balloons::now_ms();
        o.ltmap.roof.as_mut().unwrap().centre_on((bx * 5 + 2) * 96 + 48, (by * 5 + 2) * 96 + 48, 3, now);
        o.draw(&mut f, &art, &s);
        let r = o.ltmap.roof.as_ref().unwrap();
        // the block's centre tile on the screen
        let (px, py) = (r.x + (bx * 5 + 2) * 20 + 10 - r.sx, r.y + (by * 5 + 2) * 20 + 10 - r.sy);
        o.click(&mut s, px - 5, py - 5);
        o.held(px + 5, py + 5);
        o.release(&mut s, px + 5, py + 5);
        assert_ne!(grid(&s), before, "the drag painted the lieutenant's area");
        o.draw(&mut f, &art, &s);
        png(&f, "area");
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(9)));
        assert_eq!(o.map.overlay, Overlays::NONE);
        o.draw(&mut f, &art, &s);

        // right-button drag, then Centre on Headquarters on the release (mode 1: the 2-second frame)
        let before = o.ltmap.roof.as_ref().unwrap().centre();
        assert!(o.begin_map_pan(&art, 600, 300));
        o.move_map_pan(&s.world, true, 500, 200);
        o.move_map_pan(&s.world, false, 500, 200);
        let after = o.ltmap.roof.as_ref().unwrap().centre();
        assert_ne!(before, after, "the drag scrolls");
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::LtMap(MapBtn::Tool(2))).unwrap();
        o.click(&mut s, x, y);
        assert_eq!(o.ltmap.roof.as_ref().unwrap().centre(), after, "Centre on Headquarters waits for the release");
        o.release(&mut s, x, y);
        let v = o.ltmap.roof.as_ref().unwrap();
        assert!(v.flash.is_some(), "mode 1 frame");
        let (cx, cy) = v.centre();
        assert!((cx - hx).abs() <= 96 && (cy - hy).abs() <= 96);

        // a press on the client: the label of the place under it (0x754420 / 0x754570)
        o.draw(&mut f, &art, &s);
        o.click(&mut s, 560, 330);
        o.release(&mut s, 560, 330);
        o.draw(&mut f, &art, &s);
        png(&f, "label");
        assert!(o.ltmap.roof.as_ref().unwrap().label.is_some(), "label");

        // City Plan → right page 2: the plan window on the right page, the Rooftop window closed
        let roof_centre = o.ltmap.roof.as_ref().unwrap().centre();
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Tool(0)));
        o.draw(&mut f, &art, &s);
        png(&f, "right2");
        assert_eq!(o.lt_right(), 2);
        assert!(o.ltmap.roof.is_none() && o.acc.view.is_some());
        assert!(find(&o, Btn::Acc(AccBtn::MapClick)).is_some());
        // Space: back to the Rooftop View on the plan's centre
        o.space();
        o.draw(&mut f, &art, &s);
        assert_eq!(o.lt_right(), 4);
        assert!(o.acc.view.is_none());
        let (cx, cy) = o.ltmap.roof.as_ref().unwrap().centre();
        assert!((cx - roof_centre.0).abs() <= 48 && (cy - roof_centre.1).abs() <= 48, "{cx},{cy} vs {roof_centre:?}");

        // the spread and back
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        assert_eq!(o.page, Page::Maps);
        o.draw(&mut f, &art, &s);
        png(&f, "spread");
        let v = o.ltmap.roof.as_ref().unwrap();
        assert_eq!((v.x, v.y, v.w, v.h), (56, 51, 689, 523));
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        assert_eq!((o.page, o.lt_right()), (Page::Lieutenants, 4));
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.as_ref().unwrap();
        assert_eq!((v.x, v.y, v.w, v.h), (410, 51, 335, 523));
    }

    /// Right page 2's Rooftop View tool (0x5E5690) starts the plan's pick; its press (message 0x16) opens right
    /// page 4 centred on the pick rectangle's centre (mode 4); the City Plan tool ends the pick.
    #[test]
    fn plan_pick_opens_the_rooftop_view() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || super::super::accountant::page_recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.set_lt_right(2);
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapTool(1)));
        assert!(o.ltmap.pick.is_some());
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapTool(0)));
        assert!(o.ltmap.pick.is_none());
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapTool(1)));
        o.hover(520, 300);
        o.draw(&mut f, &art, &s);
        png(&f, "pick");
        let p = o.ltmap.pick.expect("pick");
        assert_eq!(p.size, plan::Pick::size_for(335, 523, true));
        let v = o.acc.view.unwrap();
        let want = p.target(&v, 520, 300);
        o.click(&mut s, 520, 300);
        o.release(&mut s, 520, 300);
        assert_eq!(o.lt_right(), 4);
        assert!(o.ltmap.pick.is_none());
        o.draw(&mut f, &art, &s);
        let r = o.ltmap.roof.as_ref().unwrap();
        let (cx, cy) = r.centre();
        assert!((cx - want.0).abs() <= 10 && (cy - want.1).abs() <= 10, "{cx},{cy} vs {want:?}");
        assert!(o.acc.view.is_none());
    }

    /// Owner play-test 2026-12-20 23:03 (wheel_zoom.rs): the wheel over the Lieutenants page's map swaps the Rooftop
    /// window (in) and the City Plan window (out), centred on the map point under the mouse; the other way does
    /// nothing (no street view in the organiser), and off the map nothing changes.
    #[test]
    fn the_wheel_swaps_the_map_windows_at_the_mouse() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        if recs().is_none() || super::super::accountant::page_recs().is_none() {
            return;
        }
        let art = Art::load(&g).unwrap();
        let s = Session::new_game(&g, "Scene1.dat").unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.set_lt_right(4);
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::LtMap(MapBtn::Client)).expect("the Rooftop window");
        let (x, y) = (x - 40, y - 60);
        assert!(!o.map_wheel(&s, x, y, 1), "no nearer view than the Rooftop window");
        assert!(!o.map_wheel(&s, 5, 5, -1), "off the map");
        let at = o.ltmap.roof.as_ref().unwrap().map_at(x, y);
        assert!(o.map_wheel(&s, x, y, -1));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.lt_right(), 2, "the City Plan window");
        let v = o.acc.view.expect("the City Plan window drawn");
        let c = |p: i32| p * 480 / plan::BLOCK;
        let centre = (c(v.sx + v.w / 2), c(v.sy + v.h / 2));
        // centred there unless the map's edge stops the plan (a block either way)
        assert!((centre.0 - at.0).abs() <= 480 && (centre.1 - at.1).abs() <= 480, "{centre:?} vs {at:?}");
        assert!(!o.map_wheel(&s, x, y, -1), "no farther view than the City Plan");
        let at = v.to_plan(x, y).map(|(px, py)| (c(px), c(py))).unwrap();
        assert!(o.map_wheel(&s, x, y, 1));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.lt_right(), 4, "the Rooftop window again");
        let (cx, cy) = o.ltmap.roof.as_ref().unwrap().centre();
        assert!((cx - at.0).abs() <= 480 && (cy - at.1).abs() <= 480, "{cx},{cy} vs {at:?}");
    }

    /// Run 34 K: the overlay buttons keep several flags at once (0x754960 → 0x759DA0): Territory, Land Value,
    /// Controlled Businesses and Recent Events together; Security shuts Land Value out, Building Types Controlled
    /// Businesses; every set flag's item is pressed; Clear clears them all. Controlled Businesses / Building Types
    /// bring their legend window (type 0x17 / 0xC at (400, 70)); its close box clears the flag.
    #[test]
    fn several_overlays_and_their_legend() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() {
            return;
        }
        crate::tagged::init(&formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).unwrap());
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        for i in [0, 3, 2, 8] {
            press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(i)));
        }
        let want = |l: &[Overlay]| l.iter().fold(Overlays::NONE, |a, &x| Overlays(a.0 | x.flag()));
        assert_eq!(o.map.overlay, want(&[Overlay::Territory, Overlay::LandValue, Overlay::ControlledBusinesses, Overlay::RecentEvents]));
        o.draw(&mut f, &art, &s);
        png(&f, "multi");
        assert_eq!(overlay_states(o.map.overlay, false), [1, 0, 1, 1, 0, 0, 0, 0, 1, 0]);
        let lg = o.wins.legend.as_ref().expect("the Controlled Businesses legend");
        assert_eq!((lg.variant, lg.geom.x, lg.geom.y), (crate::legend::Variant::Controlled, 400, 0x46));
        // Security (0x80) clears 0x610: Land Value goes
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(4)));
        assert!(o.map.overlay.has(Overlay::Security) && !o.map.overlay.has(Overlay::LandValue) && o.map.overlay.has(Overlay::Territory));
        // Building Types (0x100) clears 0x20, its legend replaces the other
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(6)));
        assert!(o.map.overlay.has(Overlay::BuildingTypes) && !o.map.overlay.has(Overlay::ControlledBusinesses));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.wins.legend.as_ref().map(|l| l.variant), Some(crate::legend::Variant::Types));
        // the legend's close box (zone 400 at the title bar's left) clears its flag (message 1, 0x755CE0)
        let g = o.wins.legend.as_ref().unwrap().geom;
        let b = crate::windrag::Borders::of(&art);
        assert!(o.wins_press(&art, &mut s, g.x + b.left + 4, g.y + 4));
        assert!(!o.map.overlay.has(Overlay::BuildingTypes) && o.map.overlay.has(Overlay::Security));
        o.draw(&mut f, &art, &s);
        assert!(o.wins.legend.is_none());
        // Clear (item 9): 0xFF8
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(9)));
        assert_eq!(o.map.overlay, Overlays::NONE);
    }

    /// The Rooftop draw's chain (0x756FE0) picks one colour per tile in the original order: a controlled business
    /// block keeps palette 8 under Land Value (Controlled Businesses comes first), the others take the land value
    /// colour; layer 4 (0xBC) goes over everything.
    #[test]
    fn overlay_chain_order() {
        let Some((_, s)) = setup() else { return };
        let w = &s.world;
        let table = [0x7C, 0x7C, 0x08, 0x04, 0x07, 0xF7, 0x03, 0x03];
        crate::overlays::set_filter(-1);
        crate::overlays::set_mode(0);
        let both = Overlays(Overlay::LandValue.flag() | Overlay::ControlledBusinesses.flag());
        let chain = crate::overlays::Chain::new(w, both, &table);
        let cb = crate::overlays::block_colours(w, Overlay::ControlledBusinesses, &table).unwrap();
        let mut seen = (0, 0);
        for (bi, b) in w.game.city.blocks.iter().enumerate() {
            let c = chain.rest(bi, |_| true);
            if cb[bi].is_some() {
                assert_eq!(c, Some(8), "block {bi}");
                seen.0 += 1;
            } else {
                assert_eq!(c, Some(table[usize::from(b.b_68 >> 5)]), "block {bi}");
                seen.1 += 1;
            }
        }
        assert!(seen.0 > 0 && seen.1 > 0, "{seen:?}");
        // the exclusions: Land Value then Crime keeps Crime only
        let mut f = Overlays(Overlay::LandValue.flag());
        f.set(Overlay::Crime);
        assert_eq!(f, Overlays(Overlay::Crime.flag()));
    }

    /// Run 34 K: the accountant's right page 4 (Bribes / Police on Payroll: the clipboard, 0x414BA0(0, 4)) is the
    /// Rooftop window, not a City Plan; a clipboard row centres it on the row's tile corner (0x50F3C0: `x · 0x60`,
    /// mode 3) with the mark as layer 2; its City Plan tool goes to right page 2 and the plan's Rooftop View pick
    /// back to right page 4; the lawyer's Employed Police tab the same.
    #[test]
    fn staff_right_page_4_is_the_rooftop_view() {
        use super::super::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() || super::super::accountant::page_recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Accountant;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert_eq!(o.right_page(), 2);
        press(&mut o, &mut s, Btn::Clip(ClipBtn::AccTab(1)));
        assert!(o.clip.open);
        assert_eq!(o.right_page(), 4);
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.as_ref().expect("the Rooftop window on the accountant's right page 4");
        assert_eq!((v.x, v.y, v.w, v.h), opening_rect((410, 51, 335, 523)));
        assert!(o.acc.view.is_none());
        // a row: its person's tile is marked and the window centres on its corner
        let list: Vec<sim::order_issue::Target> = o.clip.list().iter().map(|it| it.target).collect();
        if let Some(&t) = list.first() {
            o.clip_mark(&s, t, &list);
            if let Some(&(tx, ty)) = o.acc.marks.first() {
                let mut want = Roof::new(&s.world, opening_rect((410, 51, 335, 523)));
                want.centre_on(tx * 0x60, ty * 0x60, 3, 0);
                assert_eq!(o.ltmap.roof.as_ref().unwrap().centre(), want.centre());
                assert!(o.map_layers(&s.world).l2.contains(&(tx, ty)));
            }
        }
        o.draw(&mut f, &art, &s);
        png(&f, "acc_right4");
        // City Plan tool → right page 2, the pick → right page 4 again
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Tool(0)));
        assert_eq!(o.right_page(), 2);
        o.draw(&mut f, &art, &s);
        assert!(o.acc.view.is_some() && o.ltmap.roof.is_none());
        press(&mut o, &mut s, Btn::Acc(AccBtn::MapTool(1)));
        assert!(o.ltmap.pick.is_some(), "the pick on the accountant's plan");
        o.hover(560, 300);
        o.click(&mut s, 560, 300);
        o.release(&mut s, 560, 300);
        assert_eq!(o.right_page(), 4);
        // the lawyer's Employed Police tab (5) opens the clipboard with right page 4
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        o.draw(&mut f, &art, &s);
        if let Some((x, y)) = find(&o, Btn::Law(super::super::lawyer::LawBtn::Tab(5))) {
            o.click(&mut s, x, y);
            if o.clip.open {
                assert_eq!(o.right_page(), 4);
                o.draw(&mut f, &art, &s);
                assert!(o.ltmap.roof.is_some());
                png(&f, "law_right4");
            }
        }
    }

    /// Run 34 K: a press on a place's label, or the second press of a double click on the labelled place, opens its
    /// building window over the organiser (0x754420 → `Popups_add_location`); its close box closes it. The map
    /// clients' help ids (0x754800 zone 9 = 0x1F5, the City Plan's 500).
    #[test]
    fn rooftop_building_window_and_help() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // find a place with a label: press over the client until one shows
        let mut at = None;
        'find: for y in (80..540).step_by(20) {
            for x in (440..720).step_by(20) {
                o.click(&mut s, x, y);
                o.release(&mut s, x, y);
                o.draw(&mut f, &art, &s);
                if o.ltmap.roof.as_ref().unwrap().label.is_some() {
                    at = Some((x, y));
                    break 'find;
                }
            }
        }
        let (x, y) = at.expect("a labelled place");
        assert!(o.wins.buildings.is_empty());
        o.set_double(true);
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let b = o.wins.buildings.first().expect("the building window of the double click");
        let tile = o.ltmap.roof.as_ref().unwrap().tile_at(x, y);
        assert_eq!((i32::from(b.x), i32::from(b.y)), sim::gang_intel::tile_anchor_own(&s.world, tile.0, tile.1));
        o.draw(&mut f, &art, &s);
        png(&f, "building");
        assert!(o.ltmap.roof.as_ref().unwrap().label.is_none(), "the double click takes the label away");
        // help ids over the map clients
        assert_eq!(o.help_at(&art, &s, 600, 520), 0x1F5);
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Tool(0)));
        o.draw(&mut f, &art, &s);
        assert_eq!(o.help_at(&art, &s, 600, 520), 500);
    }

    #[test]
    fn building_opens_on_the_book_and_keeps_its_hit_box() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        for (w, h, x, y) in [(800, 600, 4, 47), (1024, 768, 4, 47), (1920, 1080, 564, 287)] {
            let mut o = Organiser::new();
            o.page = Page::Gangs;
            o.building_open(&mut s, 0, 0);
            let mut f = Frame::new(w, h);
            for _ in 0..2 {
                o.draw(&mut f, &art, &s);
                let p = o.wins.buildings[0].place();
                assert_eq!((p.x, p.y, p.w), (x, y, crate::building_win::W));
            }
            assert!(o.wins_press(&art, &mut s, x + 12, y + 10));
            assert!(o.wins.buildings.is_empty());
        }
    }

    /// `Popups_add_location` 0x752BD0 over the organiser: the building windows stay open side by side, at the places
    /// measured in the original at 800 x 600 (frames at x = 4, 236 and 464, y = 47), and take the mouse from the map
    /// below them. A tile with a window gets no second one, a press brings a covered window to the front, and without
    /// a free place the oldest window shows the new tile.
    #[test]
    fn building_windows_stay_open_side_by_side() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::names::init(&g);
        crate::portrait::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        let (bw, bh) = (s.world.game.city.blocks_w as i32, s.world.game.city.blocks_h as i32);
        let mut tiles: Vec<(i16, i16)> = Vec::new();
        for (x, y) in (0..bh * 5).flat_map(|y| (0..bw * 5).map(move |x| (x, y))) {
            if tiles.len() < 12 && sim::buildings::building_at(&s.world, x as i16, y as i16).is_some() {
                let Some(b) = crate::building_win::BuildingWin::open(&mut s, x as i16, y as i16) else { continue };
                if !b.header_text(&s).is_empty() && !tiles.contains(&b.tile()) {
                    tiles.push(b.tile());
                }
            }
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let at = |o: &Organiser, i: usize| (o.wins.buildings[i].place().x, o.wins.buildings[i].place().y);
        let mut open = |o: &mut Organiser, s: &mut Session, (x, y): (i16, i16)| {
            o.building_open(s, i32::from(x), i32::from(y));
            o.draw(&mut f, &art, s);
        };
        for &t in &tiles[..3] {
            open(&mut o, &mut s, t);
        }
        assert_eq!([at(&o, 0), at(&o, 1), at(&o, 2)], [(4, 47), (236, 47), (464, 47)]);
        assert!(o.wins_at(&art, 490, 100), "the third window is over the map");
        assert!(!o.wins_at(&art, 560, 580));
        open(&mut o, &mut s, tiles[1]);
        assert_eq!(o.wins.buildings.len(), 3, "a tile has one window");
        // drag the third window over the second one: it is in front; a press on what still shows of the second swaps them
        assert!(o.wins_press(&art, &mut s, 600, 58));
        o.wins_held(&art, 400, 58);
        o.wins_release(&art, &mut s, 400, 58);
        let front = |o: &Organiser| o.wins.order.last().copied();
        assert_eq!(front(&o), Some(crate::organiser::mapwins::Win::Building(tiles[2])));
        assert!(o.wins_press(&art, &mut s, 240, 80));
        o.wins_release(&art, &mut s, 240, 80);
        assert_eq!(front(&o), Some(crate::organiser::mapwins::Win::Building(tiles[1])));
        // on until the screen is full
        for &t in &tiles[3..] {
            open(&mut o, &mut s, t);
        }
        assert!(o.wins.buildings.len() < tiles.len(), "{} windows", o.wins.buildings.len());
        assert_eq!(o.wins.buildings.last().unwrap().tile(), tiles[11]);
        assert!(o.wins.buildings.iter().all(|b| b.tile() != tiles[0]), "the oldest window was reused");
        // with ten open, which a larger screen has room for, the oldest one shows the new tile in its old place
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(1024, 768);
        o.draw(&mut f, &art, &s);
        let mut before = Vec::new();
        for &t in &tiles[..11] {
            before = o.wins.buildings.iter().map(|b| (b.tile(), b.place().x, b.place().y)).collect();
            o.building_open(&mut s, i32::from(t.0), i32::from(t.1));
            o.draw(&mut f, &art, &s);
        }
        assert_eq!(before.len(), crate::popups::MAX, "ten windows fit on this screen");
        before.rotate_left(1);
        before[9].0 = tiles[10];
        assert_eq!(o.wins.buildings.iter().map(|b| (b.tile(), b.place().x, b.place().y)).collect::<Vec<_>>(), before);
    }

    /// Run 73 l: a single press on the shown label opens the labelled place's building window over the organiser
    /// (0x754420: the press inside the label rectangle `+0x160..+0x16C` -> `Popups_add_location` 0x752BD0), on right
    /// page 4 and on the spread.
    #[test]
    fn rooftop_label_click_opens_building() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() {
            return;
        }
        for spread in [false, true] {
            let mut o = Organiser::new();
            o.page = Page::Lieutenants;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            if spread {
                press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
                o.draw(&mut f, &art, &s);
                assert!(o.ltmap.spread);
            }
            let x0 = if spread { 120 } else { 440 };
            let mut lab = None;
            'find: for y in (80..540).step_by(20) {
                for x in (x0..720).step_by(20) {
                    o.click(&mut s, x, y);
                    o.release(&mut s, x, y);
                    o.draw(&mut f, &art, &s);
                    let v = o.ltmap.roof.as_ref().unwrap();
                    if let Some(l) = &v.label {
                        let main = sim::gang_intel::tile_anchor_own(&s.world, l.tile.0, l.tile.1);
                        lab = Some((v.label_rect(l), main));
                        break 'find;
                    }
                }
            }
            let ((lx, ly, lw, lh), tile) = lab.expect("a labelled place");
            assert!(o.wins.buildings.is_empty());
            o.set_double(false);
            o.click(&mut s, lx + lw / 2, ly + lh / 2);
            o.release(&mut s, lx + lw / 2, ly + lh / 2);
            let b = o.wins.buildings.first().expect("the building window of the label click");
            assert_eq!((i32::from(b.x), i32::from(b.y)), tile);
            assert!(o.ltmap.roof.as_ref().unwrap().label.is_none());
        }
    }

    /// A click on the label of one part of a larger shop should open the shop itself.
    #[test]
    fn a_linked_roof_opens_the_main_tile() {
        let Some(game) = formats::test_game_dir() else { return };
        org_art::init(&game);
        crate::portrait::init(&game);
        crate::names::init(&game);
        crate::rooftop::init(&game);
        let art = Art::load(&game).unwrap();
        let mut s = Session::new_game(&game, "Scene1.dat").unwrap();
        let (x, y, main) = s.world.game.city.blocks.iter().flat_map(|b| &b.tiles).find_map(|t| {
            if t.kind != 3 || t.a < 0 {
                return None;
            }
            let (x, y) = (i32::from(t.base.b_4), i32::from(t.base.b_5));
            let main = sim::gang_intel::tile_anchor_own(&s.world, x, y);
            (x > 20 && y > 20 && x < 180 && y < 140 && main != (x, y)).then_some((x, y, main))
        }).expect("a linked shop tile");

        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.set_right(4);
        let mut frame = Frame::new(800, 600);
        o.draw(&mut frame, &art, &s);
        let roof = o.ltmap.roof.as_mut().unwrap();
        roof.centre_on(x * 96 + 48, y * 96 + 48, 3, 0);
        let (px, py) = (roof.x + roof.w / 2, roof.y + roof.h / 2);
        assert_eq!(roof.tile_at(px, py), (x, y));
        o.click(&mut s, px, py);
        o.release(&mut s, px, py);
        o.draw(&mut frame, &art, &s);
        let roof = o.ltmap.roof.as_ref().unwrap();
        let (lx, ly, w, h) = roof.label_rect(roof.label.as_ref().unwrap());
        o.click(&mut s, lx + w / 2, ly + h / 2);
        o.release(&mut s, lx + w / 2, ly + h / 2);
        let windows = o.wins_summary(&s);
        assert!(windows.contains(&format!("building window: tile {},{}", main.0, main.1)), "{windows}");
    }

    /// Run 34 K: the spread's Lieutenant's Area (0x5E5920 → 0x754960(8)) opens the lieutenant list window (type 3)
    /// at (400, 70) with a row per lieutenant; a chosen row is the overlay's lieutenant; its close box clears flag 8.
    /// Right page 4's Lieutenant's Area takes the card's lieutenant and opens no list.
    #[test]
    fn spread_lieutenant_list_window() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() {
            return;
        }
        crate::tagged::init(&formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).unwrap());
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(1)));
        o.draw(&mut f, &art, &s);
        assert!(o.map.overlay.has(Overlay::LieutenantArea) && o.wins.lt_list.is_none());
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(1)));
        assert!(!o.map.overlay.has(Overlay::LieutenantArea));
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Expand));
        assert_eq!(o.page, Page::Maps);
        o.draw(&mut f, &art, &s);
        press(&mut o, &mut s, Btn::LtMap(MapBtn::Overlay(1)));
        o.draw(&mut f, &art, &s);
        png(&f, "ltlist");
        let lts = crate::overlays::lieutenants(&s.world, usize::from(s.world.values.g_505));
        let l = o.wins.lt_list.as_ref().expect("the lieutenant list window");
        assert_eq!((l.geom.x, l.geom.y), (400, 0x46));
        assert_eq!(l.selected(), lts.first().copied());
        if lts.len() > 1 {
            // expand the list (a press on it), then choose the second row
            let (lx, ly, _, _) = l.list_rect(&art);
            assert!(o.wins_press(&art, &mut s, lx + 10, ly + 8));
            let rh = crate::msgbox::line_height(&art.font) + 2;
            assert!(o.wins_press(&art, &mut s, lx + 10, ly + 3 + rh + rh / 2));
            assert_eq!(o.wins.lt_list.as_ref().unwrap().selected(), Some(lts[1]));
            assert_eq!(crate::overlays::selected_lieutenant(&s.world), Some(lts[1]));
        }
        // the close box: flag 8 off
        let g = o.wins.lt_list.as_ref().unwrap().geom;
        let b = crate::windrag::Borders::of(&art);
        assert!(o.wins_press(&art, &mut s, g.x + b.left + 4, g.y + 4));
        assert!(o.wins.lt_list.is_none() && !o.map.overlay.has(Overlay::LieutenantArea));
        crate::overlays::set_lieutenant(0);
    }

    /// Run 34 K: the binder rings of the left page record (file 1 #0, x 410..432) are drawn over the right page's
    /// map window (it lies behind the organiser); the Lieutenants page without a lieutenant is 0x46FD00's page:
    /// no card, the tabs disabled, Reports pressed and Orders disabled, the map on the right page.
    #[test]
    fn rings_and_page_without_lieutenant() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() || crate::org_rec::lt_tabs().is_none() {
            return;
        }
        let Some(oa) = org_art::get() else { return };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let sp = oa.sprite(org_art::file::LT_LEFT1, 0).unwrap();
        let (x, y) = (424, 302);
        let i = ((y - 48 - i32::from(sp.y)) * i32::from(sp.w) + x - 55 - i32::from(sp.x)) as usize;
        assert_ne!(sp.pixels[i], 0, "a ring pixel of the left page record");
        assert_eq!(f.px[(y * 800 + x) as usize], oa.rgb[usize::from(sp.pixels[i])], "the ring over the map");
        // no lieutenant: the gang's lieutenant lists emptied
        let g = super::super::player_gang(&s);
        for l in ["t1f_a", "t1f_b"] {
            if let Some(list) = s.world.obj_mut(g).children.iter_mut().find(|c| c.field == l) {
                list.ids.clear();
            }
        }
        assert!(o.card_lt(&s).is_none());
        o.draw(&mut f, &art, &s);
        png(&f, "no_lt");
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Person(_) | Btn::Act(_) | Btn::LtPay | Btn::LtDemote)), "no card / front-end rows");
        assert!(find(&o, Btn::Rep(super::super::reports::RepBtn::Reports)).is_some());
        assert!(find(&o, Btn::Rep(super::super::reports::RepBtn::Orders)).is_none());
        assert!(find(&o, Btn::LtMap(MapBtn::Client)).is_some(), "the map on the right page");
        let _ = &mut s;
    }

    /// Run 34 K: at 640 × 480 the City Plan's Rooftop View pick works on the 640 window (frame pixels, the 640 record
    /// (325, 40) 273 × 419) and opens the Rooftop window there centred on the rectangle's centre. (No 640 draw here:
    /// `org_art::select` is a process-wide switch the parallel tests share; the headless driver draws it.)
    #[test]
    fn plan_pick_at_640() {
        let Some((_, s)) = setup() else { return };
        if recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.set_lt_right(2);
        o.small = true;
        let mut v = plan::View { x: 325, y: 40, w: 273, h: 419, sx: 0, sy: 0 };
        v.centre(600, 300, &s.world);
        o.acc.view = Some(v);
        o.plan_pick_toggle(false);
        let p = o.ltmap.pick.expect("the pick at 640");
        assert_eq!(p.size, plan::Pick::size_for(273, 419, true));
        o.hover(450, 250);
        assert_eq!(o.ltmap.pick.unwrap().at, Some((450, 250)));
        let want = p.target(&v, 450, 250);
        assert!(o.plan_pick_press(&s, 450, 250, false));
        assert_eq!(o.lt_right(), 4);
        let r = o.ltmap.roof.as_ref().unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), opening_rect((325, 40, 273, 419)));
        let (cx, cy) = r.centre();
        assert!((cx - want.0).abs() <= 24 && (cy - want.1).abs() <= 24, "{cx},{cy} vs {want:?}");
    }

    /// Run 34 K: a building order's job card picks its target with a press on the right page's map (select mode 1,
    /// 0x5B6E90 / 0x7564E0): the building under the press goes on the card and its tiles are layer 4.
    #[test]
    fn job_card_picks_on_the_map() {
        let Some((art, mut s)) = setup() else { return };
        if recs().is_none() || crate::rooftop::art().is_none() || super::super::jobcard::recs().is_none() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let buy = sim::order_issue::CARD_KINDS.iter().position(|k| k.1 == sim::order_issue::TargetClass::Building).unwrap();
        o.ord_open_kind(&s, sim::order_issue::CARD_KINDS[buy].0);
        o.draw(&mut f, &art, &s);
        // a building tile in view
        let v = o.ltmap.roof.clone().unwrap();
        let g = super::super::player_gang(&s);
        let hit = (v.y + 10..v.y + v.h - 10).step_by(10).flat_map(|y| (v.x + 10..v.x + v.w - 10).step_by(10).map(move |x| (x, y))).find(|&(x, y)| {
            let (tx, ty) = v.tile_at(x, y);
            sim::order_issue::target_at(&s.world, g, sim::order_issue::CARD_KINDS[buy].0, tx, ty, None).is_some()
        });
        let (x, y) = hit.expect("a building in view");
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let (tx, ty) = v.tile_at(x, y);
        assert!(matches!(o.ord.picked, Some(sim::order_issue::Target::Building { x, y, .. }) if (i32::from(x), i32::from(y)) == (tx, ty)), "{:?}", o.ord.picked);
        assert!(o.map_layers(&s.world).l4.contains(&(tx, ty)));
        o.draw(&mut f, &art, &s);
        png(&f, "card_pick");
    }

    /// The records of right page 4 (`+0x13D8`) and the spread (`+0x13DC`) as decoded: the window rectangles, the
    /// tool group (746, 52) of MapScreen (file 4) with zones 0x30B.., the overlay group (747, 175) with zones
    /// 0x30E.., the button (718, 48) zone 0xAC and the pressed-item frame file 4 #28.
    #[test]
    fn map_page_records_from_exe() {
        let Some(exe) = exe() else { return };
        let r = Recs::load(&exe).unwrap();
        assert_eq!(r.right.0, [410, 51, 335, 523]);
        assert_eq!(r.spread.0, [56, 51, 689, 523]);
        assert_eq!(r.right.1, [325, 40, 273, 419]);
        assert_eq!(r.spread.1, [44, 40, 553, 419]);
        let t = r.tools.rec.r800;
        assert_eq!((t.x, t.y, t.file, t.bg, t.pressed, t.count, t.zone, t.tip), (746, 52, 4, 0, 1, 3, 0x30B, 217));
        let o = r.overlays.rec.r800;
        assert_eq!((o.x, o.y, o.file, o.bg, o.pressed, o.count, o.zone, o.tip), (747, 175, 4, 7, 8, 10, 0x30E, 220));
        assert_eq!((r.btn.r800.x, r.btn.r800.y, r.btn.r800.zone), (718, 48, 0xAC));
        assert_eq!((r.press.r800.file, r.press.r800.sprite), (4, 28));
    }
}
