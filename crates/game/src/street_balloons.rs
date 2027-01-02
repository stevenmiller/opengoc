// SPDX-License-Identifier: GPL-3.0-or-later
//! The street view's name balloons, building name label and the map click of the original (run 26 piece G,
//! decoded in Ghidra copy 17; spec in docs/systems/ui.md, street view "Name balloons").
//!
//! - **Double click** (0x765550, the buffered mouse handler behind `DAT_007B3B78`): a left press within
//!   `GetDoubleClickTime()` (input `+0xA5C`) of the last release is a double click; after one, releases are
//!   ignored for 4 × that time (`+0xA60`), so a third quick press is a single click again.
//! - **Balloon** (0x70E340, 16-byte object `{surface, i16 x, i16 y, u8 w, u8 h, person}` in the street view's
//!   vector `+0x1D4`): two lines, the first name (virtual `+0x70`) and the surname (virtual `+0x74`; both
//!   `Name_get` of `+0x3C` / `+0x3D` with sex / group of `+0x28`, the gang argument is not used), the surname
//!   followed by `" %c"` with the weapon glyph of 0x68EA80 (weapon `+0xC4` 1→0x19, 2→0x1A, 3→0x18, 4→0x1C,
//!   9→0x1B, 10→0x17, 11→0x1D) for an own free hood (0x1C / 0x1D / 0x1F of the player's gang) with a weapon.
//!   Size: w = the wider line + 6, h = 2 × font height + 6 (font 0x80C3CC = `TextFont.spr`); filled with 0xFD, a
//!   2-pixel border 0xD5 (0x738650 / 0x7386D0), text 0x86 (0x6A29A0): line 1 at y 3, line 2 at y font + 3, the
//!   wider line at x 3, the other centred ((w − len − 6) / 2 + 3).
//! - **Draw** (0x70E160 from `StreetView_draw`, after the map, before the building label and the order column):
//!   each balloon at the person's feet (0x7380D0 map → view, 0x7385D0 → screen) − (w / 2, h + 0x28); the list is
//!   re-ordered by y (top first, an exchange sort) and drawn in that order; the drawn place, relative to the
//!   client, is what the click tests.
//! - **Life**: `StreetView_update` clears every balloon and the building label when the time `+0x174`
//!   (GetTickCount + 4000 at the last balloon / label) has passed.
//! - **Building label** (0x708EA0, window `+0x14C..+0x170`): one line, the tile's name (virtual `+0xF8`
//!   0x5268E0: the economics record's name by kind; "Unknown" for kind 1 at the block centre and kind 2 the gang
//!   does not know (virtual `+0x90`), "Alley" for 0xC, "Unknown" for kinds 4, 5, 0xB, …), w = text + 6,
//!   h = font + 6, fill 0xFD, border 2 px 0xF7, text 0x86 at (3, 3); anchored at the map point under
//!   (cursor x − w / 2, cursor y − h − 5), so it scrolls with the map.
//!
//! The click (0x708470) itself is [`map_click`].

use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::street_orders::{self as so, Act, Mode, Orders};
use crate::street_ui::Street;
use sim::world::{ObjId, World};

/// The balloons' and the label's life (GetTickCount + 4000).
pub const LIFE_MS: u64 = 4000;
/// Balloon colours (palette indices): fill, border, text.
pub const FILL: u8 = 0xFD;
pub const BORDER: u8 = 0xD5;
pub const INK: u8 = 0x86;
/// The building label's border.
pub const LABEL_BORDER: u8 = 0xF7;

// ---------------------------------------------------------------------------------------------------------------
// Time and the double click

static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
static SKEW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Milliseconds since the first call (the front end's GetTickCount), plus [`advance`].
pub fn now_ms() -> u64 {
    #[cfg(test)]
    if STILL.load(std::sync::atomic::Ordering::Relaxed) {
        return SKEW.load(std::sync::atomic::Ordering::Relaxed);
    }
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + SKEW.load(std::sync::atomic::Ordering::Relaxed)
}

/// Moves the clock of [`now_ms`] on (the `--png` clicks, which come without real time between them).
pub fn advance(ms: u64) {
    SKEW.fetch_add(ms, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Takes real time out of [`now_ms`]: with `on` only [`advance`] moves it (the stress harness, whose games must not
/// depend on how busy the computer is).
#[cfg(test)]
pub fn hold_still(on: bool) {
    STILL.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The double-click state of 0x765550 (`DAT_00902C80` down, `DAT_00902C7C` deadline, `DAT_00902C78` hold).
#[derive(Clone, Debug)]
pub struct DoubleClick {
    /// `GetDoubleClickTime()` (input `+0xA5C`; `+0xA60` = 4 × this).
    pub time: u64,
    down: bool,
    deadline: u64,
    hold: u64,
}

impl DoubleClick {
    pub fn new(time: u64) -> DoubleClick {
        DoubleClick { time, down: false, deadline: 0, hold: 0 }
    }

    /// With the system's double-click time (500 ms where there is none).
    pub fn system() -> DoubleClick {
        DoubleClick::new(system_double_click_time())
    }

    /// A left press at `now`: whether it is a double click.
    pub fn press(&mut self, now: u64) -> bool {
        if self.down {
            return false;
        }
        self.down = true;
        if now < self.deadline {
            self.hold = now + 4 * self.time;
            return true;
        }
        false
    }

    /// The left button's release at `now`.
    pub fn release(&mut self, now: u64) {
        if self.down && self.hold < now {
            self.down = false;
            self.deadline = now + self.time;
        }
    }
}

fn system_double_click_time() -> u64 {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetDoubleClickTime() -> u32;
        }
        // SAFETY: GetDoubleClickTime only reads a system setting.
        u64::from(unsafe { GetDoubleClickTime() })
    }
    #[cfg(not(windows))]
    {
        500
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Balloons and the label

/// One name balloon (0x70E340's 16-byte object).
#[derive(Clone, Debug)]
pub struct Balloon {
    pub id: ObjId,
    pub w: i32,
    pub h: i32,
    /// The drawn place relative to the view's client (`+4` / `+6`, written by 0x70E160; 0 before the first draw).
    pub x: i32,
    pub y: i32,
    /// Run 81 a: the drawn place on the screen (the client's place plus `x` / `y`; with the Fan street zoom the
    /// zoomed place of the same point, the balloon itself at its normal size).
    pub sx: i32,
    pub sy: i32,
    /// The surface (palette indices, `w × h`).
    pub px: Vec<u8>,
}

/// The building name label (window `+0x14C` surface, `+0x150/+0x154` map point, `+0x158/+0x15C` size,
/// `+0x160..+0x16C` the drawn rectangle, `+0x170` the tile).
#[derive(Clone, Debug)]
pub struct Label {
    pub tile: (i16, i16),
    pub map: (i32, i32),
    pub w: i32,
    pub h: i32,
    /// x0, y0, x1, y1 of the last draw (client).
    pub rect: (i32, i32, i32, i32),
    /// Run 81 a: the same on the screen (with the Fan street zoom: at the zoomed place, normal size).
    pub srect: (i32, i32, i32, i32),
    pub px: Vec<u8>,
}

/// The street view's balloons (`+0x1D4` vector), the building label and their time (`+0x174`).
#[derive(Clone, Debug, Default)]
pub struct Balloons {
    pub list: Vec<Balloon>,
    pub label: Option<Label>,
    pub until: u64,
}

/// Height of the window font (0x6A3260).
pub(crate) fn font_h(art: &Art) -> i32 {
    // The organiser draws the same labels with the book face, not TextFont.
    crate::msgbox::line_height(if art.print_ui { art.glyphs() } else { &art.font })
}

/// Runs `make` with the font of the place labels. 0x708EA0 (street), 0x754570 (Rooftop) and 0x4EC3D0 (City Plan) all
/// measure and draw with the window font `DAT_0080C3CC`, also over the organiser, whose own text uses the book font
/// (the interface pack's printed labels keep the book face).
pub(crate) fn with_label_font<T>(art: &Art, make: impl FnOnce() -> T) -> T {
    let org = art.use_org_font.get();
    art.use_org_font.set(org && art.print_ui);
    let made = make();
    art.use_org_font.set(org);
    made
}

/// Padding and ink shared by names on the street, roof and plan.
pub(crate) fn label_style(art: &Art) -> (i32, u8) {
    // 0x708EA0 / 0x754570 / 0x4EC3D0: use the same origin for both borders.
    (3, if art.print_ui { 1 } else { INK })
}

/// A filled box with a border, as 0x738650 + 0x7386D0.
fn boxed(w: i32, h: i32, border: u8, print: bool) -> Vec<u8> {
    let mut px = vec![if print { 0 } else { FILL }; (w.max(0) * h.max(0)) as usize];
    if print {
        crate::gfx::slip_runs(w, h, |x, y, width, ink| {
            let start = (y * w + x) as usize;
            px[start..start + width as usize].fill(ink);
        });
        return px;
    }
    for y in 0..h {
        for x in 0..w {
            if x < 2 || y < 2 || x >= w - 2 || y >= h - 2 {
                px[(y * w + x) as usize] = border;
            }
        }
    }
    px
}

/// Text into a palette-index surface (glyph masks of `TextFont.spr` in palette index `ink`).
fn text_into(px: &mut [u8], w: i32, h: i32, art: &Art, x: i32, y: i32, t: &str, ink: u8) {
    // draw through a Frame whose pixels are the palette indices themselves
    let mut f = Frame::new(w, h);
    for (d, &s) in f.px.iter_mut().zip(px.iter()) {
        *d = u32::from(s);
    }
    let old = art.ink.replace(Some(u32::from(ink)));
    f.text(art, x, y, t);
    art.ink.set(old);
    for (d, &s) in px.iter_mut().zip(f.px.iter()) {
        *d = s as u8;
    }
}

/// Copies a palette surface into the frame at (x, y), clipped to the frame.
fn blit(f: &mut Frame, art: &Art, px: &[u8], w: i32, h: i32, x: i32, y: i32) {
    blit_k(f, art, px, w, h, x, y, 1);
}

/// [`blit`] with every pixel a `k`x`k` block (run 79 e: the Fan street zoom draws balloons and labels as big as
/// the people they belong to).
#[allow(clippy::too_many_arguments)]
fn blit_k(f: &mut Frame, art: &Art, px: &[u8], w: i32, h: i32, x: i32, y: i32, k: i32) {
    let (x0, y0, x1, y1) = f.clip;
    for yy in 0..h * k {
        let fy = y + yy;
        if fy < y0 || fy >= y1 {
            continue;
        }
        for xx in 0..w * k {
            let fx = x + xx;
            if fx >= x0 && fx < x1 {
                let ink = px[(yy / k * w + xx / k) as usize];
                if !art.print_ui || ink != 0 {
                    f.px[(fy * f.w + fx) as usize] = art.rgb[usize::from(ink)];
                    f.cover((fy * f.w + fx) as usize);
                }
            }
        }
    }
}

/// The weapon glyph of 0x68EA80 (`' '` for none).
pub fn weapon_glyph(weapon: u8) -> char {
    match weapon {
        1 => '\u{19}',
        2 => '\u{1A}',
        3 => '\u{18}',
        4 => '\u{1C}',
        9 => '\u{1B}',
        10 => '\u{17}',
        11 => '\u{1D}',
        _ => ' ',
    }
}

pub(crate) fn weapon(w: &World, id: ObjId) -> u8 {
    use sim::world::ObjData;
    match &w.obj(id).data {
        ObjData::Hood(h) => h.weapon,
        ObjData::T1C(c) => c.base.weapon,
        ObjData::T1F(f) => f.base.base.weapon,
        _ => 0,
    }
}

/// The two lines of a balloon: first name (virtual `+0x70`), surname (virtual `+0x74`) with `" %c"` and the
/// weapon glyph for an own free hood (0x1C / 0x1D / 0x1F) that has one.
pub fn lines(s: &Session, id: ObjId) -> (String, String) {
    let w = &s.world;
    let (first, last) = names(w, id);
    let k = so::kind(w, id);
    let gang = sim::week::gang_data(w, s.player()).gang_index;
    let mut last = last;
    if matches!(k, 0x1C | 0x1D | 0x1F) && (so::f84(w, id) & 0x1F) as u8 == gang {
        let c = weapon_glyph(weapon(w, id));
        if c != ' ' {
            last = format!("{last} {c}");
        }
    }
    (first, last)
}

/// `Name_get(+0x3C, group, 1, sex)` and `Name_get(+0x3D, group, 2, sex)`.
pub(crate) fn names(w: &World, id: ObjId) -> (String, String) {
    crate::names::first_last(w, id).map(|(f, l)| (f.into_owned(), l.into_owned())).unwrap_or_default()
}

/// 0x70E340: the balloon of a person.
pub fn make(art: &Art, s: &Session, id: ObjId) -> Balloon {
    let (l1, l2) = lines(s, id);
    let (a, b) = (Frame::text_width(art, &l1), Frame::text_width(art, &l2));
    let fh = font_h(art);
    // the byte fields +8 / +9 hold the size
    let (pad, ink) = label_style(art);
    let w = (a.max(b) + 2 * pad) & 0xFF;
    let h = (fh * 2 + 2 * pad) & 0xFF;
    let mut px = boxed(w, h, BORDER, art.print_ui);
    let centre = |width| (w - width - 2 * pad) / 2 + pad;
    let (x1, x2) = if b < a { (pad, centre(b)) } else { (centre(a), pad) };
    text_into(&mut px, w, h, art, x1, pad, &l1, ink);
    text_into(&mut px, w, h, art, x2, fh + pad, &l2, ink);
    Balloon { id, w, h, x: 0, y: 0, sx: 0, sy: 0, px }
}

/// The tile's kind (virtual `+0x20`, the save's tile kind byte) and its save tile.
fn save_tile(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    if x < 0 || y < 0 || x >= bw * 5 || y >= c.blocks_h as i32 * 5 {
        return None;
    }
    c.blocks.get(((y / 5) * bw + x / 5) as usize)?.tiles.get(((y % 5) * 5 + x % 5) as usize)
}

/// Tile virtual `+0x20` (0 = street / nothing; ≥ 1 a building or another place the click labels).
pub fn tile_kind(w: &World, x: i32, y: i32) -> u8 {
    save_tile(w, x, y).map_or(0, |t| t.kind)
}

/// 0x708EA0's text: tile virtual `+0xF8` (0x5268E0) with the "Unknown" / "Alley" cases of 0x708EA0.
pub fn label_text(s: &Session, x: i32, y: i32) -> String {
    use formats::save::city::TileBody as B;
    let w = &s.world;
    let unknown = || "Unknown".to_string();
    let Some(mut t) = save_tile(w, x, y) else { return unknown() };
    let (mut ax, mut ay) = (x, y);
    // a linked part of a kind-3 / 9 building (`a` != −1, vtable 0x781260) answers every virtual through its anchor,
    // the tile at in-block offset (`a`, `b`) (as the clipboard's `Ctx::fwd`)
    if matches!(t.kind, 3 | 9) && (0..5).contains(&t.a) && (0..5).contains(&t.b) {
        (ax, ay) = (x / 5 * 5 + i32::from(t.a), y / 5 * 5 + i32::from(t.b));
        match save_tile(w, ax, ay) {
            Some(a) => t = a,
            None => return unknown(),
        }
    }
    let gang = u32::from(sim::week::gang_data(w, s.player()).gang_index);
    // virtual +0x90(gang): the gang knows the place (+0x28 bits 0..3)
    // (a Fan gang 4..7: sim::gang_bits, run 82 ac)
    let known = |b: &formats::save::city::Building| {
        if gang < 4 {
            u32::from(b.bits_28 & 0xF) & (1 << (gang & 31)) != 0
        } else {
            sim::gang_bits::knows_at(w, ax, ay, gang as usize)
        }
    };
    let e = &w.game.economy;
    let legal = |idx: usize| w.tables.economics.businesses.get(idx).map(|b| b.name.clone()).unwrap_or_else(unknown);
    let first = |slot: usize| e.group_first[slot] as usize;
    match (t.kind, &t.body) {
        (1, B::Kind1 { building }) if x % 5 == 2 && y % 5 == 2 && !known(building) => unknown(),
        (1, _) => legal(first(2)),
        (2, B::Kind2 { building, .. }) if !known(building) => unknown(),
        (2, B::Kind2 { k2, .. }) => w.tables.illegal_economics.get(usize::from(k2.b_54)).map(|b| b.name.clone()).unwrap_or_else(unknown),
        // kind 3: the record = virtual +0x12C (byte +0x44), the anchor's for a linked part
        (3, B::Kind3 { k3, .. }) => legal(usize::from(k3.b_44)),
        (6, _) => legal(first(3)),
        (7, B::Kind7 { v_44, .. }) => legal(first(5) + v_44[0] as usize),
        (8, B::Kind8 { b_44, .. }) => legal(first(6) + usize::from(*b_44)),
        (9, _) => legal(first(7)),
        (10, _) => legal(first(4)),
        (0xC, _) => "Alley".to_string(),
        _ => unknown(),
    }
}

/// Screen point (fx, fy) → client pixel of the street view (the client starts at `st.at`, `+0xA8/+0xAC`: (4, 45) in
/// the game, below the frame's title bar and icon strip). Run 79 e: with the Fan street zoom (`k` > 1) the client
/// pixel under the screen point (every view pixel is a `k`x`k` block on the screen), so every hit test stays on the
/// 1x drawing. Run 81 a: any zoom from 1.25x to 3x (`street_draw::ZoomMap`).
pub fn client(st: &Street, fx: i32, fy: i32) -> (i32, i32) {
    let m = st.client_map();
    (m.view_of(fx - st.at.0, 0), m.view_of(fy - st.at.1, 1))
}

/// Map point (X, Y) → client pixel (0x7380D0; C division).
pub fn to_view(st: &Street, x: i32, y: i32) -> (i32, i32) {
    let v = &st.view;
    if v.flip {
        (v.sx - y - x, (x - y) / 2 + v.sy - 0x90)
    } else {
        (y - v.sx + x, (y - x) / 2 - v.sy - 0x30)
    }
}

/// The feet of a person in map units, `None` off the map.
fn feet(w: &World, id: ObjId) -> Option<(i32, i32)> {
    if w.is_removed(id) {
        return None;
    }
    let p = &w.obj(id).data.entity()?.pos;
    (p.x >= 0 && p.y >= 0).then(|| (crate::street::map_units(p.x, p.f_4), crate::street::map_units(p.y, p.f_5)))
}

impl Balloons {
    /// Clears the balloons and the label (`StreetView_update` when `+0x174` has passed; a new street view).
    pub fn clear(&mut self) {
        self.list.clear();
        self.label = None;
    }

    /// Adds a balloon (the vector's insert 0x710900 at the end) and restarts the time.
    pub fn add(&mut self, b: Balloon, now: u64) {
        self.list.push(b);
        self.until = now + LIFE_MS;
    }

    /// 0x708EA0: the label of tile (x, y) clicked at client pixel (cx, cy).
    pub fn show_label(&mut self, art: &Art, s: &Session, st: &Street, tile: (i16, i16), cx: i32, cy: i32, now: u64) {
        let text = label_text(s, i32::from(tile.0), i32::from(tile.1));
        let (pad, ink) = label_style(art);
        let w = Frame::text_width(art, &text) + 2 * pad;
        let h = font_h(art) + 2 * pad;
        let map = st.view.map_at(cx - (w >> 1), cy - h - 5);
        let mut px = boxed(w, h, LABEL_BORDER, art.print_ui);
        text_into(&mut px, w, h, art, pad, pad, &text, ink);
        self.label = Some(Label { tile, map, w, h, rect: (0, 0, 0, 0), srect: (0, 0, 0, 0), px });
        self.until = now + LIFE_MS;
    }

    /// The balloon under client pixel (mx, my) (0x708470: x / y below 0 count as 0, edges inclusive, the last
    /// one in the list wins).
    #[cfg(test)]
    pub fn hit(&self, mx: i32, my: i32) -> Option<ObjId> {
        let mut r = None;
        for b in &self.list {
            let (x, y) = (b.x.max(0), b.y.max(0));
            if x <= mx && y <= my && my <= y + b.h && mx <= x + b.w {
                r = Some(b.id);
            }
        }
        r
    }

    /// Run 81 a: [`Balloons::hit`] on the screen (screen point (fx, fy), the client at `at`): the drawn places, a
    /// place left of / above the client counting as its edge. Without the street zoom the same answer as `hit` on
    /// the client point.
    pub fn hit_screen(&self, fx: i32, fy: i32, at: (i32, i32)) -> Option<ObjId> {
        let mut r = None;
        for b in &self.list {
            let (x, y) = (b.sx.max(at.0), b.sy.max(at.1));
            if x <= fx && y <= fy && fy <= y + b.h && fx <= x + b.w {
                r = Some(b.id);
            }
        }
        r
    }

    /// The label's rectangle holds screen point (fx, fy) (0x708470: x0 ≤ mx < x1, y0 ≤ my < y1 on the client;
    /// run 81 a: on the screen, so the Fan street zoom's normal-size label is hit where it is drawn).
    pub fn label_hit(&self, fx: i32, fy: i32) -> Option<(i16, i16)> {
        let l = self.label.as_ref()?;
        let (x0, y0, x1, y1) = l.srect;
        (x0 <= fx && y0 <= fy && fy < y1 && fx < x1).then_some(l.tile)
    }

    /// The time check of `StreetView_update`, then 0x70E160 (balloons) and the label part of `StreetView_draw`, into
    /// the street view's client (at `st.at` on the screen, clipped to it).
    pub fn draw(&mut self, f: &mut Frame, art: &Art, s: &Session, st: &Street, now: u64) {
        if self.until < now {
            self.clear();
            return;
        }
        let w = &s.world;
        self.list.retain(|b| feet(w, b.id).is_some());
        for b in &mut self.list {
            if let Some((x, y)) = feet(w, b.id) {
                let (vx, vy) = to_view(st, x, y);
                b.x = vx - (b.w >> 1);
                b.y = vy - b.h - 0x28;
            }
        }
        // the exchange sort of 0x70E160: top first
        let n = self.list.len();
        for i in 0..n {
            for j in i + 1..n {
                if self.list[j].y < self.list[i].y {
                    self.list.swap(i, j);
                }
            }
        }
        // run 81 a: with the Fan street zoom the balloons and the label keep their normal size at the zoomed place
        // of their point (the balloon's bottom centre 0x28 view pixels above the feet); unzoomed the same places
        let (ox, oy) = st.at;
        let m = st.client_map();
        let clip = f.clip;
        f.set_clip(ox, oy, ox + st.size.0, oy + st.size.1);
        for b in &mut self.list {
            b.sx = ox + m.screen_of(b.x + (b.w >> 1), 0) - (b.w >> 1);
            b.sy = oy + m.screen_of(b.y + b.h, 1) - b.h;
            blit(f, art, &b.px, b.w, b.h, b.sx, b.sy);
        }
        if let Some(l) = &mut self.label {
            let (vx, vy) = to_view(st, l.map.0, l.map.1);
            l.rect = (vx, vy, vx + l.w, vy + l.h);
            // (its point is the click's, w / 2 left of it and h + 5 above it at 1x)
            let (x, y) = (ox + m.screen_of(vx + (l.w >> 1), 0) - (l.w >> 1), oy + m.screen_of(vy + l.h + 5, 1) - l.h - 5);
            l.srect = (x, y, x + l.w, y + l.h);
            blit(f, art, &l.px, l.w, l.h, x, y);
        }
        f.clip = clip;
    }
}

/// The lieutenant keys 1..8 of `StreetView_update` (key table 0x8FCC12..0x8FCC19, only when `DAT_007B3B80` = 0,
/// once per press: the latch 0x9008D0 waits until no key is held): key `k` (0-based) below the gang's lieutenant
/// count (`+0x108`) takes lieutenant `k` of `+0xFC` and the counter `+0x1F4 + 4 k`; the cycle is the lieutenant
/// (only when alive with an order, `+0x54`) and then his gangsters `+0x1C0` (count `+0x1CC`; neither alive nor
/// order tested); a counter at or past the cycle's length starts again at 0. The view centres on that person
/// (virtual `+0x74` with tile · 0x60 + signed sub-tile), his balloon is added (0x70E340, time + 4000) and the
/// counter steps on. Returns the person. (A gangster list shorter than its count `+0x1CC`, where the original
/// falls back to the global 0x7BEC74, cannot happen here: the World keeps the list, its count is its length.)
pub fn lt_key(o: &mut Orders, s: &Session, st: &mut Street, art: &Art, k: usize, now: u64) -> Option<ObjId> {
    let w = &s.world;
    let lt = *w.gang(s.player()).child_list("t1f_a").get(k)?;
    let crew = w.obj(lt).child_list("type1c").to_vec();
    let has_order = !w.is_removed(lt) && w.obj(lt).data.civilian().is_some_and(|c| c.base.route.is_some());
    let lt_in = so::alive(w, lt) && has_order;
    let len = crew.len() + usize::from(lt_in);
    if len == 0 {
        return None;
    }
    if len as u32 <= o.lt_keys[k] {
        o.lt_keys[k] = 0;
    }
    let c = o.lt_keys[k] as usize;
    let id = if lt_in { if c == 0 { Some(lt) } else { crew.get(c - 1).copied() } } else { crew.get(c).copied() }?;
    if let Some(p) = w.obj(id).data.entity().map(|e| e.pos.clone()) {
        let (x, y) = (i32::from(p.x) * 0x60 + i32::from(p.f_4 as i8), i32::from(p.y) * 0x60 + i32::from(p.f_5 as i8));
        st.view.centre_on(x, y, w);
    }
    o.balloons.add(make(art, s, id), now);
    o.lt_keys[k] += 1;
    Some(id)
}

// ---------------------------------------------------------------------------------------------------------------
// The map click

/// What a left press in the street view did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    /// The order buttons, a selection or an order (street_orders.rs).
    Act(Act),
    /// A balloon shown for this person (single click).
    Balloon(ObjId),
    /// The building label shown for this tile (single click on a building).
    Label(i16, i16),
    /// `Popups_add_person` 0x752820: open the person popup.
    Person(ObjId),
    /// `Popups_add_location` 0x752BD0: open the building window of this tile.
    Building(i16, i16),
    /// `Sound_not_valid` 0x6ABA30: the target was refused (0x70C6D0's class-0x10 gate).
    NotValid,
    None,
}

impl Click {
    /// The title-bar message of the front end.
    pub fn message(&self) -> Option<String> {
        match self {
            Click::Act(a) => so::describe(a),
            _ => None,
        }
    }
}

/// 0x10..0x24: a person 0x70C6D0 takes as a target.
fn person_class(k: u8) -> bool {
    (0x10..=0x24).contains(&k)
}

/// 0x712D30: a hood class (0x1A..0x1F).
fn hood_class(k: u8) -> bool {
    (0x1A..=0x1F).contains(&k)
}

/// The class-0x10 gate of 0x70C6D0: a plain civilian (class 0x10) is a valid target only when his `+0x64` bits
/// 13–15 name the player's gang (0x5DDC60(game `+0x505`): `(+0x64 >> 8) & 0xE0` = 0x20 · (gang + 1)) or the gang
/// knows him (0x5A4720: `+0x24 & (0x100000 << gang)`, set by a tip); other classes always pass.
pub fn target_ok(w: &World, t: ObjId, gang: u8) -> bool {
    if so::kind(w, t) != 0x10 {
        return true;
    }
    if gang >= 4 {
        // Fan, gangs 4..7 (run 82 ab): the tip mark in `sim::gang_bits`
        return sim::gang_bits::tipped(w, t, usize::from(gang));
    }
    let o = &w.obj(t).data;
    let f64 = o.civilian().map_or(0, |c| sim::tick::people::flags64_from_saved(&c.bits_64));
    let known = o.actor().and_then(|a| a.bits_24.0.get(8).copied()).is_some_and(|b| b & (1 << gang) != 0);
    (f64 >> 13) & 7 == u32::from(gang) + 1 || known
}

/// 0x70C6D0: the mode's order on the target (target gang `+0x31C`), column hidden. A class-0x10 target that fails
/// [`target_ok`] gets `Sound_not_valid` and nothing else (the column stays); targets outside 0x10..0x24 do nothing.
fn order_on(o: &mut Orders, s: &mut Session, mode: Mode, t: ObjId) -> Click {
    let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
    if !target_ok(&s.world, t, gang) {
        o.not_valid = true;
        return Click::NotValid;
    }
    if !person_class(so::kind(&s.world, t)) {
        return Click::None;
    }
    let g = so::give(&mut s.world, &mut s.tick, &mut o.sel, mode, Some(t), None);
    o.col.close();
    Click::Act(Act::Order(g))
}

/// The selection emptied and the column hidden (the loops of 0x708470 and 0x70DA90(0)).
fn drop_single(o: &mut Orders, w: &mut World) {
    o.clear(w);
    o.col.close();
}

/// A left press in the street view (`StreetView_update` → 0x70BC00 zone, then 0x708470 for zone 9) at screen point
/// (fx, fy): the order column first (screen coordinates), then in client pixels ([`client`]) the building label,
/// the balloons and what is under the cursor; the column opens at the screen point inside the client's screen
/// rectangle (`+0xA8..+0xB4`). `double` = the press was a double click ([`DoubleClick`]), `now` = [`now_ms`].
///
/// `StreetView_update` calls 0x708470 on **every frame** the left button is down over zone 9 and the mouse has not
/// moved since the press (`DAT_0080C3BC`, 0x765550 `+0xA64`), with the double-click flag only on the press frame:
/// the label and balloon tests need the fresh flag `+0x178` ([`Orders::fresh`], cleared once the click gets past
/// them), and 0x7659E0 ([`Orders::swallow`]) ends the repeats after a selection, a popup from a double click or a
/// building window. So a held click on a balloon that gave an order opens the target's popup the next frame (the
/// mode is −1 by then), a held double click that gave an order shows the target's balloon, and a held single click
/// restarts the balloon's / label's 4 s every frame. The front end repeats it with [`map_hold`].
#[allow(clippy::too_many_arguments)]
pub fn map_click(o: &mut Orders, s: &mut Session, st: &Street, art: &Art, fx: i32, fy: i32, ctrl: bool, double: bool, now: u64) -> Click {
    if let Some(z) = o.col.hit_frame(fx, fy, crate::uiscale::runtime()) {
        return Click::Act(so::press_column(o, s, z));
    }
    let screen = (fx, fy);
    let (fx, fy) = client(st, fx, fy);
    let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
    let mode = o.col.mode;
    let target_mode = mode.filter(|m| m.wants_person());
    // only a fresh press (+0x178) tests the label and the balloons
    // the building label (+0x160..+0x16C) opens the building window
    if let Some(t) = o.balloons.label_hit(screen.0, screen.1).filter(|_| o.fresh) {
        o.balloons.label = None;
        o.swallow = true;
        return Click::Building(t.0, t.1);
    }
    // a balloon: order on him (modes 0..2, not an own hood) or his popup (+0x178 stays set: a held press tests
    // the balloons again next frame, and no 0x7659E0 here)
    if let Some(t) = o.balloons.hit_screen(screen.0, screen.1, st.at).filter(|_| o.fresh) {
        let w = &mut s.world;
        let k = so::kind(w, t);
        let marked = so::f84(w, t) & 0x1F000 != 0;
        if !hood_class(k) {
            if let Some(m) = target_mode {
                return order_on(o, s, m, t);
            }
        } else if !marked {
            if let Some(m) = target_mode.filter(|_| (so::f84(w, t) & 0x1F) as u8 != gang) {
                return order_on(o, s, m, t);
            }
        } else if o.sel.len() == 1 {
            drop_single(o, w);
        }
        return Click::Person(t);
    }
    o.fresh = false;
    let w = &mut s.world;
    // 0x709140: the screen cell's owner; a building (tile virtual +0x20 >= 1): its label, or its window on a
    // double click. A cell under a person's sprite box (-1) never gives a building.
    if let crate::street_ui::Cell::Tile(tx, ty) = st.cell_at(fx, fy) {
        if tile_kind(w, tx, ty) >= 1 {
            let tile = (tx as i16, ty as i16);
            if !double {
                o.balloons.show_label(art, s, st, tile, fx, fy, now);
                return Click::Label(tile.0, tile.1);
            }
            o.balloons.label = None;
            o.swallow = true;
            return Click::Building(tile.0, tile.1);
        }
    }
    // 0x5C6010: the front-most person / vehicle sprite box under the cursor
    let person = st.person_at(fx, fy);
    let Some(mut p) = person else {
        // nobody: Go to on a tile inside the map
        if mode != Some(Mode::GoTo) {
            return Click::None;
        }
        let (x, y) = st.view.map_at(fx, fy);
        let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
        if x < 0 || y < 0 || x / 0x60 >= tw || y / 0x60 >= th {
            return Click::None;
        }
        let pos = formats::save::objects::Pos { x: (x / 0x60) as i16, y: (y / 0x60) as i16, f_4: (x % 0x60) as u8, f_5: (y % 0x60) as u8 };
        let g = so::give(w, &mut s.tick, &mut o.sel, Mode::GoTo, None, Some(pos));
        o.col.close();
        return Click::Act(Act::Order(g));
    };
    o.balloons.list.clear();
    // a car / truck / tram (8, 0xC, 0xD): its first passenger of the person classes
    if matches!(so::kind(w, p), 8 | 0xC | 0xD) {
        match sim::car_riders::passengers(w, p).into_iter().find(|&q| person_class(so::kind(w, q))) {
            Some(q) => p = q,
            None => return Click::None,
        }
    }
    if !person_class(so::kind(w, p)) {
        return Click::None;
    }
    let own = so::is_own_hood(w, p, gang);
    let mut act = Click::None;
    if own {
        if !ctrl {
            o.clear(w);
        }
        let r = o.toggle(w, p);
        let (ox, oy) = st.at;
        o.col.open_on_street(screen.0, screen.1, (ox, oy, ox + st.size.0, oy + st.size.1), crate::uiscale::runtime());
        o.col.refresh();
        o.swallow = true;
        act = r.map_or(Click::None, |b| Click::Act(Act::Select(p, b)));
    }
    if !double {
        o.balloons.add(make(art, s, p), now);
        return if act == Click::None { Click::Balloon(p) } else { act };
    }
    let k = so::kind(w, p);
    if let Some(m) = target_mode {
        // dead, not a hood or another gang's: the order; an alive hood of the player's gang gets his popup
        if !so::alive(w, p) || !hood_class(k) || (so::f84(w, p) & 0x1F) as u8 != gang {
            return order_on(o, s, m, p);
        }
    }
    let w = &mut s.world;
    // his popup (0x7659E0); the only selected hood is dropped again (and the column hidden)
    o.swallow = true;
    if so::alive(w, p) && hood_class(k) && so::f84(w, p) & 0x1F000 != 0 && o.sel.len() == 1 {
        drop_single(o, w);
    }
    Click::Person(p)
}

/// One held frame of the map press (see [`map_click`]): nothing once 0x7659E0 took the press, nor over the order
/// column (its zones are not zone 9); else 0x708470 again with no double click.
#[allow(clippy::too_many_arguments)]
pub fn map_hold(o: &mut Orders, s: &mut Session, st: &Street, art: &Art, fx: i32, fy: i32, ctrl: bool, now: u64) -> Click {
    if o.swallow || o.col.hit_frame(fx, fy, crate::uiscale::runtime()).is_some() {
        return Click::None;
    }
    map_click(o, s, st, art, fx, fy, ctrl, false, now)
}

/// The left button is up (or 0x7659E0 reports it so): `StreetView_update` sets `+0x178` again.
pub fn button_up(o: &mut Orders) {
    o.fresh = true;
    o.swallow = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Selection;
    use crate::street_ui::Cell;

    /// A press and its release: 0x708470 on the press frame, then the button up (`+0x178` set again).
    #[allow(clippy::too_many_arguments)]
    fn press(o: &mut Orders, s: &mut Session, st: &Street, art: &Art, fx: i32, fy: i32, ctrl: bool, double: bool, now: u64) -> Click {
        let r = map_click(o, s, st, art, fx, fy, ctrl, double, now);
        button_up(o);
        r
    }

    fn game() -> Option<formats::GameDir> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        g.has_executable().then_some(g)
    }

    /// 0x765550: a press within the double-click time of the last release is a double click; after one the
    /// releases are ignored for 4 × that time, so a third quick press is a single click.
    #[test]
    fn double_click_latch() {
        let mut d = DoubleClick::new(500);
        assert!(!d.press(1000));
        d.release(1010);
        assert!(d.press(1400), "within 500 ms of the release");
        d.release(1450);
        assert!(!d.press(1500), "the third press is no double click");
        d.release(3401);
        assert!(d.press(3500), "releases count again 4 x 500 ms after the double click");
        d.release(3600);
        // the hold (3500 + 2000) is not over: this release is ignored, the next press is no double click
        assert!(!d.press(3700));
        d.release(5600);
        assert!(!d.press(6200), "more than 500 ms after the release");
    }

    #[test]
    fn label_inset_does_not_depend_on_the_paper() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut art = Art::load(&g).expect("window art");
        for printed in [false, true] {
            art.print_ui = printed;
            assert_eq!(label_style(&art).0, 3);
        }
    }

    #[test]
    fn cached_and_live_print_slips_match() {
        let mut f = Frame::new(25, 18);
        f.print_slip(&std::array::from_fn(|i| i as u32), 0, 0, 25, 18);
        for border in [BORDER, LABEL_BORDER] {
            let px = boxed(25, 18, border, true);
            assert_eq!(px[0], 0);
            assert_eq!(px[25 * 9 + 10], 0xF5);
            assert_eq!(px.into_iter().map(u32::from).collect::<Vec<_>>(), f.px);
        }
    }

    /// 0x68EA80 and the box of 0x738650 / 0x7386D0.
    #[test]
    fn glyphs_and_box() {
        let g: Vec<char> = [0, 1, 2, 3, 4, 5, 9, 10, 11].iter().map(|&w| weapon_glyph(w)).collect();
        assert_eq!(g, [' ', '\u{19}', '\u{1A}', '\u{18}', '\u{1C}', ' ', '\u{1B}', '\u{17}', '\u{1D}']);
        let b = boxed(6, 5, BORDER, false);
        assert_eq!(&b[..6], &[BORDER; 6]);
        assert_eq!(&b[12..18], &[BORDER, BORDER, FILL, FILL, BORDER, BORDER]);
        assert_eq!(&b[24..], &[BORDER; 6]);
    }

    /// The street view's client at (4, 45) on an 800 x 600 screen (window type 2 below its title bar and icon
    /// strip): a click at screen point = client point + (4, 45) shows the label of the building at that client
    /// point, the label is drawn and hit there, the order column opens inside the client's screen rectangle.
    #[test]
    fn client_offset() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let mut st = Street::new(&g, &s, 792, 551).unwrap();
        st.at = (4, 45);
        let mut f = Frame::new(800, 600);
        st.render(&mut f, &art, &s, 4, 45);
        let (cx, cy) = (100..700)
            .step_by(7)
            .flat_map(|y| (100..700).step_by(7).map(move |x| (x, y)))
            .find(|&(x, y)| y < 450 && matches!(st.cell_at(x, y), Cell::Tile(tx, ty) if tile_kind(&s.world, tx, ty) >= 1))
            .expect("a building drawn");
        let Cell::Tile(tx, ty) = st.cell_at(cx, cy) else { unreachable!() };
        assert_eq!(client(&st, cx + 4, cy + 45), (cx, cy));
        let mut o = Orders::new(&art);
        let now = 1_000_000;
        assert_eq!(press(&mut o, &mut s, &st, &art, cx + 4, cy + 45, false, false, now), Click::Label(tx as i16, ty as i16));
        o.balloons.draw(&mut f, &art, &s, &st, now + 10);
        let (x0, y0, x1, y1) = o.balloons.label.as_ref().unwrap().rect;
        // the label (client rect) is drawn at the screen rect + (4, 45): its border colour there
        let border = art.rgb[usize::from(LABEL_BORDER)];
        assert_eq!(f.px[((y0 + 45) * 800 + x0 + 4 + (x1 - x0) / 2) as usize], border);
        // a click on it (screen point) opens the building window
        assert_eq!(press(&mut o, &mut s, &st, &art, x0 + 6, y0 + 48, false, false, now + 20), Click::Building(tx as i16, ty as i16));
        // the column inside the client's screen rectangle (4, 45)..(796, 596)
        o.col.open_at(790, 590, (4, 45, 796, 596));
        assert_eq!((o.col.x + o.col.w, o.col.y + o.col.h), (796, 596));
        assert!(y1 > y0);
        let _ = std::fs::write(std::env::temp_dir().join("street_client_offset.png"), platform::png::encode(&f.px, 800, 600));
    }

    /// A point that picks `id` in the last drawn street frame (0x5C6010, outside any building cell).
    fn pixel_of(st: &Street, id: ObjId) -> Option<(i32, i32)> {
        (0..st.view.h).flat_map(|y| (0..st.view.w).map(move |x| (x, y))).find(|&(x, y)| st.person_at(x, y) == Some(id) && st.cell_at(x, y) == Cell::Person)
    }

    /// Week 25.011 + 600 ticks with a view showing an own hood and a civilian (a valid Assault target, a pixel
    /// on him outside his balloon), far enough apart: (session, street, frame, hood, hood pixel, civilian, pixel).
    #[allow(clippy::type_complexity)]
    fn scene(g: &formats::GameDir, art: &Art) -> Option<(Session, Street, Frame, ObjId, (i32, i32), ObjId, (i32, i32))> {
        let g = g.clone();
        crate::names::init(&g);
        let mut s = crate::testdata::session(&g, "Week 25.011")?;
        let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
        // the player's gangsters do not run their businesses (street_orders::leave_businesses)
        so::leave_businesses(&mut s.world, gang);
        for _ in 0..600 {
            s.tick();
        }
        let ids: Vec<ObjId> = (0..s.world.objects.len()).map(|i| ObjId(i as u32)).filter(|&id| !s.world.is_removed(id)).collect();
        let hoods: Vec<ObjId> = ids
            .iter()
            .copied()
            .filter(|&id| so::is_own_hood(&s.world, id, gang) && matches!(so::kind(&s.world, id), 0x1C | 0x1D | 0x1F))
            .filter(|&id| feet(&s.world, id).is_some())
            .collect();
        let mut st = Street::new(&g, &s, 800, 575).unwrap();
        let mut f = Frame::new(800, 600);
        // a view with an own hood and another person (not a hood) both drawn, far enough apart
        let mut found = None;
        'h: for &h in &hoods {
            let p = s.world.obj(h).data.entity().unwrap().pos.clone();
            st.centre_on_tile(&s, i32::from(p.x), i32::from(p.y));
            st.render(&mut f, &art, &s, 0, 0);
            let Some(hp) = pixel_of(&st, h) else { continue };
            for y in (0..575).step_by(3) {
                for x in (0..800).step_by(3) {
                    if let (Some(t), Cell::Person) = (st.person_at(x, y), st.cell_at(x, y)) {
                        let k = so::kind(&s.world, t);
                        // a target the Assault order accepts (target_ok: which civilian stands in view after 600 ticks
                        // depends on the tick's draws; run 30 J made more of them draw-exact)
                        // and a pixel outside his balloon (Balloons::hit of the box draw places), so the later
                        // clicks there hit him and not the balloon
                        let clear = feet(&s.world, t).is_some_and(|(fx, fy)| {
                            let (vx, vy) = to_view(&st, fx, fy);
                            let b = make(&art, &s, t);
                            let (bx, by) = ((vx - (b.w >> 1)).max(0), (vy - b.h - 0x28).max(0));
                            !(bx <= x && x <= bx + b.w && by <= y && y <= by + b.h)
                        });
                        if person_class(k) && !hood_class(k) && target_ok(&s.world, t, gang) && clear && ((x - hp.0).abs() > 120 || (y - hp.1).abs() > 80) {
                            found = Some((h, hp, t, (x, y)));
                            break 'h;
                        }
                    }
                }
            }
        }
        let Some((hood, (hx, hy), target, (tx, ty))) = found else { panic!("no view with an own hood and a civilian ({} hoods)", hoods.len()) };
        Some((s, st, f, hood, (hx, hy), target, (tx, ty)))
    }
    /// A point inside a balloon that is not on the order column.
    fn on(o: &Orders, b: &Balloon) -> Option<(i32, i32)> {
        let (x0, y0) = (b.x.max(0), b.y.max(0));
        (y0..=y0 + b.h).flat_map(|y| (x0..=x0 + b.w).map(move |x| (x, y))).find(|&(x, y)| o.col.hit(x, y).is_none())
    }

    /// Week 25.011 + 600 ticks in the street view (headless): a single click on a hood of the player selects him
    /// and shows his balloon (first name / surname, fill 0xFD, border 0xD5, h + 0x28 above his feet); a click on the
    /// balloon opens his popup and drops the single selection. Then Assault: a single click on another person
    /// only shows his balloon, the click on that balloon gives the order. A double click opens the popup, a single
    /// click on a building shows its label, a click on the label (or a double click) its building window; the time
    /// clears everything. Writes `street_balloons.png` to the temp dir.
    #[test]
    fn balloons_click_render() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let Some((mut s, mut st, mut f, hood, (hx, hy), target, (tx, ty))) = scene(&g, &art) else { return };
        let mut o = Orders::new(&art);
        let now = 1000;
        // single click on the hood: selection, column, balloon
        let c = press(&mut o, &mut s, &st, &art, hx, hy, false, false, now);
        assert_eq!(c, Click::Act(Act::Select(hood, true)));
        assert_eq!(o.sel, vec![hood]);
        assert_eq!(o.balloons.list.len(), 1);
        assert_eq!(o.balloons.until, now + LIFE_MS);
        let (l1, l2) = lines(&s, hood);
        assert!(!l1.is_empty() && !l2.is_empty());
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, now + 10);
        o.col.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("street_balloons.png"), platform::png::encode(&f.px, 800, 600));
        let b = o.balloons.list[0].clone();
        let fh = crate::msgbox::line_height(&art.font);
        assert_eq!(b.h, 2 * fh + 6);
        assert_eq!(b.w, Frame::text_width(&art, &l1).max(Frame::text_width(&art, &l2)) + 6);
        let (fx, fy) = feet(&s.world, hood).unwrap();
        let (vx, vy) = to_view(&st, fx, fy);
        assert_eq!((b.x, b.y), (vx - (b.w >> 1), vy - b.h - 0x28));
        let px = |x: i32, y: i32| f.px[(y * 800 + x) as usize];
        if b.x >= 0 && b.y >= 0 && b.x + b.w < 800 {
            assert_eq!(px(b.x, b.y), art.rgb[usize::from(BORDER)]);
            assert_eq!(px(b.x + 2, b.y + 2), art.rgb[usize::from(FILL)]);
            let ink = (b.y..b.y + b.h).flat_map(|y| (b.x..b.x + b.w).map(move |x| (x, y))).filter(|&(x, y)| px(x, y) == art.rgb[usize::from(INK)]).count();
            assert!(ink > 20, "text drawn ({ink} pixels)");
        }
        // a click on his balloon: his popup, the only selected hood dropped, the column hidden
        let (bx, by) = on(&o, &b).unwrap();
        assert_eq!(press(&mut o, &mut s, &st, &art, bx, by, false, false, now + 20), Click::Person(hood));
        assert!(o.sel.is_empty() && !o.col.visible());
        // select again, Assault, a single click on the civilian: only his balloon (the hood's is gone)
        assert_eq!(press(&mut o, &mut s, &st, &art, hx, hy, false, false, now + 30), Click::Act(Act::Select(hood, true)));
        let (cx, cy) = (o.col.x + 10, o.col.y + 4 + 22 + 5);
        assert_eq!(press(&mut o, &mut s, &st, &art, cx, cy, false, false, now + 40), Click::Act(Act::Button(0x19E)));
        assert_eq!(press(&mut o, &mut s, &st, &art, tx, ty, false, false, now + 50), Click::Balloon(target));
        assert_eq!(o.balloons.list.iter().map(|b| b.id).collect::<Vec<_>>(), vec![target]);
        assert_eq!(o.sel, vec![hood], "no order on a single click");
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, now + 60);
        let tb = o.balloons.list[0].clone();
        let (bx, by) = on(&o, &tb).expect("target balloon outside the column");
        let c = press(&mut o, &mut s, &st, &art, bx, by, false, false, now + 70);
        let Click::Act(Act::Order(given)) = c else { panic!("no order: {c:?}") };
        assert_eq!(given.mode, Mode::Assault);
        assert!(!given.leaders.is_empty());
        assert!(o.sel.is_empty() && !o.col.visible());
        // a double click on the civilian (no mode): his popup
        assert_eq!(press(&mut o, &mut s, &st, &art, tx, ty, false, true, now + 80), Click::Person(target));
        // a building: label on a single click, its window on a click on the label or a double click
        let bpix = (0..575).step_by(5).flat_map(|y| (0..800).step_by(5).map(move |x| (x, y))).find(|&(x, y)| {
            (60..740).contains(&x) && y > 60 && o.balloons.hit(x, y).is_none() && matches!(st.cell_at(x, y), Cell::Tile(tx, ty) if tile_kind(&s.world, tx, ty) >= 1)
        });
        let (gx, gy) = bpix.expect("a building drawn");
        let Cell::Tile(btx, bty) = st.cell_at(gx, gy) else { unreachable!() };
        let tile = (btx as i16, bty as i16);
        assert_eq!(press(&mut o, &mut s, &st, &art, gx, gy, false, false, now + 90), Click::Label(tile.0, tile.1));
        let text = label_text(&s, btx, bty);
        assert!(!text.is_empty());
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, now + 100);
        let _ = std::fs::write(std::env::temp_dir().join("street_balloons_label.png"), platform::png::encode(&f.px, 800, 600));
        let l = o.balloons.label.clone().unwrap();
        assert_eq!((l.w, l.h), (Frame::text_width(&art, &text) + 6, fh + 6));
        // centred on the cursor, h + 5 above it (up to the halving of the map point)
        assert!((l.rect.0 - (gx - (l.w >> 1))).abs() <= 2 && (l.rect.1 - (gy - l.h - 5)).abs() <= 2, "label at {:?}, click {gx},{gy}", l.rect);
        assert_eq!(press(&mut o, &mut s, &st, &art, l.rect.0 + 1, l.rect.1 + 1, false, false, now + 110), Click::Building(tile.0, tile.1));
        assert!(o.balloons.label.is_none());
        assert_eq!(press(&mut o, &mut s, &st, &art, gx, gy, false, true, now + 120), Click::Building(tile.0, tile.1));
        // the time: 4 s after the last balloon / label everything goes
        assert_eq!(press(&mut o, &mut s, &st, &art, tx, ty, false, false, now + 130), Click::Balloon(target));
        o.balloons.draw(&mut f, &art, &s, &st, now + 130 + LIFE_MS);
        assert_eq!(o.balloons.list.len(), 1);
        o.balloons.draw(&mut f, &art, &s, &st, now + 131 + LIFE_MS);
        assert!(o.balloons.list.is_empty() && o.balloons.label.is_none());
    }

    /// Run 74 a: `StreetView_update` runs 0x708470 every frame while the press is held still ([`map_hold`]). A held
    /// selection click is taken (0x7659E0: no toggle back); a held single click on a person gives his balloon again
    /// and restarts its time; a held click on a target's balloon that gave the order opens his popup the next frame
    /// (`+0x178` still set, mode −1); a held double click that gave the order shows the target's balloon; a click on
    /// the building label is taken (no repeat).
    #[test]
    fn held_press_repeats() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let Some((mut s, mut st, mut f, hood, (hx, hy), target, (tx, ty))) = scene(&g, &art) else { return };
        let mut o = Orders::new(&art);
        let now = 1000;
        // select the hood and hold: taken, the selection stays
        assert_eq!(map_click(&mut o, &mut s, &st, &art, hx, hy, false, false, now), Click::Act(Act::Select(hood, true)));
        assert!(o.swallow && !o.fresh);
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, hx, hy, false, now + 30), Click::None);
        assert_eq!(o.sel, vec![hood]);
        button_up(&mut o);
        assert!(o.fresh && !o.swallow);
        // Holding Go to must not dispatch the map point underneath the button.
        let serial = s.world.order_serial;
        let (gx, gy) = (o.col.x + 10, o.col.y + 4 + 3 * 22 + 5);
        assert_eq!(map_click(&mut o, &mut s, &st, &art, gx, gy, false, false, now + 31), Click::Act(Act::Button(0x1A0)));
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, gx, gy, false, now + 32), Click::None);
        button_up(&mut o);
        assert_eq!(o.col.mode, Some(Mode::GoTo));
        assert_eq!(o.sel, vec![hood]);
        assert_eq!(s.world.order_serial, serial);
        // Assault (the column's zone, not 0x708470: no change to +0x178)
        let (cx, cy) = (o.col.x + 10, o.col.y + 4 + 22 + 5);
        assert_eq!(press(&mut o, &mut s, &st, &art, cx, cy, false, false, now + 40), Click::Act(Act::Button(0x19E)));
        // a held single click on the civilian: his balloon again, the time restarted
        assert_eq!(map_click(&mut o, &mut s, &st, &art, tx, ty, false, false, now + 50), Click::Balloon(target));
        assert!(!o.fresh && !o.swallow);
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, tx, ty, false, now + 500), Click::Balloon(target));
        assert_eq!(o.balloons.list.len(), 1);
        assert_eq!(o.balloons.until, now + 500 + LIFE_MS);
        assert_eq!(o.sel, vec![hood], "no order on a held single click");
        button_up(&mut o);
        // a held click on his balloon: the order, then his popup on the next frame
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, now + 510);
        let tb = o.balloons.list[0].clone();
        let (bx, by) = on(&o, &tb).expect("target balloon outside the column");
        let c = map_click(&mut o, &mut s, &st, &art, bx, by, false, false, now + 520);
        let Click::Act(Act::Order(given)) = c else { panic!("no order: {c:?}") };
        assert_eq!(given.mode, Mode::Assault);
        assert!(o.fresh, "the balloon branch keeps +0x178");
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, bx, by, false, now + 550), Click::Person(target));
        button_up(&mut o);
        // Assault again (the hood is no longer selectable once he leads the order's squad: the mode alone), a held
        // double click on the civilian: the order, then his balloon
        o.col.mode = Some(Mode::Assault);
        let c = map_click(&mut o, &mut s, &st, &art, tx, ty, false, true, now + 620);
        assert!(matches!(c, Click::Act(Act::Order(_))), "double click: {c:?}");
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, tx, ty, false, now + 650), Click::Balloon(target));
        button_up(&mut o);
        // a building: a held single click shows the label again; a click on the label is taken
        let bpix = (0..575).step_by(5).flat_map(|y| (0..800).step_by(5).map(move |x| (x, y))).find(|&(x, y)| {
            (60..740).contains(&x) && y > 60 && o.balloons.hit(x, y).is_none() && matches!(st.cell_at(x, y), Cell::Tile(tx, ty) if tile_kind(&s.world, tx, ty) >= 1)
        });
        let (gx, gy) = bpix.expect("a building drawn");
        let Cell::Tile(btx, bty) = st.cell_at(gx, gy) else { unreachable!() };
        assert_eq!(map_click(&mut o, &mut s, &st, &art, gx, gy, false, false, now + 700), Click::Label(btx as i16, bty as i16));
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, gx, gy, false, now + 900), Click::Label(btx as i16, bty as i16));
        assert_eq!(o.balloons.until, now + 900 + LIFE_MS);
        button_up(&mut o);
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, now + 905);
        let l = o.balloons.label.clone().unwrap();
        let (lx, ly) = (l.rect.0 + 1, l.rect.1 + 1);
        assert_eq!(map_click(&mut o, &mut s, &st, &art, lx, ly, false, false, now + 910), Click::Building(btx as i16, bty as i16));
        assert!(o.swallow);
        assert_eq!(map_hold(&mut o, &mut s, &st, &art, lx, ly, false, now + 940), Click::None);
        // a press that is not fresh (held over from elsewhere) does not test the label
        button_up(&mut o);
        assert_eq!(press(&mut o, &mut s, &st, &art, gx, gy, false, false, now + 1000), Click::Label(btx as i16, bty as i16));
        o.balloons.draw(&mut f, &art, &s, &st, now + 1005);
        let l = o.balloons.label.clone().unwrap();
        o.fresh = false;
        let c = map_click(&mut o, &mut s, &st, &art, l.rect.0 + 1, l.rect.1 + 1, false, false, now + 1010);
        assert_ne!(c, Click::Building(btx as i16, bty as i16));
    }

    /// 0x709140 / 0x5C6010 against the pixel pick (Week 25.011 + 300 ticks, views on the player's hoods): the
    /// answer is the same inside each 32 × 16 cell aligned to the scroll, a cell under a person's sprite box is
    /// never a building (so a click on building pixels next to a hood gives no label), and every person box marks
    /// its cell.
    #[test]
    fn cell_table_priority() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        crate::names::init(&g);
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        for _ in 0..300 {
            s.tick();
        }
        let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
        let hoods: Vec<ObjId> = (0..s.world.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !s.world.is_removed(id) && so::is_own_hood(&s.world, id, gang) && feet(&s.world, id).is_some())
            .collect();
        let mut st = Street::new(&g, &s, 800, 575).unwrap();
        let mut f = Frame::new(800, 600);
        let (mut hidden, mut checked) = (0, 0);
        for (n, &h) in hoods.iter().enumerate().take(6) {
            let p = s.world.obj(h).data.entity().unwrap().pos.clone();
            st.centre_on_tile(&s, i32::from(p.x), i32::from(p.y));
            if n % 2 == 1 {
                st.toggle_flip(&s);
            }
            st.render(&mut f, &art, &s, 0, 0);
            let v = st.view;
            let (rx, ry) = if v.flip { ((-v.sx - 1) & 31, (1 - v.sy) & 15) } else { (v.sx & 31, (v.sy - 1) & 15) };
            for y in (0..575).step_by(4) {
                for x in (0..800).step_by(4) {
                    let c = st.cell_at(x, y);
                    // one answer per cell (the flipped row quirk aside: compare inside the cell of the pick)
                    if !v.flip {
                        let (x0, y0) = (x - (x + rx).rem_euclid(32), y - (y + ry).rem_euclid(16));
                        assert_eq!(st.cell_at(x0.max(0), y0.max(0)), c, "cell of ({x}, {y})");
                    }
                    if let Some(id) = st.person_at(x, y) {
                        assert_eq!(c, crate::street_ui::Cell::Person, "a person box at ({x}, {y}) marks its cell");
                        assert!(person_class(so::kind(&s.world, id)) || matches!(so::kind(&s.world, id), 0xC..=0xE));
                    }
                    if let (Some(Selection::Place { tx, ty, .. }), crate::street_ui::Cell::Person) = (st.pick(x, y), c) {
                        if tile_kind(&s.world, tx, ty) >= 1 && st.person_at(x, y).is_none() {
                            hidden += 1;
                            let mut o = Orders::new(&art);
                            let r = press(&mut o, &mut s, &st, &art, x, y, false, false, 1000);
                            assert_eq!(r, Click::None, "building pixel in a person's cell at ({x}, {y})");
                        }
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 10_000);
        assert!(hidden > 0, "no building pixel inside a person's cell in {} views", hoods.len().min(6));
    }

    /// The lieutenant keys (Week 25.011): key k cycles the lieutenant (when alive with an order) and his gangsters,
    /// one balloon per press, then starts again; a key past the lieutenant count does nothing.
    #[test]
    fn lieutenant_keys() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        crate::names::init(&g);
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let mut st = Street::new(&g, &s, 800, 575).unwrap();
        let mut o = Orders::new(&art);
        let w = &s.world;
        let lts = w.gang(s.player()).child_list("t1f_a").to_vec();
        assert!(!lts.is_empty());
        if lts.len() < 8 {
            assert_eq!(lt_key(&mut o, &s, &mut st, &art, lts.len(), 0), None);
        }
        for (k, &lt) in lts.iter().enumerate() {
            let crew = w.obj(lt).child_list("type1c").to_vec();
            let lt_in = so::alive(w, lt) && w.obj(lt).data.civilian().is_some_and(|c| c.base.route.is_some());
            let cycle: Vec<ObjId> = lt_in.then_some(lt).into_iter().chain(crew).collect();
            let got: Vec<Option<ObjId>> = (0..cycle.len() * 2).map(|i| lt_key(&mut o, &s, &mut st, &art, k, 100 + i as u64)).collect();
            let want: Vec<Option<ObjId>> = cycle.iter().chain(cycle.iter()).map(|&id| Some(id)).collect();
            assert_eq!(got, want, "key {}", k + 1);
            if let Some(&last) = cycle.last() {
                assert_eq!(o.balloons.list.last().map(|b| b.id), Some(last));
                assert_eq!(o.balloons.until, 100 + (cycle.len() * 2 - 1) as u64 + LIFE_MS);
            }
        }
    }

    /// The street-zoom mod's steps below 1x: the picture is the bigger frame scaled down, and a click still finds
    /// the hood drawn under the pointer (the hit tests go through the same client -> frame map the drawing uses),
    /// so click-to-tile and click-a-hood stay exact at 0.75x, 0.5x and 0.25x.
    #[test]
    fn zoomed_out_clicks_hit_what_is_drawn() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let Some((mut s, mut st, _f, hood, (hx, hy), _target, _)) = scene(&g, &art) else { return };
        let (cw, ch) = (st.view.w, st.view.h);
        st.at = (4, 45);
        let mut f = Frame::new(cw + 8, ch + 49);
        let mut p = (hx + 4, hy + 45);
        let mut now = 1000;
        for q in [3, 2, 1] {
            st.zoom_at(q, &art.rgb, (cw, ch), (p.0 - 4, p.1 - 45), &s);
            st.render(&mut f, &art, &s, 4, 45);
            assert_eq!(st.q(), q);
            assert_eq!(st.client_map().q, q, "the hit tests know the zoom");
            // the client is smaller than the virtual frame by 4 / q: it shows more of the city
            assert!(st.view.w >= (4 * cw) / q, "q {q}: the frame is {} wide", st.view.w);
            let on_him = |x: i32, y: i32| {
                let (cx, cy) = client(&st, x, y);
                st.person_at(cx, cy) == Some(hood)
            };
            let r = 8 * q;
            p = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (p.0 + dx, p.1 + dy))).find(|&(x, y)| on_him(x, y)).unwrap_or_else(|| panic!("q {q}: the hood near {p:?}"));
            let mut o = Orders::new(&art);
            now += 5000;
            assert_eq!(press(&mut o, &mut s, &st, &art, p.0, p.1, false, false, now), Click::Act(Act::Select(hood, true)), "q {q}");
            // and the picture there is not blank (the scaled-down frame was drawn)
            assert_ne!(f.px[(p.1 * f.w + p.0) as usize], art.rgb[usize::from(BORDER)], "q {q}: something is drawn");
        }
    }

    /// Run 81 a (Fan street zoom, the mouse wheel's levels): with the client at (4, 45) on the screen, a click on a
    /// hood of the player at every zoom (each zoom about the point he was clicked at) selects him; his balloon is
    /// drawn at its normal size above him and a click on it opens his popup; a single click on a building shows its
    /// label at the click and a click on the label opens the building window.
    #[test]
    fn zoom_clicks_hit_what_is_drawn() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let Some((mut s, mut st, _f, hood, (hx, hy), _target, _)) = scene(&g, &art) else { return };
        let (cw, ch) = (st.view.w, st.view.h);
        st.at = (4, 45);
        let mut f = Frame::new(cw + 8, ch + 49);
        let border = art.rgb[usize::from(BORDER)];
        let mut p = (hx + 4, hy + 45);
        let mut now = 1000;
        for q in [5, 6, 7, 8, 10, 12, 7, 4] {
            st.zoom_at(q, &art.rgb, (cw, ch), (p.0 - 4, p.1 - 45), &s);
            st.render(&mut f, &art, &s, 4, 45);
            // a screen point near the last one that shows the hood (the zoom kept him there)
            let on_him = |x: i32, y: i32| {
                let (cx, cy) = client(&st, x, y);
                st.person_at(cx, cy) == Some(hood) && st.cell_at(cx, cy) == Cell::Person
            };
            let r = 6 * q;
            p = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (p.0 + dx, p.1 + dy))).find(|&(x, y)| on_him(x, y)).unwrap_or_else(|| panic!("q {q}: the hood near {p:?}"));
            let mut o = Orders::new(&art);
            now += 5000;
            assert_eq!(press(&mut o, &mut s, &st, &art, p.0, p.1, false, false, now), Click::Act(Act::Select(hood, true)), "q {q}");
            st.render(&mut f, &art, &s, 4, 45);
            o.balloons.draw(&mut f, &art, &s, &st, now + 10);
            let b = o.balloons.list[0].clone();
            // its bottom centre 0x28 view pixels (zoomed) above his feet
            let m = st.client_map();
            let (vx, vy) = feet(&s.world, hood).map(|(x, y)| to_view(&st, x, y)).unwrap();
            let (fx, fy) = (4 + m.screen_of(vx, 0), 45 + m.screen_of(vy, 1));
            assert!((b.sx + (b.w >> 1) - fx).abs() <= 1 && (b.sy + b.h - (fy - 0x28 * q / 4)).abs() <= 2, "q {q}: balloon at {},{} {}x{}, feet {fx},{fy}", b.sx, b.sy, b.w, b.h);
            if b.sx >= 4 && b.sy >= 45 {
                assert_eq!(f.px[(b.sy * f.w + b.sx) as usize], border, "q {q}: normal-size balloon");
                assert_eq!(f.px[((b.sy + b.h - 1) * f.w + b.sx + b.w - 1) as usize], border, "q {q}: normal-size balloon");
            }
            let bp = (b.sy.max(45)..b.sy + b.h).flat_map(|y| (b.sx.max(4)..b.sx + b.w).map(move |x| (x, y))).find(|&(x, y)| o.col.hit(x, y).is_none()).expect("balloon point");
            assert_eq!(press(&mut o, &mut s, &st, &art, bp.0, bp.1, false, false, now + 20), Click::Person(hood), "q {q}");
            // a building: its label at the click, then its window
            let mut o = Orders::new(&art);
            let bpix = (60..ch - 20).step_by(9).flat_map(|y| (60..cw - 60).step_by(9).map(move |x| (x + 4, y + 45))).find(|&(x, y)| {
                let (cx, cy) = client(&st, x, y);
                matches!(st.cell_at(cx, cy), Cell::Tile(tx, ty) if tile_kind(&s.world, tx, ty) >= 1)
            });
            let (gx, gy) = bpix.expect("a building drawn");
            let (cx, cy) = client(&st, gx, gy);
            let Cell::Tile(btx, bty) = st.cell_at(cx, cy) else { unreachable!() };
            assert_eq!(press(&mut o, &mut s, &st, &art, gx, gy, false, false, now + 30), Click::Label(btx as i16, bty as i16), "q {q}");
            o.balloons.draw(&mut f, &art, &s, &st, now + 40);
            let l = o.balloons.label.clone().unwrap();
            let (x0, y0, x1, y1) = l.srect;
            assert_eq!((x1 - x0, y1 - y0), (l.w, l.h), "q {q}: normal-size label");
            assert!((x0 + l.w / 2 - gx).abs() <= q && (y1 + 5 - gy).abs() <= q + 2, "q {q}: label {:?} at the click {gx},{gy}", l.srect);
            assert_eq!(press(&mut o, &mut s, &st, &art, x0 + 2, y0 + 2, false, false, now + 50), Click::Building(btx as i16, bty as i16), "q {q}");
        }
    }
}
