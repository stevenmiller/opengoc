// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows GDI mask API on Unix: the front end's captions rasterized from an installed sans font into the same
//! 0 / 1 mask, hinted for one-bit output as GDI hints it. Arial is preferred (also the Windows copy under WSL), then metric-compatible and common fonts.
//! `OPENGOC_FONT` / `OPENGOC_FONT_BOLD` name a font file to use instead.

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlinePen, Target};
use skrifa::{FontRef, GlyphId, MetadataProvider};

pub struct GdiFont {
    data: Vec<u8>,
    ppem: f32,
    pub height: i32,
    pub ascent: i32,
    pub ave_width: i32,
    pub external_leading: i32,
}

#[cfg(target_os = "macos")]
const REGULAR: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial.ttf",
    "/System/Library/Fonts/Supplemental/Verdana.ttf",
];

#[cfg(target_os = "macos")]
const BOLD: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    "/Library/Fonts/Arial Bold.ttf",
    "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
];

#[cfg(not(target_os = "macos"))]
const REGULAR: &[&str] = &[
    "/mnt/c/Windows/Fonts/arial.ttf",
    "/usr/share/fonts/truetype/msttcorefonts/Arial.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];

#[cfg(not(target_os = "macos"))]
const BOLD: &[&str] = &[
    "/mnt/c/Windows/Fonts/arialbd.ttf",
    "/usr/share/fonts/truetype/msttcorefonts/Arial_Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
];

fn load(path: &str) -> Option<Vec<u8>> {
    let data = std::fs::read(path).ok()?;
    FontRef::new(&data).ok()?;
    Some(data)
}

/// The first usable font: the override, the known paths, then whatever fontconfig picks.
fn find(bold: bool) -> Option<Vec<u8>> {
    let var = if bold { "OPENGOC_FONT_BOLD" } else { "OPENGOC_FONT" };
    let known = if bold { BOLD } else { REGULAR };
    std::env::var(var).ok().and_then(|p| load(&p))
        .or_else(|| known.iter().find_map(|p| load(p)))
        .or_else(|| fallback(bold))
}

#[cfg(target_os = "macos")]
fn fallback(_: bool) -> Option<Vec<u8>> { None }

#[cfg(not(target_os = "macos"))]
fn fallback(bold: bool) -> Option<Vec<u8>> {
    let pattern = if bold { "sans:bold" } else { "sans" };
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    load(std::str::from_utf8(&out.stdout).ok()?)
}

/// The font file of the menu text, for the sharp text's outlines.
pub fn font_file(bold: bool) -> Option<Vec<u8>> {
    find(bold)
}

/// A glyph outline (y up, in pixels) fed to the rasterizer (y down) with the pen origin at `(0, base)`.
struct Pen<'a> {
    r: &'a mut Rasterizer,
    base: f32,
    start: Point,
    last: Point,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point {
        point(x, self.base - y)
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

impl GdiFont {
    pub fn create(face: &str, deci_points: i32) -> Option<Self> {
        Self::create_weight(face, deci_points, 0)
    }

    pub fn create_weight(_face: &str, deci_points: i32, weight: i32) -> Option<Self> {
        let Some(data) = find(weight >= 600) else {
            eprintln!("opengoc: no font found, menu text will be missing (install fonts-liberation or set OPENGOC_FONT)");
            return None;
        };
        // as GDI's negative lfHeight at 96 dpi: the em size in pixels
        let ppem = (deci_points * 96 / 720).max(1) as f32;
        let (ascent, height) = {
            let font = FontRef::new(&data).ok()?;
            let m = font.metrics(Size::new(ppem), LocationRef::default());
            let ascent = m.ascent.round() as i32;
            (ascent, ascent + (-m.descent).ceil() as i32)
        };
        let mut f = Self { data, ppem, height, ascent, ave_width: 0, external_leading: 0 };
        f.ave_width = f.width("x");
        Some(f)
    }

    /// The line's width from the hinted advances; draws the glyphs into `r` when given.
    fn layout(&self, s: &str, mut r: Option<&mut Rasterizer>) -> i32 {
        let Ok(font) = FontRef::new(&self.data) else { return 0 };
        let (size, location) = (Size::new(self.ppem), LocationRef::default());
        let glyphs = font.outline_glyphs();
        let metrics = font.glyph_metrics(size, location);
        let options = HintingOptions::from(Target::Mono);
        let hinting = HintingInstance::new(&glyphs, size, location, options).ok();
        let mut pen_x = 0;
        for c in s.chars() {
            let id = font.charmap().map(c).unwrap_or(GlyphId::NOTDEF);
            let mut advance = metrics.advance_width(id).unwrap_or(0.0);
            let mut one = Rasterizer::new((self.ppem * 3.0) as usize, self.height.max(1) as usize);
            if let Some(glyph) = glyphs.get(id) {
                let zero = point(0.0, 0.0);
                let mut pen = Pen { r: &mut one, base: self.ascent as f32, start: zero, last: zero };
                let settings = match &hinting {
                    Some(h) => DrawSettings::hinted(h, false),
                    None => DrawSettings::unhinted(size, location),
                };
                if let Ok(adjusted) = glyph.draw(settings, &mut pen) {
                    advance = adjusted.advance_width.unwrap_or(advance);
                }
            }
            if let Some(out) = r.as_deref_mut() {
                let (w, _) = out.dimensions();
                one.for_each_pixel_2d(|x, y, coverage| {
                    let px = pen_x + x as i32;
                    if coverage >= 0.5 && (0..w as i32).contains(&px) {
                        // the pixel as a unit square, so it accumulates to full coverage in `out`
                        let (x0, y0) = (px as f32, y as f32);
                        let corners = [point(x0, y0), point(x0 + 1.0, y0), point(x0 + 1.0, y0 + 1.0), point(x0, y0 + 1.0)];
                        for i in 0..4 {
                            out.draw_line(corners[i], corners[(i + 1) % 4]);
                        }
                    }
                });
            }
            pen_x += advance.round() as i32;
        }
        pen_x
    }

    pub fn width(&self, s: &str) -> i32 {
        self.layout(s, None)
    }

    pub fn render(&self, s: &str) -> (i32, i32, Vec<u8>) {
        let (w, h) = (self.width(s).max(1) + 2, self.height.max(1));
        let mut all = Rasterizer::new(w as usize, h as usize);
        self.layout(s, Some(&mut all));
        let mut mask = vec![0u8; (w * h) as usize];
        all.for_each_pixel_2d(|x, y, coverage| {
            if coverage.abs() >= 0.5 {
                mask[(y as i32 * w + x as i32) as usize] = 1;
            }
        });
        (w, h, mask)
    }
}
