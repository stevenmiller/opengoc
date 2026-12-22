// SPDX-License-Identifier: GPL-3.0-or-later
//! Sharp text (docs/design/sharp-text.md): the text of a frame written down while it is drawn ([`Log`]), and drawn at
//! the window's own resolution once the frame has been scaled ([`Overlay::paint`]).
//!
//! The game draws a small frame that is enlarged to the window. With the option on, a text call hands its characters
//! and their places to the frame's log instead of putting pixels down. The log also keeps, per small pixel, the step
//! at which it was last written, so a run knows which of its pixels a later window or the pointer covers.
//!
//! Off (the default) no log exists and nothing here runs.

mod faces;

pub use faces::Face;
use faces::{Bitmap, Sized};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// The stored value (a DWORD in OpenGOC's own settings key): 1 on, 0 or missing off.
pub const VALUE: &str = "RS_SHARP_TEXT";

// Per thread: the window, the frame and the presenter all live on the game's main thread, and tests do not disturb
// each other.
thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static SHOWN: Cell<f64> = const { Cell::new(1.0) };
    static WORDS: RefCell<Words> = RefCell::new(Words::default());
    /// Buffers of finished logs for the next frame's, and the highest step in any of them.
    static SPARE: RefCell<Spare> = const { RefCell::new(Spare { step: 0, written: Vec::new(), masks: Vec::new() }) };
}

/// Buffers kept between frames: a frame's worth of fresh memory costs more than the drawing it notes. The step buffers
/// are not emptied: steps go on counting from frame to frame, so an old number is always "written before".
struct Spare {
    step: u32,
    written: Vec<Vec<u32>>,
    masks: Vec<Vec<bool>>,
}

const MAX_SPARE: usize = 4;

/// Whether the option is on.
pub fn on() -> bool {
    ON.with(Cell::get)
}

pub fn set_on(on: bool) {
    ON.with(|c| c.set(on));
}

/// How much the window enlarges the frame (1 = one to one), as [`set_shown`] last said.
pub fn shown() -> f64 {
    SHOWN.with(Cell::get)
}

pub fn set_shown(scale: f64) {
    SHOWN.with(|c| c.set(scale));
}

/// The option for this run: `--sharp-text` / `--no-sharp-text` (the last one wins), else `sharp_text = true|false` in
/// `opengoc.toml`; `None` when neither says.
pub fn parse(args: &[String], toml: Option<&str>) -> Option<bool> {
    let file = toml.unwrap_or("").lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == "sharp_text").filter_map(|(_, v)| {
        match v.split('#').next().unwrap_or("").trim().trim_matches('"').to_ascii_lowercase().as_str() {
            "true" | "on" | "yes" | "1" => Some(true),
            "false" | "off" | "no" | "0" => Some(false),
            _ => None,
        }
    });
    let line = args.iter().filter_map(|a| match a.as_str() {
        "--sharp-text" => Some(true),
        "--no-sharp-text" => Some(false),
        _ => None,
    });
    line.last().or(file.last())
}

/// One character of a run: its byte in the game's text, and its place in the small frame's pixels (a sprite font: the
/// glyph's ink; the menu's Arial: its cell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub code: u8,
    pub x: i32,
    pub w: i32,
    /// The first letter of a word.
    pub first: bool,
}

/// A piece of text as the game draws it.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    pub face: Face,
    /// 0x00RRGGBB.
    pub ink: u32,
    /// The baseline: the first pixel row below a capital letter.
    pub base: i32,
    /// The height of a capital letter (sprite fonts), or the em size (Arial), in the small frame's pixels.
    pub size: f32,
    pub clip: (i32, i32, i32, i32),
    pub glyphs: &'a [Glyph],
}

/// Whether `face` has a letter for `code` (else the game's own pixels are drawn: weapon and star pictures).
pub fn has(face: Face, code: u8) -> bool {
    face.data().is_some_and(|d| d.glyphs[usize::from(code)].is_some())
}

/// A word in place: where its pen starts, the sideways stretch and the extra space between its letters, in the small
/// frame's pixels.
#[derive(Clone, Debug, PartialEq)]
struct Word {
    text: Vec<u8>,
    x: f32,
    stretch: f32,
    track: f32,
}

/// The stretch a run may take, and how much a single word may differ from its run.
const STRETCH: (f32, f32) = (0.68, 1.4);
/// How much a word's stretch may differ from its run's before its spacing changes.
const WORD: f32 = 0.05;
/// The space added to or taken from each letter of a word at most, in ems.
const TRACK: f32 = 0.09;

/// Fits the letters to the words' places: every word starts and ends where the game's does. `None`: it would have to
/// be stretched too far.
fn fit(face: Face, size: f32, glyphs: &[Glyph]) -> Option<(f32, Vec<Word>)> {
    let data = face.data()?;
    let em = if face.gdi() { size } else { size / data.cap };
    let metric = |g: &Glyph| data.glyphs[usize::from(g.code)];
    // per word: its glyphs, its natural width and the game's
    let mut words: Vec<(&[Glyph], f32, f32)> = Vec::new();
    let mut from = 0;
    for i in 1..=glyphs.len() {
        if i < glyphs.len() && !glyphs[i].first {
            continue;
        }
        let part = &glyphs[from..i];
        let mut natural = 0.0;
        for g in part {
            natural += metric(g)?.advance * em;
        }
        let (a, b) = (part[0], part[part.len() - 1]);
        if !face.gdi() {
            natural -= (metric(&a)?.left + metric(&b)?.right) * em;
        }
        words.push((part, natural.max(0.01), (b.x + b.w - a.x) as f32));
        from = i;
    }
    let sum = |f: fn(&(&[Glyph], f32, f32)) -> f32| words.iter().map(f).sum::<f32>();
    let ratio = sum(|w| w.2) / sum(|w| w.1).max(0.01);
    // a letter or two says little about the font's width (a thin letter's ink is a whole number of pixels): they keep
    // their shape and spacing, in the middle of their place
    let few = glyphs.len() <= 3;
    if !few && !(STRETCH.0..=STRETCH.1).contains(&ratio) {
        return None;
    }
    let run = ratio.clamp(0.8, 1.2).clamp(ratio * 0.9, ratio * 1.1);
    let (run, most) = if few { (run.clamp(0.85, 1.1), TRACK / 2.0) } else { (run, TRACK) };
    let mut out = Vec::with_capacity(words.len());
    for (part, natural, target) in words {
        let gaps = (part.len() - 1) as f32;
        let mut stretch = run;
        let mut track = 0.0;
        if gaps > 0.0 {
            // a little by its shape, the rest by its spacing
            stretch = (target / natural).clamp(run * (1.0 - WORD), run * (1.0 + WORD));
            track = ((target - natural * stretch) / gaps).clamp(-most * em, most * em);
            if !few {
                stretch = (target - track * gaps) / natural;
            }
            if !(STRETCH.0 * 0.9..=STRETCH.1 * 1.1).contains(&stretch) {
                return None;
            }
        }
        let slack = target - natural * stretch - track * gaps;
        let left = if face.gdi() { 0.0 } else { metric(&part[0])?.left * em * stretch };
        out.push(Word { text: part.iter().map(|g| g.code).collect(), x: part[0].x as f32 + slack / 2.0 - left, stretch, track });
    }
    Some((em, out))
}

struct Run {
    face: Face,
    ink: u32,
    base: i32,
    size: f32,
    clip: (i32, i32, i32, i32),
    glyphs: Vec<Glyph>,
    /// The step of each glyph.
    steps: Vec<u32>,
}

/// How a layer lies in the frame it was put on, per axis: layer pixel = floor((frame pixel - `off`) * `num` / `den`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map {
    pub num: (i32, i32),
    pub den: (i32, i32),
    pub off: (i32, i32),
}

impl Map {
    pub const SAME: Map = Map { num: (1, 1), den: (1, 1), off: (0, 0) };

    /// Every layer pixel a `k` x `k` block, the first at `off`.
    pub fn whole(k: i32, off: (i32, i32)) -> Map {
        Map { num: (1, 1), den: (k.max(1), k.max(1)), off }
    }

    /// A `layer`-sized picture over a whole `frame`.
    pub fn over(layer: (i32, i32), frame: (i32, i32)) -> Map {
        Map { num: layer, den: frame, off: (0, 0) }
    }

    /// The frame pixel in the middle of a layer pixel.
    fn to_frame(self, x: i32, y: i32) -> (i32, i32) {
        let f = |v: i32, n: i32, d: i32, o: i32| ((2 * i64::from(v) + 1) * i64::from(d)).div_euclid(2 * i64::from(n.max(1))) as i32 + o;
        (f(x, self.num.0, self.den.0, self.off.0), f(y, self.num.1, self.den.1, self.off.1))
    }

    fn to_layer(self, x: i32, y: i32) -> (i32, i32) {
        let f = |v: i32, n: i32, d: i32, o: i32| (i64::from(v - o) * i64::from(n)).div_euclid(i64::from(d.max(1))) as i32;
        (f(x, self.num.0, self.den.0, self.off.0), f(y, self.num.1, self.den.1, self.off.1))
    }
}

struct Layer {
    /// The step of the frame at which the layer was put on it.
    at: u32,
    map: Map,
    log: Log,
    mask: Vec<bool>,
}

/// The text of one frame (or of one interface layer) in drawing order.
pub struct Log {
    w: i32,
    h: i32,
    /// Text is taken down (its pixels will be enlarged); else the text calls draw as always and only layers count.
    on: bool,
    step: u32,
    /// Per pixel: the step at which it was last written (empty when not `on`).
    written: Vec<u32>,
    runs: Vec<Run>,
    layers: Vec<Layer>,
    /// The pixels the runs stand for (pixel, colour, step), only for the tests ([`Log::keep_pixels`]).
    kept: Option<Vec<(usize, u32, u32)>>,
    /// The texts left to the pixels, also only for the tests.
    refused: Vec<String>,
}

impl Log {
    /// A log for a `w` x `h` picture that will be shown `scale` times as large.
    pub fn new(w: i32, h: i32, scale: f64) -> Log {
        let on = scale > 1.001;
        let n = if on { (w.max(0) as usize) * (h.max(0) as usize) } else { 0 };
        let (step, written) = SPARE.with(|c| {
            let mut spare = c.borrow_mut();
            let at = spare.written.iter().position(|v| n > 0 && v.len() == n);
            (spare.step + 1, at.map(|i| spare.written.swap_remove(i)))
        });
        Log { w, h, on, step, written: written.unwrap_or_else(|| vec![0; n]), runs: Vec::new(), layers: Vec::new(), kept: None, refused: Vec::new() }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Also keep the small pixels that the runs replace, so that a test can put the picture together as it is without
    /// the option ([`Log::restore`]).
    pub fn keep_pixels(&mut self) {
        self.kept = Some(Vec::new());
    }

    pub fn keeps_pixels(&self) -> bool {
        self.kept.is_some()
    }

    /// Pixel `i` of the run taken down last would have been drawn in `colour`.
    pub fn keep(&mut self, i: usize, colour: u32) {
        let step = self.step - 1;
        if let Some(k) = &mut self.kept {
            k.push((i, colour, step));
        }
    }

    /// The texts that did not fit and kept their pixels.
    pub fn refused(&self) -> &[String] {
        &self.refused
    }

    /// The kept pixels put into `px` where nothing drawn later covers them.
    pub fn restore(&self, px: &mut [u32]) {
        for &(i, c, step) in self.kept.iter().flatten() {
            if self.written.get(i).is_some_and(|&w| w <= step) {
                px[i] = c;
            }
        }
    }

    /// Pixel `i` (y * w + x) was written by something that is not text.
    #[inline(always)]
    pub fn cover(&mut self, i: usize) {
        if let Some(s) = self.written.get_mut(i) {
            *s = self.step;
        }
    }

    /// [`Log::cover`] for `n` pixels in a row.
    #[inline]
    pub fn cover_row(&mut self, i: usize, n: usize) {
        if let Some(row) = self.written.get_mut(i..i + n) {
            row.fill(self.step);
        }
    }

    /// Takes a piece of text down. False: not taken (no such font, a letter it has not, or it does not fit); the caller
    /// draws the pixels.
    pub fn add(&mut self, t: Text) -> bool {
        if !self.on {
            return false;
        }
        if t.glyphs.is_empty() {
            return true;
        }
        if fit(t.face, t.size, t.glyphs).is_none() {
            if self.kept.is_some() {
                self.refused.push(t.glyphs.iter().map(|g| char::from(g.code)).collect());
            }
            return false;
        }
        self.step += 1;
        let step = self.step;
        // the next letter of the same line (lists that draw letter by letter): one run, so its letters are spaced as
        // one word
        let joined = self.runs.last_mut().filter(|r| {
            let end = r.glyphs.last().map_or(0, |g| g.x + g.w);
            (r.face, r.ink, r.base, r.clip) == (t.face, t.ink, t.base, t.clip) && r.size == t.size && !t.face.gdi() && t.glyphs[0].x >= end && t.glyphs[0].x - end <= 8
        });
        if let Some(r) = joined {
            let mut all = r.glyphs.clone();
            let end = all.last().map_or(0, |g| g.x + g.w);
            all.extend_from_slice(t.glyphs);
            all[r.glyphs.len()].first = t.glyphs[0].x - end > 3;
            if fit(t.face, t.size, &all).is_some() {
                r.glyphs = all;
                r.steps.resize(r.glyphs.len(), step);
                self.step += 1;
                return true;
            }
        }
        self.runs.push(Run { face: t.face, ink: t.ink, base: t.base, size: t.size, clip: t.clip, glyphs: t.glyphs.to_vec(), steps: vec![step; t.glyphs.len()] });
        // what is drawn from here on covers it
        self.step += 1;
        true
    }

    /// An interface layer was put on this frame through `map`; `mask`: the layer pixels it drew.
    pub fn put_layer(&mut self, map: Map, log: Log, mask: &[bool]) {
        self.step += 1;
        let mut kept = SPARE.with(|c| c.borrow_mut().masks.pop()).unwrap_or_default();
        kept.clear();
        kept.extend_from_slice(mask);
        self.layers.push(Layer { at: self.step, map, log, mask: kept });
        self.step += 1;
    }

    fn step_at(&self, x: i32, y: i32) -> u32 {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.written.get((y * self.w + x) as usize).copied().unwrap_or(0)
        } else {
            0
        }
    }

    fn placed(&self, map: Map, covered: &dyn Fn(i32, i32, u32) -> bool, out: &mut Vec<Placed>) {
        for r in &self.runs {
            let Some((em, words)) = fit(r.face, r.size, &r.glyphs) else { continue };
            let (Some(a), Some(b)) = (r.glyphs.first(), r.glyphs.last()) else { continue };
            let (up, down) = ((em * 1.1).ceil() as i32, (em * 0.35).ceil() as i32);
            let (x0, y0) = (a.x - 2, r.base - up);
            let (w, h) = (b.x + b.w + 3 - x0, up + down);
            // each column belongs to the letter above it, so it is covered by what came after that letter
            let mut steps = Vec::with_capacity(w as usize);
            let mut k = 0;
            for x in x0..x0 + w {
                while k + 1 < r.glyphs.len() && x >= r.glyphs[k + 1].x {
                    k += 1;
                }
                steps.push(r.steps[k]);
            }
            let mut seen = Vec::with_capacity((w * h) as usize);
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let step = steps[(x - x0) as usize];
                    let inside = x >= r.clip.0.max(0) && y >= r.clip.1.max(0) && x < r.clip.2.min(self.w) && y < r.clip.3.min(self.h);
                    seen.push(inside && self.step_at(x, y) <= step && !covered(x, y, step));
                }
            }
            if !seen.iter().any(|&v| v) {
                continue;
            }
            let seen = if seen.iter().all(|&v| v) { Vec::new() } else { seen };
            out.push(Placed { face: r.face, ink: r.ink, em, base: r.base, words, map, area: (x0, y0, w, h), seen });
        }
    }

    /// The runs that can be seen, each with the part of it that is not covered.
    pub fn overlay(&self) -> Overlay {
        self.overlay_through(Map::SAME)
    }

    /// [`Log::overlay`] of a small picture that is itself put on the frame through `map` (the feedback box).
    pub fn overlay_through(&self, map: Map) -> Overlay {
        let mut runs = Vec::new();
        // whether layer `l` drew over the frame pixel
        let drew = |l: &Layer, p: (i32, i32)| {
            let (x, y) = l.map.to_layer(p.0, p.1);
            (0..l.log.w).contains(&x) && (0..l.log.h).contains(&y) && l.mask.get((y * l.log.w + x) as usize).copied().unwrap_or(false)
        };
        self.placed(map, &|x, y, step| self.layers.iter().any(|l| l.at > step && drew(l, (x, y))), &mut runs);
        for (i, l) in self.layers.iter().enumerate() {
            let later = &self.layers[i + 1..];
            let covered = |x: i32, y: i32, _: u32| {
                let p = l.map.to_frame(x, y);
                self.step_at(p.0, p.1) > l.at || later.iter().any(|m| drew(m, p))
            };
            l.log.placed(l.map, &covered, &mut runs);
        }
        Overlay { runs }
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        // (the thread may be ending)
        let _ = SPARE.try_with(|c| {
            let mut spare = c.borrow_mut();
            spare.step = spare.step.max(self.step);
            if !self.written.is_empty() && spare.written.len() < MAX_SPARE {
                spare.written.push(std::mem::take(&mut self.written));
            }
            for l in &mut self.layers {
                if spare.masks.len() < MAX_SPARE {
                    spare.masks.push(std::mem::take(&mut l.mask));
                }
            }
        });
    }
}

/// A run ready to be drawn: its words, the mapping of its pixels to the frame, and the part of its area that is seen.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    face: Face,
    ink: u32,
    em: f32,
    base: i32,
    words: Vec<Word>,
    map: Map,
    area: (i32, i32, i32, i32),
    /// Per pixel of `area`; empty: all of it.
    seen: Vec<bool>,
}

/// The sharp text of a finished frame. Two equal overlays on equal frames give the same picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    runs: Vec<Placed>,
}

/// A run of an [`Overlay`] for the tests and the reports: its text, its colour and its box in its own small pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    pub ink: u32,
    pub area: (i32, i32, i32, i32),
    /// The part of the box that is not clipped or covered, in pixels.
    pub seen: usize,
}

impl Overlay {
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub fn runs(&self) -> Vec<Shown> {
        self.runs
            .iter()
            .map(|r| Shown {
                text: r.words.iter().map(|w| w.text.iter().map(|&c| char::from(c)).collect::<String>()).collect::<Vec<_>>().join(" "),
                ink: r.ink,
                area: r.area,
                seen: if r.seen.is_empty() { (r.area.2 * r.area.3) as usize } else { r.seen.iter().filter(|&&v| v).count() },
            })
            .collect()
    }

    /// Whether run `i` is seen at the small pixel (x, y) of its own picture.
    pub fn seen_at(&self, i: usize, x: i32, y: i32) -> bool {
        self.runs.get(i).is_some_and(|r| r.seen_at(x, y))
    }

    /// Every colour changed by `f` (a fade, the dimmed picture behind the feedback box).
    pub fn recolour(&mut self, mut f: impl FnMut(u32) -> u32) {
        for r in &mut self.runs {
            r.ink = f(r.ink);
        }
    }

    /// Something was put over the frame rectangle (x, y, w, h) afterwards.
    pub fn hide(&mut self, (x, y, w, h): (i32, i32, i32, i32)) {
        for r in &mut self.runs {
            let (ax, ay, aw, ah) = r.area;
            let map = r.map;
            let under = |i: i32| {
                let p = map.to_frame(ax + i % aw, ay + i / aw);
                (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
            };
            if (0..aw * ah).any(under) {
                if r.seen.is_empty() {
                    r.seen = vec![true; (aw * ah) as usize];
                }
                for i in (0..aw * ah).filter(|&i| under(i)) {
                    r.seen[i as usize] = false;
                }
            }
        }
        self.runs.retain(|r| r.seen.is_empty() || r.seen.iter().any(|&v| v));
    }

    /// `over` drawn after this one.
    pub fn push(&mut self, over: Overlay) {
        self.runs.extend(over.runs);
    }

    /// Draws the text over `pic`, the `w` x `h` picture of the frame's rectangle `view` (x, y, w, h).
    pub fn paint(&self, pic: &mut [u32], w: i32, h: i32, view: (i32, i32, i32, i32)) {
        if w <= 0 || h <= 0 || view.2 <= 0 || view.3 <= 0 || pic.len() < (w as usize) * (h as usize) {
            return;
        }
        WORDS.with(|c| {
            let mut words = c.borrow_mut();
            for r in &self.runs {
                r.paint(&mut words, pic, w, h, view);
            }
        });
    }
}

impl Placed {
    fn seen_at(&self, x: i32, y: i32) -> bool {
        let (ax, ay, aw, ah) = self.area;
        if self.seen.is_empty() {
            return true;
        }
        (ax..ax + aw).contains(&x) && (ay..ay + ah).contains(&y) && self.seen[((y - ay) * aw + x - ax) as usize]
    }

    fn paint(&self, words: &mut Words, pic: &mut [u32], w: i32, h: i32, (vx, vy, vw, vh): (i32, i32, i32, i32)) {
        // small pixel -> picture pixel, per axis: first * v + rest
        let axis = |num: i32, den: i32, off: i32, v0: i32, vn: i32, n: i32| {
            let shown = f64::from(n) / f64::from(vn);
            (f64::from(den) / f64::from(num.max(1)) * shown, f64::from(off - v0) * shown)
        };
        let (sx, ox) = axis(self.map.num.0, self.map.den.0, self.map.off.0, vx, vw, w);
        let (sy, oy) = axis(self.map.num.1, self.map.den.1, self.map.off.1, vy, vh, h);
        let ppem = self.em * sy as f32;
        // the baseline on a whole pixel row: every letter stands sharp on it
        let base = (oy + f64::from(self.base) * sy).round() as i32;
        let small = |x: i32, y: i32| {
            let f = |v: i32, vn: i32, n: i32, v0: i32| (i64::from(v) * i64::from(vn)).div_euclid(i64::from(n)) as i32 + v0;
            self.map.to_layer(f(x, vw, w, vx), f(y, vh, h, vy))
        };
        for word in &self.words {
            let x = ox + f64::from(word.x) * sx;
            let bits = words.get(self.face, ppem, word, x, (sx / sy) as f32, sx as f32);
            let (left, top) = (x.floor() as i32 + bits.left, base + bits.top);
            for by in 0..bits.h {
                let y = top + by;
                if y < 0 || y >= h {
                    continue;
                }
                let row = &bits.cover[(by * bits.w) as usize..((by + 1) * bits.w) as usize];
                for (bx, &a) in row.iter().enumerate() {
                    let x = left + bx as i32;
                    if a == 0 || x < 0 || x >= w {
                        continue;
                    }
                    if !self.seen.is_empty() {
                        let (lx, ly) = small(x, y);
                        if !self.seen_at(lx, ly) {
                            continue;
                        }
                    }
                    let p = &mut pic[(y * w + x) as usize];
                    let a = u32::from(a);
                    let ch = |s: u32| (((self.ink >> s & 0xFF) * a + (*p >> s & 0xFF) * (255 - a) + 127) / 255) << s;
                    *p = ch(16) | ch(8) | ch(0);
                }
            }
        }
    }
}

/// The part of a word's pixel at which its pen starts is kept to eighths.
const PHASES: f64 = 8.0;
/// Words and sizes kept before the store starts again.
const MAX_WORDS: usize = 6000;
const MAX_SIZES: usize = 48;

/// The words drawn so far, by everything that shapes them.
#[derive(Default)]
struct Words {
    sizes: HashMap<(Face, u32), Rc<Sized>>,
    words: HashMap<(Face, u32, u32, u32, u8, Vec<u8>), Rc<Bitmap>>,
}

impl Words {
    fn get(&mut self, face: Face, ppem: f32, word: &Word, x: f64, aspect: f32, sx: f32) -> Rc<Bitmap> {
        let phase = ((x - x.floor()) * PHASES) as u8;
        let (stretch, track) = (word.stretch * aspect, word.track * sx);
        let key = (face, ppem.to_bits(), stretch.to_bits(), track.to_bits(), phase, word.text.clone());
        if let Some(b) = self.words.get(&key) {
            return b.clone();
        }
        let Some(data) = face.data() else { return Rc::default() };
        if self.words.len() >= MAX_WORDS {
            self.words.clear();
        }
        if self.sizes.len() >= MAX_SIZES {
            self.sizes.clear();
        }
        let sized = self.sizes.entry((face, ppem.to_bits())).or_insert_with(|| Rc::new(Sized::new(data, ppem))).clone();
        let b = Rc::new(sized.word(&word.text, (f64::from(phase) / PHASES) as f32, stretch, track));
        self.words.insert(key, b.clone());
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters as a low-resolution font would place them: `w` pixels of ink, one between letters, four for a space.
    fn letters(text: &str, x: i32, w: i32) -> Vec<Glyph> {
        let mut out = Vec::new();
        let (mut pen, mut first) = (x, true);
        for c in text.bytes() {
            if c == b' ' {
                pen += 4;
                first = true;
                continue;
            }
            out.push(Glyph { code: c, x: pen, w, first });
            pen += w + 1;
            first = false;
        }
        out
    }

    fn text(glyphs: &[Glyph]) -> Text<'_> {
        Text { face: Face::Window, ink: 0xC00000, base: 20, size: 9.0, clip: (0, 0, 200, 40), glyphs }
    }

    fn painted(o: &Overlay, k: i32) -> Vec<(i32, i32)> {
        let (w, h) = (200 * k, 40 * k);
        let mut pic = vec![0xFFFFFF; (w * h) as usize];
        o.paint(&mut pic, w, h, (0, 0, 200, 40));
        (0..w * h).filter(|&i| pic[i as usize] & 0xFFFF < 0x8080).map(|i| (i % w, i / w)).collect()
    }

    #[test]
    fn the_switch_is_read_from_the_command_line_then_the_file() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse(&a(&["game"]), None), None);
        assert_eq!(parse(&a(&["game", "--sharp-text"]), None), Some(true));
        assert_eq!(parse(&a(&["game", "--sharp-text", "--no-sharp-text"]), None), Some(false));
        assert_eq!(parse(&a(&["game"]), Some("sharp_text = true # big screen")), Some(true));
        assert_eq!(parse(&a(&["game", "--no-sharp-text"]), Some("sharp_text = \"on\"")), Some(false));
        assert_eq!(parse(&a(&["game"]), Some("sharp_text = maybe")), None);
        assert!(!on(), "off by default");
    }

    #[test]
    fn every_font_loads_and_has_the_letters() {
        for f in [Face::Window, Face::Organiser, Face::Tooltip, Face::Headline, Face::Masthead, Face::Leader] {
            let d = f.data().unwrap_or_else(|| panic!("{f:?}"));
            assert!((0.4..1.0).contains(&d.cap), "{f:?} capital height {}", d.cap);
            for c in (b'A'..=b'Z').chain(b'a'..=b'z').chain(b'0'..=b'9').chain(*b"$,.!?-'\"&:") {
                assert!(has(f, c), "{f:?} has no {:?}", char::from(c));
            }
            // the picture codes of the game's fonts are never letters
            assert!((0..0x20).chain(0x80..=0xA0).all(|c| !has(f, c)), "{f:?}");
        }
    }

    /// Each word starts and ends where the small one does, at any scale, and stands on the baseline.
    #[test]
    fn words_keep_their_places() {
        let g = letters("Hamburg HIDE", 10, 6);
        let mut log = Log::new(200, 40, 3.0);
        assert!(log.add(text(&g)));
        let o = log.overlay();
        assert_eq!(o.runs()[0].text, "Hamburg HIDE");
        for k in [2, 3, 5] {
            let ink = painted(&o, k);
            let word = |a: i32, b: i32| {
                let xs = ink.iter().map(|p| p.0).filter(|&x| x >= (a - 2) * k && x < (b + 2) * k);
                (xs.clone().min().unwrap(), xs.max().unwrap())
            };
            for (from, to) in [(0, 6), (7, 10)] {
                let (a, b) = (g[from].x, g[to].x + g[to].w);
                let (l, r) = word(a, b);
                assert!((l - a * k).abs() <= 1 && (r + 1 - b * k).abs() <= 1, "{k}x: {l}..{r} for {}..{}", a * k, b * k);
            }
            // the capitals of the second word: on the baseline, nine rows high
            let ys = || ink.iter().filter(|p| p.0 > g[7].x * k).map(|p| p.1);
            assert!((ys().max().unwrap() + 1 - 20 * k).abs() <= 1 && (ys().min().unwrap() - 11 * k).abs() <= 1, "{k}x");
        }
    }

    #[test]
    fn a_run_that_does_not_fit_and_a_picture_code_are_left_to_the_pixels() {
        let mut log = Log::new(200, 40, 2.0);
        assert!(!log.add(text(&letters("squeezed", 10, 1))));
        assert!(!log.add(text(&letters("wide", 10, 20))));
        assert!(!log.add(text(&letters("A\u{18}B", 10, 6))));
        assert!(log.overlay().is_empty());
        // no enlargement: nothing is taken down
        assert!(!Log::new(200, 40, 1.0).add(text(&letters("Plain", 10, 6))));
    }

    /// What is drawn later covers a run, what was drawn before does not; the clip cuts it.
    #[test]
    fn later_pixels_cover_and_the_clip_cuts() {
        let g = letters("Hamburg", 10, 6);
        let mut log = Log::new(200, 40, 2.0);
        (0..200 * 40).for_each(|i| log.cover(i));
        assert!(log.add(text(&g)));
        let all = log.overlay().runs()[0].seen;
        for y in 0..40 {
            (0..30).for_each(|x| log.cover(y * 200 + x));
        }
        let o = log.overlay();
        assert!(o.runs()[0].seen < all);
        assert!(painted(&o, 2).iter().all(|p| p.0 >= 60));
        let mut cut = Log::new(200, 40, 2.0);
        assert!(cut.add(Text { clip: (0, 0, 200, 15), ..text(&g) }));
        assert!(painted(&cut.overlay(), 2).iter().all(|p| p.1 < 30));
        // covered altogether: gone from the list
        let mut under = Log::new(200, 40, 2.0);
        assert!(under.add(text(&g)));
        (0..200 * 40).for_each(|i| under.cover(i));
        assert!(under.overlay().is_empty());
    }

    /// A list that draws letter by letter comes out as one run of whole words.
    #[test]
    fn single_letters_join() {
        let g = letters("Two words", 10, 6);
        let mut log = Log::new(200, 40, 2.0);
        for one in &g {
            assert!(log.add(text(&[Glyph { first: true, ..*one }])));
        }
        let runs = log.overlay().runs();
        assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Two words"]);
    }

    #[test]
    fn fades_and_covers_after_the_frame() {
        let g = letters("Hamburg", 10, 6);
        let mut log = Log::new(200, 40, 2.0);
        assert!(log.add(text(&g)));
        let mut o = log.overlay();
        let same = log.overlay();
        assert!(o == same);
        o.recolour(|c| c >> 1 & 0x7F7F7F);
        assert_eq!(o.runs()[0].ink, 0x600000);
        assert!(o != same, "another colour is another picture");
        o.hide((0, 0, 25, 40));
        assert!(!o.is_empty() && painted(&o, 2).iter().all(|p| p.0 >= 50));
        o.hide((0, 0, 200, 40));
        assert!(o.is_empty());
    }
}
