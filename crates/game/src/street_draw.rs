// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing the street view (`StreetView_draw` 0x7074E0 → `StreetDraw_region` 0x5C5400 → 0x5C2B20): a pure
//! function from the World and the scroll position to an 8-bit picture (docs/systems/street_view.md).
//!
//! The original draws the sorted items front to back, each pixel only where the buffer is still empty, with a
//! coverage count per 32×16 cell to skip finished cells and a copy fast path for untouched cells; cells never
//! touched are cleared to colour 0 at the end (0x5C5B00). The same picture comes from drawing the items back to
//! front with colour 0 transparent on a buffer cleared to 0, which is done here.

use crate::street::{collect, collect_rect, objects_by_tile, objects_in_rect, Drawable, Item, ItemKind, Objects, PieceSeed, StreetArt, StreetView, Thing, TileIndex};
use formats::spr::Sprite;
use sim::map::Map;
use sim::world::World;

pub(crate) fn timing_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("GX_STREET_TIMING").is_some())
}

/// An 8-bit picture (palette indices).
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    /// Per pixel: 1 + the index of the draw item that wrote it (0 = none) — for clicks (the original keeps one
    /// owner per 32×16 cell at game `+0x528`; this front end is pixel-exact).
    pub own: Vec<u32>,
    /// Empty when per-pixel owners are omitted (below 1x or for large views): a click finds its owner by replaying
    /// the kept blits at that point. This avoids writing a 4-byte owner for every pixel on every frame.
    /// Every blit's clipped rectangle `(item, x0, y0, x1, y1)` in draw order (back to front): what the original's
    /// per-cell owner table (`+0x528` → game `+0x510`, 0x709140) and its person rectangles (`+0x25D4`, 0x5C6010)
    /// are rebuilt from (street_ui.rs `cell_at` / `person_at`).
    pub rects: Vec<(u32, i32, i32, i32, i32)>,
    /// The item being drawn (1-based).
    cur: u32,
    /// The anchor of the sprite [`put`] is placing (taken by the next [`Canvas::sprite`]).
    anchor: Option<(i32, i32)>,
    /// Run 69 d: the marker sprites over heads (0x5C8F80 tail) in the original's call order (items front to back,
    /// the first sprite of an item in front): (item index, sprite of the vehicle / furniture sprites, the anchor x /
    /// y in view pixels it is placed on, as every sprite: bottom centre of its frame, 0x5CBB00).
    pub marks: Vec<(u32, u16, i32, i32)>,
    /// Run 69 d: the `+0x84` values the drawing leaves (the marker count animation, [`step_count`]), by object, for
    /// [`apply_counters`].
    pub counters: Vec<(sim::world::ObjId, u32)>,
    /// Run 79 e (Fan edition): the same drawing `k` times as big from upscaled sprites ([`Zoom`]); `None` (every
    /// Legacy canvas, the person popups' canvases): only the 1x picture.
    pub zoom: Option<Box<Zoom>>,
    /// Run 81 a: the blits of the drawing in progress ([`Canvas::flush`]).
    ops: Vec<Op>,
}

/// What a blit draws (the key of its upscaled copy, [`Zoom`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Src {
    /// A `locations.tyl` piece.
    Piece(u32),
    /// A sprite of `VehicleAndStreetFurnitureSprites.dat` (vehicles, furniture, markers, their shadows).
    Veh(u32),
    /// A sprite of `PeopleSprites.dat`.
    People(u32),
    Flash,
    /// `shadow.spr`.
    Shadow,
    /// A `Damage.dat` frame (bank, frame).
    Damage(u16, u16),
}

impl Src {
    /// The source as the audit's draw-call lines name it (`tools/ui_measure.py` `street_draws`; the original's side
    /// is logged by `EmuStreetDraw.java`): `piece <n>`, `veh <n>`, `people <n>`, `shadow`, `damage <bank> <frame>`.
    pub fn tag(self) -> String {
        match self {
            Src::Piece(p) => format!("piece {p}"),
            Src::Veh(i) => format!("veh {i}"),
            Src::People(i) => format!("people {i}"),
            Src::Flash => "flash".to_string(),
            Src::Shadow => "shadow".to_string(),
            Src::Damage(b, f) => format!("damage {b} {f}"),
        }
    }
}

/// Run 81 a: how the zoomed picture lies over the 1x drawing, per axis (x, y). The zoom is `q` quarters (5 = 1.25x
/// .. 12 = 3x). Coordinates are "anchored": 1x pixel `a` of the anchored plane is canvas pixel `a - o`
/// (`o` = (scroll x, scroll y), negated while the view is flipped, so a map point keeps its anchored place when the
/// view scrolls); zoomed pixel `G` of the anchored plane shows anchored 1x pixel `floor((4 G + 2) / q)` (the 1x pixel
/// under its centre); screen pixel `X` of the client is zoomed pixel `g0 + X`. Every zoomed pixel thus belongs to
/// exactly one 1x pixel: no seams or gaps between the pieces, the hit tests stay on the 1x drawing, and a scroll
/// moves the picture without changing how a sprite is sampled (no shimmer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZoomMap {
    pub q: i32,
    pub g0: (i32, i32),
    pub o: (i32, i32),
}

/// The anchored 1x pixel shown by zoomed pixel `g` at `q` quarters.
pub fn one_x_of(g: i32, q: i32) -> i32 {
    (4 * g + 2).div_euclid(q)
}

/// The first zoomed pixel that shows anchored 1x pixel `a` (or one after it) at `q` quarters.
pub fn first_zoomed(a: i32, q: i32) -> i32 {
    -(-(a * q - 2)).div_euclid(4)
}

impl ZoomMap {
    /// The canvas (view) pixel under client pixel `x` (`axis` 0 = x, 1 = y).
    pub fn view_of(&self, x: i32, axis: usize) -> i32 {
        let (g0, o) = if axis == 0 { (self.g0.0, self.o.0) } else { (self.g0.1, self.o.1) };
        one_x_of(g0 + x, self.q) - o
    }

    /// The first client pixel that shows view pixel `v` (or one after it) (`axis` 0 = x, 1 = y).
    pub fn screen_of(&self, v: i32, axis: usize) -> i32 {
        let (g0, o) = if axis == 0 { (self.g0.0, self.o.0) } else { (self.g0.1, self.o.1) };
        first_zoomed(v + o, self.q) - g0
    }
}

/// The sprite upscale factor of a zoom of `q` quarters: 2 up to 2x, 3 above (the sprites are drawn from art at
/// least as big as on the screen).
pub fn upscale_factor(q: i32) -> i32 {
    if q <= 8 {
        2
    } else {
        3
    }
}

/// Upscaled sprites kept at most (bytes, all factors): the whole street art is ~29 MB at 2x and ~65 MB at 3x, so
/// the cap is only a guard.
const ZOOM_CACHE_CAP: usize = 256 << 20;

/// Run 81 a: one blit of a drawing, kept until the drawing's end ([`Canvas::flush`]): the sprite (`src`, `w` x
/// `h`) at canvas position (x, y), its item `cur` and its upscaled copy in [`Zoom::store`] (`u32::MAX`: none).
#[derive(Debug, Clone, Copy)]
struct Op {
    src: Src,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cur: u32,
    big: u32,
    /// The anchor (bottom centre of the frame, 0x5CBB00) the sprite was placed at, when [`put`] placed it.
    anchor: Option<(i32, i32)>,
}

/// The pixels of `src` in the street art (what [`Canvas::blit`] was given for it).
fn src_pixels(art: &StreetArt, src: Src) -> Option<&[u8]> {
    match src {
        Src::Piece(p) => art.pieces.get(p as usize).map(|t| &t.pixels[..]),
        Src::Veh(i) => art.veh.sprites.get(i as usize).map(|s| &s.pixels[..]),
        Src::People(i) => art.people.sprites.get(i as usize).map(|s| &s.pixels[..]),
        Src::Flash => Some(&FLASH),
        Src::Shadow => Some(&art.shadow.pixels[..]),
        Src::Damage(b, f) => art.damage.get(usize::from(b)).and_then(|b| b.get(usize::from(f))).map(|s| &s.pixels[..]),
    }
}

/// Run 81 a: the threads a drawing of `px` pixels is split over (bands of rows; 1 for small pictures such as the
/// person popups' maps).
fn bands_for(px: i32) -> usize {
    if px < 400_000 {
        1
    } else {
        std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8)
    }
}

/// Runs `f(first row, rows)` on `n` bands of a picture `w` pixels wide and `h` rows high, `buf` split by rows, each
/// band on its own thread (the first on this one).
fn in_bands<T: Send>(buf: &mut [T], w: usize, h: usize, n: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let rows = h.div_ceil(n.max(1)).max(1);
    if n <= 1 || h <= rows {
        f(0, &mut buf[..w * h]);
        return;
    }
    std::thread::scope(|sc| {
        let mut parts = buf[..w * h].chunks_mut(rows * w).enumerate();
        let first = parts.next();
        for (i, part) in parts {
            let f = &f;
            sc.spawn(move || f(i * rows, part));
        }
        if let Some((_, part)) = first {
            f(0, part);
        }
    });
}

/// Run 79 e / 81 a (Fan edition, docs/fan_pixel_filter.md steps 2 and 3): the street view drawn `q` / 4 times as
/// big (1.25x .. 3x). Every blit of the 1x drawing is repeated on the zoomed picture ([`ZoomMap`]) from the sprite
/// upscaled 2 or 3 times by the pixel-art filter (`platform::pixel_filter::SpriteUpscaler`, palette indices in and
/// out), each zoomed pixel taking the upscaled sub-pixel under its centre. Each sprite is upscaled once per factor,
/// when it is first drawn, from the player's own game files, and kept for the canvas's life. The 1x picture, its
/// owners and rectangles (the hit tests) are drawn exactly as without the zoom; nothing here reaches the World.
pub struct Zoom {
    /// The zoom in quarters (5 .. 12).
    pub q: i32,
    /// The client's size: the zoomed picture's.
    pub w: i32,
    pub h: i32,
    /// Where the zoomed picture lies (set before each drawing, [`Canvas::set_zoom_map`]).
    pub map: ZoomMap,
    /// The zoomed picture: w x h palette indices, 0 = nothing drawn.
    pub px: Vec<u8>,
    /// Tests: the sprites enlarged by repeating their pixels instead of the pixel-art filter (the zoomed picture is
    /// then exactly the 1x picture sampled at each zoomed pixel's centre).
    pub sharp: bool,
    pal: [u32; 256],
    /// One upscaler per thread that upscales new sprites.
    ups: Vec<platform::pixel_filter::SpriteUpscaler>,
    /// The upscaled sprites (factor, sprite) -> index in `store`.
    cache: std::collections::HashMap<(i32, Src, bool), u32>,
    store: Vec<Vec<u8>>,
    /// Sprites to upscale at the end of this drawing: (index in `store`, sprite, w, h, factor).
    pending: Vec<(u32, Src, i32, i32, i32)>,
    /// Sprites upscaled so far, their bytes and the time it took.
    pub made: (usize, usize, std::time::Duration),
}

impl Zoom {
    pub fn new(q: i32, (w, h): (i32, i32), pal: &[u32; 256]) -> Zoom {
        Zoom {
            q,
            w,
            h,
            map: ZoomMap { q, ..Default::default() },
            px: Vec::new(),
            sharp: false,
            pal: *pal,
            ups: Vec::new(),
            cache: Default::default(),
            store: Vec::new(),
            pending: Vec::new(),
            made: (0, 0, std::time::Duration::ZERO),
        }
    }

    /// The sprite upscale factor in use.
    pub fn k(&self) -> i32 {
        upscale_factor(self.q)
    }

    /// A new drawing: the picture cleared; the upscaled sprites dropped once past [`ZOOM_CACHE_CAP`].
    fn begin(&mut self) {
        self.px.clear();
        self.px.resize((self.w * self.h).max(0) as usize, 0);
        if self.made.1 > ZOOM_CACHE_CAP {
            self.cache.clear();
            self.store.clear();
            self.made.1 = 0;
        }
    }

    /// The upscaled copy of `src` (`w` x `h`) at the current factor: its index in `store` (upscaled at the drawing's
    /// end when new).
    fn prepare(&mut self, src: Src, w: i32, h: i32) -> u32 {
        let k = self.k();
        let Zoom { cache, store, pending, sharp, .. } = self;
        *cache.entry((k, src, *sharp)).or_insert_with(|| {
            store.push(Vec::new());
            pending.push((store.len() as u32 - 1, src, w, h, k));
            store.len() as u32 - 1
        })
    }

    /// Upscales the sprites first drawn in this drawing, on up to 8 threads.
    fn upscale_pending(&mut self, art: &StreetArt) {
        if self.pending.is_empty() {
            return;
        }
        let t = std::time::Instant::now();
        let n = if self.pending.len() < 16 { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) };
        while self.ups.len() < n {
            self.ups.push(platform::pixel_filter::SpriteUpscaler::new(&self.pal));
        }
        let jobs = std::mem::take(&mut self.pending);
        let sharp = self.sharp;
        let per = jobs.len().div_ceil(n);
        let mut done: Vec<Vec<(u32, Vec<u8>)>> = Vec::new();
        std::thread::scope(|sc| {
            let hs: Vec<_> = jobs
                .chunks(per)
                .zip(self.ups.iter_mut())
                .map(|(part, up)| {
                    sc.spawn(move || {
                        part.iter()
                            .map(|&(i, src, w, h, k)| {
                                let pix = src_pixels(art, src).unwrap_or(&[]);
                                let v = if sharp { repeat(pix, w as usize, h as usize, k as usize) } else { up.upscale(pix, w as usize, h as usize, k as usize) };
                                (i, v)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            done = hs.into_iter().map(|h| h.join().unwrap_or_default()).collect();
        });
        for (i, v) in done.into_iter().flatten() {
            self.made.0 += 1;
            self.made.1 += v.len();
            self.store[i as usize] = v;
        }
        self.made.2 += t.elapsed();
    }

    /// Draws the kept blits on rows `y0..` of the zoomed picture (`band`: whole rows).
    fn draw_band(&self, ops: &[Op], y0: usize, band: &mut [u8], cols: &mut Vec<u32>) {
        let (q, k, m) = (self.q, self.k(), self.map);
        let w = self.w as usize;
        let (by0, by1) = (y0 as i32, (y0 + band.len() / w.max(1)) as i32);
        // the upscaled sub-pixel under each zoomed pixel's centre: floor((4 G + 2) k / q) - a k
        let sub = |g: i32, a: i32| ((4 * g + 2) * k).div_euclid(q) - a * k;
        for op in ops {
            let Some(big) = self.store.get(op.big as usize) else { continue };
            let (bw, bh) = (op.w * k, op.h * k);
            if big.len() < (bw * bh) as usize {
                continue;
            }
            let (ax, ay) = (op.x + m.o.0, op.y + m.o.1);
            let (y0, y1) = ((first_zoomed(ay, q) - m.g0.1).max(by0), (first_zoomed(ay + op.h, q) - m.g0.1).min(by1));
            if y0 >= y1 {
                continue;
            }
            let (x0, x1) = ((first_zoomed(ax, q) - m.g0.0).max(0), (first_zoomed(ax + op.w, q) - m.g0.0).min(self.w));
            if x0 >= x1 {
                continue;
            }
            let whole = q == 4 * k;
            if !whole {
                cols.clear();
                cols.extend((x0..x1).map(|xx| sub(xx + m.g0.0, ax).clamp(0, bw - 1) as u32));
            }
            let cx = sub(x0 + m.g0.0, ax);
            for yy in y0..y1 {
                let r = sub(yy + m.g0.1, ay).clamp(0, bh - 1) as usize * bw as usize;
                let row = (yy - by0) as usize * w;
                let d = &mut band[row + x0 as usize..row + x1 as usize];
                if whole {
                    // a whole zoom (2x, 3x): the sub-pixels are the zoomed pixels
                    let s = &big[r + cx as usize..r + (cx + x1 - x0) as usize];
                    for (d, &c) in d.iter_mut().zip(s) {
                        if c != 0 {
                            *d = c;
                        }
                    }
                } else {
                    let s = &big[r..r + bw as usize];
                    for (d, &c) in d.iter_mut().zip(cols.iter()) {
                        let c = s[c as usize];
                        if c != 0 {
                            *d = c;
                        }
                    }
                }
            }
        }
    }
}

/// `pix` (`w` x `h`) with every pixel a `k` x `k` block.
fn repeat(pix: &[u8], w: usize, h: usize, k: usize) -> Vec<u8> {
    if pix.len() < w * h {
        return Vec::new();
    }
    (0..h * k).flat_map(|y| (0..w * k).map(move |x| pix[(y / k) * w + x / k])).collect()
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        Self::new_picture(w, h, true)
    }

    /// Store palette indices and the sprite blits, but no per-pixel 32-bit hit-test table. Clicks recover ownership
    /// from the blits at the one requested pixel; this avoids a large table at zoom-out and large view sizes.
    pub fn new_sparse(w: i32, h: i32) -> Canvas {
        Self::new_picture(w, h, false)
    }

    fn new_picture(w: i32, h: i32, owners: bool) -> Canvas {
        let n = (w * h).max(0) as usize;
        Canvas { w, h, px: vec![0; n], own: if owners { vec![0; n] } else { Vec::new() }, rects: Vec::new(), cur: 0, anchor: None, marks: Vec::new(), counters: Vec::new(), zoom: None, ops: Vec::new() }
    }

    /// The last non-transparent blit at the point. When no owner table is allocated, inspect only this pixel's blits
    /// on a click rather than clearing/writing a 32-bit value for every pixel each frame.
    pub fn owner_at(&self, art: &StreetArt, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return 0; }
        if !self.own.is_empty() { return self.own[(y * self.w + x) as usize]; }
        for op in self.ops.iter().rev() {
            let (px, py) = (x - op.x, y - op.y);
            if px >= 0 && py >= 0 && px < op.w && py < op.h {
                if src_pixels(art, op.src).is_some_and(|pix| pix[(py * op.w + px) as usize] != 0) {
                    return op.cur;
                }
            }
        }
        0
    }

    /// Run 79 e / 81 a: draw also zoomed `q` quarters (5 = 1.25x .. 12 = 3x, [`Zoom`]) onto a `size` picture
    /// (the client), palette `pal`; `q` <= 4 turns it off. The upscaled sprites are kept while a zoom stays on.
    pub fn set_zoom(&mut self, q: i32, size: (i32, i32), pal: &[u32; 256]) {
        if q <= 4 {
            self.zoom = None;
            return;
        }
        match &mut self.zoom {
            Some(z) => {
                z.q = q;
                (z.w, z.h) = size;
                z.map.q = q;
            }
            None => self.zoom = Some(Box::new(Zoom::new(q, size, pal))),
        }
    }

    /// Run 81 a: where the next drawing's zoomed picture lies (no zoom: nothing).
    pub fn set_zoom_map(&mut self, g0: (i32, i32), o: (i32, i32)) {
        if let Some(z) = &mut self.zoom {
            z.map = ZoomMap { q: z.q, g0, o };
        }
    }

    /// A 32 x 32 `locations.tyl` piece; the hit rectangle leaves out an empty upper / lower half.
    fn blit_piece(&mut self, pix: &[u8], x: i32, y: i32, src: Src, empty: [bool; 2]) {
        let n = self.rects.len();
        self.blit(pix, 32, 32, x, y, src);
        if let Some(r) = self.rects.get_mut(n) {
            if empty[0] {
                r.2 = r.2.max(y + 16);
            }
            if empty[1] {
                r.4 = r.4.min(y + 16);
            }
            if r.2 >= r.4 {
                self.rects.pop();
            }
        }
    }

    /// A `sw`×`sh` block of indices at (x, y); 0 is transparent. Run 81 a: kept and drawn at the drawing's end
    /// ([`Canvas::flush`], in the same order).
    fn blit(&mut self, pix: &[u8], sw: i32, sh: i32, x: i32, y: i32, src: Src) {
        crate::placeholder_trace::note(pix, sw, sh);
        let anchor = self.anchor.take();
        let (x0, x1) = (x.max(0), (x + sw).min(self.w));
        let (y0, y1) = (y.max(0), (y + sh).min(self.h));
        if x0 >= x1 || y0 >= y1 || pix.len() < (sw * sh) as usize {
            return;
        }
        self.rects.push((self.cur, x0, y0, x1, y1));
        let big = self.zoom.as_mut().map_or(u32::MAX, |z| z.prepare(src, sw, sh));
        self.ops.push(Op { src, x, y, w: sw, h: sh, cur: self.cur, big, anchor });
    }

    fn sprite(&mut self, s: &Sprite, x: i32, y: i32, src: Src) {
        if s.w > 0 && s.h > 0 && s.pixels.len() >= (s.w as usize) * (s.h as usize) {
            self.blit(&s.pixels, s.w.into(), s.h.into(), x, y, src);
        }
    }

    /// Run 81 a: draws the kept blits back to front, the 1x picture with its owners and the zoomed picture, each in
    /// bands of rows on several threads (the same pixels as one blit after the other: every band takes the blits in
    /// their order).
    fn flush(&mut self, art: &StreetArt) {
        let profile = timing_enabled();
        let flush_start = profile.then(std::time::Instant::now);
        // `GOC_STREET_DRAWS`: the port's draw-call list of this frame (docs/ui-parity.md "Street view draw calls")
        self.dump_draws();
        let ops = std::mem::take(&mut self.ops);
        let op_count = ops.len();
        let (w, h) = (self.w as usize, self.h as usize);
        let n = bands_for(self.w * self.h);
        let raster_start = profile.then(std::time::Instant::now);
        // the 1x picture and its owners, rows split alike
        let rows = h.div_ceil(n.max(1)).max(1);
        if self.own.is_empty() {
            // No owner table at zoom-out levels. Same sprite order and transparency, just the
            // palette image; `owner_at` resolves a click by reading the kept ops at one pixel.
            in_bands(&mut self.px, w, h, n, |y0, band| {
                let (by0, by1) = (y0 as i32, (y0 + band.len() / w.max(1)) as i32);
                band.fill(0);
                for op in &ops {
                    let (y0, y1) = (op.y.max(by0), (op.y + op.h).min(by1));
                    if y0 >= y1 { continue; }
                    let (x0, x1) = (op.x.max(0), (op.x + op.w).min(w as i32));
                    let Some(pix) = src_pixels(art, op.src) else { continue };
                    for yy in y0..y1 {
                        let src = &pix[((yy - op.y) * op.w + x0 - op.x) as usize..((yy - op.y) * op.w + x1 - op.x) as usize];
                        let at = (yy - by0) as usize * w;
                        let dst = &mut band[at + x0 as usize..at + x1 as usize];
                        for (d, &c) in dst.iter_mut().zip(src) {
                            if c != 0 { *d = c; }
                        }
                    }
                }
            });
        } else {
        let one = |y0: usize, px: &mut [u8], own: &mut [u32]| {
            let (by0, by1) = (y0 as i32, (y0 + px.len() / w.max(1)) as i32);
            px.fill(0);
            own.fill(0);
            for op in &ops {
                let (y0, y1) = (op.y.max(by0), (op.y + op.h).min(by1));
                if y0 >= y1 {
                    continue;
                }
                let (x0, x1) = (op.x.max(0), (op.x + op.w).min(w as i32));
                let Some(pix) = src_pixels(art, op.src) else { continue };
                for yy in y0..y1 {
                    let s = &pix[((yy - op.y) * op.w + x0 - op.x) as usize..((yy - op.y) * op.w + x1 - op.x) as usize];
                    let at = (yy - by0) as usize * w;
                    let d = &mut px[at + x0 as usize..at + x1 as usize];
                    let o = &mut own[at + x0 as usize..at + x1 as usize];
                    for ((d, o), &c) in d.iter_mut().zip(o.iter_mut()).zip(s) {
                        if c != 0 {
                            *d = c;
                            *o = op.cur;
                        }
                    }
                }
            }
        };
        if n <= 1 || h <= rows {
            one(0, &mut self.px[..w * h], &mut self.own[..w * h]);
        } else {
            std::thread::scope(|sc| {
                let mut parts = self.px[..w * h].chunks_mut(rows * w).zip(self.own[..w * h].chunks_mut(rows * w)).enumerate();
                let first = parts.next();
                for (i, (px, own)) in parts {
                    let one = &one;
                    sc.spawn(move || one(i * rows, px, own));
                }
                if let Some((_, (px, own))) = first {
                    one(0, px, own);
                }
            });
        }
        }
        let raster_ms = raster_start.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
        let zoom_start = profile.then(std::time::Instant::now);
        if let Some(z) = &mut self.zoom {
            z.upscale_pending(art);
            let z = &mut **z;
            let mut px = std::mem::take(&mut z.px);
            let (zw, zh) = (z.w as usize, z.h as usize);
            if px.len() >= zw * zh {
                let zr: &Zoom = z;
                in_bands(&mut px, zw, zh, bands_for(z.w * z.h), |y0, band| zr.draw_band(&ops, y0, band, &mut Vec::new()));
            }
            z.px = px;
        }
        self.ops = ops;
        if !self.own.is_empty() { self.ops.clear(); }
        if let Some(t) = flush_start {
            eprintln!("street-flush {}x{} ops={} raster={:.3}ms zoom={:.3}ms total={:.3}ms",
                self.w, self.h, op_count, raster_ms, zoom_start.unwrap().elapsed().as_secs_f64() * 1e3,
                t.elapsed().as_secs_f64() * 1e3);
        }
    }

    /// `GOC_STREET_DRAWS=<file>`: the drawing's blits, in the order [`Canvas::flush`] draws them (back to front), one
    /// per line `x y w h <source>` ([`Src::tag`]) — the port's side of the street draw audit that
    /// `tools/ui_measure.py --section draws` compares with the original's own calls (docs/ui-parity.md). Appends, so
    /// a run of several frames writes them one after the other; the caller truncates the file first. Nothing is
    /// written without the variable.
    fn dump_draws(&self) {
        let Some(path) = std::env::var_os("GOC_STREET_DRAWS") else { return };
        use std::io::Write;
        let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else {
            eprintln!("GOC_STREET_DRAWS: cannot write {}", path.to_string_lossy());
            return;
        };
        let mut s = String::new();
        for op in &self.ops {
            s.push_str(&format!("{} {} {} {} {}", op.x, op.y, op.w, op.h, op.src.tag()));
            if let Some((ax, ay)) = op.anchor {
                s.push_str(&format!(" anchor {ax} {ay}"));
            }
            s.push('\n');
        }
        let _ = f.write_all(s.as_bytes());
    }
}

/// What the street drawing needs besides the art: the static map tables (built once per session).
pub struct StreetMap {
    pub map: Map,
    pub tiles: TileIndex,
}

impl StreetMap {
    pub fn new(w: &World) -> StreetMap {
        StreetMap { map: Map::from_game(&w.game), tiles: TileIndex::new(w) }
    }
}

/// Settings of the drawing that are not part of the World.
#[derive(Debug, Clone, Copy, Default)]
pub struct DrawOpts {
    /// The player's gang number (gang `+0xF8` of game `+0x210`): its hoods get the own-gang marker, other gangs'
    /// hoods only when they were seen (`+0x5C + gang`).
    pub player_gang: u8,
    /// Game `+0x214..+0x217`: colour per gang number (0x666AB0).
    pub colours: [u8; 4],
    /// Fan, more than four gangs (run 82 aa): the colour of every gang number 0..7 (`None` in a game of up to four
    /// gangs, where [`DrawOpts::colours`] answers as the original).
    pub fan_colours: Option<[u8; 8]>,
    /// Cut-away (game `+0x2534`, key B): buildings are drawn up to the first floor only (game `+0x984` = 0: every
    /// block; else only within [`DrawOpts::rect`]).
    pub cut: bool,
    /// Game `+0x984` ≠ 0 (Remove Buildings off, the game's start value): the cut is limited to the rectangle of the
    /// drawing ([`CutRect`], 0x5C5400 / 0x5C2B20), `None` = `+0x984` = 0.
    pub rect: Option<CutRect>,
}

/// The cut-away rectangle of a drawing (game `+0x2EE8..+0x2F04`, run 66 c, owner play-test 3 P3): `StreetDraw_region`
/// 0x5C5400 takes two screen points on the vertical centre line of the drawn region, A at `+0x2538` % of its
/// height (the main view, `main`; half the height for the person popups' drawings) and B at (100 + `+0x253C`) % of
/// it (below the bottom), as map points (non-flipped: x = (sx + w/2) / 2 − (sy + 0x30 + a), y = (sx + w/2) / 2 +
/// (sy + 0x30 + a); flipped: (sx − w/2) / 2 ∓ (sy − a − 0x90)); 0x5C2B20 stores A's x / y (`+0x2EE8` / `+0x2EEC`)
/// and, for the main view, B's (`+0x2EF0` / `+0x2EF4`) and two rings between them (`+0x2EF8` / `+0x2EFC` = (3 B
/// + A) / 4, `+0x2F00` / `+0x2F04` = halfway from there to B). `+0x2538` / `+0x253C` = 35 / 35 at 640 pixels
/// wide, else 45 / 10 (0x72xxxx, by `DAT_007C0028`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CutRect {
    pub main: bool,
    pub flip: bool,
    /// `+0x2EE8..+0x2F04`.
    pub r: [i32; 8],
}

impl CutRect {
    /// The rectangle of a drawing of `view` (`main`: the street view window, param 9 = 1 of 0x5C5400; the person
    /// popups pass 0) with the percentages `pct` (`+0x2538`, `+0x253C`).
    pub fn of(view: &StreetView, main: bool, pct: (i32, i32)) -> CutRect {
        let (sx, sy, w, h) = (view.sx, view.sy, view.w, view.h);
        let hw = w / 2;
        let a = if main { pct.0 * h / 100 } else { h / 2 };
        let p = h + pct.1 * h / 100;
        let (ta, c, tb) = if !view.flip { (sy + 0x30 + a, (sx + hw) / 2, sy + 0x30 + p) } else { (sy - a - 0x90, (sx - hw) / 2, sy - p - 0x90) };
        let (xa, ya, xb, yb) = (c - ta, c + ta, c - tb, c + tb);
        let mut r = [xa, ya, 0, 0, 0, 0, 0, 0];
        if main {
            let (x1, y1) = ((xb * 3 + xa) >> 2, (yb * 3 + ya) >> 2);
            r = [xa, ya, xb, yb, x1, y1, (x1 + xb) >> 1, (yb + y1) >> 1];
        }
        CutRect { main, flip: view.flip, r }
    }

    /// 0x5C7430's test of tile (x, y)'s block centre ((x − x % 5) · 0x60 + 0xF0, the same for y): `None` = not cut
    /// here, else the ring (0 at A .. 2 near B; always 0 for a popup's drawing).
    pub fn ring(&self, x: i32, y: i32) -> Option<u32> {
        let bx = (x - x % 5) * 0x60 + 0xF0;
        let by = (y - y % 5) * 0x60 + 0xF0;
        let r = &self.r;
        // the flipped view compares the other way round
        let lt = |a: i32, b: i32| if self.flip { b < a } else { a < b };
        if !self.main {
            return (lt(bx, r[0]) && lt(r[1], by)).then_some(0);
        }
        if !((lt(bx, r[0]) || lt(r[1], by)) && (lt(r[2], bx) && lt(by, r[3]))) {
            return None;
        }
        // `((bx < r4) || (u = 0, r5 < by)) && ((bx < r6) || (u = 1, r7 < by))` -> 2
        let mut u = 0;
        if lt(bx, r[4]) || lt(r[5], by) {
            let c2 = if lt(bx, r[6]) {
                true
            } else {
                u = 1;
                lt(r[7], by)
            };
            if c2 {
                u = 2;
            }
        }
        Some(u)
    }
}

/// Draws the street view of `view` into `c` (the canvas is the view's size). Returns the draw items (front to
/// back) with their objects, for [`Canvas::own`].
pub fn draw(c: &mut Canvas, art: &StreetArt, w: &World, sm: &StreetMap, view: &StreetView, opts: &DrawOpts) -> (Vec<Item>, Objects) {
    // STREET_DEBUG counts every object
    draw_with(c, art, w, sm, view, opts, std::env::var_os("STREET_DEBUG").is_some())
}

// The generated driving line runs only 20 map units from a parked
// centre. The kit's bodies are wider, particularly on the diagonal of
// a pass. Ease the drawing towards the open road for the length of the
// parked body. Use the same centre for sorting, shadow, body and marker.
fn passing_offset(heading: u8, parked: u8, dx: i32, dy: i32) -> (i32, i32) {
    if (heading.wrapping_sub(parked).wrapping_add(2) & 15) > 4 {
        return (0, 0);
    }
    let (nx, ny) = match parked {
        0 => (-1, 0),
        4 => (0, -1),
        8 => (1, 0),
        12 => (0, 1),
        _ => return (0, 0),
    };
    let across = dx * nx + dy * ny;
    let along = (dx * ny - dy * nx).abs();
    if !(1..36).contains(&across) || along >= 84 {
        return (0, 0);
    }
    let shift = (36 - across).min(across) * (84 - along).min(48) / 48;
    (shift * nx, shift * ny)
}

fn passing_room(w: &World, objs: &mut Objects) {
    let road = |d: &Drawable| {
        let Thing::Obj(id) = d.thing else { return None };
        if !matches!(d.class, 0xC | 0xD) { return None }
        w.obj(id).data.vehicle().map(|v| v.f_48[7])
    };
    for i in 0..objs.all.len() {
        let d = &objs.all[i];
        if !matches!(road(d), Some(1..)) { continue }
        let mut best = (0, 0);
        for x in d.x - 1..=d.x + 1 {
            for y in d.y - 1..=d.y + 1 {
                let Some(list) = objs.by_tile.get(&(x, y)) else { continue };
                for &j in list {
                    let p = &objs.all[j as usize];
                    if road(p) != Some(0) { continue }
                    let dx = 96 * i32::from(d.x - p.x) + i32::from(d.sub_x) - i32::from(p.sub_x);
                    let dy = 96 * i32::from(d.y - p.y) + i32::from(d.sub_y) - i32::from(p.sub_y);
                    let offset = passing_offset(d.dir, p.dir, dx, dy);
                    if offset.0.abs() + offset.1.abs() > i32::abs(best.0) + i32::abs(best.1) {
                        best = offset;
                    }
                }
            }
        }
        if best == (0, 0) { continue }
        let d = &mut objs.all[i];
        d.sub_x = (i32::from(d.sub_x) + best.0).clamp(0, 95) as u8;
        d.sub_y = (i32::from(d.sub_y) + best.1).clamp(0, 95) as u8;
    }
}

#[test]
fn parked_clearance_on_each_road_and_approach() {
    for (dir, x, y) in [(0u8, -1, 0), (4, 0, -1), (8, 1, 0), (12, 0, 1)] {
        for angle in [-2i8, 0, 2] {
            let heading = dir.wrapping_add_signed(angle) & 15;
            for n in -96i32..=96 {
                let delta = passing_offset(heading, dir, x*20 + y*n, y*20 - x*n);
                if n.abs() <= 36 { assert_eq!(delta, (16*x, 16*y)); }
                if n.abs() >= 84 { assert_eq!(delta, (0, 0)); }
            }
        }
        for other in [4, 8, 12] {
            assert_eq!(passing_offset((dir + other) & 15, dir, x*20, y*20), (0, 0));
        }
        assert_eq!(passing_offset(dir, dir, x*40, y*40), (0, 0));
    }
}

/// [`draw`]; `all_objects`: the drawables of every tile (`objects_by_tile`, as before run 80 e), else only of the
/// tiles `collect` reads (the same pixels, test `street_objects_in_view_draw_the_same`).
fn draw_with(c: &mut Canvas, art: &StreetArt, w: &World, sm: &StreetMap, view: &StreetView, opts: &DrawOpts, all_objects: bool) -> (Vec<Item>, Objects) {
    let profile = timing_enabled();
    // (the pictures are cleared by `flush`, run 81 a)
    c.ops.clear();
    if let Some(z) = &mut c.zoom {
        z.begin();
    }
    c.rects.clear();
    c.marks.clear();
    // 0x5C5400 passes (scroll x, scroll y − 1) and (w >> 5) + 7 columns, (h >> 5) + 5 rows to 0x5C2B20.
    let (sx, sy) = (view.sx, view.sy - 1);
    let (cols, rows) = ((view.w >> 5) + 7, (view.h >> 5) + 5);
    // run 80 e: only the lists of the tiles `collect` reads (the same lists; ~3.4 ms a frame for every tile)
    let t_objects = profile.then(std::time::Instant::now);
    let mut objs = if all_objects {
        objects_by_tile(w, &sm.map)
    } else {
        objects_in_rect(w, (sm.map.tiles_w(), sm.map.tiles_h()), collect_rect(sx, sy, cols, rows, view.flip))
    };
    static GENERATED: std::sync::OnceLock<Vec<Vec<formats::actor_desc::ScriptStep>>> = std::sync::OnceLock::new();
    if art.ground.is_some() && &art.actor.scripts == GENERATED.get_or_init(formats::actor_desc::maneuvers_v2) {
        passing_room(w, &mut objs);
    }
    let objects_ms = t_objects.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
    let t_collect = profile.then(std::time::Instant::now);
    let mut items = collect(w, &sm.tiles, &objs, sx, sy, cols, rows, view.flip);
    if art.ground.is_some() {
        crate::street::ground_order(&mut items, w, &sm.tiles, &art.loc);
    }
    let collect_ms = t_collect.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
    if std::env::var_os("STREET_DEBUG").is_some() {
        let mut k = [0usize; 10];
        for it in &items {
            k[it.kind as usize] += 1;
        }
        let mut cl = std::collections::BTreeMap::new();
        for d in &objs.all {
            *cl.entry(d.class).or_insert(0usize) += 1;
        }
        eprintln!("items by kind {k:?}; objects by class {cl:x?}");
        for it in items.iter().filter(|i| i.kind == ItemKind::Object).take(20) {
            let d = &objs.all[it.obj as usize];
            eprintln!("  {:?} class {:x} pos {},{} sub {},{} look {} anim {} dir {} frame {}", d.thing, d.class, d.x, d.y, d.sub_x, d.sub_y, d.f0c, d.anim, d.dir, d.frame);
        }
    }
    // 0x5C35D0: the offsets inside the 192×96 grid cell of the origin
    let (mut ox, mut oy, mut rows) = ((sx + 96000) % 0xC0, (sy + 96000) % 0x60, rows);
    if view.flip {
        // as the original: 0xC0 for both (StreetDraw_items 0x5C35D0: `oy = 0xC0 - oy` after `% 0x60`; kept)
        ox = 0xC0 - ox;
        oy = 0xC0 - oy;
        rows += 3;
    }
    let g = Geo { ox, oy, cols, rows, flip: view.flip };
    // run 69 d: the markers over heads in the original's (front-to-back) order, which steps the `+0x84` counts
    let mut cur: std::collections::HashMap<sim::world::ObjId, u32> = Default::default();
    let mut order = Vec::new();
    let t_marks = profile.then(std::time::Instant::now);
    let marks: Vec<Vec<u16>> = items
        .iter()
        .map(|it| {
            if matches!(it.kind, ItemKind::Shadow) || matches!(it.thing, Thing::Tile(..)) {
                return Vec::new();
            }
            let Some(d) = objs.all.get(it.obj as usize) else { return Vec::new() };
            let m = marks(art, d, &cur, opts);
            if let Some((id, v)) = m.step {
                if cur.insert(id, v).is_none() {
                    order.push(id);
                }
            }
            m.sprites
        })
        .collect();
    c.counters = order.iter().map(|id| (*id, cur[id])).collect();
    let marks_ms = t_marks.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
    let t_place = profile.then(std::time::Instant::now);
    for (i, it) in items.iter().enumerate().rev() {
        c.cur = i as u32 + 1;
        draw_item(c, art, w, sm, &objs, it, &g, opts, &marks[i]);
    }
    let blit_clip_ms = t_place.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
    if profile {
        eprintln!("street-stage {}x{} items={} objects={} objects={:.3}ms tile_collect_sort={:.3}ms marks={:.3}ms blit_clip={:.3}ms",
            view.w, view.h, items.len(), objs.all.len(), objects_ms, collect_ms, marks_ms, blit_clip_ms);
    }
    c.flush(art);
    (items, objs)
}

/// The grid placement of one frame.
struct Geo {
    ox: i32,
    oy: i32,
    cols: i32,
    rows: i32,
    flip: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_item(c: &mut Canvas, art: &StreetArt, w: &World, sm: &StreetMap, objs: &Objects, it: &Item, g: &Geo, opts: &DrawOpts, marks: &[u16]) {
    match (it.kind, it.thing) {
        (ItemKind::Street | ItemKind::Building, Thing::Tile(x, y)) => draw_tile(c, art, w, sm, x.into(), y.into(), it.col, it.row, g, opts),
        (ItemKind::Overlay, Thing::Tile(x, y)) => {
            // 0x5C35D0 case 7: location list `+0x828`[tile `+6`], first grid, no level offset
            let Some(t) = sm.tiles.get(w, x.into(), y.into()) else { return };
            if let Some(&l) = art.loc.lists[2].get(t.b6 as u8 as usize) {
                let grid = if art.ground.is_some() {
                    rail_grid(y.into(), sm.tiles.h, g.flip)
                } else {
                    usize::from(g.flip)
                };
                draw_location(c, art, l.into(), grid, it.col, it.row, 0, g, Site::tile(x.into(), y.into()));
            }
        }
        _ => {
            let Some(d) = objs.all.get(it.obj as usize) else { return };
            // At scene start both tram facings and even the heading can be zero.
            // Orient the optional body and its shadow from the first straight
            // way-point until Tram08_tick sets the facings. Picture only.
            let mut first;
            let d = if pack_tram_needs_start_facing(art.pack_tram, d) {
                first = *d;
                if let Thing::Obj(id) = d.thing {
                    if let Some(wp) = w.obj(id).data.vehicle().and_then(|v| v.waypoints.first()) {
                        if let Some(pair) = pack_tram_facing(wp.head.f_0a as i8, wp.head.f_0b as i8) {
                            (first.dir, first.dir2) = pair;
                        }
                    }
                }
                &first
            } else if pack_wing_poses(&art.vehicle_variants, d) {
                // The model flaps around a fixed body. Suppress only the extra
                // vertical drift in this draw copy, before either camera projects it.
                first = Drawable { wobble: 0, ..*d };
                &first
            } else {
                d
            };
            if it.kind == ItemKind::Shadow {
                draw_shadow(c, art, sm, d, it, g);
            } else {
                draw_object(c, art, w, sm, d, it, g, marks);
            }
        }
    }
}

/// The way-point facing stand-in is for the optional pack's tram art only. With the install's art (`pack == false`) a
/// tram is drawn from its own facing bytes, so at tick 0, before the first `Tram08_tick` sets them, it shows facing 0
/// exactly as the original does (docs/status/tram-start.md).
fn pack_tram_needs_start_facing(pack: bool, d: &crate::street::Drawable) -> bool {
    pack && d.class == 8 && d.f0c == 7 && d.dir == 0 && d.dir2 == 0
}

fn pack_tram_facing(dx: i8, dy: i8) -> Option<(u8, u8)> {
    let heading = match (dx, dy) {
        (0, -1) => 0,
        (1, 0) => 1,
        (0, 1) => 2,
        (-1, 0) => 3,
        _ => return None,
    };
    Some(sim::tick::tram::facing(heading, 4))
}

/// One location (0x34-byte record of `locations.dat`): grid `grid` (0 normal, 1 flipped view, 2 / 3 building
/// states 1 / 2) placed with its lower edge at screen cell (`col`, `row`), `level` rows (32 px) higher.
/// Column c of the grid holds `n − 1` pieces when c is even, `n` when odd; the pieces of a column are stacked
/// top to bottom (0x5C7430 / 0x5C35D0 case 7).
#[allow(clippy::too_many_arguments)]
fn draw_location(c: &mut Canvas, art: &StreetArt, loc: usize, grid: usize, col: i32, row: i32, level: i32, g: &Geo, site: Site) {
    let Some(l) = art.loc.locations.get(loc) else { return };
    let gr = &l.grids[grid.min(3)];
    // Slot zero shares pieces with intact floors. Furnish only the
    // independent pack's intact cuts, never damage or install layouts.
    let plain_cut = !art.piece_variants.is_empty() && art.loc.lists[..2].iter().any(|ids| {
        ids.first() == Some(&(loc as u16)) || (art.ground.is_none() && ids.contains(&(loc as u16)))
    });
    let variants = if plain_cut { &[][..] } else { &art.piece_variants[..] };
    let ground = art.ground.as_ref().filter(|_| crate::street::Ground::flat(&art.loc, loc));
    let ncols = gr.rows as i32;
    let n = gr.cols as i32;
    let c0 = if col < 0 { -col } else { 0 };
    for k in c0..ncols {
        let sc = col + k;
        if sc >= g.cols {
            break;
        }
        let nk = n - (!k & 1);
        let adj = if col & 1 == 0 { (!k & 1) - 1 } else { 0 };
        let start = row - nk - level - adj;
        let Some(cells) = gr.cells.get(k as usize) else { continue };
        for j in 0..nk {
            let r = start + j;
            if r >= g.rows {
                break;
            }
            if r > -2 {
                if let Some(&p) = cells.get(j as usize) {
                    let p = street_piece(variants, art.shopfronts.as_ref(), p as usize, site);
                    let p = ground.map_or(p, |bank| bank.piece(p, k as usize, j as usize));
                    draw_piece(c, art, p, sc * 32 - g.ox, r * 32 - (sc & 1) * 16 - g.oy);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Site {
    tile: (i32, i32),
    wall: Option<(i32, i32)>,
    /// The shopfront render of the building's ground floor (`crate::shopfront`); `None` = the ordinary choice.
    shop: Option<u16>,
}

impl Site {
    fn tile(x: i32, y: i32) -> Self {
        Self { tile: (x, y), wall: Some((x, y)), shop: None }
    }

    /// Use the actual anchor slot, not its possibly moved position bytes.
    /// The street map has no door table: for the grouped kinds use the
    /// first matching part in the block, independent of the camera.
    /// An illegal business (kind 2 / 4) keeps its own address, never its front's (`+0x56`): the original keeps the
    /// look of the building it replaced (`Building_construct` 0x556110) and gives it back when the business goes
    /// (`Building_remove_destroyed` 0x557AF0), so the pack's choice must not change at either moment.
    fn building(map: &Map, x: i32, y: i32) -> Self {
        let mut address = (x, y);
        if let Some(t) = map.tile(x, y) {
            if let Some((ax, ay)) = t.anchor {
                address = (ax.into(), ay.into());
            } else if matches!(t.kind, 6..=8) {
                let (bx, by) = (x / 5 * 5, y / 5 * 5);
                address = (0..9).map(|i| (bx + 1 + i % 3, by + 1 + i / 3)).find(|&(u, v)| {
                    map.tile(u, v).is_some_and(|p| p.kind == t.kind && p.sub44 == t.sub44)
                }).unwrap_or(address);
            }
        }
        Self { tile: (x, y), wall: Some(address), shop: None }
    }
}

/// Seed from map coordinates, not screen cells: water must not swim when the camera scrolls.
fn pack_piece(variants: &[crate::street::PieceVariants], piece: usize, site: Site) -> usize {
    let Some(group) = variants.get(piece).filter(|v| !v.ids.is_empty()) else { return piece };
    group.ids[pack_choice(group, piece, site)]
}

/// [`pack_piece`], then a shopfront picture of the same choice when the site's building shows a business the pack
/// covers ([`crate::shopfront::ShopFronts::pick`]). Without shopfronts, or without a business, it is [`pack_piece`].
fn street_piece(variants: &[crate::street::PieceVariants], shops: Option<&crate::shopfront::ShopFronts>, piece: usize, site: Site) -> usize {
    if let (Some(s), Some(render)) = (shops, site.shop) {
        let group = variants.get(piece).filter(|v| !v.ids.is_empty());
        let (choice, n) = group.map_or((0, 1), |g| (pack_choice(g, piece, site), g.ids.len()));
        if let Some(p) = s.pick(piece, render, choice, n) {
            return p;
        }
    }
    pack_piece(variants, piece, site)
}

/// The index [`pack_piece`] takes in `group`.
fn pack_choice(group: &crate::street::PieceVariants, piece: usize, site: Site) -> usize {
    let (x, y) = if group.seed == PieceSeed::Building {
        let Some(address) = site.wall else { return 0 };
        address
    } else {
        site.tile
    };
    let n = group.ids.len();
    let mut h = ((x as u32) << 16 | y as u32).wrapping_mul(0x9E37_79B1);
    if group.seed == PieceSeed::Cell { h ^= piece as u32; }
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    let mut choice = (h >> 11) as usize % n;
    // With an even number of complete renders, adjacent tiles always
    // choose different ones. Keep the high bits for less regular runs.
    if group.seed != PieceSeed::Cell && n % 2 == 0 {
        choice = (choice & !1) | ((x ^ y) & 1) as usize;
    }
    choice
}

#[cfg(test)]
pub(super) fn audit_interiors(
    w: &World, index: &TileIndex, loc: &formats::locations::LocationsDat, rendered: Option<&StreetArt>, start: &str,
) {
    use crate::street::PieceVariants;

    // Fresh clones have the generated grids but no Blender pictures.
    // Exercise the same tile selector with the four columns checked by
    // test_make_art_pack. A built pack also checks every actual piece.
    let sample = PieceVariants { ids: vec![0, 1, 2, 3].into(), seed: PieceSeed::Tile };
    let mut counts = [[0usize; 12]; 2];
    let mut blocks = std::collections::BTreeMap::new();
    for y in 0..index.h {
        for x in 0..index.w {
            let Some(t) = index.get(w, x, y) else { continue };
            if !(1..=10).contains(&t.kind) || t.pieces.len() < 2 || t.block_markers != 0
                || loc.locations[t.pieces[0] as usize].whole_building {
                continue;
            }
            *blocks.entry((x / 5, y / 5)).or_insert(0) += 1;
            let site = Site::tile(x, y);
            for (floor, id) in [t.path_e, t.path_10].into_iter().enumerate() {
                let slot = loc.lists[floor][1..].iter().position(|&i| i == id).unwrap();
                let choice = pack_choice(&sample, 0, site);
                if let Some(art) = rendered {
                    for &p in art.loc.locations[id as usize].grids[0].cells.iter().flatten().filter(|&&p| p != 0) {
                        let row = &art.piece_variants[p as usize];
                        assert_eq!(row.ids.len(), 4, "interior {id}, piece {p}");
                        assert_eq!(pack_piece(&art.piece_variants, p as usize, site), row.ids[choice]);
                    }
                }
                counts[floor][slot * 4 + choice] += 1;
            }
        }
    }
    for row in counts {
        let total = row.iter().sum::<usize>();
        eprintln!("{start} interior counts {row:?}");
        assert!(row.iter().all(|&n| n > 0 && n * 6 < total), "{start}: {row:?}");
    }
    if let Some(art) = rendered {
        let (&(bx, by), _) = blocks.iter().max_by_key(|(_, n)| **n).unwrap();
        audit_cut_repaint(w, art, bx * 5 + 2, by * 5 + 2);
    }
}

#[cfg(test)]
fn audit_cut_repaint(w: &World, art: &StreetArt, x: i32, y: i32) {
    let sm = StreetMap::new(w);
    for flip in [false, true] {
        // Move the cut rectangle one pixel across each boundary. Keep
        // the drawing centred separately so even the far edge and tall
        // roofs fit. Reusing the previous frame must match a clean draw.
        let (sx, sy) = StreetView::scroll_for(x * 96 + 48, y * 96 + 48, 800, 960, flip);
        let view = StreetView { sx, sy: sy + if flip { 160 } else { -160 }, w: 800, h: 960, flip };
        let mut canvas = Canvas::new(800, 960);
        let mut seen = Vec::new();
        for delta in -960..=960 {
            let camera = StreetView { sy: sy + delta, ..view };
            let rect = CutRect::of(&camera, true, (45, 10));
            let ring = rect.ring(x, y);
            if seen.last() == Some(&ring) { continue; }
            seen.push(ring);
            for step in [-1, 0] {
                let camera = StreetView { sy: camera.sy + step, ..camera };
                let opts = DrawOpts { cut: true, rect: Some(CutRect::of(&camera, true, (45, 10))), ..Default::default() };
                draw(&mut canvas, art, w, &sm, &view, &opts);
                let mut clean = Canvas::new(800, 960);
                draw(&mut clean, art, w, &sm, &view, &opts);
                assert!(canvas.px == clean.px && canvas.own == clean.own, "repaint {x},{y} flip={flip} delta={delta}");
            }
        }
        let mut expected = [None, Some(0), Some(1), Some(2), None];
        if !flip { expected.reverse(); }
        assert_eq!(seen, expected);
    }
}

/// `Kind8_subtype` 0x6FD860: the kind-8 tile's byte `+0x44` (0 for other tiles).
fn kind8_subtype(w: &World, x: i32, y: i32) -> u8 {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return 0;
    }
    let t = c.blocks.get(((y / 5) * bw + x / 5) as usize).and_then(|b| b.tiles.get(((y % 5) * 5 + x % 5) as usize));
    match t.map(|t| &t.body) {
        Some(formats::save::city::TileBody::Kind8 { b_44, .. }) => *b_44,
        _ => 0,
    }
}

/// The independent line crosses the city along Y. Its two end faces
/// exchange places when the camera turns.
pub(crate) fn rail_grid(y: i32, height: i32, flip: bool) -> usize {
    let row = if flip { height - 1 - y } else { y };
    if row == 0 { 2 } else if row == height - 1 { 3 } else { usize::from(flip) }
}

/// A `locations.tyl` piece: kinds 1 and 4 are drawn (two 32×16 halves; kind 1 keeps a pixel count per half for
/// the coverage cells), others not.
fn draw_piece(c: &mut Canvas, art: &StreetArt, p: usize, x: i32, y: i32) {
    if let Some(t) = art.pieces.get(p) {
        if matches!(t.kind, 1 | 4) {
            // 0x5CC3F0: a half that stores no pixels never becomes the owner of its screen cell
            let empty = |n: u16| t.kind == 1 && n == 0;
            c.blit_piece(&t.pixels, x, y, Src::Piece(p as u32), [empty(t.value), empty(t.extra)]);
        }
    }
}

/// The cut-away of tile (x, y) (0x5C7430 up to its level loop, 0x5C798D): `None` = not cut, else the number of
/// levels drawn and the pieces with the cut's replacement piece (`+0x1A` / `+0x1C`). Run 68 d: equal to the
/// original in the emulator on the owner's Week 3.011 (`tests/street_cut/`, tools/ghidra_scripts/EmuCut.java).
pub fn tile_cut(w: &World, t: &crate::street::TileLook, x: i32, y: i32, opts: &DrawOpts) -> Option<(usize, Vec<u16>)> {
    let n = t.pieces.len();
    let mut pieces: Vec<u16> = t.pieces.to_vec();
    // cut-away (0x5C7430 with game +0x2534 set): `keep` = number of levels drawn; with +0x984 set only inside the
    // drawing's rectangle, where the inner tiles keep the ring's levels plus an offset by their place in the block
    let ring = if opts.cut && t.block_markers == 0 && t.kind != 0 {
        match &opts.rect {
            None => Some(0),
            Some(r) => r.ring(x, y),
        }
    } else {
        None
    };
    let ring = ring?;
    {
        let (bx, by) = (x % 5, y % 5);
        let inner = (1..=3).contains(&bx) && (1..=3).contains(&by);
        let flip = opts.rect.is_some_and(|r| r.flip);
        // the offsets of 0x5C7430's tail (+0x984 set): non-flipped (1, 2) +1, (1, 3) +2, (2, 3) +1; flipped
        // (2, 1) +1, (3, 1) +2, (3, 2) +1
        let off = match (flip, bx, by) {
            (false, 1, 2) | (false, 2, 3) | (true, 2, 1) | (true, 3, 2) => 1,
            (false, 1, 3) | (true, 3, 1) => 2,
            _ => 0,
        };
        let inner_k = if opts.rect.is_some() { ring as usize + off } else { 0 };
        let mut k = if inner { inner_k } else { 1 };
        if n < 2 {
            // 0x5C7430: (kind 0xC or `+6` >= 0, with k) or a kind-8 tile of sub-type 10 (`Kind8_subtype` 0x6FD860,
            // byte `+0x44`) keeps its piece and level
            if ((t.kind == 0xC || t.b6 >= 0) && k != 0) || (t.kind == 8 && kind8_subtype(w, x, y) == 10) {
                k = 1;
            } else if inner {
                k = 1;
                if t.path_10 != 0xFFFF && !pieces.is_empty() {
                    pieces[0] = t.path_10;
                }
            }
        } else {
            if n < k + 2 {
                k = n - 2;
            }
            let alt = if k == 0 { t.path_10 } else { t.path_e };
            if alt != 0xFFFF {
                pieces[k] = alt;
            }
            k += 1;
        }
        Some((k.min(n), pieces))
    }
}

/// A tile's location pieces (0x5C7430; the cut-away of game `+0x2534` / `+0x984` in [`tile_cut`]): level n − 1
/// (the roof) in front down to level 0, each with the special location of its mask bit in front of it.
#[allow(clippy::too_many_arguments)]
fn draw_tile(c: &mut Canvas, art: &StreetArt, w: &World, sm: &StreetMap, x: i32, y: i32, col: i32, row: i32, g: &Geo, opts: &DrawOpts) {
    let Some(t) = sm.tiles.get(w, x, y) else { return };
    let n = t.pieces.len();
    // One-piece pack buildings (the elevated station) still have generated
    // floors in the save. Keep the complete base in both camera cuts without
    // changing the city's random draws or the pieces used by Rooftop View.
    let (keep, pieces, cutting) = if n > 1 && art.loc.locations.get(usize::from(t.pieces[0])).is_some_and(|l| l.whole_building) {
        (1, vec![t.pieces[0]], true)
    } else if let Some((k, p)) = tile_cut(w, &t, x, y, opts) {
        (k, p, true)
    } else {
        (n, t.pieces.to_vec(), false)
    };
    let words = art.loc.words;
    // front to back, as the original draws them; the flag marks the ground floor's own location (level 0)
    let mut list: Vec<(usize, usize, i32, bool)> = Vec::new();
    let mut state_grid = false;
    for level in (0..n).rev() {
        if level >= keep {
            continue;
        }
        let h = i32::from(t.offsets.get(level).copied().unwrap_or(0));
        if t.mask & (1u8.wrapping_shl(level as u32)) != 0 && level < 8 && !(cutting && keep == 1) {
            let special = if level == 0 {
                Some(words[0])
            } else if level + 2 < n {
                Some(words[1])
            } else if n - level == 2 {
                Some(words[2])
            } else {
                None
            };
            if let Some(s) = special {
                list.push((usize::from(s), 0, h, false));
            }
        }
        let mut grid = usize::from(g.flip);
        if level == 0 && (1..=10).contains(&t.kind) && t.bit14 && matches!(t.state, 1 | 2) {
            grid = 1 + usize::from(t.state);
            state_grid = true;
        }
        list.push((usize::from(pieces[level]), grid, h, level == 0));
    }
    if state_grid && !(cutting && keep == 1) {
        // behind the building (0x5C7430, drawn under it): location `+0x812` and, in state 2 (burning), in front of
        // that the tile's type-4 objects with `+0x28` clear (the fire of a map marker, `sim::map_markers`; the tile
        // list is newest first and drawn under, so here oldest first, each over the last)
        draw_location(c, art, usize::from(words[3]), 0, col, row, 0, g, Site::tile(x, y));
        if t.state == 2 {
            for (k, e) in w.map_markers.effects.iter().enumerate() {
                if (i32::from(e.x), i32::from(e.y)) == (x, y) && e.b_28 == 0 {
                    let d = crate::street::effect_drawable(k, e);
                    draw_effect(c, art, sm, &d, col, row, g);
                }
            }
        }
    }
    let site = tile_site(art, w, sm, x, y, &t, state_grid);
    for &(l, grid, h, ground) in list.iter().rev() {
        let site = Site { shop: if ground { site.shop } else { None }, ..site };
        draw_location(c, art, l, grid, col, row, h, g, site);
        // Only the independent lot uses the second pair as raised
        // fences. Older kits repeat the turf in all four views.
        if art.ground.is_some() && (0x38..=0x43).contains(&l) && grid < 2 {
            if let Some(loc) = art.loc.locations.get(l) {
                if loc.grids[grid] != loc.grids[grid + 2] {
                    draw_location(c, art, l, grid + 2, col, row, h, g, site);
                }
            }
        }
    }
}

/// The pack's choice inputs for the locations of tile (x, y) ([`draw_tile`]; `state_grid`: its level 0 is drawn from
/// a damage grid). `shop` is the render of the ground floor; the caller gives it to level 0 only.
#[allow(clippy::too_many_arguments)]
fn tile_site(art: &StreetArt, w: &World, sm: &StreetMap, x: i32, y: i32, t: &crate::street::TileLook, state_grid: bool) -> Site {
    let mut site = Site::tile(x, y);
    if (!art.piece_variants.is_empty() || art.shopfronts.is_some()) && (1..=10).contains(&t.kind) {
        site = Site::building(&sm.map, x, y);
        // The separate damage kit is modelled against the plain walls.
        // Keep even intact cells and the floors above in that same style.
        let damaged = site.wall.is_some_and(|(u, v)| (u, v) != (x, y)
            && sm.tiles.get(w, u, v).is_some_and(|a| matches!(a.state, 1..=3)));
        if state_grid || t.state == 3 || damaged {
            site.wall = None;
        }
    }
    // The business the building shows picks its ground floor; damaged and burning stacks keep the plain kit.
    if let (Some(s), Some(address)) = (&art.shopfronts, site.wall) {
        if t.state == 0 {
            site.shop = s.render_at(w, t.kind, address);
        }
    }
    site
}

/// A type-4 object (0x5C8F80): frame `+0xF` of the `Damage.dat` overlay bank `+0xC` (game `+0x7F0`), x = anchor +
/// `+0x18` + sprite x − frame w / 2, y = anchor − `+0x1C` + (h − frame h) + sprite y, drawn with `Sprite_draw_under`
/// 0x5CC720, which takes y as the bottom row (its top = y − h, `local_5c`; run 34 X code-read), so the sprite's top
/// is anchor − `+0x1C` + sprite y − frame h: what `put` draws.
fn draw_effect(c: &mut Canvas, art: &StreetArt, sm: &StreetMap, d: &Drawable, col: i32, row: i32, g: &Geo) {
    let (ax, ay) = anchor(sm, d, col, row, g, true);
    if let Some(s) = art.damage.get(usize::from(d.f0c)).and_then(|b| b.get(usize::from(d.frame))) {
        put(c, s, Src::Damage(d.f0c, d.frame.into()), ax + d.off.0, ay - d.off.1);
    }
}

/// The anchor (feet) of an object in screen pixels, 0x5C8F80 (unflipped).
fn anchor(sm: &StreetMap, d: &Drawable, col: i32, row: i32, g: &Geo, body: bool) -> (i32, i32) {
    let (sx, sy) = (i32::from(d.sub_x as i8), i32::from(d.sub_y as i8));
    if g.flip {
        let mut x = col * 32 - sy + (0xC0 - sx);
        let mut y = (row + 2) * 32 + ((sx - sy) >> 1);
        match d.class {
            1 => {
                x += 0x16;
                y -= 0x60;
            }
            2..=4 => y += if d.f0c == 0x1F { -0x57 } else { -0x67 },
            5 if body => y -= 0x69 + i32::from(d.height),
            8 if body => y -= 0x4A,
            9 if body => y += -0x4B - (d.f54 & 1) as i32 - 0x7B,
            0xA if body => y += -0x48 - (d.f54 & 1) as i32 - 0x7B,
            0xC | 0xD if body => y -= 0x4F,
            _ => y -= 0x48,
        }
        y -= 16 * ((i32::from(d.x) + i32::from(d.y)) & 1);
        if d.class >= 0x10 && d.class <= 0x24 && !on_pavement(sm, d) {
            y += 3;
        }
        // birds (class 6): down by the wobble `+0x1C` (0x5C8F80, both flips; not their shadows)
        if d.class == 6 && body {
            y += d.wobble;
        }
        return (x - g.ox, y - g.oy);
    }
    let mut x = col * 32 + sx + sy;
    let mut y = (row - 2) * 32 + ((sy - sx) >> 1);
    match d.class {
        1 => {
            y += 0x20;
            x += 0x16;
        }
        2..=4 => y += if d.f0c == 0x1F { 0x2D } else { 0x19 },
        // class 5 (projectiles): minus the height `+0x1E` (0x5C9135, both flips)
        5 if body => y += 5 - i32::from(d.height),
        8 if body => y += 0x34,
        // trains / carriages: + (`+0x54` & 1), flipped − (0x5C9199 / 0x5C91E4): the flicker bit of
        // `sim::tick::spark_flicker` shakes them by a pixel
        9 if body => y += 0x32 + (d.f54 & 1) as i32 - 0x7B,
        0xA if body => y += 0x38 + (d.f54 & 1) as i32 - 0x7B,
        0xC | 0xD if body => y += 0x2F,
        _ => y += 0x35,
    }
    y -= 16 * ((i32::from(d.x) + i32::from(d.y)) & 1);
    if d.class >= 0x10 && d.class <= 0x24 && !on_pavement(sm, d) {
        y += 3;
    }
    if d.class == 6 && body {
        y += d.wobble;
    }
    (x - g.ox, y - g.oy)
}

/// The facing used for drawing: `+0x0E`, in the flipped view `+0x10`.
fn facing(d: &Drawable, g: &Geo) -> usize {
    usize::from(if g.flip { d.dir2 } else { d.dir })
}

fn on_pavement(sm: &StreetMap, d: &Drawable) -> bool {
    sm.map.on_pavement(sim::behaviour::Pos { x: d.x, y: d.y, sx: d.sub_x as i8, sy: d.sub_y as i8 })
}

/// A sprite placed with its frame's bottom centre at the anchor (0x5CBB00).
fn put(c: &mut Canvas, s: &Sprite, src: Src, ax: i32, ay: i32) {
    let fw = if s.frame_w != 0 { s.frame_w } else { s.w };
    let x = ax + i32::from(s.x) - (i32::from(fw) >> 1);
    let y = ay + i32::from(s.y) - i32::from(s.frame_h);
    c.anchor = Some((ax, ay));
    c.sprite(s, x, y, src);
}

/// The first sprite of animation `anim`, direction `dir`, frame `frame` of vehicle-sprite type `ty`.
fn veh_frame(art: &StreetArt, ty: usize, anim: usize, dir: usize, frame: usize) -> Option<&[u16]> {
    let f = art.actor.vehicles.types.get(ty)?.anims.get(anim)?.dirs.get(dir)?.get(frame)?;
    Some(&f.sprites)
}

fn draw_shadow(c: &mut Canvas, art: &StreetArt, sm: &StreetMap, d: &Drawable, it: &Item, g: &Geo) {
    if d.class < 0x10 {
        // the first sprite of animation 1 of the object's sprite type (types with one animation have none)
        let Some(t) = art.actor.vehicles.types.get(usize::from(d.f0c)) else { return };
        if t.anims.len() > 1 && d.class != 5 {
            if let Some(&i) = veh_frame(art, usize::from(d.f0c), 1, facing(d, g), 0).and_then(|f| f.first()) {
                if let Some(s) = art.veh.sprites.get(usize::from(i)) {
                    let (x, y) = anchor(sm, d, it.col, it.row, g, false);
                    put(c, s, Src::Veh(i.into()), x, y);
                }
            }
        }
    } else {
        let (x, y) = anchor(sm, d, it.col, it.row, g, false);
        put(c, &art.shadow, Src::Shadow, x, y);
    }
}

/// A long idle act can restart LOOK many times without moving. Use a
/// power of two so its sweep continues across the actor clock's byte wrap.
pub(crate) const IDLE_SWEEP: usize = 64;

fn repeated_glance(goal: Option<(u8, u32, u32)>) -> bool {
    // Stop, watch and idle acts can all restart LOOK at the same spot.
    matches!(goal, Some((1 | 12 | 14, ..)))
}

#[test]
fn stationary_glances_use_the_actor_clock() {
    for kind in 0..=15 {
        assert_eq!(repeated_glance(Some((kind, 0, 0))), [1, 12, 14].contains(&kind));
    }
    assert!(!repeated_glance(None));
    let pictures = (0..=255).map(|tick| {
        gesture_picture(sim::behaviour::action::LOOK, None, false, false,
            (tick % IDLE_SWEEP, IDLE_SWEEP)).unwrap()
    }).collect::<Vec<_>>();
    assert_eq!(pictures.windows(2).filter(|w| w[0] != w[1]).count(), 47);
}

/// The four standing pictures turn the head left and right. Play one
/// sweep over a glance. Other actions borrowing this pose hold it
/// still. The simulation frame and the actor's direction stay untouched.
pub(crate) fn standing_picture(action: u8, frame: usize, frames: usize) -> usize {
    if action == sim::behaviour::action::LOOK && frames >= 4 {
        (4 * frame / frames).min(3)
    } else {
        0
    }
}

/// Picture choices for the optional pack, not animation IDs. All procedural-v1 animations
/// share one layer sequence, and body_reroll shifts looks left by two (so look % 4
/// alone would keep picking the suit). Select a representative slot without changing the look.
/// A pack with several variant rounds per pose block adds a stable choice of round, [`pack_round`].
fn pack_pose(class: u8, female: bool, action: u8, shooting: bool, flat: bool, (frame, frames): (usize, usize), round: usize, rounds: usize, running: bool) -> (usize, usize, usize) {
    use sim::behaviour::action;
    let look = match class {
        0x11 | 0x12 => 1,
        0x1A..=0x1F => 0,
        _ if female => 3,
        _ => 2,
    };
    let (pose, frame) = match action {
        _ if flat || action == 0xD => (3, 3),
        0x17..=0x1A | 0x1C..=0x1F => (3, fall_picture(frame)),
        action::RUN | action::FLEE if running => (4, frame),
        action::WALK | action::RUN | action::FLEE => (0, frame),
        action::USE if shooting => (2, frame),
        8 if shooting => (2, 0),
        _ => (1, standing_picture(action, frame, frames)),
    };
    let size = crate::street::PEOPLE_POSE_SIZE;
    (look, (pose * rounds + round % rounds.max(1)) * size, frame)
}

/// The body set (`+0x58`, the row of the actions table) of a person: 1 rifle, 2 shotgun, 3 violin case and tommy gun,
/// 12 on fire (docs/formats/tables.md).
fn body_set(w: &World, d: &Drawable) -> Option<u8> {
    match d.thing {
        Thing::Obj(id) => w.obj(id).data.civilian().map(|c| c.base.f_58),
        _ => None,
    }
}

/// Body set 12 is the burning one.
fn burning(w: &World, d: &Drawable) -> bool {
    body_set(w, d) == Some(0xC)
}

/// The actions drawn from the lying block: going down to the ground, rising from it, jerking on it.
fn lies(action: u8) -> bool {
    matches!(action, 0x12 | 0x13 | 0x16 | 0x30)
}

/// The five pose blocks after the outline in a pack that has them (`people-poses.txt`).
const BURN: usize = 10;
const BURN_FALL: usize = 11;
const KNEEL: usize = 12;
const LIE: usize = 13;
const SIT: usize = 14;

/// Block and picture for the actions the first ten blocks have no pose for: a burning person running and falling,
/// going down on one knee, lying and getting up, and squatting. The pictures of a block are stages (kneel: bending,
/// half down, on one knee, crouched low; lie: on hands and knees, on the elbows, flat, head raised; sit: squatting on
/// the heels, leaning forwards, half risen, nearly up). Squatting is crouching, and taking a long gun out of its case
/// (`GET_OUT`, body sets 1 to 3; with a pistol the original stands). Each stage is held for its share of the
/// original animation (`frame` of `frames`). None leaves the action to [`pack_pose`]. Action numbers are the columns
/// of the actions table (docs/formats/tables.md); how long a pose holds within an action is TODO(verify).
fn act_picture(action: u8, body: Option<u8>, flat: bool, frame: usize, frames: usize) -> Option<(usize, usize)> {
    use sim::behaviour::action::{FLEE, GET_OUT, RUN};
    let burning = body == Some(0xC);
    let staged = |stages: &[(usize, usize)]| {
        let n = stages.len();
        Some(stages[(frame * n / frames.max(1)).min(n - 1)])
    };
    match action {
        // running, fleeing, or the police run; a burning body set has these and its own fall
        // one stride of the four pictures over the whole animation, like the pack's own run
        RUN | FLEE | 0x32 if burning => Some((BURN, frame * 4 / frames.max(1) % 4)),
        _ if burning && flat => Some((BURN_FALL, 3)),
        0x17 if burning => Some((BURN_FALL, fall_picture(frame))),
        _ if flat => None,
        GET_OUT if matches!(body, Some(1..=3)) => staged(&[(SIT, 2), (SIT, 0), (SIT, 0), (SIT, 1), (SIT, 3)]),
        // going down onto the knees
        0x11 | 0x14 => staged(&[(KNEEL, 0), (KNEEL, 1), (KNEEL, 2)]),
        // from the knees down onto the ground
        0x12 => staged(&[(LIE, 0), (LIE, 1), (LIE, 2)]),
        // rising from the ground to the feet
        0x13 => staged(&[(LIE, 3), (LIE, 1), (LIE, 0), (KNEEL, 1), (KNEEL, 0)]),
        // struck while on the knees
        0x15 => staged(&[(KNEEL, 2), (KNEEL, 3)]),
        // jerking on the ground: the head comes up and goes down
        0x16 => Some((LIE, 2 + frame % 2)),
        // squatting down, holding the squat, rising from it
        0x21 => staged(&[(SIT, 2), (SIT, 0)]),
        0x22 => Some((SIT, 0)),
        0x23 => staged(&[(SIT, 0), (SIT, 1), (SIT, 2), (SIT, 3)]),
        // resting on one knee
        0x2D => Some((KNEEL, 2)),
        // from the ground up onto one knee
        0x30 => staged(&[(LIE, 2), (LIE, 1), (LIE, 0), (KNEEL, 2)]),
        _ => None,
    }
}

// The independent kit appends a twelve-picture strip for each gesture.
// Keep the bank order and the selector together.
const GESTURES: &[&str] = &[
    "smoke", "scan", "draw", "reach", "guard", "swing", "throw", "kick",
    "finish", "jab", "hook", "point", "right", "left", "drag", "pursuit",
    "unpack", "fire", "blazing", "collapse", "lower", "prone", "squat",
];

pub(crate) fn gesture_order() -> String {
    let mut order = String::from("walk stand shoot fall run walk1 walk2 run1 run2 outline burn burnfall kneel lie sit");
    for name in GESTURES {
        for part in 0..3 {
            order.push_str(&format!(" {name}{part}"));
        }
    }
    order
}

// The gesture bank uses the street fire palette. Keep this in the same
// blit stream as the body so zoom and foreground occlusion apply to both.
const FLASH: [u8; 25] = [
    0, 0, 253, 0, 0,
    0, 254, 255, 254, 0,
    253, 255, 255, 255, 253,
    0, 254, 255, 254, 0,
    0, 0, 253, 0, 0,
];
// Barrel ends in the kit's second fire picture, relative to bottom centre.
const MUZZLE: [(i32, i32); 8] = [
    (-4, -51), (-17, -54), (-22, -63), (-16, -71),
    (0, -74), (16, -71), (21, -62), (16, -54),
];

#[test]
fn recoil_and_light_only_on_weapon_reports() {
    for body in 0..=11 {
        for frame in 0..12 {
            for action in [7, 8] {
                let report = action == 7 && sim::patrol::engine::fire_frame(body, action, frame);
                let phase = (usize::from(frame), 12);
                let pose = gesture_picture(action, Some(body), true, false, phase).unwrap();
                assert_eq!(pose.1, usize::from(report));
                assert_eq!(discharge(action, Some(body), true, phase.0), report);
                assert!(!discharge(action, Some(body), false, phase.0));
            }
        }
    }
}

fn discharge(action: u8, body: Option<u8>, shooting: bool, frame: usize) -> bool {
    shooting && action == sim::behaviour::action::USE
        && body.is_some_and(|b| sim::patrol::engine::fire_frame(b, action, frame as u8))
}

fn gesture_picture(action: u8, body: Option<u8>, shooting: bool, flat: bool, (frame, frames): (usize, usize)) -> Option<(usize, usize)> {
    use sim::behaviour::action::{FLEE, GET_OUT, LOOK, RUN, SMOKE, USE};
    let f = (frame * 12 / frames.max(1)).min(11);
    let fire = body == Some(12);
    let long = matches!(body, Some(1..=3));
    let (name, picture) = match action {
        RUN | FLEE | 50 if fire => ("blazing", f),
        _ if fire && flat => ("collapse", 11),
        23 if fire => ("collapse", f),
        _ if flat => return None,
        SMOKE => ("smoke", f),
        LOOK => ("scan", f),
        GET_OUT => (if long { "unpack" } else { "draw" }, f),
        // Hold aim between reports. Playing the whole strip pumps the
        // barrel twice even on a single shot.
        USE if shooting => ("fire", usize::from(discharge(action, body, shooting, frame))),
        USE => ("reach", f),
        8 if shooting => ("fire", 0),
        8 => ("guard", f),
        9 => ("swing", f),
        10 => (if long { "unpack" } else { "draw" }, 11 - f),
        11 => ("throw", f),
        12 => ("kick", f),
        14 => ("finish", f),
        15 => ("jab", f),
        16 => ("hook", f),
        17 | 20 => ("lower", f),
        18 => ("prone", f),
        19 if f < 7 => ("prone", 11 - f * 11 / 6),
        19 => ("lower", (11 - f) * 2),
        27 | 32 => return Some((3, 3)),
        33 => ("squat", f),
        34 => ("squat", 11),
        35 => ("squat", 11 - f),
        36 => ("point", f),
        37 => ("point", 11),
        38 => ("point", 11 - f),
        39 => ("right", f),
        40 => ("left", f),
        41 => ("right", 11 - f),
        42 => ("left", 11 - f),
        43 => ("right", 11),
        44 => ("left", 11),
        48 => ("prone", 11 - f),
        49 => ("drag", f),
        50 => ("pursuit", f),
        _ => return act_picture(action, body, flat, frame, frames),
    };
    let index = GESTURES.iter().position(|&n| n == name)?;
    Some((SIT + 1 + index * 3 + picture / 4, picture % 4))
}

/// Whether the original shows the chalk outline instead of the body. The death animation (action 0xD) holds the body
/// for all its frames but the last, which is the outline; `die_slide` reaches that frame in the tick that kills him
/// (life state 2, from 1 while he falls), so everybody dead in that action is the outline. The frame number itself
/// is no test: a pack's own animations have another length. A burnt body keeps its own last frame (it never enters
/// 0xD). Actions 0x2E and 0x2F are the outline alone; nothing is known to set them.
fn chalk_line(action: u8, life: u8) -> bool {
    matches!(action, 0x2E | 0x2F) || (life == 2 && action == 0xD)
}

/// The direction a fall is drawn in. The original has two falls with four drawings each: actions 0x17..0x1A, which end
/// in the even directions of the death action, and 0x1C..0x1F, which end in the odd ones (`fall_facing` turns the
/// person the same way when he is down), so a body never swaps ends. A burning person falls with action 0x17 but
/// has the second fall's drawings. The outline-only actions 0x2E and 0x2F split the same way.
fn fall_direction(action: u8, burning: bool, dir: usize) -> usize {
    match action {
        0x17 if burning => dir | 1,
        0x17..=0x1A | 0x2E => dir & !1,
        0x1C..=0x1F | 0x2F => dir | 1,
        _ => dir,
    }
}

/// The original's falls last ten frames; the pack has four pictures: standing, sinking, tipping over, down. Each is
/// held as long as the original shows that stage, and the last one stays (a pack's own animations are longer).
fn fall_picture(frame: usize) -> usize {
    match frame {
        0..=1 => 0,
        2..=4 => 1,
        5..=7 => 2,
        _ => 3,
    }
}

/// The blood the original lays over and under a person, as (pool size, (wound, picture of the fall)). Its falls (ten
/// frames) come in fours: clean (0x17, 0x1C), a small wound (0x18, 0x1D), a large one (0x19, 0x1E) and one to the head
/// (0x1A, 0x1F). The death action always has the large one, whichever fall came before, and a pool under the body that
/// grows a size every two frames; its last frame is the chalk line, without blood. No other action has any.
fn blood_pictures(action: u8, frame: usize) -> (Option<usize>, Option<(usize, usize)>) {
    match action {
        0xD => (Some((frame / 2).min(3)), Some((1, 3))),
        0x18..=0x1A => (None, Some((usize::from(action - 0x18), fall_picture(frame)))),
        0x1D..=0x1F => (None, Some((usize::from(action - 0x1D), fall_picture(frame)))),
        _ => (None, None),
    }
}

/// The outline block holds the same picture four times per direction, in the person's own outfit round.
fn outline_picture(round: usize, rounds: usize) -> usize {
    (9 * rounds + round % rounds.max(1)) * crate::street::PEOPLE_POSE_SIZE
}

/// Interleave two extra picture blocks with the first four walk pictures.
/// Preserve the outfit round and the actor's own rate, direction and step tags.
fn walk_picture(round: usize, rounds: usize, frame: usize) -> (usize, usize) {
    cycle_picture([0, 5, 6], round, rounds, frame)
}

/// The same for running: the run block and the two after the walk's, so one stride lasts the run's twelve frames
/// instead of four pictures looping three times (the legs moved three times too fast).
fn run_picture(round: usize, rounds: usize, frame: usize) -> (usize, usize) {
    cycle_picture([4, 7, 8], round, rounds, frame)
}

fn cycle_picture(blocks: [usize; 3], round: usize, rounds: usize, frame: usize) -> (usize, usize) {
    ((blocks[frame % 3] * rounds + round) * crate::street::PEOPLE_POSE_SIZE, frame / 3 % 4)
}

/// Two pedestrians can have the same look. Include the saved actor ID in
/// the choice, never the pose, position, heading, camera or animation frame.
fn pack_round(id: u32, look: u16, class: u8, rounds: usize) -> usize {
    pack_variant(id ^ (u32::from(look) << 16), u16::from(class), rounds.saturating_sub(1))
}

/// Which complete turntable of a vehicle type a pack with `vehicle-variants.tsv` shows for one vehicle: 0 the plain
/// body, 1..=n the further ones. A fixed mix of the object's slot and its sprite type, so a car keeps its paint and
/// body in every direction, tick and camera, and its shadow (shared by all of them) never disagrees. No random
/// numbers, no state.
pub(crate) fn pack_variant(id: u32, ty: u16, count: usize) -> usize {
    let mut h = (id ^ (u32::from(ty) << 24)).wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    ((h >> 11) as usize) % (count + 1)
}

/// In the seven-body saloon bank only the final repaint has a roof sign.
/// Keep the same choice on both maps, including after a passenger gets out.
pub(crate) fn traffic_body(id: u32, ty: u16, count: usize, flags: u32) -> usize {
    let choice = pack_variant(id, ty, count);
    if (ty, count, choice) == (9, 6, 6) && flags & 4 != 0 {
        pack_variant(id, ty, count - 1)
    } else {
        choice
    }
}

#[test]
fn owned_saloons_never_get_the_roof_sign() {
    let mut seen = [false; 7];
    for id in 0..4096 {
        let plain = pack_variant(id, 9, 6);
        seen[plain] = true;
        assert_eq!(traffic_body(id, 9, 6, 0), plain);
        assert!(traffic_body(id, 9, 6, 0xff) < 6);
        for (ty, count) in [(9, 0), (9, 5), (18, 4), (14, 6)] {
            assert_eq!(traffic_body(id, ty, count, 4), pack_variant(id, ty, count));
        }
    }
    assert!(seen.into_iter().all(|v| v));
}

/// Planted objects have no game id. Use the world tile and slot, not camera coordinates.
/// Across a four-crown set, each of the eight neighbouring tiles has a different choice.
fn tree_form(x: i16, y: i16, slot: u16, count: usize) -> usize {
    (i32::from(x) + 2 * i32::from(y) + i32::from(slot)).rem_euclid((count + 1) as i32) as usize
}

/// The installed bank has no extra turntables and keeps its original body wobble.
fn pack_wing_poses(variants: &[(usize, usize)], d: &Drawable) -> bool {
    d.class == 6 && d.f0c == 20 && variants.get(20).is_some_and(|&(count, _)| count > 0)
}

/// The body sprite to draw: `sprite` of the plain bank, or the same direction of the vehicle's chosen turntable.
fn vehicle_body(variants: &[(usize, usize)], d: &Drawable, sprite: u16) -> u16 {
    let ty = usize::from(d.f0c);
    let Some(&(count, first)) = variants.get(ty) else { return sprite };
    let dirs = crate::street::VEHICLE_DIRECTIONS;
    let id = match d.thing {
        Thing::Obj(id) => id.0,
        _ => d.f40 as u32,
    };
    // A flock's extra views are wing poses, not vehicle repaints. Use the
    // existing animation frame: followers have no independent game id.
    let k = if pack_wing_poses(variants, d) {
        usize::from(d.frame) % (count + 1)
    } else if let (1, Thing::Sub(x, y, slot)) = (d.class, d.thing) {
        tree_form(x, y, slot, count)
    } else {
        traffic_body(id, d.f0c, count, d.f54)
    };
    if count == 0 || k == 0 || usize::from(sprite) / dirs != ty {
        return sprite;
    }
    (first + (k - 1) * dirs + usize::from(sprite) % dirs) as u16
}

#[allow(clippy::too_many_arguments)]
fn draw_object(c: &mut Canvas, art: &StreetArt, w: &World, sm: &StreetMap, d: &Drawable, it: &Item, g: &Geo, marks: &[u16]) {
    let (ax, ay) = anchor(sm, d, it.col, it.row, g, true);
    // the markers are drawn under the body (after it, front to back) in the original: here first, last to first
    for &s in marks {
        c.marks.push((c.cur - 1, s, ax, ay));
    }
    // they are no part of what a click hits: only the body's pictures get a box in the original
    let hit = c.rects.len();
    for &i in marks.iter().rev() {
        if let Some(s) = art.veh.sprites.get(usize::from(i)) {
            put(c, s, Src::Veh(i.into()), ax, ay);
        }
    }
    c.rects.truncate(hit);
    if d.class == 4 {
        // the map markers' effects on a street tile (`objects_by_tile`, `tile_items`)
        draw_effect(c, art, sm, d, it.col, it.row, g);
        return;
    }
    if d.class < 0xF {
        // vehicles and street furniture: the frame's sprites (drawn last to first under = first to last here)
        // TODO: the door / light parts (0x6151F0) and the passengers of cars and trucks (0x618D60)
        if let Some(f) = veh_frame(art, usize::from(d.f0c), usize::from(d.f11), facing(d, g), usize::from(d.frame)) {
            for &i in f {
                let i = vehicle_body(&art.vehicle_variants, d, i);
                if let Some(s) = art.veh.sprites.get(usize::from(i)) {
                    put(c, s, Src::Veh(i.into()), ax, ay);
                }
            }
        }
        return;
    }
    // people: animation `+0x59`, direction `+0x0E`, frame `+0x0F` (out of range → 0), look `+0x0C`
    if let Some(path) = std::env::var_os("GOC_STREET_PEOPLE") {
        // the audit's per-person line (`tools/render_compare.py`): id `+0x40`, class, position, look, facing, frame, 2nd facing,
        // animation and the anchor, appended; nothing is written without the variable
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} {} {} {} {} {} {} {} {} {} {} {} {}", d.f40, d.class, d.x, d.y, d.sub_x, d.sub_y, d.f0c, d.dir, d.frame, d.dir2, d.anim, ax, ay);
        }
    }
    let p = &art.actor;
    if let Some(a) = p.anims.get(usize::from(d.anim)) {
        let dir = if facing(d, g) < a.dirs.len() { facing(d, g) } else { 0 };
        let dir = if art.posed_people {
            // body set 12 (`+0x58`) is the burning one
            let dir = fall_direction(d.f11, burning(w, d), dir);
            // the lying pictures, like the falls, are drawn in the odd directions only
            if art.acted_people && lies(d.f11) { dir | 1 } else { dir }
        } else {
            dir
        };
        if let Some(frames) = a.dirs.get(dir) {
            let mut blood = (None, None);
            let mut flash = None;
            let fr = if usize::from(d.frame) < frames.len() { usize::from(d.frame) } else { 0 };
            let (look, offset, fr) = if art.posed_people {
                let Thing::Obj(id) = d.thing else { return };
                let female = w.obj(id).data.actor().and_then(|a| sim::new_game::sex_and_group(w.layout, a))
                    .is_some_and(|(sex, _)| sex & 1 != 0);
                // Action 7 is also used for non-shooting goals.
                let shooting = matches!(d.f11, 7 | 8) && matches!(sim::tick::people::head_goal(w, id), Some((3, _, _)));
                let flat = it.kind == ItemKind::Flat;
                let round = pack_round(d.f40 as u32, d.f0c, d.class, art.people_variants);
                // a fall counts the person's own frames, more than some packs' animations have
                let fr = if (0x17..=0x1F).contains(&d.f11) { usize::from(d.frame) } else { fr };
                // Pace repeated glances by the actor's clock, so restarting
                // the short animation never snaps the head back.
                let phase = if d.f11 == sim::behaviour::action::LOOK && frames.len() >= 4
                    && repeated_glance(sim::tick::people::head_goal(w, id)) {
                    let tick = w.obj(id).data.actor().map_or(0, |a| a.tick_counter);
                    (usize::from(tick) % IDLE_SWEEP, IDLE_SWEEP)
                } else {
                    (fr, frames.len())
                };
                let picked = pack_pose(d.class, female, d.f11, shooting, flat, phase, round, art.people_variants, art.running_people);
                let acted = if art.gestures {
                    let body = body_set(w, d);
                    if !flat && discharge(d.f11, body, shooting, phase.0) {
                        flash = MUZZLE.get(dir).copied();
                    }
                    gesture_picture(d.f11, body, shooting, flat, phase)
                } else if art.acted_people {
                    act_picture(d.f11, body_set(w, d), flat, fr, frames.len())
                } else {
                    None
                };
                let chalk = art.outlined_people && chalk_line(d.f11, d.life());
                if let (Some(block), false, false) = (art.blood_block, chalk, burning(w, d)) {
                    let at = |n: usize, picture: usize| (((block + n) * art.people_variants + round) * crate::street::PEOPLE_POSE_SIZE, picture);
                    let (pool, wound) = blood_pictures(d.f11, usize::from(d.frame));
                    blood = (pool.map(|size| at(3, size)), wound.map(|(kind, picture)| at(kind, picture)));
                }
                if chalk {
                    (picked.0, outline_picture(round, art.people_variants), 0)
                } else if let Some((block, picture)) = acted {
                    (picked.0, (block * art.people_variants + round) * crate::street::PEOPLE_POSE_SIZE, picture)
                } else {
                    picked
                }
            } else {
                (usize::from(d.f0c), 0, fr)
            };
            let (size, rounds) = (crate::street::PEOPLE_POSE_SIZE, art.people_variants);
            let (offset, fr) = if art.extended_walk && offset < rounds * size {
                walk_picture(offset / size, rounds, usize::from(d.frame))
            } else if art.extended_run && (4 * rounds * size..5 * rounds * size).contains(&offset) {
                run_picture(offset / size - 4 * rounds, rounds, usize::from(d.frame))
            } else {
                (offset, fr)
            };
            // The pool lies under the body, the wound over it.
            for (offset, fr) in blood.0.into_iter().chain([(offset, fr)]).chain(blood.1) {
                let Some(f) = frames.get(fr) else { continue };
                for &(n, layer) in &f.layers {
                    if let Some(i) = p.sprite_index(look, layer, n, art.people.sprites.len() - offset) {
                        let i = i + offset;
                        put(c, &art.people.sprites[i], Src::People(i as u32), ax, ay);
                    }
                }
            }
            if let Some((dx, dy)) = flash {
                let hit = c.rects.len();
                c.blit(&FLASH, 5, 5, ax + dx - 2, ay + dy - 2, Src::Flash);
                c.rects.truncate(hit);
            }
        }
    }
}

/// The marker sprites of one object item (0x5C8F80 tail) in the original's call order (the first in front), and
/// the `+0x84` value the drawing writes back (the count animation).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    pub sprites: Vec<u16>,
    pub step: Option<(sim::world::ObjId, u32)>,
}

/// The markers over heads (0x5C8F80 tail, vehicle-sprite type 33, direction 0; run 69 d). `cur`: `+0x84` values
/// already stepped by this drawing.
/// - classes 0x13 / 0x14: animation 4, frame 0, first sprite;
/// - hoods 0x1A..0x1F, alive: colour = 5 for a hood for hire (`+0x84` & 0x1F = 0xF), else the gang's colour
///   (0x666AB0). Another gang's hood only when seen by the player's gang (`+0x5C` + gang): animation colour. Own
///   hood: animation colour, or while the count n = `+0x84` bits 12..16 ≠ 0 animation colour + 6 frame n − 1 (and
///   the count steps, [`step_count`]); then animation 10 with the tag bit 0x80, else animation 11 when
///   [`crate::street::order_marker`] (each the first sprite of frame 0);
/// - cars / trucks (0xC / 0xD) with a marker passenger ([`crate::street::first_rider`], no life test): every sprite
///   of the frame, last first: another gang's (seen) animation colour + 12 frame 0; own: animation colour + 16
///   frame n − 1 while n ≠ 0 (stepping the passenger's count), else colour + 12 frame 0.
pub fn marks(art: &StreetArt, d: &Drawable, cur: &std::collections::HashMap<sim::world::ObjId, u32>, opts: &DrawOpts) -> Marks {
    let first = |anim: usize, frame: usize| veh_frame(art, 33, anim, 0, frame).and_then(|f| f.first().copied());
    let all = |anim: usize, frame: usize| -> Vec<u16> {
        veh_frame(art, 33, anim, 0, frame).map(|f| f.iter().rev().copied().collect()).unwrap_or_default()
    };
    // (the colour; `None` = a hood for hire, the original's colour 5)
    let colour = |f84: u32| -> Option<usize> {
        let gang = (f84 & 0x1F) as u8;
        if gang == 0xF {
            None
        } else if let Some(c) = opts.fan_colours {
            Some(usize::from(c.get(usize::from(gang)).copied().unwrap_or(gang)))
        } else {
            Some(usize::from(opts.colours.get(usize::from(gang)).copied().unwrap_or(gang)))
        }
    };
    // the animation of a colour at offset 0 / 6 / 12 / 16 (Fan colour slots 4..7: the appended copies,
    // StreetArt::mark_anim; for hire: 5 + offset as the original)
    let anim = |col: Option<usize>, off: usize| match col {
        None => 5 + off,
        Some(c) if opts.fan_colours.is_some() => art.mark_anim(c, off),
        Some(c) => c + off,
    };
    let seen = |s: &[u8; 4]| s.get(usize::from(opts.player_gang)).copied().unwrap_or(0) != 0;
    let mut m = Marks::default();
    match d.class {
        0xC | 0xD => {
            let Some(r) = d.rider else { return m };
            let f84 = cur.get(&r.id).copied().unwrap_or(r.f84);
            let col = colour(f84);
            let n = ((f84 >> 12) & 0x1F) as usize;
            if (f84 & 0x1F) as u8 != opts.player_gang {
                if seen(&r.seen) {
                    m.sprites = all(anim(col, 12), 0);
                }
            } else if n != 0 {
                m.sprites = all(anim(col, 16), n - 1);
                m.step = Some((r.id, step_count(f84)));
            } else {
                m.sprites = all(anim(col, 12), 0);
            }
        }
        0x13 | 0x14 => m.sprites.extend(first(4, 0)),
        0x1A..=0x1F => {
            if d.life() != 0 {
                return m;
            }
            let id = match d.thing {
                Thing::Obj(id) => Some(id),
                _ => None,
            };
            let f84 = id.and_then(|id| cur.get(&id).copied()).unwrap_or(d.f84);
            let col = colour(f84);
            if (f84 & 0x1F) as u8 != opts.player_gang {
                if seen(&d.seen) {
                    m.sprites.extend(first(anim(col, 0), 0));
                }
                return m;
            }
            let n = ((f84 >> 12) & 0x1F) as usize;
            if n == 0 {
                m.sprites.extend(first(anim(col, 0), 0));
            } else {
                m.sprites.extend(first(anim(col, 6), n - 1));
                m.step = id.map(|id| (id, step_count(f84)));
            }
            if f84 & 0x80 != 0 {
                m.sprites.extend(first(10, 0));
            } else if d.order_mark {
                m.sprites.extend(first(11, 0));
            }
        }
        _ => {}
    }
    m
}

/// One step of the marker count animation (0x5CA884.. for a car's passenger, 0x5CA3xx for a hood; run 69 d): the
/// count n = bits 12..16 runs 1, 2 .. 6, 5 .. 1, 2 ..; bit 17 = rising. Rising: below 6 n + 1, else n = 5 and
/// falling; falling: above 1 n − 1, else n = 2 and rising. It never returns to 0 (only the selection clears it).
pub fn step_count(v: u32) -> u32 {
    let c = v & 0x1F000;
    if v & 0x20000 != 0 {
        if c < 0x6000 {
            (v.wrapping_add(0x1000) ^ v) & 0x1F000 ^ v
        } else {
            (v & 0xFFFE_5FFF | 0x5000) & !0x20000
        }
    } else if c > 0x1000 {
        (v.wrapping_sub(0x1000) ^ v) & 0x1F000 ^ v
    } else {
        v & 0xFFFE_2FFF | 0x22000
    }
}

/// Writes the `+0x84` values a drawing left ([`Canvas::counters`]) back into the world (the original's drawing
/// changes them in place).
pub fn apply_counters(w: &mut World, counters: &[(sim::world::ObjId, u32)]) {
    for &(id, v) in counters {
        if w.removed.contains(&id) {
            continue;
        }
        if let Some(h) = sim::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
            h.flags = v;
        }
    }
}

#[cfg(test)]
mod marker_tests {
    use super::*;
    use crate::street::{StreetArt, StreetView};
    use formats::save::city::TileBody;

    #[test]
    fn pack_run_interleaves_twelve_frames_without_changing_outfits() {
        for r in 0..4 {
            let mut seen = std::collections::HashSet::new();
            for f in 0..12 {
                let (offset, picture) = run_picture(r, 4, f);
                let slot = offset / crate::street::PEOPLE_POSE_SIZE;
                assert_eq!(slot % 4, r);
                assert_eq!(slot / 4, [4, 7, 8][f % 3]);
                assert_eq!(picture, f / 3);
                assert!(seen.insert((offset, picture)));
            }
        }
    }

    #[test]
    fn pack_walk_interleaves_twelve_frames_without_changing_outfits() {
        for r in 0..4 {
            let mut seen = std::collections::HashSet::new();
            for f in 0..12 {
                let (offset, picture) = walk_picture(r, 4, f);
                let slot = offset / crate::street::PEOPLE_POSE_SIZE;
                assert_eq!(slot % 4, r);
                assert_eq!(slot / 4, [0, 5, 6][f % 3]);
                assert!(picture < 4 && seen.insert((offset, picture)));
            }
        }
    }

    #[test]
    fn a_standing_person_only_sweeps_once_per_look() {
        use sim::behaviour::action::{LOOK, SMOKE, STAND};
        for n in [4, 12, 24, IDLE_SWEEP] {
            let pictures = |action| {
                let mut sequence = (0..n).map(|f| standing_picture(action, f, n)).collect::<Vec<_>>();
                sequence.dedup();
                sequence
            };
            assert_eq!(pictures(LOOK), [0, 1, 2, 3]);
            assert_eq!(pictures(SMOKE), [0]);
            assert_eq!(pictures(STAND), [0]);
        }
        assert_eq!(standing_picture(LOOK, 0, 1), 0);
    }

    #[test]
    fn independent_actions_have_pictures_for_every_slot_heading_and_frame() {
        let p = formats::actor_desc::ActorDescription::parse(r#"{"generated":"procedural-v2"}"#).unwrap();
        let blocks = gesture_order().split_whitespace().count();
        for action in 0..=50 {
            assert_eq!(p.anims[action].dirs.len(), 8);
            for body in 0..=12 {
                for shooting in [false, true] {
                    for (dir, frames) in p.anims[action].dirs.iter().enumerate() {
                        for f in 0..frames.len() {
                            let phase = (f, frames.len());
                            let action = action as u8;
                            let (_, offset, picture) = pack_pose(0, false, action, shooting, false, phase, 0, 1, true);
                            let (block, picture) = if chalk_line(action, 0) {
                                (9, 0)
                            } else {
                                gesture_picture(action, Some(body), shooting, false, phase)
                                    .unwrap_or((offset / crate::street::PEOPLE_POSE_SIZE, picture))
                            };
                            let expected = match action {
                                0 => block == 0,
                                1 | 3 if body != 12 => block == 4,
                                2 => block == 1,
                                23 if body == 12 => block > SIT,
                                13 | 23..=32 => block == 3,
                                46 | 47 => block == 9,
                                _ => block >= BURN,
                            };
                            assert!(expected, "action {action}, body {body}, block {block}");
                            if !matches!(block, 0 | 4) {
                                assert!(picture < 4);
                            }
                            assert!(block < blocks);
                            for slot in 0..4 {
                                let (n, layer) = frames[picture % 4].layers[0];
                                let index = p.sprite_index(slot, layer, n, crate::street::PEOPLE_POSE_SIZE).unwrap();
                                assert_eq!(index, slot * 32 + dir * 4 + picture % 4);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pack_pose_uses_the_action_and_holds_the_final_fall() {
        let p = formats::actor_desc::ActorDescription::parse(r#"{"generated":"procedural-v1"}"#).unwrap();
        let index = |class, female, action, shooting, flat| {
            let (look, offset, fr) = pack_pose(class, female, action, shooting, flat, (1, 4), 0, 1, false);
            let (n, layer) = p.anims[0].dirs[7][fr].layers[0];
            offset + p.sprite_index(look, layer, n, crate::street::PEOPLE_POSE_SIZE).unwrap()
        };
        assert_eq!(index(0x1C, false, 0, false, false), 29);
        assert_eq!(index(0x11, false, 2, false, false), 128 + 32 + 28);
        assert_eq!(index(0x10, false, 7, false, false), 128 + 64 + 28);
        assert_eq!(index(0x1C, false, 7, true, false), 256 + 29);
        assert_eq!(index(0x10, true, 0x17, false, false), 508);
        assert_eq!(index(0x10, true, 0xD, false, false), 511);
        assert_eq!(index(0x10, true, 0, false, true), 511);
    }

    #[test]
    fn the_extra_blocks_take_burning_kneeling_lying_and_sitting() {
        use sim::behaviour::action::{GET_OUT, RUN, STAND, WALK};
        let fire = Some(0xC);
        // a burning person runs in flames, falls in flames and smoulders on the ground
        assert_eq!(act_picture(RUN, fire, false, 5, 12), Some((BURN, 1)));
        assert_eq!((0..10).map(|f| act_picture(0x17, fire, false, f, 10).unwrap()).collect::<Vec<_>>(),
                   (0..10).map(|f| (BURN_FALL, fall_picture(f))).collect::<Vec<_>>());
        assert_eq!(act_picture(0xD, fire, true, 0, 1), Some((BURN_FALL, 3)));
        // nobody else changes: walking, standing and the ordinary falls keep their blocks
        for action in [WALK, RUN, STAND, 7, 0xD, 0x17, 0x1C] {
            assert_eq!(act_picture(action, Some(0), false, 0, 4), None);
        }
        assert_eq!(act_picture(0x11, None, true, 0, 4), None);
        // stages go down once and hold, over however many frames the original animation has
        let stages = |action, n| (0..n).map(|f| act_picture(action, Some(0), false, f, n).unwrap()).collect::<Vec<_>>();
        assert_eq!(stages(0x11, 3), [(KNEEL, 0), (KNEEL, 1), (KNEEL, 2)]);
        assert_eq!(stages(0x13, 10).last().copied(), Some((KNEEL, 0)));
        assert_eq!(stages(0x16, 4), [(LIE, 2), (LIE, 3), (LIE, 2), (LIE, 3)]);
        assert_eq!(stages(0x23, 4), [(SIT, 0), (SIT, 1), (SIT, 2), (SIT, 3)]);
        // a long gun comes out of its case squatting; a pistol is drawn standing
        for body in 1..=3 {
            assert_eq!(act_picture(GET_OUT, Some(body), false, 2, 10), Some((SIT, 0)));
        }
        assert_eq!(act_picture(GET_OUT, Some(9), false, 2, 10), None);
        // the lying actions, and only those, turn to the odd directions
        assert!([0x12, 0x13, 0x16, 0x30].into_iter().all(lies));
        assert!(![0, 2, 0x11, 0x14, 0x15, 0x17, 0x22].into_iter().any(lies));
        // a one-frame action never divides by zero
        assert_eq!(act_picture(0x22, None, false, 0, 0), Some((SIT, 0)));
        assert_eq!(act_picture(0x23, None, false, 0, 0), Some((SIT, 0)));
    }

    #[test]
    fn a_laid_body_becomes_its_own_chalk_outline() {
        // still falling, or lying in its blood before he is dead: the body
        for action in [0x17, 0x1A, 0x1C, 0x1F, 0xD] {
            assert!(!chalk_line(action, 1));
        }
        assert!(chalk_line(0xD, 2));
        // a burnt body on the ground stays a body, and so does everyone else
        assert!(!chalk_line(0x17, 2) && !chalk_line(0, 2) && !chalk_line(2, 0));
        assert!(chalk_line(0x2E, 0) && chalk_line(0x2F, 0));
        let size = crate::street::PEOPLE_POSE_SIZE;
        assert_eq!(outline_picture(0, 1), 9 * size);
        for round in 0..12 {
            // the tenth block, in the round the fallen body was drawn from
            let body = pack_pose(0x11, false, 0xD, false, true, (0, 4), round, 12, true).1;
            assert_eq!(outline_picture(round, 12) - body, 6 * 12 * size);
        }
    }

    #[test]
    fn a_fall_ends_the_way_round_the_body_lies() {
        for dir in 0..8usize {
            for action in (0x17..=0x1A).chain(0x1C..=0x1F) {
                let (lies, _) = sim::patrol::engine::fall_facing(dir as u8, action);
                assert_eq!(fall_direction(action, false, dir), usize::from(lies), "action {action:#x} dir {dir}");
            }
            assert_eq!(fall_direction(0x17, true, dir), dir | 1);
            assert_eq!((fall_direction(0x2E, false, dir), fall_direction(0x2F, false, dir)), (dir & !1, dir | 1));
            assert!([0, 1, 2, 7, 0xD].iter().all(|&a| fall_direction(a, false, dir) == dir));
        }
        // the ten frames (twelve in a pack's own animations) go down once and stay down
        assert_eq!((0..12).map(fall_picture).collect::<Vec<_>>(), [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3]);
    }

    #[test]
    fn blood_follows_the_kind_of_fall_and_the_pool_grows_under_the_dead() {
        // clean falls, and everything that is no fall
        for action in (0..=0x32u8).filter(|a| !matches!(a, 0xD | 0x18..=0x1A | 0x1D..=0x1F)) {
            assert_eq!(blood_pictures(action, 5), (None, None), "action {action:#x}");
        }
        for (n, action) in [0x18, 0x19, 0x1A, 0x1D, 0x1E, 0x1F].into_iter().enumerate() {
            for frame in 0..12 {
                assert_eq!(blood_pictures(action, frame), (None, Some((n % 3, fall_picture(frame)))));
            }
        }
        // eight frames, two for each size; longer animations keep the last
        let sizes: Vec<_> = (0..12).map(|frame| blood_pictures(0xD, frame)).collect();
        assert_eq!(sizes.iter().map(|b| b.0.unwrap()).collect::<Vec<_>>(), [0, 0, 1, 1, 2, 2, 3, 3, 3, 3, 3, 3]);
        assert!(sizes.iter().all(|b| b.1 == Some((1, 3))));
    }

    /// A pack with several variant rounds keeps one person in one round, and every pose block holds all rounds.
    #[test]
    fn pack_rounds_are_stable_and_stay_inside_their_pose_block() {
        let size = crate::street::PEOPLE_POSE_SIZE;
        for rounds in [1, 3, 4, 12] {
            let mut seen = std::collections::HashSet::new();
            for id in 0..2000 {
                let look = 4;
                let r = pack_round(id, look, 0x10, rounds);
                assert!(r < rounds);
                assert_eq!(r, pack_round(id, look, 0x10, rounds));
                seen.insert(r);
                for pose_action in [0u8, 7, 0x17, 0xD] {
                    let (slot, offset, _) = pack_pose(0x10, id % 2 == 0, pose_action, false, false, (0, 4), r, rounds, false);
                    assert!(slot < 4 && offset % size == 0);
                    assert!(offset + size <= 4 * rounds * size);
                }
            }
            assert_eq!(seen.len(), rounds);
        }
        // the first round of a one-round pack is the plain pose layout
        assert_eq!(pack_pose(0x10, true, 0, false, false, (2, 4), 0, 1, true), (3, 0, 2));
        // slots by class, as before; the fall pose block sits after all rounds of the others
        assert_eq!(pack_pose(0x1C, false, 0x17, false, false, (1, 4), 2, 4, true), (0, (3 * 4 + 2) * size, 0));
        for action in [sim::behaviour::action::RUN, sim::behaviour::action::FLEE] {
            let pose = |flat, running| pack_pose(0x10, true, action, false, flat, (2, 4), 2, 4, running);
            assert_eq!(pose(false, true), (3, 18 * size, 2));
            assert_eq!(pose(false, false), (3, 2 * size, 2));
            assert_eq!(pose(true, true), (3, 14 * size, 3));
        }
    }

    #[test]
    fn pack_tram_starts_along_the_track_in_both_views() {
        assert_eq!(pack_tram_facing(1, 0), Some((2, 0)));
        assert_eq!(pack_tram_facing(-1, 0), Some((0, 2)));
        assert_eq!(pack_tram_facing(0, 1), Some((3, 1)));
        assert_eq!(pack_tram_facing(0, -1), Some((1, 3)));
        assert_eq!(pack_tram_facing(0, 0), None);
    }

    fn test_tram() -> Drawable {
        Drawable {
            thing: Thing::Tile(0, 0),
            class: 8,
            x: 0,
            y: 0,
            sub_x: 0,
            sub_y: 0,
            f0c: 7,
            dir: 0,
            frame: 0,
            dir2: 0,
            f11: 0,
            anim: 0,
            f24: 0,
            f40: 0,
            f84: 0,
            seen: [1; 4],
            order_mark: false,
            weapon: 0,
            rider: None,
            height: 0,
            f54: 0,
            wobble: 0,
            off: (0, 0),
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            addr: 0,
        }
    }

    /// Install art: a tram with both facings still 0 (tick 0) keeps them; only the pack's art takes the first
    /// way-point's direction. The original draws the facing byte as it is (docs/status/tram-start.md).
    #[test]
    fn install_tram_keeps_its_own_facing_at_tick_0() {
        let tram = test_tram();
        assert!(!pack_tram_needs_start_facing(false, &tram));
        assert!(pack_tram_needs_start_facing(true, &tram));
        // once the tram's tick has set a facing, the pack leaves it alone too
        assert!(!pack_tram_needs_start_facing(true, &crate::street::Drawable { dir: 2, ..tram }));
    }

    #[test]
    fn only_the_pack_flock_flaps_on_a_level_path() {
        let mut variants = [(0, 0); 21];
        let mut bird = Drawable { class: 6, f0c: 20, wobble: 5, ..test_tram() };
        assert!(!pack_wing_poses(&[], &bird));
        assert!(!pack_wing_poses(&variants, &bird));
        variants[20] = (7, 800);
        assert!(pack_wing_poses(&variants, &bird));
        assert!(!pack_wing_poses(&variants, &test_tram()));
        for (frame, index) in [322, 802, 818, 834, 850, 866, 882, 898, 322].into_iter().enumerate() {
            bird.frame = frame as u8;
            assert_eq!(vehicle_body(&variants, &bird, 322), index);
            assert_eq!(vehicle_body(&[], &bird, 322), 322);
        }
    }

    #[test]
    fn pack_water_varies_along_both_axes() {
        let table = [Default::default(), crate::street::PieceVariants { ids: [1, 2, 3].into(), seed: PieceSeed::Cell }];
        for i in 0..32 {
            assert_eq!(pack_piece(&table, 0, Site::tile(i, 0)), 0);
            assert_eq!(pack_piece(&[], 1, Site::tile(0, i)), 1);
        }
        for axis in [(1, 0), (0, 1)] {
            let used: std::collections::BTreeSet<_> = (0..32).map(|i| pack_piece(&table, 1, Site::tile(axis.0 * i, axis.1 * i))).collect();
            assert_eq!(used, [1, 2, 3].into());
        }
    }

    #[test]
    fn pack_tile_variants_keep_cells_together_and_neighbours_distinct() {
        let table = [0, 1].map(|i| crate::street::PieceVariants { ids: [i, i+2, i+4, i+6].into(), seed: PieceSeed::Tile });
        let mut seen = std::collections::BTreeSet::new();
        for x in 0..12 {
            for y in 0..12 {
                let first = pack_piece(&table, 0, Site::tile(x, y));
                seen.insert(first);
                assert_eq!(pack_piece(&table, 1, Site::tile(x, y)), first + 1);
                assert_ne!(pack_piece(&table, 0, Site::tile(x+1, y)), first);
                assert_ne!(pack_piece(&table, 0, Site::tile(x, y+1)), first);
            }
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn pack_walls_follow_the_anchor_not_the_roof_or_camera() {
        let mut map = Map::from_spec("size 1 1\nanchor 2 1 1 1\nown 1 1 3 3");
        let a = Site::building(&map, 1, 1);
        let mut b = Site::building(&map, 2, 1);
        assert_eq!(a.wall, Some((1, 1)));
        assert_eq!(a.wall, b.wall);
        let walls = [0, 1].map(|i| crate::street::PieceVariants {
            ids: (0..48).map(|k| k * 2 + i).collect(), seed: PieceSeed::Building,
        });
        assert_eq!(pack_piece(&walls, 0, a) + 1, pack_piece(&walls, 1, b));
        let roof = [crate::street::PieceVariants { ids: [0, 1, 2, 3].into(), seed: PieceSeed::Tile }];
        assert_ne!(pack_piece(&roof, 0, a), pack_piece(&roof, 0, b));
        b.wall = None;
        assert_eq!(pack_piece(&walls, 1, b), 1);
        for x in 1..=3 {
            map.tile_mut(x, 2).unwrap().kind = 8;
        }
        assert_eq!(Site::building(&map, 3, 2).wall, Some((1, 2)));
        let choices: std::collections::BTreeSet<_> = (0..1024).map(|i| {
            pack_piece(&walls, 0, Site::tile(i % 32, i / 32)) / 2
        }).collect();
        assert_eq!(choices, (0..48).collect());
    }

    #[test]
    fn street_and_park_trees_keep_their_form_when_flipped() {
        for ty in [4, 30, 38, 39, 40] {
            let mut variants = vec![(0, 0); 41];
            variants[ty as usize] = (3, 800);
            let mut tree = Drawable { class: 1, f0c: ty, dir2: 2, ..test_tram() };
            let mut seen = std::collections::BTreeSet::new();
            for x in 0..4 {
                tree.thing = Thing::Sub(x, 1, 0);
                let body = vehicle_body(&variants, &tree, ty * 16);
                seen.insert(body);
                tree.frame += 1;
                assert_eq!(vehicle_body(&variants, &tree, ty * 16 + 2), body + 2);
                assert_eq!(vehicle_body(&[], &tree, ty * 16), ty * 16);
            }
            assert_eq!(seen, [ty * 16, 800, 816, 832].into());
        }
    }

    #[test]
    fn planted_crowns_use_world_tiles_and_slots() {
        assert_eq!(tree_form(8, 9, 1, 0), 0);
        let here = tree_form(8, 9, 1, 3);
        assert_ne!(here, tree_form(8, 9, 2, 3));
        for x in 7..=9 {
            for y in 8..=10 {
                assert_eq!(tree_form(x, y, 1, 3) == here, (x, y) == (8, 9));
            }
        }
    }

    /// A vehicle keeps one body choice for good; every choice of a type is used; no choice lies outside the table.
    #[test]
    fn pack_variants_are_stable_and_all_used() {
        for count in [1, 3, 6] {
            let mut seen = std::collections::HashSet::new();
            for id in 0..3000u32 {
                let k = pack_variant(id, 9, count);
                assert!(k <= count);
                assert_eq!(k, pack_variant(id, 9, count));
                seen.insert(k);
            }
            assert_eq!(seen.len(), count + 1);
        }
        // neighbouring slots and different types do not move in lockstep
        let a: Vec<_> = (0..64).map(|id| pack_variant(id, 9, 6)).collect();
        let b: Vec<_> = (0..64).map(|id| pack_variant(id, 14, 6)).collect();
        assert_ne!(a, b);
        assert!(a.windows(2).any(|w| w[0] != w[1]));
    }

    /// Run 82 aa (Fan, more than four gangs): a hood's marker takes its gang's colour from `fan_colours` (slots 4..7:
    /// the appended copies, `StreetArt::mark_anim`); without them (any game of up to four gangs) as before, also for
    /// the GX9 breakaway gang 4 (no colour byte: animation 4).
    #[test]
    #[cfg(feature = "fan-edition")]
    fn fan_gang_markers() {
        let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
        let Some(art) = g.has_executable().then(|| StreetArt::load(&g).ok()).flatten() else { return };
        let hood = |gang: u32| crate::street::Drawable {
            thing: Thing::Tile(0, 0),
            class: 0x1B,
            x: 0,
            y: 0,
            sub_x: 0,
            sub_y: 0,
            f0c: 0,
            dir: 0,
            frame: 0,
            dir2: 0,
            f11: 0,
            anim: 0,
            f24: 0,
            f40: 0,
            f84: gang,
            seen: [1; 4],
            order_mark: false,
            weapon: 0,
            rider: None,
            height: 0,
            f54: 0,
            wobble: 0,
            off: (0, 0),
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            addr: 0,
        };
        let first = |anim: usize| veh_frame(&art, 33, anim, 0, 0).and_then(|f| f.first().copied()).unwrap();
        let cur = std::collections::HashMap::new();
        let four = DrawOpts { player_gang: 0, colours: [2, 0, 1, 3], ..DrawOpts::default() };
        assert_eq!(marks(&art, &hood(1), &cur, &four).sprites, vec![first(0)]);
        assert_eq!(marks(&art, &hood(4), &cur, &four).sprites, vec![first(4)]);
        assert_eq!(marks(&art, &hood(0xF), &cur, &four).sprites, vec![first(5)]);
        let eight = DrawOpts { fan_colours: Some([2, 0, 1, 3, 4, 5, 6, 7]), ..four };
        assert_eq!(marks(&art, &hood(1), &cur, &eight).sprites, vec![first(0)]);
        assert_eq!(marks(&art, &hood(0xF), &cur, &eight).sprites, vec![first(5)]);
        for gang in 4..8u32 {
            let want = first(art.mark_anim(gang as usize, 0));
            assert_eq!(marks(&art, &hood(gang), &cur, &eight).sprites, vec![want], "gang {gang}");
            assert!(art.veh.sprites[usize::from(want)].pixels.contains(&crate::street::FAN_MARK_INDEX[gang as usize - 4]));
        }
    }

    struct Fx {
        art: StreetArt,
        w: World,
        data: sim::map_markers::MarkerData,
        sm: StreetMap,
    }

    fn setup() -> Option<Fx> {
        let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
        if !g.has_executable() {
            return None;
        }
        let art = StreetArt::load(&g).ok().filter(|a| !a.damage.is_empty())?;
        let tables = formats::tables::Tables::load(&g).unwrap();
        let save = crate::testdata::save(&g, "Week 25.011")?;
        let w = World::from_save(save, tables).after_game_load();
        let d = formats::locations::parse_damage(&g.read("Graphics/Damage.dat").unwrap()).unwrap();
        let data = sim::map_markers::MarkerData::from_damage(&d);
        let sm = StreetMap::new(&w);
        Some(Fx { art, w, data, sm })
    }

    fn render(fx: &Fx, x: i32, y: i32) -> (Canvas, usize) {
        let (vw, vh) = (640, 400);
        let (sx, sy) = StreetView::scroll_for(x * 0x60 + 0x30, y * 0x60 + 0x30, vw, vh, false);
        let view = StreetView { sx, sy, w: vw, h: vh, flip: false };
        let mut c = Canvas::new(vw, vh);
        let (items, objs) = draw(&mut c, &fx.art, &fx.w, &fx.sm, &view, &DrawOpts::default());
        let n4 = items.iter().filter(|it| it.kind == ItemKind::Entity4 && objs.all[it.obj as usize].class == 4).count();
        (c, n4)
    }

    fn ticks(fx: &mut Fx, n: usize) {
        let mut mk = std::mem::take(&mut fx.w.map_markers);
        let mut m = mk.markers.remove(0);
        for _ in 0..n {
            sim::map_markers::marker_tick(&fx.data, &mut mk, &mut m);
        }
        mk.markers.insert(0, m);
        fx.w.map_markers = mk;
    }

    fn tile_mut(w: &mut World, x: usize, y: usize) -> &mut formats::save::city::Tile {
        let bw = w.game.city.blocks_w as usize;
        &mut w.game.city.blocks[(y / 5) * bw + x / 5].tiles[(y % 5) * 5 + x % 5]
    }

    /// Run 34 S: a bomb on a building tile with a street tile to its left (`Week 25.011`; `sim::map_markers`,
    /// emulator-checked in `crates/sim/tests/run34_markers.rs`): after four marker ticks the 29 effects of side 0
    /// (on the street, `+0x28` set, `+0x20` clear) are class-4 draw items (0x71FBC0 kind 1) and change the picture;
    /// side 1 on the building tile is not drawn (the building is not in state 2).
    #[test]
    fn bomb_effects_on_the_street_are_items() {
        let Some(mut fx) = setup() else { return };
        let bw = fx.w.game.city.blocks_w as usize * 5;
        let mut at = None;
        'find: for y in 20..60 {
            for x in 1..bw {
                if x % 5 == 1 && (1..=10).contains(&tile_mut(&mut fx.w, x, y).kind) && tile_mut(&mut fx.w, x - 1, y).kind == 0 {
                    at = Some((x, y));
                    break 'find;
                }
            }
        }
        let (x, y) = at.expect("a building tile beside a street");
        let (before, _) = render(&fx, x as i32, y as i32);
        sim::map_markers::create(&mut fx.w, x as i16, y as i16, 3);
        ticks(&mut fx, 4);
        let (after, n4) = render(&fx, x as i32, y as i32);
        assert_eq!(n4, 29);
        assert_ne!(before.px, after.px);
    }

    /// The fire (state 2) on the building tile (27, 27) is drawn by the tile itself (0x5C7430) only when the tile's
    /// `+0x38` bit 14 is set (with it, the state-2 grid and location `+0x812`), behind the building's pieces and in
    /// front of location `+0x812`; no draw items. Here: after 40 marker ticks its 38 effects, each drawn alone, put
    /// pixels on the canvas. (On (27, 27) the one-level building covers them: the picture does not change.)
    #[test]
    fn fire_effects_are_drawn_by_the_building() {
        let Some(mut fx) = setup() else { return };
        sim::map_markers::create(&mut fx.w, 27, 27, 2);
        if let TileBody::Kind1 { building } = &mut tile_mut(&mut fx.w, 27, 27).body {
            building.bits_38_a = (building.bits_38_a & !7) | 2;
            building.bits_38_c |= 1;
        }
        ticks(&mut fx, 40);
        let (_, n4) = render(&fx, 27, 27);
        assert_eq!((fx.w.map_markers.effects.len(), n4), (38, 0));
        let g = Geo { ox: 0, oy: 0, cols: 40, rows: 40, flip: false };
        for (k, e) in fx.w.map_markers.effects.iter().enumerate() {
            let mut c = Canvas::new(640, 640);
            draw_effect(&mut c, &fx.art, &fx.sm, &crate::street::effect_drawable(k, e), 10, 10, &g);
            // (run 81 a: the blits are drawn at the drawing's end)
            c.flush(&fx.art);
            assert!(c.px.iter().any(|&p| p != 0), "effect {k} draws");
        }
    }

    /// Run 34 X: the damaged-building looks in the street view. A bomb's marker on the destroyed kind-9 business tile (11, 26)
    /// of `Week 25.011` (emulator-checked in `crates/sim/tests/run34_chunk19.rs`): its 16th slow tick (script 1 step
    /// 15, flagged, both sides) runs `sim::damage_looks` twice, which gives the tile its rubble path and puts two
    /// rubble piles (class 3, look 0x1F) on each street neighbour, west (10, 26) and north (11, 25). The street view
    /// draws them from the tiles: they are draw objects of those tiles and change the picture.
    #[test]
    fn bomb_rubble_is_drawn() {
        let Some(mut fx) = setup() else { return };
        let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
        let loc = formats::locations::parse_locations(&g.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let heads = formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
        let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
        let names = formats::names::parse(&formats::pack::unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
        let d = formats::locations::parse_damage(&g.read("Graphics/Damage.dat").unwrap()).unwrap();
        let assets = sim::world::GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_damage(&d);
        fx.w = fx.w.clone().with_assets(assets);
        // (11, 26) is a part of the kind-9 business whose anchor (13, 27) holds the state (slot +0xC8 forwards)
        for (x, y) in [(13, 27), (11, 26)] {
            match &mut tile_mut(&mut fx.w, x, y).body {
                TileBody::Kind9 { building, .. } | TileBody::Kind3 { building, .. } => building.bits_38_a = (building.bits_38_a & !7) | 3,
                _ => panic!("({x}, {y}) is a kind-9 business tile"),
            }
        }
        sim::map_markers::create(&mut fx.w, 11, 26, 3);
        for _ in 0..15 {
            sim::map_markers::tick(&mut fx.w);
        }
        let n = |w: &World, x, y| tile_mut(&mut w.clone(), x, y).base.subs.len();
        let (w0, n0) = (n(&fx.w, 10, 26), n(&fx.w, 11, 25));
        let quiet = fx.w.clone();
        sim::map_markers::tick(&mut fx.w);
        assert_eq!((n(&fx.w, 10, 26) - w0, n(&fx.w, 11, 25) - n0), (2, 2));
        assert_ne!(tile_mut(&mut fx.w, 11, 26).base.path_words, tile_mut(&mut quiet.clone(), 11, 26).base.path_words);
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        let piles = objs.by_tile[&(10, 26)].iter().filter(|&&k| objs.all[k as usize].class == 3 && objs.all[k as usize].f0c == 0x1F).count();
        assert_eq!(piles, 2);
        // run 50 f6: made in play, the piles head their tile's list (`Tile_add_entity` 0x61EEA0), in front of the
        // people already there; after a load they would be at the tail
        let list = &objs.by_tile[&(10, 26)];
        assert!(list[..2].iter().all(|&k| objs.all[k as usize].class == 3 && objs.all[k as usize].f0c == 0x1F), "piles first");
        // the same frame without the piles and the new path: the picture differs (run 68 g: without the marker's
        // effects, whose class-4 items over the building tile (11, 26) now cover the piles in this frame)
        fx.w.map_markers.effects.clear();
        let mut bare = fx.w.clone();
        for (x, y, k) in [(10, 26, 2), (11, 25, 2)] {
            tile_mut(&mut bare, x, y).base.subs.drain(..k);
        }
        let (a, _) = render(&fx, 11, 26);
        let fx2 = Fx { w: bare, ..fx };
        let (b, _) = render(&fx2, 11, 26);
        assert_ne!(a.px, b.px);
    }

    /// The first street tile (kind 0) from row 20 on with at least one drawable object and one sub-object.
    fn busy_street_tile(fx: &Fx) -> (i16, i16) {
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        let bw = fx.w.game.city.blocks_w as i16 * 5;
        (20..80)
            .flat_map(|y| (0..bw).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let list = objs.by_tile.get(&(x, y)).map_or(&[][..], |v| v.as_slice());
                let objects = list.iter().filter(|&&k| matches!(objs.all[k as usize].thing, Thing::Obj(_))).count();
                tile_mut(&mut fx.w.clone(), x as usize, y as usize).kind == 0 && objects >= 1 && objects < list.len()
            })
            .expect("a street tile with people and furniture")
    }

    /// Run 34 AC: a tile's draw objects come in the order of the original's one list `+0x20` (head first, the order
    /// `StreetDraw_tile_items` 0x5C2C30 makes the items in): the entities of `World::tile_people` (head first), then
    /// the tile's sub-objects in `TileBase::subs` order (they were read with the city, before the entities joined).
    #[test]
    fn tile_objects_in_list_order() {
        let Some(fx) = setup() else { return };
        let (x, y) = busy_street_tile(&fx);
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        let got: Vec<Thing> = objs.by_tile[&(x, y)].iter().map(|&k| objs.all[k as usize].thing).collect();
        let people: Vec<Thing> = fx.w.tile_people.at(x, y).iter().map(|&id| Thing::Obj(id)).filter(|t| got.contains(t)).collect();
        let subs = tile_mut(&mut fx.w.clone(), x as usize, y as usize).base.subs.len();
        let mut want = people;
        want.extend((0..subs).map(|j| Thing::Sub(x, y, j as u16)));
        assert_eq!(got, want);
    }

    /// Run 34 AC: a bullet-impact puff (`sim::puffs`, type 7, sprite type 0x20) is drawn by the street view as the
    /// original does: `Tile_impact_puff` 0x6201F0 puts it at the head of its tile's list `+0x20` and 0x5C2C30 makes a
    /// shadow item (0x71FEE0) and an object item (0x71FBC0, kind 0) for it; it changes the picture. A person who
    /// joins the tile later is in front of it in the list.
    #[test]
    fn puffs_are_drawn_from_the_tile_lists() {
        let Some(mut fx) = setup() else { return };
        let (x, y) = busy_street_tile(&fx);
        let (before, _) = render(&fx, i32::from(x), i32::from(y));
        let p = sim::combat::impact_puff((0x30, 0x30), &mut fx.w.rng);
        sim::puffs::add(&mut fx.w, x, y, p);
        let puff = Thing::Sub(x, y, 0x4000);
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        assert_eq!(objs.all[objs.by_tile[&(x, y)][0] as usize].thing, puff, "the puff heads its tile's list");
        let (vw, vh) = (640, 400);
        let (sx, sy) = StreetView::scroll_for(i32::from(x) * 0x60 + 0x30, i32::from(y) * 0x60 + 0x30, vw, vh, false);
        let view = StreetView { sx, sy, w: vw, h: vh, flip: false };
        let mut after = Canvas::new(vw, vh);
        let (items, objs) = draw(&mut after, &fx.art, &fx.w, &fx.sm, &view, &DrawOpts::default());
        let kinds: Vec<ItemKind> = items.iter().filter(|it| it.thing == puff).map(|it| it.kind).collect();
        assert!(kinds.contains(&ItemKind::Shadow) && kinds.contains(&ItemKind::Object) && kinds.len() == 2, "{kinds:?}");
        assert_ne!(before.px, after.px, "the puff changes the picture");
        // its frames: sprite type 0x20, animation = the puff's, frame 0
        let d = objs.all.iter().find(|d| d.thing == puff).unwrap();
        assert_eq!((d.class, d.f0c, d.f11, d.frame), (7, 0x20, p.anim, 0));
        // someone who joins the tile afterwards goes in front of the puff
        let id = *fx.w.tile_people.at(x, y).last().unwrap();
        fx.w.tile_people.leave(id);
        fx.w.tile_people.join(id, x, y);
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        let order: Vec<Thing> = objs.by_tile[&(x, y)].iter().map(|&k| objs.all[k as usize].thing).collect();
        if order.contains(&Thing::Obj(id)) {
            assert_eq!(&order[..2], &[Thing::Obj(id), puff]);
        }
        // a finished puff is gone from the list (slow-half step B2)
        fx.w.game.chunk19.t07[0].f_18 = 1;
        sim::puffs::tick(&mut fx.w, &|_, _, _| 3);
        assert!(fx.w.game.chunk19.t07.is_empty() && fx.w.tile_people.puff_stamp(0).is_none());
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        assert!(!objs.all.iter().any(|d| d.thing == puff));
    }

    /// Run 49 f: the anchor of a projectile (class 5) rises by its height `+0x1E` (0x5C9135, both flips); a train /
    /// carriage (9 / 10) moves by `+0x54` bit 0 (0x5C9199 / 0x5C91E4: down unflipped, up flipped). Shadows
    /// (`body` false) keep the ground anchor.
    #[test]
    fn projectile_height_and_train_shake_move_the_anchor() {
        let Some(fx) = setup() else { return };
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        let base = objs.all[0];
        for flip in [false, true] {
            let g = Geo { ox: 0, oy: 0, cols: 1, rows: 1, flip };
            let at = |d: &Drawable, body: bool| anchor(&fx.sm, d, 3, 4, &g, body).1;
            let p0 = Drawable { class: 5, height: 0, ..base };
            let p7 = Drawable { height: 7, ..p0 };
            assert_eq!(at(&p0, true) - at(&p7, true), 7);
            assert_eq!(at(&p0, false), at(&p7, false));
            for class in [9, 0xA] {
                let t0 = Drawable { class, f54: 0x80, ..base };
                let t1 = Drawable { f54: 0x81, ..t0 };
                assert_eq!(at(&t1, true) - at(&t0, true), if flip { -1 } else { 1 });
            }
        }
    }
    /// Run 50 f5: a killed person on the body list `+0x24` of a street tile (0x5C2C30's second loop: 0x61F250 /
    /// 0x61F270, kind-6 items via 0x71FBC0 flag 1) is drawn without a shadow; before, as a living person of the
    /// tile list `+0x20`, with one. `BODY_PNG=<dir>` writes both frames (before.png / after.png).
    #[test]
    fn killed_person_is_drawn_from_the_body_list() {
        let Some(mut fx) = setup() else { return };
        let mut pick = None;
        for ((x, y), ids) in fx.w.tile_people.tiles() {
            if fx.sm.tiles.get(&fx.w, x.into(), y.into()).map(|t| t.kind) != Some(0) {
                continue;
            }
            if let Some(&id) = ids.iter().find(|&&id| fx.w.obj(id).data.entity().is_some_and(|e| e.kind >= 0xF) && fx.w.obj(id).data.actor().is_some()) {
                pick = Some((id, x, y));
                break;
            }
        }
        let (id, x, y) = pick.expect("a person on a street tile");
        let kinds = |fx: &Fx| -> Vec<ItemKind> {
            let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
            let (sx, sy) = StreetView::scroll_for(i32::from(x) * 0x60 + 0x30, i32::from(y) * 0x60 + 0x30, 640, 400, false);
            let items = collect(&fx.w, &fx.sm.tiles, &objs, sx, sy - 1, (640 >> 5) + 7, (400 >> 5) + 5, false);
            items.iter().filter(|i| i.thing == Thing::Obj(id)).map(|i| i.kind).collect()
        };
        let mut k0 = kinds(&fx);
        k0.sort_by_key(|k| *k as u8);
        assert_eq!(k0, vec![ItemKind::Object, ItemKind::Shadow]);
        let (before, _) = render(&fx, x.into(), y.into());
        fx.w.obj_mut(id).data.actor_mut().unwrap().bits_24b = 2;
        fx.w.lay_body(id, x, y);
        assert_eq!(fx.w.tile_people.bodies_at(x, y), &[id]);
        assert_eq!(kinds(&fx), vec![ItemKind::Flat]);
        let (after, _) = render(&fx, x.into(), y.into());
        assert_ne!(before.px, after.px, "the shadow goes");
        if let Some(dir) = std::env::var_os("BODY_PNG") {
            let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
            let pal = crate::gfx::Art::load(&g).unwrap().rgb;
            for (name, c) in [("before.png", &before), ("after.png", &after)] {
                let rgb: Vec<u32> = c.px.iter().map(|&p| pal[p as usize]).collect();
                std::fs::write(std::path::Path::new(&dir).join(name), platform::png::encode(&rgb, 640, 400)).unwrap();
            }
        }
    }
    /// Run 50 f5: the street view draws only what the tile lists hold; the type-0x0F actors (building controllers,
    /// never attached by `Entity_load` 0x7126D0) are no draw objects, and every other drawable object of the save is
    /// on a list (the creation-order fallback is empty).
    #[test]
    fn only_listed_objects_are_drawn() {
        let Some(fx) = setup() else { return };
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        assert!(objs.all.iter().all(|d| d.class != 0x0F));
        let listed: usize = objs.by_tile.values().map(|v| v.len()).sum::<usize>() + objs.bodies.values().map(|v| v.len()).sum::<usize>();
        assert_eq!(listed, objs.all.len());
    }

    /// Run 68 f: the bird flocks (class 6, the save's "Junction" objects) are drawn from the tile lists as the
    /// original does (EmuCut item lists, `cut_matches_original_emulator`): the leader and each follower get a
    /// shadow item and a kind-9 item; the body hangs lower by the wobble `+0x1C`, the shadow does not; they change
    /// the picture. `BIRD_PNG=<file>` writes the frame.
    #[test]
    fn birds_are_drawn() {
        let Some(mut fx) = setup() else { return };
        let objs = crate::street::objects_by_tile(&fx.w, &fx.sm.map);
        // a flock with a follower over a street tile
        let (lead, fol) = fx
            .w
            .lists
            .junctions
            .iter()
            .find_map(|&id| {
                let l = objs.all.iter().position(|d| d.thing == Thing::Obj(id))?;
                let f = objs.all.iter().position(|d| matches!(d.thing, Thing::Bird(j, _) if j == id))?;
                let street = |d: &Drawable| fx.sm.tiles.get(&fx.w, d.x.into(), d.y.into()).is_some_and(|t| t.kind == 0);
                (street(&objs.all[l]) && street(&objs.all[f])).then_some((l, f))
            })
            .expect("a bird flock with a follower over a street");
        let d = objs.all[lead];
        assert_eq!((d.class, objs.all[fol].class), (6, 6));
        let (x, y) = (i32::from(d.x), i32::from(d.y));
        let (vw, vh) = (640, 400);
        let (sx, sy) = StreetView::scroll_for(x * 0x60 + 0x30, y * 0x60 + 0x30, vw, vh, false);
        let view = StreetView { sx, sy, w: vw, h: vh, flip: false };
        let mut with = Canvas::new(vw, vh);
        let (items, drawn) = draw(&mut with, &fx.art, &fx.w, &fx.sm, &view, &DrawOpts::default());
        for k in [lead, fol] {
            // run 80 e: the draw's own object table holds the view's tiles only (other indices): matched by thing
            let of_k = |it: &&Item| it.obj != u32::MAX && drawn.all[it.obj as usize].thing == objs.all[k].thing;
            let mut kinds: Vec<u8> = items.iter().filter(of_k).map(|it| it.kind as u8).collect();
            kinds.sort();
            assert_eq!(kinds, [ItemKind::Shadow as u8, ItemKind::Marker as u8]);
        }
        // the wobble moves the body only
        let g = Geo { ox: 0, oy: 0, cols: 1, rows: 1, flip: false };
        let w5 = Drawable { wobble: d.wobble + 5, ..d };
        assert_eq!(anchor(&fx.sm, &w5, 3, 4, &g, true).1 - anchor(&fx.sm, &d, 3, 4, &g, true).1, 5);
        assert_eq!(anchor(&fx.sm, &w5, 3, 4, &g, false), anchor(&fx.sm, &d, 3, 4, &g, false));
        if let Some(path) = std::env::var_os("BIRD_PNG") {
            let gd = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
            let pal = crate::gfx::Art::load(&gd).unwrap().rgb;
            let rgb: Vec<u32> = with.px.iter().map(|&p| pal[p as usize]).collect();
            std::fs::write(path, platform::png::encode(&rgb, vw as usize, vh as usize)).unwrap();
        }
        // without the flock
        let Thing::Obj(id) = d.thing else { unreachable!() };
        fx.w.removed.insert(id);
        let mut without = Canvas::new(vw, vh);
        draw(&mut without, &fx.art, &fx.w, &fx.sm, &view, &DrawOpts::default());
        assert_ne!(with.px, without.px, "the birds change the picture");
    }

    /// The marks round a hood are drawn but hit nothing: a click finds the same with and without them.
    #[test]
    fn marks_round_a_person_hit_nothing() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let (Ok(art), Ok(mut s)) = (StreetArt::load(&g), crate::session::Session::new_game(&g, "Scene2.dat")) else { return };
        for _ in 0..2000 {
            s.tick();
        }
        let (w, sm) = (&s.world, StreetMap::new(&s.world));
        let objs = crate::street::objects_by_tile(w, &sm.map);
        let d = objs.all.iter().find(|d| d.class >= 0xF && sim::buildings::building_at(w, d.x, d.y).is_none()).expect("someone on the street");
        let (vw, vh) = (640, 400);
        let (sx, sy) = StreetView::scroll_for(i32::from(d.x) * 0x60 + 0x30, i32::from(d.y) * 0x60 + 0x30, vw, vh, false);
        let view = StreetView { sx, sy, w: vw, h: vh, flip: false };
        let (items, objs) = draw(&mut Canvas::new(vw, vh), &art, w, &sm, &view, &DrawOpts::default());
        let it = items.iter().find(|it| it.kind == ItemKind::Object && it.thing == d.thing).expect("drawn");
        let geo = Geo { ox: (sx + 96000) % 0xC0, oy: (sy - 1 + 96000) % 0x60, cols: (vw >> 5) + 7, rows: (vh >> 5) + 5, flip: false };
        let mark = art.actor.vehicles.types[33].anims[0].dirs[0][0].sprites[0];
        let pictures = |marks: &[u16]| {
            let mut c = Canvas::new(vw, vh);
            c.cur = 1;
            draw_object(&mut c, &art, w, &sm, &objs.all[it.obj as usize], it, &geo, marks);
            (c.ops.len(), c.rects)
        };
        let (bare, marked) = (pictures(&[]), pictures(&[mark]));
        assert!(!bare.1.is_empty() && marked.0 > bare.0, "the person and the mark are drawn");
        assert_eq!(marked.1, bare.1);
    }

    /// Owner play-test 3 P3 (run 66 c): the cut-away rectangle of 0x5C5400 / 0x5C2B20 and 0x5C7430's block test.
    #[test]
    fn cut_rect_and_rings() {
        let v = StreetView { sx: 0, sy: 0, w: 800, h: 600, flip: false };
        // A at 45 % of 600 (270), B at 110 % (660): x = 200 - (0x30 + a), y = 200 + (0x30 + a)
        assert_eq!(CutRect::of(&v, true, (45, 10)).r, [-118, 518, -508, 908, -411, 810, -460, 859]);
        // a popup's drawing: A at half the height, nothing else
        assert_eq!(CutRect::of(&v, false, (45, 10)).r, [-148, 548, 0, 0, 0, 0, 0, 0]);
        let r = CutRect { main: true, flip: false, r: [1000, 1000, 0, 2000, 250, 1750, 125, 1875] };
        // block centres (x - x % 5) * 0x60 + 0xF0
        assert_eq!(r.ring(12, 12), Some(0));
        assert_eq!(r.ring(2, 2), Some(1));
        assert_eq!(r.ring(2, 37), None); // beyond B
        assert_eq!(r.ring(22, 2), None); // behind A
        let r2 = CutRect { r: [5000, 5000, 0, 10000, 4000, 9000, 3000, 9500], ..r };
        assert_eq!(r2.ring(2, 2), Some(2));
        // flipped: the comparisons turn round
        let f = CutRect { main: true, flip: true, r: [1000, 3000, 3000, 0, 2000, 1000, 2500, 500] };
        assert_eq!(f.ring(12, 12), Some(0));
        assert_eq!(f.ring(42, 2), None);
        let p = CutRect { main: false, flip: false, r: [1000, 1000, 0, 0, 0, 0, 0, 0] };
        assert_eq!((p.ring(2, 12), p.ring(12, 2)), (Some(0), None));
    }

    /// The views of the run 68 d emulator check on the owner's play-test save (2026-11-11 Week 3.011, not in git):
    /// the street view client at 800 x 600 (792 x 551, 0x738490) on the headquarters and on tile (40, 40), normal
    /// and flipped, each with the game's start state (B on, Remove Buildings off: `+0x2534` = `+0x984` = 1), with
    /// Remove Buildings (`+0x984` = 0) and with B off; and one person popup's drawing (0x5C5400 param 9 = 0).
    /// Line: sx sy w h flip +0x2534 +0x984 main.
    fn cut_views(s: &crate::session::Session) -> Vec<[i32; 8]> {
        let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
        let hq = (crate::street::map_units(p.x, p.f_4), crate::street::map_units(p.y, p.f_5));
        let mut out = Vec::new();
        for (cx, cy) in [hq, (40 * 0x60 + 0x30, 40 * 0x60 + 0x30)] {
            for flip in [false, true] {
                let mut v = StreetView { sx: 0, sy: 0, w: 792, h: 551, flip };
                v.centre_on(cx, cy, &s.world);
                for (b, r) in [(1, 1), (1, 0), (0, 1)] {
                    out.push([v.sx, v.sy, v.w, v.h, flip as i32, b, r, 1]);
                }
            }
        }
        let mut v = StreetView { sx: 0, sy: 0, w: 300, h: 200, flip: false };
        v.centre_on(hq.0, hq.1, &s.world);
        out.push([v.sx, v.sy, v.w, v.h, 0, 1, 1, 0]);
        out
    }

    /// Run 68 d (owner play-test 3 P3): the cut-away of the original's street view drawing, run in the emulator
    /// (tools/ghidra_scripts/EmuCut.java: 0x5C5400 -> 0x5C2B20 -> 0x5C7430 on the loaded save) for the views of
    /// [`cut_views`]: the rectangle `+0x2EE8..+0x2F04` equals [`CutRect::of`] and every drawn tile's cut (cut or
    /// not, levels kept, the replaced piece) equals [`tile_cut`]. `RUN68D_DUMP=<dir>` writes the emulator's inputs
    /// (the unpacked save and the view spec). Skips without the save or the install.
    #[test]
    fn cut_matches_original_emulator() {
        let save = concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/notes/owner_reports/2026-11-11/Week 3.011");
        let Ok(bytes) = std::fs::read(save) else { return };
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else {
            return;
        };
        let Ok(s) = crate::session::Session::load(&g, save) else { return };
        let views = cut_views(&s);
        if let Some(dir) = std::env::var_os("RUN68D_DUMP") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::write(dir.join("week3.bin"), formats::pack::unpack(&bytes).unwrap()).unwrap();
            let spec: String = views.iter().map(|v| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ") + "\n").collect();
            std::fs::write(dir.join("views.txt"), spec).unwrap();
        }
        let gold = include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/week3.txt"));
        let sm = StreetMap::new(&s.world);
        let objs = crate::street::objects_by_tile(&s.world, &sm.map);
        let (mut vi, mut opts, mut tiles, mut cut) = (usize::MAX, DrawOpts::default(), 0, 0);
        // the tiles 0x5C7430 drew, in the original's order, against the port's draw items (`collect`'s order; `draw`
        // walks them from the end)
        let (mut seen, mut want) = (Vec::new(), Vec::new());
        // run 68 f: with the bird flocks (class 6) on the tile lists the order holds on every view
        let check = |seen: &mut Vec<(i32, i32)>, want: &mut Vec<(i32, i32)>, vi: usize| {
            assert_eq!(seen, want, "view {vi}: tiles drawn");
            seen.clear();
        };
        for l in gold.lines() {
            let f: Vec<i64> = l.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
            match l.split_whitespace().next() {
                Some("view") => {
                    if vi != usize::MAX {
                        check(&mut seen, &mut want, vi);
                    }
                    vi = f[0] as usize;
                    let v = views[vi];
                    let items = crate::street::collect(&s.world, &sm.tiles, &objs, v[0], v[1] - 1, (v[2] >> 5) + 7, (v[3] >> 5) + 5, v[4] != 0);
                    want = items
                        .iter()
                        .filter(|it| matches!(it.kind, crate::street::ItemKind::Building | crate::street::ItemKind::Street))
                        .filter_map(|it| match it.thing {
                            crate::street::Thing::Tile(x, y) => Some((i32::from(x), i32::from(y))),
                            _ => None,
                        })
                        .collect();
                    let view = StreetView { sx: v[0], sy: v[1], w: v[2], h: v[3], flip: v[4] != 0 };
                    assert_eq!(&f[1..9], &v.map(i64::from)[..], "view {vi}: spec");
                    let main = v[7] != 0;
                    opts = DrawOpts { cut: v[5] != 0, rect: (v[6] != 0).then(|| CutRect::of(&view, main, (45, 10))), ..DrawOpts::default() };
                }
                Some("rect") => {
                    let r = CutRect::of(&StreetView { sx: views[vi][0], sy: views[vi][1], w: views[vi][2], h: views[vi][3], flip: views[vi][4] != 0 }, views[vi][7] != 0, (45, 10)).r;
                    let n = if views[vi][7] != 0 { 8 } else { 2 };
                    assert_eq!(&f[..n], &r.map(i64::from)[..n], "view {vi}: rectangle");
                }
                Some("t") => {
                    // t x y cut idx old n pieces... keep: the pieces as drawn, the replaced one (idx -1: none) and
                    // the number of levels drawn (0x5C7430 at 0x5C798D)
                    let (x, y, n) = (f[0] as i32, f[1] as i32, f[5] as usize);
                    let t = sm.tiles.get(&s.world, x, y).unwrap();
                    let emu: Vec<u16> = f[6..6 + n].iter().map(|&p| p as u16).collect();
                    let mut orig = emu.clone();
                    if f[2] != 0 && f[3] >= 0 {
                        orig[f[3] as usize] = f[4] as u16;
                    }
                    assert_eq!(t.pieces, &orig[..], "view {vi} tile {x},{y}: pieces before the cut");
                    let want = (f[2] != 0).then(|| (f[6 + n] as usize, emu));
                    assert_eq!(tile_cut(&s.world, &t, x, y, &opts), want, "view {vi} tile {x},{y}");
                    seen.push((x, y));
                    tiles += 1;
                    cut += usize::from(f[2] != 0);
                }
                _ => {}
            }
        }
        check(&mut seen, &mut want, vi);
        assert!(tiles > 1800 && cut > 200, "{tiles} tiles, {cut} cut");
        // Run 68 f: the whole sorted item list of each view (EmuCut "items:", game `+0x2F14` after the sort) equals
        // `collect`'s: "kind depth tx ty", object items with "o class x y sub x sub y +0xC +0x1C" of their object
        // (the bird flocks' wobble `+0x1C` is compared; the other classes keep other things there).
        let gold = include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/week3_items.txt"));
        let (mut vi, mut k, mut items, mut n, mut birds) = (usize::MAX, 0, Vec::new(), 0, 0);
        for l in gold.lines() {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f[0] == "view" {
                if vi != usize::MAX {
                    assert_eq!(k, items.len(), "view {vi}: item count");
                }
                vi = f[1].parse().unwrap();
                let v = views[vi];
                items = crate::street::collect(&s.world, &sm.tiles, &objs, v[0], v[1] - 1, (v[2] >> 5) + 7, (v[3] >> 5) + 5, v[4] != 0);
                assert_eq!(f[2].parse::<usize>().unwrap(), items.len(), "view {vi}: item count");
                k = 0;
                continue;
            }
            let it = &items[k];
            let num = |i: usize| f[i].parse::<i32>().unwrap();
            assert_eq!(
                (it.kind as i32, it.depth, i32::from(it.tx), i32::from(it.ty)),
                (num(0), num(1), num(2), num(3)),
                "view {vi} item {k}: {l}"
            );
            if f.len() > 4 {
                let d = &objs.all[it.obj as usize];
                let mut got = vec![i32::from(d.class), d.x.into(), d.y.into(), (d.sub_x as i8).into(), (d.sub_y as i8).into(), d.f0c.into()];
                let mut want: Vec<i32> = (5..11).map(num).collect();
                if d.class == 6 {
                    got.push(d.wobble);
                    want.push(num(11));
                    birds += 1;
                }
                assert_eq!(got, want, "view {vi} item {k}: object");
            }
            k += 1;
            n += 1;
        }
        assert_eq!(k, items.len(), "view {vi}: item count");
        assert!(n > 3000 && birds == 24, "{n} items, {birds} bird items");
    }
}

#[cfg(test)]
mod piece_rect_tests {
    use super::{Canvas, Src};

    /// 0x5CC3F0: a half of a map piece that stores no pixels owns no screen cell.
    #[test]
    fn an_empty_half_of_a_piece_claims_nothing() {
        let rects = |empty| {
            let mut c = Canvas::new(64, 64);
            c.blit_piece(&[1; 32 * 32], 8, 8, Src::Piece(0), empty);
            c.rects.iter().map(|r| (r.1, r.2, r.3, r.4)).collect::<Vec<_>>()
        };
        assert_eq!(rects([false, false]), [(8, 8, 40, 40)]);
        assert_eq!(rects([true, false]), [(8, 24, 40, 40)]);
        assert_eq!(rects([false, true]), [(8, 8, 40, 24)]);
        assert!(rects([true, true]).is_empty());
    }
}

#[cfg(test)]
mod count_tests {
    use super::step_count;

    /// Run 69 d: the marker count of 0x5C8F80 (decompile 0x5CA884..0x5CA913): from a fresh selection (n = 1, bit 17
    /// clear) it runs 2 .. 6, 5 .. 1, 2 .., never 0; the other bits stay.
    #[test]
    fn marker_count_cycle() {
        let mut v = 0x1000 | 0x8C;
        let mut seen = Vec::new();
        for _ in 0..12 {
            v = step_count(v);
            seen.push((v >> 12) & 0x1F);
            assert_eq!(v & !0x3F000, 0x8C);
        }
        assert_eq!(seen, [2, 3, 4, 5, 6, 5, 4, 3, 2, 1, 2, 3]);
        // rising at 6 or above: 5, falling (bit 17 cleared)
        assert_eq!(step_count(0x26000), 0x5000);
        assert_eq!(step_count(0x2F000), 0x5000);
    }
}

#[cfg(test)]
mod order_mark_tests {
    use crate::street::order_marker;
    use formats::save::objects::person::{Route, Step, StepArgs};

    fn route(kind: u8, steps: Vec<Step>) -> Route {
        let mut r = Route { head: sim::tick::people::new_order(&mut 0), steps };
        r.head.f_10 = kind;
        r
    }

    fn step(kind: u8, args: StepArgs) -> Step {
        Step { kind, args, f_4: 0 }
    }

    /// Run 69 d: the anim-11 condition (0x5CA29A..0x5CA2E2): order type 0x1E; type 4 with a kind-1 head goal, or a
    /// kind-6 head goal whose own list starts with kind 1.
    #[test]
    fn anim_11_orders() {
        let a = || step(1, StepArgs::A { f_08: 0, f_0a: 0 });
        let f = |steps| step(6, StepArgs::F { bits_18: 0, f_1c: 0, pos: route(0, vec![]).head.pos_14, steps });
        assert!(!order_marker(None));
        assert!(order_marker(Some(&route(0x1E, vec![]))));
        assert!(!order_marker(Some(&route(4, vec![]))));
        assert!(order_marker(Some(&route(4, vec![a()]))));
        assert!(!order_marker(Some(&route(3, vec![a()]))));
        assert!(order_marker(Some(&route(4, vec![f(vec![a()])]))));
        assert!(!order_marker(Some(&route(4, vec![f(vec![])]))));
        assert!(!order_marker(Some(&route(4, vec![step(2, StepArgs::None), a()]))));
    }
}

#[cfg(test)]
mod in_view_tests {
    use super::*;
    use crate::street::{objects_in_rect, StreetArt, StreetView};

    /// Run 80 e: the street view draws only the drawables of the tiles `collect` walks (`objects_in_rect` of
    /// `collect_rect`): the same picture, cell owners, sprite boxes and draw items (each with the same drawable) as
    /// with `objects_by_tile`, on four saves, after 0 / 300 / 600 ticks, at several scroll positions, both facings.
    /// Also every tile's list of `objects_in_rect` (Rooftop window) against the whole build. Run 82 j: also a Fan
    /// Huge new city (80 x 64 blocks, seed 1), whose rectangles past tile 255 read only their own lists and blocks.
    #[test]
    fn street_objects_in_view_draw_the_same() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Some(art) = StreetArt::load(&g).ok().filter(|a| !a.damage.is_empty()) else { return };
        let mut n = 0;
        for save in ["Week 25.011", "Week 26.012", "sadasd.01", "sds.02", "huge"] {
            let s = if save == "huge" {
                if !cfg!(feature = "fan-edition") { continue; }
                crate::session::Session::new_city_sized(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), 1, &[], sim::map_size::MapSize::HUGE)
            } else {
                crate::session::Session::load(&g, save)
            };
            let Ok(mut s) = s else { continue };
            for round in 0..3 {
                if round > 0 {
                    for _ in 0..300 {
                        if s.tick() {
                            break;
                        }
                    }
                }
                let w = &s.world;
                let sm = StreetMap::new(w);
                let (tw, th) = (sm.map.tiles_w(), sm.map.tiles_h());
                assert_eq!(crate::street::city_size(w), (tw, th));
                let full = objects_by_tile(w, &sm.map);
                // the lists of every tile of a rectangle
                let mut rects = vec![(0, 0, tw - 1, th - 1), (-3, -4, 9, 7), (tw - 9, th - 6, tw + 4, th + 3), (17, 11, 44, 33), (30, 30, 30, 30), (tw / 2 - 7, th / 2 - 5, tw / 2 + 8, th / 2 + 6)];
                rects.extend(full.by_tile.keys().chain(full.bodies.keys()).step_by(97).map(|&(x, y)| (i32::from(x) - 2, i32::from(y) - 1, i32::from(x) + 3, i32::from(y) + 2)));
                for r in rects {
                    let part = objects_in_rect(w, (tw, th), r);
                    let inside = |&(x, y): &(i16, i16)| (r.0..=r.2).contains(&i32::from(x)) && (r.1..=r.3).contains(&i32::from(y));
                    for (pm, fm, what) in [(&part.by_tile, &full.by_tile, "list"), (&part.bodies, &full.bodies, "bodies")] {
                        assert!(pm.keys().all(inside), "{save} round {round} {r:?}: a {what} outside the rectangle");
                        for at in fm.keys().filter(|k| inside(k)).chain(pm.keys()) {
                            let l = |m: &std::collections::HashMap<(i16, i16), Vec<u32>>, o: &Objects| {
                                m.get(at).map(|v| v.iter().map(|&i| format!("{:?}", o.all[i as usize])).collect::<Vec<_>>())
                            };
                            assert_eq!(l(pm, &part), l(fm, &full), "{save} round {round} {r:?}: {what} of {at:?}");
                            n += 1;
                        }
                    }
                }
                // the city view
                let opts = DrawOpts::default();
                let tiles: Vec<(i32, i32)> = full.by_tile.keys().step_by(53).map(|&(x, y)| (i32::from(x), i32::from(y))).chain([(0, 0), (tw - 1, th - 1), (tw / 2, th / 2)]).collect();
                for (k, &(x, y)) in tiles.iter().enumerate() {
                    let flip = k % 3 == 1;
                    let (vw, vh) = if k % 2 == 0 { (632, 400) } else { (2552, 1380) };
                    let (sx, sy) = StreetView::scroll_for(x * 0x60 + 0x30, y * 0x60 + 0x30, vw, vh, flip);
                    let view = StreetView { sx, sy, w: vw, h: vh, flip };
                    let (mut a, mut b) = (Canvas::new(vw, vh), Canvas::new(vw, vh));
                    let (ia, oa) = draw_with(&mut a, &art, w, &sm, &view, &opts, true);
                    let (ib, ob) = draw_with(&mut b, &art, w, &sm, &view, &opts, false);
                    // the item's `obj` index into `all` differs: compared as the drawable it names
                    let items = |it: &[Item], o: &Objects| {
                        it.iter()
                            .map(|i| {
                                let d = (i.obj != u32::MAX).then(|| o.all[i.obj as usize]);
                                format!("{:?} {d:?}", Item { obj: u32::from(d.is_some()), ..*i })
                            })
                            .collect::<Vec<_>>()
                    };
                    let at = format!("{save} round {round} tile ({x}, {y}) flip {flip} {vw}x{vh}");
                    assert_eq!(items(&ia, &oa), items(&ib, &ob), "{at}: items");
                    assert!(a.px == b.px, "{at}: pixels");
                    assert!(a.own == b.own, "{at}: cell owners");
                    assert!(a.rects == b.rects, "{at}: sprite boxes");
                    n += 1;
                }
            }
        }
        eprintln!("street_objects_in_view_draw_the_same: {n} checks");
    }
}

#[cfg(test)]
mod sparse_owner_tests {
    use super::*;

    /// A sparse zoom-out picture is pixel-identical and the clicked item's id is identical at
    /// every point, even where transparent sprites overlap and after the next frame replaces them.
    #[test]
    fn sparse_picture_matches_full_pixel_owners() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(art) = StreetArt::load(&g) else { return };
        let Some(piece) = art.pieces.iter().enumerate().find(|(_, p)| p.pixels.iter().any(|&n| n != 0)).map(|(i, _)| i) else { return };
        let sp = &art.pieces[piece];
        let (mut full, mut small) = (Canvas::new(144, 96), Canvas::new_sparse(144, 96));
        for frame in 0..2 {
            for c in [&mut full, &mut small] {
                c.ops.clear();
                for (i, (x, y)) in [(4, -8), (15, 13), (37, 22), (-6, 45)].iter().enumerate() {
                    c.cur = i as u32 + 1;
                    c.blit(&sp.pixels, 32, 32, x + frame * 3, *y, Src::Piece(piece as u32));
                }
                c.flush(&art);
            }
            assert_eq!(full.px, small.px, "frame {frame}: picture");
            assert!(small.own.is_empty(), "no 32-bit owner table allocated");
            for yy in 0..full.h {
                for xx in 0..full.w {
                    assert_eq!(small.owner_at(&art, xx, yy), full.owner_at(&art, xx, yy), "frame {frame}, at {xx},{yy}");
                }
            }
        }
    }
}

#[cfg(test)]
mod shopfront_draw_tests {
    use super::*;
    use crate::shopfront::{built_in, shown_type, ShopFronts, ShopRow};
    use formats::save::city::TileBody;

    /// A palette entry no street art of a game of up to four gangs draws (`street::FAN_MARK_INDEX`).
    const MARK: u8 = crate::street::FAN_MARK_INDEX[0];

    /// Every category its own render (1..=17), no pictures.
    fn all_renders() -> ShopFronts {
        ShopFronts { render: std::array::from_fn(|i| i as u16 + 1), ..Default::default() }
    }

    fn session(g: &formats::GameDir) -> Option<crate::session::Session> {
        ["Week 11.011", "Week 12.012", "Week 25.011"].iter().find_map(|n| crate::session::Session::load(g, n).ok())
    }

    /// The site [`draw_tile`] gives tile (x, y)'s ground floor (its level 0 drawn from a damage grid as there).
    fn site_of(art: &StreetArt, w: &World, sm: &StreetMap, x: i32, y: i32) -> Option<Site> {
        let t = sm.tiles.get(w, x, y)?;
        let state_grid = !t.pieces.is_empty() && (1..=10).contains(&t.kind) && t.bit14 && matches!(t.state, 1 | 2);
        Some(tile_site(art, w, sm, x, y, &t, state_grid))
    }

    fn sites(art: &StreetArt, w: &World) -> std::collections::BTreeMap<(i32, i32), (u8, Option<(i32, i32)>, Option<u16>)> {
        let sm = StreetMap::new(w);
        let mut out = std::collections::BTreeMap::new();
        for y in 0..sm.map.tiles_h() {
            for x in 0..sm.map.tiles_w() {
                if let (Some(t), Some(s)) = (sm.tiles.get(w, x, y), site_of(art, w, &sm, x, y)) {
                    out.insert((x, y), (t.kind, s.wall, s.shop));
                }
            }
        }
        out
    }

    fn body_mut(w: &mut World, (x, y): (i32, i32)) -> &mut TileBody {
        let bw = w.game.city.blocks_w as i32;
        &mut w.game.city.blocks[((y / 5) * bw + x / 5) as usize].tiles[((y % 5) * 5 + x % 5) as usize].body
    }

    /// On a shipped save: only open legal businesses (kind 3) show a trade, with the built-in category of their type;
    /// every cell of one building shows the same; the illegal businesses (kind 2 / 4) show nothing, and changing their
    /// type changes no picture; a new type changes the building's picture, closing it falls back, and restoring it
    /// gives the same picture again; the choice stays while the businesses stay over 200 ticks.
    #[test]
    fn shopfront_sites_follow_the_shown_business() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(mut art) = StreetArt::load(&g) else { return };
        let Some(mut s) = session(&g) else { return };
        art.shopfronts = Some(all_renders());
        let before = sites(&art, &s.world);
        let (mut shown, mut illegal) = (0, 0);
        let mut by_address: std::collections::HashMap<(i32, i32), Option<u16>> = Default::default();
        for (&at, &(kind, wall, shop)) in &before {
            if matches!(kind, 2 | 4) {
                illegal += 1;
            }
            let Some(r) = shop else { continue };
            assert_eq!(kind, 3, "{at:?}");
            let address = wall.unwrap();
            let t = crate::shopfront::tests_support::tile_at(&s.world, address).unwrap();
            assert_eq!(built_in(shown_type(t).unwrap()).map(|c| c as u16 + 1), Some(r), "{at:?}");
            shown += 1;
        }
        for (&at, &(kind, wall, shop)) in &before {
            if kind == 3 {
                if let Some(a) = wall {
                    assert_eq!(*by_address.entry(a).or_insert(shop), shop, "{at:?}: one building, one picture");
                }
            }
        }
        assert!(shown > 0, "no open business on the save");
        assert!(illegal > 0, "no illegal business on the save");
        eprintln!("shopfront sites: {shown} tiles show a trade, {illegal} illegal-business tiles show none");
        // an illegal business's type is never read
        let illegal_at: Vec<(i32, i32)> = before.iter().filter(|(_, v)| matches!(v.0, 2 | 4)).map(|(&k, _)| k).collect();
        let mut w2 = s.world.clone();
        for &at in &illegal_at {
            if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = body_mut(&mut w2, at) {
                k2.b_54 = (k2.b_54 + 7) % 15;
            }
        }
        assert_eq!(sites(&art, &w2), before, "an illegal business's type changes a picture");
        // a new business, a closed one
        let (&at, &(_, wall, shop)) = before.iter().find(|(_, v)| v.2.is_some()).unwrap();
        let address = wall.unwrap();
        let TileBody::Kind3 { k3, .. } = body_mut(&mut w2, address) else { panic!() };
        let old = k3.b_44;
        k3.b_44 = (0..117).find(|&t| built_in(t) != built_in(old)).unwrap();
        let changed = sites(&art, &w2);
        assert_ne!(changed[&at].2, shop);
        assert!(changed.values().all(|v| v.1 != Some(address) || v.0 != 3 || v.2 == changed[&at].2));
        let TileBody::Kind3 { building, k3 } = body_mut(&mut w2, address) else { panic!() };
        k3.b_44 = old;
        building.bits_38_b |= sim::buildings::CLOSED;
        assert_eq!(sites(&art, &w2)[&at].2, None);
        let TileBody::Kind3 { building, .. } = body_mut(&mut w2, address) else { panic!() };
        building.bits_38_b &= !sim::buildings::CLOSED;
        assert_eq!(sites(&art, &w2)[&at].2, shop);
        // stable while the business stays
        let shown_at = |w: &World| -> std::collections::BTreeMap<(i32, i32), Option<u8>> {
            before.iter().filter_map(|(_, v)| v.1).map(|a| (a, crate::shopfront::tests_support::tile_at(w, a).and_then(shown_type))).collect()
        };
        let types = shown_at(&s.world);
        for _ in 0..200 {
            if s.tick() {
                break;
            }
        }
        let after = sites(&art, &s.world);
        let types_after = shown_at(&s.world);
        let mut kept = 0;
        for (at, v) in &before {
            let Some(a) = v.1 else { continue };
            if after.get(at).map(|n| (n.0, n.1)) == Some((v.0, v.1)) && types.get(&a) == types_after.get(&a) {
                assert_eq!(after[at].2, v.2, "{at:?} changed while its business stayed");
                kept += 1;
            }
        }
        assert!(kept > 0);
    }

    /// Both views: a pack that covers every ground-floor piece of the open businesses on screen with a marked copy
    /// shows the mark in the normal and the flipped view, and every pixel that differs from the plain frame is the
    /// mark; a file that covers nothing (and no file) draws the plain frame byte for byte.
    #[test]
    fn shopfronts_draw_in_both_views_and_nothing_else_changes() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(plain) = StreetArt::load(&g) else { return };
        let Some(s) = session(&g) else { return };
        let w = &s.world;
        let sm = StreetMap::new(w);
        let mut probe = StreetArt::load(&g).unwrap();
        probe.shopfronts = Some(all_renders());
        // the ground-floor pieces of every open business
        let mut pieces = std::collections::BTreeSet::new();
        let mut targets = Vec::new();
        for y in 0..sm.map.tiles_h() {
            for x in 0..sm.map.tiles_w() {
                let Some(site) = site_of(&probe, w, &sm, x, y) else { continue };
                if site.shop.is_none() {
                    continue;
                }
                let t = sm.tiles.get(w, x, y).unwrap();
                if let Some(l) = t.pieces.first().and_then(|&l| plain.loc.locations.get(usize::from(l))) {
                    for grid in &l.grids[..2] {
                        pieces.extend(grid.cells.iter().flatten().map(|&p| p as usize).filter(|&p| p != 0 && p < plain.pieces.len()));
                    }
                }
                targets.push((x, y));
            }
        }
        assert!(!targets.is_empty());
        let mut marked = StreetArt::load(&g).unwrap();
        let mut fronts = all_renders();
        for &p in &pieces {
            let mut copy = marked.pieces[p].clone();
            copy.pixels.iter_mut().filter(|v| **v != 0).for_each(|v| *v = MARK);
            marked.pieces.push(copy);
            if fronts.rows.len() <= p {
                fronts.rows.resize(p + 1, Vec::new());
            }
            let q = marked.pieces.len() - 1;
            fronts.rows[p] = (1..=17).map(|r| ShopRow { render: r, ids: [q].into() }).collect();
        }
        marked.shopfronts = Some(fronts);
        let mut empty = StreetArt::load(&g).unwrap();
        empty.shopfronts = Some(ShopFronts::default());
        let opts = DrawOpts::default();
        let mut views = 0;
        for &(x, y) in targets.iter().step_by((targets.len() / 6).max(1)) {
            for flip in [false, true] {
                let (vw, vh) = (640, 480);
                let (sx, sy) = StreetView::scroll_for(x * 0x60 + 0x30, y * 0x60 + 0x30, vw, vh, flip);
                let view = StreetView { sx, sy, w: vw, h: vh, flip };
                let frame = |art: &StreetArt| {
                    let mut c = Canvas::new(vw, vh);
                    draw(&mut c, art, w, &sm, &view, &opts);
                    c.px
                };
                let (a, b, c) = (frame(&plain), frame(&empty), frame(&marked));
                assert!(a == b, "({x}, {y}) flip {flip}: a file without pictures changed the frame");
                assert!(!a.contains(&MARK));
                let diff: Vec<u8> = a.iter().zip(&c).filter(|(p, q)| p != q).map(|(_, &q)| q).collect();
                assert!(diff.iter().all(|&q| q == MARK), "({x}, {y}) flip {flip}: a pixel other than the shopfront changed");
                assert!(!diff.is_empty(), "({x}, {y}) flip {flip}: no shopfront drawn");
                views += 1;
            }
        }
        eprintln!("shopfronts in both views: {views} frames, {} pieces marked", pieces.len());
    }
}

#[cfg(test)]
mod illegal_wall_tests {
    use super::*;
    use formats::save::city::TileBody;
    use sim::building_construct::{construct, Built};
    use sim::building_remove::{remove_destroyed, Removed};

    fn group(ids: Vec<usize>) -> crate::street::PieceVariants {
        crate::street::PieceVariants { ids: ids.into(), seed: PieceSeed::Building }
    }

    /// The install art plus, for every piece of `locations` (both view grids), 47 more wall pictures in one
    /// 48-choice building group: picture k paints every opaque pixel with ink 16 + k.
    fn test_pack(g: &formats::GameDir, plain: &StreetArt, locations: &[u16]) -> StreetArt {
        let mut art = StreetArt::load(g).unwrap();
        let mut pieces = std::collections::BTreeSet::new();
        for &l in locations {
            if let Some(loc) = plain.loc.locations.get(usize::from(l)) {
                for grid in &loc.grids[..2] {
                    pieces.extend(grid.cells.iter().flatten().map(|&p| p as usize).filter(|&p| p != 0 && p < plain.pieces.len()));
                }
            }
        }
        let mut table = vec![crate::street::PieceVariants::default(); art.pieces.len()];
        for &p in &pieces {
            let mut ids = vec![p];
            for k in 1..48 {
                let mut copy = art.pieces[p].clone();
                copy.pixels.iter_mut().filter(|v| **v != 0).for_each(|v| *v = 16 + k as u8);
                art.pieces.push(copy);
                ids.push(art.pieces.len() - 1);
            }
            table[p] = group(ids);
        }
        art.piece_variants = table;
        art
    }

    /// Street frames centred on tile (x, y): both views, whole and cut away; per frame the install-only and the
    /// test-pack pictures.
    fn frames(plain: &StreetArt, art: &StreetArt, w: &World, (x, y): (i32, i32)) -> Vec<(Vec<u8>, Vec<u8>)> {
        let sm = StreetMap::new(w);
        let mut out = Vec::new();
        for flip in [false, true] {
            for cut in [false, true] {
                let (vw, vh) = (640, 480);
                let (sx, sy) = StreetView::scroll_for(x * 0x60 + 0x30, y * 0x60 + 0x30, vw, vh, flip);
                let view = StreetView { sx, sy, w: vw, h: vh, flip };
                let opts = DrawOpts { cut, ..DrawOpts::default() };
                let one = |a: &StreetArt| {
                    let mut c = Canvas::new(vw, vh);
                    draw(&mut c, a, w, &sm, &view, &opts);
                    c.px
                };
                out.push((one(plain), one(art)));
            }
        }
        out
    }

    /// Setting up an illegal business on a plain building and removing it again changes no picture of the pack's
    /// choice. The test pack gives every piece of that building (all floors and the roof, both grids) 48 different
    /// wall pictures and is visible in all four frames (both views, whole and cut away). The illegal tile's front is
    /// set to a legal business of the block whose own choice differs (and so does map tile (0, 0), the front a new
    /// business starts with), so the old rule (the front's address) would have changed the picture. The original's
    /// own setting-up mark (look `+0x12`) is put back after each stage: it is the same with or without a pack.
    #[test]
    fn illegal_business_setup_and_removal_keep_the_wall_choice() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Ok(plain) = StreetArt::load(&g) else { return };
        let Some(s) = ["Week 11.011", "Week 12.012", "Week 25.011"].iter().find_map(|n| crate::session::Session::load(&g, n).ok()) else { return };
        let mut w = s.world.clone();
        let sm = StreetMap::new(&w);
        let probe = group((0..48).collect());
        let choice = |site: Site| pack_choice(&probe, 0, site);
        let (tw, th) = (sm.map.tiles_w(), sm.map.tiles_h());
        // a plain building (often a block centre, mostly hidden behind the buildings around it) and a legal business of its block that would choose differently; of the first 200, the one whose
        // test pictures show most
        let mut tried = 0;
        let mut best: Option<(usize, (i32, i32), (i32, i32), u8, Vec<u16>)> = None;
        for (x, y) in (0..th).flat_map(|v| (0..tw).map(move |u| (u, v))) {
            let Some(t) = sm.tiles.get(&w, x, y).filter(|t| t.kind == 1 && !t.pieces.is_empty()) else { continue };
            // picture 0 is the install piece itself: the building must take another one to be seen
            let own = choice(Site::building(&sm.map, x, y));
            if own == 0 || choice(Site::building(&sm.map, 0, 0)) == own {
                continue;
            }
            let Some(front) = (0..25).map(|i| (x - x % 5 + i % 5, y - y % 5 + i / 5)).find(|&(u, v)| {
                sm.map.tile(u, v).is_some_and(|f| f.kind == 3 && f.anchor.is_none()) && choice(Site::building(&sm.map, u, v)) != own
            }) else { continue };
            let art = test_pack(&g, &plain, t.pieces);
            let shown: usize = frames(&plain, &art, &w, (x, y)).iter().map(|(a, b)| a.iter().zip(b).filter(|(p, q)| p != q).count()).sum();
            if best.as_ref().is_none_or(|b| shown > b.0) {
                best = Some((shown, (x, y), front, t.mask, t.pieces.to_vec()));
            }
            tried += 1;
            if tried == 200 {
                break;
            }
        }
        let Some((shown, (x, y), front, mask, locations)) = best.filter(|b| b.0 > 0) else { panic!("no visible plain building with a front ({tried} tried)") };
        let art = test_pack(&g, &plain, &locations);
        let before = frames(&plain, &art, &w, (x, y));
        let bw = w.game.city.blocks_w as usize;
        let (bi, k) = ((y as usize / 5) * bw + x as usize / 5, (y as usize % 5) * 5 + x as usize % 5);
        let keep_mark = |w: &mut World| w.game.city.blocks[bi].tiles[k].base.path_12 = mask;
        assert_eq!(construct(&mut w, x, y, 2, 12), Built::Tile(bi, k));
        keep_mark(&mut w);
        assert_eq!(w.game.city.blocks[bi].tiles[k].kind, 2);
        assert!(frames(&plain, &art, &w, (x, y)) == before, "setting up the business changed a picture");
        if let TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
            (k2.rec_56.a, k2.rec_56.b) = (front.0 as u16, front.1 as u16);
        }
        assert_eq!(StreetMap::new(&w).map.tile(x, y).unwrap().main, (front.0 as i16, front.1 as i16));
        assert!(frames(&plain, &art, &w, (x, y)) == before, "naming a front changed a picture");
        assert!(matches!(remove_destroyed(&mut w, bi, k), Removed::Done(_)));
        keep_mark(&mut w);
        assert_eq!(w.game.city.blocks[bi].tiles[k].kind, 1);
        assert!(frames(&plain, &art, &w, (x, y)) == before, "removing the business changed a picture");
        eprintln!("illegal business at ({x}, {y}), front ({}, {}): {shown} test-pack pixels in 4 frames; {tried} candidates", front.0, front.1);
    }

    /// The address rule before this change (its code as it was), for comparison: a kind-2 / 4 tile took its
    /// front's (`+0x56`) address.
    fn old_address(map: &Map, x: i32, y: i32) -> (i32, i32) {
        let mut address = (x, y);
        if let Some(tile) = map.tile(x, y) {
            if matches!(tile.kind, 2 | 4) {
                address = (tile.main.0.into(), tile.main.1.into());
            }
            if let Some(t) = map.tile(address.0, address.1) {
                if let Some((ax, ay)) = t.anchor {
                    address = (ax.into(), ay.into());
                } else if matches!(t.kind, 6..=8) {
                    let (bx, by) = (address.0 / 5 * 5, address.1 / 5 * 5);
                    address = (0..9).map(|i| (bx + 1 + i % 3, by + 1 + i / 3)).find(|&(u, v)| {
                        map.tile(u, v).is_some_and(|p| p.kind == t.kind && p.sub44 == t.sub44)
                    }).unwrap_or(address);
                }
            }
        }
        address
    }

    /// Only illegal-business tiles move: every other tile of the shipped saves keeps its address (and so its wall,
    /// paint and roof choice); an illegal-business tile now uses its own.
    #[test]
    fn only_illegal_business_tiles_change_address() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let (mut same, mut moved, mut illegal) = (0, 0, 0);
        for n in ["Week 11.011", "Week 12.012", "Week 25.011", "Week 26.012"] {
            let Ok(s) = crate::session::Session::load(&g, n) else { continue };
            let map = Map::from_game(&s.world.game);
            for y in 0..map.tiles_h() {
                for x in 0..map.tiles_w() {
                    let Some(t) = map.tile(x, y) else { continue };
                    let now = Site::building(&map, x, y).wall;
                    if matches!(t.kind, 2 | 4) {
                        illegal += 1;
                        assert_eq!(now, Some((x, y)));
                        moved += usize::from(Some(old_address(&map, x, y)) != now);
                    } else {
                        assert_eq!(Some(old_address(&map, x, y)), now, "{n} ({x}, {y})");
                        same += 1;
                    }
                }
            }
        }
        eprintln!("wall addresses: {same} other tiles unchanged; {moved} of {illegal} illegal-business tiles moved to their own");
    }

}
