// SPDX-License-Identifier: GPL-3.0-or-later
//! The job card's target selection on the organiser's map windows (run 34 piece Q; docs/systems/ui.md "Job card
//! map picks"). The original keeps it in the organiser: the selectable grid `+0x2E08` (the map windows' layer 1),
//! the selection `+0x2DF8` (layer 4), the per-tile target table `+0x33DC` (targets.rs), the chosen person
//! `+0x3164`, the price `+0x3144` and the card flags `+0x2DD4` (a target is still needed), `+0x2DD5` (a location
//! card), `+0x3168` (a person card), `+0x3161` (the person is still needed), `+0x3184` (territory by blocks),
//! `+0x3169` (the recruit's person type); Confirm `+0x2DB9` is enabled while none of `+0x2DD4`, `+0x3140`,
//! `+0x314D`, `+0x3160`, `+0x3161`, `+0x316B` is set.
//!
//! - **Opening** (`Org_jobcard_open` 0x5B1D70 per class `+0x2DD0`): 0x5AB150 makes the class's list grid the
//!   selectable grid and fills the target table; the map windows get layer 1 = `+0x2E08` (message 3 / 1), layer 4
//!   = the cleared selection and the select mode (0x5B6E90 asks for a location, mode 1; 0x5B6FB0 for a person, mode
//!   5, 0x5B6DA0 for a territory, mode 3, or 4 / 7 with `+0x3184` (7 for Adjust protection)); Buy premises,
//!   Collect / Adjust protection and Patrol also turn the Territory overlay on (message 1 / 0x800); Collect /
//!   Adjust protection and Patrol start with the lieutenant's area selected (0x5B7800: his block grid `+0x164` as
//!   the inner 3 × 3 tiles of each block (0x5B0E10) AND the selectable grid), then 0x5B7AD0.
//! - **The map windows' presses** (the Rooftop window 0x754E30 / the City Plan 0x4EC770 in the organiser layer):
//!   a new press on the client in modes 1 / 5 (2: a block) runs 0x7564E0 (Rooftop, a tile) / 0x4ED9B0 (City Plan,
//!   a block: the block's selectable tiles; exactly one building (its tile count 0x528500) is selected, several
//!   send message 0x16 = the Rooftop View centred on the block); modes 3 / 4 / 7 drag the rectangle (0x755DA0 /
//!   0x4ED310) and its release runs 0x755FF0 (Rooftop: mode 3 toggles the rectangle's selectable tiles one by one,
//!   modes 4 / 7 whole blocks, visited from the rectangle's corner in steps of 5 tiles) / 0x4ED4F0 (City Plan: per
//!   block, a selected selectable tile clears the block, else its selectable tiles toggle). A tile that comes into /
//!   leaves the selection takes its building's tiles along (tile vt `+0x70` 0x528660 / 0x528930). Then message 0xC
//!   / 0xE → 0x5B7AD0.
//! - **0x5B7AD0** (selection changed): a person card with at most one building selected (0x5B0FE0 counts the
//!   anchors) takes the person of the first selected tile (0x411F90: the last set bit of the first non-zero byte)
//!   from the target table (0x5B85F0); a territory card says picked / pick a territory ("… / hood",
//!   "… / person"); a location card names the first selected tile's place ("Free site", "Go to <street>" (0x70A8A0,
//!   title case, a leading "on " cut) over rows 1..3, or the building's name vt `+0xF8`) and for Buy premises its
//!   price (vt `+0xE0`, "Cost $%i").
//! - **0x5B85F0** (a person given: by the table or a clipboard row): the selection becomes the person's tile and
//!   building (when its kind is 1..10, an illegal business only when known), row "%s %s" (0x5B8920; Bribe: "With
//!   $%i" of the person's vt `+0x64`, Donate: "$%i" of `Place_donation` 0x55EC80). Only Recruit and Intimidate
//!   send the map mode again. Person-only cards keep mode 5 (docs/BUGS.md GU5).
//! - **Confirm** (0x5B8DC0 builds the order head): a location card's place is `Tile_anchor` of the first selected
//!   tile (Go to: the mean cell 0x411FF0), a territory card's area is the selection's blocks (Collect / Adjust
//!   protection, Patrol, Explore, Ambush) or the selected tiles (Extort; Recruit and Intimidate without a person),
//!   a person card's target the person (Kidnap / Assault / Kill: his position too unless he stands in an unknown
//!   illegal business).
//!
//! Set up business (class 2: its business type panel, select mode 6, the front of an illegal business) is in
//! bizcard.rs. Not here: select mode 2 (0x5B8200: a City Plan block press for Buy premises with the clipboard row's
//! group / name, 0x5B0830; nothing in the shipped game sets mode 2), the Employ Police card (law_card.rs has its
//! mode 3).

use super::clipboard::{tile_ref, Ctx};
use super::law_card::building_vt70;
use super::targets::{self, TargetLists};
use crate::session::Session;
use formats::save::city::TileBody;
use formats::save::objects::{person::RouteHead, BitGrid};
use sim::plans::world::OrderCard;
use sim::plans::{self, gbit, gclear, gset};
use sim::world::{ObjData, ObjId, World};
use std::collections::HashMap;

fn select_person_text() -> &'static str {
    crate::org_art::exe_text_at(0x7A_4028, 64).unwrap_or("")
}

/// The map windows' select mode `+0x210` / `+0x1D8` of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    None,
    /// 1: a tile of layer 1 (its building).
    Location,
    /// 3: the dragged rectangle's tiles (City Plan: blocks).
    Tiles,
    /// 4: the dragged rectangle's blocks.
    Blocks,
    /// 5: a tile of layer 1, its person.
    Person,
    /// 7: as 4 (Adjust protection; the draws colour layer 1 by the block's protection level).
    Protection,
    /// 6 with the sub-kind `+0x1BC` / `+0x1DC` (Set up business, the business's size: 1 one tile, 3 three in a row,
    /// 8 the ring, 9 the inner 3 x 3): the Rooftop's hover rectangle and press (0x756790 / 0x756A60), the City
    /// Plan's block press (0x4ED9B0), message 0x12 -> 0x5B82F0 (bizcard.rs).
    Business(u8),
}

impl Mode {
    /// Modes 3 / 4 / 7 drag a rectangle (`+0x1B0` / `+0x194` = 1).
    pub fn drags(self) -> bool {
        matches!(self, Mode::Tiles | Mode::Blocks | Mode::Protection)
    }

    /// Modes 1 / 5 pick on the press.
    pub fn picks(self) -> bool {
        matches!(self, Mode::Location | Mode::Person)
    }

    /// The original's mode number.
    pub fn number(self) -> u8 {
        match self {
            Mode::None => 0,
            Mode::Location => 1,
            Mode::Tiles => 3,
            Mode::Blocks => 4,
            Mode::Person => 5,
            Mode::Protection => 7,
            Mode::Business(_) => 6,
        }
    }
}

/// What a City Plan press in modes 1 / 5 did (0x4ED9B0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlanPress {
    /// Not in layer 1 / not a picking mode.
    None,
    /// The selection changed (message 0xC).
    Changed,
    /// Several buildings in the block: message 0x16, the Rooftop View centred on the block's centre tile (map units).
    Zoom(i32, i32),
}

/// The job card's selection state (organiser `+0x2DF8`.., see the module header).
/// The target grid a job card's selectable grid came from (targets.rs): a class list n, or Set up business's lot
/// grid of a business size (0 = the block centres).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GridFrom {
    List(usize),
    Lot(u8),
}

#[derive(Debug, Clone)]
pub(super) struct CardSel {
    /// `+0x2DD0`.
    pub class: u8,
    /// The class's list (targets.rs), if any.
    pub list: Option<usize>,
    /// Which of the visit's target grids the selectable grid `layer1` was taken from (a given Buy premises or Set up
    /// business order takes its tiles out of that grid, orders.rs `drop_given_tiles`); `None` when it is not one.
    pub grid_from: Option<GridFrom>,
    /// `+0x2E08`, layer 1.
    pub layer1: BitGrid,
    /// `+0x2DF8`, layer 4.
    pub sel: BitGrid,
    /// `+0x33DC`.
    pub table: HashMap<(i32, i32), ObjId>,
    pub mode: Mode,
    /// `+0x2DD4`.
    pub needs: bool,
    /// `+0x2DD5`.
    pub location: bool,
    /// `+0x3168`.
    pub person_mode: bool,
    /// `+0x3161`.
    pub person_needed: bool,
    /// `+0x3184`.
    pub blocks: bool,
    /// `+0x3169`.
    pub recruit: u8,
    /// `+0x3164`.
    pub person: Option<ObjId>,
    /// `+0x3144`.
    pub price: i32,
    /// `+0x313C`: Adjust protection's level (0 Zero .. 4 Very high; 2 at the start).
    pub level: i32,
    /// Row texts set by the card (`+0x2DC0` / `+0x2DC4` / `+0x2DC8`); `None` keeps the card's default.
    pub rows: [Option<String>; 3],
    /// A "Go to <street>" text, wrapped over rows 1..3 at the draw (0x6A3910 by the row width).
    pub go_to: Option<String>,
    /// Confirm `+0x2DB9` (false = state 2).
    pub confirm: bool,
    /// `+0x3141`: the cost panel (job card member `+0x1FA`, the price and the gang's cash) after Buy premises' /
    /// Set up business's location.
    pub cost: bool,
    /// `+0x3138`: Adjust protection's level panel, its arrows' states `+0x3139` (down, zone 0xC5) / `+0x313A` (up,
    /// 0xC6).
    pub level_panel: bool,
    pub level_states: [u8; 2],
    /// Set up business (class 2, bizcard.rs).
    pub biz: Option<Box<super::bizcard::Biz>>,
    /// Fan edition (docs/fan_orders_qol.md, run 82 m): Collect protection's selectable tiles of the blocks another
    /// lieutenant's team already collects from (taken out of layer 1, drawn grey). Empty in the Legacy edition.
    pub taken: Vec<(i32, i32)>,
}

impl CardSel {
    /// 0x5B1D70: the card's map selection. Audit and Bribe Officials use the same
    /// person mode as the lieutenant's orders (0x5B2F59 / 0x5B3054).
    pub fn open(w: &World, t: &TargetLists, class: u8, lt: Option<ObjId>, plan: Option<&sim::order_issue::PlanLine>) -> Option<CardSel> {
        if class == 2 {
            return Some(CardSel::open_biz(w, t));
        }
        let recruit = plan.map_or(0x1D, |p| p.recruit_type);
        let n = targets::class_list(class, recruit)?;
        let layer1 = t.grids[n].clone();
        let table = targets::target_table(w, &t.lists[n], &layer1);
        let mut c = CardSel {
            class,
            list: Some(n),
            grid_from: Some(GridFrom::List(n)),
            layer1,
            sel: targets::tile_grid(w),
            table,
            mode: Mode::None,
            needs: false,
            location: false,
            person_mode: false,
            person_needed: false,
            blocks: false,
            recruit: 0,
            person: None,
            price: 0,
            level: plan.filter(|_| class == 5).map_or(2, |p| p.money),
            rows: [None, None, None],
            go_to: None,
            confirm: false,
            cost: false,
            level_panel: false,
            level_states: [0, 0],
            biz: None,
            taken: Vec::new(),
        };
        match class {
            // 0x5B6E90 asks for a location, mode 1
            1 | 3 | 6 | 8 | 0xC | 0x10 | 0x12 | 0x14 | 0x15 => {
                c.needs = true;
                c.location = true;
                c.mode = Mode::Location;
                c.rows[1] = Some(formats::tables::ui_text::exe(0x7A4058).into());
            }
            // 0x5B7800 + 0x5B7AD0, then 0x5B7040 (mode 4 / 7); Adjust protection: level 2, the normal level label (0x5B7250)
            4 | 5 | 9 => {
                c.blocks = true;
                c.mode = if class == 5 { Mode::Protection } else { Mode::Blocks };
                if class == 5 {
                    // `+0x313C` = 2, both arrows 0, the panel `+0x3138` on (0x5B7250 the row)
                    c.rows[2] = Some(level_text(c.level).into());
                    c.level_panel = true;
                }
                if let Some(lt) = lt {
                    c.preselect(w, lt);
                }
                c.changed_quiet(w);
            }
            // 0x5B6FB0 asks for a person, mode 5
            7 | 0xD | 0x11 | 0x13 | 0x16 | 0x18 | 0x19 => {
                c.person_needed = true;
                c.person_mode = true;
                c.mode = Mode::Person;
                c.rows[1] = Some(c.person_prompt(w).into());
            }
            // 0x5B6DA0 with `+0x3184` set: mode 4
            10 | 0x17 => {
                c.needs = class == 10;
                c.blocks = true;
                c.mode = Mode::Blocks;
                c.rows[1] = Some(formats::tables::ui_text::exe(0x7A4014).into());
            }
            0xB => {
                c.person_needed = true;
                c.needs = true;
                c.person_mode = true;
                c.recruit = recruit;
                c.mode = Mode::Tiles;
                c.rows[1] = Some(formats::tables::ui_text::exe(if recruit == 0x1D { 0x7A3FFC } else { 0x7A4014 }).into());
                // 0x5B1D70 -> 0x5BB4C0: rows 2 / 4 of the person type
                c.recruit_rows();
            }
            0xE => {
                c.person_needed = true;
                c.needs = true;
                c.person_mode = true;
                c.mode = Mode::Tiles;
                c.rows[1] = Some(select_person_text().into());
            }
            0xF => {
                c.needs = true;
                c.mode = Mode::Tiles;
                c.rows[1] = Some(formats::tables::ui_text::exe(0x7A4014).into());
            }
            _ => return None,
        }
        Some(c)
    }

    /// Buy premises, Collect / Adjust protection and Patrol turn the Territory overlay on (message 1 / 0x800).
    pub fn shows_territory(class: u8) -> bool {
        matches!(class, 1 | 4 | 5 | 9)
    }

    /// 0x5B7800: the lieutenant's area (`+0x164` blocks as inner tiles, 0x5B0E10) AND the selectable grid.
    /// Fan edition (docs/fan_orders_qol.md, run 82 m): the blocks of `blocks` (block grid cells) leave the selectable
    /// grid and the selection; their selectable tiles become [`CardSel::taken`]. Then the card's rows again.
    pub(super) fn exclude_taken(&mut self, w: &World, blocks: &[(i32, i32)]) {
        for &(bx, by) in blocks {
            for y in by * 5..by * 5 + 5 {
                for x in bx * 5..bx * 5 + 5 {
                    if gbit(&self.layer1, x, y) {
                        self.taken.push((x, y));
                        gclear(&mut self.layer1, x, y);
                    }
                    gclear(&mut self.sel, x, y);
                }
            }
        }
        self.table.retain(|&(x, y), _| gbit(&self.layer1, x, y));
        self.changed_quiet(w);
    }

    fn preselect(&mut self, w: &World, lt: ObjId) {
        let ObjData::T1F(p) = &w.obj(lt).data else { return };
        let g = &p.grid;
        for by in 0..g.h as i32 {
            for bx in 0..g.w as i32 {
                if gbit(g, bx, by) {
                    for y in by * 5 + 1..by * 5 + 4 {
                        for x in bx * 5 + 1..bx * 5 + 4 {
                            if gbit(&self.layer1, x, y) {
                                gset(&mut self.sel, x, y);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Confirm `+0x2DB9`: enabled when no "still needed" flag is set (the flags this port has).
    pub(super) fn update_confirm(&mut self) {
        let biz = self.biz.as_ref().is_some_and(|b| b.need_location || b.need_front);
        self.confirm = !(self.needs || self.person_needed || biz);
    }

    /// Adds / takes the building's other tiles of (x, y) to / from the selection (tile vt `+0x70` 0x528660 /
    /// 0x528930; kinds 1..10 by vt `+0x20`).
    fn building(&mut self, w: &World, x: i32, y: i32, on: bool) {
        if !(1..=10).contains(&kind(w, x, y)) {
            return;
        }
        let civic = (self.class == 7 && targets::civic_donation(w, x, y)).then(|| anchor(w, x, y));
        for (tx, ty) in building_vt70(w, x, y) {
            // The usual kind-8 footprint covers the whole block. A custom map
            // may also have a different municipal building on that block.
            if civic.is_some_and(|at| anchor(w, tx, ty) != at) {
                continue;
            }
            if on {
                gset(&mut self.sel, tx, ty);
            } else {
                gclear(&mut self.sel, tx, ty);
            }
        }
    }

    /// 0x7564E0 on the Rooftop window: a press on tile (x, y) in modes 1 / 5 (a layer-1 tile becomes the selection
    /// with its building, or leaves it when selected). Returns whether the selection was touched (message 0xC).
    pub fn roof_press(&mut self, w: &World, x: i32, y: i32) -> bool {
        let (tw, th) = targets::tile_dims(w);
        if !self.mode.picks() || x < 0 || y < 0 || x >= tw || y >= th || !gbit(&self.layer1, x, y) {
            return false;
        }
        if gbit(&self.sel, x, y) {
            gclear(&mut self.sel, x, y);
            self.building(w, x, y, false);
        } else {
            self.sel = targets::tile_grid(w);
            gset(&mut self.sel, x, y);
            self.building(w, x, y, true);
        }
        true
    }

    /// 0x755FF0 on the Rooftop window: the release of the drag rectangle (tiles x0..=x1, y0..=y1, clamped). Mode 3
    /// toggles each layer-1 tile (then the building tiles of those that came in / went out); modes 4 / 7 toggle
    /// the layer-1 tiles of the blocks met from the corner (x0, y0) in steps of 5 tiles. Returns whether it ran
    /// (message 0xE).
    pub fn roof_release(&mut self, w: &World, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let (tw, th) = targets::tile_dims(w);
        let cx = |v: i32| v.clamp(0, tw - 1);
        let cy = |v: i32| v.clamp(0, th - 1);
        let (x0, x1, y0, y1) = (cx(x0), cx(x1), cy(y0), cy(y1));
        match self.mode {
            Mode::Tiles => {
                let mut done = Vec::new();
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        if gbit(&self.layer1, x, y) {
                            toggle(&mut self.sel, x, y);
                            done.push((x, y, gbit(&self.sel, x, y)));
                        }
                    }
                }
                for (x, y, on) in done {
                    self.building(w, x, y, on);
                }
                true
            }
            Mode::Blocks | Mode::Protection => {
                let mut y = y0;
                while y <= y1 {
                    let mut x = x0;
                    while x <= x1 {
                        let (bx, by) = (x / 5 * 5, y / 5 * 5);
                        for tx in bx..bx + 5 {
                            for ty in by..by + 5 {
                                if gbit(&self.layer1, tx, ty) {
                                    toggle(&mut self.sel, tx, ty);
                                }
                            }
                        }
                        x += 5;
                    }
                    y += 5;
                }
                true
            }
            _ => false,
        }
    }

    /// 0x4ED9B0 on the City Plan: a press on block (bx, by) in modes 1 / 5. The block's selected selectable tiles
    /// leave the selection; its other selectable tiles are counted (the selection is cleared at the first one).
    /// None: message 0xC; exactly the tile count (0x528500) of the first one's building: that tile and its building
    /// are selected, message 0xC; more: message 0x16 (the Rooftop View on the block's centre).
    pub fn plan_press(&mut self, w: &World, bx: i32, by: i32) -> PlanPress {
        let (tw, th) = targets::tile_dims(w);
        if !self.mode.picks() || bx < 0 || by < 0 || bx * 5 >= tw || by * 5 >= th {
            return PlanPress::None;
        }
        let mut cleared = false;
        let (mut n, mut size, mut first) = (0, 0, None);
        for y in by * 5..by * 5 + 5 {
            for x in bx * 5..bx * 5 + 5 {
                if !gbit(&self.layer1, x, y) {
                    continue;
                }
                if gbit(&self.sel, x, y) {
                    gclear(&mut self.sel, x, y);
                    continue;
                }
                if !cleared {
                    self.sel = targets::tile_grid(w);
                    cleared = true;
                }
                if size == 0 {
                    first = Some((x, y));
                    let k = kind(w, x, y);
                    if (1..=10).contains(&k) {
                        size = building_size(w, x, y);
                        if k == 7 && charity(w, x, y) == 1 {
                            size = 3;
                        }
                    }
                }
                n += 1;
            }
        }
        if n == 0 || n == size {
            if let Some((x, y)) = first.filter(|_| n > 0) {
                gset(&mut self.sel, x, y);
                self.building(w, x, y, true);
            }
            return PlanPress::Changed;
        }
        PlanPress::Zoom((bx * 5 + 2) * 0x60 + 0x30, (by * 5 + 2) * 0x60 + 0x30)
    }

    /// 0x4ED4F0 on the City Plan: the release of the drag rectangle (blocks bx0..=bx1, by0..=by1, clamped) in modes
    /// 3 / 4 / 7: a block with a selected selectable tile is cleared, else its selectable tiles toggle (message 0xE).
    pub fn plan_release(&mut self, w: &World, bx0: i32, by0: i32, bx1: i32, by1: i32) -> bool {
        if !self.mode.drags() {
            return false;
        }
        let (tw, th) = targets::tile_dims(w);
        let (nbw, nbh) = (tw / 5, th / 5);
        let (x0, x1) = (bx0.min(bx1).clamp(0, nbw - 1), bx0.max(bx1).clamp(0, nbw - 1));
        let (y0, y1) = (by0.min(by1).clamp(0, nbh - 1), by0.max(by1).clamp(0, nbh - 1));
        for by in y0..=y1 {
            for bx in x0..=x1 {
                let tiles: Vec<(i32, i32)> = (by * 5..by * 5 + 5).flat_map(|y| (bx * 5..bx * 5 + 5).map(move |x| (x, y))).collect();
                let any = tiles.iter().any(|&(x, y)| gbit(&self.layer1, x, y) && gbit(&self.sel, x, y));
                for (x, y) in tiles {
                    if any {
                        gclear(&mut self.sel, x, y);
                    } else if gbit(&self.layer1, x, y) {
                        toggle(&mut self.sel, x, y);
                    }
                }
            }
        }
        true
    }

    /// 0x5B7AD0 without the parts that need the session (the opening's call).
    fn changed_quiet(&mut self, w: &World) {
        if !self.location && !self.person_mode {
            let empty = plans::gcount(&self.sel) == 0;
            self.needs = empty;
            self.rows[1] = Some(if empty { formats::tables::ui_text::exe(0x7A4014) } else { formats::tables::ui_text::exe(0x7A417C) }.into());
            self.update_confirm();
        } else {
            let _ = w;
        }
    }

    /// 0x5B7AD0: the card after a change of the selection (see the module header).
    pub fn changed(&mut self, s: &mut Session) {
        self.changed_with_quote(s, None);
    }

    fn person_prompt(&self, w: &World) -> &'static str {
        if self.class == 7 && w.city_rules.civic_donations {
            "Charity, school or hospital"
        } else {
            formats::tables::ui_text::exe(0x7A4078)
        }
    }

    fn changed_with_quote(&mut self, s: &mut Session, quote: Option<i32>) {
        if self.class == 7 && s.world.city_rules.civic_donations {
            if let Some((x, y)) = first_bit(&self.sel).filter(|&(x, y)| targets::civic_donation(&s.world, x, y)) {
                // Use a place-only order, like the computer's Donate (0x4B35F0).
                self.person = None;
                self.person_needed = false;
                self.needs = false;
                self.cost = true;
                self.price = quote.unwrap_or_else(|| place_donation(&s.world, x, y));
                self.rows[1] = Some(sim::news::tile_name(&s.world, x, y));
                self.rows[2] = Some(format!("${}", self.price));
                self.update_confirm();
                return;
            }
        }
        if self.person_mode && anchors(&s.world, &self.sel) < 2 && self.class != 0xB {
            match first_bit(&self.sel) {
                None => {
                    self.set_person(s, None);
                    if self.class == 0xE {
                        self.needs = true;
                        self.rows[1] = Some(select_person_text().into());
                    }
                }
                Some(t) => {
                    self.needs = false;
                    let p = self.table.get(&t).copied();
                    self.set_person(s, p);
                }
            }
            self.update_confirm();
            return;
        }
        if !self.location {
            if plans::gcount(&self.sel) != 0 {
                self.rows[1] = Some(formats::tables::ui_text::exe(0x7A417C).into());
                self.needs = false;
                if matches!(self.class, 0xE | 0xB) {
                    self.person_needed = false;
                    self.person = None;
                }
            } else {
                self.needs = true;
                self.rows[1] = Some(
                    if !self.person_mode {
                        formats::tables::ui_text::exe(0x7A4014)
                    } else if self.class == 0xB {
                        formats::tables::ui_text::exe(0x7A3FFC)
                    } else {
                        select_person_text()
                    }
                    .into(),
                );
            }
            self.update_confirm();
            return;
        }
        if self.class == 0xC {
            self.rows[0] = Some("Go to".into());
            self.rows[2] = Some(String::new());
        }
        self.go_to = None;
        let Some((x, y)) = first_bit(&self.sel) else {
            self.needs = true;
            self.rows[1] = Some(formats::tables::ui_text::exe(0x7A4058).into());
            // (0x5B7AD0: the cost panel `+0x3141` off)
            self.cost = false;
            self.rows[2] = Some(String::new());
            self.price = 0;
            self.update_confirm();
            return;
        };
        let w = &s.world;
        let k = kind(w, x, y);
        if k < 2 {
            if k == 1 {
                self.rows[1] = Some(formats::tables::ui_text::exe(0x7A41B0).into());
            } else {
                self.go_to = Some(format!("Go to {}", street_text(w, x, y)));
            }
        } else {
            self.rows[1] = Some(Ctx::new(w, s.player()).building_name(x, y));
        }
        self.needs = false;
        self.update_confirm();
        if self.class == 1 {
            // the cost panel `+0x3141` (a new order's card)
            self.cost = true;
            // vt +0xE0(game +0x505) of the first selected tile (a linked part answers its anchor's)
            self.price = quote.unwrap_or_else(|| {
                if !(1..=10).contains(&k) {
                    return 0;
                }
                let (ax, ay) = Ctx::new(&s.world, s.player()).fwd(x, y);
                sim::tick::order_business::premises_price(&mut s.world, ax, ay)
            });
            if self.price != 0 {
                self.rows[2] = Some(format!("Cost ${}", self.price));
            }
        }
    }

    /// 0x5B10E0 zones 0x2F2 / 0x2F3 / 0x2F4 on a Recruit card (class 0xB): another person type `+0x3169` (0x1A
    /// accountant, 0x1B lawyer, 0x1D hood; owner report 2026-11-10 P3: the port had only hoods). The selection is
    /// emptied (0x602FD0), the type's list (0x10 / 0x11 / 0xF, 0x5AB150) becomes the selectable grid and target
    /// table, the person is dropped (0x5B85F0(0), asks for a person again) and the prompt is 0x5B6DA0's
    /// (a territory or hood for hoods, else a territory). Returns whether the type changed.
    pub fn set_recruit(&mut self, w: &World, t: &TargetLists, ty: u8) -> bool {
        if self.class != 0xB || self.recruit == ty || !matches!(ty, 0x1A | 0x1B | 0x1D) {
            return false;
        }
        let Some(n) = targets::class_list(0xB, ty) else { return false };
        self.recruit = ty;
        self.list = Some(n);
        self.grid_from = Some(GridFrom::List(n));
        self.layer1 = t.grids[n].clone();
        self.table = targets::target_table(w, &t.lists[n], &self.layer1);
        self.sel = targets::tile_grid(w);
        self.person = None;
        self.person_needed = true;
        self.needs = true;
        self.rows[1] = Some(if ty == 0x1D { formats::tables::ui_text::exe(0x7A3FFC) } else { formats::tables::ui_text::exe(0x7A4014) }.into());
        self.recruit_rows();
        self.update_confirm();
        true
    }

    /// `Recruit_type_rows` 0x5BB570 (via 0x5BB4C0 / 0x5B10E0 / 0x5B85F0) on a Recruit card: row 2 `+0x2DC0` names
    /// the person type `+0x3169` (an accountant 0x1A, a lawyer 0x1B, a hood 0x1D),
    /// row 4 `+0x2DC8` is emptied; any other type gives "Recruit" / "Select type" (never reached: the type is
    /// always one of the three). 0x5BB570's second output (the hood skill names " (Arson)" .. for its argument,
    /// always 4) is not read by its callers.
    fn recruit_rows(&mut self) {
        let (r2, r4) = recruit_labels(self.recruit);
        self.rows[0] = Some(r2.into());
        self.rows[2] = Some(r4.into());
    }

    /// 0x5B85F0: the card's person (from the target table or a clipboard row; only on a person card).
    pub fn set_person(&mut self, s: &Session, p: Option<ObjId>) {
        self.set_person_with_quote(s, p, None);
    }

    fn set_person_with_quote(&mut self, s: &Session, p: Option<ObjId>, quote: Option<i32>) {
        if !self.person_mode {
            return;
        }
        self.sel = targets::tile_grid(&s.world);
        let p = p.filter(|&p| !s.world.is_removed(p));
        let Some(p) = p else {
            self.person = None;
            self.rows[1] = Some(self.person_prompt(&s.world).into());
            self.person_needed = true;
            if self.class == 0xE {
                self.needs = true;
            }
            if matches!(self.class, 0x19 | 0xD | 7) {
                // 0x5B8920 without a person: price 0, the cost `+0x3141` and level `+0x3138` panels off
                self.rows[2] = Some(String::new());
                self.price = 0;
                self.cost = false;
                self.level_panel = false;
            }
            self.update_confirm();
            return;
        };
        if let Some((x, y)) = targets::obj_pos(&s.world, p) {
            let w = &s.world;
            let k = kind(w, x, y);
            if (1..=10).contains(&k) && (k != 2 || Ctx::new(w, s.player()).tile_known(x, y, w.values.g_505)) {
                gset(&mut self.sel, x, y);
                self.building(w, x, y, true);
            }
        }
        self.person = Some(p);
        // 0x5B8920: "%s %s", the bribe / donation money. Any person type is priced by its vt `+0x64` (run 47 J:
        // the non-officials of list 0xD (citizens 0x10, religious leaders 0x18, reporters 0x23 and their people
        // 0x19) too; the order is Bribe 0x11, `tick::order_business::bribe_step`), and the cost panel `+0x3141`
        // (price and the gang's cash, `Org_draw_common_left` 0x471280) comes on for every picked person, also
        // with price 0.
        self.rows[1] = Some(super::orders::target_text(s, Some(sim::order_issue::Target::Person(p))));
        self.person_needed = false;
        if matches!(self.class, 0xD | 0x19 | 7) {
            self.cost = true;
        }
        match self.class {
            0xD | 0x19 => {
                self.price = quote.unwrap_or_else(|| sim::tick::lawyer_orders::bribe_price(&s.world, p, s.player() as u8));
                if self.price != 0 {
                    self.rows[2] = Some(format!("With ${}", self.price));
                }
            }
            7 => {
                self.price = quote.unwrap_or_else(|| {
                    s.world.obj(p).data.actor().map_or(0, |a| place_donation(&s.world, i32::from(a.f_3e), i32::from(a.f_3f)))
                });
                if self.price != 0 {
                    self.rows[2] = Some(format!("${}", self.price));
                }
            }
            _ => {}
        }
        if self.class == 0xE {
            self.needs = false;
        }
        if self.class == 0xB {
            // 0x5B85F0 with a person: the type `+0x3169` = 0x1D and its rows (0x5BB570)
            self.recruit = 0x1D;
            self.needs = false;
            self.recruit_rows();
        }
        // 0x5B85F0: only the two area-or-person cards resend the tile mode. The others skip to 0x5B88B6.
        if matches!(self.class, 0xB | 0xE) {
            self.mode = Mode::Tiles;
        }
        self.update_confirm();
    }

    /// The selection's tiles (layer 4).
    pub fn sel_cells(&self) -> Vec<(i32, i32)> {
        targets::cells(&self.sel)
    }

    /// The selectable tiles (layer 1).
    pub fn layer1_cells(&self) -> Vec<(i32, i32)> {
        targets::cells(&self.layer1)
    }

    /// 0x5B8DC0: the order head of the card (`kind` = the order's `crime.txt` type, the card's men / option flags
    /// / money) from the selection and the person.
    pub fn order_card(&self, w: &World, order_kind: u8, men: u8, flags: u16, money: i32) -> OrderCard {
        let mut c = OrderCard::new(order_kind);
        c.men = men;
        c.flags = flags;
        let anchor_of_first = || first_bit(&self.sel).map(|(x, y)| anchor(w, x, y));
        let pos = |x: i32, y: i32| sim::behaviour::Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 };
        let blocks = || {
            let mut g = plans::grid(plans::BLOCKS.0, plans::BLOCKS.1);
            for (x, y) in self.sel_cells() {
                gset(&mut g, x / 5, y / 5);
            }
            g
        };
        let tiles = || {
            let mut g = plans::grid(plans::TILES.0, plans::TILES.1);
            for (x, y) in self.sel_cells() {
                gset(&mut g, x, y);
            }
            g
        };
        let person_pos = |p: ObjId| -> Option<sim::behaviour::Pos> {
            let (x, y) = targets::obj_pos(w, p)?;
            let k = kind(w, x, y);
            (k != 2 || Ctx::new(w, usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1))).tile_known(x, y, w.values.g_505))
                .then(|| pos(x, y))
        };
        match self.class {
            1 | 3 | 6 | 8 | 0x10 | 0x12 | 0x14 | 0x15 => {
                if let Some((x, y)) = anchor_of_first() {
                    c.pos = pos(x, y);
                }
                if self.class == 1 {
                    c.money = self.price;
                }
            }
            0xC => {
                if let Some((x, y)) = plans::gcentre(&self.sel) {
                    c.pos = pos(x, y);
                }
            }
            // Set up business: the selection's mean cell (0x411FF0), the group / type of the panel's entry, the front
            // `+0x3158` / `+0x315C` (report `+0x44` / `+0x45` / `+0x46`), the price, order type 9
            2 => {
                if let Some((x, y)) = plans::gcentre(&self.sel) {
                    c.pos = pos(x, y);
                }
                if let Some(b) = &self.biz {
                    c.f_48 = b.group;
                    c.f_49 = b.ty as u8;
                    c.pos_4a = pos(b.front.0, b.front.1);
                }
                c.money = self.price;
            }
            4 | 9 | 10 | 0x17 => c.area = Some(blocks()),
            5 => {
                c.area = Some(blocks());
                c.money = self.level;
            }
            7 => {
                if let Some(p) = self.person {
                    if let Some((x, y)) = targets::obj_pos(w, p) {
                        c.pos = pos(x, y);
                    }
                    c.target = Some(p);
                } else if let Some((x, y)) = anchor_of_first().filter(|&(x, y)| targets::civic_donation(w, x, y)) {
                    c.pos = pos(x, y);
                }
                c.money = self.price;
            }
            0xD => {
                c.target = self.person;
                c.money = self.price;
            }
            0xB | 0xE => {
                if self.person.is_none() {
                    c.area = Some(tiles());
                }
                c.target = self.person;
                if self.class == 0xB {
                    c.f_24 = self.recruit;
                }
            }
            0xF => c.area = Some(tiles()),
            0x11 | 0x13 | 0x16 => {
                if let Some(p) = self.person {
                    if let Some(ps) = person_pos(p) {
                        c.pos = ps;
                    }
                    c.target = Some(p);
                }
            }
            _ => {}
        }
        let _ = money;
        c
    }
}

/// 0x5BB570 supplies the same type and prompt when placing or viewing a Recruit order.
pub(super) fn recruit_labels(ty: u8) -> (&'static str, &'static str) {
    match super::reports::recruit_text(ty) {
        "" => ("Recruit", formats::tables::ui_text::exe(0x7A4230)),
        name => (name, ""),
    }
}

/// 0x5B7250: Adjust protection's row 4 for level `+0x313C`.
pub(super) fn level_text(level: i32) -> &'static str {
    match level {
        0 => formats::tables::ui_text::exe(0x7A4088),
        1 => formats::tables::ui_text::exe(0x7A4094),
        2 => formats::tables::ui_text::exe(0x7A40A0),
        3 => formats::tables::ui_text::exe(0x7A40B0),
        _ => formats::tables::ui_text::exe(0x7A40BC),
    }
}

/// 0x6C8710 class 5 (Adjust protection): row 3 of the job card is the organiser's **current** level `+0x313C`
/// (0x7BD150..0x7BD184), not the order's (run 49 f5). Values outside 0..4 pick no string in the original (a stale
/// stack slot); the port leaves the row empty.
pub(super) fn level_row(level: i32) -> Option<&'static str> {
    (0..=4).contains(&level).then(|| level_text(level))
}

/// BitGrid_toggle 0x412180.
fn toggle(g: &mut BitGrid, x: i32, y: i32) {
    if gbit(g, x, y) {
        gclear(g, x, y);
    } else {
        gset(g, x, y);
    }
}

/// Vt `+0x20` of the tile at (x, y) (a linked kind-3 / 9 part answers its anchor's kind).
pub(super) fn kind(w: &World, x: i32, y: i32) -> u8 {
    let Some(t) = tile_ref(w, x, y) else { return 0 };
    if (t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) {
        return tile_ref(w, x / 5 * 5 + t.a, y / 5 * 5 + t.b).map_or(t.kind, |a| a.kind);
    }
    t.kind
}

fn charity(w: &World, x: i32, y: i32) -> u32 {
    match tile_ref(w, x, y).map(|t| &t.body) {
        Some(TileBody::Kind7 { v_44, .. }) => v_44[0],
        _ => 0,
    }
}

/// `Tile_anchor` 0x5C4610 of (x, y) (kinds 3 / 9: a linked part's anchor's own `+4` / `+5`; 6 / 7 / 8: the door
/// searches; others the tile itself).
pub(super) fn anchor(w: &World, x: i32, y: i32) -> (i32, i32) {
    let Some(t) = tile_ref(w, x, y) else { return (x, y) };
    match t.kind {
        3 | 9 if t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) => sim::gang_intel::linked_anchor_bytes(w, x, y).unwrap_or((x, y)),
        6 | 7 | 8 => {
            let map = w.place_map_shared();
            let sub = map.tile(x, y).map_or(0, |m| m.sub44);
            if t.kind == 8 {
                sim::path::kind8_anchor(&map, x, y, sub)
            } else if map.doors.is_empty() {
                (x, y)
            } else {
                sim::path::kind67_anchor(&map, x, y, t.kind, sub)
            }
        }
        _ => (x, y),
    }
}

/// 0x5B0FE0: the number of distinct buildings (anchors of `Tile_anchor`) among the selected tiles.
fn anchors(w: &World, sel: &BitGrid) -> usize {
    let mut a: Vec<(i32, i32)> = targets::cells(sel).into_iter().map(|(x, y)| anchor(w, x, y)).collect();
    a.sort();
    a.dedup();
    a.len()
}

/// 0x411F90: the first set bit (the last set bit of the first non-zero byte).
fn first_bit(g: &BitGrid) -> Option<(i32, i32)> {
    let (i, b) = g.data.iter().enumerate().find(|(_, &b)| b != 0)?;
    let tz = b.trailing_zeros() as usize;
    let idx = (i * 8 + 7 - tz) as i32;
    let w = g.w as i32;
    (w > 0).then(|| (idx % w, idx / w))
}

/// 0x528500: the building's tile count (economics record `+0x40` of its business type).
pub(super) fn building_size(w: &World, x: i32, y: i32) -> i32 {
    let e = &w.game.economy;
    let rec = |i: usize| e.businesses.get(i).map_or(0, |r| i32::from(r.b_3c[4]));
    let first = |k: usize| e.group_first.get(k).map_or(0, |&f| f as usize);
    let Some(t) = tile_ref(w, x, y) else { return 0 };
    match (kind(w, x, y), &t.body) {
        (1 | 2 | 4, _) => 1,
        (3 | 5, _) => {
            let (fx, fy) = anchor(w, x, y);
            match tile_ref(w, fx, fy).map(|a| &a.body) {
                Some(TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. }) => rec(usize::from(k3.b_44)),
                _ => 0,
            }
        }
        (6, _) => rec(first(3)),
        (7, TileBody::Kind7 { v_44, .. }) => rec(first(5) + v_44[0] as usize),
        (8, TileBody::Kind8 { b_44, .. }) => rec(first(6) + usize::from(*b_44)),
        (9, _) => {
            let (fx, fy) = anchor(w, x, y);
            match tile_ref(w, fx, fy).map(|a| &a.body) {
                Some(TileBody::Kind9 { v_6c, .. }) => rec(first(7) + *v_6c as usize),
                _ => 0,
            }
        }
        // kind 10's `+0x44`: the ctor 0x5A89E0 writes 0 and the reader saves nothing, so a loaded game has 0; only
        // the new-city lots' look call 0x5A8AD0(n) sets it (n = 0..2, `small_lots`) until the first load. Taken as 0
        // (the World does not keep n; run 49 f7, not modelled for an unsaved new city)
        (10, _) => rec(first(4)),
        _ => 0,
    }
}

/// `Place_donation` 0x55EC80 (on the person's tile): the block's land value nibble · 1250 + 2500.
fn place_donation(w: &World, x: i32, y: i32) -> i32 {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    if x < 0 || y < 0 {
        return 0;
    }
    c.blocks.get(((y / 5) * bw + x / 5) as usize).map_or(0, |b| sim::gang_ai_goals::donation_amount(b.b_68))
}

/// 0x5B7AD0's street text: "Go to " + `Loc_describe` 0x70A8A0 of the tile in title case (0x596490), a leading
/// "on " cut.
pub(super) fn street_text(w: &World, x: i32, y: i32) -> String {
    let kinds: Vec<u32> = w.game.city.blocks.iter().map(|b| b.v_64).collect();
    let loc = sim::news::location(&sim::news::LocInput::of(w, &kinds), x, y).unwrap_or_default();
    let mut b = loc.into_bytes();
    sim::news::title_case(&mut b);
    let mut t = String::from_utf8_lossy(&b).into_owned();
    if t.starts_with("on") {
        t = t.get(3..).unwrap_or("").to_string();
    }
    if t.trim().is_empty() { "the selected location".into() } else { t }
}

impl super::Organiser {
    /// The target lists of this organiser visit (`Organiser_ctor` → 0x5AB500; built at the first use).
    pub(super) fn targets_for(&mut self, s: &Session) -> std::rc::Rc<TargetLists> {
        self.targets.get_or_insert_with(|| {
            let mut t = std::rc::Rc::new(TargetLists::build_for(&s.world, s.player(), s.opts.bribe_detective));
            // Original tracks the visit's grid, even on older port saves with overlapping
            // orders. Editing one frees their shared tiles (0x5BA630).
            if crate::fixes::original_mode() {
                Self::reserve_pending(s, &mut t, None);
            }
            t
        }).clone()
    }

    /// #307. A plan loaded from a save never ran Confirm (0x5B9C00) in this visit.
    /// On corrected profiles, subtract the remaining plans on the card's copy so
    /// Edit cannot also free another team's overlapping order.
    pub(super) fn order_targets(&mut self, s: &Session, kind: u8) -> std::rc::Rc<TargetLists> {
        let mut t = self.targets_for(s);
        if !crate::fixes::original_mode() {
            Self::reserve_pending(s, &mut t, Some(kind));
        }
        t
    }

    fn reserve_pending(s: &Session, t: &mut std::rc::Rc<TargetLists>, only: Option<u8>) {
        let w = &s.world;
        for lt in super::teamname::slots(w, super::player_gang(s)) {
            for (i, plan) in sim::order_issue::plan_lines(w, lt).iter().enumerate() {
                if only.is_some_and(|kind| plan.kind != kind) {
                    continue;
                }
                let class = super::reports::card_class(plan.kind);
                if !matches!(class, 1 | 2 | 4 | 5 | 6 | 8 | 10 | 14 | 15) || (class == 4 && crate::edition::collect_taken()) {
                    continue;
                }
                let Some(head) = plan_head(w, lt, i) else { continue };
                let held = plan_view_sel(w, t, plan, head);
                std::rc::Rc::make_mut(t).change_tiles(class, &held, targets::TileChange::Reserve);
            }
        }
    }

    /// Audit / Bribe Officials send the same mode-5 command as a lieutenant's
    /// person card, including clearing Lieutenant's Area (0x4F0BA3, 0x759DA0).
    pub(super) fn staff_selection(&mut self, s: &Session, class: u8) -> Option<std::rc::Rc<CardSel>> {
        let selection = CardSel::open(&s.world, &self.targets_for(s), class, None, None)?;
        self.map.overlay.clear(crate::plan::Overlay::LieutenantArea);
        Some(std::rc::Rc::new(selection))
    }

    /// Accepting informer information refreshes the recruitment list, not the other visit grids (0x751820).
    pub(super) fn refresh_informer_targets(&mut self, s: &Session) {
        let fresh = TargetLists::build_for(&s.world, s.player(), s.opts.bribe_detective);
        if let Some(t) = &mut self.targets {
            let t = std::rc::Rc::make_mut(t);
            t.lists[0xF] = fresh.lists[0xF].clone();
        }
        self.clip.refresh_informer_people(s);
    }

    /// 0x5B1D70 for the book-layout card of order `kind` (an order verb, Edit Order): the selection, the map
    /// windows' layers and select mode, the Territory overlay for Buy premises / Collect / Adjust protection /
    /// Patrol.
    pub(super) fn card_open(&mut self, s: &Session, kind: u8, plan: Option<&sim::order_issue::PlanLine>) {
        self.ord.order = Some(kind);
        let class = super::reports::card_class(kind);
        // the card class `+0x2DD0` (run 35 N2: 0x5B9C00's bomb test reads it, also on a Retry Order)
        self.card_class = class;
        let t = self.order_targets(s, kind);
        let lt = self.lt.or_else(|| self.card_lt(s));
        // Set up business: its panel's box (0x5424B0(1) -> 0x5FBB70) takes the focus only when no other edit box
        // has it (`DAT_007B3B80`: an open clipboard's box, the team name box; run 73 n)
        let other = self.edit_focus_but_biz();
        self.ord.sel = CardSel::open(&s.world, &t, class, lt, plan);
        // 0x5B1D70 does not clear the price `+0x3144` either: the new card keeps the last card's until a pick. Set up
        // business also keeps the selectable grid `+0x2E08` (the other classes rebuild it, 0x5AB150) and the front bit
        // `+0x34CA` until a business type or front is chosen (emulated original, edge tape 7037)
        if let Some(c) = self.ord.sel.as_mut() {
            c.price = self.card_price;
            if c.class != 0xB {
                // 0x5B1D70 writes the recruit type `+0x3169` only for a Recruit card
                c.recruit = self.card_recruit;
            }
            if let Some(b) = c.biz.as_mut() {
                if let Some(g) = &self.card_grid {
                    c.layer1 = g.clone();
                }
                b.front_bit = self.biz_front_bit;
            }
        }
        // 0x5B1D70 does not reset the front `+0x3158` / `+0x315C`: the last card's stays (run 49 f6)
        if let Some(b) = self.ord.sel.as_mut().and_then(|c| c.biz.as_mut()) {
            b.front = self.biz_front;
            b.panel.focus &= !other;
        }
        // Fan edition (docs/fan_orders_qol.md, run 82 m): Collect protection greys the blocks another team collects
        if class == 4 && crate::edition::collect_taken() {
            let taken = collect_taken_blocks(&s.world, super::player_gang(s), lt);
            if let Some(c) = self.ord.sel.as_mut() {
                c.exclude_taken(&s.world, &taken);
            }
        }
        if self.ord.sel.is_some() && CardSel::shows_territory(class) {
            self.map.overlay.set(crate::plan::Overlay::Territory);
        }
        // a select mode command of 0x759DA0 / 0x4F03E0 first clears Lieutenant's Area (0x800000 / 8)
        if self.ord.sel.as_ref().is_some_and(|c| c.mode != Mode::None) {
            self.map.overlay.clear(crate::plan::Overlay::LieutenantArea);
        }
        // the clipboard as the class's picker; Collect protection and Explore then mark every listed tile of the
        // selectable grid (0x50F050(-1))
        if self.ord.sel.is_some() && super::clipboard::recs().is_some() && crate::org_art::get().is_some() {
            if self.clip_open_card(s) && (self.clip.open || self.clip.card_pending) && matches!(class, 4 | 10) {
                self.clip_mark_all(s);
            }
        }
        // Set up business: its business type panel takes the clipboard's place. 0x5B1D70 case 2 leaves an open
        // clipboard open (its flag `+0x2CB4` is written only by 0x50ED00), and the Lieutenants page draws the
        // clipboard (0x473150, call 0x46FB1F) and then the panel (0x473A70, 0x46FB26) on the same records `+0x13E0`,
        // so the panel covers it. The panel's close (0x5424B0(0) / zone 0xAD in 0x5420B0) only clears `+0x342C` and
        // restores the background: an old clipboard shows again (run 50 f, code-read). Here the panel's background
        // button takes the presses over the covered clipboard.
    }

    /// The card's map selection is live: a new order is being placed (`+0x2DCC` with `+0x2E34`).
    pub(super) fn card_sel_active(&self) -> bool {
        self.ord.open && self.ord.view.is_none() && self.ord.sel.is_some()
    }

    /// A spread keeps the card of the page that opened it (0x414BA0).
    fn map_card_page(&self) -> super::Page {
        if self.page == super::Page::Maps { self.prev_left } else { self.page }
    }

    pub(super) fn map_selection(&self) -> Option<&CardSel> {
        use super::Page;
        match self.map_card_page() {
            Page::Accountant => self.acc.card.as_ref()?.selection.as_deref(),
            Page::Lawyer => self.law.card.as_ref()?.selection.as_deref(),
            _ if self.card_sel_active() => self.ord.sel.as_ref(),
            _ => None,
        }
    }

    /// The live selection's select mode (`Mode::None` without one).
    pub(super) fn card_mode(&self) -> Mode {
        self.map_selection().map_or(Mode::None, |c| c.mode)
    }

    /// Messages 0xC / 0xE both go through 0x5B7AD0. Specialist cards use the same
    /// per-tile table as lieutenant cards, not the first person on the clipboard.
    fn map_pick(&mut self, s: &mut Session, pick: impl FnOnce(&mut CardSel, &World) -> bool) -> bool {
        use super::Page;
        let apply = |sel: &mut CardSel| {
            if !pick(sel, &s.world) {
                return false;
            }
            sel.changed(s);
            true
        };
        match self.map_card_page() {
            Page::Accountant => {
                let Some(card) = &mut self.acc.card else { return false };
                let Some(sel) = card.selection.as_mut().map(std::rc::Rc::make_mut) else { return false };
                if !apply(sel) { return false }
                card.target = sel.person;
                card.msg.clear();
            }
            Page::Lawyer => {
                let Some(card) = &mut self.law.card else { return false };
                let Some(sel) = card.selection.as_mut().map(std::rc::Rc::make_mut) else { return false };
                if !apply(sel) { return false }
                card.target = sel.person;
                card.price = sel.price;
                card.msg.clear();
            }
            _ => return self.card_sel_active() && self.ord.sel.as_mut().is_some_and(apply),
        }
        true
    }

    /// A press on the Rooftop window's tile (x, y) (0x754E30 → 0x7564E0 in modes 1 / 5, then message 0xC →
    /// 0x5B7AD0). Returns whether the card took it.
    pub(super) fn card_roof_press(&mut self, s: &mut Session, x: i32, y: i32) -> bool {
        if self.survey_pick(s, x, y) { return true; }
        // select mode 6 (Set up business): 0x756A60 with the hover rectangle, message 0x12 -> 0x5B82F0
        if let Mode::Business(_) = self.card_mode() {
            let Some(mut c) = self.ord.sel.take() else { return false };
            let hit = c.roof_press6(x, y);
            if hit {
                c.biz_changed(s);
            }
            self.ord.sel = Some(c);
            return hit;
        }
        self.map_pick(s, |c, w| c.roof_press(w, x, y))
    }

    /// The release of the Rooftop window's drag rectangle in modes 3 / 4 / 7 (0x755FF0, message 0xE → 0x5B7AD0).
    pub(super) fn card_roof_release(&mut self, s: &mut Session, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.map_pick(s, |c, w| c.roof_release(w, x0, y0, x1, y1));
    }

    /// A press on a City Plan window's block (bx, by) in modes 1 / 5 (0x4EC770 → 0x4ED9B0): message 0xC →
    /// 0x5B7AD0, or 0x16 (the Rooftop View centred on the block; the caller switches the page, ltmap.rs).
    pub(super) fn card_plan_press(&mut self, s: &mut Session, bx: i32, by: i32) -> PlanPress {
        if self.survey_pick(s, bx * 5, by * 5) { return PlanPress::Changed; }
        // select mode 6: 0x4ED9B0's mode-6 part (0x4EDEE0 / 0x4EE080), message 0x12 -> 0x5B82F0
        if let Mode::Business(_) = self.card_mode() {
            let Some(mut c) = self.ord.sel.take() else { return PlanPress::None };
            let r = c.plan_press6(&s.world, bx, by);
            if r == PlanPress::Changed {
                c.biz_changed(s);
            }
            self.ord.sel = Some(c);
            return r;
        }
        let mut result = PlanPress::None;
        self.map_pick(s, |c, w| {
            result = c.plan_press(w, bx, by);
            result == PlanPress::Changed
        });
        result
    }

    /// The release of a City Plan window's drag rectangle (blocks) in modes 3 / 4 / 7 (0x4ED4F0, message 0xE).
    pub(super) fn card_plan_release(&mut self, s: &mut Session, b0: (i32, i32), b1: (i32, i32)) {
        self.map_pick(s, |c, w| c.plan_release(w, b0.0, b0.1, b1.0, b1.1));
    }

    /// 0x5B85F0 from a clipboard row: the person card's person. Returns whether the card took it.
    pub(super) fn card_person(&mut self, s: &mut Session, p: ObjId) -> bool {
        if !self.card_sel_active() {
            return false;
        }
        let Some(mut c) = self.ord.sel.take() else { return false };
        let taken = c.person_mode;
        c.set_person(s, Some(p));
        self.ord.sel = Some(c);
        taken
    }

    /// The shrunken area of a refused area order (0x5B9C00 after `Lieutenant_shrink_area` 0x492E80) as the new
    /// selection: a block grid as its blocks' inner tiles AND layer 1 (0x5B0E10 + BitGrid_and), a tile grid as it
    /// is; then every tile's building (0x688BA0).
    pub(super) fn card_shrunk(&mut self, s: &Session, area: &BitGrid) {
        let Some(c) = self.ord.sel.as_mut() else { return };
        if let Some(sel) = shrunk_grid(&s.world, area, Some(&c.layer1)) {
            c.sel = sel;
        }
    }
}

/// 0x5B9C00's refused-area branch (after `Lieutenant_shrink_area` 0x492E80): the selection `+0x2DF8` made from the
/// shrunken area: a block grid (width 0x28) as its blocks' inner 3 x 3 tiles (0x5B0E10) AND layer 1 `+0x2E08`
/// (BitGrid_and 0x412320; `None`: layer 1 all set, as 0x5AAD00 leaves it under a report card), a tile grid (width
/// 200) as it is; then every marked tile's building (0x688BA0). Another size: no change (`None`).
pub(super) fn shrunk_grid(w: &World, area: &BitGrid, layer1: Option<&BitGrid>) -> Option<BitGrid> {
    let mut sel = targets::tile_grid(w);
    if area.w == plans::BLOCKS.0 {
        for by in 0..area.h as i32 {
            for bx in 0..area.w as i32 {
                if gbit(area, bx, by) {
                    for y in by * 5 + 1..by * 5 + 4 {
                        for x in bx * 5 + 1..bx * 5 + 4 {
                            if layer1.is_none_or(|l| gbit(l, x, y)) {
                                gset(&mut sel, x, y);
                            }
                        }
                    }
                }
            }
        }
    } else if area.w == plans::TILES.0 {
        for (x, y) in targets::cells(area) {
            gset(&mut sel, x, y);
        }
    } else {
        return None;
    }
    super::law_card::grow_buildings(w, &mut sel);
    Some(sel)
}

/// Fan edition (docs/fan_orders_qol.md, run 82 m): the blocks (block grid cells) of the Collect protection plans
/// (kind 7, block grid `+0x28`) of gang `g`'s lieutenants other than `lt`, this turn's and repeating ones.
pub(super) fn collect_taken_blocks(w: &World, g: ObjId, lt: Option<ObjId>) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for l in super::teamname::slots(w, g).into_iter().filter(|&l| Some(l) != lt) {
        let ObjData::T1F(f) = &w.obj(l).data else { continue };
        for p in f.plans_a.iter().filter(|p| sim::plans::world::plan_kind(p) == 7) {
            let gr = &p.head.grid_28;
            for by in 0..gr.h as i32 {
                for bx in 0..gr.w as i32 {
                    if gbit(gr, bx, by) && !out.contains(&(bx, by)) {
                        out.push((bx, by));
                    }
                }
            }
        }
    }
    out
}

/// The plan head supplies both the area and the business type for reconstructing a selection.
pub(super) fn plan_head(w: &World, lt: ObjId, k: usize) -> Option<&RouteHead> {
    match &w.obj(lt).data {
        ObjData::T1F(f) => f.plans_a.get(k).map(|q| &q.head),
        _ => None,
    }
}

/// 0x5B3440 (the job card's viewing mode): the shown plan's selection `+0x2DF8`, sent to the map windows as layer 4
/// (message (9, 4)) so the side map shows the order's places (owner play-test 3 P13). Kidnap, Assault and Kill:
/// the recorded tile, if any. Recruit: the target's tile only when the plan has a recorded one, which the card never
/// gives it (0x5B8DC0 class 0xB), so nothing. Other person cards: the target's tile
/// (0x411E80) and, on a building (kind 1..10), its tiles (vt `+0x70`); an area: a block grid as its blocks' inner
/// 3 x 3 tiles AND the class's list grid (0x5B0E10 / 0x412320; e.g. case 5 with `+0x2E78`), a tile grid as it is,
/// then the marked tiles' buildings (0x688BA0); else the plan's tile `+0x10` with its building.
/// The AND grid by plan kind (run 80 h, disassembly of 0x5B3440's switch on `+0x0C`): 5 and 7 `+0x2E78` (list 1),
/// 0xC `+0x2E58` (list 0), 0xE `+0x2F28` (list 6), 0x26 `+0x30E8` (list 0x15, 0x5B4FB6); kind 0x17 (case at
/// 0x5B3440's `''`) takes the blocks' inner tiles with no AND. Other kinds: the class's list as before.
pub(super) fn plan_view_sel(w: &World, t: &TargetLists, p: &sim::order_issue::PlanLine, head: &RouteHead) -> BitGrid {
    let mut sel = targets::tile_grid(w);
    let place = |sel: &mut BitGrid, x: i32, y: i32| {
        gset(sel, x, y);
        if (1..=10).contains(&kind(w, x, y)) {
            for (tx, ty) in building_vt70(w, x, y) {
                gset(sel, tx, ty);
            }
        }
    };
    if matches!(p.kind, 0x14 | 0x18 | 0x1A) {
        // 0x5B3440: these three cards use the place saved at Confirm. A named
        // victim can have no known address; do not look up his live position.
        if p.x != -1 {
            place(&mut sel, i32::from(p.x), i32::from(p.y));
        }
    } else if let Some(o) = p.target {
        // 0x5B3440 case 0xF tests the plan's x before it looks the person up. The Recruit list holds the men in the
        // other gangs' headquarters, known or not (0x5B0240), so without the test the card gave those away.
        let shown = p.kind != 0xF || p.x != -1;
        if let Some((x, y)) = targets::obj_pos(w, o).filter(|_| shown) {
            place(&mut sel, x, y);
        }
    } else if p.kind == 9 {
        let size = super::bizcard::plan_size(w, head.f_48, head.f_49);
        CardSel::mark_footprint(&mut sel, size, i32::from(p.x), i32::from(p.y));
    } else if p.area_cells > 0 {
        let list = match p.kind {
            5 => Some(0x16), // identical to list 1 in the original; GO6 filters only list 1
            7 => Some(1),
            0xC => Some(0),
            0xE => Some(6),
            0x17 => None,
            0x26 => Some(0x15),
            k => targets::class_list(super::reports::card_class(k), 0x1D),
        };
        // These copies survive Confirm. Intersecting with the offer grid instead
        // would erase precisely the blocks the plan just took.
        let layer = list.and_then(|n| t.plan_layer(n));
        if let Some(g) = shrunk_grid(w, &head.grid_28, layer) {
            sel = g;
        }
    } else if p.x >= 0 {
        place(&mut sel, i32::from(p.x), i32::from(p.y));
    }
    sel
}

impl super::Organiser {
    /// Edit Order (0x5B5340): the plan's target as the new card's selection: its person (0x5B85F0), its place's
    /// building, or its area (a block grid as the blocks' inner tiles AND layer 1, a tile grid as it is; 0x5B0E10).
    pub(super) fn card_restore(&mut self, s: &mut Session, p: &sim::order_issue::PlanLine, area: Option<&BitGrid>) {
        // Set up business (0x5B5340 case 2 -> 0x5BAE40): only the business type panel again
        if self.ord.sel.as_ref().is_some_and(|c| c.class == 2) {
            return;
        }
        let Some(mut c) = self.ord.sel.take() else { return };
        // The viewed plan supplied its quote to 0x5B3440. Edit keeps it until the player picks again.
        if let Some(t) = p.target {
            // GU46. A saved shopkeeper may no longer be offered by this card. Keep the
            // old order visible until Edit, then require a valid pick before giving a new one.
            if !crate::fixes::original_mode() && matches!(c.class, 14 | 19 | 22)
                && s.world.obj(t).class.type_id() == Some(0x0F)
                && c.list.is_some_and(|n| self.targets.as_ref().is_some_and(|a| a.lists[n].binary_search(&t).is_err()))
            {
                self.ord.picked = None;
                self.ord.sel = Some(c);
                return;
            }
            c.set_person_with_quote(s, Some(t), Some(p.money));
            if matches!(p.kind, 0xF | 0x14 | 0x18 | 0x1A) {
                // Edit resends the viewed selection, for the last three in person-pick mode (0x5B7140; Recruit
                // 0x5B7040, the tile mode the person has set already).
                c.sel.data.fill(0);
                for &(x, y) in &self.ord.view_sel {
                    gset(&mut c.sel, x, y);
                }
                if p.kind != 0xF {
                    c.mode = Mode::Person;
                }
            }
        } else if p.area_cells > 0 {
            // the plan's area as read before Edit removed the plan (owner play-test 3 P1: looked up after the
            // removal it was gone, and the card came up with no blocks selected; 0x5B5340 keeps the viewed
            // selection `+0x2DF8`)
            self.ord.sel = Some(c);
            if let Some(a) = area {
                self.card_shrunk(s, a);
            }
            let Some(mut c) = self.ord.sel.take() else { return };
            // An Intimidate area stores tiles directly. Keep only those still offered this visit.
            if c.class == 14 && !crate::fixes::original_mode() {
                plans::gand(&mut c.sel, &c.layer1);
            }
            c.changed(s);
            self.ord.sel = Some(c);
            return;
        } else if p.x >= 0 {
            let (x, y) = (i32::from(p.x), i32::from(p.y));
            gset(&mut c.sel, x, y);
            c.building(&s.world, x, y, true);
            c.changed_with_quote(s, Some(p.money));
        }
        self.ord.sel = Some(c);
    }
}

impl super::Organiser {
    /// The card's clipboard picker (0x5B1D70's 0x5BA9E0.. per class: the filter template `+0x3185 + 0x10 k` narrowed
    /// by the class's target list (0x50B600 / 0x50BD30), the People (0x507B00 / 0x5083A0) or Buildings (0x507DC0 /
    /// 0x508FD0) tabs, the first enabled tab; none → closed, 0x50ED00(0)). The templates: [`super::clipboard::card_template`]
    /// (list 23 has none and stays unmasked here). Recruit of a 0x1B person (0x5BB160, disassembly 0x5BB191) hands
    /// 0x50B600 list 17 with list 16's count `+0x3398`, so the rows are narrowed to list 17's first `count16`
    /// entries (BUGS.md GU15; `--fix-bug GU15` takes list 17's own count; past the end the original reads heap memory,
    /// here the whole list).
    pub(super) fn clip_open_card(&mut self, s: &Session) -> bool {
        let (Some(c), Some(kind)) = (&self.ord.sel, self.ord.order) else { return false };
        let Some(n) = c.list else { return false };
        let mode = if c.person_mode { 0 } else { 1 };
        let grid = c.layer1.clone();
        let t = self.targets_for(s);
        let mask = super::clipboard::card_template(&s.world, s.world.values.g_505, n);
        let mut list: &[ObjId] = &t.lists[n];
        if n == 0x11 && !crate::fixes::global().has("GU15") {
            list = &list[..list.len().min(t.lists[0x10].len())];
        }
        self.clip_hold();
        self.clip.open_card(s, kind, list, &grid, mask.as_ref(), mode);
        if n == 0x14 && self.kill_roles {
            // BUGS.md GU30: the Kill card's rows say whether a rival hood is a lieutenant or a gangster
            self.clip.note_cases(&super::clipboard::kill_roles(&s.world, list));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bought_informer_names_are_recruitable_in_the_same_visit() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::names::init(&game);
        let mut s = Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap();
        let me = s.player();
        let inf = sim::informer::available(&s.world).into_iter().position(|id| sim::informer::knowledge(&s.world, id, me)[4] > 0)
            .expect("an informer with unattached contacts") as u8;
        let mut o = super::super::Organiser::new();
        let before = o.targets_for(&s);
        // Keep a synthetic reservation in another grid: buying names must not reset accepted orders.
        std::rc::Rc::make_mut(o.targets.as_mut().unwrap()).grids[1].data.fill(0);
        let reserved = o.targets.as_ref().unwrap().grids[1].clone();
        // Exercise the original cache too, independently of the process-wide GU25 setting.
        o.clip.visit = Some(o.clip.raw(&s));
        let unknown: Vec<_> = s.world.lists.mixed_a.iter().chain(&s.world.lists.hoods).copied()
            .filter(|&p| !sim::informer::known_by(&s.world, p, me)).collect();
        assert!(!unknown.is_empty());
        o.informer = Some(inf);
        o.ticks[4] = true;
        o.fire_btn(&mut s, super::super::Btn::SnitchAccept, None, 0, 0);
        let added: Vec<_> = unknown.into_iter().filter(|&p| sim::informer::known_by(&s.world, p, me)).collect();
        assert!(!added.is_empty());
        let after = o.targets_for(&s);
        for p in added {
            assert!(!before.lists[15].contains(&p));
            assert!(after.lists[15].contains(&p), "new contact must reach the recruit picker without a reload");
            assert!(o.clip.raw(&s)[17].contains(&sim::order_issue::Target::Person(p)));
        }
        assert_eq!(after.grids[1], reserved, "other booked grids remain reserved");
        o.card_open(&s, 15, None);
        assert!(o.clip_open_card(&s));
    }

    /// The Recruit list offers the men in the other gangs' headquarters, known or not (0x5B0240). 0x5B3440 marks the
    /// person of a Recruit plan only when the plan has a recorded place, and the card records none.
    #[test]
    fn a_named_recruit_has_no_map_pin() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::org_art::init(&game);
        let mut s = Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap();
        let me = s.player();
        let lt = s.world.obj(s.world.gangs[me].boss).child_list("t1f_a")[0];
        let t = TargetLists::build(&s.world, me);
        let list = &t.lists[targets::class_list(0xB, 0x1D).unwrap()];
        let at = |p: ObjId| targets::obj_pos(&s.world, p).unwrap();
        let hidden = |p: &ObjId| kind(&s.world, at(*p).0, at(*p).1) == 2 && !super::super::clipboard::tile_known_here(&s.world, me, at(*p).0, at(*p).1);
        // one man of every undiscovered headquarters
        let mut men: Vec<(ObjId, (i32, i32))> = Vec::new();
        for p in list.iter().copied().filter(hidden) {
            if men.iter().all(|m| m.1 != at(p)) {
                men.push((p, at(p)));
            }
        }
        assert!(men.len() > 1, "several gangs hide: {men:?}");
        for (p, xy) in men {
            let mut c = CardSel::open(&s.world, &t, 0xB, Some(lt), None).unwrap();
            c.set_person(&mut s, Some(p));
            assert!(c.confirm && c.sel_cells().is_empty());
            let mut card = c.order_card(&s.world, 0xF, 1, 0, 0);
            assert_eq!((card.target, card.pos.x), (Some(p), -1));
            for recorded in [false, true] {
                if recorded {
                    // a plan with a place (not one of the card's): the original then shows where the man is
                    (card.pos.x, card.pos.y) = (xy.0 as i16 + 1, xy.1 as i16);
                }
                let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
                let mut o = super::super::Organiser::new();
                let centre = o.map_point(&s);
                o.view_open(&s, lt, i);
                assert_eq!(o.ord.view_sel.contains(&xy), recorded, "{p:?}");
                if !recorded {
                    assert!(o.ord.view_sel.is_empty() && o.map_layers(&s.world).l4.is_empty());
                    assert_eq!(o.map_point(&s), centre, "the map stays where it was");
                    o.view_edit(&mut s);
                    let edit = o.ord.sel.as_ref().unwrap();
                    assert_eq!((edit.person, edit.confirm, edit.sel_cells().len()), (Some(p), true, 0));
                }
            }
        }
    }

    #[test]
    fn named_target_in_an_unknown_hideout_has_no_map_pin() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::org_art::init(&game);
        let mut s = Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap();
        let me = s.player();
        let w = &s.world;
        let t = TargetLists::build(w, me);
        // Choose a real first-week rival sitting inside an undiscovered illegal business.
        let (boss, xy) = w.gangs.iter().filter(|g| g.boss != w.gangs[me].boss).find_map(|g| {
            let (x, y) = targets::obj_pos(w, g.boss)?;
            (kind(w, x, y) == 2 && !super::super::clipboard::tile_known_here(w, me, x, y)).then_some((g.boss, (x, y)))
        }).expect("a rival at a hidden headquarters");
        let lt = w.obj(w.gangs[me].boss).child_list("t1f_a")[0];
        for (class, order) in [(0x11, 0x14), (0x13, 0x18), (0x16, 0x1A)] {
            let mut c = CardSel::open(&s.world, &t, class, Some(lt), None).unwrap();
            c.set_person(&mut s, Some(boss));
            assert!(c.confirm && c.sel_cells().is_empty());
            let mut card = c.order_card(&s.world, order, 1, 0, 0);
            assert_eq!((card.target, card.pos.x), (Some(boss), -1));
            // With and without a recorded place, viewing must use the plan, not the person.
            for at in [None, Some((xy.0 + 1, xy.1))] {
                if let Some((x, y)) = at { card.pos.x = x as i16; card.pos.y = y as i16; }
                let (i, _, _) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
                let mut o = super::super::Organiser::new();
                o.view_open(&s, lt, i);
                let marks = o.ord.view_sel.clone();
                assert_eq!(marks.contains(&(xy.0 + 1, xy.1)), at.is_some());
                if at.is_none() { assert!(marks.is_empty()); }
                o.view_edit(&mut s);
                let edit = o.ord.sel.as_ref().unwrap();
                assert_eq!((edit.person, edit.mode), (Some(boss), Mode::Person));
                assert_eq!(edit.sel_cells(), marks);
            }
        }
    }

    #[test]
    fn departing_lieutenant_books_income_without_delivering_the_cash() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        let s = Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap();
        let me = s.player();
        let gang = s.world.gangs[me].boss;
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        // Synthetic takings and loyalty isolate the original two-stage booking (0x48E140).
        let amount = 1000;
        for leaves in [false, true] {
            let mut w = s.world.clone();
            for o in &mut w.objects {
                if o.link("+0x74").and_then(sim::world::Ref::obj) == Some(gang) {
                    let h = match &mut o.data {
                        sim::world::ObjData::Hood(h) => Some(&mut h.base),
                        sim::world::ObjData::T1C(h) => Some(&mut h.base.base),
                        sim::world::ObjData::T1F(h) => Some(&mut h.base.base.base),
                        _ => None,
                    };
                    if let Some(h) = h {
                        h.loyalty = u8::MAX;
                        h.wage_paid = h.wage_demanded;
                    }
                }
            }
            let sim::world::ObjData::T1F(t) = &mut w.obj_mut(lt).data else { unreachable!() };
            t.f_180 = amount;
            if leaves { t.base.base.base.loyalty = 0; }
            let before = sim::week::gang_data(&w, me).clone();
            let mut booked = Default::default();
            sim::takings::lt_week::lieutenant_week(&mut w, me, lt, false, false, &mut booked);
            let after = sim::week::gang_data(&w, me);
            assert_eq!(after.illegal_income, before.illegal_income.wrapping_add(amount));
            assert_eq!(after.cash, before.cash.wrapping_add(if leaves { 0 } else { amount }));
            assert_eq!(w.obj(lt).data.life_state() == Some(0), !leaves);
        }
    }

    #[test]
    fn hidden_boss_kill_starts_a_search_not_a_route_to_his_headquarters() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::names::init(&game);
        for scenario in [false, true] {
            let mut s = if scenario { Session::load(&game, "Scene1.dat").unwrap() }
                else { Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap() };
            s.opts = Default::default();
            let me = s.player();
            let gang = s.world.gangs[me].boss;
            let lt = s.world.obj(gang).child_list("t1f_a")[0];
            let (target, hidden) = s.world.gangs.iter().filter(|g| g.boss != gang).find_map(|g| {
                let (x, y) = targets::obj_pos(&s.world, g.boss)?;
                (kind(&s.world, x, y) == 2 && !super::super::clipboard::tile_known_here(&s.world, me, x, y))
                    .then_some((g.boss, (x, y)))
            }).expect("a rival in unknown premises");
            // Controlled equipment setup: make this a valid armed order, not a refused card.
            if let sim::world::ObjData::T1F(t) = &mut s.world.obj_mut(lt).data { t.f_18c = 1; }
            if let sim::world::ObjData::Gang(g) = &mut s.world.obj_mut(gang).data { g.stock_weapon2 = 1; }
            let lists = TargetLists::build(&s.world, me);
            let mut c = CardSel::open(&s.world, &lists, 0x16, Some(lt), None).unwrap();
            c.set_person(&mut s, Some(target));
            let card = c.order_card(&s.world, 26, 1, 0, 0);
            assert_eq!(card.pos.x, -1);
            let given = s.with_serial(|w, n| sim::order_issue::issue(w, gang, lt, &card, n));
            assert!(matches!(given, sim::plans::world::Given::Added { .. }), "{given:?}");
            assert!(s.hit_the_streets());
            let mut searched = false;
            for _ in 0..500 {
                sim::tick::run_tick(&mut s.world, &mut s.tick);
                for (k, o) in s.world.objects.iter().enumerate() {
                    if o.link("+0x74").and_then(sim::world::Ref::obj) != Some(gang) || o.data.life_state() != Some(0) { continue; }
                    let Some(p) = sim::tick::people::Person::load(&s.world, sim::world::ObjId(k as u32)) else { continue };
                    for g in &p.goals {
                        if g.kind() != 6 || g.sub.is_empty() { continue; }
                        assert_eq!(g.pos(0x10).x, -1, "the search has no initial address");
                        for leg in g.sub.iter().filter(|g| g.kind() == 2) {
                            let at = leg.pos(0xA);
                            assert_ne!((i32::from(at.x), i32::from(at.y)), hidden,
                                "the first search itinerary must not be the hidden headquarters");
                        }
                        searched = true;
                    }
                }
                if searched { break; }
            }
            assert!(searched, "the accepted order must actually start a street search");
        }
    }

    #[test]
    fn named_neutral_recruit_stays_available_through_the_week_end() {
        let Some(game) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        crate::names::init(&game);
        let mut s = Session::new_city(&game, &Default::default(), &Default::default(), 1).unwrap();
        s.opts = Default::default();
        s.tick.opts.people.fix_gu39 = true;
        let me = s.player();
        let gang = s.world.gangs[me].boss;
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        // Controlled contact knowledge, through the reveal routine used by purchased information.
        sim::informer::reveal(&mut s.world, sim::informer::UNATTACHED, me, 0);
        let here = targets::obj_pos(&s.world, lt).unwrap();
        let target = s.world.lists.mixed_a.iter().chain(&s.world.lists.hoods).copied()
            .filter(|&p| s.world.obj(p).class == sim::world::Class::Hood
                && s.world.obj(p).link("+0x74").and_then(sim::world::Ref::obj).is_none())
            .min_by_key(|&p| targets::obj_pos(&s.world, p).map_or(i32::MAX, |q| (q.0 - here.0).abs() + (q.1 - here.1).abs()))
            .expect("an unattached contact");
        let id = s.world.obj(target).game_id;
        let lists = TargetLists::build(&s.world, me);
        let mut c = CardSel::open(&s.world, &lists, 0xB, Some(lt), None).unwrap();
        c.set_person(&mut s, Some(target));
        let card = c.order_card(&s.world, 15, 1, 0, 0);
        let given = s.with_serial(|w, n| sim::order_issue::issue(w, gang, lt, &card, n));
        assert!(matches!(given, sim::plans::world::Given::Added { .. }), "{given:?}");
        assert!(s.hit_the_streets());
        for _ in 0..24000 { sim::tick::run_tick(&mut s.world, &mut s.tick); }
        assert!(s.world.obj(gang).child_list("any").contains(&target), "person recruitment succeeded");
        s.end_week();
        let candidate = s.world.obj(gang).child_list("any").iter().copied()
            .find(|&p| s.world.obj(p).game_id == id).expect("the recruit is still available");
        assert_eq!(s.world.obj(candidate).data.hood_base().unwrap().flags & 0x10_0000, 0,
            "the person-recruitment leave flag must not survive the weekly turn");
        let hired = sim::actions::hire(&mut s.world, gang, candidate, sim::actions::Hire::Team(lt)).unwrap();
        sim::takings::member_week(&mut s.world, hired, &mut Default::default());
        assert_eq!(s.world.obj(hired).link("+0x74").and_then(sim::world::Ref::obj), Some(gang),
            "the freshly hired contact does not immediately desert");
        assert!(!super::super::reports::deaths(&s.world, me as u8).iter()
            .any(|&(_, p)| s.world.obj(p).game_id == id),
            "GU39: hiring the accepted neutral must not turn his acceptance into a deserter card");
    }

    fn session() -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::names::init(&g);
        crate::testdata::session(&g, "Week 25.011")
    }

    /// The player's first lieutenant.
    fn lieutenant(s: &Session) -> Option<ObjId> {
        let g = s.world.gangs.get(s.player())?.boss;
        s.world.obj(g).child_list("t1f_a").first().copied()
    }

    /// Run 82 m (Fan, docs/fan_orders_qol.md; player report "no way to see where another team already collects
    /// protection"): the original's Collect protection card offers every protected block whatever the other
    /// lieutenants' plans (0x5B1D70 / 0x5AB150 read no plans); the Fan rule takes the blocks of the other teams'
    /// Collect protection plans out of the selectable grid and the start selection and keeps their tiles as the
    /// grey layer.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_collect_card_greys_other_teams_blocks() {
        let Some(s) = session() else { return };
        let w = &s.world;
        let g = s.world.gangs[s.player()].boss;
        let lts = super::super::teamname::slots(w, g);
        let t = TargetLists::build(w, s.player());
        let mut seen = false;
        for &lt in &lts {
            let blocks = collect_taken_blocks(w, g, Some(lt));
            let legacy = CardSel::open(w, &t, 4, Some(lt), None).expect("the Collect protection card");
            assert!(legacy.taken.is_empty(), "Legacy: nothing greyed");
            let mut fan = legacy.clone();
            fan.exclude_taken(w, &blocks);
            let in_taken = |c: &(i32, i32)| blocks.contains(&(c.0 / 5, c.1 / 5));
            assert!(!fan.layer1_cells().iter().any(in_taken) && !fan.sel_cells().iter().any(in_taken));
            let was: Vec<_> = legacy.layer1_cells().into_iter().filter(in_taken).collect();
            let mut taken = fan.taken.clone();
            taken.sort_by_key(|&(x, y)| (y, x));
            assert_eq!(taken, was, "the greyed tiles are the selectable ones of those blocks");
            assert_eq!(fan.layer1_cells().len() + was.len(), legacy.layer1_cells().len());
            seen |= !was.is_empty();
        }
        assert!(seen, "Week 25.011: some team's collect blocks are greyed on another's card");
    }

    /// 0x5BC170's templates: lists 14 / 21 are the lawyer's two, list 23 has none, People tab 3 of list 3 is
    /// `3 |` the other gangs' display bits, list 15's the other gangs' bits | 0x40.
    #[test]
    fn card_templates_week25() {
        let Some(s) = session() else { return };
        let w = &s.world;
        let me = w.values.g_505;
        let own = w.values.g_214[u32::from(me & 3) as usize];
        let others: u8 = (0..4u8).filter(|&i| i != own).map(|i| 4 << i).sum();
        let t = |n| super::super::clipboard::card_template(w, me, n);
        assert_eq!(t(14), Some(super::super::clipboard::TEMPLATE_BRIBE));
        assert_eq!(t(21), Some(super::super::clipboard::TEMPLATE_POLICE_BUILDINGS));
        assert_eq!(t(23), None);
        assert_eq!(t(3).unwrap()[4], others | 3);
        assert_eq!(t(15).unwrap()[4], others | 0x40);
        assert_eq!(t(24).unwrap(), [0, 0, 0, 0, 0xFF, 0, 0, 0xFF, 0, 0, 0xFF, 0, 0, 0, 0, 0]);
        assert_eq!(others.count_ones(), 3);
    }

    /// Owner report 2026-11-10 P3: the Recruit card (class 0xB) switches its person type (0x5B10E0 zones
    /// 0x2F2..0x2F4): the type's list becomes the selectable grid, a territory then gives Confirm, and the order's
    /// `+0x24` is the type.
    #[test]
    fn recruit_person_type() {
        let Some(s) = session() else { return };
        let t = TargetLists::build(&s.world, s.player());
        let lt = lieutenant(&s);
        let mut c = CardSel::open(&s.world, &t, 0xB, lt, None).unwrap();
        assert_eq!(c.recruit, 0x1D);
        // run 58 h: rows 2 / 4 of the type (0x5BB4C0 -> 0x5BB570)
        assert_eq!((c.rows[0].as_deref(), c.rows[2].as_deref()), (Some(formats::tables::ui_text::exe(0x7A423C)), Some("")));
        assert!(!c.set_recruit(&s.world, &t, 0x1D), "the current type: nothing");
        for (ty, list, row) in [(0x1A, 0x10, formats::tables::ui_text::exe(0x7A42C8)), (0x1B, 0x11, formats::tables::ui_text::exe(0x7A42E0)), (0x1D, 0xF, formats::tables::ui_text::exe(0x7A423C))] {
            assert!(c.set_recruit(&s.world, &t, ty));
            assert_eq!((c.recruit, c.list), (ty, Some(list)));
            assert!(c.layer1 == t.grids[list] && !c.confirm && c.person.is_none());
            assert_eq!((c.rows[0].as_deref(), c.rows[2].as_deref()), (Some(row), Some("")));
        }
        assert!(c.set_recruit(&s.world, &t, 0x1B));
        assert_eq!(c.order_card(&s.world, 0xF, 1, 0, 0).f_24, 0x1B);
    }

    /// Week 25.011: the select modes and rows of the cards, a location pick and its order head, the person of the
    /// target table, a territory drag, the pre-selected lieutenant's area, the City Plan's block press.
    #[test]
    fn card_selection_week25() {
        let Some(mut s) = session() else { return };
        let t = TargetLists::build(&s.world, s.player());
        let lt = lieutenant(&s);
        // Guard business (class 8): mode 1 on our buildings
        let mut c = CardSel::open(&s.world, &t, 8, lt, None).unwrap();
        assert_eq!((c.mode, c.confirm, c.rows[1].as_deref()), (Mode::Location, false, Some(formats::tables::ui_text::exe(0x7A4058))));
        let (x, y) = targets::cells(&c.layer1)[0];
        assert!(c.roof_press(&s.world, x, y));
        c.changed(&mut s);
        assert!(c.confirm && gbit(&c.sel, x, y) && !c.needs);
        assert_ne!(c.rows[1].as_deref(), Some(formats::tables::ui_text::exe(0x7A4058)));
        let head = c.order_card(&s.world, 1, 2, 0, 0);
        assert_eq!((i32::from(head.pos.x), i32::from(head.pos.y), head.men), (anchor(&s.world, x, y).0, anchor(&s.world, x, y).1, 2));
        // the selected tile again: out of the selection with its building
        assert!(c.roof_press(&s.world, x, y));
        c.changed(&mut s);
        assert!(!c.confirm && plans::gcount(&c.sel) == 0);
        // a tile outside layer 1 does nothing
        let outside = (0..200).flat_map(|y| (0..160).map(move |x| (x, y))).find(|&(x, y)| !gbit(&c.layer1, x, y)).unwrap();
        assert!(!c.roof_press(&s.world, outside.0, outside.1));

        // Kill (class 0x16): mode 5, a tile of the target table gives its person
        let mut c = CardSel::open(&s.world, &t, 0x16, lt, None).unwrap();
        assert_eq!((c.mode, c.rows[1].as_deref()), (Mode::Person, Some(formats::tables::ui_text::exe(0x7A4078))));
        if let Some((&(x, y), _)) = c.table.iter().filter(|(&(x, y), _)| gbit(&c.layer1, x, y)).min_by_key(|(k, _)| **k) {
            assert!(c.roof_press(&s.world, x, y));
            c.changed(&mut s);
            if let Some(p) = c.person {
                assert!(c.confirm && t.lists[0x14].contains(&p));
                assert_eq!(c.mode, Mode::Person, "the map windows go on picking by a press");
                assert_eq!(c.order_card(&s.world, 0x1A, 1, 0, 0).target, Some(p));
            }
        }

        // Extort (class 0xF): mode 3, a drag over layer-1 tiles selects them, the head's area is the tile grid
        let mut c = CardSel::open(&s.world, &t, 0xF, lt, None).unwrap();
        assert_eq!((c.mode, c.rows[1].as_deref()), (Mode::Tiles, Some(formats::tables::ui_text::exe(0x7A4014))));
        let (x, y) = targets::cells(&c.layer1)[0];
        assert!(c.roof_release(&s.world, x - 2, y - 2, x + 2, y + 2));
        c.changed(&mut s);
        assert!(c.confirm && gbit(&c.sel, x, y));
        assert_eq!(c.rows[1].as_deref(), Some(formats::tables::ui_text::exe(0x7A417C)));
        let area = c.order_card(&s.world, 0x12, 1, 0, 0).area.unwrap();
        assert_eq!((area.w, area.h), plans::TILES);
        assert!(gbit(&area, x, y));

        // Patrol (class 9): mode 4, the lieutenant's area AND layer 1 pre-selected; the head's area is blocks
        let c = CardSel::open(&s.world, &t, 9, lt, None).unwrap();
        assert_eq!(c.mode, Mode::Blocks);
        if let Some(ObjData::T1F(p)) = lt.map(|l| &s.world.obj(l).data) {
            for (x, y) in c.sel_cells() {
                assert!(gbit(&c.layer1, x, y) && gbit(&p.grid, x / 5, y / 5) && (1..4).contains(&(x % 5)) && (1..4).contains(&(y % 5)));
            }
            assert_eq!(c.confirm, !c.sel_cells().is_empty());
        }
        if !c.sel_cells().is_empty() {
            let area = c.order_card(&s.world, 14, 1, 0, 0).area.unwrap();
            assert_eq!((area.w, area.h), plans::BLOCKS);
        }

        // Buy premises (class 1) on the City Plan: a block with one selectable building selects it, one with
        // several zooms (message 0x16)
        let mut c = CardSel::open(&s.world, &t, 1, lt, None).unwrap();
        let mut seen = (false, false);
        for (bx, by) in targets::cells(&c.layer1).into_iter().map(|(x, y)| (x / 5, y / 5)).collect::<std::collections::BTreeSet<_>>() {
            let before = c.sel.clone();
            match c.plan_press(&s.world, bx, by) {
                PlanPress::Changed if plans::gcount(&c.sel) > 0 => seen.0 = true,
                PlanPress::Zoom(ux, uy) => {
                    assert_eq!((ux, uy), ((bx * 5 + 2) * 0x60 + 0x30, (by * 5 + 2) * 0x60 + 0x30));
                    seen.1 = true;
                }
                _ => {}
            }
            c.sel = before;
            if seen.0 && seen.1 {
                break;
            }
        }
        assert!(seen.0, "no block with a single building to buy");

        // Go to (class 0xC): a street tile, "Go to <street>", the head at the mean cell
        let mut c = CardSel::open(&s.world, &t, 0xC, lt, None).unwrap();
        let (x, y) = targets::cells(&c.layer1)[100];
        assert!(c.roof_press(&s.world, x, y));
        c.changed(&mut s);
        let g = c.go_to.clone().unwrap();
        assert!(g.starts_with("Go to ") && g.len() > 8, "{g}");
        let tile = sim::order_issue::Target::Building { x: x as u16, y: y as u16, kind: 0 };
        assert_eq!(g, format!("Go to {}", super::super::orders::target_text(&s, Some(tile))));
        assert_eq!(c.rows[0].as_deref(), Some("Go to"));
        let head = c.order_card(&s.world, 0, 1, 0, 0);
        assert_eq!((i32::from(head.pos.x), i32::from(head.pos.y)), (x, y));
    }

    /// Run 47 J: the lieutenants' Bribe card (class 0xD, list 0xD) on a non-official (religious leader 0x18, a
    /// reporter's people 0x19, reporter 0x23, citizen 0x10): 0x5B8920 prices every person type by its vt `+0x64`
    /// ("With $%i"), turns the cost panel `+0x3141` on, and Confirm is allowed (Bribe order 17 with the price as
    /// money); no person again: price 0, panel off.
    #[test]
    fn bribe_card_non_officials_week25() {
        let Some(mut s) = session() else { return };
        let t = TargetLists::build(&s.world, s.player());
        let lt = lieutenant(&s);
        let me = s.player() as u8;
        let mut seen = std::collections::BTreeSet::new();
        for &p in &t.lists[0xD] {
            let ty = s.world.obj(p).class.type_id().unwrap_or(0);
            if !matches!(ty, 0x10 | 0x18 | 0x19 | 0x23) || !seen.insert(ty) {
                continue;
            }
            let mut c = CardSel::open(&s.world, &t, 0xD, lt, None).unwrap();
            assert!(!c.cost);
            c.set_person(&mut s, Some(p));
            let price = sim::tick::lawyer_orders::bribe_price(&s.world, p, me);
            assert!(price > 0, "type {ty:#x}");
            assert_eq!((c.price, c.rows[2].clone()), (price, Some(format!("With ${price}"))), "type {ty:#x}");
            assert!(c.cost && c.confirm, "type {ty:#x}");
            let head = c.order_card(&s.world, 17, 1, 0, 0);
            assert_eq!((head.target, head.money), (Some(p), price));
            c.set_person(&mut s, None);
            assert!(!c.cost && c.price == 0 && !c.confirm);
        }
        assert!(seen.contains(&0x23) && seen.contains(&0x18), "{seen:x?}");
    }

    /// Headless: an order verb opens the card with its selection on the right page's Rooftop window (layer 1 = the
    /// Guard business targets), a press on one of them selects its building (layer 4), Confirm gives the order and
    /// the card shows it in viewing mode; Extort on the City Plan (right page 2) with a drag over a block.
    /// Writes `cardsel_*.png` to the temp dir.
    #[test]
    fn job_card_map_pick_ui() {
        use super::super::reports::RepBtn;
        use super::super::{Btn, Page};
        use crate::gfx::{Art, Frame};
        let Some(mut s) = session() else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || crate::rooftop::art().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let find = |o: &super::super::Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let png = |f: &Frame, name: &str| {
            let _ = std::fs::write(std::env::temp_dir().join(format!("cardsel_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        let mut o = super::super::Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // Orders -> Operations (category 1) -> Guard business (verb 0)
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(1)), Btn::Rep(RepBtn::Verb(0))] {
            let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let c = o.ord.sel.clone().expect("Guard business selection");
        assert_eq!((c.class, c.mode), (8, Mode::Location));
        let l = o.map_layers(&s.world);
        assert_eq!(l.l1.len(), c.layer1_cells().len());
        assert!(!l.l1.is_empty() && l.l4.is_empty());
        png(&f, "guard_open");
        // centre the Rooftop window on a target tile and press it
        let (tx, ty) = c.layer1_cells()[0];
        let now = crate::street_balloons::now_ms();
        o.ltmap.roof.as_mut().unwrap().centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, now);
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.clone().unwrap();
        let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
        assert_eq!(v.select_tile_at(x, y), (tx, ty));
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let c = o.ord.sel.clone().unwrap();
        assert!(c.confirm && gbit(&c.sel, tx, ty), "{:?}", c.rows);
        assert!(o.map_layers(&s.world).l4.contains(&(tx, ty)));
        o.draw(&mut f, &art, &s);
        png(&f, "guard_picked");
        let lt = o.lt.unwrap();
        let before = sim::order_issue::plan_lines(&s.world, lt).len();
        let (x, y) = find(&o, Btn::Ord(super::super::orders::OrdBtn::Give)).expect("Confirm enabled");
        o.click(&mut s, x, y);
        let after = sim::order_issue::plan_lines(&s.world, lt).len();
        if after > before {
            assert!(o.ord.view.is_some() && o.ord.sel.is_none(), "viewing mode on the new plan");
            assert!(o.map_layers(&s.world).l1.is_empty(), "layers 1 / 4 cleared");
        } else {
            assert!(!o.ord.msg.is_empty());
        }
        o.draw(&mut f, &art, &s);
        png(&f, "guard_given");
        // Extort (Operations? no: category 2 verb 2) on the City Plan with a drag over a block of layer-1 tiles
        o.ord_click(&mut s, super::super::orders::OrdBtn::Open(false));
        o.draw(&mut f, &art, &s);
        for b in [Btn::Rep(RepBtn::Cat(2)), Btn::Rep(RepBtn::Verb(2))] {
            let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let c = o.ord.sel.clone().expect("Extort selection");
        assert_eq!((c.class, c.mode), (0xF, Mode::Tiles));
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        let mut v = o.acc.view.expect("the City Plan on right page 2");
        let (tx, ty) = c.layer1_cells()[0];
        v.centre((tx / 5) * crate::plan::BLOCK + 16, (ty / 5) * crate::plan::BLOCK + 16, &s.world);
        o.acc.view = Some(v);
        let (x, y) = (v.x + (tx / 5) * crate::plan::BLOCK - v.sx + 16, v.y + (ty / 5) * crate::plan::BLOCK - v.sy + 16);
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let c = o.ord.sel.clone().unwrap();
        assert!(gbit(&c.sel, tx, ty) && c.confirm, "{:?}", c.rows);
        assert_eq!(c.rows[1].as_deref(), Some(formats::tables::ui_text::exe(0x7A417C)));
        o.draw(&mut f, &art, &s);
        png(&f, "extort_plan");
    }

    /// Run 77 g: a lieutenant's job card taken to the City Plan spread by right page 2's map button (0x5E5690 zone
    /// 0xAC, `Organiser_set_pages(2, 2)`, the card `+0x2DCC` kept): 0x46FAD0 draws it in the other pages' layout at
    /// (76, 76) (0x4735E0, Cancel at (295, 76)); 0x590940 tests its buttons but not its sprite, so a press on the
    /// card's text reaches the City Plan behind the organiser; with the Rooftop View pick on a press opens the
    /// Rooftop spread before any select mode (0x4EC770: 0x4EB9C0 first, 0x4ED9B0 / 0x4ED310 only with `+0x128` = 0);
    /// a drag over a block selects it (0x4ED4F0 -> message 0xE -> 0x5B7AD0: territory picked, Confirm on);
    /// Confirm gives the order and the card shows it in viewing mode on the spread (only Edit / Next / Previous are
    /// buttons there); Close Page goes back to the Lieutenants page with the card. Writes `cardsel_spread*.png`.
    #[test]
    fn job_card_on_map_spread() {
        use super::super::accountant::AccBtn;
        use super::super::orders::OrdBtn;
        use super::super::pages::PgBtn;
        use super::super::reports::RepBtn;
        use super::super::{Btn, Page};
        use crate::gfx::{Art, Frame};
        let Some(mut s) = session() else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::other_recs().is_none() || crate::rooftop::art().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let find = |o: &super::super::Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let png = |f: &Frame, name: &str| {
            let _ = std::fs::write(std::env::temp_dir().join(format!("cardsel_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        let mut o = super::super::Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        // Extort (category 2, verb 2): select mode 3 on the City Plan
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(2)), Btn::Rep(RepBtn::Verb(2))] {
            let (x, y) = find(&o, b).unwrap_or_else(|| panic!("{b:?}"));
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let c = o.ord.sel.clone().expect("Extort selection");
        assert_eq!((c.class, c.mode), (0xF, Mode::Tiles));
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        let (x, y) = find(&o, Btn::Acc(AccBtn::MapExpand)).expect("the City Plan's map button");
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert_eq!((o.page, o.ltmap.spread, o.prev_left), (Page::Maps, false, Page::Lieutenants));
        assert!(o.card_sel_active(), "the card stays in placement on the spread");
        o.draw(&mut f, &art, &s);
        png(&f, "spread");
        let (ox, oy) = (o.ox, o.oy);
        let cancel = o.buttons.iter().find(|b| b.4 == Btn::Ord(OrdBtn::Open(false))).copied().expect("Cancel on the spread");
        assert_eq!((cancel.0 - ox, cancel.1 - oy), (295, 76));
        assert!(find(&o, Btn::Ord(OrdBtn::Card)).is_none(), "the card's sprite is no zone (0x590940)");
        assert!(find(&o, Btn::Ord(OrdBtn::Pick)).is_none(), "no target-row pick on the spread");
        assert!(find(&o, Btn::Ord(OrdBtn::Give)).is_none(), "Confirm off until a selection");
        // the card's text over the map: the City Plan takes the press
        let r = super::super::jobcard::other_recs().unwrap();
        let (rx, ry) = r.rows[1].at(&f, ox, oy);
        assert_eq!(o.hit(rx + 4, ry + 4), Some(Btn::Pg(PgBtn::MapClick)));
        // 0x58F5B0: Lieutenant's Area (overlay item 1) has no zone while the card places an order (`+0x2E34`)
        assert!(find(&o, Btn::Pg(PgBtn::MapOverlay(1))).is_none() && find(&o, Btn::Pg(PgBtn::MapOverlay(0))).is_some());
        let l = o.map_layers(&s.world);
        assert!(!l.l1.is_empty() && l.l4.is_empty());
        // a block of layer-1 tiles in the middle of the spread's City Plan
        let (tx, ty) = c.layer1_cells()[0];
        let mut v = o.map.view.expect("the spread's City Plan");
        v.centre((tx / 5) * crate::plan::BLOCK + 16, (ty / 5) * crate::plan::BLOCK + 16, &s.world);
        o.map.view = Some(v);
        o.draw(&mut f, &art, &s);
        let v = o.map.view.unwrap();
        let (x, y) = (v.x + (tx / 5) * crate::plan::BLOCK - v.sx + 16, v.y + (ty / 5) * crate::plan::BLOCK - v.sy + 16);
        assert_eq!(o.hit(x, y), Some(Btn::Pg(PgBtn::MapClick)));
        // the Rooftop View pick on: the press opens the Rooftop spread, the selection stays empty
        o.plan_pick_toggle(true);
        assert!(o.ltmap.pick.is_some());
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert!(o.ltmap.spread && o.ltmap.pick.is_none(), "the pick's press opens the Rooftop spread");
        assert_eq!(plans::gcount(&o.ord.sel.as_ref().unwrap().sel), 0, "no selection with the pick on");
        o.draw(&mut f, &art, &s);
        assert!(find(&o, Btn::Ord(OrdBtn::Open(false))).is_some(), "the card on the Rooftop spread");
        png(&f, "spread_roof");
        o.space();
        assert!(!o.ltmap.spread);
        o.map.view = Some(v);
        o.draw(&mut f, &art, &s);
        // the drag's release selects the block (0x4ED4F0 -> 0x5B7AD0)
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let c = o.ord.sel.clone().unwrap();
        assert!(gbit(&c.sel, tx, ty) && c.confirm, "{:?}", c.rows);
        assert_eq!(c.rows[1].as_deref(), Some(formats::tables::ui_text::exe(0x7A417C)));
        assert!(o.map_layers(&s.world).l4.contains(&(tx, ty)));
        o.draw(&mut f, &art, &s);
        png(&f, "spread_sel");
        // Confirm on the spread: the order given and the card in viewing mode there (a refused order, e.g. "Not
        // enough men" for a whole block, keeps the card in placement; then view the lieutenant's plans directly)
        let lt = o.lt.unwrap();
        let before = sim::order_issue::plan_lines(&s.world, lt).len();
        let (x, y) = find(&o, Btn::Ord(OrdBtn::Give)).expect("Confirm on");
        o.click(&mut s, x, y);
        assert_eq!(o.page, Page::Maps);
        if sim::order_issue::plan_lines(&s.world, lt).len() == before {
            assert!(!o.ord.msg.is_empty() && o.card_sel_active(), "refused: the card stays");
            o.ord_click(&mut s, OrdBtn::Open(false));
            o.view_open(&s, lt, 0);
        }
        if !o.ord.open {
            return;
        }
        assert!(o.ord.view.is_some());
        o.draw(&mut f, &art, &s);
        png(&f, "spread_view");
        assert!(find(&o, Btn::Ord(OrdBtn::Edit)).is_some(), "Edit on the spread");
        assert!(find(&o, Btn::Pg(PgBtn::MapOverlay(1))).is_some(), "Lieutenant's Area again with the viewing card");
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Ord(OrdBtn::Option(_)) | Btn::Ord(OrdBtn::Card))), "viewing: only Edit / Next / Previous");
        // Close Page: back to the Lieutenants page with the card
        let (x, y) = find(&o, Btn::Pg(PgBtn::ClosePage)).expect(formats::tables::ui_text::tip(160));
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert_eq!(o.page, Page::Lieutenants);
        assert!(o.ord.open);
    }

    /// Owner V1.11 Q1b (run 70 e): the Collect protection card marks the clipboard list's businesses as map layer 2
    /// (orange) only while the clipboard is open (0x50ED00(1) / (0)); closing the clipboard, or Cancel
    /// (0x5B1B60(0)), takes layer 2 off the map windows although the marks grid `+0x2D7C` keeps its tiles. Before
    /// the fix the orange blocks stayed on the City Plan with no card open. Writes `cardsel_q1b_*.png`.
    #[test]
    fn collect_protection_orange_only_while_clipboard_open() {
        use super::super::clipboard::ClipBtn;
        use super::super::orders::OrdBtn;
        use super::super::reports::RepBtn;
        use super::super::{Btn, Page};
        use crate::gfx::{Art, Frame};
        let Some(mut s) = session() else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || super::super::clipboard::recs().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let find = |o: &super::super::Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let png = |f: &Frame, name: &str| {
            let _ = std::fs::write(std::env::temp_dir().join(format!("cardsel_q1b_{name}.png")), platform::png::encode(&f.px, 800, 600));
        };
        // the orange of layer 2 (0xB7) on the City Plan's part of the frame
        let orange = |f: &Frame, o: &super::super::Organiser| {
            let Some(v) = o.acc.view else { return 0 };
            let want = art.rgb[0xB7];
            (v.y..v.y + v.h).flat_map(|y| (v.x..v.x + v.w).map(move |x| (x, y))).filter(|&(x, y)| f.px[(y * 800 + x) as usize] & 0xFF_FFFF == want).count()
        };
        let open_card = |o: &mut super::super::Organiser, s: &mut Session, f: &mut Frame| {
            // Orders -> category 0 -> verb 3 (Collect protection, class 4)
            // run 78 i: then the clipboard button (0x5ED8F0): the card's picker does not open the clipboard
            for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0)), Btn::Rep(RepBtn::Verb(3)), Btn::Clip(super::super::clipboard::ClipBtn::Open)] {
                let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?}"));
                o.click(s, x, y);
                o.draw(f, &art, s);
            }
        };
        let mut o = super::super::Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        open_card(&mut o, &mut s, &mut f);
        let c = o.ord.sel.clone().expect("Collect protection selection");
        assert_eq!(c.class, 4);
        assert!(o.clip.open && !o.acc.marks.is_empty(), "the card's clipboard marks its businesses");
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        let l = o.map_layers(&s.world);
        assert!(!l.l2.is_empty() && !l.l1.is_empty());
        // centre the City Plan on the first mark so the orange is in sight
        let (mx, my) = o.acc.marks[0];
        let mut v = o.acc.view.expect("the City Plan on right page 2");
        v.centre((mx / 5) * crate::plan::BLOCK + crate::plan::BLOCK / 2, (my / 5) * crate::plan::BLOCK + crate::plan::BLOCK / 2, &s.world);
        o.acc.view = Some(v);
        o.draw(&mut f, &art, &s);
        png(&f, "card");
        // a few pixels of the tile art have the same colour: the marked blocks are filled with it
        let lit = orange(&f, &o);
        assert!(lit > 1000, "orange blocks while the clipboard is open: {lit}");
        // the clipboard's Close: layer 2 off, the card's layers 1 / 4 stay
        let (x, y) = find(&o, Btn::Clip(ClipBtn::Close)).expect("clipboard Close");
        o.click(&mut s, x, y);
        o.draw(&mut f, &art, &s);
        assert!(!o.clip.open && o.card_sel_active());
        let l = o.map_layers(&s.world);
        assert!(l.l2.is_empty() && !l.l1.is_empty(), "clipboard closed: no layer 2");
        png(&f, "clip_closed");
        let n = orange(&f, &o);
        assert!(n < 50, "clipboard closed: {n} orange pixels (open: {lit})");
        // the card again, then Cancel (0x5B1B60(0)): no orange with no card open
        o.ord_click(&mut s, OrdBtn::Open(false));
        o.draw(&mut f, &art, &s);
        open_card(&mut o, &mut s, &mut f);
        assert!(o.clip.open && !o.map_layers(&s.world).l2.is_empty());
        o.ord_click(&mut s, OrdBtn::Open(false));
        o.draw(&mut f, &art, &s);
        assert!(o.map_layers(&s.world).l2.is_empty(), "card cancelled: no layer 2");
        o.acc.view = Some(v);
        o.draw(&mut f, &art, &s);
        png(&f, "cancelled");
        let n = orange(&f, &o);
        assert!(n < 50, "card cancelled: {n} orange pixels (open: {lit})");
    }

    /// Owner play-test 2 B2 (run 74 e): the original keeps the blocks a lieutenant covers in his Lieutenant's Area
    /// (`+0x164`, the only persistent mark: painted by `CityPlan_paint_area` 0x4ED4F0 / 0x755FF0 under flag 8,
    /// trimmed weekly, saved), refuses blocks another lieutenant has, and the Collect protection card starts with
    /// that area selected (0x5B7800). On the organiser's City Plan (right page 2) with a Collect protection card open
    /// and Lieutenant's Area on (the card's lieutenant, item 1), one drag paints the block into his area AND selects
    /// it on the card (0x4ED4F0: flag 8 part, then the mode 4 part); another lieutenant cannot paint it; the next
    /// card starts with it selected; without a card the press does not centre the plan and the release paints.
    #[test]
    fn collect_protection_lieutenant_area_on_city_plan() {
        use super::super::accountant::AccBtn;
        use super::super::orders::OrdBtn;
        use super::super::reports::RepBtn;
        use super::super::{Btn, Page};
        use crate::gfx::{Art, Frame};
        use crate::plan::Overlay;
        let Some(mut s) = session() else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::rooftop::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        if super::super::jobcard::recs().is_none() || super::super::clipboard::recs().is_none() || super::super::ltmap::recs().is_none() {
            return;
        }
        let find = |o: &super::super::Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let open_card = |o: &mut super::super::Organiser, s: &mut Session, f: &mut Frame| {
            for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(0)), Btn::Rep(RepBtn::Verb(3))] {
                let (x, y) = find(o, b).unwrap_or_else(|| panic!("{b:?}"));
                o.click(s, x, y);
                o.draw(f, &art, s);
            }
        };
        let grid_bit = |s: &Session, l: ObjId, x: i32, y: i32| matches!(&s.world.obj(l).data, ObjData::T1F(p) if sim::territory::bit(&p.grid, x, y));
        let mut o = super::super::Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        open_card(&mut o, &mut s, &mut f);
        let c = o.ord.sel.clone().expect("Collect protection selection");
        assert_eq!((c.class, c.mode), (4, Mode::Blocks));
        o.set_right(2);
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        // the card's select mode cleared Lieutenant's Area (0x4F03E0: modes first send 0x800000 / 8)
        assert!(!o.map.overlay.has(Overlay::LieutenantArea));
        let lt = o.lt.or_else(|| o.card_lt(&s)).expect("the card's lieutenant");
        let slot = usize::from(s.world.values.g_505);
        let lts = crate::overlays::lieutenants(&s.world, slot);
        let other = lts.iter().copied().find(|&l| l != lt);
        // a selectable tile whose block: the gang is present, in nobody's area, not selected yet
        let bw = s.world.game.city.blocks_w as i32;
        let (tx, ty) = c
            .layer1_cells()
            .into_iter()
            .find(|&(x, y)| {
                let (bx, by) = (x / 5, y / 5);
                s.world.game.city.blocks[(by * bw + bx) as usize].v_6a[slot & 3] != 0
                    && lts.iter().all(|&l| !grid_bit(&s, l, bx, by))
                    && !gbit(&c.sel, x, y)
            })
            .expect("a free selectable block");
        let (bx, by) = (tx / 5, ty / 5);
        // run 77 h: while the card places an order (`+0x2E34`) right page 2's overlay item 1 (Lieutenant's Area) has no
        // zone (`Organiser_hit_regions` right page 2, its draw `Org_draw_map_right` gives it the disabled face), so
        // the button cannot turn the flag on here; its press handler is called directly to check the combined paint
        // of 0x4ED4F0 (the card's lieutenant, 0x5E5690 → 0x4EBF00(8))
        assert!(find(&o, Btn::Acc(AccBtn::MapOverlay(1))).is_none(), "Lieutenant's Area off while placing");
        assert!(find(&o, Btn::Acc(AccBtn::MapOverlay(0))).is_some());
        o.overlay_press(&s, 1, false);
        assert!(o.map.overlay.has(Overlay::LieutenantArea));
        assert_eq!(crate::overlays::selected_lieutenant(&s.world), Some(lt));
        o.draw(&mut f, &art, &s);
        let mut v = o.acc.view.expect("the City Plan on right page 2");
        v.centre(bx * crate::plan::BLOCK + 16, by * crate::plan::BLOCK + 16, &s.world);
        o.acc.view = Some(v);
        let at = (v.x + bx * crate::plan::BLOCK - v.sx + 16, v.y + by * crate::plan::BLOCK - v.sy + 16);
        o.click(&mut s, at.0, at.1);
        assert!(o.ltmap.plan_area.is_some(), "the press anchors Lieutenant's Area's drag");
        o.release(&mut s, at.0, at.1);
        assert!(grid_bit(&s, lt, bx, by), "the block is in the lieutenant's area");
        let c = o.ord.sel.clone().unwrap();
        assert!(gbit(&c.sel, tx, ty), "and selected on the card");
        // another lieutenant cannot paint it (0x4ED4F0: the others' grids OR-ed)
        if let Some(b) = other {
            crate::overlays::set_lieutenant(lts.iter().position(|&l| l == b).unwrap());
            assert_eq!(crate::overlays::paint_area(&mut s.world, b, bx, by, bx, by), 0);
            assert!(!grid_bit(&s, b, bx, by));
            crate::overlays::set_lieutenant(lts.iter().position(|&l| l == lt).unwrap());
        }
        // the next Collect protection card starts with the area selected (0x5B7800)
        o.ord_click(&mut s, OrdBtn::Open(false));
        o.draw(&mut f, &art, &s);
        open_card(&mut o, &mut s, &mut f);
        let c = o.ord.sel.clone().expect("Collect protection again");
        assert!(gbit(&c.sel, tx, ty), "the lieutenant's area is preselected");
        // no card: Lieutenant's Area on, a press does not centre the plan, the release paints (toggles back)
        o.ord_click(&mut s, OrdBtn::Open(false));
        o.draw(&mut f, &art, &s);
        o.map.overlay.set(Overlay::LieutenantArea);
        o.acc.view = Some(v);
        o.draw(&mut f, &art, &s);
        let v = o.acc.view.unwrap();
        // the block's corner (a centring there would move the plan by half a block)
        let at = (v.x + bx * crate::plan::BLOCK - v.sx + 2, v.y + by * crate::plan::BLOCK - v.sy + 2);
        o.click(&mut s, at.0, at.1);
        o.release(&mut s, at.0, at.1);
        let v2 = o.acc.view.unwrap();
        assert_eq!((v2.sx, v2.sy), (v.sx, v.sy), "no centring");
        assert!(!grid_bit(&s, lt, bx, by), "the second paint toggles the block off");
    }
}

impl super::Organiser {
    /// Headless (playscript.rs `pick near`): the index of the selectable tile nearest the card's lieutenant (his tile
    /// list entry; index 0 without one).
    pub fn card_pick_near(&self, s: &Session) -> Option<usize> {
        let c = self.ord.sel.as_ref().filter(|_| self.card_sel_active())?;
        let cells = c.layer1_cells();
        let lt = self.lt.or_else(|| self.card_lt(s));
        let Some((lx, ly)) = lt.and_then(|l| s.world.tile_people.tile_of(l)).map(|(x, y)| (i32::from(x), i32::from(y))) else {
            return (!cells.is_empty()).then_some(0);
        };
        cells.iter().enumerate().min_by_key(|(_, &(x, y))| (x - lx).abs().max((y - ly).abs())).map(|(i, _)| i)
    }

    /// Headless (playscript.rs `pick N`): UI-layer points that pick the n-th selectable tile (layer 1, y outer, x inner)
    /// of the job card on the map window shown (the right page or a spread): the window is centred on it (the Rooftop
    /// on the tile, the City Plan on its block), then the press point (modes 1 / 5) and the end of a drag over it
    /// (modes 3 / 4 / 7: from the tile's / block's corner to its far corner). None without a live selection, a
    /// selectable tile or a map window.
    pub fn card_pick_points(&mut self, n: usize) -> Option<((i32, i32), (i32, i32))> {
        let c = self.ord.sel.as_ref().filter(|_| self.card_sel_active())?;
        let cells = c.layer1_cells();
        let (tx, ty) = *cells.get(n.min(cells.len().checked_sub(1)?))?;
        let drags = c.mode.drags();
        let small = self.small;
        // The native 640 layout already accounts for its smaller windows.
        if let Some(v) = self.ltmap.roof.as_mut() {
            v.centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, crate::street_balloons::now_ms());
            let cell = crate::rooftop::CELL;
            let at = |x: i32, y: i32| (v.x + x * cell - v.sx + cell / 2, v.y + y * cell - v.sy + cell / 2 - 3);
            let a = at(tx, ty);
            let b = if drags { at(tx + 1, ty + 1) } else { a };
            return Some((a, b));
        }
        let spread = self.page == super::Page::Maps;
        let view = if spread { self.map.view.as_mut() } else { self.acc.view.as_mut() }?;
        let (bx, by) = (tx / 5, ty / 5);
        let blk = crate::plan::BLOCK;
        view.sx = bx * blk + blk / 2 - view.w / 2;
        view.sy = by * blk + blk / 2 - view.h / 2;
        let v = *view;
        let v = if spread && small { super::pages::small_view(&v) } else { v };
        let at = |x: i32, y: i32| (v.x + x * blk - v.sx + blk / 2, v.y + y * blk - v.sy + blk / 2);
        let a = at(bx, by);
        Some((a, a))
    }
}


#[cfg(test)]
mod plan_view_tests {
    use super::*;

    /// 0x5B3440's AND grid of a block-area plan by kind (run 80 h): 5 / 7 list 1, 0xC list 0, 0xE list 6, 0x26 list
    /// 0x15, 0x17 none (the blocks' inner tiles with their buildings). Week 25.011, every block of the map.
    #[test]
    fn plan_view_and_by_kind() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let w = &s.world;
        let t = TargetLists::build(w, s.player());
        let mut area = sim::map_size::MapSize::FIXED.block_grid();
        for by in 0..area.h as i32 {
            for bx in 0..area.w as i32 {
                gset(&mut area, bx, by);
            }
        }
        let line = |kind: u8| sim::order_issue::PlanLine { id: 1, kind, men: 1, flags: 0, money: 0, recruit_type: 0x1D, x: -1, y: -1, area_cells: 1, target: None };
        let want = |layer: Option<usize>| targets::cells(&shrunk_grid(w, &area, layer.map(|n| &t.grids[n])).unwrap());
        let mut head = sim::tick::people::new_order(&mut 0);
        head.grid_28 = area.clone();
        let viewed = |kind| targets::cells(&plan_view_sel(w, &t, &line(kind), &head));
        let ambush = viewed(0x17);
        assert_eq!(ambush, want(None));
        assert_ne!(ambush, want(Some(5)), "the Ambush list would narrow it");
        for (kind, list) in [(5, 1), (7, 1), (0xC, 0), (0xE, 6), (0x26, 0x15)] {
            assert_eq!(viewed(kind), want(Some(list)), "kind {kind:#x}");
        }
    }
}
