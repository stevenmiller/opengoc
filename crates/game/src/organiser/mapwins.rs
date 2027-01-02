// SPDX-License-Identifier: GPL-3.0-or-later
//! The windows the organiser's map windows open in the organiser layer (run 34 piece K, Ghidra copy 17;
//! docs/systems/ui.md "Map pages"). They are separate windows over the organiser (screen coordinates), drawn after
//! the pages and given the presses first.
//!
//! - **The legend** (type 0x17 / 0xC, legend.rs) of Controlled Businesses / Building Types: the overlay toggles of
//!   the Rooftop / City Plan windows (0x754960 / 0x4EBF00, every map page) open it with the flag
//!   (`Window_open(400, 0x46, 0x80, 0x80)`); 0x414BA0 opens it again for each new map window (0x754960(0x20) /
//!   (0x100) when `+0x4570` has the flag); its close box sends message 1, which clears the flag (the view's slot 1
//!   0x755CE0); clearing the flag closes it (0x759DA0 command 0x800000 closes `+0x208` / `+0x20C`).
//! - **The lieutenant list** (type 3, vtable 0x781D60): the spreads' Lieutenant's Area (0x5E5920 → 0x754960(8),
//!   0x5E52D0 → 0x4EBF00(8), only while the gang has lieutenants, gang `+0x108`) opens it at (400, 70) 0x60 × 0x60.
//!   Slot 2 0x7006F0: the type-4 drop-down list (legend.rs `List`, style `{0x88, 3, 0xA8, 0xFB, 1, 6, 0x66, 0x66}`)
//!   with a row `"%s" %s` (nickname, surname; exe 0x7BD8D8) per entry of the gang list `+0xFC` ("None" without one,
//!   `+0x144` = 1), row 0 selected; the client (max(list w, 0x46) + 8, list h + 0x48), the list at (frame x + 8,
//!   client y + 0x46); the client surface `+0x13C` filled with palette 0xFF (0x738650) and the selected
//!   lieutenant's card portrait (0x53F130) at (4, 4) (0x700B30 redraws it when the selection changes). The view
//!   reads the selection every draw (0x756FE0: `+0x1E0` = 0x700B30 while `+0x1DC` is set) as the overlay's
//!   lieutenant. Update 0x700CF0: the close box (zone 400) closes it with message 1 → flag 8 off (0x755CE0). Help
//!   0x700AA0: 0x209 on the client and title (zones 9 / 0x192). Leaving the spread for another left page closes it
//!   (0x414BA0: `param_2` != 2 with flag 8, message 0x20 / −1); the flag stays.
//! - **The building window** (type 10, building_win.rs): the Rooftop window's press on its place label, or the
//!   second press of a double click on the labelled place (0x754420 → `Popups_add_location` 0x752BD0). Up to ten stay
//!   open side by side (popups.rs), over every page of the visit; they take the mouse from the map below them.
//!
//! The type-3 window's ctor 0x700590 sets `+0x2C` = 1 (draggable), `+0x30` = 0 (not resizable), `+0x44` = 2 (the
//! frame style). `Window_open` 0x62CC00 puts a new window at the head of the z list (0x414BA0 sends the organiser
//! and the map window back with 0x62E620 for that reason), so a later window lies in front: the windows here are
//! drawn and hit-tested in their opening order ([`MapWins::order`]). Their title bars drag them (slot 12 0x7360C0;
//! the building window's edges also resize it), as in the city layer.

use super::{Btn, Organiser, Page, PgBtn};
use crate::building_win::BuildingWin;
use crate::gfx::{Art, Frame};
use crate::legend::{self, Legend};
use crate::plan::Overlay;
use crate::session::Session;
use crate::windrag::{Borders, Geom};
use sim::world::{ObjId, World};

/// The lieutenant list's `Window_open(400, 0x46, 0x60, 0x60)`.
pub(super) const LT_AT: (i32, i32) = (400, 0x46);
const LT_OPEN: (i32, i32) = (0x60, 0x60);
/// The type-3 window's frame style `+0x44` (ctor 0x700590).
const LT_STYLE: i32 = 2;
/// The client surface's fill (0x738650 in 0x7006F0).
const LT_FILL: usize = 0xFF;

/// The lieutenant list window (type 3); also the city layer's (main.rs: the toolbar's Lieutenant's Area 0x6D →
/// 0x754960(8) / 0x4EBF00(8)).
pub struct LtList {
    pub geom: Geom,
    list: legend::List,
    /// `+0x11C`: the gang's lieutenants (the overlay's list, overlays.rs); empty = the row "None".
    lts: Vec<ObjId>,
    faces: crate::portrait::Cache,
}

/// One of the windows over the organiser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Win {
    Legend,
    LtList,
    /// The building window of this tile ([`BuildingWin::tile`]; a tile has one window at most).
    Building((i16, i16)),
}

/// The windows of the organiser's map windows.
#[derive(Default)]
pub(super) struct MapWins {
    pub legend: Option<Legend>,
    pub lt_list: Option<LtList>,
    /// The building windows, oldest first (the popup manager's slots `+0x80`).
    pub buildings: Vec<BuildingWin>,
    /// A legend / the list to open at the next draw (they are laid out with the font).
    pub legend_want: Option<legend::Variant>,
    pub lt_list_want: bool,
    /// The open windows back to front (the opening order: `Window_open` puts a new window at the head of the z list).
    pub order: Vec<Win>,
    /// Last presented crop in frame pixels (None for the whole screen).
    view: Option<(i32, i32, i32, i32)>,
    /// A title-bar drag or resize in progress.
    pub drag: Option<(Win, crate::windrag::Drag)>,
    /// The screen of the last draw (the drag limits).
    pub screen: (i32, i32),
    dims: Option<crate::popups::Dims>,
    /// The held mouse is over one of the windows ([`Organiser::held_over`]): the City Plan below has not got it.
    pub covered: bool,
}

impl MapWins {
    fn open(&self, w: Win) -> bool {
        match w {
            Win::Legend => self.legend.is_some(),
            Win::LtList => self.lt_list.is_some(),
            Win::Building(t) => self.building(t).is_some(),
        }
    }

    fn building(&self, tile: (i16, i16)) -> Option<&BuildingWin> {
        self.buildings.iter().find(|b| b.tile() == tile)
    }

    fn building_mut(&mut self, tile: (i16, i16)) -> Option<&mut BuildingWin> {
        self.buildings.iter_mut().find(|b| b.tile() == tile)
    }

    /// The front building window under frame (mx, my), as the press finds it.
    fn building_at(&self, mx: i32, my: i32) -> Option<&BuildingWin> {
        let front = self.order.iter().rev().filter_map(|&w| if let Win::Building(t) = w { self.building(t) } else { None });
        front.chain(&self.buildings).find(|b| b.zone(mx, my).is_some())
    }

    /// The z list: closed windows leave it, newly opened ones join it in front.
    fn sync_order(&mut self) {
        let buildings = self.buildings.iter().map(|b| Win::Building(b.tile()));
        let open: Vec<Win> = [Win::Legend, Win::LtList].into_iter().chain(buildings).filter(|&w| self.open(w)).collect();
        self.order.retain(|w| open.contains(w));
        for w in open {
            if !self.order.contains(&w) {
                self.order.push(w);
            }
        }
        if self.drag.is_some_and(|(w, _)| !self.open(w)) {
            self.drag = None;
        }
    }

    fn geom(&self, art: &Art, w: Win) -> Option<Geom> {
        let _ = art;
        match w {
            Win::Legend => self.legend.as_ref().map(|l| l.geom),
            Win::LtList => self.lt_list.as_ref().map(|l| l.geom),
            Win::Building(t) => self.building(t).and_then(|b| b.geom),
        }
    }

    fn set_geom(&mut self, art: &Art, w: Win, g: Geom, resize: bool) {
        match w {
            Win::Legend => {
                if let Some(l) = &mut self.legend {
                    l.set_geom(art, g, resize);
                }
            }
            Win::LtList => {
                if let Some(l) = &mut self.lt_list {
                    l.geom = g;
                }
            }
            Win::Building(t) => {
                if let Some(b) = self.building_mut(t) {
                    b.geom = Some(g);
                    b.resized |= resize;
                }
            }
        }
    }

    /// A press on a window's title bar (or the building window's edge) starts its drag (slot 12 0x7360C0 / 15).
    fn drag_begin(&mut self, art: &Art, w: Win, mx: i32, my: i32) -> bool {
        let (zone, resizable) = match w {
            // GU40 (an OpenGOC option, off by default): the legend's edges resize it
            Win::Legend => (self.legend.as_ref().and_then(|l| l.zone(art, mx, my)), Legend::resizable()),
            Win::LtList => (self.lt_list.as_ref().and_then(|l| l.zone(art, mx, my)), false),
            Win::Building(t) => (self.building(t).and_then(|b| b.zone(mx, my)), true),
        };
        let Some(mut d) = zone.and_then(|z| crate::windrag::Drag::begin(z, true, resizable, mx, my)) else { return false };
        if w == Win::Legend && d.resizing() {
            let Some(start) = self.geom(art, w) else { return false };
            let bounds = self.view.map_or((0, 0, self.screen.0, self.screen.1), |(x, y, w, h)| {
                crate::uiscale::runtime().edges_inner((x, y, x + w, y + h))
            });
            d.track_list(start, bounds);
        }
        self.drag = Some((w, d));
        true
    }

    /// The drag's step with the mouse at (mx, my) (`Window_update` 0x7368C0, slot 13 / 16); `end`: the release.
    fn drag_step(&mut self, art: &Art, mx: i32, my: i32, end: bool) {
        let Some((w, mut d)) = self.drag else { return };
        let Some(mut g) = self.geom(art, w) else {
            self.drag = None;
            return;
        };
        let _ = d.step(&mut g, Borders::of(art), self.screen, mx, my);
        self.set_geom(art, w, g, d.resizing());
        self.drag = if end { None } else { Some((w, d)) };
    }
}

/// The rows of 0x7006F0: `"%s" %s` (nickname, surname) per lieutenant.
fn lt_rows(w: &World, lts: &[ObjId]) -> Vec<String> {
    if lts.is_empty() {
        return vec!["None".into()];
    }
    lts.iter().map(|&l| crate::names::parts(w, l).map_or_else(String::new, |(_, nick, last)| format!("\"{nick}\" {last}"))).collect()
}

impl LtList {
    /// `Window_open` + slot 2 0x7006F0, the row of the overlay's lieutenant selected.
    pub fn open(art: &Art, s: &Session, screen: (i32, i32)) -> LtList {
        let w = &s.world;
        let lts = crate::overlays::lieutenants(w, usize::from(w.values.g_505));
        let mut list = legend::List::default();
        list.set_rows(art, lt_rows(w, &lts));
        if let Some(i) = crate::overlays::selected_lieutenant(w).and_then(|l| lts.iter().position(|&x| x == l)) {
            list.select(i);
        }
        // 0x738490: the list window's outer size as it is (collapsed: one row; the expanded list hangs below the
        // window, as the legend's does), then 0x738520(max(w, 0x46) + 8, h + 0x48)
        let (_, _, lw, lh) = list.rect(art, (0, 0));
        let mut geom = Geom::new(LT_AT.0, LT_AT.1, LT_OPEN.0, LT_OPEN.1, screen);
        geom.w = lw.max(0x46) + 8;
        geom.h = lh + 0x48;
        LtList { geom, list, lts, faces: Default::default() }
    }

    fn client(&self, art: &Art) -> (i32, i32) {
        let b = Borders::of(art);
        (self.geom.x + b.left, self.geom.y + b.title)
    }

    /// The list's frame top-left: (frame x + 8, client y + 0x46).
    fn list_at(&self, art: &Art) -> (i32, i32) {
        (self.geom.x + 8, self.client(art).1 + 0x46)
    }

    /// The list's frame (x, y, w, h) as it is now.
    #[cfg(test)]
    pub fn list_rect(&self, art: &Art) -> (i32, i32, i32, i32) {
        self.list.rect(art, self.list_at(art))
    }

    /// The selected lieutenant (0x700B30; none for the "None" row).
    pub fn selected(&self) -> Option<ObjId> {
        self.lts.get(self.list.selected()).copied()
    }

    /// The zone under (mx, my): the list's (+0x1000) or the window's (0x735820), None off it.
    pub fn zone(&self, art: &Art, mx: i32, my: i32) -> Option<u32> {
        if let Some(z) = self.list.hit(art, self.list_at(art), mx, my) {
            return Some(0x1000 + z);
        }
        match self.geom.hit(Borders::of(art), LT_STYLE, mx, my) {
            0 => None,
            z => Some(z),
        }
    }

    /// Help 0x700AA0 (the list's own 0x1F8).
    pub fn help(zone: u32) -> i32 {
        match zone {
            9 | 0x192 => 0x209,
            0x1009 | 0x1193 => 0x1F8,
            _ => 0,
        }
    }

    /// The list's thumb drag with the button held at `my`.
    pub fn held(&mut self, art: &Art, my: i32) {
        self.list.held_at(art, my);
    }

    /// The button's release.
    pub fn release(&mut self) {
        self.list.release();
    }

    /// The list's hover row at (mx, my).
    pub fn hover(&mut self, art: &Art, mx: i32, my: i32) {
        let at = self.list_at(art);
        self.list.hover_at(art, at, mx, my);
    }

    /// The frame, the client surface (palette 0xFF, the selected lieutenant's portrait at (4, 4)) and the list.
    pub fn draw(&mut self, f: &mut Frame, art: &Art, w: &World) {
        let g = self.geom;
        let saved = f.clip;
        if art.sprites.len() > 0x12 {
            crate::winframe::draw(f, &art.rgb, &art.sprites, g.x, g.y, g.w, g.h, LT_STYLE);
        }
        let (cx, cy) = self.client(art);
        f.fill(cx, cy, g.w, g.h, art.rgb[LT_FILL]);
        if let (Some(id), Some(oa)) = (self.selected(), crate::org_art::get()) {
            f.set_clip(cx, cy, cx + g.w, cy + g.h);
            self.faces.draw(f, &oa.rgb, w, id, cx + 4, cy + 4);
            f.clip = saved;
        }
        self.list.draw_at(f, art, self.list_at(art));
        f.clip = saved;
    }

    /// A press: the list (a chosen row is the overlay's lieutenant), the close box (true = closed), else taken.
    pub fn press(&mut self, art: &Art, mx: i32, my: i32) -> (bool, bool) {
        let z = self.zone(art, mx, my);
        if !matches!(z, Some(0x1000..=0x1FFF)) && self.list.is_expanded() {
            self.list.collapse();
        }
        match z {
            None => (false, false),
            Some(z @ 0x1000..=0x1FFF) => {
                let at = self.list_at(art);
                if self.list.press_at(art, at, z - 0x1000, my) {
                    if let Some(i) = self.selected().map(|_| self.list.selected()) {
                        crate::overlays::set_lieutenant(i);
                    }
                }
                (true, false)
            }
            Some(400) => (true, true),
            Some(_) => (true, false),
        }
    }
}

impl Organiser {
    /// Opens the lieutenant list window (0x754960(8) on a spread) at the next draw.
    pub(super) fn lt_list_open(&mut self, _s: &Session) {
        self.wins.lt_list_want = true;
    }

    /// `Popups_add_location` 0x752BD0 for map tile (tx, ty): its building window beside the open ones. A tile that has
    /// one gets none; with ten windows, or no free place on the screen, the oldest one shows the tile, where it is, in
    /// front (popups.rs). Measured in the original with ten open: 108 of 108 clicks here; in the week none opens.
    pub(super) fn building_open(&mut self, s: &mut Session, tx: i32, ty: i32) {
        use crate::popups::{place, Dims, Kind, Place, MAX};
        let Some(mut b) = BuildingWin::open(s, tx as i16, ty as i16) else { return };
        if self.wins.building(b.tile()).is_some() {
            return;
        }
        // the organiser's windows are in layer 1 (the staff buttons are usable there)
        // (over a rival's plans as over the city, without them, and the rest does nothing: rival_view.rs)
        b.layer = u8::from(!self.watch);
        b.look_only = self.watch;
        let (ox, oy) = self.wins_origin(self.wins.screen);
        b.opened_over = self.wins.buildings.iter().map(BuildingWin::place).map(|p| Place { x: p.x - ox, y: p.y - oy, ..p }).collect();
        let over: Vec<Option<Place>> = b.opened_over.iter().copied().map(Some).collect();
        let (w, h) = self.wins.screen;
        let full = over.len() >= MAX || (w > 0 && place(Kind::Location, &over, (w - ox, h - oy), self.wins.dims.unwrap_or(Dims::FALLBACK)).is_none());
        if full && !over.is_empty() {
            let old = self.wins.buildings.remove(0);
            (b.geom, b.resized) = (old.geom, old.resized);
        }
        self.wins.buildings.push(b);
    }

    /// GU48 can change the frame while building windows are still open over the options page.
    pub(crate) fn close_buildings_for_resize(&mut self) {
        self.wins.buildings.clear();
        self.wins.drag = None;
        self.wins.sync_order();
    }

    /// Where the windows' places start. The 1024 desk covers the whole frame. On wider desktops only the centred book
    /// is drawn: they start there, not in the empty margin.
    fn wins_origin(&self, screen: (i32, i32)) -> (i32, i32) {
        if matches!(screen, (0, 0) | (1024, 768)) { (0, 0) } else { (self.ox, self.oy) }
    }

    /// After a frame: the legend follows the flags (open with Controlled Businesses / Building Types while a map
    /// window was drawn), the list closes without flag 8 or off the spreads, the building window stays.
    pub(super) fn wins_frame_end(&mut self, map_drawn: bool) {
        let flags = self.map.overlay;
        let want = if !map_drawn {
            None
        } else if flags.has(Overlay::ControlledBusinesses) {
            Some(legend::Variant::Controlled)
        } else if flags.has(Overlay::BuildingTypes) {
            Some(legend::Variant::Types)
        } else {
            None
        };
        if self.wins.legend.as_ref().map(|l| l.variant) != want {
            self.wins.legend = None;
            self.wins.legend_want = want;
        }
        if !flags.has(Overlay::LieutenantArea) || self.page != Page::Maps {
            self.wins.lt_list = None;
        }
    }

    /// The windows over the organiser, after its pages (frame pixels; the 640 mapping off): opens a wanted legend,
    /// hands its selection and the list's to the overlays.
    pub(super) fn wins_draw(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let small = std::mem::replace(&mut f.small, false);
        let saved = f.clip;
        f.reset_clip();
        let screen = (f.w, f.h);
        if let Some(v) = self.wins.legend_want.take() {
            self.wins.legend = Some(Legend::open(art, &s.world, v, s.player() as u8, screen));
        }
        if std::mem::take(&mut self.wins.lt_list_want) && self.map.overlay.has(Overlay::LieutenantArea) {
            self.wins.lt_list = Some(LtList::open(art, s, screen));
        }
        if let Some(l) = &mut self.wins.legend {
            l.update(art, &s.world);
            crate::overlays::set_filter(l.selected_type());
            crate::overlays::set_mode(l.mode());
        }
        self.wins.screen = screen;
        self.wins.dims = Some(crate::popups::Dims::from_sprites(&art.sprites, &art.icons));
        self.wins.sync_order();
        // back to front in the opening order
        for w in self.wins.order.clone() {
            match w {
                Win::Legend => {
                    if let Some(l) = &mut self.wins.legend {
                        l.draw(f, art, crate::street_balloons::now_ms());
                    }
                }
                Win::LtList => {
                    if let Some(l) = &mut self.wins.lt_list {
                        l.draw(f, art, &s.world);
                    }
                }
                Win::Building(t) => {
                    let origin = self.wins_origin(screen);
                    if let (Some(b), None) = (self.wins.building_mut(t), &s.week_box) {
                        b.draw_at(f, art, s, origin);
                    }
                }
            }
        }
        f.clip = saved;
        f.small = small;
    }

    /// A left press at frame (mx, my) on the windows (front to back): true when one took it. A press on a title bar (the
    /// building window's edges) starts the window's drag; a pressed building window comes to the front (`Window_update`
    /// 0x7368C0), as in the city.
    pub fn wins_press(&mut self, art: &Art, s: &mut Session, mx: i32, my: i32) -> bool {
        self.wins.sync_order();
        for w in self.wins.order.clone().into_iter().rev() {
            if let Win::Building(t) = w {
                if self.wins.building(t).is_some_and(|b| b.zone(mx, my).is_some()) {
                    self.wins.order.retain(|&o| o != w);
                    self.wins.order.push(w);
                }
            }
            if self.wins.drag_begin(art, w, mx, my) {
                return true;
            }
            match w {
                Win::Building(t) => {
                    if let Some(b) = self.wins.building_mut(t) {
                        if b.click(s, mx, my) {
                            if b.closed {
                                self.wins.buildings.retain(|b| b.tile() != t);
                            }
                            return true;
                        }
                    }
                }
                Win::LtList => {
                    if let Some(l) = &mut self.wins.lt_list {
                        match l.press(art, mx, my) {
                            (true, true) => {
                                // message 1 → 0x755CE0: flag 8 off
                                self.wins.lt_list = None;
                                self.map.overlay.clear(Overlay::LieutenantArea);
                                return true;
                            }
                            (true, false) => return true,
                            _ => {}
                        }
                    }
                }
                Win::Legend => {
                    if let Some(l) = &mut self.wins.legend {
                        match l.press(art, &s.world, mx, my, crate::street_balloons::now_ms()) {
                            legend::Press::Taken => return true,
                            // message 1 → 0x755CE0 / 0x4F03E0: the overlay's flag goes off
                            legend::Press::Closed => {
                                let o = if l.variant == legend::Variant::Controlled { Overlay::ControlledBusinesses } else { Overlay::BuildingTypes };
                                self.wins.legend = None;
                                self.map.overlay.clear(o);
                                return true;
                            }
                            legend::Press::Miss => {}
                        }
                    }
                }
            }
        }
        false
    }

    /// The left button held at frame (mx, my): a window drag, the lists' thumb drags.
    pub fn wins_held(&mut self, art: &Art, mx: i32, my: i32) {
        if self.wins.drag.is_some() {
            self.wins.drag_step(art, mx, my, false);
            return;
        }
        if let Some(l) = &mut self.wins.legend {
            l.held(art, mx, my);
        }
        if let Some(l) = &mut self.wins.lt_list {
            l.list.held_at(art, my);
        }
        // holding Increase / Decrease Pay repeats (0x6B3DE0)
        // (the front window's: the press brought it up)
        let front = self.wins.order.iter().rev().find_map(|&w| if let Win::Building(t) = w { Some(t) } else { None });
        if let Some(b) = front.and_then(|t| self.wins.building_mut(t)) {
            b.held(mx, my, crate::street_balloons::now_ms());
        }
    }

    /// The left button's release (a window drag ends where the mouse is).
    pub fn wins_release(&mut self, art: &Art, s: &mut Session, mx: i32, my: i32) {
        if self.legend_drag_zone().is_some() {
            self.wins.drag_step(art, mx, my, true);
        } else {
            self.wins.drag = None;
        }
        if let Some(l) = &mut self.wins.legend {
            l.release();
        }
        if let Some(l) = &mut self.wins.lt_list {
            l.list.release();
        }
        // Return to Base / Yes / No act on the release (run 78 e, 0x6B3DE0)
        for b in &mut self.wins.buildings {
            b.release_at(s, mx, my);
            // Sack Hood's Yes: 0x686870 runs 0x50F510 first (run 78 g, clipboard.rs `remove_person`)
            if let Some(id) = b.sacked.take() {
                self.clip.remove_person(&s.world, s.player(), id);
            }
        }
    }

    /// GU40: keep the same display crop and mouse mapping throughout a resize. Otherwise
    /// drawing outside the book can change the zoom under a stationary pointer.
    pub fn stable_view(&mut self, view: Option<(i32, i32, i32, i32)>) -> Option<(i32, i32, i32, i32)> {
        if self.legend_drag_zone().is_none() {
            self.wins.view = view;
        }
        self.wins.view
    }

    pub fn legend_drag_zone(&self) -> Option<u32> {
        let (Win::Legend, drag) = self.wins.drag? else { return None };
        drag.resizing().then(|| drag.zone())
    }

    /// GU40: show the resize pointer on an exposed legend edge, not through another window.
    pub fn legend_resize_zone(&self, art: &Art, mx: i32, my: i32) -> Option<u32> {
        if !Legend::resizable() {
            return None;
        }
        if let Some((Win::Legend, drag)) = self.wins.drag {
            return Some(drag.zone());
        }
        for win in self.wins.order.iter().rev() {
            match win {
                Win::Building(t) if self.wins.building(*t).is_some_and(|b| b.zone(mx, my).is_some()) => return None,
                Win::LtList if self.wins.lt_list.as_ref().is_some_and(|l| l.zone(art, mx, my).is_some()) => return None,
                Win::Legend => return self.wins.legend.as_ref()?.zone(art, mx, my).filter(|z| (1..=8).contains(z)),
                _ => {}
            }
        }
        None
    }

    /// The mouse at frame (mx, my): the lists' hover rows.
    pub fn wins_hover(&mut self, art: &Art, mx: i32, my: i32) {
        if let Some(l) = &mut self.wins.legend {
            l.hover(art, mx, my);
        }
        if let Some(l) = &mut self.wins.lt_list {
            let at = l.list_at(art);
            l.list.hover_at(art, at, mx, my);
        }
    }

    /// The tooltip of the window over the organiser under frame (mx, my), front to back (UI_frame hit-tests the
    /// windows before the organiser): the legend's strip (0x544570), the building window (0x6B0CF0), none on the
    /// list; `Some(None)` over a window without one, `None` off them.
    pub fn wins_tooltip(&self, art: &Art, s: &Session, mx: i32, my: i32) -> Option<Option<(u16, (i32, i32))>> {
        for w in self.wins.order.iter().rev() {
            match w {
                Win::Legend => {
                    if let Some(l) = self.wins.legend.as_ref().filter(|l| l.zone(art, mx, my).is_some()) {
                        return Some(l.tooltip(art, mx, my));
                    }
                }
                Win::LtList => {
                    if self.wins.lt_list.as_ref().is_some_and(|l| l.zone(art, mx, my).is_some()) {
                        return Some(None);
                    }
                }
                Win::Building(t) => {
                    if let Some(b) = self.wins.building(*t).filter(|b| s.week_box.is_none() && b.zone(mx, my).is_some()) {
                        return Some(b.tooltip(mx, my));
                    }
                }
            }
        }
        None
    }

    /// The legend's edit box has the focus (it takes the keys).
    pub fn wins_focus(&self) -> bool {
        self.wins.legend.as_ref().is_some_and(|l| l.has_focus()) || self.opts.edit.as_ref().is_some_and(|e| e.focus) || self.team_focus()
    }

    /// A key for the legend's edit box, or the Save panel's name box (savename.rs: its event 9 goes to
    /// `Org_save_name_changed` 0x703630, the name `+0x4240` = the space-filled text, Accept on).
    /// The lieutenant card's team name box (teamname.rs) commits each change to the lieutenant.
    pub fn wins_key(&mut self, s: &mut Session, c: u32) {
        if self.team_focus() {
            self.team_key(s, c);
            return;
        }
        if let Some(e) = self.opts.edit.as_mut().filter(|e| e.focus) {
            if let Some(t) = e.key(c) {
                self.opts.name = Some(t);
            }
            return;
        }
        if let Some(l) = &mut self.wins.legend {
            l.key(&s.world, c, crate::street_balloons::now_ms());
        }
    }

    /// The help id of a window at frame (mx, my) (their slot 30), None off them.
    pub(super) fn wins_help(&self, art: &Art, s: &Session, mx: i32, my: i32) -> Option<i32> {
        if let Some(id) = self.wins.building_at(mx, my).filter(|_| s.week_box.is_none()).and_then(|b| b.help(mx, my)) {
            return Some(id);
        }
        if let Some(z) = self.wins.lt_list.as_ref().and_then(|l| l.zone(art, mx, my)) {
            return Some(LtList::help(z));
        }
        self.wins.legend.as_ref().and_then(|l| l.zone(art, mx, my)).map(Legend::help)
    }

    /// The help id under frame (mx, my) in help mode: a window over the organiser (its slot 30), a map window's
    /// client (0x1F5 / 500, ltmap.rs), else the organiser record's `+0x13BE` ([`Organiser::org_help`]).
    ///
    /// The organiser comes before the map windows (they lie behind it, `Window_open` 0x414BA0 sends them to the back):
    /// a record the organiser's hit test finds (the order verbs painted over the Rooftop window's left side, a
    /// disabled verb, the strip around them) gives its own `+0x13BE` (0 = the "no help" line, the hit tests clear it
    /// first, 0x58EFD0), and only where it finds none does the map window's client answer.
    pub fn help_at(&self, art: &Art, s: &Session, mx: i32, my: i32) -> i32 {
        use super::accountant::AccBtn;
        let on_record = !matches!(self.hit(mx, my), None | Some(Btn::LtMap(super::ltmap::MapBtn::Client) | Btn::Pg(PgBtn::MapClick) | Btn::Acc(AccBtn::MapClick)));
        self.wins_help(art, s, mx, my).or_else(|| if on_record { None } else { self.map_help(mx, my) }).unwrap_or_else(|| self.org_help(mx, my))
    }

    /// Run 78 e: some window of the organiser's layer takes frame (mx, my): a window over the organiser, a map
    /// window's client, or an organiser record whose hit test returns a zone (`Organiser_hit_test` 0x58EFD0 != 0).
    /// Otherwise `UI_frame` 0x62D850 finds no hovered window: the organiser is its layer's first window (opened at
    /// the back, `Window_open` 0x62CC00 puts later windows in front; its update never asks for the front, it does
    /// not run `Window_update` 0x7368C0), `Window_set_layer` 0x62ECA0 leaves only layer-1 windows active and the
    /// organiser's close shuts the layer's popups (0x753110), so nothing lies behind it. The press then reaches no
    /// window and the cursor is 9; in help mode the help is not opened and help mode stays on (only the hovered
    /// window's update runs the help press, `Window_update` / 0x5E4500 with `+0xC`).
    pub fn takes_mouse(&self, art: &Art, s: &Session, mx: i32, my: i32) -> bool {
        self.wins_help(art, s, mx, my).is_some() || self.wins_at(art, mx, my) || self.map_help(mx, my).is_some() || self.mouse_hit(mx, my).is_some()
    }

    /// The left button held over the organiser at frame (mx, my). A map window's update takes the held mouse only
    /// while it is the window under it (`+0xC`, 0x4ECB71): over a building window nothing starts or moves on the City
    /// Plan, and a drag that comes off it starts where it reaches the map.
    pub fn held_over(&mut self, art: &Art, mx: i32, my: i32) {
        self.wins.covered = self.wins_at(art, mx, my);
        self.held(mx, my);
        self.wins.covered = false;
    }

    pub(crate) fn front_table_open(&self) -> bool {
        self.wins.buildings.iter().any(BuildingWin::front_table_open)
    }

    /// A window is under frame (mx, my).
    pub fn wins_at(&self, art: &Art, mx: i32, my: i32) -> bool {
        self.wins.building_at(mx, my).is_some()
            || self.wins.lt_list.as_ref().is_some_and(|l| l.zone(art, mx, my).is_some())
            || self.wins.legend.as_ref().is_some_and(|l| l.zone(art, mx, my).is_some())
    }

    /// A one-line state of the windows for the headless runs.
    pub fn wins_summary(&self, s: &Session) -> String {
        let mut out = Vec::new();
        if let Some(l) = &self.wins.legend {
            out.push(l.summary(&s.world));
        }
        if let Some(l) = &self.wins.lt_list {
            out.push(format!(
                "lieutenant list: frame {},{} client {}x{}, {} rows, selected {:?}",
                l.geom.x,
                l.geom.y,
                l.geom.w,
                l.geom.h,
                l.lts.len(),
                l.selected().and_then(|id| crate::names::person(&s.world, id))
            ));
        }
        for b in &self.wins.buildings {
            out.push(format!("building window: tile {},{}", b.x, b.y));
        }
        out.join("; ")
    }
}

#[test]
fn gu40_legend_keeps_the_display_mapping_until_release() {
    use crate::windrag::Drag;
    let mut o = Organiser::new();
    let crop = Some((240, 60, 800, 600));
    let start = Geom::new(400, 70, 200, 120, (1280, 720));
    // Both directions: a window reaching the book edge must not zoom out; a
    // previously protruding window shrinking back into the book must not zoom in.
    for (shown, next) in [(crop, None), (None, crop)] {
        assert_eq!(o.stable_view(shown), shown);
        let mut d = Drag::begin(4, true, true, 607, 214).unwrap();
        d.track_list(start, (240, 60, 1040, 660));
        o.wins.drag = Some((Win::Legend, d));
        assert_eq!(o.stable_view(next), shown);
        o.wins.drag = None;
        assert_eq!(o.stable_view(next), next);
    }
}
