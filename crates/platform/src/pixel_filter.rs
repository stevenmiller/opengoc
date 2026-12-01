// SPDX-License-Identifier: GPL-3.0-or-later
//! Edge-aware pixel-art upscaling of a finished frame (Fan edition display filter, docs/fan_pixel_filter.md).
//! Display only: the frame itself is never changed.
//!
//! The frame is enlarged by a whole factor `k` (2, 3 or 4). Every source pixel becomes a `k`×`k` block of its own
//! colour; then each of its four corners may be cut by an edge line, and the block's sub-pixels under the cut take
//! the neighbour's colour, weighted by how much of the sub-pixel the cut covers. Written for this project from the
//! published description of Hyllian's xBR ("scale by rules", 2011): the corner test compares the colour variation
//! along the two diagonals in a 5×5 neighbourhood, a corner is cut only where the variation across the diagonal
//! edge is the smaller one, and a second rule picks a shallow (2:1) or steep (1:2) edge instead of the 45° one.
//! The cut weights are not hand tables but the exact areas of the three line shapes (45°, 2:1, 1:2) inside each
//! sub-pixel, so 2x reproduces the published 2x weights (1/2; 1/4 + 3/4) and 3x / 4x follow from the same shapes.
//!
//! What it keeps: a flat area stays exactly its colour; a straight horizontal or vertical edge stays crisp (a
//! corner is only cut when both side neighbours differ from the pixel); every output colour is a source colour or
//! a mix of a pixel with one of its neighbours (no new hues, no ringing). Colour distance: the YUV distance with
//! the weights 48 : 7 : 6 used in the description; colours closer than about two grey levels count as the same in
//! the rules, so the dithered textures of the art are not taken for edges. Speed: the distances of each pixel to
//! its right, lower and two lower diagonal neighbours are worked out once per frame (every distance the corner
//! rules need but two is one of those), and the frame is cut into bands of rows for up to eight threads; run 80 b:
//! each thread keeps only the few padded rows its rules read (no frame-sized work buffers), the distances are
//! plain array loops the compiler vectorises, every row starts as the nearest-neighbour picture and only pixels
//! that are not flat (16 at a time) go through the corner rules.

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
    // run 80 b: two channels per multiply (each channel's sum is below 0x10000, so the halves never carry into
    // each other: the same values as channel by channel)
    let v = 256 - w;
    let m = 0x00FF_00FF;
    let lo = (((p & m) * w + (q & m) * v + 0x0080_0080) >> 8) & m;
    let hi = ((((p >> 8) & m) * w + ((q >> 8) & m) * v + 0x0080_0080) >> 8) & m;
    lo | hi << 8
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

/// The upscaler: keeps the cut tables of the factors used, its per-thread row windows and its last picture, and runs
/// on several threads for big frames. Only the rows that changed since the last frame of the same size are worked
/// out again (with the two rows around them that the corner rules read): an organiser page or a still street costs
/// a row comparison.
#[derive(Default)]
pub struct PixelFilter {
    /// Per factor (index k): the four cut shapes' weights.
    tables: Vec<Option<[Vec<u16>; 4]>>,
    /// Per thread: the rolling rows of its band (run 80 b; before, the whole padded frame, its YUV and distances
    /// were kept: ~57 MB at 2048x1152, written and read again per frame).
    windows: Vec<Window>,
    /// The last frame, its size and factor, and its upscaled picture.
    prev: Vec<u32>,
    key: (usize, usize, usize),
    out: Vec<u32>,
    /// Whether the last [`PixelFilter::run`] changed the picture.
    changed: bool,
    /// Per source row: whether the last [`PixelFilter::run`] wrote its `k` picture rows again (run 79 o).
    done: Vec<bool>,
    /// At most this many threads (0: up to [`MAX_THREADS`], by the machine).
    pub max_threads: usize,
}

/// The most threads a frame is cut into (run 80 b: 8, was 4; a whole new 2048x1152 organiser page at k = 2 is
/// ~2.4 million pixels).
pub const MAX_THREADS: usize = 8;

/// The threads for `work` pixels of filter or scaler work: 1 for little work, else the machine's (at most
/// [`MAX_THREADS`]).
pub(crate) fn auto_threads(work: usize) -> usize {
    if work < 100_000 {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, MAX_THREADS).min(work / 50_000).max(1)
}

impl PixelFilter {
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
        let full = self.key != (w, h, k) || self.prev.len() != w * h || self.out.len() != w * k * h * k;
        // The source rows that changed.
        let changed: Vec<bool> = if full { vec![true; h] } else { src.chunks_exact(w).zip(self.prev.chunks_exact(w)).map(|(a, b)| a != b).collect() };
        if !changed.contains(&true) {
            self.changed = false;
            self.done.clear();
            self.done.resize(h, false);
            return &self.out;
        }
        if full {
            self.out.clear();
            self.out.resize(w * k * h * k, 0);
            self.key = (w, h, k);
        }
        let tables = self.tables(k);
        // The source rows to upscale again: they read two rows up and down.
        let up_todo: Vec<bool> = (0..h).map(|y| changed[y.saturating_sub(PAD)..=(y + PAD).min(h - 1)].contains(&true)).collect();
        let rows = up_todo.iter().filter(|&&t| t).count();
        let threads = if self.max_threads > 0 { self.max_threads.min(h) } else { auto_threads(rows * w * k) }.max(1);
        upscale_bands(src, src, w, h, k, &tables, &mut self.out, &up_todo, threads, &mut self.windows);
        self.prev.clear();
        self.prev.extend_from_slice(src);
        self.done.clear();
        self.done.extend_from_slice(&up_todo);
        &self.out
    }
}

/// The source rows `todo` of `w`×`h` colours `col` (the rules) / values `val` (the output) upscaled by `k` into the
/// whole picture `out`, in bands of rows on `threads` threads; each band holds about the same number of rows to do.
#[allow(clippy::too_many_arguments)]
fn upscale_bands(col: &[u32], val: &[u32], w: usize, h: usize, k: usize, tables: &[Vec<u16>; 4], out: &mut [u32], todo: &[bool], threads: usize, windows: &mut Vec<Window>) {
    let total = todo.iter().filter(|&&t| t).count();
    let threads = threads.clamp(1, total.max(1));
    if windows.len() < threads {
        windows.resize_with(threads, Window::default);
    }
    // band ends: the row after the band's share of the rows to do
    let mut ends = Vec::with_capacity(threads);
    let (mut seen, mut y) = (0, 0);
    for t in 1..=threads {
        let goal = total * t / threads;
        while y < h && (seen < goal || t == threads) {
            seen += usize::from(todo[y]);
            y += 1;
        }
        ends.push(y);
    }
    let row = w * k * k;
    if threads == 1 {
        windows[0].band(col, val, w, h, k, tables, 0, h, out, todo);
        return;
    }
    std::thread::scope(|sc| {
        let mut rest = out;
        let mut y0 = 0;
        for (&y1, win) in ends.iter().zip(windows.iter_mut()) {
            let (chunk, tail) = std::mem::take(&mut rest).split_at_mut((y1 - y0) * row);
            rest = tail;
            if y1 > y0 {
                sc.spawn(move || win.band(col, val, w, h, k, tables, y0, y1, chunk, todo));
            }
            y0 = y1;
        }
    });
}

/// Slots of a [`Window`] (more than the five padded rows a source row reads, so they never collide).
const RING: usize = 8;
const NONE: usize = usize::MAX;

/// One thread's rolling rows (run 80 b): padded colour / value rows, their [`yuv`] (as three arrays, so the
/// distance loops run on whole vectors) and their [`STEPS`] distances (one array per step), by padded row index
/// modulo [`RING`], each kind in one flat buffer. A source row reads padded rows `y .. y + 4` (YUV) and
/// `y .. y + 3` (distances); a band walking down its rows works out each padded row once.
#[derive(Default)]
struct Window {
    pw: usize,
    /// Per slot: the padded row it holds (colours / values, YUV, distances), [`NONE`] for none.
    tag_c: [usize; RING],
    tag_y: [usize; RING],
    tag_d: [usize; RING],
    /// `RING` rows of `pw` colours / values; `RING * 3` rows of Y, U, V; `RING * 4` rows of distances.
    col: Vec<u32>,
    val: Vec<u32>,
    yy: Vec<i32>,
    dist: Vec<u16>,
    /// Per pixel of the row being worked out: its corners to cut (bit per corner of [`corners`]).
    mask: Vec<u8>,
}

impl Window {
    /// Empty slots for padded width `pw`.
    fn reset(&mut self, pw: usize) {
        self.pw = pw;
        self.tag_c = [NONE; RING];
        self.tag_y = [NONE; RING];
        self.tag_d = [NONE; RING];
        self.col.resize(RING * pw, 0);
        self.val.resize(RING * pw, 0);
        self.yy.resize(RING * 3 * pw, 0);
        self.dist.resize(RING * 4 * pw, 0);
    }

    /// Padded row `pr` of the colours (and values): the source row and column clamped to the frame.
    fn need_col(&mut self, col: &[u32], val: &[u32], w: usize, h: usize, pr: usize) {
        let (s, pw) = (pr % RING, self.pw);
        if self.tag_c[s] == pr {
            return;
        }
        let sy = pr.saturating_sub(PAD).min(h - 1);
        let pad = |dst: &mut [u32], row: &[u32]| {
            dst[..PAD].fill(row[0]);
            dst[PAD..PAD + w].copy_from_slice(row);
            dst[PAD + w..].fill(row[w - 1]);
        };
        pad(&mut self.col[s * pw..(s + 1) * pw], &col[sy * w..sy * w + w]);
        if !std::ptr::eq(col, val) {
            pad(&mut self.val[s * pw..(s + 1) * pw], &val[sy * w..sy * w + w]);
        }
        self.tag_c[s] = pr;
    }

    /// The [`yuv`] of padded row `pr`.
    fn need_yuv(&mut self, col: &[u32], val: &[u32], w: usize, h: usize, pr: usize) {
        let (s, pw) = (pr % RING, self.pw);
        if self.tag_y[s] == pr {
            return;
        }
        self.need_col(col, val, w, h, pr);
        yuv_row(&self.col[s * pw..(s + 1) * pw], &mut self.yy[s * 3 * pw..(s + 1) * 3 * pw]);
        self.tag_y[s] = pr;
    }

    /// The [`STEPS`] distances of padded row `pr` (`ph` padded rows; the last one has no row below: 0).
    #[allow(clippy::too_many_arguments)]
    fn need_dist(&mut self, col: &[u32], val: &[u32], w: usize, h: usize, ph: usize, pr: usize) {
        let (s, pw) = (pr % RING, self.pw);
        if self.tag_d[s] == pr {
            return;
        }
        self.need_yuv(col, val, w, h, pr);
        let below = if pr + 1 < ph {
            self.need_yuv(col, val, w, h, pr + 1);
            (pr + 1) % RING
        } else {
            s
        };
        let d = &mut self.dist[s * 4 * pw..(s + 1) * 4 * pw];
        dist_row(&self.yy[s * 3 * pw..(s + 1) * 3 * pw], &self.yy[below * 3 * pw..(below + 1) * 3 * pw], d);
        if pr + 1 >= ph {
            d[pw..].fill(0);
        }
        self.tag_d[s] = pr;
    }

    /// Source rows `y0..y1` (those marked in `todo`) into `out` (their `k` output rows each, starting at the band's
    /// first output row).
    #[allow(clippy::too_many_arguments)]
    fn band(&mut self, col: &[u32], val: &[u32], w: usize, h: usize, k: usize, tables: &[Vec<u16>; 4], y0: usize, y1: usize, out: &mut [u32], todo: &[bool]) {
        let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
        self.reset(pw);
        let ow = w * k;
        let corners = corners();
        // Per corner and cut shape: the sub-pixels of the block it mixes and their weights (the table reflected).
        let subs: [[Vec<(usize, u32)>; 4]; 4] = corners.map(|c| {
            std::array::from_fn(|t| {
                let wt = &tables[t];
                let mut v = Vec::new();
                for sy in 0..k {
                    let ty = if c.fy > 0 { sy } else { k - 1 - sy };
                    for sx in 0..k {
                        let tx = if c.fx > 0 { sx } else { k - 1 - sx };
                        let wv = u32::from(wt[ty * k + tx]);
                        if wv != 0 {
                            v.push((sy * k + sx, wv));
                        }
                    }
                }
                v
            })
        });
        let mut block = [0u32; MAX_FACTOR * MAX_FACTOR];
        let same_vals = std::ptr::eq(col, val);
        for y in (y0..y1).filter(|&y| todo[y]) {
            let base = (y - y0) * k * ow;
            let rows = &mut out[base..base + k * ow];
            let srow = &val[y * w..y * w + w];
            // run 79 o: a source row of one colour: every pixel is flat (its side distances are 0)
            if fast_rows() && same_vals && srow.iter().all(|&c| c == srow[0]) {
                rows.fill(srow[0]);
                continue;
            }
            // Every pixel's block of its own colour first (the flat case and the corners not cut).
            let (first, more) = rows.split_at_mut(ow);
            expand(srow, k, first);
            for r in more.chunks_exact_mut(ow) {
                r.copy_from_slice(first);
            }
            // The rows the rules read: padded rows P - 2 ..= P + 2 (P = y + PAD).
            let p = y + PAD;
            for pr in p - 2..=p + 1 {
                self.need_dist(col, val, w, h, ph, pr);
            }
            self.need_yuv(col, val, w, h, p + 2);
            let slot = |dy: isize| (p as isize + dy) as usize % RING;
            let (dist, yy) = (&self.dist[..], &self.yy[..]);
            let vals = if same_vals { &self.col[..] } else { &self.val[..] };
            // the start of a distance row (row offset `dy`, step `s`) in `dist`
            let drow = |dy: isize, s: usize| (slot(dy) * 4 + s) * pw;
            // Per corner: each pair's index in `dist` less the pixel's padded column (may wrap below 0 for the first ring
            // slot and a negative dx: the sums with the padded column below are wrapping adds, which give the real index;
            // run 82 z: plain `+` overflowed in debug builds); the points' indices in `yy`
            // (its Y; U and V follow at + pw, + 2 pw) and in `vals`.
            let pair_at: [[usize; 14]; 4] = corners.map(|c| c.pairs.map(|(dx, dy, s)| (drow(dy, s) as isize + dx) as usize));
            let pt_at: [[(usize, usize); 4]; 4] = corners.map(|c| c.pts.map(|(dx, dy)| (((slot(dy) * 3 * pw) as isize + dx) as usize, ((slot(dy) * pw) as isize + dx) as usize)));
            let e_at = slot(0) * pw;
            // Which corners of each pixel of the row are cut: the corner tests on whole arrays (vectorised), one bit
            // per corner. A flat pixel (both side neighbours or both upper / lower ones the same colour) has none.
            let mask = &mut self.mask;
            mask.clear();
            mask.resize(w, 0);
            for (ci, at) in pair_at.iter().enumerate() {
                corner_tests(at.map(|i| &dist[i.wrapping_add(PAD)..][..w]), 1 << ci, mask);
            }
            for x in 0..w {
                // eight pixels without a cut at once
                if x % 8 == 0 && x + 8 <= w && mask[x..x + 8] == [0; 8] {
                    continue;
                }
                let m = mask[x];
                if m == 0 {
                    continue;
                }
                let xp = x + PAD;
                let e = vals[e_at + xp];
                let mut cut = false;
                for ci in 0..4 {
                    if m & (1 << ci) == 0 {
                        continue;
                    }
                    let at = &pair_at[ci];
                    let d = |i: usize| u32::from(dist[at[i].wrapping_add(xp)]);
                    let s = |i: usize| d(i) < SAME;
                    let (def, deh) = (d(P_EF), d(P_EH));
                    let pt = &pt_at[ci];
                    let yv = |i: usize| {
                        let o = pt[i].0.wrapping_add(xp);
                        [yy[o], yy[o + pw], yy[o + 2 * pw]]
                    };
                    let px = vals[pt[if def <= deh { N_F } else { N_H }].1.wrapping_add(xp)];
                    let (ke, ki) = (dist_yuv(yv(N_F), yv(N_G)), dist_yuv(yv(N_H), yv(N_C)));
                    let shallow = 2 * ke <= ki && !s(P_EG) && !s(P_DG);
                    let steep = 2 * ki <= ke && !s(P_EC) && !s(P_BC);
                    let t = match (shallow, steep) {
                        (true, true) => CUT_BOTH,
                        (true, false) => CUT_SHALLOW,
                        (false, true) => CUT_STEEP,
                        _ => CUT_DIAG,
                    };
                    if !cut {
                        block[..k * k].fill(e);
                    }
                    for &(i, wv) in &subs[ci][t] {
                        block[i] = mix(block[i], px, wv);
                    }
                    cut = true;
                }
                if cut {
                    let ox = x * k;
                    for sy in 0..k {
                        rows[sy * ow + ox..sy * ow + ox + k].copy_from_slice(&block[sy * k..sy * k + k]);
                    }
                }
            }
        }
    }
}

/// The tests of one corner (bit `bit`) on a row: `d` are the [`PAIRS`] distance arrays of the corner, lined up
/// with the row's pixels; sets `bit` in `mask` where the corner is cut. The tests, as described in the module
/// docs: both side neighbours (EF, EH) differ from the pixel; a clear contour (the two neighbours the edge runs
/// between are closer to each other than to the pixel; in a texture all three differ alike: left alone); real
/// corners kept (no cut where the side neighbours continue straight lines of the pixel's own row / column, unless
/// the diagonal itself continues); the edge (less colour variation across the diagonal than along it). Written
/// without branches, for whole vectors (the same answers as the tests one after another).
fn corner_tests(d: [&[u16]; 14], bit: u8, mask: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    if avx2() {
        // SAFETY: the CPU has AVX2 (checked above)
        unsafe { corner_tests_avx2(d, bit, mask) };
        return;
    }
    corner_tests_body(d, bit, mask);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn corner_tests_avx2(d: [&[u16]; 14], bit: u8, mask: &mut [u8]) {
    corner_tests_body(d, bit, mask);
}

#[inline(always)]
fn corner_tests_body(d: [&[u16]; 14], bit: u8, mask: &mut [u8]) {
    let n = mask.len();
    let d = d.map(|a| &a[..n]);
    let (ef, eh, ec, eg, if4, ih5, hf) = (d[P_EF], d[P_EH], d[P_EC], d[P_EG], d[P_IF4], d[P_IH5], d[P_HF]);
    let (hd, hi5, fi4, fb, ei) = (d[P_HD], d[P_HI5], d[P_FI4], d[P_FB], d[P_EI]);
    for x in 0..n {
        let v = |a: &[u16]| u32::from(a[x]);
        let s = |a: &[u16]| a[x] < SAME as u16;
        let (def, deh) = (v(ef), v(eh));
        let contour = 2 * v(hf) < def.min(deh);
        let allowed = (!s(fb) & !s(hd)) | (s(ei) & !s(fi4) & !s(hi5)) | s(eg) | s(ec);
        let across = v(ec) + v(eg) + v(if4) + v(ih5) + 4 * v(hf);
        let along = v(hd) + v(hi5) + v(fi4) + v(fb) + 4 * v(ei);
        let ok = (def >= SAME) & (deh >= SAME) & contour & allowed & (across < along);
        mask[x] |= bit * u8::from(ok);
    }
}

/// `row`'s pixels each `k` times into `out` (`row.len() * k`).
fn expand(row: &[u32], k: usize, out: &mut [u32]) {
    match k {
        2 => row.iter().zip(out.chunks_exact_mut(2)).for_each(|(&e, o)| o.copy_from_slice(&[e, e])),
        3 => row.iter().zip(out.chunks_exact_mut(3)).for_each(|(&e, o)| o.copy_from_slice(&[e, e, e])),
        4 => row.iter().zip(out.chunks_exact_mut(4)).for_each(|(&e, o)| o.copy_from_slice(&[e, e, e, e])),
        _ => row.iter().zip(out.chunks_exact_mut(k)).for_each(|(&e, o)| o.fill(e)),
    }
}

/// Whether this CPU runs the AVX2 copies of the array loops (checked once; else the plain SSE2 ones, which every
/// x86-64 CPU has: the release build assumes nothing more).
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx2() -> bool {
    static AVX2: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVX2.get_or_init(|| std::arch::is_x86_feature_detected!("avx2"))
}

/// The [`yuv`] of a row of `c.len()` colours into `yy`: the Y, then the U, then the V array.
fn yuv_row(c: &[u32], yy: &mut [i32]) {
    #[cfg(target_arch = "x86_64")]
    if avx2() {
        // SAFETY: the CPU has AVX2 (checked above)
        unsafe { yuv_row_avx2(c, yy) };
        return;
    }
    yuv_row_body(c, yy);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn yuv_row_avx2(c: &[u32], yy: &mut [i32]) {
    yuv_row_body(c, yy);
}

#[inline(always)]
fn yuv_row_body(c: &[u32], yy: &mut [i32]) {
    let n = c.len();
    let (y, uv) = yy[..3 * n].split_at_mut(n);
    let (u, v) = uv.split_at_mut(n);
    for (((&c, y), u), v) in c.iter().zip(y.iter_mut()).zip(u.iter_mut()).zip(v.iter_mut()) {
        let [a, b, d] = yuv(c);
        (*y, *u, *v) = (a, b, d);
    }
}

/// [`dist_yuv`] on the three arrays, at most `u16::MAX`.
#[inline(always)]
fn d16(ay: i32, au: i32, av: i32, by: i32, bu: i32, bv: i32) -> u16 {
    (((48 * (ay - by).abs() + 7 * (au - bu).abs() + 6 * (av - bv).abs()) >> 8) as u32).min(u32::from(u16::MAX)) as u16
}

/// The [`STEPS`] distances of a row `a` (Y, U, V arrays one after another) with the row below `b` into `d` (the
/// right, down, down-right, down-left arrays one after another; 0 where the neighbour is outside the row). Plain
/// loops over whole arrays (vectorised by the compiler).
fn dist_row(a: &[i32], b: &[i32], d: &mut [u16]) {
    #[cfg(target_arch = "x86_64")]
    if avx2() {
        // SAFETY: the CPU has AVX2 (checked above)
        unsafe { dist_row_avx2(a, b, d) };
        return;
    }
    dist_row_body(a, b, d);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn dist_row_avx2(a: &[i32], b: &[i32], d: &mut [u16]) {
    dist_row_body(a, b, d);
}

#[inline(always)]
fn dist_row_body(a: &[i32], b: &[i32], d: &mut [u16]) {
    let n = a.len() / 3;
    let (ay, au, av) = (&a[..n], &a[n..2 * n], &a[2 * n..3 * n]);
    let (by, bu, bv) = (&b[..n], &b[n..2 * n], &b[2 * n..3 * n]);
    let (right, rest) = d[..4 * n].split_at_mut(n);
    let (down, rest) = rest.split_at_mut(n);
    let (dr, dl) = rest.split_at_mut(n);
    for x in 0..n - 1 {
        right[x] = d16(ay[x], au[x], av[x], ay[x + 1], au[x + 1], av[x + 1]);
    }
    right[n - 1] = 0;
    for x in 0..n {
        down[x] = d16(ay[x], au[x], av[x], by[x], bu[x], bv[x]);
    }
    for x in 0..n - 1 {
        dr[x] = d16(ay[x], au[x], av[x], by[x + 1], bu[x + 1], bv[x + 1]);
    }
    dr[n - 1] = 0;
    dl[0] = 0;
    for x in 1..n {
        dl[x] = d16(ay[x], au[x], av[x], by[x - 1], bu[x - 1], bv[x - 1]);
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

/// One corner: its reflection, the offsets (dx, dy) of [`PTS`] and, per [`PAIRS`] entry, the offset (dx, dy) of the
/// pixel whose [`STEPS`] distance holds the pair's distance and which of the four.
#[derive(Clone, Copy)]
struct Corner {
    fx: isize,
    fy: isize,
    pts: [(isize, isize); 4],
    pairs: [(isize, isize, usize); 14],
}

fn corners() -> [Corner; 4] {
    [(1isize, 1isize), (-1, 1), (1, -1), (-1, -1)].map(|(fx, fy)| {
        let at = |(dx, dy): (isize, isize)| (fx * dx, fy * dy);
        let pair = |(a, b): ((isize, isize), (isize, isize))| {
            let (mut a, mut b) = (at(a), at(b));
            // the pair from its upper (or, on one row, left) pixel
            if b.1 < a.1 || (b.1 == a.1 && b.0 < a.0) {
                std::mem::swap(&mut a, &mut b);
            }
            let step = (b.0 - a.0, b.1 - a.1);
            let s = STEPS.iter().position(|&st| st == step).expect("neighbouring pixels");
            (a.0, a.1, s)
        };
        Corner { fx, fy, pts: PTS.map(at), pairs: PAIRS.map(pair) }
    })
}

/// Whether the one-colour row shortcut runs (always, but for the test that compares it with the pixel by pixel way).
#[cfg(not(test))]
fn fast_rows() -> bool {
    true
}
#[cfg(test)]
static NO_FAST_ROWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
fn fast_rows() -> bool {
    !NO_FAST_ROWS.load(std::sync::atomic::Ordering::Relaxed)
}

/// [`PixelFilter::run`] with a throw-away filter, into `out`.
pub fn upscale(src: &[u32], w: usize, h: usize, k: usize, out: &mut Vec<u32>) {
    out.clear();
    out.extend_from_slice(PixelFilter::default().run(src, w, h, k));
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
        // the colours the rules see, the premultiplied values the output mixes (the border: edge pixels repeated)
        let col: Vec<u32> = src.iter().map(|&i| if i == 0 { self.clear } else { self.pal[usize::from(i)] }).collect();
        let val: Vec<u32> = src.iter().zip(&col).map(|(&i, &c)| if i == 0 { 0 } else { 0xFF00_0000 | c }).collect();
        let tables = self.tables.tables(k);
        let ow = w * k;
        let mut out = vec![0u32; ow * h * k];
        upscale_bands(&col, &val, w, h, k, &tables, &mut out, &vec![true; h], 1, &mut self.tables.windows);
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

#[cfg(test)]
#[path = "pixel_filter_ref.rs"]
mod reference;

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: u32 = 0x000000;
    const WHITE: u32 = 0xFFFFFF;

    /// A test picture from rows of characters: '#' white, anything else black.
    fn pic(rows: &[&str]) -> (Vec<u32>, usize, usize) {
        let w = rows[0].len();
        let px = rows.iter().flat_map(|r| r.bytes().map(|c| if c == b'#' { WHITE } else { BLACK })).collect();
        (px, w, rows.len())
    }

    #[test]
    fn sprite_upscale_keeps_mask_indices_and_smooths() {
        // palette: 1 black, 2 white, 3 grey (the mix of the two)
        let mut pal = [0u32; 256];
        for (i, p) in pal.iter_mut().enumerate() {
            *p = (i as u32 * 0x010101) | 0x100000;
        }
        pal[1] = BLACK;
        pal[2] = WHITE;
        pal[3] = 0x808080;
        let mut u = SpriteUpscaler::new(&pal);
        // a white staircase on transparency, a black block
        let (w, h) = (6, 6);
        let mut src = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                if x <= y {
                    src[y * w + x] = 2;
                }
            }
        }
        src[0] = 1;
        let out = u.upscale(&src, w, h, 2);
        assert_eq!(out.len(), w * h * 4);
        let mut grown = 0;
        for oy in 0..h * 2 {
            for ox in 0..w * 2 {
                let (s, o) = (src[(oy / 2) * w + ox / 2], out[oy * w * 2 + ox]);
                // coverage only grows; opaque pixels keep an opaque index
                if s != 0 {
                    assert_ne!(o, 0, "({ox}, {oy}) stays opaque");
                } else if o != 0 {
                    grown += 1;
                }
                assert!(matches!(o, 0..=3), "({ox}, {oy}): {o}");
            }
        }
        assert!(grown > 0, "the staircase is filled in");
        // a flat block stays its index exactly; factor 1 copies
        let flat = vec![5u8; 16];
        assert!(u.upscale(&flat, 4, 4, 3).iter().all(|&i| i == 5));
        assert_eq!(u.upscale(&src, w, h, 1), src);
        assert!(u.upscale(&src, w, h + 1, 2).is_empty());
    }

    #[test]
    fn factor_rounds_up_and_is_off_at_own_size() {
        assert_eq!(factor(1920, 1080, 1920, 1080), 1);
        assert_eq!(factor(1920, 1080, 1280, 720), 1);
        assert_eq!(factor(960, 540, 1920, 1080), 2);
        assert_eq!(factor(800, 600, 1333, 1000), 2);
        assert_eq!(factor(640, 480, 1920, 1440), 3);
        assert_eq!(factor(640, 480, 1921, 1440), 4);
        assert_eq!(factor(320, 200, 3840, 2160), MAX_FACTOR);
        assert_eq!(factor(0, 0, 10, 10), 1);
    }

    #[test]
    fn cut_weights_match_the_published_2x_and_3x_ones() {
        // 2x: 45° edge mixes the corner sub-pixel half; shallow 1/4 + 3/4 along the bottom row.
        assert_eq!(cut_weights(2, CUT_DIAG), vec![0, 0, 0, 128]);
        let s = cut_weights(2, CUT_SHALLOW);
        assert_eq!((s[0], s[1]), (0, 0));
        assert!((s[2] as i32 - 64).abs() <= 1 && (s[3] as i32 - 192).abs() <= 1, "{s:?}");
        let st = cut_weights(2, CUT_STEEP);
        assert!((st[1] as i32 - 64).abs() <= 1 && (st[3] as i32 - 192).abs() <= 1 && st[2] == 0, "{st:?}");
        // 3x 45°: corner 7/8, its two neighbours 1/8.
        assert_eq!(cut_weights(3, CUT_DIAG), vec![0, 0, 0, 0, 0, 32, 0, 32, 224]);
    }

    #[test]
    fn output_size_and_factor_one_copy() {
        let (src, w, h) = pic(&["#..", ".#.", "..#", "###"]);
        for k in 1..=MAX_FACTOR {
            let mut out = Vec::new();
            upscale(&src, w, h, k, &mut out);
            assert_eq!(out.len(), w * k * h * k);
            if k == 1 {
                assert_eq!(out, src);
            }
        }
    }

    #[test]
    fn flat_area_and_straight_edges_stay_unchanged() {
        // A flat picture: every output pixel is the colour.
        let src = vec![0x336699; 7 * 5];
        let mut out = Vec::new();
        upscale(&src, 7, 5, 3, &mut out);
        assert!(out.iter().all(|&p| p == 0x336699));
        // Horizontal and vertical edges (a white half-plane, a white bar): exactly nearest-neighbour.
        for rows in [&["....", "....", "####", "####"][..], &["..#..", "..#..", "..#..", "..#.."][..]] {
            let (src, w, h) = pic(rows);
            for k in 2..=MAX_FACTOR {
                upscale(&src, w, h, k, &mut out);
                for (i, &p) in out.iter().enumerate() {
                    let (ox, oy) = (i % (w * k), i / (w * k));
                    assert_eq!(p, src[(oy / k) * w + ox / k], "k {k} at {ox},{oy}");
                }
            }
        }
    }

    #[test]
    fn diagonal_edges_are_smoothed() {
        // A 45° staircase: the white triangle's stair corners get grey sub-pixels at 2x and 3x.
        let (src, w, h) = pic(&["#.....", "##....", "###...", "####..", "#####.", "######"]);
        for k in [2, 3] {
            let mut out = Vec::new();
            upscale(&src, w, h, k, &mut out);
            let greys = out.iter().filter(|&&p| p != WHITE && p != BLACK).count();
            assert!(greys >= 6, "k {k}: {greys} mixed sub-pixels");
            // Nearest-neighbour would have none: the stairs are softened on both sides of the line.
            let at = |x: usize, y: usize| out[y * w * k + x];
            // The black pixel (2,1) has white on its left and below: its bottom-left corner sub-pixel is mixed.
            assert_ne!(at(2 * k, 2 * k - 1), BLACK, "k {k}");
        }
    }

    #[test]
    fn colours_are_source_colours_or_mixes_of_neighbours() {
        // Two colours only: every output pixel lies on the line between them (channel by channel the same mix).
        let (a, b) = (0x204080u32, 0xE0C010u32);
        let mut seed = 12345u32;
        let src: Vec<u32> = (0..40 * 30)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                if seed >> 16 & 3 == 0 { a } else { b }
            })
            .collect();
        let mut out = Vec::new();
        upscale(&src, 40, 30, 3, &mut out);
        let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f64;
        let mut mixed = 0;
        for &p in &out {
            assert_eq!(p >> 24, 0);
            if p == a || p == b {
                continue;
            }
            mixed += 1;
            let t: Vec<f64> = [16, 8, 0].iter().map(|&s| (ch(p, s) - ch(a, s)) / (ch(b, s) - ch(a, s))).collect();
            assert!(t.iter().all(|&v| (-0.01..=1.01).contains(&v)), "{p:06X}");
            assert!((t[0] - t[1]).abs() < 0.02 && (t[1] - t[2]).abs() < 0.02, "{p:06X} not a mix: {t:?}");
        }
        assert!(mixed > 0);
    }

    #[test]
    fn threads_give_the_same_picture() {
        let mut seed = 7u32;
        let pal = [0x000000, 0xFFFFFF, 0x808080, 0xC02020, 0x20C020];
        let (w, h) = (500, 400);
        let src: Vec<u32> = (0..w * h)
            .map(|i| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                // blobs: mostly copy of the pixel to the left / above, sometimes a new colour
                if seed >> 16 & 7 == 0 { pal[(seed >> 20) as usize % 5] } else { pal[(i / 37 + i / w / 23) % 5] }
            })
            .collect();
        for k in [2, 3] {
            let threaded = PixelFilter { max_threads: 3, ..Default::default() }.run(&src, w, h, k).to_vec();
            let single = PixelFilter { max_threads: 1, ..Default::default() }.run(&src, w, h, k).to_vec();
            assert_eq!(threaded, single);
        }
    }

    /// A random test frame: blobs of a small palette (with near-same shades, so the `SAME` threshold is crossed),
    /// stairs, one-colour bands and single-pixel noise.
    fn random_frame(seed: &mut u32, w: usize, h: usize) -> Vec<u32> {
        let mut rnd = || {
            *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *seed >> 8
        };
        let pal: Vec<u32> = (0..8).map(|_| rnd() & 0xFF_FFFF).chain([0x000000, 0x010101, 0xFFFFFF, 0xFEFEFE, 0x808080]).collect();
        let (bx, by, band) = (2 + rnd() as usize % 9, 2 + rnd() as usize % 9, rnd() as usize % h.max(1));
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if y == band || y == band + 1 {
                    return pal[3];
                }
                if rnd() % 23 == 0 {
                    return pal[rnd() as usize % pal.len()];
                }
                pal[(x / bx + y / by + usize::from(x > y)) % pal.len()]
            })
            .collect()
    }

    /// Run 80 b: the faster filter gives the reference filter's picture (the run 79 o code, pixel_filter_ref.rs) on
    /// random frames: every factor, sizes down to 1 pixel, one to eight threads, and frames changed in random rows
    /// one after another (the changed-rows path).
    #[test]
    fn same_picture_as_the_reference_filter() {
        let mut seed = 2026u32;
        let sizes = [(1, 1), (1, 7), (7, 1), (2, 2), (3, 5), (17, 13), (64, 48), (131, 77), (300, 9)];
        for (si, &(w, h)) in sizes.iter().enumerate() {
            for k in 1..=MAX_FACTOR {
                let mt = 1 + si % 8;
                let mut a = random_frame(&mut seed, w, h);
                let mut f = PixelFilter { max_threads: mt, ..Default::default() };
                let mut r = reference::PixelFilter::with_threads(mt);
                assert_eq!(f.run(&a, w, h, k), r.run(&a, w, h, k), "{w}x{h} k {k} threads {mt}");
                for step in 0..4 {
                    // a few random rows (or the whole frame) new
                    let b = random_frame(&mut seed, w, h);
                    seed = seed.wrapping_mul(69069).wrapping_add(1);
                    let (y0, n) = ((seed >> 8) as usize % h, 1 + (seed >> 20) as usize % 4);
                    for y in (y0..(y0 + n).min(h)).chain(if step == 3 { 0..h } else { 0..0 }) {
                        a[y * w..y * w + w].copy_from_slice(&b[y * w..y * w + w]);
                    }
                    assert_eq!(f.run(&a, w, h, k), r.run(&a, w, h, k), "{w}x{h} k {k} threads {mt} step {step}");
                    assert_eq!(f.rows_done(), r.rows_done());
                    assert_eq!(f.changed(), r.changed());
                }
            }
        }
        // a big frame on the automatic threads
        let (w, h) = (700, 400);
        let a = random_frame(&mut seed, w, h);
        for k in [2, 3] {
            assert_eq!(PixelFilter::default().run(&a, w, h, k), reference::PixelFilter::default().run(&a, w, h, k), "k {k}");
        }
    }

    /// Run 80 b: the two-channels-at-once [`mix`] gives the channel by channel values.
    #[test]
    fn mix_is_the_channel_mix() {
        let old = |q: u32, p: u32, w: u32| -> u32 {
            if w == 0 {
                return q;
            }
            if w >= 256 {
                return p;
            }
            let v = 256 - w;
            let ch = |s: u32| ((((p >> s) & 0xFF) * w + ((q >> s) & 0xFF) * v + 128) >> 8) << s;
            ch(24) | ch(16) | ch(8) | ch(0)
        };
        let mut seed = 5u32;
        for w in 0..=256 {
            for i in 0..400 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let p = seed ^ (seed << 13);
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let q = match i {
                    0 => 0xFFFF_FFFF,
                    1 => 0,
                    _ => seed ^ (seed >> 7),
                };
                let p = if i == 1 { 0xFFFF_FFFF } else { p };
                assert_eq!(mix(q, p, w), old(q, p, w), "{q:08X} {p:08X} {w}");
            }
        }
    }

    /// Run 80 b: sprites give the reference upscaler's indices.
    #[test]
    fn sprites_same_as_the_reference() {
        let mut pal = [0u32; 256];
        let mut seed = 77u32;
        for p in pal.iter_mut() {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *p = seed >> 8;
        }
        let (mut u, mut r) = (SpriteUpscaler::new(&pal), reference::SpriteUpscaler::new(&pal));
        for &(w, h) in &[(1, 1), (5, 3), (32, 32), (40, 17), (9, 60)] {
            let src: Vec<u8> = (0..w * h)
                .map(|i| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    let (x, y) = (i % w, i / w);
                    if (x + 2 * y) % 7 < 2 { 0 } else if seed >> 28 == 0 { (seed >> 16) as u8 } else { (1 + (x / 3 + y / 4) % 5) as u8 }
                })
                .collect();
            for k in 1..=MAX_FACTOR {
                assert_eq!(u.upscale(&src, w, h, k), r.upscale(&src, w, h, k), "{w}x{h} k {k}");
            }
        }
    }

    /// The new filter against the reference on dumped real frames (GX_FRAMES=path;path..., `GX_DUMP_VIEW` of the
    /// game's headless `--png`), each after the one before as a page switch, with the time of both (release:
    /// `cargo test --release -p platform real_frames -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn real_frames_same_as_the_reference() {
        let Ok(paths) = std::env::var("GX_FRAMES") else { return };
        let frames: Vec<(Vec<u32>, usize, usize)> = paths
            .split(';')
            .map(|p| {
                let b = std::fs::read(p).unwrap();
                let rd = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                let (w, h) = (rd(0) as usize, rd(4) as usize);
                ((0..w * h).map(|i| rd(8 + 4 * i)).collect(), w, h)
            })
            .collect();
        // each frame after the one before (the first after the last), the best of five
        let ks: Vec<usize> = std::env::var("GX_K").map_or(vec![2, 3], |v| v.split(',').filter_map(|k| k.parse().ok()).collect());
        let mts: Vec<usize> = std::env::var("GX_MT").map_or(vec![1, 4, 0], |v| v.split(',').filter_map(|k| k.parse().ok()).collect());
        for &k in &ks {
            for &mt in &mts {
                let n = frames.len();
                for i in 0..n {
                    let ((before, w0, h0), (src, w, h)) = (&frames[(i + n - 1) % n], &frames[i]);
                    let (mut ta, mut tb, mut ca, mut cb) = (f64::MAX, f64::MAX, u64::MAX, u64::MAX);
                    let (mut f, mut r) = (PixelFilter { max_threads: mt, ..Default::default() }, reference::PixelFilter::with_threads(mt));
                    for _ in 0..5 {
                        f.run(before, *w0, *h0, k);
                        r.run(before, *w0, *h0, k);
                        let (t, c) = (std::time::Instant::now(), cycles());
                        f.run(src, *w, *h, k);
                        (ta, ca) = (ta.min(t.elapsed().as_secs_f64() * 1e3), ca.min(cycles() - c));
                        let (t, c) = (std::time::Instant::now(), cycles());
                        r.run(src, *w, *h, k);
                        (tb, cb) = (tb.min(t.elapsed().as_secs_f64() * 1e3), cb.min(cycles() - c));
                    }
                    assert_eq!(f.picture(), r.picture());
                    let rows = f.rows_done().iter().filter(|&&d| d).count();
                    println!("{w}x{h} k {k} threads {mt}: {rows} rows, new {ta:.2} ms ({} Mcycles on this thread), reference {tb:.2} ms ({} Mcycles)", ca / 1_000_000, cb / 1_000_000);
                }
            }
        }
    }

    /// The CPU cycles this thread has run (Windows; 0 elsewhere): a time that other busy programs do not change.
    fn cycles() -> u64 {
        #[cfg(windows)]
        {
            extern "system" {
                fn GetCurrentThread() -> isize;
                fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32;
            }
            let mut c = 0u64;
            // SAFETY: the pseudo handle of this thread and a valid out pointer
            unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        }
        #[cfg(not(windows))]
        0
    }

    /// Timing on a dumped real frame (GX_FRAME=path: u32 w, u32 h, then w*h u32 pixels).
    #[test]
    #[ignore]
    fn bench_dumped_frame() {
        let Ok(path) = std::env::var("GX_FRAME") else { return };
        let b = std::fs::read(path).unwrap();
        let rd = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let (w, h) = (rd(0) as usize, rd(4) as usize);
        let src: Vec<u32> = (0..w * h).map(|i| rd(8 + 4 * i)).collect();
        for mt in [1, 4] {
            let t = std::time::Instant::now();
            for _ in 0..5 {
                // a new filter each time: the whole frame is worked out
                PixelFilter { max_threads: mt, ..Default::default() }.run(&src, w, h, 2);
            }
            println!("{w}x{h} threads {mt}: {:.2} ms", t.elapsed().as_secs_f64() * 200.0);
        }
    }

    /// Run 79 o: the one-colour row shortcuts give the picture of the pixel by pixel way (one-colour bands above,
    /// below and between pictured rows, a one-colour row of another colour, the frame's first and last rows).
    #[test]
    fn one_colour_rows_give_the_same_picture() {
        let (w, h) = (120, 90);
        let pal = [0x000000, 0xFFFFFF, 0x808080, 0xC02020, 0x20C020, 0x2020C0];
        let src: Vec<u32> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                match y {
                    0..=9 | 80.. => 0,
                    40 | 41 => 0x2020C0,
                    50 => 0x000001,
                    _ if !(20..100).contains(&x) => 0,
                    _ => pal[(x / 7 + y / 5 + (x * y) % 3) % 6],
                }
            })
            .collect();
        for k in [2, 3] {
            for mt in [1, 3] {
                let fast = PixelFilter { max_threads: mt, ..Default::default() }.run(&src, w, h, k).to_vec();
                NO_FAST_ROWS.store(true, std::sync::atomic::Ordering::Relaxed);
                let slow = PixelFilter { max_threads: mt, ..Default::default() }.run(&src, w, h, k).to_vec();
                NO_FAST_ROWS.store(false, std::sync::atomic::Ordering::Relaxed);
                assert_eq!(fast, slow, "k {k} threads {mt}");
            }
        }
    }

    #[test]
    fn changed_rows_only_give_the_same_picture() {
        let (w, h) = (300, 200);
        let mut seed = 99u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 16
        };
        let pal = [0x000000, 0xFFFFFF, 0x808080, 0xC02020, 0x20C020, 0x2020C0];
        let mut a: Vec<u32> = (0..w * h).map(|i| pal[(i % w / 9 + i / w / 7 + (rnd() % 5 == 0) as usize) % 6]).collect();
        for mt in [1, 3] {
            let mut f = PixelFilter { max_threads: mt, ..Default::default() };
            let first = f.run(&a, w, h, 3).to_vec();
            assert_eq!(first, PixelFilter::default().run(&a, w, h, 3));
            assert!(f.changed());
            // the same frame again: the same picture
            assert_eq!(f.run(&a, w, h, 3), &first[..]);
            assert!(!f.changed());
            // small changes: at the top and bottom edges, one pixel, a block in the middle, the right edge
            for (x0, y0, bw, bh) in [(0, 0, 5, 1), (10, h - 1, 7, 1), (100, 50, 1, 1), (150, 90, 40, 30), (w - 3, 0, 3, h)] {
                for y in y0..y0 + bh {
                    for x in x0..x0 + bw {
                        a[y * w + x] = pal[rnd() as usize % 6];
                    }
                }
                let inc = f.run(&a, w, h, 3).to_vec();
                assert_eq!(inc, PixelFilter::default().run(&a, w, h, 3), "change at {x0},{y0}");
            }
            // another size or factor: worked out afresh
            assert_eq!(f.run(&a, w, h, 2), PixelFilter::default().run(&a, w, h, 2));
            assert_eq!(f.run(&a[..w * 100], w, 100, 2), PixelFilter::default().run(&a[..w * 100], w, 100, 2));
        }
    }
}
