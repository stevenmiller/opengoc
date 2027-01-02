// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rooftop View (window type 1, `RooftopView_ctor` 0x7534F0, vtable 0x7824B0; docs/systems/ui_rooftop.md).
//!
//! The medium zoom of the city: one 20 × 20 tile of `mediumroofs.tyl` per map tile (the roof of the tile's top
//! level location), `medborders.tyl` around a 200 × 160-tile map, the business icons of `Headquarters.spr`, people
//! as `Dots.spr` dots and vehicles / trains from `MEDMAP_VEHICLES.spr` (draw 0x756FE0). Its strip is
//! `WindowIcons.spr` frame 1 (toolbar.rs `Kind::Rooftop`); the strip's Street View button and PgUp start the pick
//! of a street view (`+0x128`), its City Plan button and Insert go back to the plan, Space opens the street view
//! at the centre, a click on a place shows its name label (0x754570) and a double click (or a click on the label)
//! opens the building window (0x754420).

use crate::gfx::{Art, Frame};
use crate::plan::{Layers, Overlay, Overlays};
use crate::session::Session;
use crate::street::StreetView;
use formats::spr::Sprite;
use sim::world::{Class, ObjData, ObjId, Ref, World};
use std::sync::OnceLock;

/// Pixels per map tile (`0x14`).
pub const CELL: i32 = 20;
/// Map units per tile (`0x60`).
const UNITS: i32 = 0x60;
/// The border pieces sit at a hard-coded 200 × 160-tile map (0x756FE0 compares with 200 and 0xA0).
/// The overlay colours by value >> 5 (the same 8 bytes as the City Plan's, 0x756FE0's `uStack_12c`).
const OVERLAY_COLOURS: [u8; 8] = [0x7C, 0x7C, 0x08, 0x04, 0x07, 0xF7, 0x03, 0x03];
/// Territory edge colours (the dword 0xD17B08BC, indexed by game `+0x214`[plane]).
const EDGE_COLOURS: [u8; 4] = [0xBC, 0x08, 0x7B, 0xD1];
/// The label (0x754570): fill 0xFD, 2-pixel border 0xD5, text 0x86 at (3, 3).
const LABEL_FILL: u8 = 0xFD;
const LABEL_BORDER: u8 = 0xD5;
/// Outline of the street-view pick rectangle (`+0x12C`, 0x5D0430 colour 0xBC, 1 pixel).
const PICK_COLOUR: u8 = 0xBC;
/// Outline of the flash rectangle of slot 29 modes 1 / 2 (2 pixels): the window's frame colour `+0xDC[+0xD8]`.
/// The window base ctor 0x736DA0 sets the list `+0xDC` = 0xB1, `+0xE0` = 0xB6, `+0xE4` = -1 (end) and the window
/// update 0x7368C0 steps the index `+0xD8` every 400 ms (`GetTickCount`), back to 0 at the end: the two colours
/// alternate (run 49 f7; the phase here runs from the clock, not from the window's creation).
const FLASH_COLOURS: [u8; 2] = [0xB1, 0xB6];

/// The view's art (game `+0x7B8` loader 0x727DB0, `MapGfx_load_tiles` 0x5C20B0, `Game_ctor` 0x650EE0).
pub struct RoofArt {
    /// Generated tracks use the route direction even before the first tick.
    route_trams: bool,
    pub landmarks: crate::landmarks::Kit,
    /// `mediumroofs.tyl` tile 2i: the plain roof (`+0x7D0`, opaque).
    pub roofs: Vec<Vec<u8>>,
    /// Tile 2i + 1: the overlay roof (`+0x7D4`, colour key 0, drawn over an overlay colour).
    pub over: Vec<Vec<u8>>,
    /// Optional pack: four interchangeable plain/overlay pairs per repeatable roof.
    variants: Vec<Option<[usize; 4]>>,
    /// `medborders.tyl` (`+0x784`): 13 pieces, 0..7 around the map.
    pub borders: Vec<Vec<u8>>,
    /// `Headquarters.spr` (`+0x86E0`): business icons 9..0x26, events 4..7, legend 8.
    pub hq: Vec<Sprite>,
    /// `MEDMAP_VEHICLES.spr` (`+0x980`): vehicles and trains.
    pub veh: Vec<Sprite>,
    /// Optional matching street variants; the regular 120-frame bank stays in its original order.
    traffic: Vec<Sprite>,
    /// `locations.dat`: each location's byte `+0x30` (its roof index).
    pub roof_of: Vec<u8>,
    /// `locations.dat` list `+0x828` (the elevated railway's locations by tile `+6`).
    pub rail: Vec<u16>,
}

static ART: OnceLock<Option<RoofArt>> = OnceLock::new();

/// Loads the art once (None when a file is missing).
pub fn init(g: &formats::GameDir) {
    let _ = ART.get_or_init(|| load(g));
}

fn load(g: &formats::GameDir) -> Option<RoofArt> {
    let roofs = formats::tyl::parse_raw(&g.read_cat(formats::AssetCategory::MapTiles, "Graphics/Map Graphics/mediumroofs.tyl").ok()?, 20).ok()?;
    let borders = formats::tyl::parse_counted(&g.read_cat(formats::AssetCategory::MapTiles, "Graphics/Map Graphics/medborders.tyl").ok()?, 20).ok()?;
    let loc = formats::locations::load_locations(g).ok()?;
    let spr = |n: &str| g.read_cat(formats::AssetCategory::GraphicsSprites, n).ok().and_then(|d| formats::spr::parse(&d).ok()).unwrap_or_default();
    // 0x727DB0: size / 800 pairs of 400-byte tiles, the plain one first
    let (mut plain, mut over) = (Vec::new(), Vec::new());
    for p in roofs.chunks_exact(2) {
        plain.push(p[0].pixels.clone());
        over.push(p[1].pixels.clone());
    }
    let mut variants = Vec::new();
    if g.has_pack() {
        if let Ok(text) = g.read_cat(formats::AssetCategory::MapTiles, "Graphics/Map Graphics/roof-variants.tsv") {
            variants = roof_variants(&plain, &over, &String::from_utf8_lossy(&text));
        }
    }
    Some(RoofArt {
        route_trams: g.is_independent(),
        landmarks: crate::landmarks::Kit::load(g),
        variants,
        roofs: plain,
        over,
        borders: borders.into_iter().map(|t| t.pixels).collect(),
        hq: spr("Graphics/Headquarters.spr"),
        veh: spr("Graphics/MEDMAP_VEHICLES.spr"),
        traffic: if g.has_pack() { spr("Graphics/map-traffic.spr") } else { Vec::new() },
        roof_of: loc.locations.iter().map(|l| l.flag).collect(),
        rail: loc.lists[2].clone(),
    })
}

/// Ignore malformed optional rows. No alternate may change the silhouette or overlay holes.
fn roof_variants(plain: &[Vec<u8>], over: &[Vec<u8>], text: &str) -> Vec<Option<[usize; 4]>> {
    let mut table = vec![None; plain.len()];
    for row in text.lines() {
        let Ok(ids) = row.split_ascii_whitespace().map(str::parse::<usize>).collect::<Result<Vec<_>, _>>() else { continue };
        let Ok(group) = <[usize; 4]>::try_from(ids) else { continue };
        let base = group[0];
        if [plain, over].iter().all(|tiles| {
            group.iter().all(|&i| i < tiles.len()) && group[1..].iter().all(|&i| {
                tiles[i].iter().zip(&tiles[base]).all(|(&p, &q)| (p == 0) == (q == 0))
            })
        }) {
            table[base] = Some(group);
        }
    }
    table
}

/// Choose in world space. Adjacent repeats use opposite parities; a hash breaks up the diagonals.
fn roof_variant(variants: &[Option<[usize; 4]>], roof: usize, x: i32, y: i32) -> usize {
    let Some(Some(ids)) = variants.get(roof) else { return roof };
    let hash = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    ids[((x ^ y) & 1) as usize + ((hash >> 24) & 2) as usize]
}

pub fn art() -> Option<&'static RoofArt> {
    ART.get().and_then(|a| a.as_ref())
}

/// The margin around the map in tiles (`+0x1E8 / +0x1EC`): (client / 20 >> 1) + 1, rounded up to 5s.
pub fn margin(client: i32) -> i32 {
    let m = ((client / CELL) >> 1) + 1;
    if m % 5 != 0 {
        m - m % 5 + 5
    } else {
        m
    }
}

/// The part of the map a street view of the client size shows (`+0x158 / +0x15C`, 0x754E30 / 0x753DD0).
pub fn street_size(cw: i32, ch: i32) -> (i32, i32) {
    ((((cw << 12) / 0xC0) * CELL) >> 12, (((ch << 12) / 0x60) * CELL) >> 12)
}

/// The tile name label of 0x754570 (map pixels, so it scrolls with the map).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub tile: (i32, i32),
    pub text: String,
    /// Top-left in Rooftop pixels (`+0x160/+0x164`) and size (`+0x168/+0x16C`).
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// `+0x188`: shown until.
    pub until: u64,
}

/// [`Roof::press`]: done, or the label is wanted for a place (made with the font by [`Roof::make_label`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Done(Click),
    Label(i32, i32),
}

/// What a press on the client does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    None,
    /// The location popup (building window) of a tile (`Popups_add_location` 0x752BD0).
    Building(i32, i32),
    /// The pick mode's press (0x753FD0): a street view centred on this map point (units).
    Street(i32, i32),
}

/// The Rooftop view's state.
#[derive(Debug, Clone)]
pub struct Roof {
    /// Client rectangle on the screen (below the strip).
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Scroll `+0x118 / +0x11C` (Rooftop pixels).
    pub sx: i32,
    pub sy: i32,
    /// Map size in tiles (`+0x110 / +0x114`).
    pub tiles: (i32, i32),
    /// `+0x1E8 / +0x1EC`.
    pub margin: (i32, i32),
    /// Pick mode `+0x128`: the rectangle `+0x12C` (screen), None while the mouse is off the client.
    pub pick: Option<Option<(i32, i32)>>,
    /// `+0x158 / +0x15C`.
    pub pick_size: (i32, i32),
    /// Flash rectangle of slot 29 modes 1 / 2 (`+0x140..+0x14C`, Rooftop pixels) and its end (`+0x154`).
    pub flash: Option<((i32, i32, i32, i32), u64)>,
    /// Window `+0x1BC`: the select mode's sub-kind (mode 6: the business size, set with the mode by command 0x2000
    /// `param[10]`; here by the organiser's hover, bizcard.rs). The flash draw of 0x756FE0 adds a second rectangle
    /// 20 pixels inside the first when it is 8 (the ring of eight lots round a block's centre). Its only writers
    /// (run 34 AD, every `+0x1BC` store of the exe read): `RooftopView_ctor` 0x7534F0 (0) and the command 0x2000 of
    /// `RooftopView_message` 0x759DA0 (`param[10]`, with mode 6, `+0x1B0` = 0, `+0x1C0` = 1); no other mode command
    /// clears it, so it keeps the last size until the window is made again (as here).
    pub sub_kind: u32,
    pub label: Option<Label>,
    /// `DAT_00902C6C`: the tile of the last label (a double click on it opens the popup).
    pub last_tile: Option<(i32, i32)>,
    /// The right-button drag (`+0x8C`, slot 19 0x753C80): the last mouse point.
    pub drag: Option<(i32, i32)>,
    /// The lieutenant keys' counters `+0x220 + 4 n` (0x754E30).
    pub lt_keys: [u32; 8],
    /// The Lieutenant's Area drag (0x755DA0): the anchor tile's screen corner `+0x1A4 / +0x1A8` and the rectangle
    /// `+0x194..+0x1A0` (screen pixels, inclusive), shown while `+0x1AC` is set.
    pub area: Option<((i32, i32), (i32, i32, i32, i32))>,
}

impl Roof {
    /// The ctor 0x7534F0 for the client (x, y, w, h); scroll 0, pick off.
    pub fn new(w: &World, client: (i32, i32, i32, i32)) -> Roof {
        let c = &w.game.city;
        Roof {
            x: client.0,
            y: client.1,
            w: client.2,
            h: client.3,
            sx: 0,
            sy: 0,
            tiles: (c.blocks_w as i32 * 5, c.blocks_h as i32 * 5),
            margin: (margin(client.2), margin(client.3)),
            pick: None,
            pick_size: street_size(client.2, client.3),
            flash: None,
            sub_kind: 0,
            label: None,
            last_tile: None,
            drag: None,
            lt_keys: [0; 8],
            area: None,
        }
    }

    /// The lieutenant keys 1..8 of 0x754E30 (`k` 0-based, once per press, city layer, no text focus): lieutenant
    /// `k` of the player's gang `+0xFC` (below the count `+0x108`); the cycle is the lieutenant himself while alive
    /// (`+0x24 & 0x38000000` = 0) with an order (`+0x54`), then his gangsters `+0x1C0` (count `+0x1CC`); a counter
    /// at or past its length starts again at 0. The view centres there with slot 29 mode 3 (no flash; unlike the
    /// street view's keys no balloon) and the counter steps on. Returns the person.
    pub fn lt_key(&mut self, s: &Session, k: usize, now: u64) -> Option<sim::world::ObjId> {
        let w = &s.world;
        let lt = *w.gang(s.player()).child_list("t1f_a").get(k)?;
        let crew = w.obj(lt).child_list("type1c").to_vec();
        let has_order = !w.is_removed(lt) && w.obj(lt).data.civilian().is_some_and(|c| c.base.route.is_some());
        let lt_in = crate::street_orders::alive(w, lt) && has_order;
        let len = crew.len() + usize::from(lt_in);
        if len == 0 {
            return None;
        }
        if len as u32 <= self.lt_keys[k] {
            self.lt_keys[k] = 0;
        }
        let c = self.lt_keys[k] as usize;
        let id = if lt_in { if c == 0 { Some(lt) } else { crew.get(c - 1).copied() } } else { crew.get(c).copied() }?;
        let p = w.obj(id).data.entity()?.pos.clone();
        self.centre_on(i32::from(p.x) * UNITS + i32::from(p.f_4 as i8), i32::from(p.y) * UNITS + i32::from(p.f_5 as i8), 3, now);
        self.lt_keys[k] += 1;
        Some(id)
    }

    /// 0x755DA0 with the left button held at (fx, fy) on the client in Lieutenant's Area mode (`+0x1B0`: overlay
    /// flag 8 with a selected lieutenant): the first call anchors at the tile under the mouse (screen corner of
    /// the 20-pixel tile, y taken 3 pixels lower; none left of / above the client), later calls span the rectangle
    /// from the anchor tile to the tile under the mouse, both included.
    pub fn area_drag(&mut self, fx: i32, fy: i32) {
        let snap_x = |mx: i32| ((mx - self.x + self.sx) / CELL) * CELL - self.sx + self.x;
        let snap_y = |my: i32| ((my - self.y + self.sy + 3) / CELL) * CELL - self.sy + self.y;
        match self.area {
            None => {
                let (ax, ay) = (snap_x(fx), snap_y(fy));
                if ax < self.x || ay < self.y {
                    return;
                }
                self.area = Some(((ax, ay), (ax, ay, ax + 0x13, ay + 0x13)));
            }
            Some(((ax, ay), _)) => {
                let (mut cx, mut cy) = (snap_x(fx), snap_y(fy));
                if ax <= cx {
                    cx += 0x13;
                }
                if ay <= cy {
                    cy += 0x13;
                }
                let (x0, x1) = if cx < ax { (cx, ax + 0x13) } else { (ax, cx) };
                let (y0, y1) = if cy < ay { (cy, ay + 0x13) } else { (ay, cy) };
                self.area = Some(((ax, ay), (x0, y0, x1, y1)));
            }
        }
    }

    /// 0x755FF0 on the release: the rectangle as map tiles (clamped to the map), then blocks (/ 5) for the paint
    /// (the flag-8 branch, `overlays::paint_area`). Ends the drag.
    pub fn area_release(&mut self) -> Option<(i32, i32, i32, i32)> {
        let (x0, y0, x1, y1) = self.area_tiles()?;
        Some((x0 / 5, y0 / 5, x1 / 5, y1 / 5))
    }

    /// 0x755FF0's rectangle as map tiles (x0, y0, x1, y1), clamped to the map (the select modes 3 / 4 / 7 work on
    /// tiles). Ends the drag.
    pub fn area_tiles(&mut self) -> Option<(i32, i32, i32, i32)> {
        let (_, (x0, y0, x1, y1)) = self.area.take()?;
        let (ox, oy) = (self.sx - self.x, self.sy - self.y);
        let cx = |v: i32| ((v + ox) / CELL).clamp(0, self.tiles.0 - 1);
        let cy = |v: i32| ((v + oy) / CELL).clamp(0, self.tiles.1 - 1);
        Some((cx(x0), cy(y0), cx(x1), cy(y1)))
    }

    /// The scroll clamp of 0x753910 / 0x753B80 / 0x754180 (upper bound first): `[−m·20, (map + m)·20 − client]`.
    pub fn clamp(&mut self) {
        let fit = |s: &mut i32, n: i32, m: i32, view: i32| {
            let hi = (n + m) * CELL - view;
            if *s > hi {
                *s = hi;
            }
            if *s < -m * CELL {
                *s = -m * CELL;
            }
        };
        fit(&mut self.sx, self.tiles.0, self.margin.0, self.w);
        fit(&mut self.sy, self.tiles.1, self.margin.1, self.h);
    }

    /// Slot 29 0x754180: centre on map point (X, Y) (units); modes 1 / 2 flash the street view's rectangle for
    /// 2000 ms. Ends the pick mode.
    pub fn centre_on(&mut self, x: i32, y: i32, mode: u8, now: u64) {
        self.pick = None;
        let (cx, cy) = (x * CELL / UNITS, y * CELL / UNITS);
        self.sx = cx - self.w / 2;
        self.sy = cy - self.h / 2;
        self.clamp();
        if mode == 1 || mode == 2 {
            let (sw, sh) = self.pick_size;
            let (x0, y0) = (cx - sw / 2, cy - sh / 2);
            self.flash = Some(((x0, y0, x0 + sw, y0 + sh), now + 2000));
        }
    }

    /// The people this view draws, in the order of the drawing loop of 0x756FE0: rows from the top, tiles from the left,
    /// each street tile's list from its head. The kinds without a dot there (a business owner, 0x15..0x18, the mayor)
    /// and people out of play (`+0x24 & 0x38000000`, not asked of a gang's boss) are left out.
    pub(crate) fn drawn_people(&self, w: &World) -> Vec<sim::world::ObjId> {
        let tiles = crate::street::TileIndex::new(w);
        let (x0, y0) = (self.sx / CELL, self.sy / CELL);
        let mut ids = Vec::new();
        for y in y0..y0 + self.h / CELL + 2 {
            for x in x0..x0 + self.w / CELL + 2 {
                if !tiles.get(w, x, y).is_some_and(|t| t.kind == 0) {
                    continue;
                }
                for &id in w.tile_people.at(x as i16, y as i16) {
                    if w.is_removed(id) {
                        continue;
                    }
                    let Some(e) = w.obj(id).data.entity() else { continue };
                    let dot = matches!(e.kind, 0x10..=0x14 | 0x19..=0x1F | 0x21..=0x24);
                    let out = e.kind != 0x1E && w.obj(id).data.life_state().is_some_and(|l| l != 0);
                    if dot && !out && i32::from(e.pos.x) == x && i32::from(e.pos.y) == y {
                        ids.push(id);
                    }
                }
            }
        }
        ids
    }

    /// 0x756FE0 calls the people's collision step 0x5D8160 for each of them while it draws, as the street view's
    /// collection does ([`crate::street_ui::Street::prepare_people`]), but not while the week is over.
    pub fn prepare_people(&self, s: &mut Session) {
        if week_over(s) {
            return;
        }
        let ids = self.drawn_people(&s.world);
        let tick = &mut s.tick;
        crate::crt::on_main(&mut s.world, |w| sim::tick::run::street_periodic(w, tick, &ids));
    }

    /// Slot 24 0x753A00: the map point at the client's centre.
    pub fn centre(&self) -> (i32, i32) {
        (((self.w & !1) + self.sx * 2) * 0x30 / CELL, ((self.h & !1) + self.sy * 2) * 0x30 / CELL)
    }

    /// The Rooftop caller's listener for `Sound_scan_map` 0x6A6D60: convert its tile-scaled centre to a street
    /// camera scroll exactly as `StreetView::scroll_for` (the original 0x754E30 uses the same 0x60 / CELL scale).
    pub fn sound_view(&self) -> StreetView {
        let (cx, cy) = self.centre();
        let (sx, sy) = StreetView::scroll_for(cx, cy, self.w, self.h, false);
        StreetView { sx, sy, w: self.w, h: self.h, flip: false }
    }

    /// The map point (map units) under frame pixel (fx, fy), on the scale of [`Roof::centre`] (the wheel zoom,
    /// wheel_zoom.rs; not an original routine).
    pub fn map_at(&self, fx: i32, fy: i32) -> (i32, i32) {
        ((fx - self.x + self.sx) * UNITS / CELL, (fy - self.y + self.sy) * UNITS / CELL)
    }

    pub fn on_client(&self, fx: i32, fy: i32) -> bool {
        fx >= self.x && fy >= self.y && fx < self.x + self.w && fy < self.y + self.h
    }

    /// The right button (`held`) at (fx, fy): a drag that starts on the client scrolls by the mouse's move (slot 19
    /// 0x753C80: sx += dx, sy += dy; `DAT_00902C54` would invert y, not set here), clamped.
    pub fn right_drag(&mut self, held: bool, fx: i32, fy: i32) {
        match (held, self.drag) {
            (true, Some((px, py))) => {
                self.sx += fx - px;
                self.sy += fy - py;
                self.clamp();
                self.drag = Some((fx, fy));
            }
            (true, None) if self.on_client(fx, fy) => self.drag = Some((fx, fy)),
            (true, None) => {}
            (false, _) => self.drag = None,
        }
    }

    /// Strip zone 0x68 (0x753DD0): the street-view pick on / off.
    pub fn toggle_pick(&mut self) {
        self.pick = if self.pick.is_some() { None } else { Some(None) };
    }

    /// PgUp (0x754E30): the pick on.
    pub fn pick_on(&mut self) {
        if self.pick.is_none() {
            self.pick = Some(None);
        }
    }

    /// 0x754E30 every frame in pick mode: the rectangle at the mouse while the window's zone there is 9.
    pub fn hover(&mut self, on_client: bool, mx: i32, my: i32) {
        if let Some(p) = &mut self.pick {
            *p = on_client.then_some((mx, my));
        }
    }

    /// 0x753FD0: the map point of the pick rectangle's centre for a press at (fx, fy).
    pub fn pick_target(&self, fx: i32, fy: i32) -> (i32, i32) {
        let c = |m: i32, s: i32, size: i32| (m + s + size / 2) * UNITS / CELL;
        (c(fx - self.x, self.sx, self.pick_size.0), c(fy - self.y, self.sy, self.pick_size.1))
    }

    /// The tile under a press (0x754420: (client x + sx) / 20, (client y + sy + 2) / 20, C division).
    pub fn tile_at(&self, fx: i32, fy: i32) -> (i32, i32) {
        ((fx - self.x + self.sx) / CELL, (fy - self.y + self.sy + 2) / CELL)
    }

    /// The tile of the select modes' press (0x7564E0 / 0x756790 / 0x756A60: `(my + scroll y + 3) / 20`, the drag
    /// rectangle 0x755DA0 the same).
    pub fn select_tile_at(&self, fx: i32, fy: i32) -> (i32, i32) {
        ((fx - self.x + self.sx).div_euclid(CELL), (fy - self.y + self.sy + 3).div_euclid(CELL))
    }

    /// The label's rectangle on the screen.
    pub(crate) fn label_rect(&self, l: &Label) -> (i32, i32, i32, i32) {
        (self.x + l.x - self.sx, self.y + l.y - self.sy, l.w, l.h)
    }

    /// The flash rectangle of 0x756FE0 (`+0x150` set, until `+0x154`): a 2-pixel outline (0x5D0430) of `+0x140..+0x14C`
    /// at the scroll; with sub-kind `+0x1BC` = 8 the same outline 0x14 pixels inside it.
    fn draw_flash(&self, f: &mut Frame, c: u32, now: u64) {
        let Some(((x0, y0, x1, y1), until)) = self.flash else { return };
        if now >= until {
            return;
        }
        let (x, y) = (self.x + x0 - self.sx, self.y + y0 - self.sy);
        let mut outline = |x: i32, y: i32, w: i32, h: i32| {
            f.rect(x, y, w, h, c);
            f.rect(x + 1, y + 1, w - 2, h - 2, c);
        };
        outline(x, y, x1 - x0, y1 - y0);
        if self.sub_kind == 8 {
            outline(x + 0x14, y + 0x14, x1 - x0 - 0x28, y1 - y0 - 0x28);
        }
    }

    /// Time step (0x754E30): the label goes after 4 s, the flash after 2 s.
    pub fn tick(&mut self, now: u64) {
        if self.label.as_ref().is_some_and(|l| now > l.until) {
            self.label = None;
        }
        if self.flash.is_some_and(|(_, t)| now >= t) {
            self.flash = None;
        }
    }

    /// A left press on the client (0x754E30 → 0x753FD0 in pick mode, else 0x754420 / 0x754570).
    pub fn click(&mut self, s: &Session, art: &Art, fx: i32, fy: i32, double: bool, now: u64) -> Click {
        match self.press(s, fx, fy, double, now) {
            Press::Label(tx, ty) => {
                self.make_label(s, art, fx, fy, tx, ty, now);
                Click::None
            }
            Press::Done(c) => c,
        }
    }

    /// [`Roof::click`] up to the label (no font needed): the pick's press (0x753FD0), a press on the label or the
    /// second press of a double click on the labelled place (the location popup), or the place that gets the label.
    pub fn press(&mut self, s: &Session, fx: i32, fy: i32, double: bool, now: u64) -> Press {
        self.tick(now);
        if self.pick.is_some() {
            let (x, y) = self.pick_target(fx, fy);
            self.pick = None;
            return Press::Done(Click::Street(x, y));
        }
        let (tx, ty) = self.tile_at(fx, fy);
        if let Some(l) = &self.label {
            let (lx, ly, lw, lh) = self.label_rect(l);
            if fx >= lx && fx <= lx + lw && fy >= ly && fy <= ly + lh {
                let t = l.tile;
                self.label = None;
                return Press::Done(Click::Building(t.0, t.1));
            }
        }
        let kind = crate::street_balloons::tile_kind(&s.world, tx, ty);
        if kind == 0 || kind > 0x7F || tx < 0 || ty < 0 {
            return Press::Done(Click::None);
        }
        if double && self.last_tile == Some((tx, ty)) {
            self.label = None;
            return Press::Done(Click::Building(tx, ty));
        }
        // `DAT_00902C6C` = the tile, with the label (0x754570) in the same call
        self.last_tile = Some((tx, ty));
        Press::Label(tx, ty)
    }

    /// 0x754570 for the press at (fx, fy) on tile (tx, ty): the place's name label above the mouse, kept inside the
    /// view, shown for 4 s.
    #[allow(clippy::too_many_arguments)]
    pub fn make_label(&mut self, s: &Session, art: &Art, fx: i32, fy: i32, tx: i32, ty: i32, now: u64) {
        let text = crate::street_balloons::label_text(s, tx, ty);
        let (pad, _) = crate::street_balloons::label_style(art);
        let w = crate::street_balloons::with_label_font(art, || Frame::text_width(art, &text)) + 2 * pad;
        let h = crate::street_balloons::font_h(art) + 2 * pad;
        let (cmx, cmy) = (fx - self.x, fy - self.y);
        let mut x = cmx + self.sx - (w >> 1);
        let mut y = cmy + self.sy - h - 5;
        // disassembly 0x7546DB..0x754755: x - sx + w > client w (vt +0x6C) -> x = w_client - w + sx, the same for y,
        // then x - sx < 0 -> sx + 4, y - sy < 0 -> sy (as here)
        if x - self.sx + w > self.w {
            x = self.w - w + self.sx;
        }
        if y - self.sy + h > self.h {
            y = self.h - h + self.sy;
        }
        if x - self.sx < 0 {
            x = self.sx + 4;
        }
        if y - self.sy < 0 {
            y = self.sy;
        }
        self.label = Some(Label { tile: (tx, ty), text, x, y, w, h, until: now + 4000 });
        self.last_tile = Some((tx, ty));
    }

    /// The draw 0x756FE0 (the frame and strip are toolbar.rs's).
    pub fn draw(&self, f: &mut Frame, art: &Art, s: &Session, overlay: impl Into<Overlays>, now: u64) {
        self.draw_layers(f, art, s, overlay.into(), &Layers::default(), now);
    }

    /// [`Roof::draw`] with the organiser's layers (the view's `+0x1F0..+0x1FC` grids, tested per tile by 0x756FE0:
    /// layer 4 0xBC, layer 2 0xB7, layer 0x1000 0xD6, layer 1 0xE3; [`tile_colour`]).
    pub fn draw_layers(&self, f: &mut Frame, art: &Art, s: &Session, flags: Overlays, layers: &Layers, now: u64) {
        let Some(ra) = self::art() else {
            f.fill(self.x, self.y, self.w, self.h, art.rgb[0]);
            return;
        };
        let w = &s.world;
        let rgb = &art.rgb;
        f.set_clip(self.x, self.y, self.x + self.w, self.y + self.h);
        let tiles = crate::street::TileIndex::new(w);
        let bw = w.game.city.blocks_w as i32;
        let (tx0, ty0) = (self.sx.div_euclid(CELL), self.sy.div_euclid(CELL));
        let (tx1, ty1) = ((self.sx + self.w - 1).div_euclid(CELL), (self.sy + self.h - 1).div_euclid(CELL));
        // the business icons read their tile's link from the tile links' (block, tile) index (run 82 j: no longer a
        // map of every link per frame, 4 x as many on a Fan Huge city; one entry per tile, every writer looks it up
        // first)
        let border = w.rule_size();
        let chain = crate::overlays::Chain::new(w, flags, &OVERLAY_COLOURS);
        let tl = TileLayers::new(layers, w);
        let per = PerTile::new(w, flags);
        let local = usize::from(w.values.g_505);
        let player_gang = w.gangs.get(local.min(w.gangs.len().saturating_sub(1))).map(|g| g.boss);
        // game `+0x214 + gang` (Fan, more than four gangs: all eight, run 82 aa; slots 4..7 are drawn from the red
        // frame with the remapped palette, crate::gang_colour)
        let colours_v: Vec<u8> = if w.gang_count() > sim::gang_slots::ORIGINAL_GANGS { w.values.g_214.bytes()[..8].to_vec() } else { w.values.g_214.to_le_bytes().to_vec() };
        let colours = &colours_v[..];
        let cell = |tx: i32, ty: i32| (self.x + tx * CELL - self.sx, self.y + ty * CELL - self.sy);
        // 1. tiles, borders, overlay colours, business icons and recent events
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                let (x, y) = cell(tx, ty);
                let on_map = tx >= 0 && ty >= 0 && tx < self.tiles.0 && ty < self.tiles.1;
                if !on_map {
                    match border_piece(border, tx, ty).and_then(|i| ra.borders.get(i)) {
                        Some(px) => f.tile(&art.map_rgb, px, CELL, x, y),
                        None => f.fill(x, y, CELL, CELL, rgb[0]),
                    }
                    continue;
                }
                let Some(t) = tiles.get(w, tx, ty) else {
                    f.fill(x, y, CELL, CELL, rgb[0]);
                    continue;
                };
                let roof = t.pieces.last().and_then(|&l| ra.roof_of.get(usize::from(l))).map_or(0, |&r| usize::from(r));
                let roof = roof_variant(&ra.variants, roof, tx, ty);
                let bi = ((ty / 5) * bw + tx / 5) as usize;
                let colour = tile_colour(&chain, &tl, &per, w, bi, (tx, ty), t.kind);
                let (u, v) = ((tx % 5) as usize, (ty % 5) as usize);
                let joined = ra.landmarks.roof(&w.game.city.blocks, bw as usize, bi, u, v);
                match (colour, joined) {
                    // Pack only: the original's overlay roof carries the landmark's own picture over the colour, so a
                    // coloured landmark keeps its joined picture, with the colour as a band round the lot (feedback
                    // 2026-12-22; the pack's joined pictures are opaque).
                    (Some(c), Some((px, _))) => {
                        let palette = if OVERLAY_COLOURS.contains(&c) { &art.symbol_rgb } else { rgb };
                        f.fill(x, y, CELL, CELL, palette[usize::from(c)]);
                        f.tile_keyed(&art.map_rgb, px, CELL, x, y);
                        if !px.contains(&0) {
                            let same = |du: isize, dv: isize| {
                                let (nu, nv) = (u.wrapping_add_signed(du), v.wrapping_add_signed(dv));
                                ra.landmarks.roof(&w.game.city.blocks, bw as usize, bi, nu, nv).is_some()
                            };
                            lot_band(f, palette[usize::from(c)], (x, y), [!same(0, -1), !same(0, 1), !same(-1, 0), !same(1, 0)]);
                        }
                    }
                    (Some(c), None) => {
                        let palette = if OVERLAY_COLOURS.contains(&c) { &art.symbol_rgb } else { rgb };
                        f.fill(x, y, CELL, CELL, palette[usize::from(c)]);
                        if let Some(px) = ra.over.get(roof) {
                            f.tile_keyed(&art.map_rgb, px, CELL, x, y);
                        }
                    }
                    (None, _) => match joined.map(|(px, _)| px).or_else(|| ra.roofs.get(roof).map(Vec::as_slice)) {
                        Some(px) => f.tile(&art.map_rgb, px, CELL, x, y),
                        None => f.fill(x, y, CELL, CELL, rgb[0]),
                    },
                }
                let st = save_tile(w, tx, ty);
                if let Some((icon, pc)) = st.and_then(|(k, st)| business_icon(w, tx, ty, st, w.tile_links.find(bi, usize::from(k)).map(|l| l.f_2c), player_gang, local, colours)) {
                    // Only the civic pin duplicates a baked-in emblem. Always keep ownership and events.
                    let duplicate = ra.landmarks.emblems && joined.is_some() && (21..=33).contains(&icon);
                    if let Some(sp) = ra.hq.get(icon).filter(|_| !duplicate) {
                        f.sprite(&crate::gang_colour::palette(&art.symbol_rgb, pc), sp, x, y);
                    }
                }
                if flags.has(Overlay::RecentEvents) {
                    if let Some(sp) = st.and_then(|(_, t)| event_frame(t.base.b_8)).and_then(|k| ra.hq.get(k)) {
                        f.sprite(&art.symbol_rgb, sp, x, y);
                    }
                }
            }
        }
        // 2. people and vehicles on the tiles in view. 0x756FE0 (and the person popup's copy 0x4A9F60) draw them
        // and the elevated trains only while the end-of-week flag game `+0x16E8` is clear (run 72 e; the flag as
        // clock.rs reads it: the week-end box or the clock's end of week).
        let week_over = week_over(s);
        // run 80 e: only the lists of the tiles read below (x tx0..=tx1 + 1, y ty0 - 1..=ty1 + 1; the same lists as
        // `street::objects_by_tile`'s, test `objects_in_rect_are_the_whole_lists`), none while the week is over
        let objs = if week_over { crate::street::Objects::default() } else { crate::street::objects_in_rect(w, crate::street::city_size(w), (tx0, ty0 - 1, tx1 + 1, ty1 + 1)) };
        for ty in (ty0..=ty1 + 1).filter(|_| !week_over) {
            for tx in tx0..=tx1 + 1 {
                let Some(list) = objs.by_tile.get(&(tx as i16, ty as i16)) else { continue };
                let street = tiles.get(w, tx, ty).is_some_and(|t| t.kind == 0);
                let (x, y) = cell(tx, ty);
                for &i in list {
                    let d = &objs.all[i as usize];
                    let Some((bank, mut frame, pc)) = object_frame(w, d, street, local, colours) else { continue };
                    let mut shift = (0, 0);
                    if let (8, crate::street::Thing::Obj(id)) = (d.class, d.thing) {
                        let initial = if ra.route_trams && d.dir == 0 && d.dir2 == 0 {
                            w.obj(id).data.vehicle().and_then(|v| v.waypoints.first())
                                .and_then(|wp| initial_tram(wp.head.f_0a as i8, wp.head.f_0b as i8))
                        } else { None };
                        (frame, shift) = initial.unwrap_or_else(|| (frame, tram_lane_shift(w, id)));
                    }
                    let (sprite, rgb) = if bank {
                        let alt = match d.thing {
                            crate::street::Thing::Obj(id) if !ra.traffic.is_empty() => traffic_variant(id.0, d.f0c, frame, d.f54).and_then(|i| ra.traffic.get(i)),
                            _ => None,
                        };
                        (alt.or_else(|| ra.veh.get(frame)), &art.symbol_rgb)
                    } else {
                        (art.dots.get(frame), &art.cursor_rgb)
                    };
                    let Some(sp) = sprite else { continue };
                    let px = x + i32::from(d.sub_x as i8) * CELL / UNITS + shift.0;
                    let py = y + i32::from(d.sub_y as i8) * CELL / UNITS + shift.1;
                    f.sprite(&crate::gang_colour::palette(rgb, pc), sp, px - ((i32::from(sp.w) + 1) >> 1) - i32::from(sp.x), py - ((i32::from(sp.h) + 1) >> 1) - i32::from(sp.y));
                }
            }
        }
        // 3. the elevated railway column (game +0x2DC · 5 + 2): its locations keyed, then the trains
        let rail = w.game.chunk0.g_2dc as i32 * 5 + 2;
        if (tx0..=tx1).contains(&rail) {
            for ty in ty0..=ty1 {
                let Some(t) = tiles.get(w, rail, ty) else { continue };
                if t.b6 < 0 {
                    continue;
                }
                // The joined station already includes the elevated track and both platforms.
                let bi = ((ty / 5) * bw + rail / 5) as usize;
                if ra.landmarks.roof(&w.game.city.blocks, bw as usize, bi, 2, (ty % 5) as usize).is_some_and(|(_, station)| station) {
                    continue;
                }
                let roof = ra.rail.get(t.b6 as usize).and_then(|&l| ra.roof_of.get(usize::from(l))).map(|&r| usize::from(r));
                if let Some(px) = roof.and_then(|r| ra.roofs.get(r)) {
                    let (x, y) = cell(rail, ty);
                    f.tile_keyed(&art.map_rgb, px, CELL, x, y);
                }
            }
            for ty in (ty0 - 1..=ty1).filter(|_| !week_over) {
                let Some(list) = objs.by_tile.get(&(rail as i16, ty as i16)) else { continue };
                let (x, y) = cell(rail, ty);
                for &i in list {
                    let d = &objs.all[i as usize];
                    let frame = match d.class {
                        9 => if d.dir == 0 { 0x72 } else { 0x74 },
                        0xA => 0x76,
                        _ => continue,
                    };
                    let Some(sp) = ra.veh.get(frame) else { continue };
                    let (px, py) = (x + i32::from(d.sub_x as i8) * CELL / UNITS, y + i32::from(d.sub_y as i8) * CELL / UNITS);
                    f.sprite(&art.symbol_rgb, sp, px - ((i32::from(sp.w) + 1) >> 1) - i32::from(sp.x), py - ((i32::from(sp.h) + 1) >> 1) - i32::from(sp.y));
                }
            }
        }
        // 4. Territory: the gang edge planes per 100-pixel block, segments 2 pixels wide
        if flags.has(Overlay::Territory) {
            let planes = crate::overlays::edge_planes(w);
            let phase = crate::overlays::phase();
            let cols: Vec<u32> = (0..planes.len()).map(|g| crate::overlays::plane_rgb(w, g, &EDGE_COLOURS, rgb)).collect();
            let np = planes.len();
            let bh = w.game.city.blocks_h as i32;
            for by in ty0.div_euclid(5).max(0)..=ty1.div_euclid(5).min(bh - 1) {
                for bx in tx0.div_euclid(5).max(0)..=tx1.div_euclid(5).min(bw - 1) {
                    let i = (by * bw + bx) as usize;
                    let (x, y) = cell(bx * 5, by * 5);
                    for (mask, (dx, dy, rw, rh)) in edge_rects() {
                        if let Some(p) = (0..np).map(|k| (phase + k) % np).find(|&p| planes[p].get(i).is_some_and(|&b| b & mask != 0)) {
                            f.fill(x + dx, y + dy, rw, rh, cols[p]);
                        }
                    }
                }
            }
        }
        // 5. the flash rectangle (2 pixels)
        self.draw_flash(f, rgb[usize::from(FLASH_COLOURS[(now / 400 % 2) as usize])], now);
        // 6. the legend sprite (flags 0x690: Land Value, Security, Hostility, Crime Hot Spots)
        if flags.0 & 0x690 != 0 {
            if let Some(sp) = ra.hq.get(8) {
                f.sprite(&art.symbol_rgb, sp, self.x + self.w - i32::from(sp.w) - 0x10, self.y);
            }
        }
        // 7. the label and the pick rectangle
        if let Some(l) = self.label.as_ref().filter(|l| now <= l.until) {
            let (x, y, _, _) = self.label_rect(l);
            draw_label(f, art, x, y, l);
        }
        if let Some(Some((mx, my))) = self.pick {
            f.rect(mx, my, self.pick_size.0, self.pick_size.1, rgb[usize::from(PICK_COLOUR)]);
        }
        // 8. the Lieutenant's Area drag rectangle `+0x194..+0x1A0` outlined 1 pixel in 0xFF
        if let Some((_, (x0, y0, x1, y1))) = self.area {
            f.rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1, rgb[0xFF]);
        }
        f.reset_clip();
    }
}

/// A label box (0x754570 / 0x4EC3D0) at frame (x, y): 2-pixel border 0xD5, fill 0xFD, text 0x86 at (3, 3).
/// Game `+0x16E8` (the week is over until the streets button): the week-end box is up or the clock ended the week.
pub fn week_over(s: &Session) -> bool {
    s.week_box.is_some() || s.tick.clock.end_of_week
}

pub fn draw_label(f: &mut Frame, art: &Art, x: i32, y: i32, l: &Label) {
    let rgb = &art.rgb;
    if art.print_ui {
        f.print_slip(rgb, x, y, l.w, l.h);
    } else {
        f.fill(x, y, l.w, l.h, rgb[usize::from(LABEL_BORDER)]);
        f.fill(x + 2, y + 2, l.w - 4, l.h - 4, rgb[usize::from(LABEL_FILL)]);
    }
    let (pad, ink) = crate::street_balloons::label_style(art);
    let old = art.ink.replace(Some(rgb[usize::from(ink)]));
    crate::street_balloons::with_label_font(art, || f.text(art, x + pad, y + pad, &l.text));
    art.ink.set(old);
}

/// The border piece of `medborders.tyl` for a tile off the map (0x756FE0, hard-coded 200 × 160 tiles: `border` is
/// `World::rule_size`, the exe's [`sim::map_size::MapSize::FIXED`] except for a Fan large city, run 81 c).
pub fn border_piece(border: sim::map_size::MapSize, x: i32, y: i32) -> Option<usize> {
    let (bw, bh) = (border.tiles_w() as i32, border.tiles_h() as i32);
    let inside_y = (0..bh).contains(&y);
    let inside_x = (0..bw).contains(&x);
    Some(match (x, y) {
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

/// The save tile at (x, y) with its index in the block's list (`Map_tile_at`: by the block's tile order, not the
/// tiles' position bytes; run 34 AC).
fn save_tile(w: &World, x: i32, y: i32) -> Option<(u8, &formats::save::city::Tile)> {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    if x < 0 || y < 0 || x >= bw * 5 || y >= c.blocks_h as i32 * 5 {
        return None;
    }
    let b = c.blocks.get(((y / 5) * bw + x / 5) as usize)?;
    let k = ((y % 5) * 5 + x % 5) as usize;
    b.tiles.get(k).map(|t| (k as u8, t))
}

/// The layers as tile sets (0x756FE0 tests the layer grids per tile with BitGrid_get).
struct TileLayers {
    l4: std::collections::HashSet<(i32, i32)>,
    l2: std::collections::HashSet<(i32, i32)>,
    l1000: std::collections::HashSet<(i32, i32)>,
    /// Layer 1 on every tile (Employ Police) or on these tiles (the job card's selectable grid).
    l1_all: bool,
    l1: std::collections::HashSet<(i32, i32)>,
    /// Select mode 7 with layer 4 on: each block's protection colour (plan::protection_colours).
    mode7: Option<Vec<u8>>,
    /// Fan edition: `Layers::taken` (docs/fan_orders_qol.md).
    taken: std::collections::HashSet<(i32, i32)>,
}

impl TileLayers {
    fn new(l: &Layers, w: &World) -> TileLayers {
        let set = |t: &[(i32, i32)]| t.iter().copied().collect();
        TileLayers {
            l4: set(&l.l4),
            l2: set(&l.l2),
            l1000: set(&l.l1000),
            l1_all: l.l1_all,
            l1: set(&l.l1),
            mode7: l.mode7.then(|| crate::plan::protection_colours(w, &OVERLAY_COLOURS)),
            taken: set(&l.taken),
        }
    }

    fn l1_on(&self) -> bool {
        self.l1_all || !self.l1.is_empty()
    }

    fn in_l1(&self, t: (i32, i32)) -> bool {
        self.l1_all || self.l1.contains(&t)
    }
}

/// The per-tile overlay inputs of 0x756FE0: the blocks' interior tiles (`sim::plan_overlay::blocks` for the
/// player's gang, game `+0x505`), the legend's type filter and mode.
struct PerTile {
    blocks: Option<Vec<sim::plan_overlay::BlockOverlay>>,
    /// The place map (kind-8 anchors, 0x5C4A60).
    map: Option<sim::map::Map>,
    filter: i32,
    mode: u8,
    /// The player's gang index `+0xF8` (vt `+0x90`'s argument of Security / Hostility).
    me: u8,
}

impl PerTile {
    fn new(w: &World, flags: Overlays) -> PerTile {
        let on = [Overlay::ControlledBusinesses, Overlay::BuildingTypes, Overlay::Security, Overlay::Hostility].iter().any(|&o| flags.has(o));
        let slot = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
        let me = w.gangs.get(slot).and_then(|g| gang_index(w, g.boss)).unwrap_or(0);
        PerTile { blocks: on.then(|| sim::plan_overlay::blocks(w, slot)), map: on.then(|| w.place_map()), filter: crate::overlays::filter(), mode: crate::overlays::mode(), me }
    }

    /// The interior tile record of (x, y), a linked kind-3 / 9 part or a kind-8 part answering as its anchor (their
    /// virtuals `+0x5C` / `+0x64` / `+0x90` / `+0xA8` / `+0xE4` forward there, 0x6B7xxx / 0x6FDB50).
    fn tile(&self, w: &World, x: i32, y: i32) -> Option<sim::plan_overlay::TileIn> {
        let blocks = self.blocks.as_ref()?;
        let (ax, ay) = match save_tile(w, x, y).map(|(_, t)| t) {
            Some(t) if (t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) => (x / 5 * 5 + t.a, y / 5 * 5 + t.b),
            // 0x6FDB50: `Tile_anchor` of the tile's own position bytes (run 35 N6, emulator golden of vt +0xE4 on
            // every known building tile, sim tests/run35_roof_security.rs)
            Some(t) if t.kind == 8 => sim::plan_overlay::guard_tile(self.map.as_ref()?, x, y),
            _ => (x, y),
        };
        let (col, row) = (ax.rem_euclid(5), ay.rem_euclid(5));
        if !(1..4).contains(&col) || !(1..4).contains(&row) {
            return None;
        }
        let bi = ((ay / 5) * w.game.city.blocks_w as i32 + ax / 5) as usize;
        blocks.get(bi).map(|b| b.tiles[((row - 1) * 3 + (col - 1)) as usize])
    }

    /// One overlay's colour of the tile (kind 1..10): Controlled Businesses / Building Types by its type index and
    /// side (palette 8), Security by its guards (vt `+0xE4` >> 1) and Hostility by its controller's attitude (>> 5),
    /// both only when the player knows it.
    fn colour(&self, w: &World, o: Overlay, x: i32, y: i32, table: &[u8; 8]) -> Option<u8> {
        let t = self.tile(w, x, y)?;
        let one = |t: sim::plan_overlay::TileIn| {
            let mut a = [sim::plan_overlay::TileIn::default(); 9];
            a[0] = t;
            a
        };
        let known = self.me < 4 && t.flags & (1 << self.me) != 0;
        match o {
            Overlay::ControlledBusinesses => sim::plan_overlay::controlled_hit(&one(t), self.mode, self.filter).then_some(8),
            Overlay::BuildingTypes => sim::plan_overlay::building_types_hit(&one(t), self.filter).then_some(8),
            Overlay::Security => known.then(|| table[usize::from(t.guards >> 1) & 7]),
            Overlay::Hostility => (known && t.has_controller).then(|| table[usize::from(t.attitude >> 5)]),
            _ => None,
        }
    }
}

/// The colour of a tile in 0x756FE0's chain (the first test that applies): Lieutenant's Area 0xFF (kind ≠ 0, the
/// selected lieutenant's block), layer 4 0xBC (also over Lieutenant's Area), layer 2 0xB7, layer 0x1000 0xD6, [select
/// mode 7: layer 1 by the protection level], then Controlled Businesses / Building Types (palette 8) and Security /
/// Hostility of the tile itself on tiles of kind 1..10 ([`PerTile`]), Land Value and Crime Hot Spots (kind ≠ 0) from
/// the block bytes, last layer 1 0xE3 (with layer 1 on, layer 2 and the overlays only inside it).
#[allow(clippy::too_many_arguments)]
/// Pack only: a 2-pixel band of the overlay colour on the sides `[top, bottom, left, right]` of the tile at `(x, y)`
/// that lie on the edge of a coloured landmark lot.
fn lot_band(f: &mut Frame, rgb: u32, (x, y): (i32, i32), [top, bottom, left, right]: [bool; 4]) {
    const BAND: i32 = 2;
    if top {
        f.fill(x, y, CELL, BAND, rgb);
    }
    if bottom {
        f.fill(x, y + CELL - BAND, CELL, BAND, rgb);
    }
    if left {
        f.fill(x, y, BAND, CELL, rgb);
    }
    if right {
        f.fill(x + CELL - BAND, y, BAND, CELL, rgb);
    }
}

fn tile_colour(chain: &crate::overlays::Chain, l: &TileLayers, per: &PerTile, w: &World, bi: usize, t: (i32, i32), kind: u8) -> Option<u8> {
    let mut c = if kind != 0 { chain.lt(bi) } else { None };
    if l.l4.contains(&t) {
        c = Some(0xBC);
    }
    if c.is_some() {
        return c;
    }
    // Fan edition: a tile of a block another team collects from (never set in the Legacy edition)
    if l.taken.contains(&t) {
        return Some(crate::plan::TAKEN_COLOUR);
    }
    let inside = !l.l1_on() || l.in_l1(t);
    if l.l2.contains(&t) && inside {
        return Some(0xB7);
    }
    if l.l1000.contains(&t) {
        return Some(0xD6);
    }
    // select mode 7 with layer 4 on: a layer-1 tile by its block's protection level (`+0x79 + G+0x505`)
    if let (true, Some(p)) = (l.l1_on() && l.in_l1(t), &l.mode7) {
        if let Some(&c) = p.get(bi) {
            return Some(c);
        }
    }
    let business = (1..11).contains(&kind);
    const ORDER: [Overlay; 6] = [Overlay::ControlledBusinesses, Overlay::BuildingTypes, Overlay::LandValue, Overlay::Security, Overlay::Hostility, Overlay::Crime];
    let tile_overlay = per.blocks.is_some();
    ORDER
        .iter()
        .filter(|&&o| inside && chain.has(o))
        .find_map(|&o| match o {
            Overlay::LandValue | Overlay::Crime if kind != 0 => chain.rest(bi, |x| x == o),
            Overlay::LandValue | Overlay::Crime => None,
            _ if !business => None,
            _ if tile_overlay => per.colour(w, o, t.0, t.1, &OVERLAY_COLOURS),
            _ => chain.rest(bi, |x| x == o),
        })
        .or((l.in_l1(t) && l.mode7.is_none()).then_some(0xE3))
}

/// Recent Events: tile vt `+0x28` (byte `+8`) bit 1 → 7, bit 0 → 6, bit 2 → 5, bit 6 → 4 (`Headquarters.spr`).
fn event_frame(v: u8) -> Option<usize> {
    if v & 2 != 0 {
        Some(7)
    } else if v & 1 != 0 {
        Some(6)
    } else if v & 4 != 0 {
        Some(5)
    } else if v & 0x40 != 0 {
        Some(4)
    } else {
        None
    }
}

/// The gang index (`+0xF8`) of a gang object.
fn gang_index(w: &World, id: ObjId) -> Option<u8> {
    match &w.obj(id).data {
        ObjData::Gang(g) => Some(g.gang_index),
        _ => None,
    }
}

/// The business icon (`Headquarters.spr` frame) of a tile, 0x756FE0: kind 8 by its subtype and kind 2 by its
/// controller's gang on the block's centre tile; kinds 3 / 9 controlled by the player's gang: 0x26.
#[allow(clippy::too_many_arguments)]
/// `colours`: game `+0x214 + gang`, four (the original) or, in a Fan game of more than four gangs, eight; the second
/// value is the colour slot whose remapped palette draws the frame (crate::gang_colour; 0 = the palette itself):
/// slots 4..7 take the red frame.
fn business_icon(w: &World, x: i32, y: i32, t: &formats::save::city::Tile, ctl: Option<Ref>, player: Option<ObjId>, local: usize, colours: &[u8]) -> Option<(usize, usize)> {
    use formats::save::city::TileBody as B;
    let ctl = ctl.and_then(|r| r.obj());
    let centre = x % 5 == 2 && y % 5 == 2;
    match (t.kind, &t.body) {
        (8, B::Kind8 { b_44, .. }) if centre => (match b_44 {
            0 => Some(0x15),
            1 => Some(0x1C),
            2 => Some(0x18),
            3 => Some(0x1F),
            4 => Some(0x19),
            5 => Some(0x16),
            6 => Some(0x1B),
            7 => Some(0x17),
            8 => Some(0x21),
            9 => Some(0x1D),
            0xB => Some(0x20),
            0xC => Some(0x1A),
            _ => None,
        })
        .map(|f| (f, 0)),
        (2, B::Kind2 { building, k2 }) if centre => {
            // vt +0x90(g_505): known to the player's gang (+0x28 bits 0..3; a Fan gang 4..7: sim::gang_bits)
            if local >= 4 && !sim::gang_bits::knows_at(w, x, y, local) || local < 4 && building.bits_28 & (1 << local) == 0 {
                return None;
            }
            let c = ctl?;
            let gang = if w.obj(c).class == Class::T1C { w.obj(c).link("+0x74").and_then(Ref::obj)? } else { c };
            let col = usize::from(*colours.get(usize::from(gang_index(w, gang)?))?);
            let (src, pc) = fan_source(colours, col);
            Some(if k2.b_54 == 10 {
                (9 + src, pc)
            } else if Some(c) == player {
                (0x26, 0)
            } else {
                (0x22 + src, pc)
            })
        }
        (3 | 9, _) if ctl.is_some() && ctl == player => Some((0x26, 0)),
        _ => None,
    }
}

/// Class 8's (the tram's) lane shift in 0x756FE0 (its class-8 case, after the centring): the tram's byte `+0x4A`
/// against the facing count `n` of its template (`+0x120` byte 0, game `+0x2512` = model 4 of chunk 14's templates):
/// 0 -> x - 1, n >> 2 -> y - 1, n >> 1 -> x + 2, anything else -> y + 2.
fn tram_lane_shift(w: &World, id: ObjId) -> (i32, i32) {
    let b = w.obj(id).data.vehicle().map_or(0, |v| v.f_48[2]);
    let n = w.values.vehicle_templates.get(4 * 11).copied().unwrap_or(0);
    lane_shift(b, n)
}

// 0x53A520 supplies the direction before 0x621020 sets either facing.
// As in street_draw, change only the picture. Install art retains 0x756FE0.
fn initial_tram(dx: i8, dy: i8) -> Option<(usize, (i32, i32))> {
    let heading = match (dx, dy) {
        (0, -1) => 0,
        (1, 0) => 1,
        (0, 1) => 2,
        (-1, 0) => 3,
        _ => return None,
    };
    let (dir, _) = sim::tick::tram::facing(heading, 4);
    Some((tram_frame(dir.into()), lane_shift(heading, 4)))
}

fn lane_shift(b: u8, n: u8) -> (i32, i32) {
    if b == 0 {
        (-1, 0)
    } else if n >> 2 == b {
        (0, -1)
    } else if n >> 1 == b {
        (2, 0)
    } else {
        (0, 2)
    }
}

/// Same object slot and choice as street_draw. No extra frames in legacy or install-only games.
fn traffic_variant(id: u32, look: u16, frame: usize, flags: u32) -> Option<usize> {
    let (first, count) = match (look, frame) {
        (9, 0..=15) => (0, 6),
        (18, 32..=47) => (16, 4),
        _ => return None,
    };
    (crate::street_draw::traffic_body(id, look, count, flags) == count).then_some(first + frame % 16)
}

/// A truck's / car's frame of `MEDMAP_VEHICLES.spr` (0x756FE0, classes 0xC / 0xD): the look's first frame
/// (`base`: 0x20..0x50 trucks by `+0x0C`, 0 / 0x10 / 0x60 cars) plus the facing `+0x0E` turned by 8 (a half turn), the
/// 16 frames of a set wrapping. The facing is the object's own byte, not derived from its tile or street.
fn road_frame(base: usize, dir: usize) -> usize {
    base + ((dir + 8) & 0xF)
}

/// A tram's frame (0x756FE0, class 8): `0x70` + the low bit of the facing `+0x0E` plus one, so an even facing
/// (heading east / west, 0 and 2) draws frame 0x71 and an odd one (north / south, 1 and 3) frame 0x70.
fn tram_frame(dir: usize) -> usize {
    0x70 + ((dir + 1) & 1)
}

/// The sprite of an object on a tile (0x756FE0): (true = `MEDMAP_VEHICLES.spr` / false = `Dots.spr`, frame).
/// (Fan, run 82 aa: the third value is the colour slot of the remapped palette, see [`business_icon`].)
fn object_frame(w: &World, d: &crate::street::Drawable, street: bool, local: usize, colours: &[u8]) -> Option<(bool, usize, usize)> {
    let crate::street::Thing::Obj(id) = d.thing else { return None };
    let dir = usize::from(d.dir);
    // class 8's lane shift: tram_lane_shift (applied by the caller)
    let civilian = (d.f40 as u32 & 0xF) as usize + 7;
    let alive = d.life() == 0;
    let gang_dot = |g: usize, seen: bool| {
        if g == local || seen {
            Some(colours.get(g).map_or((5, 0), |&c| fan_source(colours, usize::from(c))))
        } else {
            Some((civilian, 0))
        }
    };
    let seen = d.seen.get(local).is_some_and(|&v| v != 0);
    let (bank, frame, pc) = match d.class {
        8 => (true, tram_frame(dir), 0),
        0xC => {
            let base = match d.f0c {
                0x10 => 0x40,
                0x11 => 0x30,
                0x12 => 0x20,
                _ => 0x50,
            };
            (true, road_frame(base, dir), 0)
        }
        0xD => {
            let base = match d.f0c {
                0xD => 0x60,
                0xE => 0x10,
                _ => 0,
            };
            (true, road_frame(base, dir), 0)
        }
        0x10 | 0x19 | 0x23 | 0x24 if street && alive => (false, civilian, 0),
        0x11 | 0x12 | 0x21 if street && alive => (false, 4, 0),
        0x13 | 0x14 | 0x22 if street && alive => (false, 6, 0),
        0x1A..=0x1D | 0x1F if street && alive => {
            let g = (d.f84 & 0x1F) as usize;
            if g == 0xF {
                (false, if seen { 5 } else { civilian }, 0)
            } else {
                let (fr, pc) = gang_dot(g.min(colours.len()), seen)?;
                (false, fr, pc)
            }
        }
        0x1E if street => {
            let g = usize::from(gang_index(w, id).unwrap_or(0xF));
            let (fr, pc) = gang_dot(g.min(colours.len()), seen)?;
            (false, fr, pc)
        }
        _ => return None,
    };
    Some((bank, frame, pc))
}

/// A colour slot of a per-colour frame set: (the frame's colour, 0) as the original, or in a Fan game of more than
/// four gangs (`colours` eight wide) for slots 4..7 the red frame 0 and the slot (drawn with its remapped palette).
fn fan_source(colours: &[u8], col: usize) -> (usize, usize) {
    if colours.len() > 4 && crate::gang_colour::remapped(col) {
        (crate::gang_colour::source(col), col)
    } else {
        (col, 0)
    }
}



/// The Territory segments of one block (100 × 100): north 1, south 2, west 4, east 8, corners NW 0x10, SW 0x20,
/// NE 0x40, SE 0x80, 2 pixels wide.
fn edge_rects() -> [(u8, (i32, i32, i32, i32)); 8] {
    const B: i32 = 5 * CELL;
    const W: i32 = 2;
    [
        (0x01, (0, 0, B, W)),
        (0x02, (0, B - W, B, W)),
        (0x04, (0, 0, W, B)),
        (0x08, (B - W, 0, W, B)),
        (0x10, (0, 0, W, W)),
        (0x20, (0, B - W, W, W)),
        (0x40, (B - W, 0, W, W)),
        (0x80, (B - W, B - W, W, W)),
    ]
}

/// Help id of a zone (slot 30, 0x754800): the strip 1..0x12 except the own button 0x67, the client 0x1F5, the
/// message buttons 0x54..0x58.
pub fn help(zone: u32) -> i32 {
    match zone {
        100 => 1,
        0x65 => 2,
        0x66 => 3,
        0x68..=0x75 => zone as i32 - 99,
        9 => 0x1F5,
        0x198..=0x19C => zone as i32 - 0x198 + 0x54,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tram_starts_on_the_same_track_as_its_first_tick() {
        for (h, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
            let dir = sim::tick::tram::facing(h as u8, 4).0;
            assert_eq!(initial_tram(dx, dy), Some((tram_frame(dir.into()), lane_shift(h as u8, 4))));
        }
        assert_eq!(initial_tram(0, 0), None);
    }

    /// Class 8's lane shift of 0x756FE0 by `+0x4A` against the template's facing count (16 here: 0, 4, 8, other).
    #[test]
    fn tram_lane_shifts() {
        assert_eq!(lane_shift(0, 16), (-1, 0));
        assert_eq!(lane_shift(4, 16), (0, -1));
        assert_eq!(lane_shift(8, 16), (2, 0));
        assert_eq!(lane_shift(12, 16), (0, 2));
        assert_eq!(lane_shift(3, 16), (0, 2));
        // the tram's template (model 4) has 4 facings; its +0x4A is the heading 0..3 (sim::tick::tram)
        let shifts: Vec<_> = (0..4).map(|h| lane_shift(h, 4)).collect();
        assert_eq!(shifts, [(-1, 0), (0, -1), (2, 0), (0, 2)]);
    }

    #[test]
    fn coloured_landmark_lot_gets_a_band_only_on_its_outer_sides() {
        let mut f = Frame::new(60, 60);
        f.fill(0, 0, 60, 60, 0x111111);
        // a tile on the lot's top-left corner: band on the top and the left only
        lot_band(&mut f, 0xABCDEF, (10, 10), [true, false, true, false]);
        let px = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
        for (x, y) in [(10, 10), (29, 11), (11, 29), (20, 10), (10, 20)] {
            assert_eq!(px(x, y), 0xABCDEF, "band at {x},{y}");
        }
        for (x, y) in [(20, 20), (29, 29), (28, 20), (20, 28), (9, 9), (30, 30)] {
            assert_eq!(px(x, y), 0x111111, "no band at {x},{y}");
        }
    }

    #[test]
    fn optional_roofs_keep_the_overlay_and_break_up_repeats() {
        let plain = vec![vec![1, 2]; 5];
        let mut over = vec![vec![1, 0]; 5];
        over[4][1] = 1;
        let variants = roof_variants(&plain, &over, "0 1 2 3\n1 2 3 4\n2 3 4 99\n3 bad");
        assert!(variants[1..].iter().all(Option::is_none));
        assert_eq!(roof_variant(&[], 3, 1, 2), 3);
        let at = |x, y| roof_variant(&variants, 0, x, y);
        let mut seen = [false; 4];
        for x in 0..20 {
            for y in 0..20 {
                seen[at(x, y)] = true;
                assert_ne!(at(x, y), at(x + 1, y));
                assert_ne!(at(x, y), at(x, y + 1));
            }
        }
        assert_eq!(seen, [true; 4]);
    }

    /// 0x756FE0's vehicle frames by facing (the port matched the original's picture of every car and tram of a
    /// saved game, docs/status/rooftop-vehicles.md): a car / truck set is 16 frames starting at its base, indexed by
    /// the facing turned by 8; a tram has two frames by the facing's parity.
    #[test]
    fn vehicle_frames_follow_the_facing() {
        for base in [0usize, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60] {
            // the 16 facings use the 16 frames of the set once each
            let mut seen: Vec<usize> = (0..16).map(|d| road_frame(base, d)).collect();
            seen.sort_unstable();
            assert_eq!(seen, (base..base + 16).collect::<Vec<_>>());
            // a half turn of the facing is a half set of frames
            for d in 0..16 {
                assert_eq!(road_frame(base, d) - base, (road_frame(base, (d + 8) & 0xF) - base + 8) & 0xF);
            }
            // facing 0 and 8 are the first / last half of the set, 4 and 12 the quarter frames
            assert_eq!((road_frame(base, 0), road_frame(base, 8)), (base + 8, base));
            assert_eq!((road_frame(base, 4), road_frame(base, 12)), (base + 12, base + 4));
        }
        assert_eq!([0, 1, 2, 3].map(tram_frame), [0x71, 0x70, 0x71, 0x70]);
        // a tram's facing 0..3 against its lane shift: east / west keep the lane in y, north / south in x
        assert_eq!([0u8, 1, 2, 3].map(|h| lane_shift(h, 4)), [(-1, 0), (0, -1), (2, 0), (0, 2)]);
    }

    #[test]
    fn margins_sizes_and_borders() {
        // 800 x 600 client 792 x 551, 640 x 480 client 632 x 431
        assert_eq!((margin(792), margin(551)), (20, 15));
        assert_eq!((margin(632), margin(431)), (20, 15));
        assert_eq!((margin(1016), margin(719)), (30, 20));
        assert_eq!(street_size(792, 551), (82, 114));
        assert_eq!(street_size(632, 431), (65, 89));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, -1, -1), Some(4));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, -1, 160), Some(6));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, -1, 7), Some(0));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, 200, -1), Some(5));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, 200, 160), Some(7));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, 200, 3), Some(1));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, 9, -1), Some(2));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, 9, 160), Some(3));
        assert_eq!(border_piece(sim::map_size::MapSize::FIXED, -2, 3), None);
        // run 81 c: a Fan large city's border follows its own size; 40 × 32 keeps the exe's 200 × 160
        let huge = sim::map_size::MapSize::new(80, 64);
        assert_eq!(huge.rule_size(), huge);
        assert_eq!(border_piece(huge.rule_size(), 400, 320), Some(7));
        assert_eq!(border_piece(huge.rule_size(), 200, 160), None);
        assert_eq!(sim::map_size::MapSize::ORIGINAL.rule_size(), sim::map_size::MapSize::FIXED);
        assert_eq!(help(0x67), 0);
        assert_eq!(help(0x68), 5);
        assert_eq!(help(0x75), 0x12);
        assert_eq!(help(9), 0x1F5);
        assert_eq!(help(0x19B), 0x57);
    }

    /// 0x756FE0: the flash outline, and for sub-kind 8 (select mode 6, a size-8 business: the ring round a block's
    /// centre) the second outline 20 pixels inside it; nothing once the time is up.
    #[test]
    fn flash_inner_rectangle_for_size_8() {
        let mut r = Roof {
            x: 4,
            y: 45,
            w: 792,
            h: 551,
            sx: 100,
            sy: 100,
            tiles: (200, 160),
            margin: (20, 15),
            pick: None,
            pick_size: street_size(792, 551),
            flash: Some(((220, 220, 280, 280), 1000)),
            sub_kind: 3,
            label: None,
            last_tile: None,
            drag: None,
            lt_keys: [0; 8],
            area: None,
        };
        let lit = |r: &Roof, now: u64| {
            let mut f = Frame::new(800, 600);
            r.draw_flash(&mut f, 0xFFFFFF, now);
            f.px.iter().filter(|&&p| p != 0).count()
        };
        // 60 x 60 at (124, 165): two outlines = 4 * 59 + 4 * 57
        assert_eq!(lit(&r, 0), 4 * 59 + 4 * 57);
        r.sub_kind = 8;
        assert_eq!(lit(&r, 0), 4 * 59 + 4 * 57 + 4 * 19 + 4 * 17);
        let mut f = Frame::new(800, 600);
        r.draw_flash(&mut f, 0xFFFFFF, 0);
        assert_eq!(f.px[(165 + 20) * 800 + 124 + 20], 0xFFFFFF);
        assert_eq!(f.px[(165 + 21) * 800 + 124 + 21], 0xFFFFFF);
        assert_eq!(f.px[(165 + 22) * 800 + 124 + 22], 0);
        assert_eq!(lit(&r, 1000), 0);
    }

    /// 0x754570 uses the street font even while the book font is active.
    #[test]
    fn place_labels_use_the_window_font_over_the_organiser() {
        let Some(g) = formats::test_game_dir() else { return };
        let art = Art::load(&g).unwrap();
        let names = formats::tables::Tables::load(&g).unwrap().economics.businesses;
        let mut differs = false;
        for record in [99, 29, 63, 44, 24, 66, 107, 170, 74, 8, 94, 70, 61] {
            let text = names[record].name.as_str();
            art.use_org_font.set(false);
            let street = Frame::text_width(&art, text);
            art.use_org_font.set(true);
            differs |= street != Frame::text_width(&art, text);
            assert_eq!(crate::street_balloons::with_label_font(&art, || Frame::text_width(&art, text)), street);
            assert!(art.use_org_font.get());
        }
        assert!(differs);
        let l = Label { tile: (0, 0), text: names[29].name.clone(), x: 0, y: 0, w: 84, h: 24, until: 0 };
        let drawn = |org: bool| {
            art.use_org_font.set(org);
            let mut f = Frame::new(90, 30);
            draw_label(&mut f, &art, 2, 2, &l);
            f.px
        };
        assert!(drawn(true) == drawn(false));
    }

    /// Slot 29 / 24 and the clamp of 0x754180 on a 200 x 160-tile map at 800 x 600.
    #[test]
    fn centre_clamp_and_pick_target() {
        let mut r = Roof {
            x: 4,
            y: 45,
            w: 792,
            h: 551,
            sx: 0,
            sy: 0,
            tiles: (200, 160),
            margin: (20, 15),
            pick: None,
            pick_size: street_size(792, 551),
            flash: None,
            sub_kind: 0,
            label: None,
            last_tile: None,
            drag: None,
            lt_keys: [0; 8],
            area: None,
        };
        // centre on tile (100, 80): 2000 / 1600 pixels
        r.centre_on(100 * 96 + 48, 80 * 96 + 48, 4, 0);
        assert_eq!((r.sx, r.sy), (2010 - 396, 1610 - 275));
        assert!(r.flash.is_none());
        let (cx, cy) = r.centre();
        assert_eq!((cx / 96, cy / 96), (100, 80));
        assert_eq!(r.sound_view().centre(), (cx, cy), "0x754E30's listener conversion keeps the Rooftop centre");
        // the map's top-left corner: the margin of 20 / 15 tiles is allowed
        r.centre_on(0, 0, 1, 1000);
        assert_eq!((r.sx, r.sy), (-396, -275));
        assert_eq!(r.flash.map(|(_, t)| t), Some(3000));
        // far beyond the bottom-right: (map + margin) * 20 - client
        r.centre_on(1_000_000, 1_000_000, 3, 0);
        assert_eq!((r.sx, r.sy), ((200 + 20) * 20 - 792, (160 + 15) * 20 - 551));
        // the pick target: client mouse + scroll + half the rectangle, * 0x60 / 0x14
        r.sx = 1000;
        r.sy = 500;
        assert_eq!(r.pick_target(4 + 100, 45 + 50), ((100 + 1000 + 41) * 96 / 20, (50 + 500 + 57) * 96 / 20));
        assert_eq!(r.tile_at(4 + 19, 45 + 17), ((19 + 1000) / 20, (17 + 500 + 2) / 20));
        r.toggle_pick();
        r.hover(true, 30, 60);
        assert_eq!(r.pick, Some(Some((30, 60))));
        r.toggle_pick();
        assert_eq!(r.pick, None);
        // the right drag scrolls by the mouse's move and stops on the release
        r.right_drag(true, 300, 300);
        r.right_drag(true, 290, 310);
        assert_eq!((r.sx, r.sy), (990, 510));
        r.right_drag(false, 290, 310);
        assert_eq!(r.drag, None);
    }

    /// 0x755DA0 / 0x755FF0: the drag rectangle snaps to 20-pixel tiles (y 3 pixels lower), spans both corner tiles
    /// in either direction and gives the blocks of its corners; a press left of / above the client anchors nothing.
    #[test]
    fn area_drag_rectangle() {
        let mut r = Roof {
            x: 4,
            y: 45,
            w: 792,
            h: 551,
            sx: 1000,
            sy: 500,
            tiles: (200, 160),
            margin: (20, 15),
            pick: None,
            pick_size: (82, 114),
            flash: None,
            sub_kind: 0,
            label: None,
            last_tile: None,
            drag: None,
            lt_keys: [0; 8],
            area: None,
        };
        // mouse client (105, 60): tile ((105 + 1000) / 20, (60 + 500 + 3) / 20) = (55, 28), screen corner
        // (55 * 20 - 1000 + 4, 28 * 20 - 500 + 45)
        r.area_drag(4 + 105, 45 + 60);
        assert_eq!(r.area, Some(((104, 105), (104, 105, 104 + 19, 105 + 19))));
        // up and left of the anchor: the rectangle runs from the mouse's tile to the anchor tile's far edge
        r.area_drag(4 + 30, 45 + 10);
        assert_eq!(r.area.map(|a| a.1), Some((24, 45, 104 + 19, 105 + 19)));
        // tiles (51, 25)..(55, 28) -> blocks (10, 5)..(11, 5)
        assert_eq!(r.area_release(), Some((10, 5, 11, 5)));
        assert_eq!(r.area, None);
        // a scroll off the 20-pixel grid: the tile under the client's left edge starts left of the client
        r.sx = 1005;
        r.area_drag(4 + 2, 45 + 10);
        assert_eq!(r.area, None);
    }

    /// The lieutenant keys (0x754E30): lieutenant 0 without an order cycles through his gangsters `+0x1C0` and wraps;
    /// a key past the lieutenant count does nothing.
    #[test]
    fn lieutenant_keys() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let w = &s.world;
        let lts = w.gang(s.player()).child_list("t1f_a").to_vec();
        // two hoods of the player's gang with a map position become lieutenant 0's gangsters
        let hoods: Vec<sim::world::ObjId> = (0..w.objects.len() as u32)
            .map(sim::world::ObjId)
            .filter(|&id| !w.is_removed(id) && w.obj(id).class.type_id() == Some(0x1C) && w.obj(id).data.hood_base().is_some_and(|h| (h.flags & 0x1F) as usize == s.player()))
            .filter(|&id| w.obj(id).data.entity().is_some_and(|e| e.pos.x > 0))
            .take(2)
            .collect();
        assert_eq!(hoods.len(), 2);
        let lt = lts[0];
        let o = s.world.obj_mut(lt);
        if let Some(c) = o.children.iter_mut().find(|c| c.field == "type1c") {
            c.ids = hoods.clone();
        } else {
            o.children.push(sim::world::ChildList { field: "type1c", ids: hoods.clone() });
        }
        let mut r = Roof::new(&s.world, (4, 45, 792, 551));
        let at = |w: &World, id: sim::world::ObjId| {
            let p = w.obj(id).data.entity().unwrap().pos.clone();
            ((i32::from(p.x) * UNITS + i32::from(p.f_4 as i8)) / UNITS, (i32::from(p.y) * UNITS + i32::from(p.f_5 as i8)) / UNITS)
        };
        for k in [0, 1, 0] {
            assert_eq!(r.lt_key(&s, 0, 0), Some(hoods[k]));
            let (cx, cy) = r.centre();
            let (tx, ty) = at(&s.world, hoods[k]);
            assert!((cx / UNITS - tx).abs() <= 1 && (cy / UNITS - ty).abs() <= 1, "centre {cx},{cy} vs tile {tx},{ty}");
        }
        assert_eq!(r.lt_key(&s, lts.len(), 0), None);
    }

    /// The people the view draws (0x756FE0) take the collision step 0x5D8160: they stand on street tiles in the view, rows
    /// from the top; nobody once the week is over.
    #[test]
    fn the_people_in_view_take_their_step() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(mut s) = crate::session::Session::new_game(&g, "Scene2.dat") else { return };
        s.hit_the_streets();
        for _ in 0..600 {
            s.tick();
        }
        let mut r = Roof::new(&s.world, (4, 45, 792, 551));
        r.centre_on(100 * UNITS, 80 * UNITS, 0, 0);
        let ids = r.drawn_people(&s.world);
        let at: Vec<(i32, i32)> = ids.iter().map(|&id| s.world.obj(id).data.entity().unwrap()).map(|e| (i32::from(e.pos.y), i32::from(e.pos.x))).collect();
        assert!(at.len() > 10, "{}", at.len());
        assert!(at.windows(2).all(|p| p[0] <= p[1]), "rows from the top, tiles from the left");
        assert!(at.iter().all(|&(y, x)| (x * CELL - r.sx).abs() <= r.w + CELL && (y * CELL - r.sy).abs() <= r.h + CELL));
        // some frames with ticks between them: a step that avoids another person draws from the game generator
        let mut drew = false;
        for _ in 0..200 {
            s.tick();
            let before = s.world.rng.seed;
            r.prepare_people(&mut s);
            drew |= s.world.rng.seed != before;
        }
        assert!(drew, "nobody met anybody");
        s.tick.clock.end_of_week = true;
        let before = s.world.rng.seed;
        r.prepare_people(&mut s);
        assert_eq!(s.world.rng.seed, before);
    }

    // Draw a four-way junction on a UI layer. Resampling a joined surface
    // must cover the seam even at fractional scale and with smoothing.
    fn check_scaled_tiles(rgb: &[u32; 256], bank: &[Vec<u8>], size: i32) {
        let side = 2 * size;
        let steps = crate::uiscale::AUTO_STEPS;
        for (i, pixels) in bank.iter().enumerate() {
            let mut layer = Frame::ui(side, side);
            for (x, y) in [(0, 0), (size, 0), (0, size), (size, size)] {
                layer.tile(rgb, pixels, size, x, y);
            }
            for q in steps..=4 * steps {
                let width = side * q / steps;
                for smooth in [false, true] {
                    let mut out = Frame::new(width, width);
                    out.px.fill(u32::MAX);
                    if q % steps == 0 {
                        out.blit_scaled(&layer, q / steps, smooth);
                    } else {
                        out.blit_resampled(&layer, smooth);
                    }
                    assert!(!out.px.contains(&u32::MAX), "gap at tile {i}, size {size}, scale {q}/{steps}");
                }
            }
        }
    }

    /// Check both native map grids before presentation. The organiser and main
    /// view share these tiles and scale the completed frame as a unit.
    #[test]
    #[ignore = "set OPENGOC_ASSET_PACK to a rendered independent pack"]
    fn independent_map_tiles() {
        use formats::save::city::TileBody;
        let pack = std::env::var_os("OPENGOC_ASSET_PACK").expect("independent pack");
        let g =
            formats::GameDir::without_executable(std::path::PathBuf::new()).with_pack(pack, true).with_independent(vec![]);
        crate::fixes::init(&[], crate::edition::Edition::Legacy);
        crate::fixes::init_rules(&[], None);
        crate::names::init(&g);
        let art = load(&g).expect("rooftop bank");
        let plan = Art::load(&g).unwrap();
        check_scaled_tiles(&plan.map_rgb, &plan.map_tiles, 32);
        check_scaled_tiles(&plan.map_rgb, &art.roofs, CELL);
        // The full paving tile has two rows and two columns of flags.
        // In each half, both the outer and centre joints must be the
        // darkest lines in their neighbourhood, even after quantization.
        for axis in [1usize, 20] {
            let across = 20 / axis;
            for start in [1, 11] {
                let brightness = |line: usize| {
                    (start..start + 9).map(|p| {
                        let index = art.roofs[18][line * axis + p * across];
                        let rgb = plan.map_rgb[usize::from(index)];
                        (rgb >> 16) + ((rgb >> 8) & 255) + (rgb & 255)
                    }).sum::<u32>()
                };
                for joint in [0, 10] {
                    let best = [joint, (joint + 19) % 20, joint + 1].into_iter().min_by_key(|&x| brightness(x));
                    assert_eq!(best, Some(joint), "paving axis {axis}, course {start}");
                }
            }
        }
        let tables = formats::tables::Tables::load(&g).unwrap();
        assert_eq!(tables.scenarios.len(), 7);
        // City Plan block and rooftop pin for each municipal subtype.
        // The depot and reservoir have no separate pin.
        let civic = [
            (42, Some(21)),
            (51, Some(28)),
            (45, Some(24)),
            (54, Some(31)),
            (46, Some(25)),
            (43, Some(22)),
            (48, Some(27)),
            (44, Some(23)),
            (6, Some(33)),
            (52, Some(29)),
            (38, None),
            (57, Some(32)),
            (47, Some(26)),
            (8, None),
        ];
        let mut seen = [false; 14];
        let mut gaps = 0;
        for entry in &tables.scenarios {
            let s = crate::session::Session::new_game(&g, &entry.title).unwrap();
            let w = &s.world;
            let tiles = crate::street::TileIndex::new(w);
            let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
            let roof = |x, y| {
                let tile = tiles.get(w, x, y).expect("missing map tile");
                art.roof_of[usize::from(*tile.pieces.last().expect("missing location"))]
            };
            for (bi, b) in w.game.city.blocks.iter().enumerate() {
                assert_eq!(plan.map_tiles[b.v_64 as usize].len(), 32 * 32);
                assert_eq!(plan.eco[b.v_64 as usize].len(), 32 * 32);
                if let TileBody::Kind8 { b_44, .. } = &b.tiles[12].body {
                    let x = bi as i32 % bw * 5 + 2;
                    let y = bi as i32 / bw * 5 + 2;
                    let frame = business_icon(w, x, y, &b.tiles[12], None, None, 0, &[]).map(|p| p.0);
                    seen[usize::from(*b_44)] = true;
                    assert_eq!((b.v_64, frame), civic[usize::from(*b_44)], "{}", entry.file);
                }
            }
            for y in 0..bh * 5 {
                for x in 0..bw * 5 {
                    let n = roof(x, y);
                    let i = roof_variant(&art.variants, n.into(), x, y);
                    assert_eq!(art.roofs[i].len(), 400);
                    assert_eq!(art.over[i].len(), 400);
                    // A water cell needs a strip on every exposed edge.
                    if !(37..=49).contains(&n) {
                        continue;
                    }
                    let mut edges = 0;
                    for (dx, dy, bit) in [(0, -1, 1), (1, 0, 2), (0, 1, 4), (-1, 0, 8)] {
                        let (u, v) = (x + dx, y + dy);
                        if (0..bw * 5).contains(&u) && (0..bh * 5).contains(&v) && !(37..=55).contains(&roof(u, v)) {
                            edges |= bit;
                        }
                    }
                    let drawn = match n {
                        37 => 8,
                        38 => 2,
                        39 => 1,
                        40 => 4,
                        45 => 12,
                        46 => 6,
                        47 => 3,
                        48 => 9,
                        _ => 0,
                    };
                    if drawn != edges {
                        if gaps < 15 {
                            println!("gap {} {x},{y} roof {n} edges {edges}", entry.file);
                        }
                        gaps += 1;
                    }
                }
            }
        }
        assert_eq!(gaps, 0);
        assert!(seen.into_iter().all(|present| present), "missing municipal subtype: {seen:?}");
    }

    /// The art (skips without an install): 89 roof pairs, 13 border pieces, the icon and vehicle sheets, every
    /// location's roof index inside the roof table.
    #[test]
    fn art_loads() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Some(a) = load(&g) else { return };
        assert_eq!((a.roofs.len(), a.over.len(), a.borders.len()), (89, 89, 13));
        assert_eq!((a.hq.len(), a.veh.len()), (39, 120));
        assert!(a.roof_of.iter().all(|&r| usize::from(r) < a.roofs.len()), "max roof {:?}", a.roof_of.iter().max());
    }
}
