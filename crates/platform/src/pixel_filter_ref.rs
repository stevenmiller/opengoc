// SPDX-License-Identifier: GPL-3.0-or-later
//! Test reference (run 80 b): the pixel-art frame filter as it was before the run 80 b speed work (run 79 o,
//! commit 970b378a), kept unchanged so the tests can compare the faster [`super::PixelFilter`] with it pixel by
//! pixel. Not used by the game.
#![allow(dead_code, clippy::all)]

/// The largest factor (a still larger shown size: the presenter's smooth resampler scales the 4x picture up the
/// rest of the way).
pub const MAX_FACTOR: usize = 4;

/// The whole factor to upscale a `fw`×`fh` frame by when it is shown at `dw`×`dh`: the shown/frame ratio rounded
/// up (the presenter scales the filtered picture down to the shown size), 1 (no filter) when the frame is shown
/// at its own size or smaller, at most [`MAX_FACTOR`].
pub fn factor(fw: usize, fh: usize, dw: usize, dh: usize) -> usize {
    if fw == 0 || fh == 0 || (dw <= fw && dh <= fh) {
        return 1;
    }
    dw.div_ceil(fw).max(dh.div_ceil(fh)).clamp(1, MAX_FACTOR)
}

/// The cut shapes of a corner, in the frame of the bottom-right corner of the unit pixel (x right, y down).
const CUT_DIAG: usize = 0; // 45°: x + y > 1.5
const CUT_SHALLOW: usize = 1; // 2:1, the edge runs on under the left neighbour: x + 2y > 2
const CUT_STEEP: usize = 2; // 1:2, the edge runs on beside the upper neighbour: 2x + y > 2
const CUT_BOTH: usize = 3; // shallow and steep together

/// The area (0..=256) of each sub-pixel of a `k`×`k` block covered by cut `t` (index `sy * k + sx`).
fn cut_weights(k: usize, t: usize) -> Vec<u16> {
    // Supersampling on a fine grid; points exactly on the line count half (the 45° line runs through sub-pixel
    // corners, so its weights come out exact: 2x 1/2, 3x 7/8 and 1/8).
    const N: usize = 48;
    let side = |x: f64, y: f64| -> i32 {
        let s = |v: f64| if v > 1e-9 { 2 } else if v > -1e-9 { 1 } else { 0 };
        match t {
            CUT_DIAG => s(x + y - 1.5),
            CUT_SHALLOW => s(x + 2.0 * y - 2.0),
            CUT_STEEP => s(2.0 * x + y - 2.0),
            _ => s(x + 2.0 * y - 2.0).max(s(2.0 * x + y - 2.0)),
        }
    };
    let mut w = Vec::with_capacity(k * k);
    for sy in 0..k {
        for sx in 0..k {
            let mut n = 0i64;
            for j in 0..N {
                for i in 0..N {
                    let x = (sx as f64 + (i as f64 + 0.5) / N as f64) / k as f64;
                    let y = (sy as f64 + (j as f64 + 0.5) / N as f64) / k as f64;
                    n += side(x, y) as i64;
                }
            }
            w.push(((n * 256 + (N * N) as i64) / (2 * (N * N) as i64)) as u16);
        }
    }
    w
}

/// `p` weighted `w`/256 over `q` (0xAARRGGBB, every channel; a frame's top byte is 0 and stays 0, a sprite's
/// premultiplied alpha mixes like the colours).
#[inline]
fn mix(q: u32, p: u32, w: u32) -> u32 {
    if w == 0 {
        return q;
    }
    if w >= 256 {
        return p;
    }
    let v = 256 - w;
    let ch = |s: u32| ((((p >> s) & 0xFF) * w + ((q >> s) & 0xFF) * v + 128) >> 8) << s;
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// The YUV of a 0x00RRGGBB colour, unscaled (256 × the usual BT.601-like values).
#[inline]
fn yuv(c: u32) -> [i32; 3] {
    let (r, g, b) = (((c >> 16) & 0xFF) as i32, ((c >> 8) & 0xFF) as i32, (c & 0xFF) as i32);
    [77 * r + 150 * g + 29 * b, -43 * r - 85 * g + 128 * b, 128 * r - 107 * g - 21 * b]
}

/// The YUV distance of two colours given as [`yuv`] (weights 48 : 7 : 6; one grey level is 48).
#[inline]
fn dist_yuv(a: [i32; 3], b: [i32; 3]) -> u32 {
    ((48 * (a[0] - b[0]).abs() + 7 * (a[1] - b[1]).abs() + 6 * (a[2] - b[2]).abs()) >> 8) as u32
}

/// Two colours closer than this count as the same in the edge rules (about two grey levels: the dithered noise of
/// the art's textures is not taken for edges; a flat area is still exactly flat).
const SAME: u32 = 100;

/// The border copied around the frame (the corner test reads two pixels out).
const PAD: usize = 2;

/// The four neighbour steps whose distances are kept per pixel: right, down, down-right, down-left.
const STEPS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (-1, 1)];

/// The upscaler: keeps the cut tables of the factors used, its work buffers and its last picture, and runs on
/// several threads for big frames. Only the rows that changed since the last frame of the same size are worked
/// out again (with the two rows around them that the corner rules read): an organiser page or a still street costs
/// a row comparison.
#[derive(Default)]
pub struct PixelFilter {
    /// Per factor (index k): the four cut shapes' weights.
    tables: Vec<Option<[Vec<u16>; 4]>>,
    /// The frame with a [`PAD`] border of its edge pixels repeated, and the [`yuv`] of each.
    pc: Vec<u32>,
    py: Vec<[i32; 3]>,
    /// Per padded pixel: the distances to its neighbours at [`STEPS`] (0 where outside).
    pd: Vec<[u16; 4]>,
    /// The last frame, its size and factor, and its upscaled picture.
    prev: Vec<u32>,
    key: (usize, usize, usize),
    out: Vec<u32>,
    /// Whether the last [`PixelFilter::run`] changed the picture.
    changed: bool,
    /// Per source row: whether the last [`PixelFilter::run`] wrote its `k` picture rows again (run 79 o).
    done: Vec<bool>,
    /// At most this many threads (0: up to 4, by the machine).
    pub max_threads: usize,
}

impl PixelFilter {
    /// A filter on at most `max_threads` threads (0: by the machine).
    pub fn with_threads(max_threads: usize) -> PixelFilter {
        PixelFilter { max_threads, ..Default::default() }
    }

    fn tables(&mut self, k: usize) -> [Vec<u16>; 4] {
        if self.tables.len() <= k {
            self.tables.resize_with(k + 1, || None);
        }
        self.tables[k].get_or_insert_with(|| [0, 1, 2, 3].map(|t| cut_weights(k, t))).clone()
    }

    /// The picture of the last [`PixelFilter::run`].
    pub fn picture(&self) -> &[u32] {
        &self.out
    }

    /// Whether the last [`PixelFilter::run`] gave a new picture (false: the frame was the one before, unchanged).
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Per source row of the last [`PixelFilter::run`]: whether its `k` rows of the picture were worked out again
    /// (all false when the picture did not change). The rows not marked are the ones of the picture before.
    pub fn rows_done(&self) -> &[bool] {
        &self.done
    }

    /// Upscale a `w`×`h` 0x00RRGGBB frame by `k` (1..=[`MAX_FACTOR`]): the `w*k` × `h*k` picture (empty for an
    /// empty or short frame).
    pub fn run(&mut self, src: &[u32], w: usize, h: usize, k: usize) -> &[u32] {
        let k = k.clamp(1, MAX_FACTOR);
        self.changed = true;
        self.done.clear();
        if w == 0 || h == 0 || src.len() < w * h {
            self.key = (0, 0, 0);
            self.out.clear();
            return &self.out;
        }
        let src = &src[..w * h];
        if k == 1 {
            self.key = (0, 0, 0);
            self.out.clear();
            self.out.extend_from_slice(src);
            return &self.out;
        }
        let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
        let full = self.key != (w, h, k) || self.prev.len() != w * h;
        // The source rows that changed.
        let changed: Vec<bool> = if full { vec![true; h] } else { src.chunks_exact(w).zip(self.prev.chunks_exact(w)).map(|(a, b)| a != b).collect() };
        if !changed.contains(&true) {
            self.changed = false;
            self.done.clear();
            self.done.resize(h, false);
            return &self.out;
        }
        if full {
            self.pc.resize(pw * ph, 0);
            self.py.resize(pw * ph, [0; 3]);
            self.pd.resize(pw * ph, [0; 4]);
            self.out.clear();
            self.out.resize(w * k * h * k, 0);
            self.key = (w, h, k);
        }
        let tables = self.tables(k);
        // What to work out again: padded rows (their source row changed), distance rows (they read their own row
        // and the one below), source rows to upscale (they read two rows up and down).
        let sy = |pr: usize| pr.saturating_sub(PAD).min(h - 1);
        let pad_todo: Vec<bool> = (0..ph).map(|pr| changed[sy(pr)]).collect();
        let dist_todo: Vec<bool> = (0..ph).map(|pr| pad_todo[pr] || (pr + 1 < ph && pad_todo[pr + 1])).collect();
        let up_todo: Vec<bool> = (0..h).map(|y| changed[y.saturating_sub(PAD)..=(y + PAD).min(h - 1)].contains(&true)).collect();
        // Bands of rows, one per thread (no thread for little work).
        let rows = up_todo.iter().filter(|&&t| t).count();
        let auto = if rows * w >= 100_000 { std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4) } else { 1 };
        let threads = if self.max_threads > 0 { self.max_threads.min(h) } else { auto };
        let (pb, band) = (ph.div_ceil(threads), h.div_ceil(threads));
        let (pad_todo, dist_todo, up_todo) = (&pad_todo[..], &dist_todo[..], &up_todo[..]);
        // 1. The padded frame, 2. the neighbour distances, 3. the upscale (each by bands of rows).
        std::thread::scope(|sc| {
            for (i, (pc, py)) in self.pc.chunks_mut(pb * pw).zip(self.py.chunks_mut(pb * pw)).enumerate() {
                let mut job = move || pad_rows(src, w, h, i * pb, pc, py, pad_todo);
                if threads == 1 {
                    job()
                } else {
                    sc.spawn(job);
                }
            }
        });
        let (pc, py) = (&self.pc[..], &self.py[..]);
        std::thread::scope(|sc| {
            for (i, pd) in self.pd.chunks_mut(pb * pw).enumerate() {
                let mut job = move || dist_rows(py, pw, ph, i * pb, pd, dist_todo);
                if threads == 1 {
                    job()
                } else {
                    sc.spawn(job);
                }
            }
        });
        let pd = &self.pd[..];
        std::thread::scope(|sc| {
            for (i, chunk) in self.out.chunks_mut(band * w * k * k).enumerate() {
                let tables = &tables;
                let y0 = i * band;
                let y1 = (y0 + band).min(h);
                let mut job = move || upscale_rows(pc, py, pd, w, k, tables, y0, y1, chunk, up_todo);
                if threads == 1 {
                    job()
                } else {
                    sc.spawn(job);
                }
            }
        });
        self.prev.clear();
        self.prev.extend_from_slice(src);
        self.done.clear();
        self.done.extend_from_slice(up_todo);
        &self.out
    }
}

/// Padded rows from `y0` on (as many as `pc` holds; those marked in `todo`, by padded row): the source row and
/// column clamped to the frame, and their [`yuv`].
#[allow(clippy::too_many_arguments)]
fn pad_rows(src: &[u32], w: usize, h: usize, y0: usize, pc: &mut [u32], py: &mut [[i32; 3]], todo: &[bool]) {
    let pw = w + 2 * PAD;
    for (j, (rc, ry)) in pc.chunks_exact_mut(pw).zip(py.chunks_exact_mut(pw)).enumerate() {
        if !todo[y0 + j] {
            continue;
        }
        let sy = (y0 + j).saturating_sub(PAD).min(h - 1);
        let row = &src[sy * w..sy * w + w];
        // run 79 o: a row of one colour (the black around the Fan organiser's view) at once
        if fast_rows() && row.iter().all(|&c| c == row[0]) {
            rc.fill(row[0]);
            ry.fill(yuv(row[0]));
            continue;
        }
        rc[..PAD].fill(row[0]);
        rc[PAD..PAD + w].copy_from_slice(row);
        rc[PAD + w..].fill(row[w - 1]);
        for (c, v) in rc.iter().zip(ry.iter_mut()) {
            *v = yuv(*c);
        }
    }
}

/// The [`STEPS`] distances of the padded rows from `y0` on (as many as `pd` holds; those marked in `todo`), from
/// the [`yuv`] `py`.
fn dist_rows(py: &[[i32; 3]], pw: usize, ph: usize, y0: usize, pd: &mut [[u16; 4]], todo: &[bool]) {
    let d16 = |a: [i32; 3], b: [i32; 3]| dist_yuv(a, b).min(u16::MAX as u32) as u16;
    for (j, rd) in pd.chunks_exact_mut(pw).enumerate() {
        let y = y0 + j;
        if !todo[y] {
            continue;
        }
        let row = &py[y * pw..(y + 1) * pw];
        let below = (y + 1 < ph).then(|| &py[(y + 1) * pw..(y + 2) * pw]);
        // run 79 o: the row and the one below all one colour: every distance is 0
        if fast_rows() && row.iter().all(|&c| c == row[0]) && below.is_none_or(|b| b.iter().all(|&c| c == row[0])) {
            rd.fill([0; 4]);
            continue;
        }
        for (x, d) in rd.iter_mut().enumerate() {
            let c = row[x];
            let right = if x + 1 < pw { d16(c, row[x + 1]) } else { 0 };
            *d = match below {
                Some(b) => [
                    right,
                    d16(c, b[x]),
                    if x + 1 < pw { d16(c, b[x + 1]) } else { 0 },
                    if x > 0 { d16(c, b[x - 1]) } else { 0 },
                ],
                None => [right, 0, 0, 0],
            };
        }
    }
}

/// The neighbourhood of the bottom-right corner (reflected for the others), as offsets from the pixel E:
/// ```text
///          B  C  C4
///       D  E  F  F4
///       G  H  I  I4
///          H5 I5
/// ```
/// and the pairs of neighbouring pixels whose distances the rules use.
const N_F: usize = 0;
const N_H: usize = 1;
const N_C: usize = 2;
const N_G: usize = 3;
const PTS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, -1), (-1, 1)];
const P_EF: usize = 0;
const P_EH: usize = 1;
const P_EC: usize = 2;
const P_EG: usize = 3;
const P_IF4: usize = 4;
const P_IH5: usize = 5;
const P_HF: usize = 6;
const P_HD: usize = 7;
const P_HI5: usize = 8;
const P_FI4: usize = 9;
const P_FB: usize = 10;
const P_EI: usize = 11;
const P_DG: usize = 12;
const P_BC: usize = 13;
const PAIRS: [((isize, isize), (isize, isize)); 14] = [
    ((0, 0), (1, 0)),
    ((0, 0), (0, 1)),
    ((0, 0), (1, -1)),
    ((0, 0), (-1, 1)),
    ((1, 1), (2, 0)),
    ((1, 1), (0, 2)),
    ((0, 1), (1, 0)),
    ((0, 1), (-1, 0)),
    ((0, 1), (1, 2)),
    ((1, 0), (2, 1)),
    ((1, 0), (0, -1)),
    ((0, 0), (1, 1)),
    ((-1, 0), (-1, 1)),
    ((0, -1), (1, -1)),
];

/// One corner: its reflection, the offsets of [`PTS`] and, per [`PAIRS`] entry, the offset of the pixel whose
/// [`STEPS`] distance holds the pair's distance and which of the four.
struct Corner {
    fx: isize,
    fy: isize,
    pts: [isize; 4],
    pairs: [(isize, usize); 14],
}

fn corners(pw: isize) -> [Corner; 4] {
    [(1isize, 1isize), (-1, 1), (1, -1), (-1, -1)].map(|(fx, fy)| {
        let at = |(dx, dy): (isize, isize)| (fx * dx, fy * dy);
        let off = |(x, y): (isize, isize)| y * pw + x;
        let pair = |(a, b): ((isize, isize), (isize, isize))| {
            let (mut a, mut b) = (at(a), at(b));
            // the pair from its upper (or, on one row, left) pixel
            if b.1 < a.1 || (b.1 == a.1 && b.0 < a.0) {
                std::mem::swap(&mut a, &mut b);
            }
            let step = (b.0 - a.0, b.1 - a.1);
            let s = STEPS.iter().position(|&st| st == step).expect("neighbouring pixels");
            (off(a), s)
        };
        Corner { fx, fy, pts: PTS.map(|p| off(at(p))), pairs: PAIRS.map(pair) }
    })
}

/// Source rows `y0..y1` (those marked in `todo`) of the padded frame `pv` (YUV `py`, distances `pd`, source width
/// `w`) into `out` (their `k` output rows each, starting at the band's first output row). The rules read the
/// colours' YUV `py`; the output is made of the values `pv` (the padded colours themselves for a frame; for a
/// sprite the premultiplied colour and alpha, [`SpriteUpscaler`]).
#[allow(clippy::too_many_arguments)]
fn upscale_rows(pv: &[u32], py: &[[i32; 3]], pd: &[[u16; 4]], w: usize, k: usize, tables: &[Vec<u16>; 4], y0: usize, y1: usize, out: &mut [u32], todo: &[bool]) {
    let ow = w * k;
    let pw = (w + 2 * PAD) as isize;
    let corners = corners(pw);
    let mut block = vec![0u32; k * k];
    for y in (y0..y1).filter(|&y| todo[y]) {
        let base = (y - y0) * k * ow;
        let prow = (y + PAD) as isize * pw + PAD as isize;
        // run 79 o: a source row of one colour: every pixel takes the flat case below (its side distances are 0)
        let row = &pv[prow as usize..prow as usize + w];
        if fast_rows() && row.iter().all(|&c| c == row[0]) {
            out[base..base + k * ow].fill(row[0]);
            continue;
        }
        for x in 0..w {
            let p = prow + x as isize;
            let e = pv[p as usize];
            let ox = x * k;
            // No corner can be cut unless a side neighbour and an upper / lower neighbour differ.
            let (dl, dr, du, dd) = (pd[(p - 1) as usize][0] as u32, pd[p as usize][0] as u32, pd[(p - pw) as usize][1] as u32, pd[p as usize][1] as u32);
            if (dl < SAME && dr < SAME) || (du < SAME && dd < SAME) {
                for sy in 0..k {
                    out[base + sy * ow + ox..base + sy * ow + ox + k].fill(e);
                }
                continue;
            }
            let mut cut = false;
            for c in &corners {
                let dp = |i: usize| {
                    let (o, s) = c.pairs[i];
                    pd[(p + o) as usize][s] as u32
                };
                let (def, deh) = (dp(P_EF), dp(P_EH));
                if def < SAME || deh < SAME {
                    continue;
                }
                // A clear contour: the two neighbours the edge runs between are closer to each other than to the
                // pixel (in a texture, all three differ alike: left alone).
                if 2 * dp(P_HF) >= def.min(deh) {
                    continue;
                }
                let same = |i: usize| dp(i) < SAME;
                // Keep real corners: no cut where the side neighbours continue straight lines of the pixel's own
                // row / column, unless the diagonal itself continues.
                let allowed = (!same(P_FB) && !same(P_HD)) || (same(P_EI) && !same(P_FI4) && !same(P_HI5)) || same(P_EG) || same(P_EC);
                if !allowed {
                    continue;
                }
                let across = dp(P_EC) + dp(P_EG) + dp(P_IF4) + dp(P_IH5) + 4 * dp(P_HF);
                let along = dp(P_HD) + dp(P_HI5) + dp(P_FI4) + dp(P_FB) + 4 * dp(P_EI);
                if across >= along {
                    continue;
                }
                let yv = |i: usize| py[(p + c.pts[i]) as usize];
                let px = pv[(p + c.pts[if def <= deh { N_F } else { N_H }]) as usize];
                let (ke, ki) = (dist_yuv(yv(N_F), yv(N_G)), dist_yuv(yv(N_H), yv(N_C)));
                let shallow = 2 * ke <= ki && !same(P_EG) && !same(P_DG);
                let steep = 2 * ki <= ke && !same(P_EC) && !same(P_BC);
                let t = match (shallow, steep) {
                    (true, true) => CUT_BOTH,
                    (true, false) => CUT_SHALLOW,
                    (false, true) => CUT_STEEP,
                    _ => CUT_DIAG,
                };
                if !cut {
                    block.fill(e);
                }
                let wt = &tables[t];
                for sy in 0..k {
                    let ty = if c.fy > 0 { sy } else { k - 1 - sy };
                    for sx in 0..k {
                        let tx = if c.fx > 0 { sx } else { k - 1 - sx };
                        let wv = wt[ty * k + tx] as u32;
                        if wv != 0 {
                            let q = &mut block[sy * k + sx];
                            *q = mix(*q, px, wv);
                        }
                    }
                }
                cut = true;
            }
            for sy in 0..k {
                let row = &mut out[base + sy * ow + ox..base + sy * ow + ox + k];
                if cut {
                    row.copy_from_slice(&block[sy * k..sy * k + k]);
                } else {
                    row.fill(e);
                }
            }
        }
    }
}

fn fast_rows() -> bool {
    true
}


/// Upscales 8-bit palette sprites once (Fan street zoom, docs/fan_pixel_filter.md step 2): the same rules as
/// [`PixelFilter`] on the sprite's colours, the result again palette indices, so the renderer stays 8-bit.
///
/// - Transparency (index 0): the rules see it as a colour far from every palette colour (so a sprite's outline is
///   an edge), the mixing as premultiplied alpha 0. Coverage only grows: an opaque source pixel stays opaque in all
///   its sub-pixels (with its own colour where a cut mixed transparency in); a transparent one becomes opaque where
///   a cut covers at least half of a sub-pixel, with the colour cut in. So pieces that tile (the street's 32x32
///   ground and building pieces) never open holes at their seams, and every sprite keeps at least its 1x mask
///   (the hit tests stay on the 1x sprites anyway). A transparent pixel between four opaque ones (a dither's hole,
///   e.g. the checkered edges of the shadows) is never filled.
/// - Colours: an unmixed sub-pixel keeps its source index exactly; a mix takes the nearest palette colour (YUV
///   distance of the rules; index 0 never), remembered per colour.
/// - The border: edge pixels repeated (as the frame filter).
pub struct SpriteUpscaler {
    pal: [u32; 256],
    clear: u32,
    near: std::collections::HashMap<u32, u8>,
    tables: PixelFilter,
}

impl SpriteUpscaler {
    /// For the palette `pal` (0x00RRGGBB per index).
    pub fn new(pal: &[u32; 256]) -> SpriteUpscaler {
        let pal = pal.map(|c| c & 0xFF_FFFF);
        // the colour transparency stands for in the rules: the candidate farthest from every palette colour
        let far = |c: u32| pal[1..].iter().map(|&p| dist_yuv(yuv(c), yuv(p))).min().unwrap_or(u32::MAX);
        let clear = [0xFF00FF, 0x00FF00, 0x00FFFF, 0xFFFF00, 0xFF0080, 0x8000FF, 0x0000FF, 0xFF0000].into_iter().max_by_key(|&c| far(c)).unwrap_or(0xFF00FF);
        SpriteUpscaler { pal, clear, near: Default::default(), tables: PixelFilter::default() }
    }

    /// The nearest palette colour of `c` (indices 1..=255).
    fn nearest(&mut self, c: u32) -> u8 {
        if let Some(&i) = self.near.get(&c) {
            return i;
        }
        let y = yuv(c);
        let i = (1..256usize).min_by_key(|&i| dist_yuv(y, yuv(self.pal[i]))).unwrap_or(1) as u8;
        self.near.insert(c, i);
        i
    }

    /// A `w`x`h` sprite of palette indices (0 transparent) upscaled by `k` (1..=[`MAX_FACTOR`]): `w*k` x `h*k`
    /// indices (a plain copy for k = 1; empty for a short source).
    pub fn upscale(&mut self, src: &[u8], w: usize, h: usize, k: usize) -> Vec<u8> {
        let k = k.clamp(1, MAX_FACTOR);
        if w == 0 || h == 0 || src.len() < w * h {
            return Vec::new();
        }
        let src = &src[..w * h];
        if k == 1 {
            return src.to_vec();
        }
        let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
        let mut pc = vec![0u32; pw * ph];
        let mut pv = vec![0u32; pw * ph];
        for py in 0..ph {
            let sy = py.saturating_sub(PAD).min(h - 1);
            for px in 0..pw {
                let i = src[sy * w + px.saturating_sub(PAD).min(w - 1)];
                let o = py * pw + px;
                if i == 0 {
                    pc[o] = self.clear;
                } else {
                    pc[o] = self.pal[usize::from(i)];
                    pv[o] = 0xFF00_0000 | pc[o];
                }
            }
        }
        let py: Vec<[i32; 3]> = pc.iter().map(|&c| yuv(c)).collect();
        let mut pd = vec![[0u16; 4]; pw * ph];
        dist_rows(&py, pw, ph, 0, &mut pd, &vec![true; ph]);
        let tables = self.tables.tables(k);
        let ow = w * k;
        let mut out = vec![0u32; ow * h * k];
        upscale_rows(&pv, &py, &pd, w, k, &tables, 0, h, &mut out, &vec![true; h]);
        // a transparent pixel with all four neighbours opaque is a hole of a dither (the checkered edges of the
        // shadows): it stays open, as in the art
        let hole = |x: usize, y: usize| x > 0 && y > 0 && x + 1 < w && y + 1 < h && [src[y * w + x - 1], src[y * w + x + 1], src[(y - 1) * w + x], src[(y + 1) * w + x]].iter().all(|&c| c != 0);
        let mut res = vec![0u8; ow * h * k];
        for (o, (&v, r)) in out.iter().zip(res.iter_mut()).enumerate() {
            let (sx, sy) = ((o % ow) / k, o / ow / k);
            let s = src[sy * w + sx];
            let a = v >> 24;
            if s == 0 && (a < 128 || hole(sx, sy)) {
                continue;
            }
            if s != 0 && (a == 0 || v == 0xFF00_0000 | self.pal[usize::from(s)]) {
                *r = s;
                continue;
            }
            let un = |sh: u32| ((((v >> sh) & 0xFF) * 255 + a / 2) / a).min(255) << sh;
            *r = self.nearest(un(16) | un(8) | un(0));
        }
        res
    }
}
