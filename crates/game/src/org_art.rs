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

pub struct OrgArt {
    /// The book's palette (`Newspaper.bmp`), used for all organiser art.
    pub rgb: [u32; 256],
    pub book: Vec<u8>,
    /// Book size: 800×600 or 640×480.
    pub bw: i32,
    pub bh: i32,
    /// The desk picture of the 1024×768 mode (`Newspaper1024.bmp`, `+0x45FC/+0x4600` = 112, 84 of the 800×600
    /// book inside it): pixels and its own palette. The original loads it instead of `Newspaper.bmp` when the game
    /// runs at 1024×768; `None` in the 640 set and when the file is missing.
    pub desk: Option<(Vec<u8>, [u32; 256])>,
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

/// `len` bytes at virtual address `va` of a PE image (from its section table).
pub fn pe_slice(exe: &[u8], va: u32, len: u32) -> Option<&[u8]> {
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

/// `selected executable` of [`game_dir`], read once (run 80 b: the organiser's record tables were each read from a new copy
/// of the 4 MB file the first time a page drew them: 10-30 ms on the first visit of a page).
pub fn exe() -> Option<&'static [u8]> {
    static EXE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    EXE.get_or_init(|| game_dir()?.read_executable().ok()).as_deref()
}

/// Reads a bounded, NUL-terminated ASCII string from the installed executable by virtual address.
pub fn exe_text_at(va: u32, max_len: usize) -> Option<&'static str> {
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
            true => Some(g.read_executable().ok().and_then(|e| Records640::load(&e)).ok_or("selected executable: no 640 records")?),
            false => None,
        };
        let map_rec = match small {
            true => g.read_executable().ok().and_then(|e| map_records(&e)),
            false => None,
        };
        // The 1024×768 desk (optional: the 800 book alone is still drawn when it is missing or of another size).
        let desk = match small {
            true => None,
            false => read("Newspaper1024.bmp").ok().and_then(|d| bmp::parse(&d).ok()).filter(|d| (d.w, d.h) == (1024, 768)).map(|d| {
                let mut rgb = [0u32; 256];
                for (i, c) in rgb.iter_mut().enumerate() {
                    let p = d.palette.get(i as u8);
                    *c = (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32;
                }
                (d.pixels, rgb)
            }),
        };
        Ok(OrgArt { rgb, book: b.pixels, bw, bh, desk, files, rec640, map_rec })
    }

    /// The 1024×768 desk picture over the whole frame (the original's `Newspaper1024.bmp`, which holds the book at
    /// (112, 84)). Only at exactly 1024×768; returns false (nothing drawn) otherwise.
    pub fn desk(&self, f: &mut Frame) -> bool {
        let Some((px, rgb)) = self.desk.as_ref().filter(|_| (f.w, f.h) == (1024, 768) && !f.small) else { return false };
        let (x0, y0, x1, y1) = f.clip;
        for y in y0.max(0)..y1.min(768) {
            for x in x0.max(0)..x1.min(1024) {
                f.px[(y * f.w + x) as usize] = rgb[px[(y * 1024 + x) as usize] as usize];
            }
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
            f.sprite(rgb, s, sx, sy);
            f.small = true;
            let (bx, by) = (sx + i32::from(s.x), sy + i32::from(s.y));
            let (vx, vy) = Frame::unmap(bx, by);
            let (vx1, vy1) = Frame::unmap(bx + i32::from(s.w), by + i32::from(s.h));
            return (vx, vy, vx1 - vx, vy1 - vy);
        }
        match self.sprite(file, idx) {
            Some(s) => {
                f.sprite(rgb, s, x, y);
                (x + i32::from(s.x), y + i32::from(s.y), i32::from(s.w), i32::from(s.h))
            }
            None => (x, y, 0, 0),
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
    #[cfg(test)]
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
