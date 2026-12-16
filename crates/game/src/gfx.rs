// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing into a 0x00RRGGBB frame: the original's 8-bit tiles and sprites through `game.pal`, filled
//! rectangles and text in `TextFont.spr` (256 glyphs indexed by character code, docs/formats/spr.md).

use formats::{pal::Palette, spr, tyl, GameDir};

/// The art the front end uses, decoded once.
pub struct Art {
    /// `game.pal` as 0x00RRGGBB.
    pub rgb: [u32; 256],
    /// The colours of the city plan's and the Rooftop view's own pictures (tiles, borders): `game.pal` unless an
    /// art pack supplies `Graphics/Map Graphics/map.pal`. Sprites, overlay fills and text keep using [`Art::rgb`].
    pub map_rgb: [u32; 256],
    /// `maptiles.tyl`: the first 71 32×32 tiles (the game reads only 0x47 into game `+0x52C`), one per block type.
    pub map_tiles: Vec<Vec<u8>>,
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

/// An art pack's own palette for the map pictures (`Graphics/Map Graphics/map.pal`, the street's `street.pal` for the
/// other two views); `base` without a pack or without the file. A malformed file is an error.
fn map_palette(g: &GameDir, base: &[u32; 256]) -> Result<[u32; 256], String> {
    if !g.has_pack() {
        return Ok(*base);
    }
    let path = g.path_cat(formats::AssetCategory::MapTiles, "Graphics/Map Graphics/map.pal").map_err(|e| e.to_string())?;
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(*base);
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let pal = Palette::parse_jasc(&text).map_err(|e| format!("map.pal: {e}"))?;
    Ok(std::array::from_fn(|i| {
        let p = pal.get(i as u8);
        (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32
    }))
}

impl Art {
    /// The glyphs `Frame::text` draws with: `org_font` while the organiser draws, else `TextFont.spr`.
    pub fn glyphs(&self) -> &[spr::Sprite] {
        if self.use_org_font.get() && !self.org_font.is_empty() {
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
            rgb,
            map_rgb,
            map_tiles: tiles.into_iter().take(0x47).map(|t| t.pixels).collect(),
            eco: eco.into_iter().take(0x47).map(|t| t.pixels).collect(),
            borders: borders.into_iter().map(|t| t.pixels).collect(),
            dots,
            font,
            org_font: g.read_cat(formats::AssetCategory::Fonts, "Graphics/Interface/800/Font.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            sp_fonts: ["SP_HEADLINE_FONT.spr", "SP_TITLE_FONT.spr", "SP_LEADER_FONT.spr"]
                .map(|n| g.read_cat(formats::AssetCategory::Fonts, &format!("Graphics/Interface/800/{n}")).ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default()),
            tip_font: g.read_cat(formats::AssetCategory::Fonts, "Graphics/TooltipFont.spr").ok().and_then(|d| spr::parse(&d).ok()).unwrap_or_default(),
            use_org_font: std::cell::Cell::new(false),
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
}

impl Frame {
    pub fn new(w: i32, h: i32) -> Frame {
        Frame { w, h, px: vec![0; (w * h) as usize], clip: (0, 0, w, h), small: false, mask: None, row_dirty: None }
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
        }
    }

    /// A square palette tile with index 0 transparent.
    pub fn tile_keyed(&mut self, rgb: &[u32; 256], px: &[u8], size: i32, x: i32, y: i32) {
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
                }
            }
        }
    }

    /// A sprite with its frame's top-left at (x, y); index 0 is transparent.
    pub fn sprite(&mut self, rgb: &[u32; 256], s: &spr::Sprite, x: i32, y: i32) {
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

    fn text_run(&mut self, art: &Art, x: i32, y: i32, s: &str, extra: i32, gap: i32) -> i32 {
        if self.small {
            // Glyphs at their own size from the mapped start; the end goes back to virtual coordinates.
            let (sx, sy) = self.map(x, y);
            self.small = false;
            let end = self.text_run(art, sx, sy, s, extra, gap);
            self.small = true;
            return x + Frame::unmap(end - sx, 0).0;
        }
        // The font files are 1-bit masks (TextFont pixels 1, Interface Font.spr pixels 255); the original colours
        // them per text record (byte +8 = fg palette index, +9 = bg, see org_art::ink).
        let ink = art.ink.get().unwrap_or(art.rgb[1]);
        x + ctext_run(art.glyphs(), CTEXT_SPACING, s, extra, gap, |g, pen| self.glyph(ink, g, x + pen, y))
    }

    /// Text in an SP font as the own-colours path 0x6A2F60 draws it (0x6A29A0 with fg = bg = 0xFF, the newspaper's
    /// text records): each glyph's non-zero pixels as they are (book palette `rgb`) at (pen x, y + glyph y), a
    /// glyph advancing by its width + `spacing`, a space by 4 + `gap`. Handles the 640 frame like
    /// [`Frame::text`] (glyphs at their own size from the mapped start). Returns the x after the text.
    #[allow(clippy::too_many_arguments)]
    pub fn sp_text(&mut self, font: &[spr::Sprite], spacing: i32, rgb: &[u32; 256], x: i32, y: i32, s: &str, gap: i32) -> i32 {
        if self.small {
            let (sx, sy) = self.map(x, y);
            self.small = false;
            let end = self.sp_text(font, spacing, rgb, sx, sy, s, gap);
            self.small = true;
            return x + Frame::unmap(end - sx, 0).0;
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
                draw(g, pen);
                i32::from(g.w) + spacing + extra
            }
        };
        pen += adv;
    }
    pen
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
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let seg = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    // line start, the scan position after the last break point that fitted, break points that fitted, the
    // width of the line up to that break point
    let (mut start, mut fit, mut gaps, mut fit_w) = (0usize, None::<usize>, 0i32, 0i32);
    let mut i = 0;
    while i <= n {
        let c = cs.get(i).copied().unwrap_or('\0');
        match c {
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
                    gaps += 1;
                    fit = Some(i);
                    fit_w = w;
                }
            }
            '\n' => {
                i += 1;
                let w = Frame::ctext_width_sp(font, spacing, &seg(start, i - 1));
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
}
