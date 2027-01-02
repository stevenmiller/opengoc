// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly newspaper (organiser page 0xB): the text generation of `News_build` 0x596662 from the last-week
//! report (save chunk 18) and the world. Pure functions: the front end draws the result. docs/systems/frontend.md
//! "Newspaper".
//!
//! `Org_news_add` 0x59DE70(kind, text) appends one item to a section list (kind 1 Crimes, 2 Law Enforcement,
//! 3 Political News, 4 Charitable Acts, 5 Business Moves, 6 Deaths); the page builder 0x59E8A0 later joins
//! consecutive items with "\n\n" into pages that fit the article box. The first generator that finds the
//! headline (`+0x3BE8`) empty sets it, its sub-headline (`+0x3BEC`) and the portrait (`+0x3BCC`).
//!
//! Ported here: the location text 0x70A8A0 (**verified**: `news_gold.txt`, tools/newscases.py), the title-case
//! pass 0x596490 (**verified**), the place phrase 0x5955D0, the building phrase 0x5954E0 (tile virtual `+0xFC`
//! 0x526A40), person names (virtuals `+0x70` / `+0x74` / `+0x12C`), the deaths (0x59A510 with the "LOCAL
//! WARLORD DEAD!" headline), the arrests of report kind 9 (0x5983D0 with the crime text 0x595F70 and "GANGLAND BOSS
//! ARRESTED!"), the take-overs of kind 13 (0x59A240) and the constructions of kind 14, the police chief / F.B.I.
//! head of kinds 10 / 11, the F.B.I. raids of kind 8, the donations of kind 12 and the newspaper office filter
//! (blocks of type 7 controlled by another gang hide the events within reach, with the original's x-range bug
//! GE1), the default headline 0x59D4A0, the paper's name 0x59E330, the crime reports 0x598140 (bomb / fire /
//! killing from the police and F.B.I. event lists), the court cases 0x5987A0 (chunk 16, run 34 N) and the appeals
//! for funds (type 0x18 objects). Elections, world-state headlines, F.B.I. crackdown and the mayor-slams-the-mob front page:
//! [`headlines`].

pub mod headlines;

use crate::map::Map;
use crate::world::{Class, ObjData, ObjId, Ref, World};
use formats::save::report::EntryData;

use formats::tables::exe_news::News;

/// The install's strings (read once; plain fallbacks without an install).
fn exe() -> &'static formats::tables::exe::ExeTexts {
    formats::tables::exe::ExeTexts::install()
}

/// A fixed-size list of the install's strings that reads like an array (`LIST[i]`, `LIST.iter()`): the text comes
/// from the exe on first use ([`formats::tables::exe_news`]), never from this source.
pub struct NewsList<const N: usize> {
    ids: [News; N],
    cell: std::sync::OnceLock<[&'static str; N]>,
}

impl<const N: usize> NewsList<N> {
    pub(crate) const fn new(ids: [News; N]) -> Self {
        NewsList { ids, cell: std::sync::OnceLock::new() }
    }
}

impl<const N: usize> std::ops::Deref for NewsList<N> {
    type Target = [&'static str; N];
    fn deref(&self) -> &[&'static str; N] {
        self.cell.get_or_init(|| std::array::from_fn(|i| exe().news(self.ids[i])))
    }
}

/// Section buttons in zone order (0x65..0x6A) and the `Org_news_add` kind each shows (0x59E6E0).
pub const BUTTON_KINDS: [u8; 6] = [5, 2, 1, 4, 6, 3];
/// Section names in button order (tooltips 434–439).
pub static SECTION_NAMES: NewsList<6> = NewsList::new([News::SecBusiness, News::SecLaw, News::SecCrimes, News::SecCharity, News::SecDeaths, News::SecPolitics]);

/// The portrait next to the headline (`+0x3BCC`, built by 0x53F4E0).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum Portrait {
    /// A living person of the world.
    Person(ObjId),
    /// A dead person rebuilt from the report entry (0x5A30A0 copies the record into a new actor): `type_id`
    /// = record `+8`, face bits 0–14 of `+0x24` = record `+0xC` (bit 15, the nickname flag, is not copied), sex and
    /// name group from record `+0`, `+1`; the actor id `+0x40` = record `+0x10` (the dead person's game id, set by
    /// 0x43AB60; not saved: the constructor 0x5A48F0's 0 after a load), the victims page puts the list index there.
    Dead { type_id: u8, face_bits: u32, sex: u8, group: u8, id: u32 },
}

/// The newspaper of one week.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Newspaper {
    /// Items per `Org_news_add` kind − 1 (see [`BUTTON_KINDS`]).
    pub sections: [Vec<String>; 6],
    /// Headline `+0x3BE8` and sub-headline `+0x3BEC`.
    pub headline: Option<String>,
    pub subheadline: Option<String>,
    pub portrait: Option<Portrait>,
    /// The hate-victims banner (0x59D310, more than 7 deaths and no headline yet): the first eight dead of the report
    /// as portraits (`+0x3BF4` actors with ids 0..7, portraits `+0x3C14`) in place of the headline portrait.
    pub victims: Vec<Portrait>,
    /// The paper's name (0x59E330): an index into [`PAPER_NAMES`] (`+0x3BC4`).
    pub title: u8,
    /// Milestone bits newly reached per gang (0x59BE10 / 0x59C1B0 / 0x59C6B0 / 0x59CB10), which the original ORs
    /// into gang `+0x4EC` while building the paper ([`headlines::apply_milestones`]).
    pub milestones: [u32; 4],
}

pub static PAPER_NAMES: NewsList<4> = NewsList::new([News::Paper0, News::Paper1, News::Paper2, News::Paper3]);

impl Newspaper {
    fn add(&mut self, kind: u8, text: String) {
        self.sections[usize::from(kind - 1)].push(text);
    }
    /// The items of section button `k` (0..6).
    pub fn button(&self, k: usize) -> &[String] {
        &self.sections[usize::from(BUTTON_KINDS[k] - 1)]
    }
    fn set_headline(&mut self, head: String, sub: Option<String>, portrait: Option<Portrait>) {
        self.headline = Some(head);
        self.subheadline = sub;
        self.portrait = portrait;
    }
}

// ---------------------------------------------------------------- text helpers

fn is_upper(b: u8) -> bool {
    b.is_ascii_uppercase() || (0xC0..=0xD6).contains(&b) || (0xD8..=0xDE).contains(&b)
}

/// 0x596490: words in capitals become capitalised ("THE BANK" → "The Bank"). An upper-case letter is lowered
/// unless it follows a space, '.', ',' or '-' (or is the first letter of a text whose first two letters are both
/// capitals); after a kept capital the next ones are lowered. **Verified** (`news_gold.txt`).
pub fn title_case(s: &mut [u8]) {
    let mut lower_next = !(s.len() > 1 && is_upper(s[0]) && is_upper(s[1]));
    for c in s.iter_mut() {
        if is_upper(*c) {
            if lower_next {
                *c += 0x20;
            } else {
                lower_next = true;
            }
        } else if matches!(*c, b' ' | b'.' | b',' | b'-') {
            lower_next = false;
        }
    }
}

/// The upper-case loop of the headline code (a–z, 0xE0–0xF6, 0xF8–0xFE minus 0x20).
pub fn upper(s: &mut [u8]) {
    for c in s.iter_mut() {
        if c.is_ascii_lowercase() || (0xE0..0xF7).contains(c) || (0xF8..0xFF).contains(c) {
            *c -= 0x20;
        }
    }
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// A C string of a saved record (its bytes up to the first NUL: the save's `Str8` strings keep the terminator, which
/// `wsprintfA` / `strcpy` stop at).
fn cstr(b: &[u8]) -> String {
    latin1(b.split(|&c| c == 0).next().unwrap_or(&[]))
}

/// The economics record of the building at tile (x, y) as the tile virtuals `+0xF8` (0x5268E0: its name, record
/// `+0x00`) and `+0xFC` (0x526A40: its phrases, `+0x20 + 4 form` / illegal `+0x70 + 4 form`) choose it by the tile's
/// kind (vt `+0x20`): kind 1 / 6 / 10 / 9 the group firsts `+0x9C4` / `+0x9C8` / `+0x9CC` / `+0x9D8`, kind 3 its
/// business type (vt `+0x12C`, byte `+0x44`), kind 7 `+0x9D0` + the charity type `+0x44`, kind 8 `+0x9D4` + its
/// sub-type `+0x44`, kind 2 the illegal record of its type `+0x54`; other kinds "Unknown". A linked part of a kind-3 / 9
/// building (vtable 0x781260) forwards both virtuals to its anchor `+0x6C` (0x6B7AF0 / 0x6B7B00).
fn econ_strings(w: &World, x: i32, y: i32) -> Option<(&str, &[String; 5])> {
    use formats::save::city::TileBody as B;
    let (bi, k) = crate::building_window::tile_index(w, i16::try_from(x).ok()?, i16::try_from(y).ok()?)?;
    let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
    let t = w.game.city.blocks.get(bi)?.tiles.get(k)?;
    let e = &w.game.economy;
    let tables = &w.tables;
    let legal = |idx: usize| tables.economics.businesses.get(idx).map(|b| (b.name.as_str(), &b.phrases));
    let first = |slot: usize| e.group_first[slot] as usize;
    match (t.kind, &t.body) {
        (3, B::Kind3 { k3, .. }) => legal(usize::from(k3.b_44)),
        (9, _) => legal(first(7)),
        (10, _) => legal(first(4)),
        (6, _) => legal(first(3)),
        (7, B::Kind7 { v_44, .. }) => legal(first(5) + v_44[0] as usize),
        (8, B::Kind8 { b_44, .. }) => legal(first(6) + usize::from(*b_44)),
        (2, B::Kind2 { k2, .. }) => tables.illegal_economics.get(usize::from(k2.b_54)).map(|b| (b.name.as_str(), &b.phrases)),
        (1, _) => legal(first(2)),
        _ => None,
    }
}

/// Tile virtual `+0xFC` (`Tile_phrase` 0x526A40, `form` 0..4: "a bar", "The bar", "at the bar", "of the bar", "on the
/// bar") of the building at (x, y) ([`econ_strings`]); "Unknown" for other tiles.
pub fn tile_phrase(w: &World, x: i32, y: i32, form: usize) -> String {
    econ_strings(w, x, y).and_then(|(_, p)| p.get(form).cloned()).unwrap_or_else(|| "Unknown".into())
}

/// Tile virtual `+0xF8` (0x5268E0): the name of the building's economics record ([`econ_strings`]); "Unknown" else.
pub fn tile_name(w: &World, x: i32, y: i32) -> String {
    econ_strings(w, x, y).map_or_else(|| "Unknown".into(), |(n, _)| n.to_string())
}

/// `0x668350`(x, y) (game list `+0x25EC`): the news text record of the building at (x, y), made by
/// `Building_remove_destroyed` 0x557AF0 for every tile it clears, before the tile is replaced: key `x << 16 | y`, the
/// name (vt `+0xF8`) and the five phrases (vt `+0xFC`(0..4)); a record with the same key is replaced and the new one
/// goes to the end of the list. The newspaper keeps describing the building by it ([`Ctx::building_phrase`]); the
/// week processing keeps only the records at crime events (`Week_prune_event_texts` 0x6686C0).
pub fn add_text_record(w: &mut World, x: i32, y: i32) {
    use formats::save::objects::{chunks::Str8, chunks::TextRecord, Fixed};
    // the saved strings keep their NUL, as the original writes them (run 49 d3: all 18 / 24 text strings of the
    // shipped Week 25.011 / 26.012 end in 0, none empty); save_out writes them as they are
    let s = |t: String| Str8(t.chars().map(|c| c as u8).chain(std::iter::once(0)).collect());
    let texts = [tile_name(w, x, y), tile_phrase(w, x, y, 0), tile_phrase(w, x, y, 1), tile_phrase(w, x, y, 2), tile_phrase(w, x, y, 3), tile_phrase(w, x, y, 4)];
    let key = ((x as u32) << 16) | (y as u32 & 0xFFFF);
    w.values.texts.retain(|t| t.f_0 != key);
    w.values.texts.push(TextRecord { texts: Fixed(texts.into_iter().map(s).collect()), f_0: key });
}

/// The inputs of the location text 0x70A8A0.
pub struct LocInput<'a> {
    pub blocks_w: i32,
    pub blocks_h: i32,
    /// Block type `+0x64`, row by row.
    pub block_kinds: &'a [u32],
    /// Game `+0x14E8` (horizontal streets, `blocks_h + 1`) and `+0x156C` (vertical, `blocks_w + 1`).
    pub horizontal: &'a [Vec<u8>],
    pub vertical: &'a [Vec<u8>],
    /// Game `+0x430 + 0x44 i`: block rows of the horizontal tram avenues.
    pub tram_rows: [i32; crate::vehicle_route::MAX_AVENUES],
}

impl<'a> LocInput<'a> {
    pub fn of(w: &'a World, block_kinds: &'a [u32]) -> LocInput<'a> {
        let c = &w.game.city;
        LocInput {
            blocks_w: c.blocks_w as i32,
            blocks_h: c.blocks_h as i32,
            block_kinds,
            horizontal: &w.game.street_names.horizontal,
            vertical: &w.game.street_names.vertical,
            tram_rows: crate::vehicle_route::avenue_table(&c.per_player, &c.avenues_more, 1),
        }
    }
}

/// The river, the railroad and the four parks the location text names (from the install, see [`NewsList`]).
fn river() -> &'static str {
    exe().news(News::River)
}
fn railroad() -> &'static str {
    exe().news(News::Railroad)
}
fn park(q: usize) -> &'static str {
    exe().news([News::ParkNw, News::ParkNe, News::ParkSw, News::ParkSe][q])
}

/// What the "between" phrase of [`location`] ends with: nothing, the river or the railroad.
#[derive(Clone, Copy)]
enum Tail {
    None,
    River,
    Railroad,
}

/// 0x70A8A0 (fastcall x, y, buffer, size ≥ 200): where tile (x, y) is, from the block type and the street names
/// ("On ELM ST between 1ST AVE & 2ND AVE", "the BROOKLYN river crossing …", "In LINCOLN park between …").
/// `None` = the original's NULL (a missing street name). The four corner tiles' kind test of the park text
/// (== 0x29, never true for tile kinds) chooses between two identical formats. **Verified** (`news_gold.txt`).
///
/// The name slots are one run of game pointers (the game constructor zeroes 33 + 41 + 6 of them): `+0x14E8`
/// horizontal (33 slots), `+0x156C` vertical (41 slots), then `+0x1610..+0x161C` (slots 0x584..0x587) and `+0x1620`
/// / `+0x1624` (0x588 / 0x589), which 0x70A8A0 itself points at its local "LINCOLN" .. "GRANT", "PACIFIC" and
/// "BROOKLYN" buffers on every call. The plain city block (the default case) only NULL-tests `hn(by + 1)` /
/// `vn(bx + 1)` after `by` / `bx` moved to the far street, so on the last block row / column it reads
/// `hn(blocks_h + 1)` / `vn(blocks_w + 1)`; every save (549 files: all 40 × 32 blocks, 33 / 41 names) has plain
/// blocks there, where `hn(33)` = the first vertical name and `vn(41)` = the park buffer: both not NULL, so the
/// text is made (emulator, 40 × 32 map with the real slot layout: "On H32 ST between V39 AVE & V40 AVE",
/// "On the corner of V40 AVE & H0 ST", run 50 d3; the names read past the end are only tested, never printed).
pub fn location(m: &LocInput, x: i32, y: i32) -> Option<String> {
    let x = if x < 0 { 0 } else if x >= m.blocks_w * 5 { m.blocks_w * 5 - 1 } else { x };
    let y = if y < 0 { 0 } else if y >= m.blocks_h * 5 { m.blocks_h * 5 - 1 } else { y };
    let (mut bx, rx, mut by, ry) = (x / 5, x % 5, y / 5, y % 5);
    let kind = *m.block_kinds.get((by * m.blocks_w + bx) as usize)?;
    // the slot run's layout: 33 horizontal + 41 vertical for the exe's fixed 40 × 32 (any Legacy city, and the
    // past-the-end quirk above reads across it); a Fan large city has `blocks_h + 1` + `blocks_w + 1` (run 81 c)
    let rule = crate::map_size::MapSize::new(m.blocks_w.max(0) as u32, m.blocks_h.max(0) as u32).rule_size();
    let (nh, nv) = (rule.blocks_h as usize + 1, rule.blocks_w as usize + 1);
    // slot i of the run at +0x14E8 (None = a zeroed slot)
    let slot = |i: i32| -> Option<String> {
        let i = usize::try_from(i).ok()?;
        if i < nh {
            return m.horizontal.get(i).map(|s| latin1(s));
        }
        if i < nh + nv {
            return m.vertical.get(i - nh).map(|s| latin1(s));
        }
        match i - nh - nv {
            k @ 0..=3 => Some(park(k).to_string()),
            4 => Some(railroad().to_string()),
            5 => Some(river().to_string()),
            _ => None,
        }
    };
    let hn = |i: i32| slot(i);
    let vn = |i: i32| if i < 0 { None } else { slot(i + nh as i32) };
    let (r, rr) = (river(), railroad());
    let e = exe();
    let crossing = |s: String| e.fmt(News::LocRiverCrossing, &[r, &s]);
    let between4 = |bx: i32, by: i32| -> Option<String> { Some(e.fmt(News::LocRiverBetween4, &[r, &hn(by)?, &vn(bx)?, &hn(by + 1)?, &vn(bx + 1)?])) };
    let between = |tail: Tail, a: String, b: String, c: String| match tail {
        Tail::None => e.fmt(News::LocOnBetween, &[&a, &b, &c]),
        Tail::River => e.fmt(News::LocBetweenRiver, &[&a, &b, &c, r]),
        Tail::Railroad => e.fmt(News::LocBetweenRail, &[&a, &b, &c, rr]),
    };
    let on_h_between_v = |bx: i32, by: i32, tail: Tail| -> Option<String> { Some(between(tail, hn(by)?, vn(bx)?, vn(bx + 1)?)) };
    let on_v_between_h = |v: String, by: i32, tail: Tail| -> Option<String> { Some(between(tail, v, hn(by)?, hn(by + 1)?)) };
    let on_amp_river = |a: String, b: String| e.fmt(News::LocOnAmpRiver, &[&a, &b, r]);
    let corner_river = |a: String, b: String| e.fmt(News::LocCornerRiver, &[&a, &b, r]);
    Some(match kind {
        0x13 => {
            if ry != 0 && ry != 4 {
                return Some(e.fmt(News::LocRiverBetween2, &[r, &hn(by)?, &hn(by + 1)?]));
            }
            if ry == 4 {
                by += 1;
            }
            if rx != 0 && rx != 4 {
                return on_h_between_v(bx, by, Tail::River);
            }
            if rx == 4 {
                bx += 1;
            }
            on_amp_river(hn(by)?, vn(bx)?)
        }
        0x14 => {
            if ry != 0 && ry != 4 {
                if rx != 0 && rx != 4 {
                    return Some(e.fmt(News::LocRiverBetween2, &[r, &vn(bx)?, &vn(bx + 1)?]));
                }
                if rx == 4 {
                    bx += 1;
                }
                return Some(crossing(vn(bx)?));
            }
            if ry == 4 {
                by += 1;
            }
            if rx != 0 && rx != 4 {
                return on_h_between_v(bx, by, Tail::River);
            }
            if rx == 4 {
                bx += 1;
            }
            on_amp_river(hn(by)?, vn(bx)?)
        }
        0x15 | 0x16 => {
            // 0x15: corner at (0, 4) / (4, 0); 0x16: at (0, 0) / (4, 4).
            let (c0, c1) = if kind == 0x15 { ((0, 4), (4, 0)) } else { ((0, 0), (4, 4)) };
            if (rx, ry) == c0 || (rx, ry) == c1 {
                let (bx, by) = (bx + i32::from(rx == 4), by + i32::from(ry == 4));
                return Some(corner_river(vn(bx)?, hn(by)?));
            }
            // The other two corners fall through to "On V & H by the river".
            let other = if kind == 0x15 { (rx == 0 && ry == 0) || (rx == 4 && ry == 4) } else { (rx == 0 && ry == 4) || (rx == 4 && ry == 0) };
            if !other {
                if rx != 4 {
                    if ry == 0 {
                        return on_h_between_v(bx, by, Tail::River);
                    }
                    if rx == 0 {
                        return Some(crossing(vn(bx)?));
                    }
                    if ry != 4 {
                        return between4(bx, by);
                    }
                    return Some(crossing(hn(by + 1)?));
                }
                return on_v_between_h(vn(bx + 1)?, by, Tail::River);
            }
            let (bx, by) = (bx + i32::from(rx == 4), by + i32::from(ry == 4));
            on_amp_river(vn(bx)?, hn(by)?)
        }
        0x17 | 0x18 => {
            let anti = (rx == 0 && ry == 4) || (rx == 4 && ry == 0);
            let diag = (rx == 0 && ry == 0) || (rx == 4 && ry == 4);
            let (corner, on) = if kind == 0x17 { (anti, diag) } else { (diag, anti) };
            if corner || on {
                let (bx, by) = (bx + i32::from(rx == 4), by + i32::from(ry == 4));
                return Some(if corner { corner_river(vn(bx)?, hn(by)?) } else { on_amp_river(vn(bx)?, hn(by)?) });
            }
            if rx == 0 {
                return on_v_between_h(vn(bx)?, by, Tail::River);
            }
            // 0x17: the bottom row (ry == 4) → On H(by+1); 0x18: the top row (ry == 0) → On H(by).
            let edge = if kind == 0x17 { 4 } else { 0 };
            if ry == edge {
                let row = if kind == 0x17 { by + 1 } else { by };
                return Some(e.fmt(News::LocBetweenRiver, &[&hn(row)?, &vn(bx)?, &vn(bx + 1)?, r]));
            }
            if rx == 4 {
                return Some(crossing(vn(bx + 1)?));
            }
            let far = if kind == 0x17 { 0 } else { 4 };
            if ry != far {
                return between4(bx, by);
            }
            crossing(hn(if kind == 0x17 { by } else { by + 1 })?)
        }
        0x19..=0x21 | 0x3E..=0x43 => {
            let q = if bx > m.blocks_w >> 1 {
                if by > m.blocks_h >> 1 {
                    3
                } else {
                    1
                }
            } else if by > m.blocks_h >> 1 {
                2
            } else {
                0
            };
            e.fmt(News::LocPark, &[park(q), &hn(by)?, &vn(bx)?, &hn(by + 1)?, &vn(bx + 1)?])
        }
        0x22 => {
            if rx != 0 && rx != 4 {
                return on_h_between_v(bx, by, Tail::None);
            }
            if rx == 4 {
                bx += 1;
            }
            e.fmt(News::LocOnBy, &[&hn(by)?, &vn(bx)?])
        }
        0x23 => {
            if m.tram_rows.contains(&by) {
                return Some(e.fmt(News::LocJunction, &[&vn(bx)?, &hn(by)?]));
            }
            if ry != 0 && ry != 4 {
                return on_v_between_h(vn(bx)?, by, Tail::None);
            }
            if ry == 4 {
                by += 1;
            }
            e.fmt(News::LocOnBy, &[&vn(bx)?, &hn(by)?])
        }
        0x25 => {
            if ry != 0 && ry != 4 {
                return Some(e.fmt(News::LocBridge, &[&vn(bx)?]));
            }
            if ry == 4 {
                by += 1;
            }
            e.fmt(News::LocBridgeBy, &[&vn(bx)?, &hn(by)?])
        }
        0x27 => {
            if rx != 0 && rx != 4 {
                if ry != 0 && ry != 4 {
                    return Some(e.fmt(News::LocRailBetween, &[rr, &hn(by)?, &hn(by + 1)?]));
                }
                if ry == 4 {
                    by += 1;
                }
                return Some(e.fmt(News::LocRailThrough, &[rr, &hn(by)?]));
            }
            if rx == 4 {
                bx += 1;
            }
            if ry != 0 && ry != 4 {
                return on_v_between_h(vn(bx)?, by, Tail::Railroad);
            }
            if ry == 4 {
                by += 1;
            }
            e.fmt(News::LocJunctionRail, &[&vn(bx)?, &hn(by)?, rr])
        }
        0x28 => {
            if ry != 0 && ry != 4 {
                return Some(e.fmt(News::LocRailBridge, &[rr]));
            }
            if ry == 4 {
                by += 1;
            }
            e.fmt(News::LocRailBridgeBy, &[rr, &hn(by)?])
        }
        _ => {
            if rx >= 3 {
                bx += 1;
            }
            if ry >= 3 {
                by += 1;
            }
            let (v, h) = (vn(bx)?, hn(by)?);
            if rx == 2 {
                let h1 = hn(by + 1)?;
                if ry == 2 {
                    return Some(e.fmt(News::LocCenter, &[&v, &h, &vn(bx + 1)?, &h1]));
                }
                return Some(e.fmt(News::LocOnBetween, &[&h, &v, &vn(bx + 1)?]));
            }
            let v1 = vn(bx + 1)?;
            if ry == 2 {
                return Some(e.fmt(News::LocOnBetween, &[&v, &h, &hn(by + 1)?]));
            }
            let _ = v1;
            e.fmt(News::LocOnCorner, &[&v, &h])
        }
    })
}

// ---------------------------------------------------------------- world context

/// What the generators read from the world.
pub struct Ctx<'a> {
    pub w: &'a World,
    /// Run 82 t: shared ([`World::place_map_shared`]), read only.
    pub map: std::sync::Arc<Map>,
    pub block_kinds: Vec<u32>,
    pub names: Option<&'a formats::names::Names>,
    /// The local player's gang index (game `+0x505`).
    pub player: u8,
}

impl<'a> Ctx<'a> {
    pub fn new(w: &'a World, names: Option<&'a formats::names::Names>) -> Ctx<'a> {
        Ctx {
            w,
            map: w.place_map_shared(),
            block_kinds: w.game.city.blocks.iter().map(|b| b.v_64).collect(),
            names,
            player: w.values.g_505,
        }
    }

    fn loc(&self) -> LocInput<'_> {
        LocInput::of(self.w, &self.block_kinds)
    }

    /// The save tile at (x, y) and its (block, file index) key of `World::tile_links`.
    fn save_tile(&self, x: i32, y: i32) -> Option<(&formats::save::city::Tile, (u32, u8))> {
        let c = &self.w.game.city;
        let bw = c.blocks_w as i32;
        if x < 0 || y < 0 || x >= bw * 5 || y >= c.blocks_h as i32 * 5 {
            return None;
        }
        let bi = ((y / 5) * bw + x / 5) as u32;
        let k = ((y % 5) * 5 + x % 5) as u8;
        Some((c.blocks.get(bi as usize)?.tiles.get(usize::from(k))?, (bi, k)))
    }

    /// The illegal-business redirect of 0x5955D0 / 0x5954E0: a kind-2 tile the player's gang does not know
    /// (virtual `+0x90` = tile `+0x28` bit `gang`) is described by its main tile `+0x56 / +0x58`.
    fn redirect(&self, x: i32, y: i32) -> (i32, i32) {
        match self.map.tile(x, y) {
            Some(t) if t.kind == 2 && (u32::from(t.flags28) & (1u32 << (self.player & 31)) & 0xF) == 0 => (i32::from(t.main.0), i32::from(t.main.1)),
            _ => (x, y),
        }
    }

    /// 0x5955D0: "at the corner of …" / "on Elm St between …": the location text title-cased, "the " → "at the ".
    /// A NULL location would leave the static buffer as it was (empty here); unreachable: [`location`] gives a text
    /// for every tile of every save (549 files, all 40 × 32 blocks with 33 / 41 names; run 50 d3 probe).
    pub fn place(&self, x: i32, y: i32) -> String {
        let (x, y) = self.redirect(x, y);
        let mut b = location(&self.loc(), x, y).map(|s| s.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap_or_default();
        title_case(&mut b);
        if b.starts_with(b"the ") {
            let mut o = b"at the ".to_vec();
            o.extend_from_slice(&b[4..]);
            b = o;
        }
        latin1(&b)
    }

    /// 0x5954E0(pos, form): the building's phrase (economics / illegal economics records `+0x20 + 4 form`: 0 "a
    /// bar", 1 "The bar", 2 "At the bar", 3 "Of the bar", 4 "On the bar"), or the text record of game list
    /// `+0x25EC` keyed `x << 16 | y` (0x668A30, its string `form + 1`).
    pub fn building_phrase(&self, x: i32, y: i32, form: usize) -> String {
        let (x, y) = self.redirect(x, y);
        let key = ((x as u32) << 16) | (y as u32 & 0xFFFF);
        // 0x668A30 returns the record's string pointer (never NULL for a record with the key, so an empty string
        // prints as ""); the save keeps each string with its NUL (run 34 H: "at the Saddlers\0, on ..." before).
        if let Some(t) = self.w.values.texts.iter().find(|t| t.f_0 == key) {
            if let Some(s) = t.texts.0.get(form + 1) {
                return cstr(&s.0);
            }
        }
        self.tile_phrase(x, y, form)
    }

    /// Tile virtual `+0xFC` (0x526A40): the phrase of the tile's economics record ([`tile_phrase`]).
    pub fn tile_phrase(&self, x: i32, y: i32, form: usize) -> String {
        tile_phrase(self.w, x, y, form)
    }

    /// `Name_get` 0x58DEC0.
    fn name_get(&self, index: u8, group: u8, which: u8, sex: u8) -> String {
        let Some(n) = self.names else { return "?".into() };
        let s = match which {
            1 => n.groups.get(usize::from(group)).and_then(|g| g.lists.get(usize::from(sex.min(1)))).and_then(|l| l.get(usize::from(index))),
            2 => n.groups.get(usize::from(group)).and_then(|g| g.lists[2].get(usize::from(index))),
            _ => n.nicknames.get(usize::from(index)),
        };
        s.cloned().unwrap_or_else(|| "?".into())
    }

    /// A person's name as the generators print it: "%s %s" (first, surname: virtuals `+0x70` / `+0x74`), and for
    /// types 0x1A..0x1F "%s `%s' %s" with the nickname (virtual `+0x12C`). A gang boss (0x1E) uses its own three
    /// strings `+0x7F4` / `+0x810` / `+0x802`. The virtuals' bodies are not read; the names they give are covered
    /// by `run34_newspaper` (every shipped save's paper equals the emulated `News_build` line for line).
    pub fn person_name(&self, id: ObjId) -> String {
        let o = self.w.obj(id);
        if let ObjData::Gang(g) = &o.data {
            let s = |b: &[u8]| latin1(b.split(|&c| c == 0).next().unwrap_or(&[]));
            return exe().fmt(News::NameNick, &[&s(&g.first_name), &s(&g.nick_name), &s(&g.second_name)]);
        }
        let Some(a) = o.data.actor() else { return "?".into() };
        let (sex, group) = crate::new_game::sex_and_group(self.w.layout, a).unwrap_or((0, 0));
        let first = self.name_get(a.face, group, 1, sex);
        let last = self.name_get(a.face_part, group, 2, sex);
        match o.data.hood_base() {
            Some(hb) => exe().fmt(News::NameNick, &[&first, &self.name_get(hb.nickname, group, 3, sex), &last]),
            None => format!("{first} {last}"),
        }
    }

    fn gang_boss(&self, g: u8) -> Option<ObjId> {
        self.w.gangs.get(usize::from(g)).map(|s| s.boss)
    }

    /// The gang (index) of the controller of a building tile (`+0x2C`, virtual `+0xA8`): a gang boss is its own
    /// gang, lieutenants / hoods (0x1C, 0x1D, 0x1F) their gang `+0x74`; others `None`.
    fn controller_gang(&self, x: i32, y: i32) -> Option<ObjId> {
        let (_, key) = self.save_tile(x, y)?;
        let link = self.w.tile_links.find(key.0 as usize, usize::from(key.1))?;
        let Ref::To(c) = link.f_2c else { return None };
        match self.w.obj(c).class {
            Class::Gang => Some(c),
            Class::T1C | Class::Hood | Class::T1F => crate::actions::gang_of(self.w, c),
            _ => None,
        }
    }

    /// The gang controlling a newspaper office's centre tile. The centre of an office is a linked part (kind 3 with a
    /// link), whose own controller slot stays empty: like the tile's virtual controller query in the original, a linked
    /// part answers with its anchor's controller ([`crate::tile_sale::virtual_tile`]). Emulated original, bot game 102
    /// after six weeks: two offices taken over by gangs 2 and 3 (controllers on the anchors, the centres empty) hid
    /// that week's take-overs from the other gangs (building knowledge bits 4 and 8); reading the centre's own slot,
    /// the port found no office held and told every gang (15).
    fn office_gang(&self, x: i32, y: i32) -> Option<ObjId> {
        let (_, key) = self.save_tile(x, y)?;
        let (bi, k) = crate::tile_sale::virtual_tile(self.w, key.0 as usize, usize::from(key.1));
        let link = self.w.tile_links.find(bi, k)?;
        let Ref::To(c) = link.f_2c else { return None };
        match self.w.obj(c).class {
            Class::Gang => Some(c),
            Class::T1C | Class::Hood | Class::T1F => crate::actions::gang_of(self.w, c),
            _ => None,
        }
    }

    /// The newspaper offices (blocks of type 7) with the gang controlling their centre tile ([`Self::office_gang`]).
    fn offices(&self) -> Vec<(i32, i32, Option<ObjId>)> {
        let bw = self.w.game.city.blocks_w as i32;
        self.block_kinds
            .iter()
            .enumerate()
            .filter(|(_, &k)| k == 7)
            .map(|(i, _)| {
                let (bx, by) = (i as i32 % bw, i as i32 / bw);
                (bx, by, self.office_gang(bx * 5 + 2, by * 5 + 2))
            })
            .collect()
    }

    /// The block grid of News_build's office filter: around each office whose controller is a gang other than
    /// `gang` (`None` = the comparisons with the player's gang object), blocks with rows `by − 5 ..= by + 5` and
    /// columns **0** ..= `bx + 5` are marked (bug GE1: the column range starts at 0, not `bx − 5`).
    fn censored(&self, except: Option<ObjId>, fix_ge1: bool) -> Vec<bool> {
        let (bw, bh) = (self.w.game.city.blocks_w as i32, self.w.game.city.blocks_h as i32);
        let mut grid = vec![false; (bw * bh).max(0) as usize];
        for (bx, by, g) in self.offices() {
            let Some(g) = g else { continue };
            if Some(g) == except {
                continue;
            }
            for y in by - 5..=by + 5 {
                for x in if fix_ge1 { bx - 5 } else { 0 }..=bx + 5 {
                    if x >= 0 && y >= 0 && x < bw && y < bh {
                        grid[(y * bw + x) as usize] = true;
                    }
                }
            }
        }
        grid
    }
}

// ---------------------------------------------------------------- generators

/// 0x59A510 / 0x59A53B: one death (report kind 6 at tile (d, e)).
fn death(ctx: &Ctx, n: &mut Newspaper, e: &EntryData) {
    let EntryData::Kind6 { b0, b1, bits_c, d, e: ey, strings, .. } = e else { return };
    let (x, y) = (i32::from(*d), i32::from(*ey));
    let (sex, boss) = (b0[0] & 0x7F, b0[1] != 0);
    let (group, first, last, cause, nick) = (b1[0], b1[1], b1[2], b1[3], b1[4]);
    let nick_flag = bits_c[5] != 0;
    let txt = |b: &Vec<u8>| latin1(b.split(|&c| c == 0).next().unwrap_or(&[]));
    let name = if !nick_flag {
        format!("{} {}", ctx.name_get(first, group, 1, sex), ctx.name_get(last, group, 2, sex))
    } else if !boss {
        exe().fmt(News::NameNick, &[&ctx.name_get(first, group, 1, sex), &ctx.name_get(nick, group, 3, sex), &ctx.name_get(last, group, 2, sex)])
    } else {
        strings.as_ref().map(|s| exe().fmt(News::NameNick, &[&txt(&s[0]), &txt(&s[1]), &txt(&s[2])])).unwrap_or_else(|| "?".into())
    };
    let kind = ctx.map.tile(x, y).map_or(0, |t| t.kind);
    let in_building = (1..=10).contains(&kind);
    if nick_flag && boss && n.headline.is_none() {
        let mut up: Vec<u8> = name.chars().map(|c| c as u8).collect();
        upper(&mut up);
        let mut street = ctx.w.game.street_names.horizontal.get((y / 5) as usize).cloned().unwrap_or_default();
        title_case(&mut street);
        upper(&mut street);
        let (up, street) = (latin1(&up), latin1(&street));
        let sub = if !in_building {
            Some(exe().fmt(News::WarlordStreet, &[&up, &street]))
        } else {
            match cause {
                0 => Some(exe().fmt(News::WarlordExplosion, &[&up, &street])),
                1 => Some(exe().fmt(News::WarlordFire, &[&up, &street])),
                2 => Some(exe().fmt(News::WarlordGunfight, &[&up, &street])),
                _ => None,
            }
        };
        n.set_headline(exe().news(News::WarlordHead).into(), sub, dead_portrait(e, None));
    }
    let line = if !in_building {
        exe().fmt(News::DeathIncident, &[&name, &ctx.place(x, y)])
    } else {
        let (b, p) = (ctx.building_phrase(x, y, 2), ctx.place(x, y));
        match cause {
            0 => exe().fmt(News::DeathExplosion, &[&name, &b, &p]),
            1 => exe().fmt(News::DeathFire, &[&name, &b, &p]),
            2 => exe().fmt(News::DeathIncidentAt, &[&name, &b, &p]),
            _ => return,
        }
    };
    n.add(6, line);
}

/// 0x5952B0: what the crime reports call a victim (by type `+0x0A`; gang members only when the player's gang
/// knows them, `HoodBase_marked_for_gang` 0x461600 = `+0x84` bit `8 + gang`, else "Man" / "Woman" by `+0x28` bit 0).
fn role(ctx: &Ctx, id: ObjId) -> &'static str {
    exe().news(role_id(ctx, id))
}

fn role_id(ctx: &Ctx, id: ObjId) -> News {
    let o = ctx.w.obj(id);
    let woman = o.data.actor().and_then(|a| crate::new_game::sex_and_group(ctx.w.layout, a)).is_some_and(|(s, _)| s == 1);
    let known = o.data.hood_base().is_some_and(|h| h.flags & (0x100 << (ctx.player & 3)) != 0)
        || (ctx.player >= 4 && crate::gang_bits::hood_knows(ctx.w, id, ctx.player as usize));
    match o.class.type_id() {
        Some(0x11 | 0x12) => News::RolePolice,
        Some(0x13 | 0x14) => News::RoleFbi,
        Some(0x15) => News::RoleJudge,
        Some(0x16) => News::RoleAttorney,
        Some(0x17) => {
            if woman {
                News::RoleBusinessWoman
            } else {
                News::RoleBusinessMan
            }
        }
        Some(0x18) => News::RolePriest,
        Some(0x19) => News::RoleReporter,
        Some(0x1A) if known => News::RoleAccountant,
        Some(0x1B) if known => News::RoleLawyer,
        Some(0x1C | 0x1D | 0x1F) if known => News::RoleGangster,
        Some(0x1E) => News::RoleGangLeader,
        Some(0x20) => News::RoleMayor,
        Some(0x21) => News::RolePoliceChief,
        Some(0x22) => News::RoleFbiDirector,
        Some(0x23) => News::RoleEditor,
        Some(0x24) => News::RoleInformant,
        _ => {
            if woman {
                News::RoleWoman
            } else {
                News::RoleMan
            }
        }
    }
}

static FIX_GE6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// GE6: print a killing only once per victim in the crime column.
pub fn set_fix_ge6(on: bool) {
    FIX_GE6.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// 0x598140: the Crimes item of one police / F.B.I. crime event of this week (`+0x14 & 0x60`, the age bits):
/// bombings (0x19), killings (0x1A) and arson (0x1C); a victim counts when his life bits (`+0x24 & 0x38000000`)
/// are set. Formats with fewer `%s` than arguments drop the rest (the fire headline shows only the building).
fn crime_report(ctx: &Ctx, n: &mut Newspaper, ev: ObjId, printed: Option<&mut std::collections::HashSet<ObjId>>) {
    let ObjData::CrimeEvent(e) = &ctx.w.obj(ev).data else { return };
    if e.bits_14b & 3 == 0 {
        return;
    }
    let (x, y) = (i32::from(e.pos.x), i32::from(e.pos.y));
    let victim = ctx.w.obj(ev).link("+0x44").and_then(Ref::obj);
    let dead = victim.filter(|&v| ctx.w.obj(v).data.actor().is_some_and(|a| a.bits_24b != 0));
    let text = match e.crime_type {
        0x19 => match dead {
            Some(v) => exe().fmt(News::ReportExplosionDeath, &[role(ctx, v), &ctx.building_phrase(x, y, 2), &ctx.place(x, y)]),
            None => exe().fmt(News::ReportBomb, &[&ctx.building_phrase(x, y, 2), &ctx.place(x, y)]),
        },
        0x1A => {
            let Some(v) = dead else { return };
            if printed.is_some_and(|seen| !seen.insert(v)) {
                return;
            }
            if ctx.map.tile(x, y).is_some_and(|t| t.is_building()) {
                exe().fmt(News::ReportKilledAt, &[role(ctx, v), &ctx.building_phrase(x, y, 2), &ctx.place(x, y)])
            } else {
                // 0x595900: the same text as 0x5955D0 in another buffer.
                exe().fmt(News::ReportKilled, &[role(ctx, v), &ctx.place(x, y)])
            }
        }
        0x1C => match dead {
            Some(v) => exe().fmt(News::ReportFireDeath, &[role(ctx, v), &ctx.building_phrase(x, y, 2), &ctx.place(x, y)]),
            None => exe().fmt(News::ReportFire, &[&ctx.building_phrase(x, y, 2)]),
        },
        _ => return,
    };
    n.add(1, text);
}

/// 0x5A30A0: the actor rebuilt from a kind-6 entry; its actor id `+0x40` = record `+0x10` (`id10`: the dead
/// person's game id, 0 for an entry loaded from a save), which the victims page 0x59D310 then overwrites with the
/// list index (`Some`); the warlord headline 0x59A510 keeps it.
fn dead_portrait(e: &EntryData, id: Option<u32>) -> Option<Portrait> {
    let EntryData::Kind6 { b0, b1, v8, bits_c, id10, .. } = e else { return None };
    let id = id.unwrap_or(*id10);
    let face = u32::from(bits_c[0] & 0x3F)
        | u32::from(bits_c[1] & 3) << 6
        | u32::from(bits_c[2] & 7) << 8
        | u32::from(bits_c[3] & 1) << 11
        | u32::from(bits_c[4] & 7) << 12;
    Some(Portrait::Dead { type_id: *v8 as u8, face_bits: face, sex: b0[0] & 1, group: b1[0] & 0xF, id })
}

/// 0x595F70: what a crime event is called in the arrest items.
fn crime_text(ctx: &Ctx, ev: Option<ObjId>) -> String {
    let Some(ev) = ev else { return exe().crime_generic.clone() };
    let ObjData::CrimeEvent(e) = &ctx.w.obj(ev).data else { return exe().crime_generic.clone() };
    let (x, y) = (i32::from(e.pos.x), i32::from(e.pos.y));
    match e.crime_type {
        0x19 => exe().fmt(News::CrimeBombing, &[&ctx.building_phrase(x, y, 3), &ctx.place(x, y)]),
        0x1A => {
            let victim = ctx.w.obj(ev).link("+0x44").and_then(Ref::obj);
            exe().fmt(News::CrimeDeath, &[&victim.map_or_else(|| "?".into(), |v| ctx.person_name(v))])
        }
        0x1C => exe().fmt(News::CrimeArson, &[&ctx.building_phrase(x, y, 4), &ctx.place(x, y)]),
        0x25 => exe().crime_tax.clone(),
        0x29 => exe().crime_corruption.clone(),
        0x2C..=0x3A => exe().crime_illegal.clone(),
        _ => exe().crime_generic.clone(),
    }
}

/// 0x5983D0: an arrest (report kind 9: person id, crime event; `tip` = the event's id is in the report's pair
/// list, 0x43B2E0).
fn arrest(ctx: &Ctx, n: &mut Newspaper, person: Option<ObjId>, ev: Option<ObjId>, tip: bool) {
    let name = person.map_or_else(|| "?".into(), |p| ctx.person_name(p));
    let crime = crime_text(ctx, ev);
    n.add(2, if tip { exe().fmt(News::ArrestTip, &[&crime, &name]) } else { exe().fmt(News::ArrestPlain, &[&name, &crime]) });
    if let Some(p) = person {
        if ctx.w.obj(p).class == Class::Gang && n.headline.is_none() {
            let mut up: Vec<u8> = name.chars().map(|c| c as u8).collect();
            upper(&mut up);
            n.set_headline(exe().news(News::ArrestHead).into(), Some(exe().fmt(News::ArrestSub, &[&latin1(&up)])), Some(Portrait::Person(p)));
        }
    }
}

static FIX_GE5: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keep the accused's name separate from the crime description.
pub fn set_fix_ge5(on: bool) {
    FIX_GE5.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The name the one-person court item prints (0x5987A0, bug GE5): the original keeps a person's name in one shared text
/// buffer and hands its address on, and the crime text of a death (0x595F70, type 0x1A) builds the **victim's** name in
/// that same buffer before the item is formatted, so the item names the victim twice, as the accused and as the
/// victim. Any other crime text leaves the buffer alone. The two or more people lines copy each name
/// at once and are not affected; nor is the headline, which names the gang boss with a call of its own. Measured on the
/// original by calling 0x5987A0 on stand-in events for every pairing of the accused's and the victim's types
/// (docs/status/weekend-news.md). With no death victim, accessor 0x724DC0 returns null and 0x595F70 reads its type
/// without a check (GE7; code-read, normal-play reachability unknown). The port keeps the accused's own name;
/// comparison stops at the original's invalid read rather than reproducing it.
fn single_person_name(ctx: &Ctx, ev: ObjId, accused: ObjId) -> String {
    let victim = match &ctx.w.obj(ev).data {
        ObjData::CrimeEvent(e) if e.crime_type == 0x1A => ctx.w.obj(ev).link("+0x44").and_then(Ref::obj),
        _ => None,
    };
    ctx.person_name(victim.unwrap_or(accused))
}

/// 0x5987A0: a court case closed this week (chunk 16 entry in state 3, `verdict` = its byte `+3`, `ev` = its crime
/// event, 0x484640: case `+2` set → the police list, else the F.B.I.'s). With `n` = the event's people `+0xC` and
/// their names (`+0x10`, at most 10 in the lists) and `crime` = 0x595F70:
/// - verdict 1: the not-guilty line, with the name and the crime; 2: the guilty line; 3: the dropped-case line
///   regarding %s", or with nobody "Case dropped regarding %s". Two or more people: each name followed by ", ",
///   then the three middle phrases (not guilty of / guilty of / case dropped regarding), the crime
///   and "." (so two spaces after the last comma). Nobody and verdict 1 / 2, or any other verdict: nothing.
/// - Law Enforcement item; then, while no headline is set, the first of the people who is a gang boss (type 0x1E),
///   upper-cased: the benefactor-released, false-prosecution-release and mobster-convicted variants,
///   the sent-down, case-collapses and freed variants. No portrait is set.
///
/// A case whose event is gone (closed with verdict 3 by `Court_progress_week` 0x485030 when the id lookup fails)
/// makes the original read the count at `[NULL + 0xC]` (bug GE3, docs/BUGS.md: an access violation); nothing is
/// printed here.
fn court_case(ctx: &Ctx, n: &mut Newspaper, ev: Option<ObjId>, verdict: u8) {
    court_case_with_names(ctx, n, ev, verdict, FIX_GE5.load(std::sync::atomic::Ordering::Relaxed));
}

fn court_case_with_names(ctx: &Ctx, n: &mut Newspaper, ev: Option<ObjId>, verdict: u8, fix_ge5: bool) {
    let Some(e) = ev else { return };
    let people = crate::court_week::linked(ctx.w, e, "+0x10");
    let count = people.len();
    if count == 0 && verdict != 3 {
        return;
    }
    let (single, joined) = match verdict {
        1 => (News::CourtInnocent, News::CourtJoinedInnocent),
        2 => (News::CourtGuilty, News::CourtJoinedGuilty),
        3 => (News::CourtDropped, News::CourtJoinedDropped),
        _ => return,
    };
    let crime = crime_text(ctx, ev);
    let item = match count {
        0 => exe().fmt(News::CourtDroppedNobody, &[&crime]),
        1 => {
            let name = if fix_ge5 { ctx.person_name(people[0]) } else { single_person_name(ctx, e, people[0]) };
            exe().fmt(single, &[&name, &crime])
        }
        _ => {
            let mut s: String = people.iter().take(10).map(|&p| format!("{}, ", ctx.person_name(p))).collect();
            s.push_str(exe().news(joined));
            s.push_str(&crime);
            s.push('.');
            s
        }
    };
    n.add(2, item);
    if n.headline.is_some() || count == 0 {
        return;
    }
    let Some(&boss) = people.iter().find(|&&p| ctx.w.obj(p).data.entity().is_some_and(|en| en.kind == 0x1E)) else { return };
    let mut up: Vec<u8> = ctx.person_name(boss).chars().map(|c| c as u8).collect();
    upper(&mut up);
    let up = latin1(&up);
    let (head, sub) = match verdict {
        1 => (News::CourtInnocentHead, exe().fmt(News::CourtInnocentSub, &[&up])),
        2 => (News::CourtGuiltyHead, exe().fmt(News::CourtGuiltySub, &[&up])),
        _ => (News::CourtDroppedHead, exe().fmt(News::CourtDroppedSub, &[&up])),
    };
    n.set_headline(exe().news(head).into(), Some(sub), None);
}

/// 0x59D4A0: the headline when nothing else set one. Week 0 (`+0x2594`): its own pair; otherwise CRT `rand() & 7`
/// (`draw`) picks one of eight.
pub fn default_headline(week: u32, draw: u32) -> (&'static str, &'static str) {
    let e = exe();
    if week == 0 {
        return (e.news(News::Default0Head), e.news(News::Default0Sub));
    }
    const PAIRS: [(News, News); 8] = [
        (News::Default1Head, News::Default1Sub),
        (News::Default2Head, News::Default2Sub),
        (News::Default3Head, News::Default3Sub),
        (News::Default4Head, News::Default4Sub),
        (News::Default5Head, News::Default5Sub),
        (News::Default6Head, News::Default6Sub),
        (News::Default7Head, News::Default7Sub),
        (News::Default8Head, News::Default8Sub),
    ];
    let (h, s) = PAIRS[(draw & 7) as usize];
    (e.news(h), e.news(s))
}

/// 0x59E330: the paper's name from the newspaper office nearest to the player's headquarters (gang `+0x2D0`;
/// offices controlled by the player's gang preferred): left / right half and top / bottom half of the map.
/// Offices are the blocks of type `+0x64` == 7 (the shipped saves have 4). With no office the original reads
/// index −1 (`aiStack_28[-1]` / `aiStack_50[-1]`: neighbouring locals of its frame). Not reachable: every
/// generated city has 4 type-7 blocks (step 8 places one per outer corner, `corner_blocks` redraws until a free
/// block is found, never gives up) and block types are not changed in play (run 49 d4); 0 here.
fn paper_title(ctx: &Ctx) -> u8 {
    let w = ctx.w;
    let me = ctx.gang_boss(ctx.player);
    let hq = me.and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some((i32::from(d.pos_2d0.x), i32::from(d.pos_2d0.y))),
        _ => None,
    });
    let (hx, hy) = hq.unwrap_or((0, 0));
    let offices = ctx.offices();
    let mine = offices.iter().any(|o| o.2.is_some() && o.2 == me);
    let mut best: Option<(i32, i32, i32)> = None;
    for &(bx, by, g) in &offices {
        if mine && g != me {
            continue;
        }
        let (x, y) = (bx * 5 + 2, by * 5 + 2);
        // Pos_distance 0x60ACF0: (int) sqrt in sub-units (96 per tile).
        let d = (((96 * (x - hx)) as f64).powi(2) + ((96 * (y - hy)) as f64).powi(2)).sqrt() as i32;
        if best.map_or(true, |b| d < b.0) {
            best = Some((d, x, y));
        }
    }
    let Some((_, x, y)) = best else { return 0 };
    let c = &w.game.city;
    let (half_w, half_h) = (c.blocks_w as i32 * 5 >> 1, c.blocks_h as i32 * 5 >> 1);
    match (x >= half_w, y >= half_h) {
        (false, false) => 0,
        (false, true) => 1,
        (true, false) => 2,
        (true, true) => 3,
    }
}

/// The police (game `+0x29C`) and F.B.I. (`+0x2A0`) objects.
fn forces(w: &World) -> [Option<ObjId>; 2] {
    [w.lists.t21, w.lists.t22]
}

/// The appeals for funds (inline in `News_build` after the hate-victims banner, before the donations): every type-0x18
/// object (the priests) of game list `+0x04`, in list order, whose blocks within 5 of his block (`+0x70 / +0x72`
/// divided by 5, clipped to the map) have a mean land value `+0x68` (unsigned division) below 40 appeals in
/// Charitable Acts: the funds-appeal line with his name
/// ("%s %s": virtuals `+0x74` / `+0x70`) and the horizontal street of his block row (game `+0x14E8`), title-cased by
/// 0x596490 and its first letter upper-cased. Nothing tests his life state.
fn appeals(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    for &r in &w.lists.residents {
        let ObjData::T18(p) = &w.obj(r).data else { continue };
        let (cx, cy) = (i32::from(p.pos_70.x) / 5, i32::from(p.pos_70.y) / 5);
        let (mut sum, mut count) = (0u32, 0u32);
        for y in cy - 5..cy + 6 {
            for x in cx - 5..cx + 6 {
                if (0..bw).contains(&x) && (0..bh).contains(&y) {
                    count += 1;
                    sum += u32::from(w.game.city.blocks[(y * bw + x) as usize].b_68);
                }
            }
        }
        if count == 0 || sum / count >= 0x28 {
            continue;
        }
        let mut street: Vec<u8> =
            w.game.street_names.horizontal.get(cy.max(0) as usize).map(|s| s.split(|&c| c == 0).next().unwrap_or(&[]).to_vec()).unwrap_or_default();
        title_case(&mut street);
        if let Some(c) = street.first_mut() {
            if c.is_ascii_lowercase() {
                *c -= 0x20;
            }
        }
        n.add(4, exe().fmt(News::Appeal, &[&ctx.person_name(r), &latin1(&street)]));
    }
}

/// `News_build` 0x596662 on the loaded report, without its effects on the World (see [`news_build`]).
/// `headline_draw` = the CRT `rand()` value the default headline would draw.
pub fn build(w: &World, names: Option<&formats::names::Names>, headline_draw: u32) -> Newspaper {
    build_with(w, names, headline_draw, false)
}

/// [`build`] with the fix of bug GE1 (the office filter's columns `bx − 5 ..= bx + 5`).
pub fn build_with(w: &World, names: Option<&formats::names::Names>, headline_draw: u32, fix_ge1: bool) -> Newspaper {
    let ctx = Ctx::new(w, names);
    let mut n = front(&ctx);
    back(&ctx, &mut n, headline_draw, fix_ge1);
    n
}

/// `News_build` 0x596640 as the organiser runs it (0x5FD8A0: when the organiser window opens, i.e. after a load or a
/// new city from the main menu (`App_start_game`) and at each week's end (`UI_enter_organiser` -> `Organiser_open`
/// 0x5FD740), and after a load from the organiser (0x703BC0, `Game_load_dispatch`)), with its effects on the World in
/// the original's order:
/// 1. 0x43B130: the report's tip records age ([`age_tips`]);
/// 2. the election generator 0x599780: in election week 6 `Election_leader` 0x4BCC50 writes the recomputed shares
///    into the election ([`crate::election_week::leader_world`]);
/// 3. the generators up to the donations; the world-state generators OR their milestone bits into gang `+0x4EC`
///    ([`headlines::apply_milestones`]);
/// 4. the gangs learn of this week's take-overs and constructions ([`learn_report_buildings`]);
/// 5. the take-over / construction items, the default headline (one CRT `rand()` from `w.crt` when it is used and the
///    week is not 0) and the paper's name.
///
/// Once per opening: a second run would age the tips again and find no new milestones.
pub fn news_build(w: &mut World, names: Option<&formats::names::Names>, fix_ge1: bool) -> Newspaper {
    age_tips(w);
    if w.game.chunk23.g_2555 == 6 {
        let (shares, _) = crate::election_week::leader_world(w);
        crate::election_week::store_leader_shares(w, &shares);
    }
    let mut n = front(&Ctx::new(w, names));
    headlines::apply_milestones(w, &n);
    learn_report_buildings(w, fix_ge1);
    let draw = w.crt.clone().next() as u32;
    if back(&Ctx::new(w, names), &mut n, draw, fix_ge1) {
        w.crt.next();
    }
    n
}

/// 0x43B130 (the first call of `News_build`, `this` = the report): every tip record of the report's list `+0x00`
/// ({event id, age}, `LastWeekReport_add_tip` 0x43AED0) ages by one (byte `+4`); a record that gets past 7 is
/// unlinked and freed. So a tip marks an arrest as "Following a tip off ..." in 7 papers at most.
pub fn age_tips(w: &mut World) {
    w.game.report.pairs.retain_mut(|p| {
        p[4] = p[4].wrapping_add(1);
        p[4] <= 7
    });
}

/// The loop of `News_build` between the donations and the take-over items: for each gang g = 0..3, the newspaper
/// offices (blocks of type 7) whose centre tile is controlled by another gang (a hood 0x1C / 0x1D / 0x1F of a gang
/// whose `+0xF8` is not g, or such a gang boss) hide their reach (rows ±5, columns 0 ..= x + 5: bug GE1), and every
/// take-over (report kind 13) and construction (kind 14) outside it on a building tile (vt `+0x20` 1..10; a linked part
/// answers with its anchor's kind) gets vt `+0x94`(g) = `Tile_set_gang_bit` 0x5256E0 (tile `+0x28` |= 1 << g; a linked
/// part sets its anchor's, 0x6B7840): gang g now knows the building.
pub fn learn_report_buildings(w: &mut World, fix_ge1: bool) {
    let tiles: Vec<(i32, i32, bool)> = [13u32, 14]
        .iter()
        .flat_map(|&kind| {
            w.game.report.entries.iter().filter_map(move |e| match &e.data {
                EntryData::Kind13 { d, e: ey, .. } if e.kind == 13 && kind == 13 => Some((i32::from(*d), i32::from(*ey), false)),
                EntryData::Plain { d, e: ey } if e.kind == 14 && kind == 14 => Some((i32::from(*d), i32::from(*ey), true)),
                _ => None,
            })
        })
        .collect();
    if tiles.is_empty() {
        return;
    }
    let bw = w.game.city.blocks_w as i32;
    // run 34 AC: the tile itself (the original sets the bit through the tile pointer), not its position bytes
    let mut learn: Vec<((usize, usize), u8, bool)> = Vec::new();
    {
        let ctx = Ctx::new(w, None);
        // run 82 z: every gang in play (four in a game of up to four gangs)
        for g in 0..w.gang_bytes() as u8 {
            let grid = ctx.censored(w.gangs.get(usize::from(g)).map(|s| s.boss), fix_ge1);
            for &(x, y, construction) in &tiles {
                if grid.get(((y / 5) * bw + x / 5) as usize).copied().unwrap_or(false) {
                    continue;
                }
                let Some((bi, k)) = crate::building_window::tile_index(w, x as i16, y as i16) else { continue };
                let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
                let t = &w.game.city.blocks[bi].tiles[k];
                if (1..=10).contains(&t.base.b_7) {
                    learn.push(((bi, k), g, construction));
                }
            }
        }
    }
    for ((bi, k), g, construction) in learn {
        crate::incidents::discover(w, bi, k, g, None, crate::incidents::DiscoveryMethod::Newspaper { construction });
        if g >= 4 {
            if crate::buildings::building(&w.game.city.blocks[bi].tiles[k].body).is_some() {
                crate::gang_bits::tile_mark(w, bi, k, usize::from(g));
            }
        } else if let Some(b) = crate::buildings::building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.bits_28 |= 1 << g;
        }
    }
}

/// The generators of `News_build` up to the donations (before the gangs learn this week's buildings).
fn front(ctx: &Ctx) -> Newspaper {
    let w = ctx.w;
    let mut n = Newspaper::default();
    let r = &w.game.report;
    let deaths: Vec<&EntryData> = r.entries.iter().filter(|e| e.kind == 6).map(|e| &e.data).collect();
    let is_boss = |e: &EntryData| matches!(e, EntryData::Kind6 { b0, .. } if b0[1] != 0);
    // 0x599780: the mayoral election (poll or result) first.
    headlines::election_news(ctx, &mut n);
    // Kinds 0x14 / 0x13 (0x59D0B0 / 0x59CE50) hold pointers the save does not keep: see `headlines::bankrupt` /
    // `headlines::succession`. Bosses first (with the header line), then 0x59BAF0..0x59CB10, arrests, court cases,
    // elections, then the other deaths.
    // 0x14 entries first (0x59D0B0), then 0x13 (0x59CE50), before the deaths.
    for k in &w.week_news {
        if let crate::world::WeekNews::Bankrupt(g) = *k {
            headlines::bankrupt(ctx, &mut n, g);
        }
    }
    for k in &w.week_news {
        if let crate::world::WeekNews::Succession { old, heir } = *k {
            headlines::succession(ctx, &mut n, old, heir);
        }
    }
    if !deaths.is_empty() {
        n.add(6, exe().news(News::DeathsHeader).into());
        for e in deaths.iter().filter(|e| is_boss(e)) {
            death(ctx, &mut n, e);
        }
    }
    headlines::world_state(ctx, &mut n);
    // Kind 9: arrests (entry +8 = {person id, crime event}); the event comes from chunk 12's reference.
    for (k, e) in r.entries.iter().enumerate() {
        if let EntryData::Kind9 { v } = &e.data {
            let ev = w.game_links.iter().find(|l| l.field == "report.kind9" && l.at[0] == k as u32).and_then(|l| l.target.obj());
            let ev_id = ev.and_then(|o| w.obj(o).data.game_id());
            let tip = ev_id.is_some_and(|id| r.pairs.iter().any(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]) == id));
            arrest(ctx, &mut n, w.lookup_live(*v), ev, tip);
        }
    }
    // The court cases (game +0x6F20, chunk 16, list order: CourtCases_first / _current / _next 0x485B40 / 0x485BA0 /
    // 0x485B60): every case closed this week (state 3) -> 0x5987A0 with its event (0x484640) and verdict.
    for (c, _) in crate::court_week::court_cases(w) {
        if c.state == 3 {
            court_case(ctx, &mut n, crate::court_week::find_event(w, c.police, c.event), c.verdict);
        }
    }
    headlines::elections(ctx, &mut n);
    headlines::election_called(ctx, &mut n);
    headlines::fbi_crackdown(ctx, &mut n);
    for e in deaths.iter().filter(|e| !is_boss(e)) {
        death(ctx, &mut n, e);
    }
    let (bombs, kills) = headlines::police_counts(w);
    if bombs > 8 || kills > 8 {
        headlines::mayor_slams(ctx, &mut n);
    }
    // Kinds 10 / 11: the new police chief / F.B.I. head, one line when the filter has entries: the cursor goes to
    // the last entry and 0x43A0A0 / 0x43A0C0 read its `+8`, the new civilian part `PoliceChief_die` 0x578B40 /
    // `FbiHead_die` 0x4F80D0 put there (`crate::chief_die`; not saved: after a load the original would read
    // through null). The last replacement of the week is the current police / F.B.I. object, so its name is used.
    let [police, fbi] = forces(w);
    for (kind, force, text) in [(10u32, police, News::NewChiefItem), (11, fbi, News::NewFbiItem)] {
        if r.entries.iter().any(|e| e.kind == kind) {
            let name = force.map_or_else(|| "?".to_string(), |o| ctx.person_name(o));
            n.add(3, exe().fmt(text, &[&name]));
        }
    }
    // 0x598140 on the crime events of the police (game +0x29C list +0xF8) and the F.B.I. (+0x2A0 list +0x138).
    let mut printed = FIX_GE6.load(std::sync::atomic::Ordering::Relaxed).then(std::collections::HashSet::new);
    for force in [police, fbi].into_iter().flatten() {
        for &ev in w.obj(force).child_list("events") {
            crime_report(ctx, &mut n, ev, printed.as_mut());
        }
    }
    // Kind 8: F.B.I. raids (byte +8: 0 = nobody arrested), the tile at (d, e).
    for e in &r.entries {
        if let EntryData::Byte8 { b8, d, e: ey } = &e.data {
            let p = ctx.place(i32::from(*d), i32::from(*ey));
            n.add(2, exe().fmt(if *b8 == 0 { News::RaidNobody } else { News::RaidArrest }, &[&p]));
        }
    }
    if deaths.len() > 7 && n.headline.is_none() {
        // 0x59D310: the first eight deaths of the report (ids 0..7).
        n.set_headline(exe().news(News::VictimsHead).into(), Some(exe().news(News::VictimsSub).into()), None);
        n.victims = deaths.iter().take(8).enumerate().filter_map(|(i, e)| dead_portrait(e, Some(i as u32))).collect();
    }
    appeals(ctx, &mut n);
    donations(ctx, &mut n);
    n
}

// Kind 12: donations {byte gang, u32 amount}. Keep the four-slot loop when the rule
// is off; a city with extra rivals can also name those donors when it is on.
fn donations(ctx: &Ctx, n: &mut Newspaper) {
    use crate::gang_slots::{MAX_GANGS, ORIGINAL_GANGS};
    let slots = if ctx.w.city_rules.rival_donations { ctx.w.gang_count() } else { ORIGINAL_GANGS };
    let mut gifts = [0i64; MAX_GANGS];
    for e in &ctx.w.game.report.entries {
        if let EntryData::Kind12 { b, v } = &e.data {
            if let Some(s) = gifts.get_mut(usize::from(*b)) {
                *s += i64::from(*v as i32);
            }
        }
    }
    for (g, &sum) in gifts[..slots].iter().enumerate() {
        if sum != 0 {
            if let Some(boss) = ctx.gang_boss(g as u8) {
                n.add(4, exe().fmt(News::Donation, &[&ctx.person_name(boss), &(sum as i32).to_string()]));
            }
        }
    }
}

/// The rest of `News_build` after the gangs learned this week's buildings: the take-overs (kind 13) and constructions
/// (kind 14) outside the reach of offices held by other gangs than the player's, the default headline and the paper's
/// name. Returns whether the default headline drew `rand()` (it does unless the week is 0).
fn back(ctx: &Ctx, n: &mut Newspaper, headline_draw: u32, fix_ge1: bool) -> bool {
    let w = ctx.w;
    let r = &w.game.report;
    let me = ctx.gang_boss(ctx.player);
    let grid = ctx.censored(me, fix_ge1);
    let bw = w.game.city.blocks_w as i32;
    let hidden = |x: i32, y: i32| grid.get(((y / 5) * bw + x / 5) as usize).copied().unwrap_or(false);
    for e in &r.entries {
        match &e.data {
            EntryData::Kind13 { d, e: ey, b } => {
                let (x, y) = (i32::from(*d), i32::from(*ey));
                if hidden(x, y) {
                    continue;
                }
                let Some(boss) = ctx.gang_boss(*b) else { continue };
                let mut s: Vec<u8> = exe()
                    .fmt(News::TakeOver, &[&ctx.building_phrase(x, y, 1), &ctx.place(x, y), &ctx.person_name(boss)])
                    .chars()
                    .map(|c| c as u8)
                    .collect();
                let first = 1.min(s.len());
                upper(&mut s[..first]);
                n.add(5, latin1(&s));
            }
            EntryData::Plain { d, e: ey } if e.kind == 14 => {
                let (x, y) = (i32::from(*d), i32::from(*ey));
                if hidden(x, y) {
                    continue;
                }
                let Some(owner) = ctx.controller_gang(x, y) else { continue };
                n.add(5, exe().fmt(News::Construction, &[&ctx.person_name(owner), &ctx.building_phrase(x, y, 1), &ctx.place(x, y)]));
            }
            _ => {}
        }
    }
    let mut drew = false;
    if n.headline.is_none() {
        let (h, s) = default_headline(w.week(), headline_draw);
        n.set_headline(h.into(), Some(s.into()), None);
        drew = w.week() != 0;
    }
    n.title = paper_title(ctx);
    drew
}

#[cfg(test)]
mod tests {
    use super::*;


    /// A newspaper office's centre tile is a linked part whose own controller slot stays empty; the office counts as
    /// held by the gang that controls its anchor ([`Ctx::office_gang`]). Emulated original, bot game 102 after six
    /// weeks: offices held this way by gangs 2 and 3 hid that week's take-overs from the other gangs. Skipped
    /// without the install.
    #[test]
    fn an_office_held_through_its_anchor_counts_as_held() {
        let Some(dir) = std::env::var_os("OPENGOC_GAME_DIR").or_else(|| std::env::var_os("GANGSTERS_DIR")) else {
            eprintln!("skipped: no game install");
            return;
        };
        let game = formats::GameDir::new(std::path::PathBuf::from(dir));
        let (Ok(tables), Ok(bytes)) = (formats::tables::Tables::load(&game), std::fs::read(game.path("Scenarios/Scene2.dat"))) else {
            eprintln!("skipped: no Scene2.dat");
            return;
        };
        let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables).after_game_load();
        let bw = w.game.city.blocks_w as usize;
        let linked = w.game.city.blocks.iter().enumerate().find_map(|(bi, b)| {
            let t = &b.tiles[12];
            (b.v_64 == 7 && matches!(t.kind, 3 | 9) && t.a != -1).then_some(bi)
        });
        let Some(bi) = linked else {
            eprintln!("skipped: no office with a linked centre in Scene2");
            return;
        };
        let (abi, ak) = crate::tile_sale::virtual_tile(&w, bi, 12);
        assert_ne!((abi, ak), (bi, 12), "the centre forwards to its anchor");
        let gang = w.gangs[1].boss;
        crate::tile_controller::set_controller(&mut w, abi, ak, Some(gang));
        let (bx, by) = ((bi % bw) as i32, (bi / bw) as i32);
        let ctx = Ctx::new(&w, None);
        assert!(!matches!(w.tile_links.find(bi, 12).map(|l| l.f_2c), Some(Ref::To(_))), "the centre's own slot stays empty");
        let held = ctx.offices().into_iter().find(|o| (o.0, o.1) == (bx, by)).map(|o| o.2);
        assert_eq!(held, Some(Some(gang)), "the office is held by the anchor's gang");
    }

    /// The default headline 0x59D4A0 (the "dry laws" pairs): week 0 has its own pair whatever the draw; later weeks use the
    /// low three bits of the CRT draw, so eight draws give eight different pairs and `draw + 8` repeats them. Checked
    /// against the original's jump table by reading the exe (docs/status/chief-prohibition.md). Skipped without the install.
    #[test]
    fn default_headline_uses_the_low_three_bits_of_the_draw() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text comes from it)");
            return;
        }
        let week0 = default_headline(0, 0);
        assert!((0..32).all(|d| default_headline(0, d) == week0));
        let pairs: Vec<_> = (0..8).map(|d| default_headline(1, d)).collect();
        for (i, p) in pairs.iter().enumerate() {
            assert!(!p.0.is_empty() && !p.1.is_empty() && *p != week0);
            assert!(pairs[i + 1..].iter().all(|q| q != p), "pair {i} repeats");
            assert_eq!(default_headline(7, i as u32 + 8), *p);
            assert_eq!(default_headline(7, i as u32 + 0x1000_0000), *p);
        }
    }

    /// The original 0x70A8A0 / 0x596490 in the emulator on fabricated maps / strings (tools/newscases.py).
    #[test]
    fn location_and_title_case_golden() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/src/news_gold.txt"));
        if text.trim().is_empty() {
            eprintln!("skipped: no news-location goldens here (tools/newscases.py)");
            return;
        }
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let (head, want) = line.rsplit_once('|').unwrap();
            if let Some(rest) = head.strip_prefix("title ") {
                let (name, input) = rest.split_once('|').unwrap();
                let mut b: Vec<u8> = input.chars().map(|c| c as u8).collect();
                title_case(&mut b);
                assert_eq!(latin1(&b), want, "{name}");
            } else {
                let p: Vec<&str> = head.split_whitespace().collect();
                let (bw, bh): (i32, i32) = (p[2].parse().unwrap(), p[3].parse().unwrap());
                let kinds: Vec<u32> = p[4].split(',').map(|v| u32::from_str_radix(v, 16).unwrap()).collect();
                let trams: Vec<i32> = p[5].split(',').map(|v| v.parse().unwrap()).collect();
                let (x, y): (i32, i32) = (p[6].parse().unwrap(), p[7].parse().unwrap());
                let h: Vec<Vec<u8>> = (0..=bh).map(|i| format!("H{i} ST").into_bytes()).collect();
                let v: Vec<Vec<u8>> = (0..=bw).map(|i| format!("V{i} AVE").into_bytes()).collect();
                let m = LocInput { blocks_w: bw, blocks_h: bh, block_kinds: &kinds, horizontal: &h, vertical: &v, tram_rows: std::array::from_fn(|i| trams.get(i).copied().unwrap_or(crate::vehicle_route::NO_AVENUE)) };
                assert_eq!(location(&m, x, y).unwrap_or_default(), want, "{}", p[1]);
            }
            n += 1;
        }
        assert_eq!(n, 135);
    }

    /// The original 0x70A8A0 in the emulator on a 40 × 32 map of plain blocks (kind 0) with all 33 + 41 names
    /// (the size of every save): the last row / column NULL-test `hn(33)` / `vn(41)`, slots that hold the first
    /// vertical name / the function's own park buffer (run 50 d3, EmuCases with the tools/newscases.py layout).
    #[test]
    fn location_far_edge_of_a_full_map() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let (bw, bh) = (40, 32);
        let kinds = vec![0u32; (bw * bh) as usize];
        let h: Vec<Vec<u8>> = (0..=bh).map(|i| format!("H{i} ST").into_bytes()).collect();
        let v: Vec<Vec<u8>> = (0..=bw).map(|i| format!("V{i} AVE").into_bytes()).collect();
        let m = LocInput { blocks_w: bw, blocks_h: bh, block_kinds: &kinds, horizontal: &h, vertical: &v, tram_rows: [0; 8] };
        for (x, y, want) in [
            (197, 158, "On H32 ST between V39 AVE & V40 AVE"),
            (2, 158, "On H32 ST between V0 AVE & V1 AVE"),
            (2, 159, "On H32 ST between V0 AVE & V1 AVE"),
            (197, 159, "On H32 ST between V39 AVE & V40 AVE"),
            (198, 0, "On the corner of V40 AVE & H0 ST"),
            (199, 4, "On the corner of V40 AVE & H1 ST"),
            (198, 157, "On V40 AVE between H31 ST & H32 ST"),
            (199, 159, "On the corner of V40 AVE & H32 ST"),
            (198, 158, "On the corner of V40 AVE & H32 ST"),
            (2, 157, "the center of V0 AVE, H31 ST, V1 AVE & H32 ST"),
            (12, 12, "the center of V2 AVE, H2 ST, V3 AVE & H3 ST"),
            (197, 155, "On H31 ST between V39 AVE & V40 AVE"),
        ] {
            assert_eq!(location(&m, x, y).as_deref(), Some(want), "({x}, {y})");
        }
    }

    #[test]
    fn rival_donations_report_the_boss_and_total_even_for_extra_slots() {
        use crate::tick::order_steps4::add_donation;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        w.game.report.entries.clear();
        // Supply a fifth boss slot without needing a large-city save.
        w.gangs.push(w.gangs[2].clone());
        add_donation(&mut w, 1, 100);
        add_donation(&mut w, 4, 250);
        add_donation(&mut w, 1, 300);
        for enabled in [false, true] {
            w.city_rules.rival_donations = enabled;
            let ctx = Ctx::new(&w, None);
            let gift = |g, amount: &str| exe().fmt(News::Donation, &[&ctx.person_name(ctx.gang_boss(g).unwrap()), amount]);
            let mut paper = Newspaper::default();
            donations(&ctx, &mut paper);
            let mut expected = vec![gift(1, "400")];
            if enabled {
                expected.push(gift(4, "250"));
            }
            assert_eq!(paper.sections[3], expected);
        }
    }

    #[test]
    fn one_killing_item_per_victim() {
        use crate::world::{Class, Link};
        use formats::save::objects::person::CrimeEvent;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let mayor = w.lists.t20.unwrap();
        let other = w.lists.t15[0];
        crate::actions::retire(&mut w, mayor);
        crate::actions::retire(&mut w, other);
        let mut events = Vec::new();
        for victim in [mayor, mayor, mayor, mayor, other] {
            let ev = CrimeEvent {
                pos: w.obj(mayor).data.entity().unwrap().pos.clone(), crime_type: 0x1A, event_id: events.len() as u32,
                bits_14a: 1, bits_14b: 1, bits_14c: 0, evidence: 0, weeks_left: 1, owner: 0, f_07: 0, room: 0,
            };
            let e = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(ev)), None);
            w.obj_mut(e).links.push(Link { field: "+0x44", at: [0; 3], target: Ref::To(victim) });
            events.push(e);
        }
        let ctx = Ctx::new(&w, None);
        let mut original = Newspaper::default();
        let mut fixed = Newspaper::default();
        let mut seen = std::collections::HashSet::new();
        for e in events {
            crime_report(&ctx, &mut original, e, None);
            crime_report(&ctx, &mut fixed, e, Some(&mut seen));
        }
        assert_eq!(original.sections[0].len(), 5);
        assert_eq!(fixed.sections[0], [original.sections[0][0].clone(), original.sections[0][4].clone()]);
    }

    /// Bug GE5 (0x5987A0, measured on the original with stand-in events): the one-person court item of a death crime
    /// names the victim in the accused's place; any other crime names the accused. Needs the install's names.
    #[test]
    fn one_person_court_item_names_the_victim_for_a_death() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the names come from it)");
            return;
        }
        use crate::world::{Class, Link};
        use formats::save::objects::person::CrimeEvent;
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let names = formats::names::parse(&formats::pack::unpack(&dir.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let boss = w.gangs[0].boss;
        let hoods: Vec<ObjId> = w.objects.iter().enumerate().filter(|(_, o)| o.class == Class::Hood).take(40).map(|(i, _)| ObjId(i as u32)).collect();
        let ctx_names = |w: &World, a: ObjId| Ctx::new(w, Some(&names)).person_name(a);
        // two people whose names differ
        let (a, b) = hoods.iter().flat_map(|&x| hoods.iter().map(move |&y| (x, y))).find(|&(x, y)| ctx_names(&w, x) != ctx_names(&w, y)).expect("two hoods with different names");
        let (na, nb) = (ctx_names(&w, a), ctx_names(&w, b));
        for (crime, accused_named) in [(0x1Au8, false), (0x25, true), (0x1C, true)] {
            let ev = CrimeEvent {
                pos: w.obj(boss).data.entity().unwrap().pos.clone(), crime_type: crime, event_id: 1,
                bits_14a: 3, bits_14b: 0, bits_14c: 0, evidence: 0, weeks_left: 1, owner: 0, f_07: 0, room: 0,
            };
            let e = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(ev)), None);
            w.obj_mut(e).links.push(Link { field: "+0x10", at: [0, 0, 0], target: Ref::To(a) });
            w.obj_mut(e).links.push(Link { field: "+0x44", at: [0, 0, 0], target: Ref::To(b) });
            let ctx = Ctx::new(&w, Some(&names));
            let mut n = Newspaper::default();
            court_case_with_names(&ctx, &mut n, Some(e), 2, false);
            let item = n.sections[1][0].clone();
            let first = if accused_named { &na } else { &nb };
            assert!(item.starts_with(first.as_str()), "crime {crime:#x}: {item:?} should start with {first:?}");
            if crime == 0x1A {
                assert_eq!(item.matches(nb.as_str()).count(), 2, "{item:?}");
                assert!(!item.contains(na.as_str()), "{item:?}");
            }
            for verdict in 1..=3 {
                let mut original = Newspaper::default();
                let mut fixed = Newspaper::default();
                court_case_with_names(&ctx, &mut original, Some(e), verdict, false);
                court_case_with_names(&ctx, &mut fixed, Some(e), verdict, true);
                let expected = if crime == 0x1A {
                    original.sections[1][0].replacen(&nb, &na, 1)
                } else {
                    original.sections[1][0].clone()
                };
                assert_eq!(fixed.sections[1][0], expected, "crime {crime}, verdict {verdict}");
            }
            if crime == 0x1A {
                // GE7: a synthetic missing victim is safe in both GE5 modes. The original comparison ends
                // before 0x595F70's null read; its invalid access has no text result to reproduce.
                w.obj_mut(e).links.retain(|l| l.field != "+0x44");
                let ctx = Ctx::new(&w, Some(&names));
                assert_eq!(single_person_name(&ctx, e, a), na);
                for fix_ge5 in [false, true] {
                    let mut n = Newspaper::default();
                    court_case_with_names(&ctx, &mut n, Some(e), 2, fix_ge5);
                    assert!(n.sections[1][0].starts_with(&na));
                }
            }
        }
    }
}
