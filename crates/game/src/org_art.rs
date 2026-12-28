// SPDX-License-Identifier: GPL-3.0-or-later
//! The organiser's art (docs/systems/ui.md "Organiser", frontend.md): the book `Newspaper.bmp` and the 30 page
//! sprite files of `Organiser_load_sprites` 0x5FDF90, indexed like the original's file table `+0x12EC + 4·file`
//! (the "file" byte of the layout records). The 800×600 set (`Graphics\Interface\800`) is used at 800×600 and
//! above (at 1024×768 centred like the original, `+0x45FC/+0x4600` = 112, 84). At exactly 640×480 the 640 set
//! (`Graphics\Interface\640`, records 0x7A5AC0..0x7AA7AF) is used: the organiser still lays out in 800×600
//! "virtual" coordinates and the frame maps them (`Frame::small`, × 4/5); every sprite drawn at the position of an
//! 800 record goes to the position of the parallel 640 record ([`Records640`], read from `selected executable` at run
//! time).
//!
//! The layout records (static structs in the exe, 800 set at 0x7AA7B0..; read from the page draw functions of
//! `Organiser_draw` 0x46FAD0) start with `i16 x, i16 y`; a sprite record has the file at `+4` and the sprite at
//! `+5` (0x629820); a button record has the file at `+4`, the normal / pressed / disabled sprites at `+5/+6/+7`
//! and the zone at `+8` (0x629870); a group record has a coordinate-list index at `+4`, the file at `+5`, the
//! background sprite `+6`, the pressed / disabled first sprites `+7/+8` and the count `+9` (0x629B10; item `i`
//! is drawn at x + xs[i], y + ys[i] of the lists `+0x1390` / `+0x1364`).

use crate::gfx::Frame;
use formats::{bmp, spr, GameDir};
use std::collections::HashMap;
use std::sync::OnceLock;

/// File indices (the order of 0x5FDF90).
pub mod file {
    pub const LT_LEFT: u8 = 0;
    pub const LT_LEFT1: u8 = 1;
    pub const LT_RIGHT: u8 = 2;
    pub const LT_RIGHT1: u8 = 3;
    pub const LAWYER_LEFT: u8 = 9;
    pub const SP_RES: u8 = 16;
    pub const SP_RES1: u8 = 17;
}

/// Optional pack-only compact type. Install mode uses the common font at this size.
pub const COMPACT_TYPE: &str = "Graphics/Interface/640/Font.spr";

const FILES: [&str; 30] = [
    "LieutenantsLeftScreen.spr",
    "LieutenantsLeftScreen1.spr",
    "LieutenantsRightScreen.spr",
    "LieutenantsRightScreen1.spr",
    "MapScreen.spr",
    "ClipboardScreen.spr",
    "ClipboardScreen1.spr",
    "OrderScreen.spr",
    "OrderScreen1.spr",
    "LawyerLeftScreen.spr",
    "LawyerLeftScreen1.spr",
    "LawyerRightScreen.spr",
    "LawyerRightScreen1.spr",
    "AccountantLeftScreen.spr",
    "AccountantLeftScreen1.spr",
    "AccountantRightScreen.spr",
    "SP_Resources.spr",
    "SP_Resources1.spr",
    "NewsScreen.spr",
    "NewsScreen1.spr",
    "GraphScreen.spr",
    "GraphScreen1.spr",
    "SaveAndLoad.spr",
    "SaveAndLoad1.spr",
    "DiplomacyScreen.spr",
    "DiplomacyScreen1.spr",
    "ClipboardB.spr",
    "MoneyClip.spr",
    "PageBottom.spr",
    "ClipboardC.spr",
];

const DESK_W: i32 = 1792;
const DESK_H: i32 = 768;

// The open book measures 40 by 30 cm. At 20 logical pixels/cm these
// cutouts need no scaling here: the UI scales them along with the pages.
// (centre from adjacent book edge, centre below book top, width, height)
// Dimensions include the contact shadows. See tools/ui_art/layout.py.
type Cutout = (i32, i32, i32, i32);
const OBJECTS: [Cutout; 5] = [
    (-290, 9, 408, 408),    // coffee
    (-55, 149, 108, 320),   // pen
    (-143, 266, 188, 248),  // watch
    (228, 335, 404, 312),   // notes
    (340, 592, 368, 344),   // ashtray
];
const PAPERS: [Cutout; 7] = [
    (-217, 554, 448, 456),  // folder with glasses
    (80, 271, 704, 536),    // folded broadsheet under the book
    (110, 552, 192, 192),   // matches
    (67, 414, 132, 192),    // coins
    (116, 118, 268, 336),   // drink
    (550, 39, 500, 472),    // telephone
    (-509, 286, 332, 388),  // pad and pencil
];

// Earlier fitted packs have smaller crops. Recognise them by sheet length.
const EXTRAS: [Cutout; 5] = [
    (-111, 307, 194, 268), // correspondence and glasses
    (-109, 80, 198, 198),  // desk extension
    (111, 528, 192, 198),  // cigar in brass dish
    (116, 68, 184, 184),   // tumbler
    (80, 222, 160, 170),   // money clip
];

// Current studio crops. Only the centres vary with desk space. A zero
// horizontal offset omits the object, not part of its source rectangle.
const MEASURED_PAPERS: [Cutout; 7] = [
    (-265, 531, 532, 536), // folder and glasses
    (105, 227, 704, 536),  // paper
    (110, 564, 208, 220),  // card and matches
    (76, 418, 132, 192),   // coins
    (116, 82, 268, 336),   // glass on coaster
    (472, -61, 660, 560),  // telephone
    (-581, 283, 332, 388), // pad
];
const MEASURED_EXTRAS: [Cutout; 5] = [
    (-131, 392, 392, 536), // folded letters and glasses
    (-181, -49, 668, 654), // desk extension
    (129, 536, 400, 408),  // cigar in brass dish
    (93, 27, 200, 200),    // tumbler
    (-389, 223, 224, 232), // money clip
];

// The 1024x768 desk leaves only 112 pixels beside the book and 84 above and below it.
// Large objects run off the screen or under the cover there, as on the original's desk.
// (sheet: 0 papers, 1 extras, 2 objects; frame; centre from the book's top left corner)
const NARROW: [(usize, usize, i32, i32); 12] = [
    (0, 1, 440, -196), // the folded daily, above the cover
    (0, 5, 870, -128), // telephone dial
    (1, 0, -92, 335),  // letters and glasses
    (1, 3, -58, 38),   // tumbler
    (0, 2, 150, -50),  // card and matches
    (2, 0, 914, 196),  // coffee
    (0, 3, 858, 382),  // coins
    (2, 4, 930, 585),  // ashtray
    (2, 1, -32, 510),  // pen
    (1, 4, -66, 632),  // money clip
    (2, 2, 205, 596),  // watch, its chain under the book
    (2, 3, 545, 704),  // notes
];

fn sheet_bytes(frames: &[Cutout]) -> usize {
    frames.iter().map(|&(_, _, w, h)| (w * h * 4) as usize).sum()
}

// Legacy strips contained 208-square cells in a single row.
// Their original anchors give the available half-width in each cell.
const PROP_SIZE: i32 = 208;
const PROPS: [(i32, i32, i32); 5] = [
    (-108, 132, 96), // coffee
    (-46, 302, 32),  // pen
    (-131, 336, 68), // watch
    (107, 255, 98),  // notes
    (98, 418, 96),   // ashtray
];

// A second, optional layer below the first. Paper can slip under the book;
// the glass overlaps the newspaper and the bundle lies on top of it.
const CLUTTER: [(i32, i32, i32); 7] = [
    (-69, 482, 100), // folder, typescript and glasses
    (78, 147, 100),  // folded broadsheet
    (136, 516, 66),  // matches
    (42, 339, 36),   // loose change
    (184, 100, 63),  // whisky
    (340, 320, 101), // telephone
    (-299, 286, 90), // pad and pencil
];

struct Desk {
    fitted: bool,
    props: Option<Vec<u8>>,
    clutter: Option<Vec<u8>>,
    extras: Option<Vec<u8>>,
    pixels: Vec<u8>,
    rgb: [u32; 256],
}

impl Desk {
    fn parse(bytes: &[u8], fitted: bool) -> Option<Self> {
        let d = bmp::parse(bytes).ok()?;
        let width = if fitted { DESK_W } else { 1024 };
        if (d.w, d.h) != (width as usize, DESK_H as usize) {
            return None;
        }
        let rgb = std::array::from_fn(|i| {
            let p = d.palette.get(i as u8);
            (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32
        });
        Some(Self { fitted, props: None, clutter: None, extras: None, pixels: d.pixels, rgb })
    }

    /// Dress the 1024x768 desk. The lamp is on the page: the objects are a fifth darker
    /// than on the wide desks, and darker again within 24 pixels of the cover.
    fn draw_narrow(&self, f: &mut Frame, ox: i32, oy: i32) {
        let sheets: [(Option<&[u8]>, &[Cutout]); 3] = [
            (self.clutter.as_deref(), &MEASURED_PAPERS),
            (self.extras.as_deref(), &MEASURED_EXTRAS),
            (self.props.as_deref(), &OBJECTS),
        ];
        let (x0, y0, x1, y1) = f.clip;
        for (sheet, frame, cx, cy) in NARROW {
            let (data, frames) = sheets[sheet];
            let Some(data) = data.filter(|d| d.len() == sheet_bytes(frames)) else { continue };
            let (_, _, w, h) = frames[frame];
            let tile = &data[sheet_bytes(&frames[..frame])..];
            let (left, top) = (ox + cx - w / 2, oy + cy - h / 2);
            for y in top.max(y0)..(top + h).min(y1) {
                for x in left.max(x0)..(left + w).min(x1) {
                    // Distance outside the cover; none of it may reach the book.
                    let gap = (ox - x).max(x - ox - 799).max(oy - y).max(y - oy - 599);
                    let src = (((y - top) * w + x - left) * 4) as usize;
                    let a = u32::from(tile[src + 3]);
                    if gap <= 0 || a == 0 {
                        continue;
                    }
                    let light = 104 + 104 * gap.min(24) as u32 / 24;
                    let pixel = &mut f.px[(y * f.w + x) as usize];
                    let blend = |c: usize, shift: u32| {
                        let bg = (*pixel >> shift) & 255;
                        ((u32::from(tile[src + c]) * light >> 8) * a + bg * (255 - a) + 127) / 255
                    };
                    *pixel = (blend(0, 16) << 16) | (blend(1, 8) << 8) | blend(2, 0);
                    f.cover((y * f.w + x) as usize);
                }
            }
        }
    }

    fn draw_measured(&self, f: &mut Frame, ox: i32, oy: i32) {
        if (f.w, f.h) == (1024, 768) {
            return self.draw_narrow(f, ox, oy);
        }
        // Below an 8 cm margin there is too little room even for the glass.
        if ox < 160 || oy < 0 {
            return;
        }
        let (mut objects, mut papers, mut extras) = (OBJECTS, MEASURED_PAPERS, MEASURED_EXTRAS);
        if ox < 500 || oy < 180 {
            // At Auto the dial and the tray run off opposite screen corners.
            // The pen and watch lie over the correspondence, below the dial.
            let space = (ox - 240).max(0);
            for i in [0, 4] { objects[i].0 = 0; }
            for i in [0, 1, 4, 5, 6] { papers[i].0 = 0; }
            extras[4].0 = 0;
            (objects[1].0, objects[1].1) = (-51, 373);
            (objects[2].0, objects[2].1) = (-126, 551);
            (objects[3].0, objects[3].1) = (209 + space / 3, 148);
            (papers[2].0, papers[2].1) = (90, 305);
            (papers[3].0, papers[3].1) = (184 + space / 3, 305);
            extras[1].0 -= space * 2 / 3;
            extras[2].0 += space / 2;
        } else {
            // Wider margins expose more desk, not larger models.
            for extra in &mut extras[..4] { extra.0 = 0; }
            (objects[0].0, objects[0].1) = (-322, -43);
            (objects[1].0, objects[1].1) = (-57, 90);
            (objects[2].0, objects[2].1) = (-151, 224);
            (objects[3].0, objects[3].1) = (249, 316);
            (objects[4].0, objects[4].1) = (358, 605);
            if ox >= 750 {
                papers[5].0 = 563;
                (extras[4].0, extras[4].1) = (584, 395);
            } else {
                papers[6].0 = 0;
            }
        }
        Self::draw_sheet(f, ox, oy, self.clutter.as_deref(), &papers, None);
        Self::draw_sheet(f, ox, oy, self.extras.as_deref(), &extras, None);
        Self::draw_sheet(f, ox, oy, self.props.as_deref(), &objects, None);
    }

    fn draw_props(&self, f: &mut Frame, ox: i32, oy: i32) {
        if self.clutter.as_ref().is_some_and(|s| s.len() == sheet_bytes(&MEASURED_PAPERS))
            || self.extras.as_ref().is_some_and(|s| s.len() == sheet_bytes(&MEASURED_EXTRAS))
        {
            return self.draw_measured(f, ox, oy);
        }
        let (mut objects, mut papers, mut extras) = (OBJECTS, PAPERS, EXTRAS);
        let additions = self.extras.as_deref().filter(|s| s.len() == sheet_bytes(&extras)
            && self.props.as_ref().is_none_or(|p| p.len() == sheet_bytes(&objects))
            && self.clutter.as_ref().is_none_or(|p| p.len() == sheet_bytes(&papers)));
        if additions.is_some() {
            let fits = |frame| Self::cutout_origin(f, ox, oy, frame, Some(32)).is_some();
            // Zero horizontal offset skips an entire frame, including its shadow.
            if !fits(objects[4]) || !fits(objects[0]) {
                // The large tray or saucer would cross the trim. Put the nib
                // beside the glasses and the watch chain across the letters.
                for i in [0, 3, 4] { objects[i].0 = 0; }
                for i in [0, 1, 4, 5, 6] { papers[i].0 = 0; }
                (objects[1].0, objects[1].1) = (-54, 297);
                (objects[2].0, objects[2].1) = (-114, 495);
                (papers[2].0, papers[2].1) = (98, 369);
                (papers[3].0, papers[3].1) = (142, 237);
                // Open out the groups on intermediate desktops.
                let space = (ox - 240).max(0);
                extras[1].0 -= space * 2 / 3;
                extras[2].0 += space / 2;
                extras[3].0 += space * 2 / 3;
                papers[3].0 += space / 3;
            } else {
                // A full desk already has glasses, a drink and a large tray.
                for i in [0, 2, 3] { extras[i].0 = 0; }
                if fits(papers[5]) {
                    extras[1].0 = 0; // the full telephone fits
                } else {
                    (extras[1].0, extras[1].1) = (376, -15);
                }
                // Leave the pencil pad clear when it fits on the left.
                (extras[4].0, extras[4].1) = if fits(papers[6]) { (550, 427) } else { (-360, 253) };
            }
        } else if ox < 270 {
            // Earlier fitted packs have no small still lifes.
            (objects[2].0, objects[2].1) = (-106, 440);
            (papers[2].0, papers[2].1) = (108, 134);
        }
        Self::draw_layer(f, ox, oy, self.clutter.as_deref(), &papers, &CLUTTER);
        Self::draw_layer(f, ox, oy, additions, &extras, &[]);
        Self::draw_layer(f, ox, oy, self.props.as_deref(), &objects, &PROPS);
    }

    fn draw_layer(
        f: &mut Frame, ox: i32, oy: i32, data: Option<&[u8]>,
        frames: &[Cutout], legacy: &[(i32, i32, i32)],
    ) {
        let Some(sheet) = data else { return };
        let size = PROP_SIZE as usize;
        if sheet.len() == legacy.len() * size * size * 4 {
            for (i, &(dx, dy, half)) in legacy.iter().enumerate() {
                let offset = (i * size + size / 2 - half as usize) * 4;
                Self::draw_cutout(f, ox, oy, (dx, dy, 2 * half, PROP_SIZE), &sheet[offset..], legacy.len() * size * 4, Some(0));
            }
        } else {
            Self::draw_sheet(f, ox, oy, data, frames, Some(32));
        }
    }

    fn draw_sheet(
        f: &mut Frame, ox: i32, oy: i32, data: Option<&[u8]>,
        frames: &[Cutout], trim: Option<i32>,
    ) {
        let Some(mut sheet) = data else { return };
        if sheet.len() == sheet_bytes(frames) {
            for &frame @ (dx, _, w, h) in frames {
                let (tile, rest) = sheet.split_at((w * h * 4) as usize);
                if dx != 0 {
                    Self::draw_cutout(f, ox, oy, frame, tile, w as usize * 4, trim);
                }
                sheet = rest;
            }
        }
    }

    // Older sheets require a complete fit. Measured sheets may run off
    // screen: the frame clip below bounds both destination and source.
    fn cutout_origin(
        f: &Frame, ox: i32, oy: i32, (dx, dy, w, h): Cutout, vertical_trim: Option<i32>,
    ) -> Option<(i32, i32)> {
        let left = ox + dx + if dx > 0 { 800 } else { 0 } - w / 2;
        let top = oy + dy - h / 2;
        if let Some(trim) = vertical_trim {
            if left < 32 || left + w > f.w - 32 || top < trim || top + h > f.h - trim {
                return None;
            }
        }
        Some((left, top))
    }

    fn draw_cutout(
        f: &mut Frame, ox: i32, oy: i32, frame @ (dx, _, w, h): Cutout,
        sheet: &[u8], stride: usize, vertical_trim: Option<i32>,
    ) {
        let Some((left, top)) = Self::cutout_origin(f, ox, oy, frame, vertical_trim) else { return };
        // A tucked edge stops at the book even if the paper has holes.
        let (x0, y0, x1, y1) = f.clip;
        let side = if dx < 0 { (x0, x1.min(ox)) } else { (x0.max(ox + 800), x1) };
        for y in top.max(y0)..(top + h).min(y1) {
            // The exposed strip above or below the cover is also desktop.
            let (start, end) = if vertical_trim.is_none() && !(oy..oy+600).contains(&y) {
                (x0, x1)
            } else {
                side
            };
            let row = (y - top) as usize * stride;
            for x in left.max(start)..(left + w).min(end) {
                let src = row + (x - left) as usize * 4;
                let a = u32::from(sheet[src + 3]);
                if a == 0 {
                    continue;
                }
                let pixel = &mut f.px[(y * f.w + x) as usize];
                let blend = |c: usize, shift: u32| {
                    let bg = (*pixel >> shift) & 255;
                    (u32::from(sheet[src + c]) * a + bg * (255 - a) + 127) / 255
                };
                *pixel = (blend(0, 16) << 16) | (blend(1, 8) << 8) | blend(2, 0);
                f.cover((y * f.w + x) as usize);
            }
        }
    }

    /// Keep 40 pixels of trim and the binding's 32-pixel contact shadow at 1:1.
    /// Fit the leather between them. Below the native desk size, crop about
    /// the same integer origin as the book (including odd frame widths).
    fn sample(pos: i32, frame: i32, native: i32, source: i32, book: i32) -> usize {
        let size = frame.max(native);
        let pos = pos + (size - book) / 2 - (frame - book) / 2;
        let left = (size - book) / 2 - 32;
        let right = left + book + 64;
        let field = (source - book) / 2 - 32 - 40;
        let src = if pos < 40 {
            pos
        } else if pos < left {
            40 + (pos - 40) * field / (left - 40)
        } else if pos < right {
            40 + field + pos - left
        } else if pos < size - 40 {
            source - 40 - field + (pos - right) * field / (size - 40 - right)
        } else {
            source - size + pos
        };
        src as usize
    }

    fn margins(&self, f: &mut Frame) {
        let (x0, y0, x1, y1) = f.clip;
        let cols: Vec<_> = (x0..x1).map(|x| Self::sample(x, f.w, 1024, DESK_W, 800)).collect();
        let (ox, oy) = ((f.w - 800) / 2, (f.h - 600) / 2);
        for y in y0..y1 {
            let row = Self::sample(y, f.h, 768, DESK_H, 600) * DESK_W as usize;
            let mut draw = |first, end| {
                for x in first..end {
                    let index = self.pixels[row + cols[(x - x0) as usize]];
                    f.px[(y * f.w + x) as usize] = self.rgb[index as usize];
                }
                f.cover_row(first, y, end);
            };
            if (oy..oy + 600).contains(&y) {
                draw(x0, x1.min(ox));
                draw(x0.max(ox + 800), x1);
            } else {
                draw(x0, x1);
            }
        }
        self.draw_props(f, ox, oy);
    }
}

pub struct OrgArt {
    /// Opt-in layout of the generated two-row pay slip; never set by install art.
    pub boxed_pay: bool,
    /// Optional market arch cut to the printed bills, positioned from the roll.
    pub dealer_bar: Option<spr::Sprite>,
    /// The optional kit supplies an outline under missing and half-filled rating stars.
    pub star_outline: Option<spr::Sprite>,
    /// Optional pack-only shadow density, not palette indices. The actual bars are file 0, frame 28.
    jail_shadow: Option<spr::Sprite>,
    /// The book's palette (`Newspaper.bmp`), used for all organiser art.
    pub rgb: [u32; 256],
    pub book: Vec<u8>,
    /// Book size: 800×600 or 640×480.
    pub bw: i32,
    pub bh: i32,
    /// A fitted pack surface, or the legacy 1024×768 composite with the book at (112, 84).
    desk: Option<Desk>,
    pub files: Vec<Vec<spr::Sprite>>,
    /// The 640 set only: the sprite positions of the 640 records.
    pub rec640: Option<Records640>,
    /// The 640 set only: the two-page map window record `+0x13D4` (x, y, w, h) of the 800 set (0x7AC7A0) and of
    /// the 640 set (0x7A7AB0): (56, 51, 689, 523) and (44, 40, 553, 419) in the shipped exe.
    pub map_rec: Option<([i16; 4], [i16; 4])>,
}

static ART: OnceLock<Option<OrgArt>> = OnceLock::new();
static ART640: OnceLock<Option<OrgArt>> = OnceLock::new();
static DIR: OnceLock<GameDir> = OnceLock::new();
thread_local! {
    /// The organiser draws with the 640 set (set by `Organiser::draw` per frame through [`select`]). Per thread: the
    /// window loop draws on one thread, and the tests that draw at 640 and at 800 at the same time (each on its own
    /// thread) no longer see each other's set (run 35 G: a process-wide flag made the 800 drawing tests fail now
    /// and then).
    static USE640: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Start of the 640×480 and the 800×600 record sets in the exe (`Organiser_ctor` 0x5FC220). The sets are
/// parallel: every member of the 800 set is 0x4CF0 bytes after its 640 twin (`+0x13C8` = 0x7A6310 / 0x7AB000, the
/// left nav strip's record 0x7A646E (599, 427) / 0x7AB15E (747, 555)).
pub const SET640: u32 = 0x7A5AC0;
pub const SET800: u32 = 0x7AA7B0;
pub const SET_LEN: u32 = 0x4CF0;

/// The 640 positions of the 800 set's sprite records: key (file, sprite, x800, y800) -> (x640, y640). The record
/// kinds are not uniform, so every even offset is tried as a sprite / button record (`i16 x, i16 y, u8 file,
/// u8 sprite` at +0/+2/+4/+5, 0x629820 / 0x629870) and as a group record (file +5, background +6, 0x629B10); an
/// offset counts when both sets hold the same file and sprite there and both positions are on their screens.
pub struct Records640 {
    map: HashMap<(u8, u16, i32, i32), (i32, i32)>,
}

impl Records640 {
    /// From the bytes of the two sets (`SET_LEN` each).
    pub fn from_sets(s640: &[u8], s800: &[u8]) -> Records640 {
        let mut map = HashMap::new();
        let i16at = |b: &[u8], o: usize| i32::from(i16::from_le_bytes([b[o], b[o + 1]]));
        let n = s640.len().min(s800.len());
        let mut o = 0;
        while o + 7 <= n {
            let (x8, y8, x6, y6) = (i16at(s800, o), i16at(s800, o + 2), i16at(s640, o), i16at(s640, o + 2));
            if (0..800).contains(&x8) && (0..600).contains(&y8) && (0..640).contains(&x6) && (0..480).contains(&y6) {
                for (fo, so) in [(4, 5), (5, 6)] {
                    let (file, spr) = (s800[o + fo], s800[o + so]);
                    if file < 30 && file == s640[o + fo] && spr == s640[o + so] {
                        map.entry((file, u16::from(spr), x8, y8)).or_insert((x6, y6));
                    }
                }
            }
            o += 2;
        }
        Records640 { map }
    }

    /// Reads both sets from `selected executable`.
    pub fn load(exe: &[u8]) -> Option<Records640> {
        Some(Records640::from_sets(pe_slice(exe, SET640, SET_LEN)?, pe_slice(exe, SET800, SET_LEN)?))
    }

    pub fn get(&self, file: u8, sprite: u16, x: i32, y: i32) -> Option<(i32, i32)> {
        self.map.get(&(file, sprite, x, y)).copied()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Map window records of the 800 set (the 640 twins are 0x4CF0 before them): i16 x, y, w, h relative to
/// `+0x45FC/+0x4600`; the organiser fields are set by `Organiser_init_dir` 0x5FC8F0 (640 at 0x5FC47E.., 800 at
/// 0x5FC63B..). `Organiser_set_pages` 0x414BA0 opens the map view (0x62CC00) with `+0x13D4` when the **left** page
/// becomes 2 (or moves / resizes an open view there, virtuals `+0x80` / `+0x7C`), with `+0x13D0` when only the
/// right page becomes 2, and moves it back to `+0x13D0` when the left page leaves 2. City Maps sets the pages
/// (3, 2) then (2, 2), so the map ends up in the two-page window `+0x13D4`.
/// `+0x13D0` right page only: 800 (410, 51, 335, 523), 640 (325, 40, 273, 419).
pub const MAP_REC800_RIGHT: u32 = 0x7AC7F0;
/// `+0x13D4` both pages: 800 (56, 51, 689, 523), 640 (44, 40, 553, 419). `+0x13D8` / `+0x13DC` (page 4) repeat
/// the right / both-pages values at 0x7AC890 / 0x7AC840.
pub const MAP_REC800: u32 = 0x7AC7A0;

/// The (800, 640) two-page map window records `+0x13D4` read from the exe.
pub fn map_records(exe: &[u8]) -> Option<([i16; 4], [i16; 4])> {
    let rd = |va: u32| -> Option<[i16; 4]> {
        let b = pe_slice(exe, va, 8)?;
        Some([0, 2, 4, 6].map(|o| i16::from_le_bytes([b[o], b[o + 1]])))
    };
    Some((rd(MAP_REC800)?, rd(MAP_REC800 - 0x4CF0)?))
}

/// An 800-set edge `v` on the given axis (0 = x, 1 = y) in 640 frame pixels: an edge of the map window record
/// (left, top, right = x + w, bottom = y + h) goes to the same edge of the 640 record, other values are scaled
/// by 4/5.
pub fn map_edge_640(recs: Option<([i16; 4], [i16; 4])>, axis: usize, v: i32) -> i32 {
    if let Some((a, b)) = recs {
        let (a0, a1, b0, b1) = (i32::from(a[axis]), i32::from(a[axis] + a[axis + 2]), i32::from(b[axis]), i32::from(b[axis] + b[axis + 2]));
        if v == a0 {
            return b0;
        }
        if v == a1 {
            return b1;
        }
    }
    (v * 4).div_euclid(5)
}

// The pack has only the two book record sets and the unpaired payment panel.
// IDs stay stable so every typed page reader can share the same bounds check.
const BOOK_MAGIC: &[u8] = b"OGBOOK1\n";
// The same address as `org_rec::MEMBER_13F8`, written out because the editor includes this file without
// `org_rec`; `book_base_matches_member_table` keeps the two equal.
const BOOK_BASE: u32 = 0x7A5A68;

#[cfg(test)]
#[test]
fn book_base_matches_member_table() {
    assert_eq!(BOOK_BASE, crate::org_rec::MEMBER_13F8);
}
static BOOK: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();

fn read_book(g: &GameDir) -> Result<Vec<u8>, String> {
    let path = formats::independent::BOOK_FILE;
    let book = g.pack_file(path).map_err(|e| e.to_string())?.ok_or_else(|| format!("missing {path}"))?;
    let size = BOOK_MAGIC.len() + (SET800 + SET_LEN - BOOK_BASE) as usize;
    if book.len() != size || !book.starts_with(BOOK_MAGIC) {
        return Err(format!("{path}: expected a version 1 organiser layout ({size} bytes)"));
    }
    let (large, small) = map_records(&book).ok_or_else(|| format!("{path}: missing map panels"))?;
    for ([x, y, w, h], width, height) in [(large, 800, 600), (small, 640, 480)] {
        if x < 0 || y < 0 || w <= 0 || h <= 0 || i32::from(x) + i32::from(w) > width || i32::from(y) + i32::from(h) > height {
            return Err(format!("{path}: map outside {width} x {height} book"));
        }
    }
    Ok(book)
}

/// Fail before showing a partial organiser or starting the record warm-up.
pub fn prepare_layout(g: &GameDir) -> Result<(), String> {
    if g.is_independent() {
        BOOK.get_or_init(|| read_book(g)).as_ref().map_err(Clone::clone)?;
    }
    Ok(())
}

/// Read a record by ID from a packed book, or by virtual address from a PE.
pub fn pe_slice(exe: &[u8], va: u32, len: u32) -> Option<&[u8]> {
    if let Some(records) = exe.strip_prefix(BOOK_MAGIC) {
        let start = va.checked_sub(BOOK_BASE)? as usize;
        return records.get(start..start.checked_add(len as usize)?);
    }
    let u16at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32at = |o: usize| exe.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let pe = u32at(0x3C)? as usize;
    let (ns, opt) = (u16at(pe + 6)? as usize, u16at(pe + 20)? as usize);
    let base = u32at(pe + 52)?;
    for i in 0..ns {
        let o = pe + 24 + opt + 40 * i;
        let (sva, rs, ro) = (u32at(o + 12)?.wrapping_add(base), u32at(o + 16)?, u32at(o + 20)?);
        if va >= sva && va - sva + len <= rs {
            let start = (ro + va - sva) as usize;
            return exe.get(start..start + len as usize);
        }
    }
    None
}

/// Chooses the art set for the frame size: the 640 set only at exactly 640×480 (when it loaded).
pub fn select(w: i32, h: i32) -> bool {
    let on = (w, h) == (640, 480) && ART640.get().is_some_and(|a| a.is_some());
    USE640.with(|u| u.set(on));
    on
}

/// The 640 set is in use.
pub fn small() -> bool {
    USE640.with(|u| u.get())
}

/// The game folder (for the options page's Load Game).
pub fn game_dir() -> Option<&'static GameDir> {
    DIR.get()
}

/// Shared backing bytes for organiser records. An independent book is
/// never treated as a program and never falls back to one.
///
/// Before [`init`] named a folder, the install this process reads its texts from (`formats::tables::exe::install_dir`):
/// the organiser's record tables are kept for the whole process from their first use, so an organiser drawn before
/// `init` (a test window, a thread that skipped it) must not leave them empty for every later organiser. The game
/// calls `init` before its first frame, so this changes nothing there.
pub fn exe() -> Option<&'static [u8]> {
    static BEFORE_INIT: OnceLock<Option<GameDir>> = OnceLock::new();
    let g = match game_dir() {
        Some(g) => g,
        None => BEFORE_INIT.get_or_init(formats::tables::exe::install_dir).as_ref()?,
    };
    if g.is_independent() {
        return BOOK.get_or_init(|| read_book(g)).as_deref().ok();
    }
    static EXE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    EXE.get_or_init(|| g.read_executable().ok()).as_deref()
}

/// Reads a bounded, NUL-terminated ASCII string from the installed executable by virtual address.
pub fn exe_text_at(va: u32, max_len: usize) -> Option<&'static str> {
    if let Some(s) = formats::tables::ui_text::independent_word(va) {
        return (s.len() < max_len).then_some(s);
    }
    static TEXT: OnceLock<std::sync::Mutex<std::collections::HashMap<(u32, usize), Option<&'static str>>>> = OnceLock::new();
    let cache = TEXT.get_or_init(Default::default);
    let mut cache = cache.lock().ok()?;
    let key = (va, max_len);
    if let Some(value) = cache.get(&key) {
        return *value;
    }
    let value = exe().and_then(|exe| pe_text_at(exe, va, max_len));
    cache.insert(key, value);
    value
}

/// Reads a bounded, NUL-terminated ASCII string from a PE image.
pub fn pe_text_at(exe: &[u8], va: u32, max_len: usize) -> Option<&'static str> {
    let mut bytes = Vec::new();
    for offset in 0..max_len {
        let byte = pe_slice(exe, va.checked_add(offset as u32)?, 1)?[0];
        if byte == 0 {
            if bytes.is_empty() {
                return None;
            }
            let text = String::from_utf8(bytes).ok()?;
            return Some(Box::leak(text.into_boxed_str()));
        }
        if !(0x20..=0x7E).contains(&byte) {
            return None;
        }
        bytes.push(byte);
    }
    None
}

/// Loads the art once (missing files leave the organiser in its plain look).
pub fn init(g: &GameDir) {
    formats::tables::exe::register_install(g);
    DIR.get_or_init(|| g.clone());
    ART.get_or_init(|| match OrgArt::load(g, false) {
        Ok(a) => Some(a),
        Err(e) => {
            eprintln!("organiser art: {e}");
            None
        }
    });
    ART640.get_or_init(|| match OrgArt::load(g, true) {
        Ok(a) => Some(a),
        Err(e) => {
            eprintln!("organiser art (640): {e}");
            None
        }
    });
}

/// The art set in use (see [`select`]).
pub fn get() -> Option<&'static OrgArt> {
    if small() {
        if let Some(a) = ART640.get().and_then(|a| a.as_ref()) {
            return Some(a);
        }
    }
    ART.get().and_then(|a| a.as_ref())
}

impl OrgArt {
    fn load(g: &GameDir, small: bool) -> Result<OrgArt, String> {
        let (dir, bw, bh) = if small { ("Graphics/Interface/640/", 640, 480) } else { ("Graphics/Interface/800/", 800, 600) };
        let read = |p: &str| g.read_cat(formats::AssetCategory::UiArt, &format!("{dir}{p}")).map_err(|e| format!("{p}: {e}"));
        let b = bmp::parse(&read("Newspaper.bmp")?).map_err(|e| format!("Newspaper.bmp: {e}"))?;
        if (b.w as i32, b.h as i32) != (bw, bh) {
            return Err(format!("Newspaper.bmp is not {bw}x{bh}"));
        }
        let mut rgb = [0u32; 256];
        for (i, c) in rgb.iter_mut().enumerate() {
            let p = b.palette.get(i as u8);
            *c = (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32;
        }
        let mut files = Vec::new();
        for f in FILES {
            match read(f) {
                Ok(d) => files.push(spr::parse(&d).map_err(|e| format!("{f}: {e}"))?),
                // The 640 set has no PageBottom.spr (file 28).
                Err(_) if small && f == "PageBottom.spr" => files.push(Vec::new()),
                Err(e) => return Err(e),
            }
        }
        let rec640 = match small {
            true => Some(exe().and_then(Records640::load).ok_or("organiser: no 640 records")?),
            false => None,
        };
        let map_rec = match small {
            true => exe().and_then(map_records),
            false => None,
        };
        let desk = if small {
            None
        } else {
            g.pack_file(&format!("{dir}Desk.bmp")).ok().flatten()
                .and_then(|data| {
                    let mut desk = Desk::parse(&data, true)?;
                    desk.props = g.pack_file(&format!("{dir}DeskProps.rgba")).ok().flatten();
                    desk.clutter = g.pack_file(&format!("{dir}DeskClutter.rgba")).ok().flatten();
                    desk.extras = g.pack_file(&format!("{dir}DeskExtras.rgba")).ok().flatten();
                    Some(desk)
                })
                .or_else(|| Desk::parse(&read("Newspaper1024.bmp").ok()?, false))
        };
        let boxed_pay = g.pack_has("Graphics/Interface/boxed-pay");
        let optional = |name: &str| g.pack_has(&format!("{dir}{name}"))
            .then(|| read(name).ok()).flatten()
            .and_then(|d| spr::parse(&d).ok()).and_then(|v| v.into_iter().next());
        let dealer_bar = optional("DealerBar.spr");
        let star_outline = optional("StarOutline.spr");
        let jail_shadow = optional("JailShadow.spr").filter(|mask| {
            files[0].get(28).is_some_and(|bars| (bars.w, bars.h) == (mask.w, mask.h))
        });
        Ok(OrgArt { rgb, book: b.pixels, bw, bh, desk, files, rec640, map_rec, boxed_pay, dealer_bar, star_outline, jail_shadow })
    }

    /// Returns true if the picture already contains the book. The legacy composite
    /// includes it at (112, 84); keep the original 1024 and GU32 centring rules.
    pub fn desk(&self, f: &mut Frame) -> bool {
        let Some(desk) = self.desk.as_ref().filter(|_| !f.small) else { return false };
        if desk.fitted {
            desk.margins(f);
            return false;
        }
        let wide = (f.w, f.h) != (1024, 768)
            && f.w >= 1024
            && f.h >= 768
            && crate::uiscale::runtime().active()
            && crate::uiscale::runtime().logical == (f.w, f.h)
            && crate::fixes::global().has("GU32");
        if (f.w, f.h) != (1024, 768) && !wide {
            return false;
        }
        let (px, rgb) = (&desk.pixels, &desk.rgb);
        let (dx, dy) = ((f.w - 1024) / 2, (f.h - 768) / 2);
        let (x0, y0, x1, y1) = f.clip;
        for y in y0.max(dy)..y1.min(dy + 768) {
            for x in x0.max(dx)..x1.min(dx + 1024) {
                f.px[(y * f.w + x) as usize] = rgb[px[((y - dy) * 1024 + x - dx) as usize] as usize];
            }
            f.cover_row(x0.max(dx), y, x1.min(dx + 1024));
        }
        true
    }

    /// The book, with its top-left at (ox, oy) (virtual coordinates on a mapping frame).
    pub fn book(&self, f: &mut Frame, ox: i32, oy: i32) {
        let (ox, oy) = f.map(ox, oy);
        let (x0, y0, x1, y1) = f.clip;
        for y in 0..self.bh {
            let fy = oy + y;
            if fy < y0 || fy >= y1 {
                continue;
            }
            for x in 0..self.bw {
                let fx = ox + x;
                if fx >= x0 && fx < x1 {
                    f.px[(fy * f.w + fx) as usize] = self.rgb[self.book[(y * self.bw + x) as usize] as usize];
                }
            }
            f.cover_row(ox.max(x0), fy, (ox + self.bw).min(x1));
        }
    }

    pub fn sprite(&self, file: u8, idx: u16) -> Option<&spr::Sprite> {
        self.files.get(file as usize)?.get(idx as usize)
    }

    /// Draws sprite `idx` of `file` at (x, y); returns its bounding box (x, y, w, h). On a mapping frame (640
    /// set) the position of an 800 record goes to its 640 twin, others are scaled; the box is returned in
    /// virtual coordinates.
    pub fn draw(&self, f: &mut Frame, file: u8, idx: u16, x: i32, y: i32) -> (i32, i32, i32, i32) {
        self.draw_pal(f, file, idx, x, y, &self.rgb)
    }

    /// [`OrgArt::draw`] through palette `rgb` (Fan, run 82 aa: the gang colours 4..7 remapped from the red art,
    /// crate::gang_colour).
    pub fn draw_pal(&self, f: &mut Frame, file: u8, idx: u16, x: i32, y: i32, rgb: &[u32; 256]) -> (i32, i32, i32, i32) {
        self.draw_keyed(f, file, idx, idx, x, y, rgb)
    }

    fn blit(&self, f: &mut Frame, rgb: &[u32; 256], key: (u8, u16), s: &spr::Sprite, x: i32, y: i32) {
        if key == (0, 28) {
            if let Some(mask) = &self.jail_shadow {
                shade_portrait(f, mask, x + i32::from(s.x), y + i32::from(s.y));
            }
        }
        f.sprite(rgb, s, x, y);
    }

    /// [`OrgArt::draw_pal`] where the 640 position is looked up under the record of `key` instead of the sprite drawn:
    /// a button record holds one position and three faces, so its pressed / disabled faces are drawn at the record's
    /// own 640 position (0x629870 reads the position, not the face, and `Records640` is keyed by the first faces).
    pub fn draw_keyed(&self, f: &mut Frame, file: u8, idx: u16, key: u16, x: i32, y: i32, rgb: &[u32; 256]) -> (i32, i32, i32, i32) {
        if f.small {
            let Some(s) = self.sprite(file, idx) else { return (x, y, 0, 0) };
            let (sx, sy) = self
                .rec640
                .as_ref()
                .and_then(|r| r.get(file, key, x, y).or_else(|| r.get(file, idx, x, y)))
                .unwrap_or_else(|| f.map(x, y));
            f.small = false;
            self.blit(f, rgb, (file, idx), s, sx, sy);
            f.small = true;
            let (bx, by) = (sx + i32::from(s.x), sy + i32::from(s.y));
            let (vx, vy) = Frame::unmap(bx, by);
            let (vx1, vy1) = Frame::unmap(bx + i32::from(s.w), by + i32::from(s.h));
            return (vx, vy, vx1 - vx, vy1 - vy);
        }
        match self.sprite(file, idx) {
            Some(s) => {
                self.blit(f, rgb, (file, idx), s, x, y);
                (x + i32::from(s.x), y + i32::from(s.y), i32::from(s.w), i32::from(s.h))
            }
            None => (x, y, 0, 0),
        }
    }
}

/// Both callers have already mapped the record to physical book pixels. Darken the
/// existing photograph before drawing the keyed ironwork, without changing its palette.
fn shade_portrait(f: &mut Frame, mask: &spr::Sprite, x: i32, y: i32) {
    let (left, top, right, bottom) = f.clip;
    let w = i32::from(mask.w);
    for py in y.max(top)..(y + i32::from(mask.h)).min(bottom) {
        for px in x.max(left)..(x + w).min(right) {
            let alpha = mask.pixels[((py - y) * w + px - x) as usize];
            if alpha != 0 {
                let pixel = &mut f.px[(py * f.w + px) as usize];
                let channel = |shift: u32| (((*pixel >> shift) & 255) * (255 - u32::from(alpha)) + 127) / 255;
                *pixel = channel(16) << 16 | channel(8) << 8 | channel(0);
                f.cover((py * f.w + px) as usize);
            }
        }
    }
}

/// The nav tab strips (group records 0x7AA7B0 left at (51, 0), 0x7AB000 right at (408, 0); coordinate list 4):
/// background sprite 0 of files 0 / 2, tab `i` pressed = sprite 1 + i at x + [0, 86, 171, 255][i]. Zones
/// 700..703 left (Lieutenants, Accountant, Lawyer, Diplomacy), 704..707 right (Newspaper, Graphs, City Maps,
/// Game Options).
pub const NAV_X: [i32; 4] = [0, 86, 171, 255];

/// Organiser text colours. Every organiser text is made by `Org_text_new` 0x629CF0(rec, string, colour) with
/// colour 0 at all 77 call sites read, so the colour comes from the **text record**: `i16 x, i16 y, u16 w,
/// u16 h, u8 fg, u8 bg` (0x14 bytes). `TextObj_ctor` 0x6AEC40 stores fg / bg, 0x6AF0B0 fills the text surface with
/// bg (0 = transparent colour key) and 0x6A3380 / 0x6A29A0 write fg as a **palette index** (book palette,
/// `Newspaper.bmp`) into every set glyph pixel; a `\x02 <byte>` in the string switches fg inline. fg = bg =
/// 0xFF draws the font's own pixels. The 640 twins (0x4CF0 lower) hold the same colours.
pub mod ink {
    /// Normal text: 37 of 77 records (titles, lieutenant info, graph labels, lists) - dark brown 0x331B00.
    pub const TEXT: u8 = 21;
    /// People lists (`+0x13E0 +0x202` the scrolled list 0x50E1E0 / 0x541FA0, `+0x13E4` rows) - 0x472F2B.
    pub const LIST: u8 = 87;
    /// The `+0x13E8` / `+0x13F0` detail pages (0x6004C0, 0x600940, 0x51F1A0) - 0x473B23.
    #[cfg(test)]
    pub const DETAIL: u8 = 101;
    /// 0x6C7390: first two rows of each of its 6 blocks (the third row is `TEXT`) - red 0xCF231B.
    pub const HIGHLIGHT: u8 = 178;
    /// `+0x13C4 +0x4DA` (0x5FF5E0) - olive 0x4B4B13.
    #[cfg(test)]
    pub const OLIVE: u8 = 136;
    /// The four gang colours (table 0x7AF9FC indexed by `Game_gang_colour(gang)`, `re/notes/run10_organiser_handover.md`):
    /// the override fg of the lawyer right page (`Org_draw_lawyer_right` 0x475DA0, `+0x39BC`) and the fixed colour of
    /// the 0x6C91A0 rows `+0x13F0 +0x31E/+0x364/+0x3AA/+0x3F0` - 0xD7274F, 0x00CF00, 0x6B9FD3, 0xF3931B.
    pub const ROWS4: [u8; 4] = [188, 8, 227, 209];
}

/// (fg, bg) of the text record at `va` (bytes +8 / +9).
#[cfg(test)]
pub fn text_rec_colours(exe: &[u8], va: u32) -> Option<(u8, u8)> {
    pe_slice(exe, va + 8, 2).map(|b| (b[0], b[1]))
}

impl OrgArt {
    /// The RGB of a text record's fg palette index (book palette).
    pub fn ink(&self, idx: u8) -> u32 {
        self.rgb[usize::from(idx)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_book_supplies_both_sets_without_a_program() {
        let Some(root) = crate::pack_table_tests::generated_pack("book") else { return };
        let g = GameDir::without_executable(&root).with_pack(&root, false).with_independent(vec![]);
        let book = read_book(&g).unwrap();
        let common = crate::org_rec::Common::load(&book).unwrap();
        let tabs = crate::org_rec::LtTabs::load(&book).unwrap();
        assert_eq!(tabs.heads.len(), 8);
        assert_eq!(common.nav_left.items.r640.len(), 4);
        assert!(common.nav_right.rec.r800.x > common.nav_right.rec.r640.x);
        assert!(Records640::load(&book).is_some());
        assert!(pe_slice(&book, BOOK_BASE - 1, 1).is_none());
        assert!(pe_slice(&book, SET800 + SET_LEN, 1).is_none());
        let path = root.join(formats::independent::BOOK_FILE);
        std::fs::write(&path, &book[..book.len() - 1]).unwrap();
        assert!(read_book(&g).unwrap_err().contains("book.bin"));
        std::fs::write(path, vec![0; book.len()]).unwrap();
        assert!(read_book(&g).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn desk_props_fit_logical_margins_and_respect_repaint_clips() {
        let mut desk = Desk { fitted: true, pixels: vec![], rgb: [0; 256], props: Some(vec![255; 8]), clutter: None, extras: None };
        let mut f = Frame::new(1280, 720);
        desk.draw_props(&mut f, 240, 60);
        assert!(f.px.iter().all(|&p| p == 0)); // incomplete strip
        let sheet = [100, 50, 20, 128].repeat(PROPS.len() * (PROP_SIZE * PROP_SIZE) as usize);
        desk.props = Some(sheet);
        for (w, h, count) in [(800, 600, 0), (1024, 768, 1), (1280, 720, 5), (1365, 768, 5), (2560, 1440, 5)] {
            let mut f = Frame::new(w, h);
            let (ox, oy) = ((w - 800) / 2, (h - 600) / 2);
            desk.draw_props(&mut f, ox, oy);
            let mut shown = 0;
            for (dx, dy, _) in PROPS {
                let x = ox + dx + if dx > 0 { 800 } else { 0 };
                if (0..w).contains(&x) && f.px[((oy + dy) * w + x) as usize] != 0 {
                    shown += 1;
                }
            }
            assert_eq!(shown, count);
            for row in f.px.chunks_exact(w as usize) {
                assert!(row[ox as usize..ox as usize + 800].iter().all(|&p| p == 0));
            }
        }
        f.clip = (190, 350, 200, 360);
        desk.draw_props(&mut f, 240, 60);
        assert_eq!(f.px.iter().filter(|&&p| p != 0).count(), 100);
        assert_eq!(f.px[350 * 1280 + 190], 0x32190a);
    }

    #[test]
    fn desk_clutter_tucks_under_the_book_and_drops_whole_objects() {
        let sheet = [70, 80, 90, 255].repeat(CLUTTER.len() * (PROP_SIZE * PROP_SIZE) as usize);
        let desk = Desk { fitted: true, pixels: vec![], rgb: [0; 256], props: None, clutter: Some(sheet), extras: None };
        for (w, h, count) in [(800, 600, 0), (1024, 768, 1), (1280, 720, 4), (1365, 768, 5), (1920, 1080, 7)] {
            let mut f = Frame::new(w, h);
            let (ox, oy) = ((w - 800) / 2, (h - 600) / 2);
            desk.draw_props(&mut f, ox, oy);
            for row in f.px.chunks_exact(w as usize) {
                assert!(row[ox as usize..ox as usize + 800].iter().all(|&p| p == 0));
            }
            let shown = CLUTTER.iter().filter(|&&(dx, dy, _)| {
                let x = ox + dx + if dx > 0 { 800 } else { 0 };
                (0..w).contains(&x) && f.px[((oy + dy) * w + x) as usize] != 0
            }).count();
            assert_eq!(shown, count);
        }
    }

    #[test]
    fn life_size_props_keep_their_centres_and_drop_whole_groups() {
        // A coloured pixel at the centre of each otherwise clear cutout.
        let markers = |frames: &[Cutout], bytes: usize| {
            let mut sheet = Vec::new();
            for &(_, _, w, h) in frames {
                let centre = sheet.len() + ((w * (h / 2) + w / 2) * 4) as usize;
                sheet.resize(sheet.len() + (w * h * 4) as usize, 0);
                sheet[centre..centre+4].copy_from_slice(&[100, 50, 20, 128]);
            }
            assert_eq!(sheet.len(), bytes);
            Some(sheet)
        };
        let mut desk = Desk {
            fitted: true, pixels: vec![], rgb: [0; 256],
            props: markers(&OBJECTS, 2_001_152), clutter: markers(&PAPERS, 4_394_816),
            extras: Some(vec![255; 8]), // invalid extension keeps earlier placements
        };
        for (w, h, count) in [(1024, 768, 0), (1280, 720, 4), (1365, 768, 5),
                              (1920, 1080, 10), (2560, 1440, 12)] {
            let mut frame = Frame::new(w, h);
            let (ox, oy) = ((w-800)/2, (h-600)/2);
            desk.draw_props(&mut frame, ox, oy);
            assert_eq!(frame.px.iter().filter(|&&p| p != 0).count(), count);
            if count > 0 {
                assert_eq!(frame.px[((oy+149)*w + ox-55) as usize], 0x32190a);
            }
            if w == 1280 {
                assert_eq!(frame.px[((oy+440)*w + ox-106) as usize], 0x32190a);
                assert_eq!(frame.px[((oy+134)*w + ox+908) as usize], 0x32190a);
            }
        }
        desk.extras = markers(&EXTRAS, 761_072);
        for (w, h, count) in [(1024, 768, 0), (1280, 720, 9), (1365, 768, 9),
                              (1920, 1080, 12), (2560, 1440, 13)] {
            let mut frame = Frame::new(w, h);
            let (ox, oy) = ((w-800)/2, (h-600)/2);
            desk.draw_props(&mut frame, ox, oy);
            assert_eq!(frame.px.iter().filter(|&&p| p != 0).count(), count);
            if w == 1280 {
                for &(dx, dy, width, _) in &EXTRAS {
                    assert!(dx.abs() >= width/2);
                    let x = ox + dx + if dx > 0 { 800 } else { 0 };
                    assert_eq!(frame.px[((oy+dy)*w + x) as usize], 0x32190a);
                }
            }
        }
    }

    #[test]
    fn measured_props_clip_at_screen_and_book_not_at_the_desk_trim() {
        let mut desk = Desk {
            fitted: true, pixels: vec![], rgb: [0; 256],
            props: None, clutter: None, extras: None,
        };
        assert_eq!(sheet_bytes(&MEASURED_PAPERS), 5_288_256);
        assert_eq!(sheet_bytes(&MEASURED_EXTRAS), 3_608_608);
        // Give the off-screen phone and cigar dish identifiable source pixels.
        let mut sheet = vec![0; sheet_bytes(&MEASURED_EXTRAS)];
        for (i, x, y) in [(1, 0, 0), (2, 1279, 719)] {
            let (dx, dy, w, h) = MEASURED_EXTRAS[i];
            let col = x - (240 + dx + if dx > 0 { 800 } else { 0 } - w/2);
            let row = y - (60 + dy - h/2);
            let at = sheet_bytes(&MEASURED_EXTRAS[..i]) + ((row*w + col)*4) as usize;
            sheet[at..at+4].copy_from_slice(&[1, 2, 3, 255]);
        }
        desk.extras = Some(sheet);
        let mut f = Frame::new(1280, 720);
        desk.draw_props(&mut f, 240, 60);
        assert_eq!(f.px[0], 0x010203);
        assert_eq!(f.px[1280*720-1], 0x010203);
        desk.props = Some(vec![255; sheet_bytes(&OBJECTS)]);
        desk.clutter = Some(vec![255; sheet_bytes(&MEASURED_PAPERS)]);
        desk.extras.as_mut().unwrap().fill(255);
        for (w, h) in [(1024, 768), (1280, 720), (1920, 1080), (2560, 1440)] {
            let mut f = Frame::new(w, h);
            let (ox, oy) = ((w-800)/2, (h-600)/2);
            f.set_clip(1, 1, w-1, h-1);
            desk.draw_props(&mut f, ox, oy);
            assert!(f.px.iter().any(|&p| p != 0));
            for (y, row) in f.px.chunks_exact(w as usize).enumerate() {
                assert_eq!((row[0], row[w as usize-1]), (0, 0));
                if (oy..oy+600).contains(&(y as i32)) {
                    assert!(row[ox as usize..ox as usize+800].iter().all(|&p| p == 0));
                }
            }
        }
    }

    #[test]
    fn narrow_desk_is_dressed_at_1024_only_and_leaves_the_book_alone() {
        let mut desk = Desk {
            fitted: true, pixels: vec![], rgb: [0; 256],
            props: Some(vec![255; sheet_bytes(&OBJECTS)]),
            clutter: Some(vec![255; sheet_bytes(&MEASURED_PAPERS)]),
            extras: Some(vec![255; sheet_bytes(&MEASURED_EXTRAS)]),
        };
        let drawn = |desk: &Desk, w: i32, h: i32, clip: Option<(i32, i32, i32, i32)>| {
            let mut f = Frame::new(w, h);
            if let Some((x0, y0, x1, y1)) = clip {
                f.set_clip(x0, y0, x1, y1);
            }
            desk.draw_props(&mut f, (w - 800) / 2, (h - 600) / 2);
            f.px
        };
        // The small pages and any other narrow desk keep their bare surface.
        for (w, h) in [(640, 480), (800, 600), (1023, 768), (1024, 767), (1100, 768)] {
            assert!(drawn(&desk, w, h, None).iter().all(|&p| p == 0), "{w}x{h}");
        }
        let full = drawn(&desk, 1024, 768, None);
        let at = |x: usize, y: usize| full[y * 1024 + x];
        for y in 84..684 {
            assert!((112..912).all(|x| at(x, y) == 0), "row {y}");
        }
        // Something on all four sides, in the book's shadow beside the cover.
        for (near, far) in [((111, 420), (80, 420)), ((912, 280), (950, 280)), ((552, 83), (552, 40)), ((657, 684), (657, 730))] {
            assert!(at(near.0, near.1) != 0 && at(near.0, near.1) < at(far.0, far.1), "{near:?}");
        }
        // A repaint of part of the desk gives the same pixels and no others.
        let part = drawn(&desk, 1024, 768, Some((40, 60, 300, 700)));
        for (i, (&a, &b)) in part.iter().zip(&full).enumerate() {
            let inside = (40..300).contains(&(i % 1024)) && (60..700).contains(&(i / 1024));
            assert_eq!(a, if inside { b } else { 0 });
        }
        // A pack without one of the sheets, or with a sheet of another size, still draws the rest.
        desk.extras = None;
        desk.props.as_mut().unwrap().truncate(4);
        assert!(drawn(&desk, 1024, 768, None).iter().any(|&p| p != 0));
    }

    #[test]
    fn fitted_desk_covers_every_margin_without_moving_the_book() {
        let mut desk = Desk { fitted: true, props: None, clutter: None, extras: None, pixels: vec![1; (DESK_W * DESK_H) as usize], rgb: [0; 256] };
        desk.rgb[1] = 1;
        desk.rgb[2] = 2;
        for row in desk.pixels.chunks_mut(DESK_W as usize) {
            for x in [32, 495, 1296, 1759] {
                row[x] = 2;
            }
        }
        for (w, h) in [(800, 600), (901, 675), (1024, 768), (1229, 768), (1365, 768), (1792, 768), (2560, 1440)] {
            let mut f = Frame::new(w, h);
            desk.margins(&mut f);
            let (ox, oy) = ((w - 800) / 2, (h - 600) / 2);
            for (y, row) in f.px.chunks(w as usize).enumerate() {
                let inside = (oy..oy + 600).contains(&(y as i32));
                for (x, &pixel) in row.iter().enumerate() {
                    assert_eq!(pixel == 0, inside && (ox..ox + 800).contains(&(x as i32)));
                }
                if w >= 1024 {
                    for x in [32, ox - 1, ox + 800, w - 33] {
                        assert_eq!(row[x as usize], 2);
                    }
                }
            }
        }
    }

    #[test]
    fn jail_shadow_modulates_only_the_clipped_portrait() {
        let mut f = Frame::new(4, 2);
        f.px.fill(0xff8040);
        f.clip = (1, 0, 4, 1);
        let mask = spr::Sprite { w: 4, h: 2, x: 0, y: 0, frame_w: 4, frame_h: 2, pixels: vec![255, 255, 127, 0, 255, 255, 255, 255] };
        shade_portrait(&mut f, &mask, -1, 0);
        assert_eq!(f.px[1], 0x804020);
        f.px[1] = 0xff8040;
        assert!(f.px.iter().all(|&p| p == 0xff8040));
    }

    /// Text record colours read from the exe (records of the 800 set; the 640 twins are equal).
    #[test]
    fn text_record_colours() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let cases: [(u32, u8); 10] = [
            (0x7AA7B0 + 0x70, ink::TEXT),       // +0x13C4 +0x70 (95, 50) title
            (0x7AEA98 + 0x26, ink::TEXT),       // +0x140C +0x26 Graph_prepare 0x440390
            (0x7AC8E0 + 0x202, ink::LIST),      // +0x13E0 +0x202 list 0x50E1E0
            (0x7AD758 + 0x62, ink::DETAIL),     // +0x13E8 +0x62 0x6004C0
            (0x7AD460 + 0x10A, ink::HIGHLIGHT), // +0x13F4 +0x10A 0x6C7390
            (0x7AD460 + 0x132, ink::TEXT),      // +0x13F4 +0x132 0x6C7390 third row
            (0x7AA7B0 + 0x4DA, ink::OLIVE),     // +0x13C4 +0x4DA 0x5FF5E0
            (0x7ACEE8 + 0x31E, ink::ROWS4[0]),
            (0x7ACEE8 + 0x364, ink::ROWS4[1]),
            (0x7ACEE8 + 0x3F0, ink::ROWS4[3]),
        ];
        for (va, fg) in cases {
            assert_eq!(text_rec_colours(&exe, va), Some((fg, 0)), "record {va:#X}");
            assert_eq!(text_rec_colours(&exe, va - SET_LEN), Some((fg, 0)), "640 twin of {va:#X}");
        }
    }

    /// Run 51 f audit of the `Org_text_new` 0x629CF0 call sites (all with colour 0, except the clipboard list
    /// 0x50E000, which passes its row's own colour): the records whose texts the port draws under the page default
    /// `ink::TEXT` (no record of their own in the draw) all have fg 21; the other records (LIST rows 0x5FC8F0 /
    /// 0x69DAB0 / 0x50E1E0 / 0x541FA0, DETAIL / 74 / 176 / 12 of the accountant panels 0x51F1A0 / 0x51F450 /
    /// 0x51F620, 146 / 177 of the finance sheet 0x51FA90, OLIVE squad rows 0x5FF5E0, DETAIL cards 0x6004C0 /
    /// 0x600940, HIGHLIGHT / ROWS4 / DETAIL of 0x6C7390 / 0x6C91A0) are drawn with their record's own fg
    /// (`TextRec::ink`).
    #[test]
    fn default_ink_records_are_text() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let mut vas = vec![
            0x7AEA98 + 0x26, // Graph_prepare 0x440390 title
            0x7AA7B0 + 0x70, // resource page titles 0x531030 .. 0x532600
            0x7AF078 + 0x39C, // 0x5FC8F0, member +0x1410
        ];
        vas.extend([0xDC, 0xF0, 0x104, 0x118].map(|o| 0x7AEA98 + o)); // graph gang names
        vas.extend([0x34, 0x48, 0x5C, 0x96, 0xAA, 0x59E, 0x5B2, 0x5C6, 0x5E0, 0x5F4].map(|o| 0x7AA7B0 + o)); // 0x5FF5E0
        vas.extend([0x16, 0x2A, 0x3E, 0xB4, 0xC8].map(|o| 0x7AB460 + o)); // hood / recruit / gang cards
        vas.extend([0x3B0, 0x3C4, 0x3D8, 0x3EC].map(|o| 0x7AF078 + o)); // CD panel 0x704A50
        vas.extend((0..12).flat_map(|k| [0x7AF078 + 0x1BC + 0x14 * k, 0x7AF078 + 0x2AC + 0x14 * k])); // save names / dates
        vas.extend((0..7).map(|k| 0x7AEBC8 + 0x3B6 + 0x14 * k)); // diplomacy informer text
        vas.extend([0x3C, 0x50, 0x64, 0x78].map(|o| 0x7AEBC8 + o)); // diplomacy left page
        for va in vas {
            assert_eq!(text_rec_colours(&exe, va), Some((ink::TEXT, 0)), "record {va:#X}");
        }
        // The records that differ, as the port's pages read them.
        let exe = &exe;
        let rows = |b: u32, n: u32| (0..n).map(|k| text_rec_colours(exe, b + 0x14 * k).unwrap().0).collect::<Vec<_>>();
        assert_eq!(rows(0x7AB000 + 0x21A, 8), [ink::LIST; 8]); // front rows 0x69DAB0
        assert_eq!(rows(0x7ACC48 + 0xA6, 4), [ink::LIST; 4]); // job card rows 0x5FC8F0
        assert_eq!(rows(0x7AD758 + 0x3A8, 8), [12; 8]); // tax weeks 0x51F450
        assert_eq!(rows(0x7AD758 + 0x538, 3), [74; 3]); // audit values 0x51F620
        assert_eq!(text_rec_colours(exe, 0x7ADFB0 + 0x108), Some((177, 0))); // finance week 0x51FA90
        assert_eq!(text_rec_colours(exe, 0x7ADFB0 + 0x154), Some((146, 0))); // finance values
    }

    /// The 640 twins of known 800 records (skips without an install copy in `re/original`).
    #[test]
    fn records_640() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let r = Records640::load(&exe).unwrap();
        println!("{} sprite records", r.len());
        assert!(!r.is_empty());
        // The left nav strip's record (common +0x15E): 0x7AB15E (747, 555) -> 0x7A646E (599, 427).
        assert_eq!(r.get(file::LT_RIGHT, 123, 747, 555), Some((599, 427)));
        // Left nav strip (group record 0x7AA7B0, file 0 background 0) at (51, 0) -> 0x7A5AC0 (42, 0).
        assert_eq!(r.get(file::LT_LEFT, 0, 51, 0), Some((42, 0)));
        let (a, b) = (pe_slice(&exe, SET640, 16).unwrap(), pe_slice(&exe, SET800, 16).unwrap());
        assert_eq!((a[0], b[0]), (42, 51));
    }

    /// The organiser fonts of `Organiser_load_fonts` 0x5FEDF0 (`<dir>\SP_HEADLINE_FONT.spr`, `SP_TITLE_FONT`,
    /// `SP_LEADER_FONT`, font objects 0x6A2770) parse as sprite banks in both sets; the 640 glyphs are smaller.
    #[test]
    fn fonts_640_and_800() {
        let Ok(g) = GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        for name in ["SP_HEADLINE_FONT.spr", "SP_TITLE_FONT.spr", "SP_LEADER_FONT.spr", "Font.spr"] {
            let mut hs = Vec::new();
            for dir in ["640", "800"] {
                let Ok(d) = g.read(&format!("Graphics/Interface/{dir}/{name}")) else { return };
                let f = spr::parse(&d).unwrap();
                let h = f.iter().map(|s| s.frame_h.max(s.h)).max().unwrap_or(0);
                let a = f.get(b'A' as usize).map(|s| (s.w, s.h, s.frame_w, s.frame_h));
                println!("{dir}/{name}: {} glyphs, max height {h}, 'A' {a:?}", f.len());
                hs.push(h);
            }
            assert!(hs[0] <= hs[1], "{name}: 640 glyphs not smaller");
        }
    }

    /// The map window records `+0x13D4` / `+0x13D0` of both sets and the edge mapping of the 640 map window.
    #[test]
    fn map_record_640() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        let r = map_records(&exe).unwrap();
        assert_eq!(r, ([56, 51, 689, 523], [44, 40, 553, 419]));
        let rd = |va: u32| pe_slice(&exe, va, 8).map(|b| [0, 2, 4, 6].map(|o| i16::from_le_bytes([b[o], b[o + 1]])));
        assert_eq!(rd(MAP_REC800_RIGHT), Some([410, 51, 335, 523]));
        assert_eq!(rd(MAP_REC800_RIGHT - 0x4CF0), Some([325, 40, 273, 419]));
        // Record edges go to the 640 record's edges; other values are scaled.
        assert_eq!(map_edge_640(Some(r), 0, 56), 44);
        assert_eq!(map_edge_640(Some(r), 0, 745), 597);
        assert_eq!(map_edge_640(Some(r), 1, 51), 40);
        assert_eq!(map_edge_640(Some(r), 1, 574), 459);
        assert_eq!(map_edge_640(Some(r), 0, 410), 328);
        assert_eq!(map_edge_640(None, 0, 745), 596);
    }

    /// The strings used by menus and organiser prompts are read from the installed executable when present.
    #[test]
    fn exe_text_at_reads_installed_literals() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Ok(exe) = g.read_executable() else { return };
        for (va, len) in [
            (0x7B_DBD8, 85),
            (0x7B_4DCC, 25), (0x7B_4DE8, 22), (0x7B_4E00, 25), (0x7B_4E1C, 23), (0x7B_4E34, 14),
            (0x7B_4BE8, 75), (0x7B_4BA8, 62), (0x7B_4B58, 77),
            (0x7A_55C0, 54), (0x7A_55F8, 50), (0x7A_557C, 66),
        ] {
            let text = pe_text_at(&exe, va, 128).expect("installed string address resolves");
            assert_eq!(text.len(), len);
            let raw = pe_slice(&exe, va, len as u32 + 1).unwrap();
            assert_eq!(&raw[..len], text.as_bytes());
            assert_eq!(raw[len], 0);
        }
    }
}
