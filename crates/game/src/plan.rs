// SPDX-License-Identifier: GPL-3.0-or-later
//! The City Plan view (window type 0, `CityPlanView_ctor` 0x4EAD90; drawing `CityPlanView_draw` 0x4EE5B0).
//!
//! What the original does (read from 0x4EE5B0): every **block** is one 32×32 tile of `maptiles.tyl` chosen by the
//! block type (`block +0x64`, an index into game `+0x52C`), so the 40×32-block city is 1280×1024 pixels. Around the
//! map's edge it draws the `lowborders.tyl` pieces (game `+0x764`): 0 west, 1 east, 2 north, 3 south, 4–7 the
//! corners (NW, NE, SW, SE); further out it fills with colour 0. Overlays (territory, land value, …) replace the
//! tile by an `EcoOverlay.tyl` tile in an overlay colour (not drawn here yet). Map positions convert to plan
//! pixels as `(tile · 96 + sub) · 32 / 480` (96 sub-units per tile, 5 tiles per block).
//!
//! People and vehicles: the original draws **none** (run 35 N5, the whole of 0x4EE5B0 read: its only per-object
//! sprite is the gang-building mark of [`gang_mark`]; 0x4F01D0 is the toolbar's overlay buttons, not tagged
//! characters). The front end's own dots ([`markers`]: every person as a `Dots.spr` dot, vehicles as squares) are a
//! watching aid for development (`--people`, then key D); an ordinary game cannot show them, since they pin the men in
//! every gang's headquarters, found or not.

use crate::gfx::{Art, Frame};
use sim::world::{Class, ObjData, ObjId, World};

pub const BLOCK: i32 = 32;

/// What a dot stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    Person,
    Vehicle,
}

/// One person or vehicle on the plan.
#[derive(Debug, Clone, Copy)]
pub struct Marker {
    pub id: ObjId,
    pub kind: MarkerKind,
    /// Plan pixel position.
    pub px: i32,
    pub py: i32,
    /// Dots.spr index (0–3 gang, 4 police / FBI, 5 other).
    pub dot: usize,
    pub gang: Option<usize>,
}

/// The gang slot an object belongs to: itself or the first gang object up its owner chain.
pub fn gang_of(w: &World, id: ObjId) -> Option<usize> {
    let mut cur = id;
    for _ in 0..12 {
        if let Some(i) = w.gangs.iter().position(|g| g.boss == cur) {
            return Some(i);
        }
        cur = w.obj(cur).owner?.0;
    }
    None
}

/// Police (type 0x21) or FBI (0x22) up the owner chain.
fn is_law(w: &World, id: ObjId) -> bool {
    let mut cur = Some(id);
    for _ in 0..12 {
        let Some(c) = cur else { return false };
        if matches!(w.obj(c).class, Class::T21 | Class::T22) {
            return true;
        }
        cur = w.obj(c).owner.map(|o| o.0);
    }
    false
}

/// The gang's colour index (Dots.spr 0–3) for the front end's own dots: `Game_gang_colour` 0x666AB0 (game byte
/// `+0x214 +` the gang's `+0xF8`), as the original's gang-building mark ([`gang_mark`]) and territory edges use it
/// (run 49 f5; the dots themselves are not in the original). A gang index past 3 takes the slot.
/// Fan, more than four gangs (run 82 aa): the gang's own colour slot 0..7 (slots 4..7 drawn from dot 0 with the
/// remapped palette, [`dot_palette`]).
pub fn gang_colour(w: &World, slot: usize) -> usize {
    let c = usize::from(sim::week::gang_data(w, slot).gang_index);
    if w.gang_count() > sim::gang_slots::ORIGINAL_GANGS {
        return crate::gang_colour::slot(w, c);
    }
    let c = if c < 4 { c } else { slot % 4 };
    usize::from(w.values.g_214[c] & 3)
}

/// The `Dots.spr` frame and palette of a marker: a gang's colour slot 4..7 (only in a game of more than four gangs)
/// is the red dot 0 with the remapped palette; every other dot as it is.
pub fn dot_palette<'a>(m: &Marker, rgb: &'a [u32; 256]) -> (usize, std::borrow::Cow<'a, [u32; 256]>) {
    if m.gang.is_some() && crate::gang_colour::remapped(m.dot) {
        (crate::gang_colour::source(m.dot), crate::gang_colour::palette(rgb, m.dot))
    } else {
        (m.dot, std::borrow::Cow::Borrowed(rgb))
    }
}

/// The gang-building mark of block `bi` (`CityPlanView_draw` 0x4EE5B0 at 0x4EF500, per in-map block right after
/// its tile, whatever the overlays): the block's centre tile (block slot `+0x30`) when its kind (vt `+0x20`) is 2
/// (an illegal business or a headquarters), the player's gang (game `+0x210`) knows it (vt `+0x90` with that gang's
/// `+0xF8`: `Tile_gang_knows` 0x5256A0, bit of `+0x28`) and its controller (vt `+0xA8` `Tile_controller`, `+0x2C`)
/// is a gang (0x1E) or a 0x1C hood whose gang `+0x74` is one. Result: the `Headquarters.spr` frame (game `+0x86E0`)
/// = that gang's colour (game `+0x214`, 0x666AB0) + 0xD for a headquarters (`+0x54` = 10), else + 0x11; drawn at
/// the block's corner. `me` = the player's gang `+0xF8`, `ctl` = the centre tile's controller.
pub fn gang_mark(w: &World, bi: usize, me: u8, ctl: Option<ObjId>) -> Option<usize> {
    use formats::save::city::TileBody as B;
    let t = w.game.city.blocks.get(bi)?.tiles.get(12)?;
    let B::Kind2 { building, k2 } = &t.body else { return None };
    if t.kind != 2 || me >= 8 || !sim::gang_bits::knows(w, bi, 12, building.bits_28, usize::from(me)) {
        return None;
    }
    let mut c = ctl?;
    if w.obj(c).class == Class::T1C {
        c = w.obj(c).link("+0x74").and_then(|r| r.obj())?;
    }
    let ObjData::Gang(g) = &w.obj(c).data else { return None };
    let col = usize::from(*w.values.g_214.bytes().get(usize::from(g.gang_index))?);
    // Fan, more than four gangs (run 82 aa): slots 4..7 take the red frame ([`gang_mark_palette`])
    let col = if w.gang_count() > sim::gang_slots::ORIGINAL_GANGS { crate::gang_colour::source(col) } else { col };
    Some(col + if k2.b_54 == 10 { 0xD } else { 0x11 })
}

/// The palette of block `bi`'s gang-building mark ([`gang_mark`]): `rgb` itself, or in a game of more than four
/// gangs the remapped palette of the controlling gang's colour slot 4..7.
pub fn gang_mark_palette<'a>(w: &World, ctl: Option<ObjId>, rgb: &'a [u32; 256]) -> std::borrow::Cow<'a, [u32; 256]> {
    if w.gang_count() <= sim::gang_slots::ORIGINAL_GANGS {
        return std::borrow::Cow::Borrowed(rgb);
    }
    let gang = ctl.and_then(|mut c| {
        if w.obj(c).class == Class::T1C {
            c = w.obj(c).link("+0x74").and_then(|r| r.obj())?;
        }
        match &w.obj(c).data {
            ObjData::Gang(g) => Some(usize::from(g.gang_index)),
            _ => None,
        }
    });
    gang.map_or(std::borrow::Cow::Borrowed(rgb), |g| crate::gang_colour::palette(rgb, usize::from(w.values.g_214[g % 8])))
}

/// The centre tiles' controllers (tile `+0x2C` of block tile 12) by block, for [`gang_mark`].
/// (Run 82 j: the City Plan's draw reads each block in view through `World::tile_links.find`, the same answer; the
/// test below compares the two.)
#[cfg(test)]
pub fn centre_controllers(w: &World) -> std::collections::HashMap<usize, ObjId> {
    w.tile_links.iter().filter(|l| l.tile == 12).filter_map(|l| Some((l.block as usize, l.f_2c.obj()?))).collect()
}

/// The player's gang `+0xF8` (game `+0x210` = the gang of slot game `+0x505`).
pub fn player_gang_index(w: &World) -> u8 {
    if w.gangs.is_empty() {
        return 0xFF;
    }
    sim::week::gang_data(w, usize::from(w.values.g_505).min(w.gangs.len() - 1)).gang_index
}

/// Map position (tile, sub-tile) → plan pixel.
pub fn plan_px(tile: i16, sub: u8) -> i32 {
    (i32::from(tile) * 96 + i32::from(sub.min(95))) * BLOCK / 480
}

/// Tile kinds of the whole map, row by row (`y · tiles_w + x`).
pub fn tile_kinds(w: &World) -> (i32, Vec<u8>) {
    let c = &w.game.city;
    let tw = c.blocks_w as i32 * 5;
    let mut k = vec![0xFF; (tw * c.blocks_h as i32 * 5) as usize];
    for b in &c.blocks {
        for t in &b.tiles {
            if let Some(v) = k.get_mut(usize::from(t.base.b_5) * tw as usize + usize::from(t.base.b_4)) {
                *v = t.kind;
            }
        }
    }
    (tw, k)
}

/// Every alive person and every vehicle that stands on the map. People inside buildings (on a building tile) are
/// left out unless they belong to a gang: the saves hold thousands of civilians at home.
pub fn markers(w: &World) -> Vec<Marker> {
    let (tw, kinds) = tile_kinds(w);
    let mut out = Vec::new();
    for (i, o) in w.objects.iter().enumerate() {
        let id = ObjId(i as u32);
        if w.removed.contains(&id) {
            continue;
        }
        let kind = if o.class.is_vehicle() {
            MarkerKind::Vehicle
        } else if o.data.actor().is_some() {
            if matches!(o.data.life_state(), Some(2 | 3)) {
                continue;
            }
            MarkerKind::Person
        } else {
            continue;
        };
        let Some(e) = o.data.entity() else { continue };
        let p = &e.pos;
        if p.x < 0 || p.y < 0 || i32::from(p.x) >= w.game.city.blocks_w as i32 * 5 || i32::from(p.y) >= w.game.city.blocks_h as i32 * 5 {
            continue;
        }
        let gang = gang_of(w, id);
        let on_street = kinds.get((i32::from(p.y) * tw + i32::from(p.x)) as usize) == Some(&0);
        if kind == MarkerKind::Person && gang.is_none() && !on_street {
            continue;
        }
        let dot = match gang {
            Some(g) => gang_colour(w, g),
            None if is_law(w, id) => 4,
            None => 5,
        };
        out.push(Marker { id, kind, px: plan_px(p.x, p.f_4), py: plan_px(p.y, p.f_5), dot, gang });
    }
    out
}

/// The view: a rectangle of the frame showing the plan from (`sx`, `sy`) (plan pixels).
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub sx: i32,
    pub sy: i32,
}

impl View {
    /// Keeps the scroll inside the map plus its border: `CityPlanView_ctor` 0x4EAD90 sets the border to
    /// client / 64 + 1 blocks per axis (+0x1B0 / +0x1B4) and the scroll 0x4EBB10 clamps to
    /// [-border * 32, (map + border) * 32 - client], so half a view past each edge is allowed and a plan
    /// centred on an HQ near the edge shows black beyond the map (original behaviour). The original's y upper
    /// bound also adds `Sprite_height(+0x40 - 1)` of `WindowIcons.spr` (bank 0x80CA24, disassembly 0x4EBBEC; +0x40 =
    /// 3: frame 2, the 480x24 toolbar strip drawn over the client's top): the original's client includes the
    /// toolbar, the port's view starts below it, so the bound is the same in visible terms (run 49 f7).
    pub fn clamp(&mut self, w: &World) {
        let (pw, ph) = (w.game.city.blocks_w as i32 * BLOCK, w.game.city.blocks_h as i32 * BLOCK);
        let fit = |s: &mut i32, view: i32, size: i32| {
            // Fan edition (docs/fan_hires.md): a client as big as the city or bigger shows all of it, centred.
            // Never at the original's sizes (the biggest client, 1016 x 719, is smaller than the 1280 x 1024 city).
            if view >= size {
                *s = (size - view) / 2;
                return;
            }
            let border = (view / 64 + 1) * BLOCK;
            let (lo, hi) = (-border, size + border - view);
            *s = if hi < lo { (lo + hi) / 2 } else { (*s).clamp(lo, hi) };
        };
        fit(&mut self.sx, self.w, pw);
        fit(&mut self.sy, self.h, ph);
    }

    /// Centre the view on a plan pixel.
    pub fn centre(&mut self, px: i32, py: i32, w: &World) {
        self.sx = px - self.w / 2;
        self.sy = py - self.h / 2;
        self.clamp(w);
    }

    /// The block a drag is over at a frame pixel (`CityPlan_area_drag` 0x4ED310): the row is taken three pixels lower
    /// than the pixel (0x4ED35B / 0x4ED3FA), the column as it is. `None` outside the view.
    pub fn drag_block(&self, fx: i32, fy: i32) -> Option<(i32, i32)> {
        self.to_plan(fx, fy).map(|(px, py)| (px.div_euclid(BLOCK), (py + 3).div_euclid(BLOCK)))
    }

    /// [`View::drag_block`] for the press: no rectangle starts on a block whose left or top edge is scrolled out of the
    /// view (0x4ED387..0x4ED3C1). The held button then starts it at the first point where that is not so.
    pub fn drag_anchor(&self, fx: i32, fy: i32) -> Option<(i32, i32)> {
        self.drag_block(fx, fy).filter(|&(bx, by)| bx * BLOCK >= self.sx && by * BLOCK >= self.sy)
    }

    /// Frame pixel → plan pixel (None outside the view).
    pub fn to_plan(&self, fx: i32, fy: i32) -> Option<(i32, i32)> {
        (fx >= self.x && fy >= self.y && fx < self.x + self.w && fy < self.y + self.h).then(|| (fx - self.x + self.sx, fy - self.y + self.sy))
    }
}

/// The plan's overlays (toolbar zones 0x6C..0x75 of the plan view; the zone → flag mapping is read from 0x4F01D0,
/// which presses the button of each set flag; the names are tooltips 9..18: `CityPlanView_tooltip` 0x4EBDA0 maps
/// zone 0x6C + i to tooltip 9 + i).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    None,
    /// "Land Value", flag 0x10: block `+0x68 >> 5` picks the colour (ordinary blocks only).
    LandValue,
    /// "Territory", flag 0x800. The original draws the edges of each block from per-gang edge bytes (game
    /// `+0x988..+0x994`, runtime, not decoded) and cycles the gangs every 500 ms; this approximation draws the
    /// outline of each gang's territory grid `+0x54C` (`sim::week::territory_grid`) in the gang's colour.
    Territory,
    /// "Security", flag 0x80: block `+0x73 >> 1` (`sim::plan_overlay`).
    Security,
    /// "Hostility", flag 0x200: block `+0x72 >> 5`, only where the player's gang knows a tile of the block.
    Hostility,
    /// the crime-hot-spots overlay, flag 0x400: block `+0x74 >> 5` where `+0x76` != 0.
    Crime,
    /// the lieutenant-area overlay, flag 8: the blocks of the selected lieutenant's bit grid (`+0x164`), palette 0xFF.
    LieutenantArea,
    /// the controlled-businesses overlay, flag 0x20: blocks with a tile of the (filtered) type the player's gang controls
    /// or owns, palette 8 (`overlays::set_filter` / `set_mode`).
    ControlledBusinesses,
    /// the building-types overlay, flag 0x100: blocks with a tile of the filtered type, palette 8.
    BuildingTypes,
    /// the recent-events overlay, flag 0x40: a dot sprite (4..7) per block from the tiles' `+8` bits.
    RecentEvents,
}

impl Overlay {
    pub fn name(self) -> &'static str {
        match self {
            Overlay::None => "",
            Overlay::LandValue => formats::tables::ui_text::tip(12),
            Overlay::Territory => formats::tables::ui_text::exe(0x7B4B10),
            Overlay::Security => formats::tables::ui_text::tip(13),
            Overlay::Hostility => formats::tables::ui_text::tip(14),
            Overlay::Crime => formats::tables::ui_text::tip(16),
            Overlay::LieutenantArea => formats::tables::ui_text::tip(10),
            Overlay::ControlledBusinesses => formats::tables::ui_text::tip(11),
            Overlay::BuildingTypes => formats::tables::ui_text::tip(226),
            Overlay::RecentEvents => formats::tables::ui_text::tip(17),
        }
    }

    /// The view flag (`+0x1C8` of the City Plan, `+0x200` of the Rooftop view; the zone → flag switches 0x4EC770 /
    /// 0x754E30 and the organiser's 0x5E5C40), 0 for None.
    pub fn flag(self) -> u32 {
        match self {
            Overlay::None => 0,
            Overlay::LieutenantArea => 8,
            Overlay::LandValue => 0x10,
            Overlay::ControlledBusinesses => 0x20,
            Overlay::RecentEvents => 0x40,
            Overlay::Security => 0x80,
            Overlay::BuildingTypes => 0x100,
            Overlay::Hostility => 0x200,
            Overlay::Crime => 0x400,
            Overlay::Territory => 0x800,
        }
    }

    /// The overlays in the order of the toolbar zones 0x6C..0x74 and of the organiser's overlay group (0x472FA0).
    pub const ITEMS: [Overlay; 9] = [
        Overlay::Territory,
        Overlay::LieutenantArea,
        Overlay::ControlledBusinesses,
        Overlay::LandValue,
        Overlay::Security,
        Overlay::Hostility,
        Overlay::BuildingTypes,
        Overlay::Crime,
        Overlay::RecentEvents,
    ];
}

/// The overlay flags of a map view as the original keeps them: a bit set (`+0x1C8` / `+0x200`), changed by the
/// views' messages (`CityPlanView` 0x4F03E0 / `RooftopView` 0x759DA0): command 1 sets flags, 0x800000 clears them.
/// Setting **Land Value** (0x10), **Security** (0x80), **Hostility** (0x200) or **Crime Hot Spots** (0x400) first
/// clears the other three of them (masks 0x680 / 0x610 / 0x490 / 0x290); **Controlled Businesses** (0x20) and
/// **Building Types** (0x100) clear each other; Territory (0x800), Recent Events (0x40) and Lieutenant's Area (8)
/// stay on beside any of them, so several overlays show at once (the draws' colour chain picks one colour per
/// block / tile, [`crate::overlays::Chain`]). The overlay buttons (0x4EBF00 / 0x754960) toggle one flag; Clear
/// (0) clears 0xFF8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Overlays(pub u32);

impl Overlays {
    pub const NONE: Overlays = Overlays(0);
    /// The flags of the overlays (0x8..0x800; the layers 1 / 2 / 4 / 0x1000 are kept apart, [`Layers`]).
    pub const ALL: u32 = 0xFF8;

    pub fn has(self, o: Overlay) -> bool {
        o.flag() != 0 && self.0 & o.flag() != 0
    }

    /// Command 1 for one flag: the flags it shuts out go first (0x759DA0 / 0x4F03E0).
    pub fn set(&mut self, o: Overlay) {
        let f = o.flag();
        if f == 0 || self.0 & f != 0 {
            return;
        }
        let shut = match f {
            0x10 => 0x680,
            0x20 => 0x100,
            0x80 => 0x610,
            0x100 => 0x20,
            0x200 => 0x490,
            0x400 => 0x290,
            _ => 0,
        };
        self.0 = (self.0 & !shut) | f;
    }

    /// Command 0x800000 for one flag.
    pub fn clear(&mut self, o: Overlay) {
        self.0 &= !o.flag();
    }

    /// An overlay button (0x4EBF00 / 0x754960): a set flag goes off, else it goes on (command 1); None (Clear) clears
    /// every overlay (0xFF8).
    pub fn toggle(&mut self, o: Overlay) {
        if o == Overlay::None {
            self.0 &= !Self::ALL;
        } else if self.has(o) {
            self.clear(o);
        } else {
            self.set(o);
        }
    }

    /// The overlays that are on, in [`Overlay::ITEMS`] order.
    pub fn iter(self) -> impl Iterator<Item = Overlay> {
        Overlay::ITEMS.into_iter().filter(move |&o| self.has(o))
    }
}

impl From<Overlay> for Overlays {
    fn from(o: Overlay) -> Overlays {
        Overlays(o.flag())
    }
}

/// Overlay colours (palette indices, the 8-byte table built at the start of 0x4EE5B0), by value >> 5.
const OVERLAY_COLOURS: [u8; 8] = [0x7C, 0x7C, 0x08, 0x04, 0x07, 0xF7, 0x03, 0x03];
/// Territory edge colours by gang colour (the dword 0xD17B08BC of 0x4EE5B0, `local_134`): plane g takes
/// `table[game byte +0x214 + g]` (0x4EE5B0's set-up reads `+0x214..+0x217`, run 49 f5; [`crate::overlays::plane_colour`]).
pub const GANG_EDGE_COLOURS: [u8; 4] = [0xBC, 0x08, 0x7B, 0xD1];

/// What the player clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// Block (bx, by) and the tile (tx, ty) under the click.
    Place { bx: i32, by: i32, tx: i32, ty: i32 },
    Object(ObjId),
}

/// Border piece of `lowborders.tyl` for a block position outside the map (0x4EE5B0), or None for plain fill.
fn border_piece(bx: i32, by: i32, bw: i32, bh: i32) -> Option<usize> {
    let inside_x = (0..bw).contains(&bx);
    let inside_y = (0..bh).contains(&by);
    Some(match (bx, by) {
        (-1, -1) => 4,
        (-1, y) if y == bh => 6,
        (-1, _) if inside_y => 0,
        (x, -1) if x == bw => 5,
        (x, y) if x == bw && y == bh => 7,
        (x, _) if x == bw && inside_y => 1,
        (_, -1) if inside_x => 2,
        (_, y) if y == bh && inside_x => 3,
        _ => return None,
    })
}

pub fn draw(f: &mut Frame, art: &Art, w: &World, v: &View, overlay: impl Into<Overlays>, marks: Option<&[Marker]>, sel: Option<Selection>) {
    draw_all(f, art, w, v, overlay.into(), None, marks, sel);
}

/// The layers' blocks for the plan (a block counts when one of its 5 × 5 tiles is set, 0x411D80).
struct LayerBlocks {
    l4: std::collections::HashSet<(i32, i32)>,
    l2: std::collections::HashSet<(i32, i32)>,
    l1000: std::collections::HashSet<(i32, i32)>,
    /// Layer 1 on every tile (Employ Police) or on these blocks (the job card's selectable grid).
    l1_all: bool,
    l1: std::collections::HashSet<(i32, i32)>,
    /// Select mode 7 with layer 4 on: the protection colour of each block (`+0x79 + G+0x505`, the 8-colour table at
    /// the level + 1).
    mode7: Option<Vec<u8>>,
    /// Fan edition: [`Layers::taken`] as blocks.
    taken: std::collections::HashSet<(i32, i32)>,
}

impl LayerBlocks {
    fn new(l: &Layers, w: &World) -> LayerBlocks {
        let blocks = |t: &[(i32, i32)]| t.iter().map(|&(x, y)| (x.div_euclid(5), y.div_euclid(5))).collect();
        LayerBlocks {
            l4: blocks(&l.l4),
            l2: blocks(&l.l2),
            l1000: blocks(&l.l1000),
            l1_all: l.l1_all,
            l1: blocks(&l.l1),
            mode7: l.mode7.then(|| protection_colours(w, &OVERLAY_COLOURS)),
            taken: blocks(&l.taken),
        }
    }

    fn l1_on(&self) -> bool {
        self.l1_all || !self.l1.is_empty()
    }

    fn in_l1(&self, k: (i32, i32)) -> bool {
        self.l1_all || self.l1.contains(&k)
    }

    /// The colour chain of 0x4EE5B0 for block `k` (index `bi`): Lieutenant's Area 0xFF, layer 4 0xBC (over it), layer
    /// 2 0xB7, layer 0x1000 0xD6, [select mode 7 with layer 4 on: a layer-1 block by its protection level], the
    /// overlays, layer 1 0xE3 (not in select mode 7); with layer 1 on, layer 2 and the overlays only inside it.
    fn colour(l: Option<&LayerBlocks>, chain: &crate::overlays::Chain, bi: usize, k: (i32, i32)) -> Option<u8> {
        let mut c = chain.lt(bi);
        let Some(l) = l else { return c.or_else(|| chain.rest(bi, |_| true)) };
        if l.l4.contains(&k) {
            c = Some(0xBC);
        }
        if c.is_some() {
            return c;
        }
        // Fan edition: a block another team collects from (never set in the Legacy edition)
        if l.taken.contains(&k) {
            return Some(TAKEN_COLOUR);
        }
        let inside = !l.l1_on() || l.in_l1(k);
        if l.l2.contains(&k) && inside {
            return Some(0xB7);
        }
        if l.l1000.contains(&k) {
            return Some(0xD6);
        }
        if let (true, Some(p)) = (l.l1_on() && l.in_l1(k), &l.mode7) {
            if let Some(&c) = p.get(bi) {
                return Some(c);
            }
        }
        chain.rest(bi, |_| inside).or((l.in_l1(k) && l.mode7.is_none()).then_some(0xE3))
    }
}

/// Select mode 7's layer-1 colour per block (0x4EE5B0 / 0x756FE0): the 8-colour table at the block's protection
/// byte `+0x79 + G+0x505` plus 1. Not reached past the table (run 49 f6): the byte's writers store 0..4 (a
/// protection order's level, arrows 0x5B1600 stop at 0 / 4) or 1..3 (the AI's `protection_level`), the new city 2,
/// so the index stays 1..5; `unwrap_or(0)` is a guard only.
pub fn protection_colours(w: &World, table: &[u8; 8]) -> Vec<u8> {
    let g = usize::from(w.values.g_505 & 3);
    w.game.city.blocks.iter().map(|b| table.get(usize::from(b.v_79[g]) + 1).copied().unwrap_or(0)).collect()
}

/// Pack-only 24px inner courts. Keep the base tile in one block of four, and vary
/// the others by world position. Never use this for the tinted map overlays.
fn court(pixels: &[u8], kind: usize, x: i32, y: i32) -> Option<&[u8]> {
    const TYPES: [usize; 7] = [1, 2, 3, 15, 16, 17, 18];
    const SIZE: usize = 24 * 24;
    if pixels.len() != TYPES.len() * 3 * SIZE {
        return None;
    }
    let row = TYPES.iter().position(|&t| t == kind)?;
    let hash = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    let choice = ((hash >> 15) as usize & 2) | ((x ^ y) & 1) as usize;
    let offset = (3 * row + choice.checked_sub(1)?) * SIZE;
    pixels.get(offset..offset + SIZE)
}

/// The original's overlay tile of a landmark block lets the colour show inside its rim, round the picture. An overlay
/// tile with no colour-key pixel (the pack's landmark tiles) hides the colour.
fn pack_tint_hidden(eco: Option<&[u8]>) -> bool {
    eco.is_some_and(|e| !e.is_empty() && !e.contains(&0))
}

/// Pack only: the overlay colour as a 2-pixel band round the edge of a landmark stamp `(x, y, w, h)`, so a coloured
/// landmark block keeps its picture and still shows its colour (the original shows it round the picture).
fn tint_frame(f: &mut Frame, rgb: u32, (x, y, w, h): (i32, i32, i32, i32)) {
    const BAND: i32 = 2;
    f.fill(x, y, w, BAND, rgb);
    f.fill(x, y + h - BAND, w, BAND, rgb);
    f.fill(x, y + BAND, BAND, h - 2 * BAND, rgb);
    f.fill(x + w - BAND, y + BAND, BAND, h - 2 * BAND, rgb);
}

fn draw_all(f: &mut Frame, art: &Art, w: &World, v: &View, flags: Overlays, layers: Option<&Layers>, marks: Option<&[Marker]>, sel: Option<Selection>) {
    f.set_clip(v.x, v.y, v.x + v.w, v.y + v.h);
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let bx0 = v.sx.div_euclid(BLOCK);
    let by0 = v.sy.div_euclid(BLOCK);
    let bx1 = (v.sx + v.w - 1).div_euclid(BLOCK);
    let chain = crate::overlays::Chain::new(w, flags, &OVERLAY_COLOURS);
    let lb = layers.map(|l| LayerBlocks::new(l, w));
    let by1 = (v.sy + v.h - 1).div_euclid(BLOCK);
    // run 82 j: the centre tile's controller per block in view from the tile links' (block, tile) index (one entry
    // per tile: every writer looks the tile up first), not a map of every block's link per frame
    let me = player_gang_index(w);
    let hq = crate::rooftop::art().map(|a| &a.hq);
    for by in by0..=by1 {
        for bx in bx0..=bx1 {
            let (x, y) = (v.x + bx * BLOCK - v.sx, v.y + by * BLOCK - v.sy);
            if (0..bw).contains(&bx) && (0..bh).contains(&by) {
                let bi = (by * bw + bx) as usize;
                let b = &w.game.city.blocks[bi];
                let t = b.v_64 as usize;
                // the fill + `EcoOverlay.tyl` path (0x4EE5B0's `local_80[type]`; Land Value tests the same types)
                let ordinary = t < 0x22 || (t > 0x25 && t != 0x29);
                let colour = if ordinary { LayerBlocks::colour(lb.as_ref(), &chain, bi, (bx, by)) } else { None };
                match (art.map_tiles.get(t), art.eco.get(t), colour) {
                    (Some(_), Some(eco), Some(c)) => {
                        let palette = if OVERLAY_COLOURS.contains(&c) { &art.symbol_rgb } else { &art.rgb };
                        f.fill(x, y, BLOCK, BLOCK, palette[usize::from(c)]);
                        f.tile_keyed(&art.map_rgb, eco, BLOCK, x, y);
                    }
                    (Some(px), _, _) => {
                        f.tile(&art.map_rgb, px, BLOCK, x, y);
                        if let Some(inner) = court(&art.plan_courts, t, bx, by) {
                            f.tile(&art.map_rgb, inner, 24, x + 4, y + 4);
                        }
                    }
                    // Types >= 71 (past the 0x47 tile slots `+0x52C`, docs/formats/tyl.md) are not made: the generator's and
                    // the lot rebuilds' block types stop at 0x44 (run 49 f6), so this is a guard only.
                    _ => f.fill(x, y, BLOCK, BLOCK, 0xFF00FF),
                }
                // The original's overlay tile carries the block's own picture over the colour, so an overlay keeps
                // every block's picture. The pack's stamps go on in both cases (feedback 2026-12-22).
                if let Some(ra) = crate::rooftop::art() {
                    let lot = ra.landmarks.plan(&w.game.city.blocks, bw as usize, bi);
                    for (stamp, dx, dy) in lot.into_iter().chain(ra.landmarks.singles(b)) {
                        f.sprite(&art.map_rgb, stamp, x + dx, y + dy);
                    }
                    if let (Some(c), Some((stamp, dx, dy))) = (colour, lot) {
                        if pack_tint_hidden(art.eco.get(t).map(Vec::as_slice)) {
                            let palette = if OVERLAY_COLOURS.contains(&c) { &art.symbol_rgb } else { &art.rgb };
                            tint_frame(f, palette[usize::from(c)], (x + dx, y + dy, i32::from(stamp.w), i32::from(stamp.h)));
                        }
                    }
                }
                let ctl = w.tile_links.find(bi, 12).and_then(|l| l.f_2c.obj());
                if let Some(s) = gang_mark(w, bi, me, ctl).and_then(|k| hq.and_then(|h| h.get(k))) {
                    f.sprite(&gang_mark_palette(w, ctl, &art.symbol_rgb), s, x, y);
                }
            } else if let Some(px) = border_piece(bx, by, bw, bh).and_then(|i| art.borders.get(i)) {
                f.tile(&art.map_rgb, px, BLOCK, x, y);
            } else {
                f.fill(x, y, BLOCK, BLOCK, art.rgb[0]);
            }
        }
    }
    if flags.has(Overlay::Territory) {
        // 0x4EE5B0 flag 0x800: the four edge planes (0x5C3C80, `overlays::edge_planes`); a block's segment takes the
        // colour of the first plane from the current phase (the view's `+0x198`, +1 every 500 ms) that has the bit.
        let planes = crate::overlays::edge_planes(w);
        let phase = crate::overlays::phase();
        let colours: Vec<u32> = (0..planes.len()).map(|g| crate::overlays::plane_rgb(w, g, &GANG_EDGE_COLOURS, &art.rgb)).collect();
        let np = planes.len();
        for by in by0.max(0)..=by1.min(bh - 1) {
            for bx in bx0.max(0)..=bx1.min(bw - 1) {
                let (x, y) = (v.x + bx * BLOCK - v.sx, v.y + by * BLOCK - v.sy);
                let i = (by * bw + bx) as usize;
                for (mask, (dx, dy, rw, rh)) in crate::overlays::edge_rects(0xFF) {
                    if let Some(p) = (0..np).map(|k| (phase + k) % np).find(|&p| planes[p][i] & mask != 0) {
                        f.fill(x + dx, y + dy, rw, rh, colours[p]);
                    }
                }
            }
        }
    }
    if flags.has(Overlay::RecentEvents) {
        // the sheet of 0x6A0820 here is game `+0x86E0` = `Headquarters.spr` (Game_ctor 0x650EE0; run 32 G): frames
        // 4..7 are 20 x 20, centred in the 32-pixel block by the + 6 (Dots.spr only when that file is missing)
        let (sheet, rgb) = crate::rooftop::art().map_or((&art.dots, &art.cursor_rgb), |a| (&a.hq, &art.symbol_rgb));
        for by in by0.max(0)..=by1.min(bh - 1) {
            for bx in bx0.max(0)..=bx1.min(bw - 1) {
                let Some(s) = crate::overlays::events(&w.game.city.blocks[(by * bw + bx) as usize]).and_then(|k| sheet.get(k)) else { continue };
                f.sprite(rgb, s, v.x + bx * BLOCK - v.sx + 6, v.y + by * BLOCK - v.sy + 6);
            }
        }
    }
    // the legend sprite with Land Value / Security / Hostility / Crime Hot Spots (flags 0x690): 0x4EE5B0 draws frame
    // 8 of the same sheet at the client's top right less its width and 0x10 (as the Rooftop's 0x756FE0)
    if flags.0 & 0x690 != 0 {
        if let Some(sp) = crate::rooftop::art().and_then(|a| a.hq.get(8)) {
            f.sprite(&art.symbol_rgb, sp, v.x + v.w - i32::from(sp.w) - 0x10, v.y);
        }
    }
    if let Some(marks) = marks {
        for m in marks.iter().filter(|m| m.kind == MarkerKind::Vehicle) {
            let (x, y) = (v.x + m.px - v.sx, v.y + m.py - v.sy);
            let c = match m.gang {
                Some(_) if crate::gang_colour::remapped(m.dot) => crate::gang_colour::recolour_rgb(0xE02020, m.dot),
                Some(_) => [0xE02020, 0x20C020, 0x3050FF, 0xFF8000][m.dot.min(3)],
                None => 0x202020,
            };
            f.fill(x - 1, y - 1, 3, 3, c);
        }
        for m in marks.iter().filter(|m| m.kind == MarkerKind::Person) {
            let (dot, pal) = dot_palette(m, &art.cursor_rgb);
            if let Some(s) = art.dots.get(dot) {
                let (x, y) = (v.x + m.px - v.sx, v.y + m.py - v.sy);
                f.sprite(&pal, s, x - i32::from(s.frame_w) / 2, y - i32::from(s.frame_h) / 2);
            }
        }
    }
    match sel {
        Some(Selection::Place { bx, by, tx, ty }) => {
            f.rect(v.x + bx * BLOCK - v.sx, v.y + by * BLOCK - v.sy, BLOCK, BLOCK, 0xFFFF00);
            let (x, y) = (v.x + plan_px(tx as i16, 0) - v.sx, v.y + plan_px(ty as i16, 0) - v.sy);
            let s = BLOCK / 5 + 1;
            f.rect(x, y, s, s, 0xFFFFFF);
        }
        Some(Selection::Object(id)) => {
            if let Some(m) = marks.and_then(|ms| ms.iter().find(|m| m.id == id)) {
                if let Some(s) = art.dots.get(6) {
                    let (x, y) = (v.x + m.px - v.sx, v.y + m.py - v.sy);
                    f.sprite(&art.cursor_rgb, s, x - i32::from(s.frame_w) / 2, y - i32::from(s.frame_h) / 2);
                }
            }
        }
        None => {}
    }
    f.reset_clip();
}

/// The tile grids a job card sends to the organiser's City Plan view (map messages to the view, 0x4F03E0: layer bit
/// 1 with grid `+0x1C0`, 2 with `+0x1BC`, 4 with `+0x1B8`, 0x1000 with `+0x1C4`).
#[derive(Debug, Clone, Default)]
pub struct Layers {
    /// Layer 1 (`+0x1C0`, the selectable area) set on every tile (0x411F60, Employ Police).
    pub l1_all: bool,
    /// Layer 1 as tiles: the job card's selectable grid `+0x2E08` (organiser/cardsel.rs).
    pub l1: Vec<(i32, i32)>,
    /// Layer 2 (`+0x1BC`): the organiser's map marks (`+0x2D7C`, the clipboard row's).
    pub l2: Vec<(i32, i32)>,
    /// Layer 4 (`+0x1B8`): the selection.
    pub l4: Vec<(i32, i32)>,
    /// Layer 0x1000 (`+0x1C4`): the allowed-area overlay.
    pub l1000: Vec<(i32, i32)>,
    /// Select mode 7 (Adjust protection) with layer 4 on: layer-1 tiles show their block's protection level.
    pub mode7: bool,
    /// Fan edition (docs/fan_orders_qol.md, run 82 m): Collect protection's blocks another team already collects
    /// from, drawn in [`TAKEN_COLOUR`] (not in the original; always empty in the Legacy edition).
    pub taken: Vec<(i32, i32)>,
}

/// The palette index of [`Layers::taken`]: 0xAE, a neutral grey (118, 118, 118) of `game.pal`.
pub const TAKEN_COLOUR: u8 = 0xAE;

impl Layers {
    pub fn is_empty(&self) -> bool {
        self.l2.is_empty() && self.l4.is_empty() && self.l1000.is_empty() && !self.l1_all && self.l1.is_empty() && !self.mode7 && self.taken.is_empty()
    }
}

/// [`draw`] with the job card's layers: in `CityPlanView_draw` 0x4EE5B0 the first test that applies colours a block
/// (one with a set tile: 0x411D80 over its 5 × 5 tiles) like an overlay block (the colour fill and the
/// `EcoOverlay.tyl` tile, ordinary block types only): Lieutenant's Area 0xFF, layer 4 0xBC (also over Lieutenant's
/// Area), layer 2 0xB7, layer 0x1000 0xD6, the overlays (only inside layer 1 when it is on), layer 1 0xE3 (not in
/// select mode 7).
pub fn draw_layers(f: &mut Frame, art: &Art, w: &World, v: &View, overlay: impl Into<Overlays>, l: &Layers) {
    draw_all(f, art, w, v, overlay.into(), (!l.is_empty()).then_some(l), None, None);
}

/// The marker nearest to a plan pixel within `r` pixels (people before vehicles).
pub fn pick(marks: &[Marker], px: i32, py: i32, r: i32) -> Option<ObjId> {
    let d = |m: &Marker| (m.px - px).pow(2) + (m.py - py).pow(2);
    marks
        .iter()
        .filter(|m| d(m) <= r * r)
        .min_by_key(|m| (m.kind == MarkerKind::Vehicle, d(m)))
        .map(|m| m.id)
}

/// Plan pixel → (block, tile).
pub fn place_at(w: &World, px: i32, py: i32) -> Option<Selection> {
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let (bx, by) = (px.div_euclid(BLOCK), py.div_euclid(BLOCK));
    if !(0..bw).contains(&bx) || !(0..bh).contains(&by) {
        return None;
    }
    let (tx, ty) = (px * 480 / BLOCK / 96, py * 480 / BLOCK / 96);
    Some(Selection::Place { bx, by, tx, ty })
}

/// The City Plan block label's text by block type `+0x64` (0x4EC3D0's switch); `None` for the types it has no
/// text for (0x3A..0x3D, 0x47 and up).
pub fn block_label(t: i64) -> Option<&'static str> {
    Some(match t {
        0..=3 | 0x27 => formats::tables::ui_text::exe(0x79C68C),
        4 => formats::tables::ui_text::exe(0x79C698),
        5 | 0x44..=0x46 => "Church",
        6 => formats::tables::ui_text::exe(0x79C6B0),
        7 => formats::tables::ui_text::exe(0x79C6C0),
        8 => formats::tables::ui_text::exe(0x79C6CC),
        9 => "Docks",
        10 => formats::tables::ui_text::exe(0x79C6E0),
        0xB..=0xE => formats::tables::ui_text::exe(0x79C6EC),
        0xF..=0x12 => formats::tables::ui_text::exe(0x79C6F8),
        0x13..=0x18 => "River",
        0x19..=0x21 | 0x3E..=0x43 => "Park",
        0x22..=0x25 => "Tramway",
        0x26 => formats::tables::ui_text::exe(0x79C71C),
        0x28 => formats::tables::ui_text::exe(0x79C730),
        0x29 => formats::tables::ui_text::exe(0x79C740),
        0x2A => formats::tables::ui_text::exe(0x79C750),
        0x2B => formats::tables::ui_text::exe(0x79C75C),
        0x2C => formats::tables::ui_text::exe(0x79C768),
        0x2D => formats::tables::ui_text::exe(0x79C77C),
        0x2E => formats::tables::ui_text::exe(0x79C78C),
        0x2F => formats::tables::ui_text::exe(0x79C79C),
        0x30 => "Museum",
        0x31 => formats::tables::ui_text::exe(0x79C7B0),
        0x32 => "Bank",
        0x33 => formats::tables::ui_text::exe(0x79C7CC),
        0x34 => formats::tables::ui_text::exe(0x79C7D8),
        0x35 => formats::tables::ui_text::exe(0x79C7E8),
        0x36 => formats::tables::ui_text::exe(0x79C7F8),
        0x37 => "Hotel",
        0x38 => formats::tables::ui_text::exe(0x79C814),
        0x39 => "School",
        _ => return None,
    })
}

/// The City Plan's "pick where to open the view" mode (`+0x128`, run 32). The strip's Rooftop View (zone 0x67) /
/// Street View (0x68) buttons (`CityPlan_view_buttons` 0x4EB620, on the press) and the keys Home / PgUp (scan
/// codes 0xC7 / 0xC9 in `CityPlanView_update` 0x4EC770, held: they only switch it on) start it:
///
/// - 0x67: off, or on for the street view -> on for the Rooftop view (`+0x128` = `+0x13C` = 1, size of mode 3);
///   on for the Rooftop view -> off (`+0x128` = 0, `+0x12C` = −1).
/// - 0x68: on for the street view -> off; else on for the street view (`+0x13C` = 0, size of mode 1). (It also
///   clears the overlays, 0x4EBF00(0), when `+0x140` = 3; not reachable: of the plan code only `CityPlanView_ctor` writes `+0x140` (0x4EAE0A, 0).)
/// - While it is on, every frame (0x4EB9C0, from the update): with the plan's zone 9 (its client) and no right drag
///   (`+0x8C`), the rectangle `+0x12C..+0x138` = the mouse .. the mouse + the size (screen pixels), else `+0x12C` =
///   −1; the draw 0x4EE5B0 outlines it (0x5D0430, 1 pixel, palette 0xBC, clipped to the client) and lights the
///   mode's button (0x737990(0x67 / 0x68)); the cursor over the client is none (0x4EE570 returns −1 for zone 9).
/// - With the left button down on the client (and the strip `+0x40` set, as in the city): `CityPlan_open_view_at`
///   0x4EB730 takes the map point of the rectangle's centre ((client mouse + scroll `+0x118/+0x11C` + size / 2) ·
///   0x1E0 / 32), closes the plan, opens the Rooftop (type 1) or street view (type 2) full screen (screen − (8,
///   0x19)) and centres it there (its slot 29, mode 4), then hands the overlay flags over (0x4F03E0 -> 0x759DA0 /
///   0x70E7B0). The press goes no further (button and capture cleared). The plan's own click (0x4ED9B0) is skipped
///   while the mode is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    /// `+0x13C`: for the Rooftop view (else the street view).
    pub rooftop: bool,
    /// `+0x170/+0x174`: the rectangle's size in plan pixels (0x4EBCD0).
    pub size: (i32, i32),
    /// `+0x12C/+0x130`: the rectangle's top-left (screen), None (`+0x12C` = −1) while the mouse is off the client.
    pub at: Option<(i32, i32)>,
}

impl Pick {
    /// 0x4EBCD0(client w, client h, mode): the part of the plan a view of the plan's client size shows. Mode 1 / 2
    /// (street view: 192 x 96 screen pixels per tile, 5 tiles per 32-pixel block), else (3, Rooftop) 100 pixels per
    /// block; the original's fixed-point steps kept.
    pub fn size_for(cw: i32, ch: i32, rooftop: bool) -> (i32, i32) {
        if rooftop {
            ((((cw << 12) / 100) << 5) >> 12, (((ch << 12) / 100) << 5) >> 12)
        } else {
            (((((cw << 12) / 0xC0) << 5) / 5) >> 12, (((((ch << 12) / 0x60) << 5) / 5) >> 12))
        }
    }

    fn new(rooftop: bool, v: &View) -> Pick {
        Pick { rooftop, size: Self::size_for(v.w, v.h, rooftop), at: None }
    }

    /// The press on strip zone 0x67 (`rooftop`) or 0x68 with the mode `cur` (0x4EB620).
    pub fn toggle(cur: Option<Pick>, rooftop: bool, v: &View) -> Option<Pick> {
        match (cur, rooftop) {
            (Some(p), true) if p.rooftop => None,
            (Some(p), false) if !p.rooftop => None,
            _ => Some(Self::new(rooftop, v)),
        }
    }

    /// Home (`rooftop`) / PgUp held (0x4EC770): the mode on for that view.
    pub fn key(rooftop: bool, v: &View) -> Pick {
        Self::new(rooftop, v)
    }

    /// 0x4EB9C0's rectangle for the mouse at frame (mx, my), `on_client` when the plan's zone there is 9.
    pub fn hover(&mut self, on_client: bool, mx: i32, my: i32) {
        self.at = on_client.then_some((mx, my));
    }

    /// 0x4EB730: the map point (0x60 units per tile) the new view centres on for a press at frame (mx, my).
    pub fn target(&self, v: &View, mx: i32, my: i32) -> (i32, i32) {
        let c = |m: i32, s: i32, size: i32| {
            let t = (m + s + size / 2) * 0x1E0;
            (t + ((t >> 31) & 0x1F)) >> 5
        };
        (c(mx - v.x, v.sx, self.size.0), c(my - v.y, v.sy, self.size.1))
    }

    /// The outline of 0x4EE5B0 (`+0x12C` ≠ −1): palette 0xBC, one pixel, clipped to the client.
    pub fn draw(&self, f: &mut Frame, art: &Art, v: &View) {
        let Some((x, y)) = self.at else { return };
        f.set_clip(v.x, v.y, v.x + v.w, v.y + v.h);
        f.rect(x, y, self.size.0, self.size.1, art.rgb[0xBC]);
        f.reset_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coloured_pack_landmark_keeps_its_picture_and_shows_a_band() {
        // an overlay tile with a colour-key hole lets the colour through; a solid one (the pack's) needs the band
        assert!(!pack_tint_hidden(None));
        assert!(!pack_tint_hidden(Some(&[])));
        assert!(!pack_tint_hidden(Some(&[5, 0, 5])));
        assert!(pack_tint_hidden(Some(&[5, 6, 7])));
        let mut f = Frame::new(40, 40);
        f.fill(0, 0, 40, 40, 0x111111);
        tint_frame(&mut f, 0xABCDEF, (8, 8, 24, 24));
        let px = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
        for (x, y) in [(8, 8), (9, 9), (31, 31), (30, 20), (20, 8), (8, 20)] {
            assert_eq!(px(x, y), 0xABCDEF, "band at {x},{y}");
        }
        // the picture inside the band and the ground outside it are untouched
        for (x, y) in [(10, 10), (20, 20), (29, 29), (7, 8), (32, 20)] {
            assert_eq!(px(x, y), 0x111111, "no band at {x},{y}");
        }
    }

    #[test]
    fn plan_courts_are_optional_and_position_stable() {
        let data: Vec<u8> = (1..=21).flat_map(|i| [i; 24 * 24]).collect();
        assert!(court(&data[1..], 1, 1, 0).is_none());
        assert!(court(&data, 8, 1, 0).is_none());
        for (row, kind) in [1, 2, 3, 15, 16, 17, 18].into_iter().enumerate() {
            let mut seen = std::collections::BTreeSet::new();
            for x in 0..32 {
                let pick = court(&data, kind, x, 0);
                assert_ne!(pick, court(&data, kind, x+1, 0));
                assert_ne!(pick, court(&data, kind, x, 1));
                seen.insert(pick.map_or(0, |v| usize::from(v[0])));
            }
            assert_eq!(seen, [0, 3*row+1, 3*row+2, 3*row+3].into_iter().collect());
        }
    }

    /// The pick mode of 0x4EB620 / 0x4EBCD0 / 0x4EB730: the buttons' toggles, the rectangle sizes of the 800 / 640
    /// plan clients, the map point of a press (the rectangle's centre, 15 map units per plan pixel).
    #[test]
    fn pick_mode_toggles_sizes_and_target() {
        let v = View { x: 4, y: 45, w: 792, h: 551, sx: 612, sy: -35 };
        assert_eq!(Pick::size_for(792, 551, false), (26, 36));
        assert_eq!(Pick::size_for(632, 431, false), (21, 28));
        assert_eq!(Pick::size_for(632, 431, true), (202, 137));
        assert_eq!(Pick::size_for(792, 551, true), (253, 176));
        // 0x68: on for the street view, again -> off; 0x67 switches it to the Rooftop view, again -> off
        let st = Pick::toggle(None, false, &v);
        assert_eq!(st.map(|p| (p.rooftop, p.size)), Some((false, (26, 36))));
        assert_eq!(Pick::toggle(st, false, &v), None);
        let rt = Pick::toggle(st, true, &v);
        assert_eq!(rt.map(|p| p.rooftop), Some(true));
        assert_eq!(Pick::toggle(rt, true, &v), None);
        assert_eq!(Pick::toggle(rt, false, &v).map(|p| p.rooftop), Some(false));
        // a press at (300, 250): client (296, 205) + scroll + half the rectangle, × 0x1E0 / 32
        let p = st.unwrap();
        assert_eq!(p.target(&v, 300, 250), ((296 + 612 + 13) * 15, (205 - 35 + 18) * 15));
        // negative points round towards zero as the original's shift with the sign fix
        let w = View { sx: -100, ..v };
        assert_eq!(p.target(&w, 4, 250).0, (-100 + 13) * 0x1E0 / 32);
        let mut q = p;
        q.hover(true, 10, 20);
        assert_eq!(q.at, Some((10, 20)));
        q.hover(false, 10, 20);
        assert_eq!(q.at, None);
    }

    #[test]
    fn border_pieces_follow_0x4ee5b0() {
        let (bw, bh) = (40, 32);
        assert_eq!(border_piece(-1, -1, bw, bh), Some(4));
        assert_eq!(border_piece(40, -1, bw, bh), Some(5));
        assert_eq!(border_piece(-1, 32, bw, bh), Some(6));
        assert_eq!(border_piece(40, 32, bw, bh), Some(7));
        assert_eq!(border_piece(-1, 5, bw, bh), Some(0));
        assert_eq!(border_piece(40, 5, bw, bh), Some(1));
        assert_eq!(border_piece(7, -1, bw, bh), Some(2));
        assert_eq!(border_piece(7, 32, bw, bh), Some(3));
        assert_eq!(border_piece(-2, 5, bw, bh), None);
    }

    /// The gang-building marks of 0x4EE5B0 on every block of the three saves against the emulator golden
    /// (tools/planmarkcase.py: the rule applied to the original's memory after its own loader).
    #[test]
    fn gang_marks_match_the_original() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        for (save, file) in [("Week 25.011", "w25"), ("sadasd.01", "sadasd"), ("sds.02", "sds")] {
            let gold = std::fs::read_to_string(format!("{}/tests/plan_marks/{file}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let Some(s) = crate::testdata::session(&g, save) else { continue };
            let w = &s.world;
            let me = player_gang_index(w);
            let ctls = centre_controllers(w);
            let mut got = vec![format!("dims {} {}", w.game.city.blocks_w, w.game.city.blocks_h), format!("me {me}")];
            let mut k2 = 0;
            for bi in 0..w.game.city.blocks.len() {
                k2 += usize::from(w.game.city.blocks[bi].tiles.get(12).is_some_and(|t| t.kind == 2));
                if let Some(k) = gang_mark(w, bi, me, ctls.get(&bi).copied()) {
                    got.push(format!("mark {bi} {k}"));
                }
            }
            got.push(format!("kind2 {k2}"));
            assert_eq!(got.join("\n"), gold.trim_end().replace('\r', ""), "{save}");
        }
    }

    #[test]
    fn positions_to_plan_pixels() {
        // 5 tiles of 96 sub-units = one 32-pixel block
        assert_eq!(plan_px(0, 0), 0);
        assert_eq!(plan_px(5, 0), 32);
        assert_eq!(plan_px(157, 48), (157 * 96 + 48) * 32 / 480);
        assert_eq!(plan_px(199, 95), 1279);
    }
}
