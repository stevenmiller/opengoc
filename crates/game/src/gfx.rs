// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing into a 0x00RRGGBB frame: the original's 8-bit tiles and sprites through `game.pal`, filled
//! rectangles and text in `TextFont.spr` (256 glyphs indexed by character code, docs/formats/spr.md).

use formats::{pal::Palette, spr, tyl, GameDir};
use platform::sharptext::{self, Face};

/// The art the front end uses, decoded once.
pub struct Art {
    /// The optional print kit opts into compact controls and paper-backed labels.
    pub print_ui: bool,
    /// `game.pal` as 0x00RRGGBB.
    pub rgb: [u32; 256],
    /// The colours of the city plan's and the Rooftop view's own pictures (tiles, borders): `game.pal` unless an
    /// art pack supplies `Graphics/Map Graphics/map.pal`.
    pub map_rgb: [u32; 256],
    /// Map vehicles, symbols and their legend ramp. Neither changes the window or street colours.
    pub symbol_rgb: [u32; 256],
    /// The software cursors and Dots.spr only. Never recolour the clock or window frames to get marker colours.
    pub cursor_rgb: [u32; 256],
    /// `maptiles.tyl`: the first 71 32×32 tiles (the game reads only 0x47 into game `+0x52C`), one per block type.
    pub map_tiles: Vec<Vec<u8>>,
    /// Optional plan block interiors. The street ring and overlay keys stay in the base banks.
    pub plan_courts: Vec<u8>,
    /// `EcoOverlay.tyl`: the first 71 tiles (game `+0x648`), drawn over an overlay colour (index 0 transparent).
    /// `MapGfx_load_tiles` 0x5C20B0 copies the 32x32 bytes as stored (0x5CEAD0 row copy) and sets the source colour
    /// key 0 (0x5CEA70: `SetColorKey(DDCKEY_SRCBLT, 0)`); an all-zero tile gets no surface (`+0x648 + 4 k` = 0).
    pub eco: Vec<Vec<u8>>,
    /// `lowborders.tyl` (game `+0x764`): the 8 pieces drawn around the map's edge in the city plan.
    pub borders: Vec<Vec<u8>>,
    /// `Dots.spr`: 0–3 red / green / blue / orange, 4 light blue, 5 white, 6 a ring.
    pub dots: Vec<spr::Sprite>,
    /// `TextFont.spr` (window font 0x80C3CC, loaded by 0x62C6D0): street view, building window, message boxes.
    pub font: Vec<spr::Sprite>,
    /// `Graphics/Interface/800/Font.spr`: the organiser font `+0x45F4` (`Organiser_init_dir` 0x5FC8F0) at 800 /
    /// 1024. Every organiser text object (0x629CF0 / 0x629FC0 -> 0x6AEC40) and the organiser's list windows
    /// (0x62A1D0 -> 0x5FADD0) use it (docs/systems/frontend7.md). The 640 file is byte-identical to `TextFont.spr`.
    /// Empty when missing (then `font` is used).
    pub org_font: Vec<spr::Sprite>,
    compact_font: Vec<spr::Sprite>,
    pub use_compact_font: std::cell::Cell<bool>,
    /// `graphics\TooltipFont.spr`: the font `+0x10` of the tooltip object 0x7C003C (ctor 0x42AD10), also used by
    /// the person popup's status line (0x4AB250) and the hood tooltip. Empty when missing.
    pub tip_font: Vec<spr::Sprite>,
    /// The newspaper fonts of `Organiser_load_fonts` 0x5FEDF0 ([`Sp`]: `SP_HEADLINE_FONT` `+0x1418`,
    /// `SP_TITLE_FONT` `+0x141C`, `SP_LEADER_FONT` `+0x1420`; the 640 and 800 files are byte-identical). Each is
    /// a `CText` font (0x6A2770) with the glyph spacing `+0x24` set to **0** (0x6A3310(0) after each load). Empty
    /// when missing (then the organiser font is used).
    pub sp_fonts: [Vec<spr::Sprite>; 3],
    /// Set while the organiser draws (at 800 / 1024): `Frame::text` / `text_width` then use `org_font`.
    pub use_org_font: std::cell::Cell<bool>,
    /// Text colour override (RGB) while the organiser draws: its text records' fg palette index (org_art::ink).
    /// `None`: palette colour 1.
    pub ink: std::cell::Cell<Option<u32>>,
    /// `BuildingWindow.spr`: 0..8 sack / give / pay buttons (3 states each, 26x25), 9 shop front (64x64), 10 / 11
    /// star and half star, 12..14 product pictures. Empty when the file is missing.
    pub bw: Vec<spr::Sprite>,
    /// `Sprites.spr` (0x80C818): the window frame pieces of 0x736FA0 (winframe.rs). Empty when missing.
    pub sprites: Vec<spr::Sprite>,
    /// `Buttons.spr` (message box `+0x110`, msgbox.rs): OK 10, Yes 6, No 8, Cancel 4, … (pressed = frame + 1).
    /// Empty when missing.
    pub buttons: Vec<spr::Sprite>,
    /// `WindowIcons.spr` (0x80CA24): frame 4 the street view's order-button column, 0x26..0x2A its pressed
    /// buttons, 0x2C a disabled one (street_orders.rs). Empty when missing.
    pub icons: Vec<spr::Sprite>,
}

fn map_palette(g: &GameDir, base: &[u32; 256]) -> Result<[u32; 256], String> {
    pack_palette(g, base, formats::AssetCategory::MapTiles, "Graphics/Map Graphics/map.pal")
}

fn symbol_palette(g: &GameDir, base: &[u32; 256]) -> Result<[u32; 256], String> {
    pack_palette(g, base, formats::AssetCategory::GraphicsSprites, "Graphics/map-symbols.pal")
}

fn cursor_palette(g: &GameDir, base: &[u32; 256]) -> Result<[u32; 256], String> {
    pack_palette(g, base, formats::AssetCategory::GraphicsSprites, "Graphics/cursor.pal")
}

/// A private palette for one group of pack pictures. Use game.pal without a pack or without the file.
fn pack_palette(g: &GameDir, base: &[u32; 256], category: formats::AssetCategory, name: &str) -> Result<[u32; 256], String> {
    if !g.has_pack() {
        return Ok(*base);
    }
    let path = g.path_cat(category, name).map_err(|e| e.to_string())?;
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(*base);
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let pal = Palette::parse_jasc(&text).map_err(|e| format!("{name}: {e}"))?;
    Ok(std::array::from_fn(|i| {
        let p = pal.get(i as u8);
        (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32
    }))
}

impl Art {
    pub fn compact_type(&self) -> bool {
        self.use_compact_font.get() && !self.compact_font.is_empty()
    }

    /// The organiser can supply separate large and compact faces. Other views keep the common font.
    pub fn glyphs(&self) -> &[spr::Sprite] {
        if self.compact_type() {
            &self.compact_font
        } else if self.use_org_font.get() && !self.org_font.is_empty() {
            &self.org_font
        } else {
            &self.font
        }
    }

    pub fn load(g: &GameDir) -> Result<Art, String> {
        let read = |p: &str| {
            let cat = if p.ends_with(".tyl") { formats::AssetCategory::MapTiles }
                else if p.ends_with("Font.spr") { formats::AssetCategory::Fonts }
                else { formats::AssetCategory::GraphicsSprites };
            g.read_cat(cat, p).map_err(|e| format!("{p}: {e}"))
        };
        let pal_text = String::from_utf8_lossy(&read("Graphics/game.pal")?).into_owned();
        let pal = Palette::parse_jasc(&pal_text).map_err(|e| format!("game.pal: {e}"))?;
        let mut rgb = [0u32; 256];
        for (i, c) in rgb.iter_mut().enumerate() {
            let p = pal.get(i as u8);
            *c = (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32;
        }
        let map_rgb = map_palette(g, &rgb)?;
        // Fan "up to 8 gangs" (run 82 ac): the text inks of colour slots 4..7 (building window, message log)
        sim::message_log::set_fan_inks(std::array::from_fn(|i| {
            crate::gang_colour::ink_index(&rgb, &sim::message_log::GANG_INK, 4 + i).unwrap_or(0)
        }));
        let tiles = tyl::parse_raw(&read("Graphics/Map Graphics/maptiles.tyl")?, 32).map_err(|e| e.to_string())?;
        let eco = tyl::parse_raw(&read("Graphics/Map Graphics/EcoOverlay.tyl")?, 32).map_err(|e| e.to_string())?;
        let borders = tyl::parse_counted(&read("Graphics/Map Graphics/lowborders.tyl")?, 32).map_err(|e| e.to_string())?;
        let dots = spr::parse(&read("Graphics/Dots.spr")?).map_err(|e| e.to_string())?;
        let font_data = g.read_cat(formats::AssetCategory::Fonts, "Graphics/TextFont.spr").map_err(|e| e.to_string())?;
        let font = spr::parse(&font_data).map_err(|e| e.to_string())?;
        let bw = g.read_cat(formats::AssetCategory::UiArt, "Graphics/BuildingWindow.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default();
        Ok(Art {
            print_ui: g.pack_has("Graphics/Interface/print-ui"),
            rgb,
            map_rgb,
            cursor_rgb: cursor_palette(g, &rgb)?,
            symbol_rgb: symbol_palette(g, &rgb)?,
            map_tiles: tiles.into_iter().take(0x47).map(|t| t.pixels).collect(),
            plan_courts: if g.pack_has("Graphics/Map Graphics/plan-courts.tyl") {
                read("Graphics/Map Graphics/plan-courts.tyl")?
            } else {
                Vec::new()
            },
            eco: eco.into_iter().take(0x47).map(|t| t.pixels).collect(),
            borders: borders.into_iter().map(|t| t.pixels).collect(),
            dots,
            font,
            org_font: g.read_cat(formats::AssetCategory::Fonts, "Graphics/Interface/800/Font.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            sp_fonts: ["SP_HEADLINE_FONT.spr", "SP_TITLE_FONT.spr", "SP_LEADER_FONT.spr"]
                .map(|n| g.read_cat(formats::AssetCategory::Fonts, &format!("Graphics/Interface/800/{n}")).ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default()),
            tip_font: g.read_cat(formats::AssetCategory::Fonts, "Graphics/TooltipFont.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            use_org_font: std::cell::Cell::new(false),
            compact_font: g.pack_has(crate::org_art::COMPACT_TYPE)
                .then(|| g.read_cat(formats::AssetCategory::Fonts, crate::org_art::COMPACT_TYPE).ok())
                .flatten().and_then(|bytes| spr::parse(&bytes).ok()).filter(|bank| bank.len() == 256).unwrap_or_default(),
            use_compact_font: std::cell::Cell::new(false),
            ink: std::cell::Cell::new(None),
            bw,
            sprites: g.read_cat(formats::AssetCategory::GraphicsSprites, "Graphics/Sprites.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            buttons: g.read_cat(formats::AssetCategory::UiArt, "Graphics/Buttons.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            icons: g.read_cat(formats::AssetCategory::UiArt, "Graphics/WindowIcons.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
        })
    }
}

/// The `CText` glyph spacing `+0x24` (0x6A2770 sets 1; `Organiser_load_fonts` 0x5FEDF0 sets 0 on the newspaper's
/// SP fonts through 0x6A3310, see [`Sp`]).
pub const CTEXT_SPACING: i32 = 1;

/// The newspaper's sprite fonts (`Art::sp_fonts`), drawn with glyph spacing 0 in their own colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sp {
    /// `SP_HEADLINE_FONT` (`+0x1418`): the front page's headline (`+0x3BB4`).
    Headline = 0,
    /// `SP_TITLE_FONT` (`+0x141C`): the paper's name (`+0x3BB0`) and the section title (`+0x3BBC`).
    Title = 1,
    /// `SP_LEADER_FONT` (`+0x1420`): the sub-headline (`+0x3BB8`) and the article (`+0x3BC0`).
    Leader = 2,
}

impl Sp {
    fn face(self) -> Face {
        match self {
            Sp::Headline => Face::Headline,
            Sp::Title => Face::Masthead,
            Sp::Leader => Face::Leader,
        }
    }
}

impl Art {
    /// The glyphs of an SP font and their spacing: the SP font with spacing 0, or the organiser font with its
    /// spacing 1 when the SP file is missing.
    pub fn sp(&self, which: Sp) -> (&[spr::Sprite], i32) {
        let f = &self.sp_fonts[which as usize];
        if f.is_empty() {
            (if self.org_font.is_empty() { &self.font } else { &self.org_font }, CTEXT_SPACING)
        } else {
            (f, 0)  // the original sets the SP fonts' spacing to 0 (0x6A3310 via 0x5FEDF0)
        }
    }
}

/// A frame with a clip rectangle.
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// Clip: x0, y0, x1, y1 (exclusive), always in frame pixels.
    pub clip: (i32, i32, i32, i32),
    /// The organiser's 640×480 mode (org_art.rs): positions given to the drawing calls are 800×600 "virtual"
    /// coordinates, mapped × 4/5 (640 / 800 = 480 / 600); sprites and glyphs keep their size.
    pub small: bool,
    /// A UI layer's coverage (`Frame::ui`): while set, every pixel a drawing call writes is marked, and
    /// [`Frame::blit_scaled`] copies only the marked pixels into the frame beneath (the world stays visible where the
    /// UI drew nothing). `None` on an ordinary frame.
    pub mask: Option<Vec<bool>>,
    /// A UI layer's rows that have anything drawn (`Frame::ui`): the blit skips a row that is all empty without
    /// scanning it, which is most of a mostly-transparent layer (the 2x frame cost, `--bench-frames`). `None` elsewhere.
    pub row_dirty: Option<Vec<bool>>,
    /// The sharp text option (docs/design/sharp-text.md): the text calls hand their words to this log instead of drawing
    /// them, and every other write is noted in it. `None` (the option off, and every picture that is not on its way to
    /// the window): text is drawn as always.
    pub sharp: Option<Box<sharptext::Log>>,
}

/// Shared print-kit slip in palette runs, for both live and cached labels.
/// The clipped corners leave the world visible through the colour key.
pub(crate) fn slip_runs(w: i32, h: i32, mut paint: impl FnMut(i32, i32, i32, u8)) {
    const EDGE: u8 = 0xD5;
    const PAPER: u8 = 0xF5;
    for y in 0..h {
        let inset = (2 - y.min(h - 1 - y)).max(0);
        let width = w - 2 * inset;
        if width <= 0 {
            continue;
        }
        if y == 0 || y == h - 1 || width <= 2 {
            paint(inset, y, width, EDGE);
        } else {
            paint(inset, y, 1, EDGE);
            paint(inset + 1, y, width - 2, PAPER);
            paint(w - 1 - inset, y, 1, EDGE);
        }
    }
}

impl Frame {
    pub(crate) fn print_slip(&mut self, rgb: &[u32; 256], x: i32, y: i32, w: i32, h: i32) {
        slip_runs(w, h, |dx, dy, width, ink| self.fill(x + dx, y + dy, width, 1, rgb[usize::from(ink)]));
    }

    pub fn new(w: i32, h: i32) -> Frame {
        Frame { w, h, px: vec![0; (w * h) as usize], clip: (0, 0, w, h), small: false, mask: None, row_dirty: None, sharp: None }
    }

    /// A UI layer of `w` x `h` (the hi-res UI scale's logical frame, [`crate::uiscale`]): its drawing calls mark
    /// coverage, so [`Frame::blit_scaled`] can put it over the world without erasing the pixels it did not draw.
    pub fn ui(w: i32, h: i32) -> Frame {
        Frame {
            mask: Some(vec![false; (w.max(1) * h.max(1)) as usize]),
            row_dirty: Some(vec![false; h.max(1) as usize]),
            ..Frame::new(w, h)
        }
    }

    /// A virtual position in frame pixels (unchanged unless `small`).
    pub fn map(&self, x: i32, y: i32) -> (i32, i32) {
        if self.small {
            ((x * 4).div_euclid(5), (y * 4).div_euclid(5))
        } else {
            (x, y)
        }
    }

    /// Frame pixels of the 640 mode back to virtual coordinates.
    pub fn unmap(x: i32, y: i32) -> (i32, i32) {
        ((x * 5).div_euclid(4), (y * 5).div_euclid(4))
    }

    pub fn set_clip(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let ((x0, y0), (x1, y1)) = (self.map(x0, y0), self.map(x1, y1));
        self.clip = (x0.max(0), y0.max(0), x1.min(self.w), y1.min(self.h));
    }

    pub fn reset_clip(&mut self) {
        self.clip = (0, 0, self.w, self.h);
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, c: u32) {
        let (x0, y0, x1, y1) = self.clip;
        if x >= x0 && y >= y0 && x < x1 && y < y1 {
            let i = (y * self.w + x) as usize;
            self.px[i] = c;
            if let Some(m) = &mut self.mask {
                m[i] = true;
            }
            if let Some(r) = &mut self.row_dirty {
                r[y as usize] = true;
            }
            if let Some(l) = &mut self.sharp {
                l.cover(i);
            }
        }
    }

    /// Start a new picture: with the sharp text option on, its text is written down from here. `scale`: how many times
    /// larger it is put into the frame (1: it is the frame).
    pub fn start_text(&mut self, scale: f64) {
        self.sharp = sharptext::on().then(|| Box::new(sharptext::Log::new(self.w, self.h, scale * sharptext::shown())));
    }

    /// The text of the finished picture, to be drawn over it at the window's size (`None`: all text is in the pixels).
    pub fn text_overlay(&self) -> Option<sharptext::Overlay> {
        self.sharp.as_ref().map(|l| l.overlay()).filter(|o| !o.is_empty())
    }

    /// The finished picture at its own size, its text included.
    pub fn picture(&self) -> std::borrow::Cow<'_, [u32]> {
        match self.text_overlay() {
            None => std::borrow::Cow::Borrowed(&self.px),
            Some(o) => {
                let mut px = self.px.clone();
                o.paint(&mut px, self.w, self.h, (0, 0, self.w, self.h));
                std::borrow::Cow::Owned(px)
            }
        }
    }

    /// For code that writes `px` itself: pixel `i` (y * w + x) was written, so it covers any sharp text there.
    #[inline(always)]
    pub fn cover(&mut self, i: usize) {
        if let Some(l) = &mut self.sharp {
            l.cover(i);
        }
    }

    /// [`Frame::cover`] for the pixels `x0..x1` of row `y` (inside the frame).
    pub fn cover_row(&mut self, x0: i32, y: i32, x1: i32) {
        if let Some(l) = &mut self.sharp {
            if x1 > x0 {
                l.cover_row((y * self.w + x0) as usize, (x1 - x0) as usize);
            }
        }
    }

    /// Writes `s` down as sharp text instead of drawing it: the pen's advance, or `None` when it has to be drawn (the
    /// option off, no enlargement, or the words do not fit). Pictures among the letters (the weapon and star codes)
    /// are drawn as always.
    #[allow(clippy::too_many_arguments)]
    fn write_down(&mut self, own: Option<(Face, &[u32; 256])>, font: &[spr::Sprite], spacing: i32, ink: u32, x: i32, y: i32, s: &str, extra: i32, gap: i32) -> Option<i32> {
        if !self.sharp.as_ref()?.is_on() {
            return None;
        }
        let shape = font_shape(own, font)?;
        let (mut glyphs, mut pictures) = (Vec::new(), Vec::new());
        // where the pen would be after the last letter if no space followed it
        let mut next = i32::MIN;
        let end = ctext_walk(font, spacing, s, extra, gap, |code, g, pen| {
            let (left, w) = shape.ink[usize::from(code)];
            if w > 0 {
                if sharptext::has(shape.face, code) {
                    glyphs.push(sharptext::Glyph { code, x: x + pen + left, w, first: pen != next });
                    next = pen + i32::from(g.w) + spacing + extra;
                } else {
                    pictures.push((code, pen));
                }
            }
        });
        let ink = if own.is_some() { shape.colour } else { ink };
        for &(code, pen) in &pictures {
            self.glyph(ink, &font[usize::from(code)], x + pen, y);
        }
        let text = sharptext::Text { face: shape.face, ink, base: y + shape.base, size: shape.cap as f32, clip: self.clip, glyphs: &glyphs };
        if !self.sharp.as_mut()?.add(text) {
            return None;
        }
        if self.sharp.as_ref()?.keeps_pixels() {
            // (tests: the pixels these words stand for)
            ctext_walk(font, spacing, s, extra, gap, |code, g, pen| {
                if !sharptext::has(shape.face, code) {
                    return;
                }
                let (w, h) = (i32::from(g.w), i32::from(g.h));
                for i in 0..w * h {
                    let v = g.pixels[i as usize];
                    if v != 0 {
                        self.keep(x + pen + i % w, y + i32::from(g.y) + i / w, own.map_or(ink, |(_, rgb)| rgb[usize::from(v)]));
                    }
                }
            });
        }
        Some(end)
    }

    /// A pixel the last sharp text stands for ([`sharptext::Log::keep`]), inside the clip.
    pub fn keep(&mut self, x: i32, y: i32, c: u32) {
        let (x0, y0, x1, y1) = self.clip;
        if x >= x0 && y >= y0 && x < x1 && y < y1 {
            if let Some(l) = &mut self.sharp {
                l.keep((y * self.w + x) as usize, c);
            }
        }
    }

    /// Draw the UI layer `src` into this frame at `k` times its size, centred (`k` = 1 copies in place, the
    /// identity). Only the pixels `src` actually drew are copied, so the world beneath shows through the rest.
    ///
    /// The factor is always a whole number (`uiscale::Scale`), where nearest and bilinear sampling are the *same*
    /// picture: a bilinear sample at a whole factor lands on a source pixel's centre, so `smooth` (the display's
    /// setting, [`crate::uiscale::smooth`]) changes nothing here and the fast block path serves both. A frame that is
    /// not exactly `k` times the source centres the blocks, the leftover pixels keep the world; `k` = 1 copies in
    /// place.
    pub fn blit_scaled(&mut self, src: &Frame, k: i32, _smooth: bool) {
        let k = k.max(1);
        let (ox, oy) = ((self.w - src.w * k).div_euclid(2), (self.h - src.h * k).div_euclid(2));
        let mask = src.mask.as_deref();
        // the whole layer fits without clipping about it (the normal case: the frame is `k` times it)
        let aligned = ox >= 0 && oy >= 0 && ox + src.w * k <= self.w && oy + src.h * k <= self.h;
        for sy in 0..src.h {
            // a row with nothing drawn is skipped without looking at its pixels (the layer is mostly transparent)
            if let Some(r) = &src.row_dirty {
                if !r[sy as usize] {
                    continue;
                }
            }
            let py = oy + sy * k;
            if py + k <= 0 || py >= self.h {
                continue;
            }
            let srow = (sy * src.w) as usize;
            for dy in 0..k {
                let y = py + dy;
                if y < 0 || y >= self.h {
                    continue;
                }
                let dbase = (y * self.w) as usize;
                if aligned {
                    let n = src.w as usize;
                    let d = &mut self.px[dbase + ox as usize..dbase + ox as usize + n * k as usize];
                    // a row the UI filled edge to edge (the toolbar, a panel's body): no mask per pixel
                    let full = mask.map_or(true, |m| m[srow..srow + n].iter().all(|&v| v));
                    if full && k == 2 {
                        for sx in 0..n {
                            let c = src.px[srow + sx];
                            d[2 * sx] = c;
                            d[2 * sx + 1] = c;
                        }
                    } else {
                        for sx in 0..n {
                            let i = srow + sx;
                            if mask.map_or(true, |m| m[i]) {
                                let c = src.px[i];
                                for j in 0..k.max(1) as usize {
                                    d[sx * k as usize + j] = c;
                                }
                            }
                        }
                    }
                } else {
                    for sx in 0..src.w {
                        let i = srow + sx as usize;
                        if mask.map_or(true, |m| m[i]) {
                            let c = src.px[i];
                            let x0 = ox + sx * k;
                            for j in 0..k {
                                let x = x0 + j;
                                if x >= 0 && x < self.w {
                                    self.px[dbase + x as usize] = c;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Draw the UI layer `src` over this whole frame, scaled by the fractional factor `self / src` per axis (BUGS.md
    /// GU32's Auto UI scale, [`crate::uiscale::Scale::auto`]). Only the pixels `src` drew are put down; the world
    /// shows through the rest.
    ///
    /// Sampling follows the display's setting ([`crate::uiscale::smooth`]):
    /// - sharp: frame pixel `x` shows layer pixel `floor(x * src.w / self.w)`, the mouse mapping's own formula
    ///   ([`crate::uiscale::Scale::to_logical`]), so the pixel under the pointer is the control a click reaches;
    /// - smooth: area-weighted, like the display's smooth filter: each frame pixel covers less than one layer pixel
    ///   per axis, so it takes one layer pixel, or two blended by how much of each it covers. A layer pixel the UI
    ///   did not draw contributes the world beneath instead (its weight is the world's share), so the edges of a
    ///   window blend into the street and text stays crisp (only the pixels straddling a layer pixel edge blend).
    pub fn blit_resampled(&mut self, src: &Frame, smooth: bool) {
        if src.w <= 0 || src.h <= 0 || self.w <= 0 || self.h <= 0 {
            return;
        }
        let (fw, fh, sw, sh) = (self.w as usize, self.h as usize, src.w as usize, src.h as usize);
        // per axis: the first layer index, the next one and its weight (0..=256; 0 when sharp or inside one pixel)
        let axis = |dst: usize, srcn: usize| -> (Vec<u32>, Vec<u32>, Vec<u32>) {
            let mut t = (Vec::with_capacity(dst), Vec::with_capacity(dst), Vec::with_capacity(dst));
            for d in 0..dst {
                let (a, b) = (d * srcn, (d + 1) * srcn);
                let i0 = a / dst;
                let edge = (i0 + 1) * dst;
                let w1 = if smooth && edge < b && i0 + 1 < srcn { ((b - edge) * 256 / srcn) as u32 } else { 0 };
                t.0.push(i0.min(srcn - 1) as u32);
                t.1.push((i0 + 1).min(srcn - 1) as u32);
                t.2.push(w1);
            }
            t
        };
        let ((x0s, x1s, wxs), (y0s, y1s, wys)) = (axis(fw, sw), axis(fh, sh));
        let mask = src.mask.as_deref();
        // per layer row: drawn at all (`row_dirty`), drawn edge to edge (no coverage test needed: the organiser, a
        // full-width strip), and the frame columns its drawn runs reach (a little wide: those come out undrawn)
        let dirty = |sy: usize| src.row_dirty.as_ref().map_or(true, |r| r[sy]);
        let full: Vec<bool> = (0..sh).map(|sy| dirty(sy) && mask.map_or(true, |m| m[sy * sw..(sy + 1) * sw].iter().all(|&v| v))).collect();
        let row_spans: Vec<Vec<(usize, usize)>> = (0..sh)
            .map(|sy| {
                let mut out: Vec<(usize, usize)> = Vec::new();
                if !dirty(sy) {
                    return out;
                }
                let Some(m) = mask.filter(|_| !full[sy]) else { return vec![(0, fw)] };
                let row = &m[sy * sw..(sy + 1) * sw];
                let mut x = 0;
                while x < sw {
                    let Some(a) = row[x..].iter().position(|&v| v).map(|p| x + p) else { break };
                    let b = row[a..].iter().position(|&v| !v).map_or(sw, |p| a + p);
                    let (lo, hi) = ((a * fw / sw).saturating_sub(1), ((b * fw).div_ceil(sw) + 1).min(fw));
                    match out.last_mut() {
                        Some(last) if lo <= last.1 => last.1 = hi,
                        _ => out.push((lo, hi)),
                    }
                    x = b;
                }
                out
            })
            .collect();
        let union = |a: &[(usize, usize)], b: &[(usize, usize)]| -> Vec<(usize, usize)> {
            let mut all: Vec<(usize, usize)> = a.iter().chain(b).copied().collect();
            all.sort_unstable();
            let mut out: Vec<(usize, usize)> = Vec::with_capacity(all.len());
            for (lo, hi) in all {
                match out.last_mut() {
                    Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                    _ => out.push((lo, hi)),
                }
            }
            out
        };
        if !smooth {
            // nearest: frame pixel x shows layer pixel floor(x * sw / fw), the mouse mapping's own
            for (dy, &sy) in y0s.iter().enumerate() {
                let sy = sy as usize;
                let srow = &src.px[sy * sw..(sy + 1) * sw];
                let drow = &mut self.px[dy * fw..(dy + 1) * fw];
                if full[sy] {
                    for (d, &x) in drow.iter_mut().zip(&x0s) {
                        *d = srow[x as usize];
                    }
                    continue;
                }
                let mrow = mask.map(|m| &m[sy * sw..(sy + 1) * sw]);
                for &(lo, hi) in &row_spans[sy] {
                    for (d, &x) in drow[lo..hi].iter_mut().zip(&x0s[lo..hi]) {
                        if mrow.map_or(true, |m| m[x as usize]) {
                            *d = srow[x as usize];
                        }
                    }
                }
            }
            return;
        }
        // smooth: separable. The horizontal pass makes one frame-wide row per layer row: the colour premultiplied by
        // coverage (a layer pixel the UI did not draw is 0, `Frame::clear`, so it adds nothing) packed 0x00RRGGBB, and
        // the drawn share 0..=256. Lanes: red and blue together (0x00RR00BB), green alone, 8 spare bits each.
        let lerp = |c0: u32, c1: u32, w0: u32, w1: u32| -> u32 {
            ((c0 & 0xFF00FF) * w0 + (c1 & 0xFF00FF) * w1) >> 8 & 0xFF00FF | ((c0 & 0x00FF00) * w0 + (c1 & 0x00FF00) * w1) >> 8 & 0x00FF00
        };
        let horizontal = |sy: usize, h: &mut [u32], al: &mut [u32]| {
            let srow = &src.px[sy * sw..(sy + 1) * sw];
            if full[sy] {
                for (((o, &x0), &x1), &w1) in h.iter_mut().zip(&x0s).zip(&x1s).zip(&wxs) {
                    *o = lerp(srow[x0 as usize], srow[x1 as usize], 256 - w1, w1);
                }
                al.fill(256);
                return;
            }
            // undrawn columns: no colour and no coverage (a stale colour would leak into the vertical blend)
            h.fill(0);
            al.fill(0);
            let mrow = mask.map(|m| &m[sy * sw..(sy + 1) * sw]);
            for &(lo, hi) in &row_spans[sy] {
                for dx in lo..hi {
                    let (x0, x1, w1) = (x0s[dx] as usize, x1s[dx] as usize, wxs[dx]);
                    let w0 = 256 - w1;
                    let (m0, m1) = mrow.map_or((1, 1), |m| (u32::from(m[x0]), u32::from(m[x1])));
                    h[dx] = lerp(srow[x0], srow[x1], w0, w1);
                    al[dx] = m0 * w0 + m1 * w1;
                }
            }
        };
        // One band of frame rows starting at `first`, with two cached horizontal rows (the layer rows `y0` and `y1`
        // of the frame row being made).
        let band = |first: usize, out: &mut [u32]| {
            let mut cache: [(usize, Vec<u32>, Vec<u32>); 2] = [(usize::MAX, vec![0; fw], vec![0; fw]), (usize::MAX, vec![0; fw], vec![0; fw])];
            for (i, drow) in out.chunks_exact_mut(fw).enumerate() {
                let dy = first + i;
                let (y0, y1, wy) = (y0s[dy] as usize, y1s[dy] as usize, wys[dy]);
                let use1 = wy > 0 && y1 != y0;
                if row_spans[y0].is_empty() && (!use1 || row_spans[y1].is_empty()) {
                    continue;
                }
                for (k, sy) in [(0usize, y0), (1, y1)] {
                    if k == 1 && !use1 {
                        break;
                    }
                    // reuse a cached row (the previous frame row's second row is often this one's first)
                    if cache[k].0 != sy {
                        if cache[1 - k].0 == sy {
                            cache.swap(0, 1);
                        } else {
                            let (_, h, al) = &mut cache[k];
                            horizontal(sy, h, al);
                            cache[k].0 = sy;
                        }
                    }
                }
                let (w0, w1) = (256 - wy, wy);
                let [(_, h0, al0), (_, h1, al1)] = &cache;
                // both rows drawn edge to edge: a plain bilinear row (no coverage, the world fully hidden)
                if full[y0] && (!use1 || full[y1]) {
                    if use1 {
                        for (d, (&a, &b)) in drow.iter_mut().zip(h0.iter().zip(h1.iter())) {
                            *d = lerp(a, b, w0, w1);
                        }
                    } else {
                        drow.copy_from_slice(h0);
                    }
                    continue;
                }
                let spans = if use1 { union(&row_spans[y0], &row_spans[y1]) } else { row_spans[y0].clone() };
                for &(lo, hi) in &spans {
                    for dx in lo..hi {
                        let (c, a) = if use1 { (lerp(h0[dx], h1[dx], w0, w1), (al0[dx] * w0 + al1[dx] * w1) >> 8) } else { (h0[dx], al0[dx]) };
                        if a == 0 {
                            continue;
                        }
                        let d = &mut drow[dx];
                        if a >= 256 {
                            *d = c;
                        } else {
                            // the world beneath shows through by the undrawn share; per channel, saturated (the
                            // rounding of the two shares can reach 256)
                            let world = lerp(*d, 0, 256 - a, 0);
                            let ch = |sh: u32| ((c >> sh & 0xFF) + (world >> sh & 0xFF)).min(0xFF) << sh;
                            *d = ch(16) | ch(8) | ch(0);
                        }
                    }
                }
            }
        };
        // a big, mostly drawn layer (the organiser at 1440p is ~4 M frame pixels) is split into bands on a few
        // threads; a mostly empty one (the street's chrome) is cheap and stays on this one
        let drawn_rows = row_spans.iter().filter(|r| !r.is_empty()).count();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
        if threads > 1 && fw * fh >= 1 << 20 && full.iter().filter(|&&f| f).count() * 4 >= drawn_rows.max(1) {
            let rows_per = fh.div_ceil(threads);
            std::thread::scope(|sc| {
                for (i, chunk) in self.px.chunks_mut(rows_per * fw).enumerate() {
                    let band = &band;
                    sc.spawn(move || band(i * rows_per, chunk));
                }
            });
        } else {
            band(0, &mut self.px);
        }
    }

    /// Empty the frame (and its coverage mask): the reused UI layer of [`crate::uiscale::with_ui_layer`].
    pub fn clear(&mut self) {
        self.px.fill(0);
        if let Some(m) = &mut self.mask {
            m.fill(false);
        }
        if let Some(r) = &mut self.row_dirty {
            r.fill(false);
        }
        self.clip = (0, 0, self.w, self.h);
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x, y, w, h) = if self.small && w > 0 && h > 0 {
            let ((ax, ay), (bx, by)) = (self.map(x, y), self.map(x + w, y + h));
            (ax, ay, (bx - ax).max(1), (by - ay).max(1))
        } else {
            (x, y, w, h)
        };
        let (x0, y0, x1, y1) = self.clip;
        if let Some(r) = &mut self.row_dirty {
            for yy in y.max(y0)..(y + h).min(y1) {
                r[yy as usize] = true;
            }
        }
        for yy in y.max(y0)..(y + h).min(y1) {
            let row = (yy * self.w) as usize;
            for xx in x.max(x0)..(x + w).min(x1) {
                let i = row + xx as usize;
                self.px[i] = c;
                if let Some(m) = &mut self.mask {
                    m[i] = true;
                }
            }
            self.cover_row(x.max(x0), yy, (x + w).min(x1));
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.fill(x, y, w, 1, c);
        self.fill(x, y + h - 1, w, 1, c);
        self.fill(x, y, 1, h, c);
        self.fill(x + w - 1, y, 1, h, c);
    }

    /// A square palette tile, every pixel opaque (the city plan's blocks are drawn like this).
    pub fn tile(&mut self, rgb: &[u32; 256], px: &[u8], size: i32, x: i32, y: i32) {
        crate::placeholder_trace::note(px, size, size);
        let (x, y) = self.map(x, y);
        let (x0, y0, x1, y1) = self.clip;
        for r in (y0 - y).max(0)..size.min(y1 - y) {
            let row = ((y + r) * self.w) as usize;
            if let Some(rd) = &mut self.row_dirty {
                rd[(y + r) as usize] = true;
            }
            for c in (x0 - x).max(0)..size.min(x1 - x) {
                let i = row + (x + c) as usize;
                self.px[i] = rgb[px[(r * size + c) as usize] as usize];
                if let Some(m) = &mut self.mask {
                    m[i] = true;
                }
            }
            self.cover_row(x + (x0 - x).max(0), y + r, x + size.min(x1 - x));
        }
    }

    /// A square palette tile with index 0 transparent.
    pub fn tile_keyed(&mut self, rgb: &[u32; 256], px: &[u8], size: i32, x: i32, y: i32) {
        crate::placeholder_trace::note(px, size, size);
        let (x, y) = self.map(x, y);
        let (x0, y0, x1, y1) = self.clip;
        for r in (y0 - y).max(0)..size.min(y1 - y) {
            let row = ((y + r) * self.w) as usize;
            if let Some(rd) = &mut self.row_dirty {
                rd[(y + r) as usize] = true;
            }
            for c in (x0 - x).max(0)..size.min(x1 - x) {
                let v = px[(r * size + c) as usize];
                if v != 0 {
                    let i = row + (x + c) as usize;
                    self.px[i] = rgb[v as usize];
                    if let Some(m) = &mut self.mask {
                        m[i] = true;
                    }
                    if let Some(l) = &mut self.sharp {
                        l.cover(i);
                    }
                }
            }
        }
    }

    /// A sprite with its frame's top-left at (x, y); index 0 is transparent.
    pub fn sprite(&mut self, rgb: &[u32; 256], s: &spr::Sprite, x: i32, y: i32) {
        crate::placeholder_trace::note(&s.pixels, i32::from(s.w), i32::from(s.h));
        let (x, y) = self.map(x, y);
        let (w, h) = (i32::from(s.w), i32::from(s.h));
        for r in 0..h {
            for c in 0..w {
                let v = s.pixels[(r * w + c) as usize];
                if v != 0 {
                    self.put(x + i32::from(s.x) + c, y + i32::from(s.y) + r, rgb[v as usize]);
                }
            }
        }
    }

    /// Text in `Art::glyphs` (`TextFont.spr`, or the organiser font `Font.spr`, both `CText` fonts loaded by
    /// 0x6A2770) with the metrics of 0x6A31E0 / 0x6A29A0 ([`Frame::ctext_width`]): a glyph advances by its pixel
    /// width + 1 and is drawn at the pen (its x offset unused), a space advances 4. Drawn in `art.ink` (the
    /// organiser's record colour, org_art::ink), else palette colour 1. Returns the x after the text.
    pub fn text(&mut self, art: &Art, x: i32, y: i32, s: &str) -> i32 {
        self.text_spaced(art, x, y, s, 0)
    }

    /// [`Frame::text`] with `extra` pixels added to every glyph's and space's advance (negative: tighter, the
    /// front end's small buttons, mainmenu.rs; not in the original, whose menus use Arial).
    pub fn text_spaced(&mut self, art: &Art, x: i32, y: i32, s: &str, extra: i32) -> i32 {
        self.text_run(art, x, y, s, extra, 0)
    }

    /// [`Frame::text`] with the justification extra of 0x6A2F60 (the own-colours path of 0x6A29A0, taken when
    /// both colours are -1): `gap` pixels added to the advance of every space, tab and code 1. The per-line value
    /// comes from [`flow`]. The only texts with colours -1 / -1 are the newspaper's five SP-font texts (records
    /// `+0x1408 +0x4E/+0xE6/+0xFA/+0x10E/+0x122/+0x190/+0x21E`, fg = bg = 0xFF), drawn by [`Frame::sp_text`];
    /// the other organiser text records have bg 0, so this mask-ink variant is kept for completeness.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn text_justified(&mut self, art: &Art, x: i32, y: i32, s: &str, gap: i32) -> i32 {
        self.text_run(art, x, y, s, 0, gap)
    }

    fn trace_ink(font: &[spr::Sprite], x: i32, y: i32, s: &str, extra: i32, gap: i32) {
        // Geometry only. Measure actual ink before clipping, including glyph bearings.
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TRACE.get_or_init(|| std::env::var_os("GOC_ORG_DRAWS").is_some()) {
            let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            ctext_run(font, CTEXT_SPACING, s, extra, gap, |g, pen| {
                let w = i32::from(g.w);
                for (i, &pixel) in g.pixels.iter().enumerate() {
                    if pixel != 0 && w > 0 {
                        let dx = pen + i as i32 % w;
                        let dy = i32::from(g.y) + i as i32 / w;
                        left = left.min(dx);
                        top = top.min(dy);
                        right = right.max(dx + 1);
                        bottom = bottom.max(dy + 1);
                    }
                }
            });
            if left < right {
                eprintln!("INK {x} {y} {left} {top} {right} {bottom}");
            }
        }
    }

    fn text_run(&mut self, art: &Art, x: i32, y: i32, s: &str, extra: i32, gap: i32) -> i32 {
        if self.small {
            // Glyphs at their own size from the mapped start; the end goes back to virtual coordinates.
            let (sx, sy) = self.map(x, y);
            self.small = false;
            let end = self.text_run(art, sx, sy, s, extra, gap);
            self.small = true;
            return x + Frame::unmap(end - sx, 0).0;
        }
        Self::trace_ink(art.glyphs(), x, y, s, extra, gap);
        // The font files are 1-bit masks (TextFont pixels 1, Interface Font.spr pixels 255); the original colours
        // them per text record (byte +8 = fg palette index, +9 = bg, see org_art::ink).
        let ink = art.ink.get().unwrap_or(art.rgb[1]);
        if let Some(end) = self.write_down(None, art.glyphs(), CTEXT_SPACING, ink, x, y, s, extra, gap) {
            return x + end;
        }
        x + ctext_run(art.glyphs(), CTEXT_SPACING, s, extra, gap, |g, pen| self.glyph(ink, g, x + pen, y))
    }

    /// Text in an SP font as the own-colours path 0x6A2F60 draws it (0x6A29A0 with fg = bg = 0xFF, the newspaper's
    /// text records): each glyph's non-zero pixels as they are (book palette `rgb`) at (pen x, y + glyph y), a
    /// glyph advancing by its width + `spacing`, a space by 4 + `gap`. Handles the 640 frame like
    /// [`Frame::text`] (glyphs at their own size from the mapped start). Returns the x after the text.
    /// `which`: the font's place in the paper (it picks the sharp text's typeface).
    #[allow(clippy::too_many_arguments)]
    pub fn sp_text(&mut self, which: Sp, font: &[spr::Sprite], spacing: i32, rgb: &[u32; 256], x: i32, y: i32, s: &str, gap: i32) -> i32 {
        if self.small {
            let (sx, sy) = self.map(x, y);
            self.small = false;
            let end = self.sp_text(which, font, spacing, rgb, sx, sy, s, gap);
            self.small = true;
            return x + Frame::unmap(end - sx, 0).0;
        }
        if let Some(end) = self.write_down(Some((which.face(), rgb)), font, spacing, 0, x, y, s, 0, gap) {
            return x + end;
        }
        x + ctext_run(font, spacing, s, 0, gap, |g, pen| {
            let (w, h) = (i32::from(g.w), i32::from(g.h));
            for r in 0..h {
                for c in 0..w {
                    let v = g.pixels[(r * w + c) as usize];
                    if v != 0 {
                        self.put(x + pen + c, y + i32::from(g.y) + r, rgb[usize::from(v)]);
                    }
                }
            }
        })
    }

    /// A glyph's set pixels in one colour at (x, y + glyph y): the `CText` draw (0x6A29A0), x offset unused.
    /// Pack-only wage slip: align the visible ink, not the glyph cells, in a physical-pixel row.
    /// Keep normal tracking unless the amount is long; squeeze only if even closed spacing won't fit.
    pub fn amount(&mut self, font: &[spr::Sprite], ink: u32, text: &str, row: (i32, i32, i32, i32)) {
        let (left, top, width, height) = row;
        if width <= 0 || height <= 0 { return; }
        let spacing = i32::from(Self::ctext_width(font, text) - CTEXT_SPACING <= width);
        let mut dots = Vec::new();
        ctext_run(font, spacing, text, 0, 0, |g, pen| {
            for y in 0..i32::from(g.h) {
                for x in 0..i32::from(g.w) {
                    if g.pixels[(y * i32::from(g.w) + x) as usize] != 0 {
                        dots.push((pen + x, i32::from(g.y) + y));
                    }
                }
            }
        });
        let Some(&(x0, y0)) = dots.first() else { return };
        let (l, t, r, b) = dots.iter().fold((x0, y0, x0, y0), |(l, t, r, b), &(x, y)| {
            (l.min(x), t.min(y), r.max(x), b.max(y))
        });
        let y0 = top + (height - (b - t + 1)).max(0) / 2;
        for (x, y) in dots {
            let dx = (r - x) * (width - 1) / (r - l).max(width - 1).max(1);
            let dy = (y - t) * (height - 1) / (b - t).max(height - 1).max(1);
            self.put(left + width - 1 - dx, y0 + dy, ink);
        }
    }

    fn glyph(&mut self, ink: u32, g: &spr::Sprite, x: i32, y: i32) {
        let (w, h) = (i32::from(g.w), i32::from(g.h));
        for r in 0..h {
            for c in 0..w {
                if g.pixels[(r * w + c) as usize] != 0 {
                    self.put(x + c, y + i32::from(g.y) + r, ink);
                }
            }
        }
    }

    /// Text in a `CText` font (0x6A2770: `TextFont.spr`, `TooltipFont.spr`) as 0x6A29A0 draws it with a
    /// transparent background: each glyph's pixels at (pen x, y + glyph y), the glyph's own x offset and frame
    /// width unused; see [`Frame::ctext_width`] for the advance. Returns the pen x after the text. Ignores
    /// `small`.
    pub fn ctext(&mut self, font: &[spr::Sprite], ink: u32, x: i32, y: i32, s: &str) -> i32 {
        Self::trace_ink(font, x, y, s, 0, 0);
        if let Some(end) = self.write_down(None, font, CTEXT_SPACING, ink, x, y, s, 0, 0) {
            return x + end;
        }
        x + ctext_run(font, CTEXT_SPACING, s, 0, 0, |g, pen| self.glyph(ink, g, x + pen, y))
    }

    /// Width of `s` in a `CText` font (0x6A31E0): a glyph advances by its pixel width (spr `w`) + the font's
    /// spacing `+0x24` (1, set by the loader 0x6A2770), a space by 4, a tab to 15 − (x & 15) (16 when that is 0),
    /// code 1 to the next multiple of 16 of its own stop counter, code 2 skips the next byte.
    pub fn ctext_width(font: &[spr::Sprite], s: &str) -> i32 {
        ctext_run(font, CTEXT_SPACING, s, 0, 0, |_, _| {})
    }

    /// [`Frame::ctext_width`] with the font's own glyph spacing `+0x24` (0 for the SP fonts).
    pub fn ctext_width_sp(font: &[spr::Sprite], spacing: i32, s: &str) -> i32 {
        ctext_run(font, spacing, s, 0, 0, |_, _| {})
    }

    /// Width of `s` as [`Frame::text`] draws it (0x6A31E0 in the current font).
    pub fn text_width(art: &Art, s: &str) -> i32 {
        Frame::ctext_width(art.glyphs(), s)
    }
}

/// The pen walk shared by 0x6A31E0 (width), 0x6A29A0 (draw) and 0x6A2F60 (own-colours draw): calls `draw(glyph,
/// pen)` for each glyph and returns the final pen. `extra` is added to every glyph's and space's advance (the
/// front end's tighter captions, not original), `gap` to every space, tab and code 1 (0x6A2F60's justification).
fn ctext_run(font: &[spr::Sprite], spacing: i32, s: &str, extra: i32, gap: i32, mut draw: impl FnMut(&spr::Sprite, i32)) -> i32 {
    ctext_walk(font, spacing, s, extra, gap, |_, g, pen| draw(g, pen))
}

/// [`ctext_run`] with each glyph's code as well.
fn ctext_walk(font: &[spr::Sprite], spacing: i32, s: &str, extra: i32, gap: i32, mut draw: impl FnMut(u8, &spr::Sprite, i32)) -> i32 {
    let mut pen = 0;
    let mut bytes = s.chars().map(|ch| if (ch as u32) < 256 { ch as u8 } else { b'?' });
    let mut stop = 0;
    while let Some(b) = bytes.next() {
        let adv = match b {
            b' ' => 4 + extra + gap,
            9 => {
                gap + match 0xF - (pen & 0xF) {
                    0 => 0x10,
                    n => n,
                }
            }
            1 => {
                stop += 0x10;
                gap + (stop - pen).max(0)
            }
            2 => {
                bytes.next();
                0
            }
            _ => {
                let Some(g) = font.get(usize::from(b)) else { continue };
                draw(b, g, pen);
                i32::from(g.w) + spacing + extra
            }
        };
        pen += adv;
    }
    pen
}

/// What the sharp text needs to know of a sprite font, measured from its glyphs.
struct FontShape {
    face: Face,
    /// The height of the capital H, and the row below it (the baseline).
    cap: i32,
    base: i32,
    /// Per code: the ink's first column and its width.
    ink: Vec<(i32, i32)>,
    /// The colour of the strokes of a font with its own colours.
    colour: u32,
}

/// The shape of `font`, kept between calls (a font does not change once it is loaded). `own`: a newspaper font, whose
/// glyphs are pictures with a pale edge; only their dark strokes count.
fn font_shape(own: Option<(Face, &[u32; 256])>, font: &[spr::Sprite]) -> Option<std::rc::Rc<FontShape>> {
    type Key = (usize, usize, usize, [i16; 3]);
    std::thread_local! {
        static SHAPES: std::cell::RefCell<Vec<(Key, Option<std::rc::Rc<FontShape>>)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let h = font.get(usize::from(b'H'))?;
    let key: Key = (font.as_ptr() as usize, font.len(), h.pixels.as_ptr() as usize, [h.w, h.h, h.y]);
    SHAPES.with(|c| {
        let mut kept = c.borrow_mut();
        if let Some((_, s)) = kept.iter().find(|(k, _)| *k == key) {
            return s.clone();
        }
        let s = measure_font(own, font).map(std::rc::Rc::new);
        if kept.len() >= 16 {
            kept.clear();
        }
        kept.push((key, s.clone()));
        s
    })
}

fn measure_font(own: Option<(Face, &[u32; 256])>, font: &[spr::Sprite]) -> Option<FontShape> {
    let dark = |v: u8| match own {
        None => v != 0,
        Some((_, rgb)) => {
            let c = rgb[usize::from(v)];
            v != 0 && (c >> 16 & 0xFF) + (c >> 8 & 0xFF) + (c & 0xFF) < 3 * 100
        }
    };
    let columns = |g: &spr::Sprite| {
        let (w, h) = (g.w.max(0) as usize, g.h.max(0) as usize);
        let inked = |x: &usize| (0..h).any(|y| dark(g.pixels[y * w + x]));
        match ((0..w).find(inked), (0..w).rfind(inked)) {
            (Some(a), Some(b)) => (a as i32, (b - a) as i32 + 1),
            _ => (0, 0),
        }
    };
    let ink: Vec<(i32, i32)> = (0..256).map(|c| font.get(c).map_or((0, 0), columns)).collect();
    let h = font.get(usize::from(b'H'))?;
    let (hw, hh) = (h.w.max(0) as usize, h.h.max(0) as usize);
    let row = |y: &usize| (0..hw).filter(|x| dark(h.pixels[y * hw + x])).count() * 4 >= hw.max(1);
    let (top, bottom) = ((0..hh).find(row)?, (0..hh).rfind(row)?);
    let (cap, base) = ((bottom - top) as i32 + 1, i32::from(h.y) + bottom as i32 + 1);
    // (the blackletter H is a slim one: the other capitals of the masthead stand an eighth taller)
    let cap = if matches!(own, Some((Face::Masthead, _))) { cap * 9 / 8 } else { cap };
    let mut colour = 0;
    let face = match own {
        Some((face, rgb)) => {
            // the commonest dark colour is the stroke's
            let mut n = [0u32; 256];
            font.iter().flat_map(|g| &g.pixels).filter(|&&v| dark(v)).for_each(|&v| n[usize::from(v)] += 1);
            colour = rgb[(0..256).max_by_key(|&i| n[i])?];
            face
        }
        None => {
            let wide: i32 = (b'A'..=b'Z').map(|c| ink[usize::from(c)].1).sum();
            match (cap, wide * 100 / (26 * cap)) {
                (..=7, _) => Face::Tooltip,
                (_, ..=74) => Face::Organiser,
                _ => Face::Window,
            }
        }
    };
    Some(FontShape { face, cap, base, ink, colour })
}

/// The line breaking of `Text_flow` 0x6A3380 for a text that starts at the left edge of a `width`-pixel line:
/// returns each line with its justification extra (the `gap` of [`Frame::text_justified`]).
/// - Space, tab, code 1, code 2 (with its colour byte) and the end of the text are break points. At each one the
///   line so far (without the break character) is measured; if it is wider than `width`, the line is cut at the
///   previous break point (that break character dropped) and the scan restarts after it. The extra of such a
///   line is (`width` − its width) / the number of break points that fitted, the dropped one included (a line of
///   three words divides its slack by three although it has two gaps).
/// - A newline ends the line; it overflows when its width is `>=` `width` (the break points use `>`). A line
///   that fits gets (`width` − width) / the break points before it, 0 when that is over 16; an overflowing one is
///   cut at the previous break point with extra 0 (the rest rescanned).
/// - The last line has extra 0.
///
/// Deviation: a word wider than the line with no earlier break point on its line makes the original loop
/// forever (or draw empty lines); here it ends a line of its own.
pub fn flow(font: &[spr::Sprite], text: &str, width: i32) -> Vec<(String, i32)> {
    flow_sp(font, CTEXT_SPACING, text, width)
}

/// [`flow`] in a font with glyph spacing `spacing` (the SP fonts: 0).
pub fn flow_sp(font: &[spr::Sprite], spacing: i32, text: &str, width: i32) -> Vec<(String, i32)> {
    flow_sp_with_breaks(font, spacing, text, width, |_| true)
}

/// As in flow_sp, but allow the caller to keep a space and the following word on the same line.
pub fn flow_sp_with_breaks(font: &[spr::Sprite], spacing: i32, text: &str, width: i32, can_break: impl Fn(&[char]) -> bool) -> Vec<(String, i32)> {
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let seg = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    // line start, the scan position after the last break point that fitted, break points that fitted, the
    // width of the line up to that break point
    let (mut start, mut fit, mut gaps, mut fit_w) = (0usize, None::<usize>, 0i32, 0i32);
    // A protected space still takes justification once its whole phrase fits.
    let mut protected = 0;
    let mut i = 0;
    while i <= n {
        let c = cs.get(i).copied().unwrap_or('\0');
        match c {
            ' ' if !can_break(&cs[i + 1..]) => {
                protected += 1;
                i += 1;
            }
            ' ' | '\t' | '\u{1}' | '\u{2}' | '\0' => {
                let end = if c == '\u{2}' { (i + 2).min(n) } else { i };
                i = if c == '\u{2}' { i + 2 } else { i + 1 };
                let w = Frame::ctext_width_sp(font, spacing, &seg(start, end));
                if w > width {
                    if let Some(b) = fit.filter(|&b| b > start) {
                        out.push((seg(start, b - 1), (width - fit_w) / gaps));
                        start = b;
                        i = b;
                    } else if c != '\0' {
                        // deviation (see above): the over-wide word ends its own line
                        out.push((seg(start, end), 0));
                        start = i.min(n);
                    }
                    fit = None;
                    gaps = 0;
                } else {
                    gaps += 1 + protected;
                    fit = Some(i);
                    fit_w = w;
                }
                protected = 0;
            }
            '\n' => {
                i += 1;
                let w = Frame::ctext_width_sp(font, spacing, &seg(start, i - 1));
                gaps += protected;
                protected = 0;
                if w >= width {
                    if let Some(b) = fit.filter(|&b| b > start) {
                        out.push((seg(start, b - 1), 0));
                        start = b;
                        i = b;
                        fit = None;
                        gaps = 0;
                        continue;
                    }
                }
                let extra = if gaps > 0 { (width - w) / gaps } else { 0 };
                out.push((seg(start, i - 1), if extra > 16 { 0 } else { extra }));
                start = i;
                fit = None;
                gaps = 0;
            }
            _ => i += 1,
        }
    }
    out.push((seg(start.min(n), n), 0));
    out
}

/// The lines of a text drawn as several `pieces`, one call of `Text_flow` 0x6A3380 each: every call goes on where the pen
/// stopped, and the end of a piece is a break point like a space, only that no character is dropped there. So what is
/// drawn stays on its line, and the first word of the next piece goes down alone when it does not fit.
pub fn flow_pieces(font: &[spr::Sprite], pieces: &[&str], width: i32) -> Vec<String> {
    let (mut out, mut line, mut pen) = (Vec::new(), String::new(), 0);
    for p in pieces {
        let cs: Vec<char> = p.chars().collect();
        let n = cs.len();
        let seg = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
        let wide = |a: usize, b: usize| Frame::ctext_width_sp(font, CTEXT_SPACING, &seg(a, b));
        // as in [`flow_sp`]: the start of this piece's part of the line, the scan position after the last break point
        // that fitted
        let (mut start, mut i, mut fit) = (0usize, 0usize, None::<usize>);
        while i <= n {
            let c = cs.get(i).copied().unwrap_or('\0');
            if !matches!(c, ' ' | '\t' | '\u{1}' | '\u{2}' | '\0' | '\n') {
                i += 1;
                continue;
            }
            let (end, next) = if c == '\u{2}' { ((i + 2).min(n), i + 2) } else { (i, i + 1) };
            let w = pen + wide(start, end);
            if if c == '\n' { w < width } else { w <= width } {
                i = next;
                if c == '\n' {
                    out.push(std::mem::take(&mut line) + &seg(start, end));
                    (start, pen, fit) = (i, 0, None);
                } else {
                    fit = Some(i);
                }
                continue;
            }
            if let Some(b) = fit.filter(|&b| b > start) {
                line += &seg(start, b - 1);
                (start, i) = (b, b);
            } else if pen > 0 {
                i = start;
            } else {
                // a word wider than the line ends a line of its own (see [`flow`])
                i = next;
                if c == '\0' {
                    break;
                }
                line += &seg(start, end);
                start = i.min(n);
            }
            out.push(std::mem::take(&mut line));
            (pen, fit) = (0, None);
        }
        let start = start.min(n);
        line += &seg(start, n);
        pen += wide(start, n);
    }
    out.push(line);
    out
}

/// [`flow`] without the extras, in the current font of `art` (every caller draws with a colour, so no line is
/// justified, as in the original).
pub fn flow_lines(art: &Art, text: &str, width: i32) -> Vec<String> {
    flow(art.glyphs(), text, width).into_iter().map(|(l, _)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `map.pal` of an art pack recolours only the map pictures: no pack, or a pack without the file, keeps `game.pal`;
    /// a pack with the file reads its 256 entries; a broken file is an error. (A private folder, no game files.)
    #[test]
    fn map_palette_is_optional_and_pack_only() {
        let root = std::env::temp_dir().join(format!("opengoc-map-pal-test-{}", std::process::id()));
        let tiles = root.join("Graphics/Map Graphics");
        std::fs::create_dir_all(&tiles).unwrap();
        let base = [0x00AA_BBCCu32; 256];
        let plain = GameDir::new(&root);
        assert_eq!(map_palette(&plain, &base).unwrap(), base, "no pack");
        let strict = GameDir::new(&root).with_pack(&root, true);
        assert_eq!(map_palette(&strict, &base).unwrap(), base, "a pack without the file");
        let mut text = String::from("JASC-PAL\n0100\n256\n");
        for i in 0..256 {
            text.push_str(&format!("{} {} {}\n", i, 255 - i, 7));
        }
        std::fs::write(tiles.join("map.pal"), &text).unwrap();
        let got = map_palette(&strict, &base).unwrap();
        assert_eq!((got[0], got[1], got[255]), (0x0000_FF07, 0x0001_FE07, 0x00FF_0007));
        assert_eq!(cursor_palette(&strict, &base).unwrap(), base, "map colours must not leak into the cursor");
        let symbols = root.join("Graphics/map-symbols.pal");
        assert_eq!(symbol_palette(&strict, &base).unwrap(), base);
        std::fs::write(&symbols, &text).unwrap();
        assert_eq!(symbol_palette(&plain, &base).unwrap(), base);
        assert_eq!(symbol_palette(&strict, &base).unwrap(), got);
        assert_eq!(cursor_palette(&strict, &base).unwrap(), base);
        let cursors = root.join("Graphics/cursor.pal");
        std::fs::write(&cursors, &text).unwrap();
        assert_eq!(cursor_palette(&plain, &base).unwrap(), base, "no pack");
        assert_eq!(cursor_palette(&strict, &base).unwrap(), got);
        std::fs::write(&cursors, "not a palette").unwrap();
        assert!(cursor_palette(&strict, &base).is_err());
        std::fs::write(tiles.join("map.pal"), "not a palette").unwrap();
        assert!(map_palette(&strict, &base).is_err(), "a malformed file is reported");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The organiser font switch: `Interface/800/Font.spr` ('A' 9 x 11 at y 5, pixels 255) while the organiser
    /// draws, `TextFont.spr` ('A' 9 x 9 at y 3, pixels 1) otherwise; both drawn as masks in one ink.
    #[test]
    fn organiser_font_switch() {
        let Ok(g) = GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Ok(art) = Art::load(&g) else { return };
        let a = |art: &Art| art.glyphs().get(b'A' as usize).map(|s| (s.w, s.h, s.y));
        assert_eq!(a(&art), Some((9, 9, 3)));
        let w0 = Frame::text_width(&art, "Wide sample");
        art.use_org_font.set(true);
        assert_eq!(a(&art), Some((9, 11, 5)));
        let w1 = Frame::text_width(&art, "Wide sample");
        art.use_org_font.set(false);
        assert_ne!(w1, w0, "widths follow the font");
        // Mask drawing: the 255-valued glyph pixels come out in palette colour 1.
        let mut f = Frame::new(40, 30);
        art.use_org_font.set(true);
        f.text(&art, 0, 0, "A");
        art.use_org_font.set(false);
        let ink = art.rgb[1];
        assert!(f.px.iter().any(|&p| p == ink));
        assert!(f.px.iter().all(|&p| p == 0 || p == ink));
    }

    #[test]
    fn pay_ink_fits_both_rows() {
        // Synthetic face with blank side bearings and a displaced baseline.
        let glyph = spr::Sprite { w: 7, h: 8, x: 0, y: 2, frame_w: 7, frame_h: 10,
            pixels: [0, 1, 1, 1, 1, 1, 0].repeat(8) };
        let font = vec![glyph; 128];
        for (width, height) in [(31, 14), (40, 18)] {
            for text in ["$1", "$123", "$32767", "$-32768"] {
                let mut f = Frame::new(60, 32);
                f.amount(&font, 1, text, (5, 3, width, height));
                let dots = f.px.iter().enumerate().filter(|(_, c)| **c != 0).map(|(i, _)| (i as i32 % 60, i as i32 / 60));
                assert_eq!(dots.clone().map(|(x, _)| x).max(), Some(5 + width - 1));
                assert!(dots.clone().all(|(x, _)| x >= 5));
                assert_eq!(dots.clone().map(|(_, y)| y).min(), Some(3 + (height - 8) / 2));
                assert_eq!(dots.map(|(_, y)| y).max(), Some(3 + (height - 8) / 2 + 7));
            }
        }
    }

    /// `Frame::text` uses the `CText` metrics (0x6A31E0 / 0x6A29A0) in both fonts: 'C' advances by its pixel
    /// width + 1 (TextFont 9, was 11 with the frame width), a space by 4, and the glyph's first column is drawn at
    /// the pen (no x offset).
    #[test]
    fn text_uses_ctext_metrics() {
        let Ok(g) = GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Ok(art) = Art::load(&g) else { return };
        for org in [false, true] {
            art.use_org_font.set(org);
            let c = &art.glyphs()[b'C' as usize];
            assert_eq!(Frame::text_width(&art, "C"), i32::from(c.w) + 1);
            assert_eq!(Frame::text_width(&art, "C C"), 2 * (i32::from(c.w) + 1) + 4);
            assert_eq!(Frame::text_width(&art, "Gangster pool"), Frame::ctext_width(art.glyphs(), "Gangster pool"));
            let mut f = Frame::new(60, 40);
            art.ink.set(Some(0xFFFFFF));
            let end = f.text(&art, 5, 0, "C");
            art.ink.set(None);
            assert_eq!(end, 5 + i32::from(c.w) + 1);
            let col0 = (0..i32::from(c.w)).find(|&x| (0..i32::from(c.h)).any(|y| c.pixels[(y * i32::from(c.w) + x) as usize] != 0)).unwrap();
            let left = (0..60).find(|&x| (0..40).any(|y| f.px[(y * 60 + x) as usize] != 0)).unwrap();
            assert_eq!(left, 5 + col0);
        }
        art.use_org_font.set(false);
        assert_eq!(Frame::text_width(&art, "C"), 9);
    }

    /// `Text_flow` 0x6A3380's breaks and justification extras, with a font of 5-px glyphs (advance 6, space 4).
    #[test]
    fn flow_breaks_and_extras() {
        let g = spr::Sprite { w: 5, h: 1, x: 0, y: 0, frame_w: 5, frame_h: 1, pixels: vec![1; 5] };
        let font = vec![g; 256];
        let f = |t: &str, w: i32| flow(&font, t, w);
        let l = |v: &[(&str, i32)]| v.iter().map(|&(s, e)| (s.to_string(), e)).collect::<Vec<_>>();
        // "aaa bbb" = 40 fits 45: slack 5 over the two break points that fitted (after aaa and bbb) = 2
        assert_eq!(f("aaa bbb ccc ddd", 45), l(&[("aaa bbb", 2), ("ccc ddd", 0)]));
        // a break point fits at exactly the width (`>`)
        assert_eq!(f("aa bbb", 34), l(&[("aa bbb", 0)]));
        // a newline line overflows at exactly the width (`>=`): cut at the previous break point, extra 0
        assert_eq!(f("aa bbb\n", 34), l(&[("aa", 0), ("bbb", 0), ("", 0)]));
        // a newline line that fits: slack / break points before it, 0 when over 16
        assert_eq!(f("aa b\ncc", 30), l(&[("aa b", 8), ("cc", 0)]));
        assert_eq!(f("aa b\ncc", 45), l(&[("aa b", 0), ("cc", 0)]));
        // an over-wide word keeps a line of its own (deviation: the original loops)
        assert_eq!(f("a bbbbbbbbbb c", 30), l(&[("a", 24), ("bbbbbbbbbb", 0), ("c", 0)]));
        // the extra goes to spaces (0x6A2F60)
        let art_free = Frame::ctext_width(&font, "a b");
        assert_eq!(art_free, 6 + 4 + 6);
        assert_eq!(ctext_run(&font, CTEXT_SPACING, "a b", 0, 3, |_, _| {}), 6 + 4 + 3 + 6);
        let Ok(gd) = GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let Ok(art) = Art::load(&gd) else { return };
        let mut fr = Frame::new(80, 20);
        assert_eq!(fr.text_justified(&art, 0, 0, "C C", 3), Frame::text_width(&art, "C C") + 3);
    }

    /// A text of several pieces, one `Text_flow` 0x6A3380 each: a line can end between two pieces.
    #[test]
    fn flow_pieces_breaks_between_pieces() {
        let g = spr::Sprite { w: 5, h: 1, x: 0, y: 0, frame_w: 5, frame_h: 1, pixels: vec![1; 5] };
        let font = vec![g; 256];
        let f = |p: &[&str], w: i32| flow_pieces(&font, p, w);
        // "aa bb" = 28 fits 40 and stays; the next piece's first word does not fit behind it and goes down alone
        assert_eq!(f(&["aa bb", "ccc dd\n"], 40), ["aa bb", "ccc dd", ""]);
        // as one text the break would be before "bbccc"
        assert_eq!(flow(&font, "aa bbccc dd\n", 40).into_iter().map(|l| l.0).collect::<Vec<_>>(), ["aa", "bbccc", "dd", ""]);
        // a word that fits goes on behind the last piece without a gap
        assert_eq!(f(&["aa ", "b", " cc", "d\n"], 60), ["aa b ccd", ""]);
        // a piece breaks inside itself at its own spaces, and at a newline
        assert_eq!(f(&["aa", " bb cc dd"], 40), ["aa bb", "cc dd"]);
        assert_eq!(f(&["aa\n\n", "bb"], 40), ["aa", "", "bb"]);
        // one piece: the lines of `flow`
        for t in ["aaa bbb ccc ddd", "aa bbb\n", "aa b\ncc", "a bbbbbbbbbb c", "", "abcdeabcdfgh"] {
            assert_eq!(f(&[t], 34), flow(&font, t, 34).into_iter().map(|l| l.0).collect::<Vec<_>>(), "{t:?}");
        }
    }

    /// The UI layer's blit: only the pixels the UI drew land on the world, each fills a `k` x `k` block, and the
    /// layer is centred when the frame is not exactly `k` times it (the leftover edge keeps the world).
    #[test]
    fn the_ui_layer_blits_scaled_centred_and_masked() {
        // a 3x2 UI layer with two pixels drawn
        let mut ui = Frame::ui(3, 2);
        ui.fill(1, 0, 1, 1, 0xFF0000);
        ui.fill(0, 1, 1, 1, 0x00FF00);
        // the world beneath is blue
        let mut world = Frame::new(6, 4);
        world.fill(0, 0, 6, 4, 0x0000FF);
        world.blit_scaled(&ui, 2, false);
        // 3*2 = 6 wide, 2*2 = 4 high: exact fit; the drawn pixels are 2x2 blocks
        for y in 0..4 {
            for x in 0..6 {
                let c = world.px[(y * 6 + x) as usize];
                let (block_x, block_y) = (x / 2, y / 2);
                let expect = match (block_x, block_y) {
                    (1, 0) => 0xFF0000,
                    (0, 1) => 0x00FF00,
                    _ => 0x0000FF, // not drawn: the world shows through
                };
                assert_eq!(c, expect, "({x}, {y})");
            }
        }
        // an odd frame: the blocks are centred (one pixel edge on each side here, `(7 - 6) / 2` = 0... at 1 px over
        // the right keeps the world)
        let mut wide = Frame::new(7, 4);
        wide.fill(0, 0, 7, 4, 0x0000FF);
        wide.blit_scaled(&ui, 2, false);
        assert_eq!(wide.px[(0 * 7 + 6) as usize], 0x0000FF, "the extra right column keeps the world");
        assert_eq!(wide.px[(0 * 7 + 2) as usize], 0xFF0000);
        // smooth sampling still reproduces whole blocks at a whole factor (the pixel centres line up)
        let mut smooth = Frame::new(6, 4);
        smooth.blit_scaled(&ui, 2, true);
        for y in 0..2 {
            for x in 0..3 {
                if x == 1 && y == 0 {
                    assert_eq!(smooth.px[(0 * 6 + 2) as usize], 0xFF0000);
                }
            }
        }
        // 1x copies marked pixels only, in place
        let mut plain = Frame::new(3, 2);
        plain.fill(0, 0, 3, 2, 0x0000FF);
        plain.blit_scaled(&ui, 1, false);
        assert_eq!(plain.px[1], 0xFF0000, "the red pixel at (1, 0)");
        assert_eq!(plain.px[3], 0x00FF00, "the green pixel at (0, 1)");
        assert_eq!(plain.px[2], 0x0000FF, "nothing drawn at (2, 0): the world");
        assert_eq!(plain.px[0], 0x0000FF, "nothing drawn at (0, 0): the world");
    }

    /// GU32's fractional blit: the layer covers the whole frame; sharp shows the layer pixel the mouse mapping
    /// reaches, smooth blends only the frame pixels straddling a layer pixel edge, and undrawn layer pixels leave the
    /// world (fully, or by their share at an edge).
    #[test]
    fn the_ui_layer_blits_resampled_by_a_fractional_factor() {
        // a 4x2 layer: red at (1, 0), green at (2, 1); the frame is 7x3 (1.75 x 1.5)
        let mut ui = Frame::ui(4, 2);
        ui.fill(1, 0, 1, 1, 0xFF0000);
        ui.fill(2, 1, 1, 1, 0x00FF00);
        let scale = crate::uiscale::Scale { k: 1, frame: (7, 3), logical: (4, 2), fractional: true };
        let mut sharp = Frame::new(7, 3);
        sharp.fill(0, 0, 7, 3, 0x0000FF);
        sharp.blit_resampled(&ui, false);
        for y in 0..3 {
            for x in 0..7 {
                let (lx, ly) = scale.to_logical((x, y));
                let expect = match (lx, ly) {
                    (1, 0) => 0xFF0000,
                    (2, 1) => 0x00FF00,
                    _ => 0x0000FF,
                };
                assert_eq!(sharp.px[(y * 7 + x) as usize], expect, "sharp ({x}, {y}) -> ({lx}, {ly})");
            }
        }
        // smooth: frame column 2 covers layer x [1.143, 1.714): all red on row 0 (1/1.5 of a layer row inside)
        let mut smooth = Frame::new(7, 3);
        smooth.fill(0, 0, 7, 3, 0x0000FF);
        smooth.blit_resampled(&ui, true);
        assert_eq!(smooth.px[2], 0xFF0000, "inside the red pixel");
        // frame column 1 covers layer x [0.571, 1.143): 75 % world blue, 25 % red
        let c = smooth.px[1];
        assert!((c >> 16 & 0xFF) > 0x30 && (c >> 16 & 0xFF) < 0x50 && (c & 0xFF) > 0xB0, "edge blend {c:06X}");
        // frame row 1 covers layer rows [0.667, 1.333): half red (drawn at (1, 0)), half the world (nothing drawn at
        // (1, 1)); no green leaks in from the next column
        let c = smooth.px[(7 + 2) as usize];
        assert!((c >> 16 & 0xFF).abs_diff(0x80) <= 2 && (c & 0xFF).abs_diff(0x80) <= 2 && c >> 8 & 0xFF == 0, "row blend {c:06X}");
        // far from anything drawn: the world untouched
        assert_eq!(smooth.px[(2 * 7) as usize], 0x0000FF);
        // a fully drawn layer replaces the world everywhere, at both samplings
        let mut full = Frame::ui(4, 2);
        full.fill(0, 0, 4, 2, 0x808080);
        for sm in [false, true] {
            let mut f = Frame::new(7, 3);
            f.blit_resampled(&full, sm);
            assert!(f.px.iter().all(|&p| p == 0x808080), "smooth {sm}");
        }
    }

    /// The fractional blit's cost on a fully drawn 1365x768 layer (the organiser) and on a mostly empty one (the
    /// street's toolbar, frame and clock), at 1920x1080 and 2560x1440: a measuring aid
    /// (`cargo test --release -p game --bin game -- --ignored blit_resampled_cost --nocapture`).
    #[test]
    #[ignore = "measuring aid"]
    fn blit_resampled_cost() {
        let mut full = Frame::ui(1365, 768);
        for y in 0..768 {
            for x in 0..1365 {
                full.put(x, y, (x * 7 + y * 13) as u32 * 0x010203);
            }
        }
        let mut sparse = Frame::ui(1365, 768);
        sparse.fill(0, 0, 1365, 45, 0x808080);
        sparse.fill(0, 0, 4, 768, 0x808080);
        sparse.fill(1361, 0, 4, 768, 0x808080);
        sparse.fill(1250, 650, 110, 110, 0x808080);
        for (fw, fh) in [(1920, 1080), (2560, 1440)] {
            for (name, layer) in [("full", &full), ("sparse", &sparse)] {
                for smooth in [false, true] {
                    let mut f = Frame::new(fw, fh);
                    let t = std::time::Instant::now();
                    for _ in 0..20 {
                        f.blit_resampled(layer, smooth);
                    }
                    println!("{fw}x{fh} {name} smooth {smooth}: {:.2} ms", t.elapsed().as_secs_f64() * 1e3 / 20.0);
                }
            }
        }
    }
}
