// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor's map view: the City Plan picture of the game (`game::plan::draw`, one `maptiles.tyl` tile per
//! block with the map's border and the game's Territory overlay) drawn once into a plan-sized frame, then copied
//! scaled into the window with the editor's own overlays (block grid, roads, river) and the hover marks on top.

use crate::gfx::{Art, Frame};
use crate::inspect::is_river_kind;
use crate::plan::{self, Overlay, Overlays, BLOCK};
use crate::source::City;
use formats::save::city::TileBody;

/// The overlays the editor can toggle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Toggles {
    pub grid: bool,
    pub roads: bool,
    pub river: bool,
    pub territory: bool,
    pub hq: bool,
}

/// What the overlays need per map tile, worked out once per city.
pub struct TileMasks {
    pub tw: i32,
    pub th: i32,
    /// Bit 0 road, bit 1 river.
    pub bits: Vec<u8>,
}

impl TileMasks {
    pub fn new(c: &City) -> TileMasks {
        let city = &c.world().game.city;
        let (bw, bh) = (city.blocks_w as i32, city.blocks_h as i32);
        let (tw, th) = (bw * 5, bh * 5);
        let mut bits = vec![0u8; (tw * th) as usize];
        for (bi, b) in city.blocks.iter().enumerate() {
            let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
            for (k, t) in b.tiles.iter().enumerate() {
                let (tx, ty) = (bx * 5 + k as i32 % 5, by * 5 + k as i32 / 5);
                let mut m = 0;
                if let TileBody::Kind0 { b_28, b_29, .. } | TileBody::Kind0B { b_28, b_29, .. } = &t.body {
                    if b_28 & 2 != 0 {
                        m |= 1;
                    }
                    if is_river_kind(*b_29) {
                        m |= 2;
                    }
                }
                if b.v_64 == 0x14 {
                    m |= 2;
                }
                bits[(ty * tw + tx) as usize] = m;
            }
        }
        TileMasks { tw, th, bits }
    }

    fn at(&self, tx: i32, ty: i32) -> u8 {
        if tx < 0 || ty < 0 || tx >= self.tw || ty >= self.th {
            0
        } else {
            self.bits[(ty * self.tw + tx) as usize]
        }
    }
}

/// The plan picture of the whole city with one block of border around it: (frame, size of the border in plan
/// pixels). Plan pixel (px, py) is frame pixel (px + border, py + border).
pub fn plan_picture(art: &Art, c: &City, t: Toggles) -> (Frame, i32) {
    let w = c.world();
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let border = BLOCK;
    let (fw, fh) = (bw * BLOCK + 2 * border, bh * BLOCK + 2 * border);
    let mut f = Frame::new(fw, fh);
    let v = plan::View { x: 0, y: 0, w: fw, h: fh, sx: -border, sy: -border };
    let flags = if t.territory { Overlays::from(Overlay::Territory) } else { Overlays::default() };
    plan::draw(&mut f, art, w, &v, flags, None, None);
    (f, border)
}

/// The scroll and zoom of the map area.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// Plan pixel at the area's top left.
    pub sx: f32,
    pub sy: f32,
    /// Window pixels per plan pixel.
    pub zoom: f32,
}

pub const ZOOMS: [f32; 6] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0];

impl Camera {
    /// Window pixel (relative to the area) -> plan pixel.
    pub fn to_plan(&self, x: i32, y: i32) -> (f32, f32) {
        (self.sx + x as f32 / self.zoom, self.sy + y as f32 / self.zoom)
    }

    /// Changes the zoom by `d` steps, keeping the plan pixel under (x, y) of the area in place.
    pub fn zoom_by(&mut self, d: i32, x: i32, y: i32) {
        // from a zoom between two steps (Home's fit) the next step in that direction, not one past it (run 67 i: +
        // from the fit jumped from 0.55 to 1.5)
        let n = match ZOOMS.iter().position(|&z| (z - self.zoom).abs() < 1e-4) {
            Some(i) => i as i32 + d,
            None => {
                let below = ZOOMS.iter().filter(|&&z| z < self.zoom).count() as i32;
                if d > 0 { below + d - 1 } else { below + d }
            }
        };
        let n = n.clamp(0, ZOOMS.len() as i32 - 1) as usize;
        let (px, py) = self.to_plan(x, y);
        self.zoom = ZOOMS[n];
        self.sx = px - x as f32 / self.zoom;
        self.sy = py - y as f32 / self.zoom;
    }

    /// Keeps at least a quarter of the area on the map (plan size `pw` x `ph`).
    pub fn clamp(&mut self, aw: i32, ah: i32, pw: i32, ph: i32) {
        let (vw, vh) = (aw as f32 / self.zoom, ah as f32 / self.zoom);
        self.sx = self.sx.clamp(-vw * 0.75, pw as f32 - vw * 0.25);
        self.sy = self.sy.clamp(-vh * 0.75, ph as f32 - vh * 0.25);
    }
}

fn blend(dst: u32, src: u32, a: u32) -> u32 {
    let mix = |s: u32| {
        let (d, c) = ((dst >> s) & 0xFF, (src >> s) & 0xFF);
        ((d * (256 - a) + c * a) >> 8) << s
    };
    mix(16) | mix(8) | mix(0)
}

const ROAD: u32 = 0xFF50C0;
const RIVER: u32 = 0x3070FF;
const GRID: u32 = 0xFFFFFF;

/// Copies the plan picture scaled into the area (x, y, w, h) of `out`, with the editor overlays.
pub fn draw_map(out: &mut Frame, area: (i32, i32, i32, i32), pic: &Frame, border: i32, cam: &Camera, t: Toggles, masks: &TileMasks) {
    let (ax, ay, aw, ah) = area;
    let tile = BLOCK as f32 / 5.0;
    for y in 0..ah {
        let py = cam.sy + y as f32 / cam.zoom;
        let fy = py.floor() as i32 + border;
        let ty = (py / tile).floor() as i32;
        let row = ((ay + y) * out.w + ax) as usize;
        for x in 0..aw {
            let px = cam.sx + x as f32 / cam.zoom;
            let fx = px.floor() as i32 + border;
            let mut c = if fx >= 0 && fy >= 0 && fx < pic.w && fy < pic.h { pic.px[(fy * pic.w + fx) as usize] } else { 0x101010 };
            if t.roads || t.river {
                let m = masks.at((px / tile).floor() as i32, ty);
                if t.river && m & 2 != 0 {
                    c = blend(c, RIVER, 140);
                } else if t.roads && m & 1 != 0 {
                    c = blend(c, ROAD, 80);
                }
            }
            out.px[row + x as usize] = c;
        }
    }
    if t.grid {
        let (pw, ph) = (masks.tw / 5 * BLOCK, masks.th / 5 * BLOCK);
        for bx in 0..=masks.tw / 5 {
            let x = ((bx * BLOCK) as f32 - cam.sx) * cam.zoom;
            let (y0, y1) = ((-cam.sy * cam.zoom).max(0.0), ((ph as f32 - cam.sy) * cam.zoom).min(ah as f32));
            if (0.0..aw as f32).contains(&x) && y1 > y0 {
                vline(out, ax + x as i32, ay + y0 as i32, ay + y1 as i32, GRID);
            }
        }
        for by in 0..=masks.th / 5 {
            let y = ((by * BLOCK) as f32 - cam.sy) * cam.zoom;
            let (x0, x1) = ((-cam.sx * cam.zoom).max(0.0), ((pw as f32 - cam.sx) * cam.zoom).min(aw as f32));
            if (0.0..ah as f32).contains(&y) && x1 > x0 {
                hline(out, ax + x0 as i32, ax + x1 as i32, ay + y as i32, GRID);
            }
        }
    }
}

fn vline(f: &mut Frame, x: i32, y0: i32, y1: i32, c: u32) {
    for y in y0..y1 {
        let i = (y * f.w + x) as usize;
        f.px[i] = blend(f.px[i], c, 120);
    }
}

fn hline(f: &mut Frame, x0: i32, x1: i32, y: i32, c: u32) {
    for x in x0..x1 {
        let i = (y * f.w + x) as usize;
        f.px[i] = blend(f.px[i], c, 120);
    }
}

/// The gangs' headquarters: (gang slot, tile x, tile y, colour) of every gang with an HQ on the map (gang `+0x2D6`;
/// the colour is the gang's Dots.spr colour, `plan::gang_colour`).
pub fn hqs(c: &City) -> Vec<(usize, i32, i32, u32)> {
    let w = c.world();
    (0..w.gang_count())
        .filter_map(|g| {
            let p = &sim::week::gang_data(w, g).pos_2d6;
            // (Fan, run 82 aa: colour slots 4..7 of a city of more than four gangs, crate::gang_colour)
            let c = plan::gang_colour(w, g);
            let col = if crate::gang_colour::remapped(c) { crate::gang_colour::recolour_rgb(0xE02020, c) } else { [0xE02020, 0x20C020, 0x3050FF, 0xFF8000][c.min(3)] };
            (p.x >= 0 && p.y >= 0).then_some((g, i32::from(p.x), i32::from(p.y), col))
        })
        .collect()
}

/// The HQ overlay: a box in the gang's colour around each HQ block and its tile.
pub fn draw_hqs(out: &mut Frame, area: (i32, i32, i32, i32), cam: &Camera, list: &[(usize, i32, i32, u32)]) {
    let (ax, ay, aw, ah) = area;
    out.set_clip(ax, ay, ax + aw, ay + ah);
    let to = |p: f32, s: f32| ((p - s) * cam.zoom).round() as i32;
    let tile = BLOCK as f32 / 5.0;
    for &(_, tx, ty, col) in list {
        let (bx, by) = ((tx / 5 * BLOCK) as f32, (ty / 5 * BLOCK) as f32);
        let (x0, y0, x1, y1) = (to(bx, cam.sx), to(by, cam.sy), to(bx + BLOCK as f32, cam.sx), to(by + BLOCK as f32, cam.sy));
        for d in 0..3 {
            out.rect(ax + x0 - d, ay + y0 - d, x1 - x0 + 2 * d, y1 - y0 + 2 * d, col);
        }
        let (x0, y0) = (to(tx as f32 * tile, cam.sx), to(ty as f32 * tile, cam.sy));
        let s = (tile * cam.zoom).round().max(3.0) as i32;
        out.fill(ax + x0, ay + y0, s, s, col);
    }
    out.reset_clip();
}

/// The outline of map tile (tx, ty) and of its block in the area.
pub fn draw_hover(out: &mut Frame, area: (i32, i32, i32, i32), cam: &Camera, tx: i32, ty: i32) {
    let (ax, ay, aw, ah) = area;
    out.set_clip(ax, ay, ax + aw, ay + ah);
    let to = |p: f32, s: f32| ((p - s) * cam.zoom).round() as i32;
    let (bx, by) = (tx.div_euclid(5) * BLOCK, ty.div_euclid(5) * BLOCK);
    let (x0, y0) = (to(bx as f32, cam.sx), to(by as f32, cam.sy));
    let (x1, y1) = (to((bx + BLOCK) as f32, cam.sx), to((by + BLOCK) as f32, cam.sy));
    out.rect(ax + x0, ay + y0, x1 - x0, y1 - y0, 0xFFFF00);
    let tile = BLOCK as f32 / 5.0;
    let (x0, y0) = (to(tx as f32 * tile, cam.sx), to(ty as f32 * tile, cam.sy));
    let (x1, y1) = (to((tx + 1) as f32 * tile, cam.sx), to((ty + 1) as f32 * tile, cam.sy));
    out.rect(ax + x0, ay + y0, (x1 - x0).max(2), (y1 - y0).max(2), 0xFFFFFF);
    out.reset_clip();
}
