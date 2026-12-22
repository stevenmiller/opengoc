// SPDX-License-Identifier: GPL-3.0-or-later
//! The typefaces of the sharp text and their outlines: the system's Arial for the menu, and the OFL fonts of
//! `third_party/fonts/` in place of the game's sprite fonts. A word is rasterised to 8-bit coverage at any scale.

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use skrifa::instance::{Location, Size};
use skrifa::outline::{DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::borrow::Cow;
use std::sync::OnceLock;

/// Which text a run replaces, and so which font it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// The front end's GDI text.
    Arial,
    ArialBold,
    /// The window font (`TextFont.spr`): dialog boxes, building windows, the message log.
    Window,
    /// The organiser font: taller and narrower.
    Organiser,
    /// The tooltip font: small and light.
    Tooltip,
    /// The newspaper's headline, masthead and sub-headline / article fonts.
    Headline,
    Masthead,
    Leader,
}

pub const FACES: usize = 8;

const OPEN_SANS: &[u8] = include_bytes!("../../../../third_party/fonts/open-sans/OpenSans-wdth-wght.ttf");
const ANTON: &[u8] = include_bytes!("../../../../third_party/fonts/anton/Anton-Regular.ttf");
const MASTHEAD: &[u8] = include_bytes!("../../../../third_party/fonts/manufacturing-consent/ManufacturingConsent-Regular.ttf");
const BARLOW: &[u8] = include_bytes!("../../../../third_party/fonts/barlow-condensed/BarlowCondensed-SemiBold.ttf");

type Axes = &'static [(&'static str, f32)];

impl Face {
    /// The menu's text comes with GDI cells (advance widths, an em size); the sprite fonts with the ink of each
    /// glyph and the height of a capital letter.
    pub fn gdi(self) -> bool {
        matches!(self, Face::Arial | Face::ArialBold)
    }

    /// The font file and its axes' settings.
    fn source(self) -> Option<(Cow<'static, [u8]>, Axes)> {
        let own = |b: &'static [u8], v: Axes| Some((Cow::Borrowed(b), v));
        let system = |bold| crate::gdifont::font_file(bold).map(|b| (Cow::Owned(b), &[] as Axes));
        match self {
            Face::Arial => system(false),
            Face::ArialBold => system(true),
            Face::Window => own(OPEN_SANS, &[("wght", 650.0), ("wdth", 100.0)]),
            Face::Organiser => own(OPEN_SANS, &[("wght", 640.0), ("wdth", 75.0)]),
            Face::Tooltip => own(OPEN_SANS, &[("wght", 500.0), ("wdth", 100.0)]),
            Face::Headline => own(ANTON, &[]),
            Face::Masthead => own(MASTHEAD, &[]),
            Face::Leader => own(BARLOW, &[]),
        }
    }

    /// The character a byte of the game's text stands for, or `None` where it is not a letter (the sprite fonts keep
    /// weapon, star and badge pictures at control codes and in 0x80..0xA0) or the font has no such glyph.
    fn unicode(self, code: u8) -> Option<char> {
        if self.gdi() {
            return Some(match code {
                0x80..=0x9F => CP1252[usize::from(code - 0x80)],
                0x20..=0xFF => char::from(code),
                _ => return None,
            });
        }
        match code {
            // the game's straight quote leans, and its backtick is an opening quote; the bar is a broken one
            b'\'' => Some('\u{2019}'),
            b'`' => Some('\u{2018}'),
            b'|' => Some('\u{A6}'),
            0x21..=0x7E | 0xA1..=0xFF => Some(char::from(code)),
            _ => None,
        }
    }

    pub fn data(self) -> Option<&'static FaceData> {
        static LOADED: [OnceLock<Option<FaceData>>; FACES] = [const { OnceLock::new() }; FACES];
        LOADED[self as usize].get_or_init(|| FaceData::load(self)).as_ref()
    }
}

/// Windows-1252, 0x80..0xA0 (a code it does not define: U+FFFD, which no text has).
const CP1252: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}',
    '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}', '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}',
    '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

/// One glyph's measures in ems: the advance, and the blank left and right of its ink.
#[derive(Clone, Copy, Debug)]
pub struct Metric {
    id: GlyphId,
    pub advance: f32,
    pub left: f32,
    pub right: f32,
}

pub struct FaceData {
    bytes: Cow<'static, [u8]>,
    location: Location,
    engine: Engine,
    /// The height of a capital H in ems.
    pub cap: f32,
    /// By the game's character code.
    pub glyphs: [Option<Metric>; 256],
}

/// The box around an outline.
struct Bounds {
    x0: f32,
    x1: f32,
    y1: f32,
}

impl Bounds {
    fn add(&mut self, x: f32, y: f32) {
        self.x0 = self.x0.min(x);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }
}

impl OutlinePen for Bounds {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.add(x, y);
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.add(x, y);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.add(x, y);
    }
    fn close(&mut self) {}
}

impl FaceData {
    fn load(face: Face) -> Option<FaceData> {
        const EM: f32 = 1000.0;
        let (bytes, axes) = face.source()?;
        let font = FontRef::new(&bytes).ok()?;
        let location = font.axes().location(axes.iter().copied());
        let outlines = font.outline_glyphs();
        let metrics = font.glyph_metrics(Size::new(EM), &location);
        let map = font.charmap();
        let measure = |id: GlyphId| {
            let advance = metrics.advance_width(id)?;
            let mut b = Bounds { x0: f32::MAX, x1: f32::MIN, y1: 0.0 };
            outlines.get(id)?.draw(DrawSettings::unhinted(Size::new(EM), &location), &mut b).ok()?;
            // a glyph without ink (the space)
            let (x0, x1) = if b.x0 > b.x1 { (0.0, advance) } else { (b.x0, b.x1) };
            Some((Metric { id, advance: advance / EM, left: x0 / EM, right: (advance - x1) / EM }, b.y1 / EM))
        };
        let cap = measure(map.map('H')?)?.1;
        let glyphs = std::array::from_fn(|c| {
            let id = map.map(face.unicode(c as u8)?).filter(|&id| id != GlyphId::NOTDEF)?;
            Some(measure(id)?.0)
        });
        // Arial has its own instructions; the others get the automatic hinter (their own only switch hinting off)
        let engine = if face.gdi() { Engine::AutoFallback } else { Engine::Auto(None) };
        (cap > 0.0).then_some(FaceData { location, engine, cap, glyphs, bytes })
    }
}

/// A word's coverage (0..=255), its top-left relative to the word's origin (the pen's start on the baseline, whole
/// pixels).
#[derive(Debug, Default)]
pub struct Bitmap {
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
    pub cover: Vec<u8>,
}

/// An outline (y up) fed to the rasterizer (y down), stretched by `sx` and moved by `dx`, the baseline at `base`.
struct Pen<'a> {
    r: &'a mut Rasterizer,
    sx: f32,
    dx: f32,
    base: f32,
    start: Point,
    last: Point,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point {
        let (w, h) = self.r.dimensions();
        point((x * self.sx + self.dx).clamp(0.0, w as f32), (self.base - y).clamp(0.0, h as f32))
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.at(x, y);
        self.last = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.r.draw_line(self.last, p);
        self.last = p;
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (c, p) = (self.at(cx, cy), self.at(x, y));
        self.r.draw_quad(self.last, c, p);
        self.last = p;
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (a, c, p) = (self.at(ax, ay), self.at(bx, by), self.at(x, y));
        self.r.draw_cubic(self.last, a, c, p);
        self.last = p;
    }
    fn close(&mut self) {
        self.r.draw_line(self.last, self.start);
        self.last = self.start;
    }
}

/// A face at one size, hinted: kept between words (the hinter's set-up costs more than a word).
pub struct Sized {
    face: &'static FaceData,
    ppem: f32,
    hinting: Option<HintingInstance>,
}

impl Sized {
    pub fn new(face: &'static FaceData, ppem: f32) -> Sized {
        // up and down only: stems and x-heights on whole pixels, the widths as measured
        let target = Target::Smooth { mode: SmoothMode::Light, symmetric_rendering: false, preserve_linear_metrics: true };
        let hinting = FontRef::new(&face.bytes).ok().and_then(|font| {
            let options = HintingOptions { engine: face.engine.clone(), target };
            HintingInstance::new(&font.outline_glyphs(), Size::new(ppem), &face.location, options).ok()
        });
        Sized { face, ppem, hinting }
    }

    /// `text` with its pen starting `start` (0..1) into the origin's pixel, the letters stretched sideways by `stretch`
    /// and `track` pixels added between them.
    pub fn word(&self, text: &[u8], start: f32, stretch: f32, track: f32) -> Bitmap {
        let Ok(font) = FontRef::new(&self.face.bytes) else { return Bitmap::default() };
        let outlines = font.outline_glyphs();
        let em = self.ppem * stretch;
        let glyphs = || text.iter().filter_map(|&c| self.face.glyphs[usize::from(c)]);
        let width: f32 = glyphs().map(|g| g.advance * em + track).sum();
        let pad = (em * 0.35).ceil() as i32 + 2;
        let (up, down) = ((self.ppem * 1.25).ceil() as i32 + 1, (self.ppem * 0.45).ceil() as i32 + 1);
        let (w, h) = (width.max(0.0).ceil() as i32 + 2 * pad, up + down);
        let mut r = Rasterizer::new(w as usize, h as usize);
        let mut pen_x = pad as f32 + start;
        for g in glyphs() {
            if let Some(outline) = outlines.get(g.id) {
                let zero = point(0.0, 0.0);
                let mut pen = Pen { r: &mut r, sx: stretch, dx: pen_x, base: up as f32, start: zero, last: zero };
                let settings = match &self.hinting {
                    Some(h) => DrawSettings::hinted(h, false),
                    None => DrawSettings::unhinted(Size::new(self.ppem), &self.face.location),
                };
                let _ = outline.draw(settings, &mut pen);
            }
            pen_x += g.advance * em + track;
        }
        let mut cover = vec![0u8; (w * h) as usize];
        // contours of a variable font overlap: the sum passes 1 there
        r.for_each_pixel(|i, a| cover[i] = (a.abs().min(1.0) * 255.0 + 0.5) as u8);
        Bitmap { left: -pad, top: -up, w, h, cover }
    }
}
