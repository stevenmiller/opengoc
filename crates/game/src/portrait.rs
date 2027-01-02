// SPDX-License-Identifier: GPL-3.0-or-later
//! Face portraits on the organiser's cards, the newspaper's photos and the front end (docs/systems/frontend.md
//! "Portraits").
//!
//! The original builds a portrait once per person from the people tables of `Heads.dat` (`Heads_load` 0x53FD80;
//! the organiser loads `Interface\800\Heads.dat` with a portrait size of 80×80, 64×64 at 640×480,
//! `Organiser_load_sprites` 0x5FDF90) and draws it with `Portrait_draw` 0x53E610 at a card record (e.g. the
//! lieutenant / lawyer card `+0x1C` = (59, 73)). There are three builders (run 34 piece G):
//!
//! - **Cards** (0x53F130 -> 0x53D690, heads 0x7AFA00 = `Heads.dat`): every in-game user: the organiser's cards and
//!   lists, the report rolodex, the Gangs page, the building window header 0x6B4BC0, the lieutenant list window
//!   0x700B30. The face file's sprite `list[0]` (17 in every shipped face: the whole 80×80 photo, a white ground of
//!   palette index 3 behind the person) is drawn **first**, then the parts below. The hats' boxes are filled with
//!   index 3 too, so they vanish into that white ground (run 34: without `list[0]` every hat stood in a white box
//!   on the card). No fill, no remap.
//! - **Newspaper** (`Portrait_get` 0x53F4E0 -> `Portrait_build` 0x53E090, heads 0x7AFA04 = `Hatless Heads.dat`,
//!   only the `News_*` functions): the surface is filled with 0, no `list[0]`, and at the end every pixel goes
//!   through the table 0x7A4D78 of the exe (`FUN_005D0C30`: `p = table[p · 4]`), which maps the colours to the
//!   palette's sepia greys (0, 1, 3, 34, 65, … 255): the paper's photos are black and white, without hats.
//! - **Front end** (0x53F260 -> 0x53DB80, `Graphics\Menu\Heads.dat`): `list[0]` first like the cards; the seed is
//!   the person's id alone (`srand(+0x40)`).
//!
//! Resolution: 0x5FDF90 builds the path from the organiser's interface folder `+0x11EC` (`Graphics\Interface\640`
//! or `\800`): `<dir>\Heads.dat` (and `Hatless Heads.dat`) with the Faces folder `<dir>\Faces` and the size
//! `(-(screen width == 640) & -16) + 0x50` = 64 at 640 wide, else 80. The heads objects are made once (statics
//! 0x7AFA00 / 0x7AFA04), so the screen width at the first organiser decides. Both sets are loaded here and
//! [`set_small`] picks one (the 640 `Heads.dat` is the same file as the 800 one; the `Faces` sprites differ).
//!
//! The parts (all three builders): `srand(game +0x16E0 + person +0x40)`; an outfit slot from the person type
//! (`+0x0A`): 0x1F (lieutenant) 0, 0x1A / 0x1B / 0x1E (accountant, lawyer, boss) 3, 0x1C / 0x1D (hoods) 3 when
//! `+0x84` has 0x400000 (predefined hood), else 1 for an even id and 2 for an odd one (other types: see `slot`); the
//! face = bits 0–5 of `+0x24`, its outfit group (face `+4`) gives the slot's list of clothes sets, one picked by
//! `rand() % n`; each part of the clothes' first layer picks `rand() % count`, the second layer reuses those
//! picks. Drawn in this order at (0, 0): the first layer's parts, the face file's sprites `list[1]`, `list[4] +
//! bits 6–7`, `list[3] + bits 8–10`, `list[2] + bit 11`, `list[5] + bits 12–14` of `+0x24`, then the second layer
//! (hats). Every blit (`Portrait_blit_sprite` 0x53F770 -> 0x5CEBF0) copies the non-zero pixels; the surface's
//! colour key is 0 (0x5CEA70), so 0 stays transparent on the card.

use crate::gfx::Frame;
use formats::{heads, spr, GameDir};
use sim::rng::CrtRng;
use sim::world::{Class, ObjId, World};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Portrait size at 800×600 and above (`Heads_load` arguments `+0x28` / `+0x2C`).
pub const SIZE: i32 = 80;
/// Portrait size at 640×480 (0x5FDF90: 0x50 − 16).
pub const SIZE_640: i32 = 64;

pub struct Heads {
    tables: heads::Heads,
    /// Sprite files by lower-case name, or numeric key in a portrait pack.
    files: HashMap<String, Vec<spr::Sprite>>,
    /// The optional pack's indices are independent of the book and menu palettes.
    palette: Option<Arc<[u32; 256]>>,
    independent: bool,
    /// Portrait width and height.
    size: i32,
}

/// The 800 set (`[0]`) and the 640 set (`[1]`) of `Heads.dat` (heads object 0x7AFA00: the cards).
static HEADS: OnceLock<[Option<Heads>; 2]> = OnceLock::new();
/// The same two sets of `Hatless Heads.dat` (0x7AFA04: the newspaper's photos).
static HATLESS: OnceLock<[Option<Heads>; 2]> = OnceLock::new();
/// The newspaper photos' remap (the bytes 0, 4, 8, … of the 256 dwords at 0x7A4D78 in the exe; `FUN_005D0C30`).
static SEPIA: OnceLock<Option<[u8; 256]>> = OnceLock::new();
thread_local! {
    /// The 640 set in use ([`set_small`]). Per thread (as `org_art`'s 640 switch): the game draws on its main thread,
    /// and the unit tests that switch it (`faces_640_and_800`) no longer change the portraits of tests running in
    /// parallel (run 35 L: the race behind the occasional `accountant_right_pages_and_tabs` failure).
    static SMALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// The C runtime generator: every builder (0x53D690 / 0x53DB80 / 0x53E090) reseeds it with `srand` and draws the
// outfit and its parts from it (run 50 d5), and leaves it there for the main thread's later draws
// (`crate::crt::set_main`: a scenario's informer levels in `App_start_game`, the organiser's orders, the ambient
// scan), not for `Game_tick`'s (the sim thread's own generator, run 50 f5). Roster cards acquire a portrait on
// refill. Other views can still request a portrait at draw time.

fn small() -> bool {
    SMALL.with(|s| s.get())
}
/// The exe address of the remap table.
pub const SEPIA_TABLE: u32 = 0x7A4D78;

pub fn init(g: &GameDir) {
    let load = |file: &'static str| {
        [false, true].map(|small| match Heads::load(g, small, file) {
            Ok(h) => Some(h),
            Err(e) => {
                eprintln!("portraits ({file}, {}): {e}", if small { 640 } else { 800 });
                None
            }
        })
    };
    HEADS.get_or_init(|| load("Heads.dat"));
    HATLESS.get_or_init(|| load("Hatless Heads.dat"));
    SEPIA.get_or_init(|| {
        // Independent newsprint already uses the pack palette's luminance.
        if g.is_independent() {
            return None;
        }
        let exe = g.read_executable().ok()?;
        let b = crate::org_art::pe_slice(&exe, SEPIA_TABLE, 1024)?;
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = *b.get(4 * i)?;
        }
        Some(t)
    });
}

/// Uses the 640 set (screen width 640, the original's `DAT_007c0028 == 0x280`) or the 800 set.
pub fn set_small(on: bool) {
    SMALL.with(|s| s.set(on));
}

/// The set in use of `sets`; the 800 set when the 640 one is missing.
fn pick(sets: &'static OnceLock<[Option<Heads>; 2]>) -> Option<&'static Heads> {
    let sets = sets.get()?;
    if small() {
        if let Some(h) = &sets[1] {
            return Some(h);
        }
    }
    sets[0].as_ref()
}

/// The cards' heads set in use.
fn heads() -> Option<&'static Heads> {
    pick(&HEADS)
}

/// The newspaper's heads set in use (`Hatless Heads.dat`; the cards' set when that file is missing).
fn hatless() -> Option<&'static Heads> {
    pick(&HATLESS).or_else(heads)
}

/// Which builder: the cards' 0x53D690 and the front end's 0x53DB80 draw the face's whole photo `list[0]` first,
/// the newspaper's `Portrait_build` 0x53E090 does not and remaps the result to the sepia greys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Photo,
    /// GU43: an extra view of a candidate, not a roster refill. Leave the main RNG alone.
    Preview,
    News,
}

/// The front end's set (`MainMenu_init` 0x634B20: `Heads_load(Graphics\Menu\Heads.dat, Graphics\Menu\, 64, 64)`).
static MENU: OnceLock<Option<Heads>> = OnceLock::new();

/// Loads the front end's heads (`Graphics\Menu\Heads.dat`, faces in `Graphics\Menu\Faces`).
pub fn init_menu(g: &GameDir) {
    MENU.get_or_init(|| Heads::load_dir(g, "Graphics/Menu/", SIZE_640).ok());
}

/// A front-end portrait (Hall of Fame entries, the Change Details leader): `Person_from_record` 0x5A30A0 gives the
/// type byte and face bits, `FE_draw_person` 0x645C30 builds it with the front end's heads (0x53F260 ->
/// 0x53DB80: `srand(+0x40)`, the person's id alone, and the face's photo `list[0]` first).
pub fn build_face(bits: u32, type_id: u8, id: u32) -> Option<Portrait> {
    let h = MENU.get().and_then(Option::as_ref)?;
    build_parts(h, bits, slot_of_type(type_id, id, 0), id, Style::Photo)
}

/// `+0xAA0` of the front end (`FUN_00647350` 0x647350, called by `MainMenu_init`): the number of distinct male faces
/// (low byte of each dword) over the 14 name groups of the front end's heads, which is the first female face of the
/// New Game arrows. `None` before [`init_menu`] or without the file (33 with the shipped Heads.dat).
pub fn menu_male_face_count() -> Option<u32> {
    let h = MENU.get().and_then(Option::as_ref)?;
    Some(male_face_count(&h.tables.parts))
}

/// The count of [`menu_male_face_count`] for given name-group parts.
pub fn male_face_count(parts: &[(Vec<u32>, Vec<u32>)]) -> u32 {
    let mut seen = [false; 256];
    for (male, _) in parts.iter().take(14) {
        for &f in male {
            seen[(f & 0xFF) as usize] = true;
        }
    }
    seen.iter().filter(|&&s| s).count() as u32
}

/// The part counts of face `face` that `Leader_face_parts` 0x6475D0 splits the look counter by: Heads.dat face
/// record values 4, 3, 2, 5 (hair, eyes, nose, mouth).
pub fn face_counts(face: usize) -> [u32; 4] {
    let k = MENU.get().and_then(Option::as_ref).and_then(|h| h.tables.faces.get(face)).map(|f| f.kinds.clone()).unwrap_or_default();
    let at = |i: usize, d: u32| k.get(i).copied().filter(|&v| v > 0).unwrap_or(d);
    [at(4, 4), at(3, 6), at(2, 2), at(5, 4)]
}

/// Draws a portrait with its top-left at (x, y) (no 640 mapping).
pub fn blit_at(f: &mut Frame, rgb: &[u32; 256], p: &Portrait, x: i32, y: i32) {
    let rgb = p.palette.as_deref().unwrap_or(rgb);
    let (x0, y0, x1, y1) = f.clip;
    let n = p.size;
    for r in 0..n {
        for c in 0..n {
            let v = p.px[(r * n + c) as usize];
            let (fx, fy) = (x + c, y + r);
            if v != 0 && fx >= x0 && fy >= y0 && fx < x1 && fy < y1 {
                f.px[(fy * f.w + fx) as usize] = p.print.as_ref().map_or(rgb[v as usize], |pixels| pixels[(r * n + c) as usize]);
                f.cover((fy * f.w + fx) as usize);
            }
        }
    }
}

impl Heads {
    /// `file`: `Heads.dat` or `Hatless Heads.dat` (both with the folder's `Faces`).
    fn load(g: &GameDir, small: bool, file: &str) -> Result<Heads, String> {
        let dir = if small { "Graphics/Interface/640/" } else { "Graphics/Interface/800/" };
        Heads::load_file(g, dir, file, if small { SIZE_640 } else { SIZE })
    }

    fn load_dir(g: &GameDir, dir: &str, size: i32) -> Result<Heads, String> {
        Heads::load_file(g, dir, "Heads.dat", size)
    }

    fn load_file(g: &GameDir, dir: &str, file: &str, size: i32) -> Result<Heads, String> {
        let mut tables = heads::load(g, &format!("{dir}{file}")).map_err(|e| e.to_string())?;
        let mut files = HashMap::new();
        // Numeric banks let a pack address the table's IDs without copying its names. Load
        // them as one set: a missing part must not mix two different palettes or sculpts.
        let pal = "Graphics/Portraits/portraits.pal";
        if g.has_pack() && g.path_cat(formats::AssetCategory::UiArt, pal).map_err(|e| e.to_string())?.exists() {
            let read = |path: &str| g.read_cat(formats::AssetCategory::UiArt, path).map_err(|e| e.to_string());
            let text = String::from_utf8(read(pal)?).map_err(|e| e.to_string())?;
            if text.split_ascii_whitespace().nth(2) != Some("256") {
                return Err("expected 256 portrait colours".into());
            }
            let colours = formats::pal::Palette::parse_jasc(&text).map_err(|e| e.to_string())?;
            let palette = std::array::from_fn(|i| {
                let formats::pal::Rgb { r, g, b } = colours.get(i as u8);
                if file == "Hatless Heads.dat" {
                    // The executable remap only knows the installed palette. Print pack ink by luminance.
                    let grey = (77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b)) >> 8;
                    grey * 0x010101
                } else {
                    u32::from_be_bytes([0, r, g, b])
                }
            });
            for (id, face) in tables.faces.iter_mut().enumerate() {
                face.file = format!("face-{id}.spr");
            }
            for (id, name) in tables.clothes_files.iter_mut().enumerate() {
                *name = format!("outfit-{id}.spr");
            }
            for name in tables.clothes_files.iter().chain(tables.faces.iter().map(|f| &f.file)) {
                let data = read(&format!("Graphics/Portraits/{size}/{name}"))?;
                files.insert(name.clone(), spr::parse(&data).map_err(|e| e.to_string())?);
            }
            return Ok(Heads { tables, files, size, palette: Some(Arc::new(palette)), independent: g.is_independent() });
        }
        for name in tables.clothes_files.iter().chain(tables.faces.iter().map(|f| &f.file)) {
            let key = name.to_ascii_lowercase();
            if files.contains_key(&key) {
                continue;
            }
            // A missing file leaves its parts out (none.spr is the empty set).
            if let Ok(b) = g.read_cat(formats::AssetCategory::UiArt, &format!("{dir}Faces/{name}")) {
                if let Ok(s) = spr::parse(&b) {
                    files.insert(key, s);
                }
            }
        }
        Ok(Heads { tables, files, size, palette: None, independent: false })
    }

    fn sprite(&self, file: &str, idx: u32) -> Option<&spr::Sprite> {
        self.files.get(&file.to_ascii_lowercase())?.get(idx as usize)
    }
}

/// [`slot`] by the type byte (`+0x0A`) for a rebuilt actor.
fn slot_of_type(t: u8, id: u32, flags_84: u32) -> usize {
    match t {
        0x1F => 0,
        0x1A | 0x1B | 0x1E => 3,
        0x1C | 0x1D => {
            if flags_84 & 0x400000 != 0 {
                3
            } else if id & 1 == 0 {
                1
            } else {
                2
            }
        }
        0x11 | 0x12 | 0x21 => 4,
        0x13 | 0x14 | 0x22 => 9,
        0x15 | 0x16 | 0x20 => 3,
        0x18 => 8,
        0x19 | 0x23 => 10,
        _ => 6,
    }
}

/// The outfit slot of `Portrait_build` 0x53E090 (switch on the type byte `+0x0A`, table 0x53E568).
fn slot(class: Class, id: u32, flags_84: u32) -> usize {
    match class {
        Class::T1F => 0,
        Class::T1A | Class::T1B | Class::Gang => 3,
        Class::T1C | Class::Hood => {
            if flags_84 & 0x400000 != 0 {
                3
            } else if id & 1 == 0 {
                1
            } else {
                2
            }
        }
        Class::Civilian => 6,
        Class::T11 | Class::T12 | Class::T21 => 4,
        Class::T13 | Class::T14 | Class::T22 => 9,
        Class::T15 | Class::T16 | Class::T20 => 3,
        Class::T18 => 8,
        Class::T19 | Class::T23 => 10,
        // Type 0x0F reads the tile's building (`TODO`), others use the portrait object's address in the
        // original (a garbage slot; never asked for in the organiser).
        _ => 6,
    }
}

/// An 80×80 (64×64 at 640×480) portrait. Indices use the page palette unless overridden; 0 is transparent.
pub struct Portrait {
    pub px: Vec<u8>,
    pub size: i32,
    palette: Option<Arc<[u32; 256]>>,
    print: Option<Vec<u32>>,
}

/// The studio kit reserves six inks for photo paper (blender/portraits/convert.py).
/// Smooth only the cut edge after stacking all clothing, hair and hat layers.
fn studio_print(px: &[u8], n: usize, rgb: &[u32; 256]) -> Vec<u32> {
    let paper = |v| (249..=254).contains(&v);
    let mut out: Vec<_> = px.iter().map(|&v| rgb[usize::from(v)]).collect();
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let i = y * n + x;
            let v = px[i];
            if v == 0 {
                continue;
            }
            let neighbours = [i - 1, i + 1, i - n, i + n].map(|j| px[j]);
            let crosses = |other| other != 0 && paper(other) != paper(v);
            if !neighbours.iter().copied().any(crosses) {
                continue;
            }
            // Accumulate channels separately to avoid carrying across byte boundaries.
            let channel = |shift: u32| {
                let value = |p: u8| (rgb[usize::from(p)] >> shift) & 255;
                let mut total = value(v) * 4;
                for other in neighbours {
                    total += value(if crosses(other) { other } else { v });
                }
                ((total + 4) / 8) << shift
            };
            out[i] = channel(16) | channel(8) | channel(0);
        }
    }
    out
}

#[test]
fn studio_contours_preserve_internal_detail_and_clear_keys() {
    for n in [64, 80] {
        for paper in 249..=254 {
            let mut rgb = [0; 256];
            rgb[paper as usize] = 0xffffff;
            rgb[2] = 0xff0000;
            let mut px = vec![paper; n * n];
            let i = n * n / 2 + n / 2;
            px[i..i + 4].copy_from_slice(&[1, 2, 1, 0]);
            px[i - n + 1] = 1;
            px[i + n + 1] = 1;
            let print = studio_print(&px, n, &rgb);
            assert_eq!(print[i + 1], rgb[2]);
            assert_eq!(print[i + 3], 0);
            assert_eq!(print[i], 0x606060);
            assert_eq!(print[i - 1], 0xdfdfdf);
        }
    }
}

impl Portrait {
    /// Change Details: sample the two thumbnails from the same photo as the main preview.
    pub fn detail_tiles(&self, f: &mut Frame, rgb: &[u32; 256], x: i32, y: i32) {
        let rgb = self.palette.as_deref().unwrap_or(rgb);
        for (top, span) in [(y, 60), (y + 32, 34)] {
            let mut tile = [0; 28 * 28];
            for (i, pixel) in tile.iter_mut().enumerate() {
                let u = (80 - span) / 2 + (i % 28) as i32 * span / 28;
                let v = 4 + (i / 28) as i32 * span / 28;
                *pixel = self.px[((v * self.size / 80) * self.size + u * self.size / 80) as usize];
            }
            f.fill(x, top, 32, 31, 0x39281B);
            f.rect(x + 1, top + 1, 30, 30, 0xD9BD89);
            f.tile(rgb, &tile, 28, x + 2, top + 2);
        }
    }
}

/// Builds the card portrait of a person (0x53F130 -> 0x53D690; `None` without the Heads art or for an object
/// without a face).
pub fn build(w: &World, id: ObjId) -> Option<Portrait> {
    build_as(w, id, Style::Photo)
}

fn build_as(w: &World, id: ObjId, style: Style) -> Option<Portrait> {
    let h = match style {
        Style::Photo | Style::Preview => heads()?,
        Style::News => hatless()?,
    };
    let o = w.obj(id);
    let actor = o.data.actor()?;
    let b = &actor.bits_24.0;
    // Bytes 0–4 are the same in the scenario (12 bytes) and saved (13 bytes) layouts; the saved form inserts
    // `+0x28` bit 7 as byte 10 (docs/systems/new_game.md).
    if b.len() < 5 {
        return None;
    }
    // `Actor_load` 0x5A3140: byte 0 → bits 0–5, 1 → 6–7, 2 → 8–10, 3 → 11, 4 → 12–14 of `+0x24`.
    let bits = u32::from(b[0] & 0x3F) | u32::from(b[1] & 3) << 6 | u32::from(b[2] & 7) << 8 | u32::from(b[3] & 1) << 11 | u32::from(b[4] & 7) << 12;
    let flags = o.data.hood_base().map_or(0, |hb| hb.flags);
    let game_id = actor.game_id;
    build_parts(h, bits, slot(o.class, game_id, flags), w.game.city.g_16e0.wrapping_add(game_id), style)
}

/// A newspaper portrait (`Portrait_get` 0x53F4E0 -> `Portrait_build` 0x53E090 with the hatless heads): a living
/// person, or a dead one rebuilt from the report (0x5A30A0: type, face bits, id).
pub fn build_news(w: &World, p: &sim::news::Portrait) -> Option<Portrait> {
    match *p {
        sim::news::Portrait::Person(id) => build_as(w, id, Style::News),
        sim::news::Portrait::Dead { type_id, face_bits, id, .. } => {
            let h = hatless()?;
            build_parts(h, face_bits, slot_of_type(type_id, id, 0), w.game.city.g_16e0.wrapping_add(id), Style::News)
        }
    }
}

/// The parts of the three builders from the face bits (bits 0–14 of `+0x24`), the outfit slot and the `srand` seed:
/// [`Style::Photo`] (0x53D690 / 0x53DB80) starts with the face's photo `list[0]`, [`Style::News`] (0x53E090)
/// ends with the sepia remap (identity when the exe's table is missing).
fn build_parts(h: &Heads, bits: u32, slot: usize, seed: u32, style: Style) -> Option<Portrait> {
    let face_idx = (bits & 0x3F) as usize;
    let parts = [(bits >> 6) as u8 & 3, (bits >> 8) as u8 & 7, (bits >> 11) as u8 & 1, (bits >> 12) as u8 & 7];
    let mut rng = CrtRng { holdrand: seed };
    let t = &h.tables;
    let face = t.faces.get(face_idx)?;
    let list = t.outfit_groups.get(face.group as usize)?.get(slot)?;
    let size = h.size;
    // 0x53E090 fills the new surface with 0 (Blt colour fill); 0x53D690 / 0x53DB80 do not, and their photo covers
    // the frame (what a fresh surface holds where a photo leaves pixels uncovered, e.g. the 80×79 `am1.spr` #17, is
    // taken as 0, the colour key: decided run 50 f6, the content is the driver's, as the volume curve is. Run 50 f4: 0x53D690 zeroes its slot `+0xBC` before 0x5CE720, so every
    // build is a new `CreateSurface` (offscreen, video memory, else system memory), whose content DirectDraw leaves
    // undefined; the store build's surfaces come from patch.dll's `FakeDirectDraw1::CreateSurface`, not decoded).
    let mut px = vec![0u8; (size * size) as usize];
    // The independent wardrobe puts rear brims behind the face, then garments and hat fronts
    // over it. Cut both layers at mid-frame for news, including caps bundled with uniforms.
    let clothes_top = if h.independent && style == Style::News { size / 2 } else { 0 };
    let mut put = |s: &spr::Sprite, top: i32| {
        let mut torso = false;
        for r in (top - i32::from(s.y)).max(0)..i32::from(s.h) {
            for c in 0..i32::from(s.w) {
                let v = s.pixels[(r * i32::from(s.w) + c) as usize];
                let (x, y) = (i32::from(s.x) + c, i32::from(s.y) + r);
                if v != 0 && (0..size).contains(&x) && (0..size).contains(&y) {
                    px[(y * size + x) as usize] = v;
                    torso |= y >= size * 3 / 4;
                }
            }
        }
        torso
    };
    let fl = &face.sprites;
    if style != Style::News {
        // 0x53D690 / 0x53DB80: the face file's sprite `list[0]` before anything else (no draw)
        if let Some(sp) = fl.first().and_then(|&i| h.sprite(&face.file, i)) {
            put(sp, 0);
        }
    }
    let clothes = if list.is_empty() {
        None
    } else {
        let k = rng.next() as usize % list.len();
        t.clothes.get(list[k] as usize)
    };
    let mut picks = Vec::new();
    if let Some(c) = clothes {
        let l0 = &c.layers[0];
        for part in &l0.sprites {
            picks.push(if part.is_empty() { 0 } else { rng.next() as usize % part.len() });
        }
    }
    if style != Style::Preview {
        crate::crt::set_main(rng);
    }
    if let Some(c) = clothes {
        let l0 = &c.layers[0];
        for (i, &p) in picks.iter().enumerate() {
            if let (Some(&s), Some(&f)) = (l0.sprites[i].get(p), l0.files[i].get(p)) {
                if let Some(sp) = t.clothes_files.get(f as usize).and_then(|n| h.sprite(n, s)) {
                    put(sp, clothes_top);
                }
            }
        }
    }
    if fl.len() >= 6 {
        for idx in [fl[1], fl[4] + u32::from(parts[0]), fl[3] + u32::from(parts[1]), fl[2] + u32::from(parts[2]), fl[5] + u32::from(parts[3])] {
            if let Some(sp) = h.sprite(&face.file, idx) {
                put(sp, 0);
            }
        }
    }
    if let Some(c) = clothes.filter(|_| style != Style::News || h.palette.is_none() || h.independent) {
        let l1 = &c.layers[1];
        let mut dressed = false;
        for (i, part) in l1.sprites.iter().enumerate() {
            let p = picks.get(i).copied().unwrap_or(0);
            if let (Some(&s), Some(&f)) = (part.get(p), l1.files[i].get(p)) {
                if let Some(sp) = t.clothes_files.get(f as usize).and_then(|n| h.sprite(n, s)) {
                    dressed |= put(sp, clothes_top);
                }
            }
        }
        // Optional pieces can all be empty together (e.g. blouse and coat). Use the
        // first garment in this outfit without advancing the card or news RNG.
        if h.independent && !dressed {
            let sprites = l1.sprites.iter().flatten().zip(l1.files.iter().flatten());
            for (&s, &f) in sprites {
                if let Some(sp) = t.clothes_files.get(f as usize).and_then(|n| h.sprite(n, s)) {
                    if i32::from(sp.y) + i32::from(sp.h) > size * 3 / 4 && put(sp, clothes_top) {
                        break;
                    }
                }
            }
        }
    }
    if style == Style::News && h.palette.is_none() {
        // `FUN_005D0C30` on the surface: every pixel through the exe's table (0 -> 0 keeps the colour key)
        if let Some(Some(sepia)) = SEPIA.get() {
            for p in &mut px {
                *p = sepia[usize::from(*p)];
            }
        }
    }
    let print = h.palette.as_deref().filter(|_| style != Style::News).map(|rgb| studio_print(&px, size as usize, rgb));
    Some(Portrait { px, size, palette: h.palette.clone(), print })
}

/// 0x53F130 can find a replacement object by its saved person id (for example a new lieutenant).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PersonKey {
    Saved(u32),
    Local(ObjId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CardKey(bool, PersonKey);

impl CardKey {
    fn new(small: bool, id: ObjId, game_id: Option<u32>) -> Self {
        Self(small, game_id.map_or(PersonKey::Local(id), PersonKey::Saved))
    }
}

struct Photo {
    picture: Option<Portrait>,
    users: usize,
}

/// Per-person cache (the original keeps the built portraits in lists, 0x53F130 / 0x53F4E0).
#[derive(Default)]
pub struct Cache {
    map: HashMap<CardKey, Photo>,
    /// The newspaper's photos of living people (0x53F4E0) and of the dead (rebuilt from the report).
    news_people: HashMap<(bool, ObjId), Option<Portrait>>,
    news: HashMap<(bool, u8, u32, u32), Option<Portrait>>,
}

fn blit(f: &mut Frame, rgb: &[u32; 256], p: &Portrait, x: i32, y: i32) {
    // At the mapped position in the organiser's 640 mode; the portrait itself is already the 640 set's (64 px,
    // `Graphics\Interface\640\Heads.dat` + `Faces`, path table 0x79DA2C / 0x79DA30) when the screen is 640 wide
    // ([`set_small`], main.rs).
    let (x, y) = f.map(x, y);
    blit_at(f, rgb, p, x, y);
}

impl Cache {
    fn photo(&mut self, key: CardKey, make: impl FnOnce() -> Option<Portrait>) -> &mut Photo {
        self.map.entry(key).or_insert_with(|| Photo { picture: make(), users: 0 })
    }

    pub(crate) fn acquire(&mut self, w: &World, id: ObjId) -> CardKey {
        let key = CardKey::new(small(), id, w.obj(id).game_id);
        self.photo(key, || build(w, id)).users += 1;
        key
    }

    /// 0x53F620 checks the size on release. Above 24 entries it drops every unused photo.
    pub(crate) fn release(&mut self, key: CardKey) {
        let photo = self.map.get_mut(&key).expect("a card holds its portrait");
        photo.users -= 1;
        if self.map.len() > 24 {
            self.map.retain(|_, p| p.users != 0);
        }
    }

    /// Draws the portrait of `id` with its top-left at (x, y) in the organiser palette `rgb`.
    pub fn draw(&mut self, f: &mut Frame, rgb: &[u32; 256], w: &World, id: ObjId, x: i32, y: i32) {
        if !w.is_removed(id) {
            self.draw_kept(f, rgb, w, id, x, y);
        }
    }

    /// [`Self::draw`] with the 640 set's 64 x 64 portrait whatever the screen size (the Fan building window, run 79 l).
    pub fn draw_small(&mut self, f: &mut Frame, rgb: &[u32; 256], w: &World, id: ObjId, x: i32, y: i32) {
        if w.is_removed(id) {
            return;
        }
        let key = CardKey::new(true, id, w.obj(id).game_id);
        let p = self.photo(key, || {
            let was = small();
            set_small(true);
            let p = build(w, id);
            set_small(was);
            p
        });
        if let Some(p) = &p.picture {
            blit(f, rgb, p, x, y);
        }
    }

    /// [`Self::draw`] also for a person no longer in the world (dead, deserted): the report rolodex's person card
    /// builds its portrait from the person the report keeps (0x4ADD10 -> 0x53F130), the dead included.
    pub fn draw_kept(&mut self, f: &mut Frame, rgb: &[u32; 256], w: &World, id: ObjId, x: i32, y: i32) {
        let key = CardKey::new(small(), id, w.obj(id).game_id);
        let p = self.photo(key, || build(w, id));
        if let Some(p) = &p.picture {
            blit(f, rgb, p, x, y);
        }
    }

    /// Draw into a separate, view-only cache so sorting cannot suppress a later roster portrait build.
    pub(crate) fn draw_preview(&mut self, f: &mut Frame, rgb: &[u32; 256], w: &World, id: ObjId, x: i32, y: i32) {
        let key = CardKey::new(small(), id, w.obj(id).game_id);
        if let Some(p) = &self.photo(key, || build_as(w, id, Style::Preview)).picture {
            blit(f, rgb, p, x, y);
        }
    }

    /// Draws a newspaper portrait (`Portrait_draw` 0x53E610 of a `Portrait_get` 0x53F4E0 photo: hatless, sepia).
    pub fn draw_news(&mut self, f: &mut Frame, rgb: &[u32; 256], w: &World, p: &sim::news::Portrait, x: i32, y: i32) {
        let small = small();
        let built = match *p {
            sim::news::Portrait::Person(id) => {
                if w.is_removed(id) {
                    return;
                }
                self.news_people.entry((small, id)).or_insert_with(|| build_news(w, p))
            }
            sim::news::Portrait::Dead { type_id, face_bits, id, .. } => self.news.entry((small, type_id, face_bits, id)).or_insert_with(|| build_news(w, p)),
        };
        if let Some(p) = built {
            blit(f, rgb, p, x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests that switch or depend on the global [`set_small`] hold this lock, so a test building 80-pixel
    /// portraits never runs while another has the 640 set switched on (the race that made
    /// `card_portrait_photo_ground` fail now and then).
    static SMALL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn small_lock() -> std::sync::MutexGuard<'static, ()> {
        SMALL_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn card_cache_collects_only_on_release_above_the_limit() {
        let mut cache = Cache::default();
        let key = |i| CardKey::new(false, ObjId(i), Some(i));
        for i in 0..24 {
            cache.photo(key(i), || None).users += 1;
        }
        cache.release(key(0));
        cache.photo(key(0), || panic!("still cached"));
        cache.photo(key(24), || None).users += 1;
        let replacement = CardKey::new(false, ObjId(101), Some(1));
        cache.photo(replacement, || panic!("same person")).users += 1;
        assert_eq!(cache.map.len(), 25);
        cache.release(key(1));
        assert_eq!(cache.map.len(), 24);
        assert!(!cache.map.contains_key(&key(0)));
        assert_eq!(cache.map[&replacement].users, 1);
        cache.release(replacement);
        assert_eq!(cache.map[&replacement].users, 0);
        assert_ne!(key(1), CardKey::new(true, ObjId(1), Some(1)));
        assert_ne!(key(1), CardKey::new(false, ObjId(1), None));
    }

    #[test]
    fn numeric_pack_without_installed_pictures() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("opengoc-portrait-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let pack = root.join("pack");
        let dir = pack.join("Graphics/Portraits");
        fs::create_dir_all(dir.join("64")).unwrap();
        // Synthetic metadata: no clothing, one group with one empty slot, one face.
        let mut dat = Vec::new();
        let mut words = |values: &[u32]| dat.extend(values.iter().flat_map(|n| n.to_le_bytes()));
        words(&[0, 0]); // no files or outfits
        words(&[1, 1, 0]); // group, slot, empty list
        words(&[0]); // no name groups
        words(&[1, 0, 0, 6]); // face, empty filename, group index, part count
        words(&[0, 1, 1, 1, 1, 1]); // ground then a single shared dot
        words(&[1; 6]); // one option per part
        dat.extend(0u16.to_le_bytes());
        fs::write(root.join("Heads.dat"), &dat).unwrap();
        fs::write(root.join("Hatless Heads.dat"), dat).unwrap();
        fs::write(dir.join("portraits.pal"), format!("JASC-PAL\n0100\n256\n{}", "50 60 70\n".repeat(256))).unwrap();
        let dot = |x| spr::Sprite { w: 1, h: 1, x, y: 0, frame_w: 64, frame_h: 64, pixels: vec![1] };
        fs::write(dir.join("64/face-0.spr"), spr::write(&[dot(0), dot(1)]).unwrap()).unwrap();
        let g = GameDir::new(&root).with_pack(pack, true);
        for (file, style) in [("Heads.dat", Style::Photo), ("Hatless Heads.dat", Style::News)] {
            let mut h = Heads::load_file(&g, "", file, 64).unwrap();
            let p = build_parts(&h, 0, 0, 0, style).unwrap();
            let mut f = Frame::new(64, 64);
            blit_at(&mut f, &[0; 256], &p, 0, 0);
            if style == Style::Photo {
                assert_eq!(&f.px[..2], &[0x323c46, 0x323c46]);
            } else {
                assert_eq!(p.px[0], 0);
                assert_eq!(f.px[1], 0x3a3a3a);

                // A combined cap and uniform over the face, with a rear brim behind it.
                h.independent = true;
                h.tables.outfit_groups[0][0].push(0);
                h.tables.clothes_files.push("uniform".into());
                let layer = |id| heads::ClothesLayer { sprites: vec![vec![id]], files: vec![vec![0]] };
                h.tables.clothes.push(heads::Clothes { layers: [layer(0), layer(1)] });
                let mut front = dot(2);
                front.h = 64;
                front.pixels = vec![2; 64];
                h.files.insert("uniform".into(), vec![dot(0), front]);
                let paper = build_parts(&h, 0, 0, 0, Style::News).unwrap();
                assert_eq!(&paper.px[..3], &[0, 1, 0]);
                assert_eq!(paper.px[63 * 64 + 2], 2);
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn independent_news_keeps_hair_and_card_clothes() {
        let Some(pack) = std::env::var_os("OPENGOC_TEST_PORTRAIT_PACK") else {
            eprintln!("skipped: set OPENGOC_TEST_PORTRAIT_PACK to the independent art and data pack");
            return;
        };
        let g = GameDir::new(&pack).with_pack(&pack, true).with_independent(vec![]);
        for small in [true, false] {
            let card = Heads::load(&g, small, "Heads.dat").unwrap();
            let news = Heads::load(&g, small, "Hatless Heads.dat").unwrap();
            let mut bare = Heads::load(&g, small, "Hatless Heads.dat").unwrap();
            for group in &mut bare.tables.outfit_groups {
                group[0].clear();
            }
            let n = news.size as usize;
            let chest = n * n * 3 / 4;
            for (id, face) in news.tables.faces.iter().enumerate() {
                for hair in 0..face.kinds[4] {
                    let bits = id as u32 | hair << 6;
                    let base = build_parts(&bare, bits, 0, 0, Style::News).unwrap();
                    assert!(base.px[..n * n / 4].iter().filter(|&&p| p != 0).count() > n, "blank scalp {id}/{hair}");
                    // Slots 0..3 cover lieutenants, both hood variants, leaders and advisers.
                    // Seed 8 includes the empty blouse and coat combination.
                    for (slot, seed) in [0, 1, 4, 8].into_iter().enumerate() {
                        let photo = build_parts(&card, bits, slot, seed, Style::Photo).unwrap();
                        let paper = build_parts(&news, bits, slot, seed, Style::News).unwrap();
                        assert!(paper.px[..n * n / 2] == base.px[..n * n / 2], "hat or missing hair {id}/{hair}/{slot}");
                        let mut changed = 0;
                        for i in chest..n * n {
                            let ink = paper.px[i];
                            if ink != 0 {
                                assert_eq!(ink, photo.px[i], "card mismatch {id}/{hair}/{slot}");
                                changed += usize::from(ink != base.px[i]);
                            }
                        }
                        // Require a fifth of the chest band to change. Two special faces
                        // already wear suits in their base art, sometimes the same jacket.
                        assert!(changed > n * n / 20, "bare torso {id}/{hair}/{slot}");
                    }
                }
            }
        }
    }

    /// Both heads sets load; the 640 set builds 64x64 portraits with pixels in the frame, the 800 set 80x80
    /// (skips without an install).
    #[test]
    fn faces_640_and_800() {
        let _small = small_lock();
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        init(&g);
        let sets = HEADS.get().unwrap();
        assert!(sets[0].is_some() && sets[1].is_some());
        let id = (0..s.world.objects.len() as u32).map(ObjId).find(|&id| s.world.obj(id).class == Class::T1F).unwrap();
        let big = build_parts(sets[0].as_ref().unwrap(), 0, 0, 1, Style::Photo).unwrap();
        let small = build_parts(sets[1].as_ref().unwrap(), 0, 0, 1, Style::Photo).unwrap();
        assert_eq!((big.size, big.px.len()), (80, 6400));
        assert_eq!((small.size, small.px.len()), (64, 4096));
        assert!(small.px.iter().filter(|&&v| v != 0).count() > 500);
        set_small(true);
        assert_eq!(build(&s.world, id).map(|p| p.size), Some(64));
        set_small(false);
        assert_eq!(build(&s.world, id).map(|p| p.size), Some(80));
    }

    /// Run 33 D play-test: the Deaths and Desertion card showed no portrait for a dead lieutenant or hood (the person
    /// is out of the world; 0x4ADD10 builds `+0x4684` with 0x53F130 from the report's person all the same).
    #[test]
    fn portrait_of_a_removed_person() {
        let _small = small_lock();
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        init(&g);
        let id = (0..s.world.objects.len() as u32).map(ObjId).find(|&id| s.world.obj(id).class == Class::T1F).unwrap();
        s.world.remove_object(id);
        let rgb = [0xFFFFFF; 256];
        let (mut a, mut b) = (Frame::new(100, 100), Frame::new(100, 100));
        let mut c = Cache::default();
        c.draw(&mut a, &rgb, &s.world, id, 0, 0);
        c.draw_kept(&mut b, &rgb, &s.world, id, 0, 0);
        assert!(a.px.iter().all(|&p| p == a.px[0]), "draw: nothing for a removed person");
        assert!(b.px.iter().filter(|&&p| p != b.px[0]).count() > 500, "draw_kept: his face");
    }

    fn game() -> Option<GameDir> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        g.has_executable().then_some(g)
    }

    /// Run 34 G regression (the play-test's "white box above the hat"): the card builder 0x53D690 draws the face's
    /// photo `list[0]` (sprite 17: a white ground of index 3 behind the person) first, so a hat's index-3 box lies on
    /// white; every hat pixel of index 3 sits on a pixel that was already 3. Week 25.011's lieutenant Franz Trapp
    /// wears a boater: before the fix the hat's box was the only index 3 above his head.
    #[test]
    fn card_portrait_photo_ground() {
        let _small = small_lock();
        let Some(g) = game() else { return };
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        init(&g);
        set_small(false);
        let w = &s.world;
        let h = heads().unwrap();
        let mut seen = 0;
        for id in (0..w.objects.len() as u32).map(ObjId).filter(|&id| w.obj(id).class == Class::T1F) {
            let Some(p) = build(w, id) else { continue };
            let o = w.obj(id);
            let b = &o.data.actor().unwrap().bits_24.0;
            let face = &h.tables.faces[usize::from(b[0] & 0x3F)];
            let photo = h.sprite(&face.file, face.sprites[0]).unwrap();
            assert_eq!(face.sprites[0], 17);
            // the photo's corner pixel (the white ground) is the card portrait's corner pixel
            assert_eq!(p.px[0], photo.pixels[0], "lieutenant {id:?}: photo ground at (0, 0)");
            assert!(p.px[0] != 0);
            // with the photo first, (almost) no transparent pixels are left inside the photo's frame
            let zero = p.px.iter().take(usize::from(photo.h as u16) * 80).filter(|&&v| v == 0).count();
            assert!(zero < 200, "lieutenant {id:?}: {zero} transparent pixels");
            seen += 1;
        }
        assert!(seen >= 5);
    }

    /// The newspaper builder (0x53E090 with `Hatless Heads.dat`): transparent ground and only the sepia greys of
    /// the exe's table 0x7A4D78 (the values of the remap); the card builder keeps the colours.
    #[test]
    fn news_portrait_hatless_sepia() {
        let _small = small_lock();
        let Some(g) = game() else { return };
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        init(&g);
        set_small(false);
        let w = &s.world;
        let sepia = SEPIA.get().copied().flatten().expect("table 0x7A4D78");
        assert_eq!(&sepia[..8], &[0, 1, 1, 3, 248, 238, 254, 250]);
        assert!(HATLESS.get().unwrap()[0].is_some(), "Hatless Heads.dat");
        let id = (0..w.objects.len() as u32).map(ObjId).find(|&id| w.obj(id).class == Class::T1F).unwrap();
        let news = build_news(w, &sim::news::Portrait::Person(id)).unwrap();
        assert_eq!(news.px[0], 0, "no photo ground in the paper");
        let greys: std::collections::HashSet<u8> = sepia.iter().copied().collect();
        assert!(greys.len() < 32);
        assert!(news.px.iter().all(|v| greys.contains(v)), "sepia greys only");
        assert!(news.px.iter().filter(|&&v| v != 0).count() > 1000);
        let card = build(w, id).unwrap();
        assert!(card.px.iter().any(|v| !greys.contains(v)), "the card keeps its colours");
    }
}
