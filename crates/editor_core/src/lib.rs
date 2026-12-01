// SPDX-License-Identifier: GPL-3.0-or-later
//! Map editor data layer (docs/map_editor.md). Loads a city from any state file (saved game, scenario, tutorial)
//! into an editable model and writes it back with the original's writer: byte-identical when nothing was changed.
//! Depends only on `formats`; it does not modify simulation behavior.
//!
//! The model is the parsed [`formats::save::Save`]: every chunk is typed and serialises back exactly, so an edit
//! changes only the fields it means to. Edits go through [`City`] methods, which check their input; [`City::validate`]
//! checks the whole city against the limits of the original's format.

mod blocks;
mod avenue;
mod lots;
pub use avenue::{avenue_edge_kind, JunctionPass};
pub use lots::{is_church_type, is_lot_type, junction_object, ring_kind, LotMerge, LotSplit, CHURCH_RECORD, CHURCH_TILES};
pub use blocks::junction_bits;

use std::fmt;
use std::path::Path;

use formats::save::city::{Building, Kind3, Tile, TileBody};
use formats::save::header::Layout;
use formats::save::Save;

mod owner;
pub use owner::OwnerSite;
mod remove;
pub use remove::{RemoveSite, SiteContext};

/// Tiles per block side.
pub const BLOCK: u32 = 5;
/// The original's fixed map size in blocks (every shipped file; several functions hard-code 200 × 160 tiles).
pub const LEGACY_BLOCKS: (u32, u32) = (40, 32);
/// Run 82 j: the Fan edition's Huge city in blocks (`sim::map_size::MapSize::HUGE`, owner answer Q1 of
/// docs/fan_large_city.md); the editor opens, checks and saves it (Fan V2 layout).
pub const FAN_HUGE_BLOCKS: (u32, u32) = (80, 64);
/// Longest street name the original's generator gives (`Data\Street.ver` / `Street.hor`). The loader allocates each
/// name by its length (chunk 13), but the screens that print them are only known to work with these lengths.
/// Run 80 h: the buffers are not the limit (the location text 0x70A8A0 writes up to three names into >= 200 bytes,
/// the news death line 0x59A510 the killed-on headline into 272). How a longer name would lay out is not reachable: the
/// editor refuses it, so no screen of the port or the original ever gets one. Run 82 o: keeping 17 also matters for
/// maps played in the original exe: its word wrap `Text_flow` 0x6A3380 loops for ever on a word wider than its box
/// (`game::gfx::flow`, "Deviation"), and the original's own names (Street.ver / Street.hor) never test more.
pub const MAX_STREET_NAME: usize = 17;

#[derive(Debug)]
pub enum Error {
    /// The file could not be parsed or written (`formats`).
    Format(formats::Error),
    Io(std::io::Error),
    /// An edit was refused; the city is unchanged.
    Edit(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Edit(s) => write!(f, "edit refused: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<formats::Error> for Error {
    fn from(e: formats::Error) -> Error {
        Error::Format(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn refuse<T>(s: impl Into<String>) -> Result<T> {
    Err(Error::Edit(s.into()))
}

/// Street axis of chunk 13.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The `blocks_w + 1` north-south streets ("… AVE" / "… RD", `Data\Street.ver`).
    Vertical,
    /// The `blocks_h + 1` east-west streets ("… ST", `Data\Street.hor`).
    Horizontal,
}

/// A copy of one block's map fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockInfo {
    pub bx: u32,
    pub by: u32,
    /// `+0x64` block type (docs/systems/map.md: 0x14 river, 0x22-0x25 avenues, 0x26-0x29 railway, else buildings).
    pub block_type: u32,
    /// `+0x68` land value / density.
    pub land_value: u8,
    /// `+0x6E` building count, `+0x6F` minimum land value.
    pub buildings: u8,
    pub min_value: u8,
}

/// A copy of one tile's map fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileInfo {
    pub x: u32,
    pub y: u32,
    /// Tile kind (0 street, 1 lot, 2-10 buildings, 12 / 13 plain; docs/systems/map.md).
    pub kind: u8,
    /// Street tiles: the street kind (`+0x29`, index into the quarter table).
    pub street_kind: Option<u8>,
    /// Street tiles: the class byte `+0x28` (bit 0 pavement, bit 1 road).
    pub street_class: Option<u8>,
    /// Street tile of a junction (`Kind0B`).
    pub junction: bool,
    /// The look record `+0x18` (index into the `locations.dat` records).
    pub look: u16,
    /// Linked part of a multi-tile building (kinds 3 / 9 with `a != -1`): its anchor tile's map position.
    pub anchor: Option<(u32, u32)>,
    /// The tile's own position bytes `+4` / `+5` (equal to (x, y) except on bug GX5 tiles).
    pub own_pos: (u16, u16),
}

impl TileInfo {
    /// `Pos_is_building` 0x6064C0: kinds 1..11.
    pub fn is_building(&self) -> bool {
        (1..=11).contains(&self.kind)
    }
}

/// One entry of the river table (chunk 0, game `+0x1398`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiverColumn {
    /// Block row of the river in this column (bits 1-7 of the value).
    pub row: u8,
    /// The river runs diagonally here (bit 0).
    pub diagonal: bool,
    /// Rows it moves in this column (signed low byte of `step`).
    pub step: i8,
}

/// Flag word bits (tile `+0x38` bits 3..13 = saved `bits_38_b`; docs/systems/actions.md).
pub const FLAG_CLOSED: u16 = 0x40;
pub const FLAG_SHUT: u16 = 0x80;
pub const FLAG_OPEN: u16 = 0x100;
pub const FLAG_SALE: u16 = 0x200;

/// A copy of a business building's state ([`City::building_state`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildingState {
    /// The building's anchor tile.
    pub at: (u32, u32),
    pub kind: u8,
    /// Chunk 12 `+0x2C`: the controller object (a gang, or a hood of type 0x1C working for one) as a file reference.
    pub controller: Option<u32>,
    /// Chunk 12 `+0x30`: the owner gang object as a file reference.
    pub owner: Option<u32>,
    /// `+0x28` bit 4: the mark of a building nobody controls (closed / for sale to buyers).
    pub unowned_mark: bool,
    pub open: bool,
    pub closed: bool,
    pub shut_down: bool,
    pub for_sale: bool,
    /// `+0x38` & 7: 0 normal, else being built / raided (actions.md).
    pub state: u8,
}

/// The site of a New HQ ([`City::new_hq_site`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewHqSite {
    /// The HQ building (its anchor tile): becomes the gang's (owner and controller).
    pub building: (u32, u32),
    /// The building tile next to the centre: the HQ business's front `+0x56`.
    pub front: (u32, u32),
    /// The block centre: the new kind-2 HQ business (illegal type 10) and the gang's HQ `+0x2D0`.
    pub centre: (u32, u32),
}

/// A problem [`City::validate`] found: the original would not load the city, or would load it into a state the
/// game never makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub what: String,
}

/// An editable city. See the module docs.
#[derive(Debug, Clone)]
pub struct City {
    save: Save,
    /// The file's optional Fan block records other than the format record, kept through the edits and
    /// written back; `None` = none (every original file).
    fan: Option<Vec<u8>>,
    dirty: bool,
    /// `locations.dat` record table (`table[category]` = first record of each category) and the four door bytes of
    /// every record (west, south, north, east; -1 none), when the install was given ([`City::set_locations`]).
    locations: Option<Locations>,
}

#[derive(Debug, Clone)]
struct Locations {
    table: Vec<u32>,
    doors: Vec<[i8; 4]>,
}

impl City {
    /// Loads any state file (saved game, scenario, tutorial).
    pub fn load(path: &Path) -> Result<City> {
        City::from_bytes(&std::fs::read(path)?)
    }

    pub fn from_bytes(file: &[u8]) -> Result<City> {
        let (save, fan) = formats::save::parse_fan(file)?;
        Ok(City { save, fan: fan.as_deref().and_then(fan_rest), dirty: false, locations: None })
    }

    /// The file's Fan block records other than the format record (see the field), if any.
    pub fn fan_records(&self) -> Option<&[u8]> {
        self.fan.as_deref()
    }

    /// The file bytes, written by the same writer as the original (`formats::save::write_chunks`): byte-identical to
    /// the loaded file when nothing was changed.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(formats::save::write::save_file(&self.save, self.fan.as_deref())?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.to_bytes()?)?;
        Ok(())
    }

    /// Reads `Graphics\Map Graphics\locations.dat` of an install: needed for the building edits (category and door
    /// checks). Read only.
    pub fn set_locations(&mut self, game_dir: &Path) -> Result<()> {
        let data = std::fs::read(game_dir.join("Graphics").join("Map Graphics").join("locations.dat"))?;
        let l = formats::locations::parse_locations(&data)?;
        self.locations = Some(Locations {
            table: l.table.clone(),
            doors: l.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect(),
        });
        Ok(())
    }

    /// Saved layout (`Saved Games`, tutorials) or scenario layout (`Scenarios`).
    pub fn layout(&self) -> Layout {
        self.save.game.layout
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Read-only access to everything (for views that have no typed accessor yet).
    pub fn raw(&self) -> &Save {
        &self.save
    }

    pub fn size_blocks(&self) -> (u32, u32) {
        (self.save.game.city.blocks_w, self.save.game.city.blocks_h)
    }

    /// Run 82 j (Fan large city step 7): a Fan large city (wider or taller than 40 x 32, saved in the Fan V2 layout,
    /// `formats::save::is_large_city`): its junction vertex stride `blocks_w + 1` (`sim::map_size::MapSize::
    /// junction_stride`); `None` for every other city (the original's 0x29).
    pub fn large_stride(&self) -> Option<i32> {
        let (w, h) = self.size_blocks();
        formats::save::is_large_city(w, h).then_some(w as i32 + 1)
    }

    pub fn size_tiles(&self) -> (u32, u32) {
        let (w, h) = self.size_blocks();
        (w * BLOCK, h * BLOCK)
    }

    fn tile_index(&self, x: u32, y: u32) -> Option<(usize, usize)> {
        let (w, h) = self.size_tiles();
        if x >= w || y >= h {
            return None;
        }
        let bw = self.save.game.city.blocks_w;
        Some((((y / BLOCK) * bw + x / BLOCK) as usize, (BLOCK * (y % BLOCK) + x % BLOCK) as usize))
    }

    fn raw_tile(&self, x: u32, y: u32) -> Option<&Tile> {
        let (b, k) = self.tile_index(x, y)?;
        self.save.game.city.blocks.get(b)?.tiles.get(k)
    }

    pub fn block(&self, bx: u32, by: u32) -> Option<BlockInfo> {
        let b = self.save.game.city.block(bx as usize, by as usize)?;
        Some(BlockInfo { bx, by, block_type: b.v_64, land_value: b.b_68, buildings: b.b_6e, min_value: b.b_6f })
    }

    pub fn tile(&self, x: u32, y: u32) -> Option<TileInfo> {
        let t = self.raw_tile(x, y)?;
        let (street_kind, street_class, junction) = match &t.body {
            TileBody::Kind0 { b_29, b_28, .. } => (Some(*b_29), Some(*b_28), false),
            TileBody::Kind0B { b_29, b_28, .. } => (Some(*b_29), Some(*b_28), true),
            _ => (None, None, false),
        };
        let anchor = (matches!(t.kind, 3 | 9) && t.a != -1)
            .then(|| (x - x % BLOCK + (t.a as i16) as u32, y - y % BLOCK + (t.b as i16) as u32));
        Some(TileInfo {
            x,
            y,
            kind: t.kind,
            street_kind,
            street_class,
            junction,
            look: t.base.path_c,
            anchor,
            own_pos: (t.base.b_4, t.base.b_5),
        })
    }

    pub fn street_name(&self, axis: Axis, i: usize) -> Option<String> {
        let s = &self.save.game.street_names;
        let v = match axis {
            Axis::Vertical => &s.vertical,
            Axis::Horizontal => &s.horizontal,
        };
        v.get(i).map(|n| n.iter().map(|&b| b as char).collect())
    }

    /// The four gangs' HQ tiles (gang `+0x2D0`, the kind-2 tile of illegal type 10 that `Gang_move_hq` 0x6DBC70 sets
    /// and every "go to the HQ" reads; `None` when the gang has no HQ on the map). Run 59 d: was `+0x2D6`, which is
    /// the **hideaway** ([`City::hideaways`]); the saves keep both on one tile, the scenarios do not (`Scene1.dat`:
    /// every gang's `+0x2D6` is another tile, mostly a street).
    pub fn hqs(&self) -> Vec<Option<(i16, i16)>> {
        self.gang_objs().iter().map(|g| &g.pos_2d0).map(|p| (p.x >= 0 && p.y >= 0).then_some((p.x, p.y))).collect()
    }

    /// The gang objects of every gang slot: chunks 6..9 and, in a Fan city of more than four gangs (run 82 aa,
    /// docs/fan_eight_gangs.md), the extra gang chunks (`GANG_CHUNK_MORE` + k).
    pub fn gang_objs(&self) -> Vec<&formats::save::objects::person::Gang> {
        let o = &self.save.objects;
        [&o.chunk6.gang, &o.chunk7.gang].into_iter().chain(o.chunk8.iter().chain(&o.chunk9.gang3).chain(&o.more_gangs).map(|m| &m.gang)).collect()
    }

    /// The number of gang slots (4, or 5..8 in a Fan city of more gangs).
    pub fn gang_count(&self) -> usize {
        self.save.gang_count()
    }

    /// The four gangs' hideaway tiles (gang `+0x2D6`, set by `Gang_move_hideaway` 0x6DBC40; `None` when off the map).
    pub fn hideaways(&self) -> Vec<Option<(i16, i16)>> {
        self.gang_objs().iter().map(|g| &g.pos_2d6).map(|p| (p.x >= 0 && p.y >= 0).then_some((p.x, p.y))).collect()
    }

    /// The tiles gang `gi`'s HQ may move to, as the original's Move HQ (`hq_safety` 0x6DBC70's candidate test, run
    /// 49 c4; `sim::gang_ai_handlers9::hq_safety_opt`): the gang's own kind-2 tiles of list `+0x1FC` in list order
    /// whose kind-2 business type `+0x54` is 10 (an illegal HQ business), flag word bit 0x20 clear and state
    /// (`+0x38` & 7) 0; the present HQ is left out.
    pub fn hq_targets(&self, gi: usize) -> Vec<(u32, u32)> {
        let Some((g, _)) = self.save.refs.gangs.get(gi) else { return Vec::new() };
        let hq = self.hqs().get(gi).copied().flatten();
        g.tiles_1fc
            .iter()
            .map(|p| (u32::from(p[0]), u32::from(p[1])))
            .filter(|&(x, y)| hq != Some((x as i16, y as i16)) && self.hq_ready(x, y))
            .collect()
    }

    /// A kind-2 tile of business type 10, flag 0x20 clear, state 0.
    fn hq_ready(&self, x: u32, y: u32) -> bool {
        match self.raw_tile(x, y).map(|t| &t.body) {
            Some(TileBody::Kind2 { building, k2 }) => k2.b_54 == 10 && building.bits_38_b & 0x20 == 0 && building.bits_38_a & 7 == 0,
            _ => false,
        }
    }

    /// Checks a Move HQ edit (the move itself rewrites people, so the editor app runs it on the game's World; see
    /// docs/map_editor.md §7): gang `gi` exists and `to` is one of [`City::hq_targets`].
    pub fn check_hq_move(&self, gi: usize, to: (u32, u32)) -> Result<()> {
        if gi >= self.save.refs.gangs.len().min(self.gang_count()) {
            return refuse(format!("no gang {gi} (0..={})", self.gang_count() - 1));
        }
        let (x, y) = to;
        if self.tile(x, y).is_none() {
            return refuse(format!("({x}, {y}) is off the map"));
        }
        if self.hqs()[gi] == Some((x as i16, y as i16)) {
            return refuse(format!("({x}, {y}) is already gang {gi}'s HQ"));
        }
        let t = self.hq_targets(gi);
        if !t.contains(&to) {
            let list = if t.is_empty() { "none: the gang owns no other HQ building".to_string() } else { format!("{t:?}") };
            return refuse(format!(
                "({x}, {y}) is not a building gang {gi}'s HQ can move to (its own kind-2 HQ-type building, open, not raided); targets: {list}"
            ));
        }
        Ok(())
    }

    /// Checks the map side of a **New HQ** edit (docs/map_editor.md §8) and gives its site: `at` (any tile of the
    /// building; a linked part means its anchor) is the HQ building, a kind-3 or kind-9 anchor, and its block's centre
    /// tile is a plain kind-1 tile, which becomes the HQ business (kind 2, illegal type 10). The same site test as
    /// the original's start HQs (`Gang_place_hqs` 0x6566A0: a kind-3 business or a kind-9 tile whose block centre is
    /// kind 1; docs/systems/new_city.md) and the game's own way to a new HQ (New HQ goal 43: a building of the gang,
    /// the type-10 business built on the centre by `Building_construct` 0x556110, then `Gang_move_hq`), without the
    /// generator's search preferences (quadrant, land value, income group). The building must touch the centre (a
    /// tile of it next to the centre is the HQ's front `+0x56`; the anchor when it touches). Ownership (the building
    /// is not another gang's) needs the objects: the editor app checks it on the game's World.
    pub fn new_hq_site(&self, gi: usize, at: (u32, u32)) -> Result<NewHqSite> {
        if gi >= self.save.refs.gangs.len().min(self.gang_count()) {
            return refuse(format!("no gang {gi} (0..={})", self.gang_count() - 1));
        }
        let Some(t) = self.tile(at.0, at.1) else { return refuse(format!("{at:?} is off the map")) };
        let at = t.anchor.unwrap_or(at);
        let Some(a) = self.tile(at.0, at.1) else { return refuse(format!("{at:?} is off the map")) };
        if !matches!(a.kind, 3 | 9) || a.anchor.is_some() {
            return refuse(format!("{at:?} is not a business or house building (kind 3 / 9; kind {})", a.kind));
        }
        let centre = (at.0 - at.0 % BLOCK + 2, at.1 - at.1 % BLOCK + 2);
        if !matches!(self.raw_tile(centre.0, centre.1).map(|t| &t.body), Some(TileBody::Kind1 { .. })) {
            let k = self.tile(centre.0, centre.1).map_or(0, |t| t.kind);
            return refuse(format!("the centre {centre:?} of the building's block is kind {k}, not a plain kind-1 tile: no room for an HQ business there"));
        }
        let p = Some((at.0 as i16, at.1 as i16));
        if self.hqs().contains(&p) || self.hideaways().contains(&p) {
            return refuse(format!("{at:?} is a gang HQ or hideaway"));
        }
        // the building's tiles in its block (the anchor first, then the linked parts naming it) next to the centre
        let (x0, y0) = (at.0 - at.0 % BLOCK, at.1 - at.1 % BLOCK);
        let next = |&(x, y): &(u32, u32)| x.abs_diff(centre.0) + y.abs_diff(centre.1) == 1;
        let front = std::iter::once(at)
            .chain((0..BLOCK * BLOCK).map(|i| (x0 + i % BLOCK, y0 + i / BLOCK)).filter(|&(x, y)| self.tile(x, y).is_some_and(|t| t.anchor == Some(at))))
            .find(next);
        let Some(front) = front else {
            return refuse(format!("the building at {at:?} does not touch its block's centre {centre:?}: an HQ needs its front next to the centre"));
        };
        Ok(NewHqSite { building: at, front, centre })
    }

    /// The state of the building at `at` (any tile of it: a linked part gives its anchor's state): `None` for a tile
    /// that is no building with business fields (kinds 2, 3 / 9 anchors; docs/systems/actions.md "flag word").
    pub fn building_state(&self, at: (u32, u32)) -> Option<BuildingState> {
        let t = self.tile(at.0, at.1)?;
        let (x, y) = t.anchor.unwrap_or(at);
        let (bi, k) = self.tile_index(x, y)?;
        let tl = &self.save.game.city.blocks[bi].tiles[k];
        let b = match &tl.body {
            TileBody::Kind2 { building, .. } | TileBody::Kind3 { building, .. } => building,
            _ => return None,
        };
        let r = self.save.refs.tiles.iter().find(|r| r.block as usize == bi && usize::from(r.tile) == k);
        let f = b.bits_38_b;
        Some(BuildingState {
            at: (x, y),
            kind: tl.kind,
            controller: r.and_then(|r| r.f_2c),
            owner: r.and_then(|r| r.f_30),
            unowned_mark: b.bits_28 & 0x10 != 0,
            open: f & FLAG_OPEN != 0,
            closed: f & FLAG_CLOSED != 0,
            shut_down: f & FLAG_SHUT != 0,
            for_sale: f & FLAG_SALE != 0,
            state: b.bits_38_a & 7,
        })
    }

    /// Opens or closes a gang's business, as the building window's open / close button (action 0x24,
    /// docs/systems/actions.md): close = flag 0x40 set, 0x100 cleared (at once); open = 0x100 set, 0x40 cleared (the
    /// game sets 0x100 at once and lets the week end clear 0x40; in a start file both are the same). Refused unless
    /// the building has an owner gang (chunk 12 `+0x30`; the button is the owner's), state 0 (the button is
    /// disabled while it is being built / raided) and neither shut down (0x80) nor for sale (0x200), as the window's
    /// button rules.
    pub fn set_building_open(&mut self, at: (u32, u32), open: bool) -> Result<()> {
        let s = self.owned_state(at, "open / close")?;
        if s.shut_down || s.for_sale {
            return refuse(format!("{:?} is shut down or for sale: the game disables open / close", s.at));
        }
        let b = self.building_mut(s.at);
        let f = b.bits_38_b;
        b.bits_38_b = if open { (f | FLAG_OPEN) & !FLAG_CLOSED } else { (f | FLAG_CLOSED) & !FLAG_OPEN };
        if b.bits_38_b != f {
            self.dirty = true;
        }
        Ok(())
    }

    /// Puts a gang's building up for sale or takes it off again (flag 0x200, the window's Sell button, action
    /// 0x27: at the week end `Gang_sell_property` 0x6D8E60 sells it for the owner). Refused unless the building has an
    /// owner gang, state 0 and is not shut down; a gang HQ / hideaway is refused too (selling it would leave the
    /// gang's people without their HQ).
    pub fn set_for_sale(&mut self, at: (u32, u32), sale: bool) -> Result<()> {
        let s = self.owned_state(at, "sell")?;
        if s.shut_down {
            return refuse(format!("{:?} is shut down: the game disables Sell", s.at));
        }
        let p = Some((s.at.0 as i16, s.at.1 as i16));
        if sale && (self.hqs().contains(&p) || self.hideaways().contains(&p)) {
            return refuse(format!("{:?} is a gang HQ or hideaway", s.at));
        }
        let b = self.building_mut(s.at);
        let f = b.bits_38_b;
        b.bits_38_b = if sale { f | FLAG_SALE } else { f & !FLAG_SALE };
        if b.bits_38_b != f {
            self.dirty = true;
        }
        Ok(())
    }

    fn owned_state(&self, at: (u32, u32), what: &str) -> Result<BuildingState> {
        let Some(s) = self.building_state(at) else {
            return refuse(format!("{at:?} is not a business building (kind 2, 3 / 9)"));
        };
        if s.owner.is_none() {
            return refuse(format!("{:?} has no owner gang: only the owner can {what} it", s.at));
        }
        if s.state != 0 {
            return refuse(format!("{:?} is in state {} (being built / raided): the game disables {what}", s.at, s.state));
        }
        Ok(s)
    }

    fn building_mut(&mut self, at: (u32, u32)) -> &mut Building {
        let (bi, k) = self.tile_index(at.0, at.1).expect("checked tile");
        match &mut self.save.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind2 { building, .. } | TileBody::Kind3 { building, .. } => building,
            _ => unreachable!("checked building"),
        }
    }

    /// Replaces the whole file model with `file` (an edit the editor app computed on the game's World, e.g. Move
    /// HQ): parsed and checked to have the same map size; the locations table is kept.
    pub fn replace_file(&mut self, file: &[u8]) -> Result<()> {
        let (save, fan) = formats::save::parse_fan(file)?;
        if (save.game.city.blocks_w, save.game.city.blocks_h) != self.size_blocks() {
            return refuse("the new file has another map size");
        }
        self.save = save;
        // an edit's file carries the Fan records it rewrote (run 82 ac: Add gang); an edit without any keeps the
        // opened file's
        if let Some(r) = fan.as_deref().and_then(fan_rest) {
            self.fan = Some(r);
        }
        self.dirty = true;
        Ok(())
    }

    pub fn river(&self) -> Vec<RiverColumn> {
        self.save
            .game
            .chunk0
            .history
            .iter()
            .map(|e| RiverColumn { row: ((e.value >> 1) & 0x7F) as u8, diagonal: e.value & 1 != 0, step: e.step as u8 as i8 })
            .collect()
    }

    // ---- edits ----

    /// Renames a street (chunk 13). Plain text with no derived data: the original's loader allocates each name by
    /// its length. Accepted: 1..=[`MAX_STREET_NAME`] characters of `A-Z 0-9 space ' . -`.
    pub fn set_street_name(&mut self, axis: Axis, i: usize, name: &str) -> Result<()> {
        check_street_name(name)?;
        let s = &mut self.save.game.street_names;
        let v = match axis {
            Axis::Vertical => &mut s.vertical,
            Axis::Horizontal => &mut s.horizontal,
        };
        let Some(slot) = v.get_mut(i) else { return refuse(format!("no street {i} on this axis")) };
        let new = name.as_bytes().to_vec();
        if *slot != new {
            *slot = new;
            self.dirty = true;
        }
        Ok(())
    }

    /// Swaps the looks (the whole look object `+0x0C..+0x1E`: record, piece list, the other look words) of two
    /// one-tile buildings of the same kind and the same `locations.dat` category, so both stay buildings the game
    /// could have made. Refused unless: both are kind 3 or 9 tiles that are neither a linked part nor the anchor of
    /// one, the records are in the same category, and each tile keeps at least one door onto a street tile if it had
    /// one before. Needs [`City::set_locations`].
    pub fn swap_building_looks(&mut self, a: (u32, u32), b: (u32, u32)) -> Result<()> {
        let Some(loc) = &self.locations else { return refuse("locations.dat not loaded (set_locations)") };
        if a == b {
            return refuse("same tile");
        }
        for &(x, y) in &[a, b] {
            let Some(t) = self.tile(x, y) else { return refuse(format!("({x}, {y}) is off the map")) };
            if !matches!(t.kind, 3 | 9) {
                return refuse(format!("({x}, {y}) is kind {}, not a one-tile building (kind 3 / 9)", t.kind));
            }
            if t.anchor.is_some() || self.is_anchor(x, y) {
                return refuse(format!("({x}, {y}) is part of a multi-tile building"));
            }
        }
        let (ta, tb) = (self.tile(a.0, a.1).unwrap(), self.tile(b.0, b.1).unwrap());
        if ta.kind != tb.kind {
            return refuse(format!("different kinds ({} and {})", ta.kind, tb.kind));
        }
        let (ca, cb) = (category(&loc.table, ta.look), category(&loc.table, tb.look));
        if ca.is_none() || ca != cb {
            return refuse(format!("looks {} and {} are not in one locations.dat category", ta.look, tb.look));
        }
        for (&(x, y), old, new) in [(&a, ta.look, tb.look), (&b, tb.look, ta.look)] {
            if self.street_doors(x, y, old) > 0 && self.street_doors(x, y, new) == 0 {
                return refuse(format!("({x}, {y}) would lose its street door"));
            }
        }
        let (ia, ib) = (self.tile_index(a.0, a.1).unwrap(), self.tile_index(b.0, b.1).unwrap());
        let la = Look::take(&self.save.game.city.blocks[ia.0].tiles[ia.1]);
        let lb = Look::take(&self.save.game.city.blocks[ib.0].tiles[ib.1]);
        lb.put(&mut self.save.game.city.blocks[ia.0].tiles[ia.1]);
        la.put(&mut self.save.game.city.blocks[ib.0].tiles[ib.1]);
        self.dirty = true;
        Ok(())
    }

    /// Builds an **unowned, empty one-tile building** on the lot at `lot`: a kind-3 business closed / for sale with no
    /// controller and no owner, the state of the shipped saves' five unowned businesses (`Week 25.011`). The business
    /// type and the look are copied from `template`, an existing one-tile kind-3 building of this city (so look and
    /// type are a pair the game made). As the original's `Lot_build` 0x54FA60 size 1 (`sim::World::build_lot`, run 35
    /// K3), the tile is a fresh `TileKind3_ctor` 0x626520 object (nothing of the lot's building fields kept),
    /// `Business_setup`'s fields (type, protection, start percent, efficiency, bank) as the template's, and the
    /// record's supply `+0x64` rises by 0x40; unlike it no owner Actor is made (the editor makes no people).
    ///
    /// Refused unless: the lot is a kind-1 tile that is not its block's centre (the original never builds a one-tile
    /// building there), has no controller / owner (chunk 12), no gang bits and no tile objects; the block is a
    /// business block (type 0x0F..=0x12, the types `Lot_build` gives a block with a one-tile business); the template's
    /// look has a door onto a street tile at the lot. Needs [`City::set_locations`]. Derived data: the block's
    /// building count (see [`City::clear_to_lot`]); the chunk-12 tile entry stays (both are building tiles).
    pub fn build_on_lot(&mut self, lot: (u32, u32), template: (u32, u32)) -> Result<()> {
        if self.locations.is_none() {
            return refuse("locations.dat not loaded (set_locations)");
        }
        let (x, y) = lot;
        let Some((bi, k)) = self.tile_index(x, y) else { return refuse(format!("({x}, {y}) is off the map")) };
        let t = &self.save.game.city.blocks[bi].tiles[k];
        let TileBody::Kind1 { building } = &t.body else {
            return refuse(format!("({x}, {y}) is kind {}, not a lot (kind 1)", t.kind));
        };
        if k == 12 {
            return refuse(format!("({x}, {y}) is the block centre: the original builds no one-tile building there"));
        }
        if building.b_3c != 0 || !t.base.subs.is_empty() {
            return refuse(format!("({x}, {y}) is not empty (gang bits or tile objects)"));
        }
        if self.tile_owned(bi, k) {
            return refuse(format!("({x}, {y}) has a controller or owner"));
        }
        let block_type = self.save.game.city.blocks[bi].v_64;
        if !(0x0F..=0x12).contains(&block_type) {
            return refuse(format!("block type {block_type:#x} is not a business block (0x0F..=0x12)"));
        }
        let Some(tt) = self.tile(template.0, template.1) else { return refuse("template is off the map") };
        if tt.kind != 3 || tt.anchor.is_some() || self.is_anchor(template.0, template.1) {
            return refuse("template is not a one-tile business (kind 3, no parts)");
        }
        if self.street_doors(x, y, tt.look) == 0 {
            return refuse(format!("look {} has no door onto a street at ({x}, {y})", tt.look));
        }
        let (tb, tk) = self.tile_index(template.0, template.1).unwrap();
        let tmpl = self.save.game.city.blocks[tb].tiles[tk].clone();
        let TileBody::Kind3 { k3: tk3, .. } = &tmpl.body else { return refuse("template has no business fields") };
        let rec = self.save.game.economy.group_first[0] as usize + usize::from(tk3.b_44);
        if rec >= self.save.game.economy.businesses.len() {
            return refuse(format!("template business type {} has no economics record", tk3.b_44));
        }
        let before = self.count_buildings(bi);
        // ctor 0x626520 defaults (+0x50 = 8, +0x51 = 1, +0x5A = 1) and Business_setup's fields (as sim::World::build_lot)
        let k3 = Kind3 {
            b_44: tk3.b_44,
            w_4e: tk3.w_4e,
            w_54: 0,
            b_50: 8,
            b_51: 1,
            w_56: 0,
            b_52: tk3.b_52,
            w_58: [0, 1, 0, 0],
            b_4c: tk3.b_4c,
            v_48: tk3.v_48,
            w_64: [0; 3],
            v_60: 0,
        };
        let tl = &mut self.save.game.city.blocks[bi].tiles[k];
        Look::take(&tmpl).put(tl);
        tl.kind = 3;
        tl.base.b_7 = 3;
        tl.a = -1;
        tl.b = -1;
        tl.body = TileBody::Kind3 { building: unowned_building(0), k3 };
        let r = &mut self.save.game.economy.businesses[rec];
        r.i_58[3] = r.i_58[3].wrapping_add(0x40);
        self.update_count(bi, before);
        self.dirty = true;
        Ok(())
    }

    /// Turns an **unowned, empty one-tile building** back into a lot, as the original's `Tile_clear_building`
    /// 0x550A70 does to a closed business (`sim::block_lots::to_lot`): a fresh kind-1 tile with the building's
    /// countdown `+0x34`, `+0x28` bit 4 set, the look kept with `+0x12` = 1, and the record's supply `+0x64` -0x40
    /// when it is above 0x3F.
    ///
    /// Refused unless the tile is a kind-3 business that is neither a linked part nor an anchor, has no controller /
    /// owner (chunk 12), is in no gang's tile list, has no gang bits and no tile objects, and is no gang HQ.
    /// Derived data: the block's building count `+0x6E` (`Block_week`'s land-value rescale reads it; it is set to
    /// the new count when it held the old count, so the land value `+0x68` stays as it is); the chunk-12 tile entry
    /// stays. Territory is unchanged (no gang held the tile).
    pub fn clear_to_lot(&mut self, at: (u32, u32)) -> Result<()> {
        let (x, y) = at;
        let Some(t) = self.tile(x, y) else { return refuse(format!("({x}, {y}) is off the map")) };
        if t.kind != 3 || t.anchor.is_some() || self.is_anchor(x, y) {
            return refuse(format!("({x}, {y}) is not a one-tile business (kind 3, no parts)"));
        }
        let (bi, k) = self.tile_index(x, y).unwrap();
        let tl = &self.save.game.city.blocks[bi].tiles[k];
        let TileBody::Kind3 { building, k3 } = &tl.body else { return refuse("not a business tile") };
        if building.b_3c != 0 || !tl.base.subs.is_empty() {
            return refuse(format!("({x}, {y}) is not empty (gang bits or tile objects)"));
        }
        let countdown = building.b_34;
        let rec = self.save.game.economy.group_first[0] as usize + usize::from(k3.b_44);
        if self.tile_owned(bi, k) {
            return refuse(format!("({x}, {y}) has a controller or owner"));
        }
        if self.in_gang_lists(x, y) {
            return refuse(format!("({x}, {y}) is in a gang's building list"));
        }
        if self.hqs().contains(&Some((x as i16, y as i16))) || self.hideaways().contains(&Some((x as i16, y as i16))) {
            return refuse(format!("({x}, {y}) is a gang HQ or hideaway"));
        }
        let before = self.count_buildings(bi);
        let tl = &mut self.save.game.city.blocks[bi].tiles[k];
        tl.kind = 1;
        tl.base.b_7 = 1;
        tl.base.path_12 = 1;
        tl.a = -1;
        tl.b = -1;
        tl.body = TileBody::Kind1 { building: unowned_building(countdown) };
        if let Some(r) = self.save.game.economy.businesses.get_mut(rec) {
            if (r.i_58[3] as i32) > 0x3F {
                r.i_58[3] = r.i_58[3].wrapping_sub(0x40);
            }
        }
        self.update_count(bi, before);
        self.dirty = true;
        Ok(())
    }

    /// Swaps the looks of two whole **multi-tile buildings** of the same footprint (anchor + linked parts, kinds 3 /
    /// 9): tile by tile, each look object goes to the tile at the same place relative to the other anchor. The
    /// anchors, the parts' anchor links (`a`, `b`) and every building field stay, so both buildings keep their shape.
    /// `a` and `b` may be any tile of each building. Refused unless both are multi-tile buildings with the same
    /// footprint (part offsets) and the same kinds tile by tile, every pair of looks is in one `locations.dat`
    /// category, and each building keeps a street door if it had one. Needs [`City::set_locations`].
    pub fn swap_multi_looks(&mut self, a: (u32, u32), b: (u32, u32)) -> Result<()> {
        let Some(loc) = &self.locations else { return refuse("locations.dat not loaded (set_locations)") };
        let table = loc.table.clone();
        let ga = self.building_group(a)?;
        let gb = self.building_group(b)?;
        if ga[0] == gb[0] {
            return refuse("same building");
        }
        if ga.len() < 2 || gb.len() < 2 {
            return refuse("not a multi-tile building (one-tile buildings: swap_building_looks)");
        }
        let rel = |g: &[(u32, u32)]| -> Vec<(i32, i32, u8)> {
            g.iter().map(|&(x, y)| (x as i32 - g[0].0 as i32, y as i32 - g[0].1 as i32, self.tile(x, y).unwrap().kind)).collect()
        };
        if rel(&ga) != rel(&gb) {
            return refuse("the buildings have different footprints or kinds");
        }
        for (&p, &q) in ga.iter().zip(&gb) {
            let (lp, lq) = (self.tile(p.0, p.1).unwrap().look, self.tile(q.0, q.1).unwrap().look);
            let (cp, cq) = (category(&table, lp), category(&table, lq));
            if cp.is_none() || cp != cq {
                return refuse(format!("looks {lp} at {p:?} and {lq} at {q:?} are not in one locations.dat category"));
            }
        }
        let doors = |c: &City, g: &[(u32, u32)], from: &[(u32, u32)]| -> usize {
            g.iter().zip(from).map(|(&(x, y), &(fx, fy))| c.street_doors(x, y, c.tile(fx, fy).unwrap().look)).sum()
        };
        if (doors(self, &ga, &ga) > 0 && doors(self, &ga, &gb) == 0) || (doors(self, &gb, &gb) > 0 && doors(self, &gb, &ga) == 0) {
            return refuse("a building would lose its street door");
        }
        for (&p, &q) in ga.iter().zip(&gb) {
            let (ip, iq) = (self.tile_index(p.0, p.1).unwrap(), self.tile_index(q.0, q.1).unwrap());
            let lp = Look::take(&self.save.game.city.blocks[ip.0].tiles[ip.1]);
            let lq = Look::take(&self.save.game.city.blocks[iq.0].tiles[iq.1]);
            lq.put(&mut self.save.game.city.blocks[ip.0].tiles[ip.1]);
            lp.put(&mut self.save.game.city.blocks[iq.0].tiles[iq.1]);
        }
        self.dirty = true;
        Ok(())
    }

    /// The tiles of the kind-3 / 9 building at `at`: its anchor first, then its linked parts in file order (a
    /// one-tile building gives just itself).
    pub fn building_group(&self, at: (u32, u32)) -> Result<Vec<(u32, u32)>> {
        let Some(t) = self.tile(at.0, at.1) else { return refuse(format!("{at:?} is off the map")) };
        if !matches!(t.kind, 3 | 9) {
            return refuse(format!("{at:?} is kind {}, not a kind-3 / 9 building", t.kind));
        }
        let anchor = t.anchor.unwrap_or(at);
        let (bx, by) = (anchor.0 - anchor.0 % BLOCK, anchor.1 - anchor.1 % BLOCK);
        let mut g = vec![anchor];
        for k in 0..BLOCK * BLOCK {
            let p = (bx + k % BLOCK, by + k / BLOCK);
            if p != anchor && self.tile(p.0, p.1).and_then(|t| t.anchor) == Some(anchor) {
                g.push(p);
            }
        }
        Ok(g)
    }

    /// Chunk 12: the building tile has a controller (`+0x2C`) or an owner (`+0x30`).
    fn tile_owned(&self, bi: usize, k: usize) -> bool {
        self.save
            .refs
            .tiles
            .iter()
            .any(|r| r.block as usize == bi && usize::from(r.tile) == k && (r.f_2c.is_some() || r.f_30.is_some()))
    }

    /// The tile is in one of a gang's building lists (`+0x1DC`, `+0x1FC`, `+0x21C`, `+0x23C`, `+0x25C`).
    fn in_gang_lists(&self, x: u32, y: u32) -> bool {
        let p = [x as u16, y as u16];
        self.save.refs.gangs.iter().any(|(g, _)| {
            [&g.tiles_1dc, &g.tiles_1fc, &g.tiles_21c, &g.tiles_23c, &g.tiles_25c].iter().any(|l| l.contains(&p))
        })
    }

    /// `Block_week`'s building count: kind-3 / 9 anchors (`sim::city_week::count_buildings`).
    fn count_buildings(&self, bi: usize) -> u8 {
        self.save.game.city.blocks[bi].tiles.iter().filter(|t| matches!(t.kind, 3 | 9) && t.a == -1).count() as u8
    }

    /// After a building was added or removed: `+0x6E` follows the count when it held the old count (a stored count
    /// that differs from the real one makes `Block_week` rescale the land value; 0 disables the rescale, as in the
    /// original), so the edit leaves the block's land value as it is.
    fn update_count(&mut self, bi: usize, before: u8) {
        let n = self.count_buildings(bi);
        let b = &mut self.save.game.city.blocks[bi];
        if b.b_6e == before && before != 0 {
            b.b_6e = n;
        }
    }

    /// True when a linked part in the same block points at (x, y).
    fn is_anchor(&self, x: u32, y: u32) -> bool {
        let bx = x - x % BLOCK;
        let by = y - y % BLOCK;
        (0..BLOCK * BLOCK).any(|k| {
            let (px, py) = (bx + k % BLOCK, by + k / BLOCK);
            (px, py) != (x, y) && self.tile(px, py).and_then(|t| t.anchor) == Some((x, y))
        })
    }

    /// Doors of look `record` at (x, y) that open onto a street tile (west, south, north, east neighbours).
    fn street_doors(&self, x: u32, y: u32, record: u16) -> usize {
        let Some(doors) = self.locations.as_ref().and_then(|l| l.doors.get(record as usize)) else { return 0 };
        let n = [(-1i32, 0i32), (0, 1), (0, -1), (1, 0)];
        doors
            .iter()
            .zip(n)
            .filter(|(d, _)| **d != -1)
            .filter(|(_, (dx, dy))| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                nx >= 0 && ny >= 0 && self.tile(nx as u32, ny as u32).is_some_and(|t| t.kind == 0)
            })
            .count()
    }

    /// Checks the whole city against the original's format and the invariants of a map the game makes. Empty =
    /// the original can load it.
    pub fn validate(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut issue = |s: String| out.push(Issue { what: s });
        let c = &self.save.game.city;
        // run 82 j (Fan large city step 7): the Fan edition's Huge city (80 x 64, saved in the Fan V2 layout) is a
        // size the game runs too; its junction table has one slot per block-grid vertex
        if (c.blocks_w, c.blocks_h) != LEGACY_BLOCKS && (c.blocks_w, c.blocks_h) != FAN_HUGE_BLOCKS {
            issue(format!("size {} x {} blocks: the original only runs 40 x 32 (the Fan edition also 80 x 64)", c.blocks_w, c.blocks_h));
        }
        if c.blocks.len() != (c.blocks_w * c.blocks_h) as usize {
            issue(format!("{} blocks stored, {} expected", c.blocks.len(), c.blocks_w * c.blocks_h));
        }
        let slots = if self.large_stride().is_some() { ((c.blocks_w + 1) * (c.blocks_h + 1)) as usize } else { formats::save::city::SLOTS };
        if c.slots.len() != slots {
            issue(format!("{} junction slots, the city's size has {slots}", c.slots.len()));
        }
        let s = &self.save.game.street_names;
        if s.vertical.len() != c.blocks_w as usize + 1 || s.horizontal.len() != c.blocks_h as usize + 1 {
            issue("street name count does not match the map size".into());
        }
        for (axis, v) in [("vertical", &s.vertical), ("horizontal", &s.horizontal)] {
            for (i, n) in v.iter().enumerate() {
                if n.len() > 255 || n.contains(&0) {
                    issue(format!("{axis} street {i}: name cannot be stored (length {}, NUL inside)", n.len()));
                }
            }
        }
        for (bi, b) in c.blocks.iter().enumerate() {
            if b.tiles.len() != 25 {
                issue(format!("block {bi}: {} tiles", b.tiles.len()));
                continue;
            }
            for (k, t) in b.tiles.iter().enumerate() {
                if matches!(t.kind, 3 | 9) && t.a != -1 {
                    let (a, bb) = (t.a as i16, t.b as i16);
                    if !(0..5).contains(&a) || !(0..5).contains(&bb) || (5 * bb + a) as usize == k {
                        issue(format!("block {bi} tile {k}: linked part with a bad anchor ({a}, {bb})"));
                    }
                }
                if t.kind == 11 || t.kind > 13 {
                    issue(format!("block {bi} tile {k}: kind {} has no tile class", t.kind));
                }
                // building state (docs/systems/actions.md): open and closed exclude each other; a sale needs an
                // owner gang (`Gang_sell_property` sells for it)
                if let TileBody::Kind2 { building, .. } | TileBody::Kind3 { building, .. } = &t.body {
                    let f = building.bits_38_b;
                    if f & FLAG_OPEN != 0 && f & FLAG_CLOSED != 0 {
                        issue(format!("block {bi} tile {k}: building both open and closed"));
                    }
                    if f & FLAG_SALE != 0 && !self.save.refs.tiles.iter().any(|r| r.block as usize == bi && usize::from(r.tile) == k && r.f_30.is_some()) {
                        issue(format!("block {bi} tile {k}: for sale but no owner gang"));
                    }
                }
            }
        }
        self.validate_map(&mut issue);
        self.validate_junctions(&mut issue);
        // `hq_check` 0x6D05A4 reads the HQ tile without a NULL test: an HQ off the map would crash the original
        let (w, h) = self.size_tiles();
        for (g, p) in self.gang_objs().iter().map(|g| &g.pos_2d0).enumerate() {
            if p.x >= 0 && p.y >= 0 && (p.x as u32 >= w || p.y as u32 >= h) {
                issue(format!("gang {g}: HQ ({}, {}) is off the map", p.x, p.y));
            }
        }
        // owners / controllers and the gang building lists (run 66 a)
        self.owner_issues(&mut issue);
        out
    }
}

/// The look object of a tile (`TilePath_read` 0x726430: game `+0x0C..+0x1E`).
struct Look {
    words: Vec<u16>,
    bytes: Vec<u8>,
    c: u16,
    e: u16,
    w10: u16,
    b12: u8,
}

impl Look {
    fn take(t: &Tile) -> Look {
        let b = &t.base;
        Look { words: b.path_words.clone(), bytes: b.path_bytes.clone(), c: b.path_c, e: b.path_e, w10: b.path_10, b12: b.path_12 }
    }

    fn put(self, t: &mut Tile) {
        let b = &mut t.base;
        b.path_words = self.words;
        b.path_bytes = self.bytes;
        b.path_c = self.c;
        b.path_e = self.e;
        b.path_10 = self.w10;
        b.path_12 = self.b12;
    }
}

/// Building fields of an unowned tile: `TileBuilding_ctor` 0x523FD0 plus `Business_setup`'s `+0x38 |= 0x800`
/// (`bits_38_b` 0x100), `+0x28` bit 4 (closed / for sale), countdown `+0x34`.
fn unowned_building(countdown: u8) -> Building {
    Building { bits_28: 0x10, b_34: countdown, b_35: 0, bits_40_hi: 0, bits_38_a: 0, bits_38_b: 0x100, bits_38_c: 0, b_3c: 0, bits_40_lo: 0 }
}

/// The `locations.dat` category of a look record (`record = table[category] + type`).
fn category(table: &[u32], record: u16) -> Option<usize> {
    let r = u32::from(record);
    let mut best = None;
    for (c, &start) in table.iter().enumerate() {
        if start <= r && best.is_none_or(|b: usize| table[b] <= start) {
            best = Some(c);
        }
    }
    best
}

fn check_street_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > MAX_STREET_NAME {
        return refuse(format!("street name must be 1..={MAX_STREET_NAME} characters"));
    }
    if !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b" '.-".contains(&b)) {
        return refuse("street name may use A-Z, 0-9, space, ' . - only");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_name_rules() {
        assert!(check_street_name("TEST AVE").is_ok());
        assert!(check_street_name("").is_err());
        assert!(check_street_name("lower ave").is_err());
        assert!(check_street_name("A VERY LONG NAME AVE").is_err());
    }

    #[test]
    fn category_picks_the_last_start_at_or_below() {
        let t = [0, 10, 25, 25, 40];
        assert_eq!(category(&t, 0), Some(0));
        assert_eq!(category(&t, 9), Some(0));
        assert_eq!(category(&t, 10), Some(1));
        assert_eq!(category(&t, 30), Some(3));
        assert_eq!(category(&t, 99), Some(4));
    }
}

/// The records `{u8 tag, u32 len, data}` of a Fan block without the format record ([`formats::save::FanFormat`]),
/// `None` when nothing is left (run 82 ac).
pub fn fan_rest(block: &[u8]) -> Option<Vec<u8>> {
    let out = fan_records_without(block, &[formats::save::FanFormat::TAG]);
    (!out.is_empty()).then_some(out)
}

/// The records of a Fan block without those of the tags `drop` (a cut record at the end is dropped too).
pub fn fan_records_without(block: &[u8], drop: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut p = 0usize;
    while p + 5 <= block.len() {
        let n = u32::from_le_bytes(block[p + 1..p + 5].try_into().unwrap()) as usize;
        let Some(r) = block.get(p..p + 5 + n) else { break };
        if !drop.contains(&block[p]) {
            out.extend_from_slice(r);
        }
        p += 5 + n;
    }
    out
}
