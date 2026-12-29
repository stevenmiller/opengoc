// SPDX-License-Identifier: GPL-3.0-or-later
//! GU47: the Little Black Book, OpenGOC's own page of things the game never explains, opened from the organiser's empty
//! top-left corner. Not in the original.
//!
//! It is two fresh pages in the organiser's own binder, laid out with the loaded art's paper and newspaper letters
//! (nothing of it is stored here). The pencil sketches and the bars are the old boss's own (black_book_sketch.rs);
//! the icon is our own painting (black_book_icon.rs).
//!
//! The words are ours (`docs/player/black-book.md`, embedded; an asset pack may replace pages or add some). Every shop,
//! rating and figure is read from the loaded tables, and the skills are spelt as on the loaded hood card, so mods and
//! independent mode show their own. Advice that a fix or a game rule changes is worded for the switches in use
//! ([`switched`]). It only reads: no order, save or random number changes. While it is open it takes
//! the mouse and the keys alone, like the gang-merger dialog.
//!
//! The section `fronts` has pages of its own ([`Book::fronts_left`], [`Book::fronts_right`]): the shops for an operation,
//! and with the search ([`Find`]) the operations for a shop. Every other section is a letter with tips on the left and
//! the rows of its table on the right.

use crate::black_book_icon;
use crate::black_book_sketch as sketch;
use crate::building_win::fronts;
use crate::gfx::{flow, Art, Frame, Sp};
use crate::org_art::{self, OrgArt};
use crate::Ui;
use formats::spr::Sprite;
use formats::tables::Tables;
use sim::city_rules::CityRules;
use sim::illegal_suspicion::{crime_index, reset_value, Front};

/// The default text, embedded.
const DEFAULT: &str = include_str!("../../../docs/player/black-book.md");
/// A pack's replacement, by path under the pack root.
const PACK_FILE: &str = "Help/black-book.md";
pub const NAME: &str = "Little Black Book";

/// The pieces of the organiser's art the pages are made of (file, sprite; org_art.rs). Independent mode's pack has its own pictures under the same numbers.
const LEFT_PAGE: (u8, u16) = (1, 0);
const RIGHT_PAGE: (u8, u16) = (3, 0);
const NOTEPAPER: (u8, u16) = (1, 2);
const CLIPPED_SHEET: (u8, u16) = (1, 19);
/// Where a clipped sheet hangs at full length; one that hangs lower ends at the same place.
const SHEET_TOP: i32 = 240;
const ARROW_UP: (u8, u16) = (0, 31);
const ARROW_DOWN: (u8, u16) = (0, 33);
const CLOSE: (u8, u16) = (26, 245);
/// `BuildingWindow.spr`: the star and the half star.
const STARS: [usize; 2] = [10, 11];

/// The part of the open organiser (800 x 600 coordinates) the book lies over; the tabs around it stay in reach.
const AREA: (i32, i32, i32, i32) = (14, 49, 733, 551);

/// The side of the drawing at the top of a section with the 800 and the 640 set, whose letters need more lines, and of
/// the one over the bars of Fronts.
const DRAWING: [i32; 2] = [148, 112];
const DRAWING_FRONTS: i32 = 130;
/// The pencil they are drawn with.
const GRAPHITE: u32 = 0x2A_2628;

/// Whether the organiser offers the book.
pub fn enabled() -> bool {
    !crate::fixes::original_mode() && crate::fixes::global().has("GU47")
}

/// The section whose right page is the pairing of shops and operations.
const FRONTS: &str = "fronts";
/// Its lists under the search: the first line and the distance of the lines, and the lines of a column of shops.
const LIST: (i32, i32) = (110, 17);
const SHOP_LINES: usize = 10;
/// The longest search.
const TYPED: usize = 24;

/// One section of the text file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Page {
    key: String,
    title: String,
    remark: String,
    /// (coloured start, the rest); without a start it is part of the letter.
    tips: Vec<(String, String)>,
    /// The question over the table.
    ask: String,
    /// The table: its headings and its rows, all of the same length.
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The sections of a text file, without those that have no title or nothing to read.
fn parse(src: &str) -> Vec<Page> {
    let src = src.replace("\r\n", "\n");
    let Some((_, pages)) = src.split_once("\n# Pages\n") else { return Vec::new() };
    pages.split("\n## ").filter_map(section).collect()
}

fn section(src: &str) -> Option<Page> {
    let (head, body) = src.split_once('\n')?;
    let (key, title) = head.split_once('|')?;
    let mut page = Page { key: key.trim().into(), title: title.trim().into(), ..Page::default() };
    for para in body.split("\n\n").map(str::trim) {
        if para.starts_with('|') {
            let mut rows = para.lines().map(|l| l.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>());
            page.head = rows.next()?;
            page.rows = rows.skip(1).filter(|r| r.len() == page.head.len() && r.len() > 1).collect();
            continue;
        }
        let text = para.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(r) = text.strip_prefix("> ") {
            page.remark = r.to_string();
        } else if let Some(q) = text.strip_prefix("### ") {
            page.ask = q.to_string();
        } else if let Some((lead, rest)) = text.strip_prefix("**").and_then(|t| t.split_once("**")) {
            page.tips.push((lead.to_string(), rest.trim().to_string()));
        } else if !text.is_empty() {
            page.tips.push((String::new(), text));
        }
    }
    (!page.title.is_empty() && !(page.tips.is_empty() && page.rows.is_empty())).then_some(page)
}

/// Whether switch `id` is on in this game: a game rule as the game has it, anything else as it was started with.
fn is_on(rules: &CityRules, id: &str) -> bool {
    match id {
        "G1" => rules.g1,
        "GA16" => rules.ga16,
        "GDON" => rules.civic_donations,
        "GRDON" => rules.rival_donations,
        "GRBRIBE" => rules.rival_bribes,
        "GRCARS" => rules.rival_cars,
        "GTIP" => rules.no_tips,
        _ => crate::fixes::global().has(id),
    }
}

/// `src` with every `{ID: words // other words}` as switch ID is on or off.
fn switched(src: &str, on: &dyn Fn(&str) -> bool) -> String {
    let (mut out, mut rest) = (String::with_capacity(src.len()), src);
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let choice = after.split_once('}').and_then(|(inside, after)| {
            let (id, words) = inside.split_once(':')?;
            let named = !id.is_empty() && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
            let (yes, no) = words.split_once("//").unwrap_or((words, ""));
            named.then(|| (if on(id) { yes } else { no }.trim(), after))
        });
        if let Some((words, after)) = choice {
            out.push_str(words);
            rest = after;
        } else {
            // `{housing}`, or a brace of a pack's own
            out.push('{');
            rest = after;
        }
    }
    out + rest
}

/// The sections in use: ours, each replaced by the selected pack's of the same key, then the pack's own.
fn pages(g: Option<&formats::GameDir>, on: &dyn Fn(&str) -> bool) -> Vec<Page> {
    let read = |src: &str| parse(&switched(src, on));
    let mut all = read(DEFAULT);
    let pack = g.and_then(|g| g.pack_file(PACK_FILE).ok().flatten());
    for p in pack.and_then(|b| Some(read(std::str::from_utf8(&b).ok()?))).unwrap_or_default() {
        match all.iter_mut().find(|q| q.key == p.key) {
            Some(q) => *q = p,
            None => all.push(p),
        }
    }
    all
}

/// `s` with every whole word that is a rating of the player guide as `labels` spells it.
fn spell(s: &str, labels: &[String]) -> String {
    let mut out = String::new();
    for word in s.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let name = word.trim_end_matches(|c: char| !c.is_alphanumeric());
        match crate::order_skills::ratings().iter().position(|k| *k == name).and_then(|k| labels.get(k)).filter(|l| !l.is_empty()) {
            Some(l) => out.extend([l.as_str(), &word[name.len()..]]),
            None => out.push_str(word),
        }
    }
    out
}

/// The hood card's own names of the ratings.
fn labels() -> Vec<String> {
    crate::org_rec::lt_card().map_or(Vec::new(), |c| c.skill_labels.iter().map(|l| l.1.trim().trim_end_matches(':').to_string()).collect())
}

/// Names by the Front table's classes, each list in name order.
#[derive(Default)]
struct Cover<'a> {
    good: Vec<&'a str>,
    fair: Vec<&'a str>,
    poor: Vec<&'a str>,
}

fn graded<'a>(pairs: impl Iterator<Item = (Option<&'a u8>, &'a str)>) -> Cover<'a> {
    let mut c = Cover::default();
    for (class, name) in pairs {
        match class {
            Some(2) => c.good.push(name),
            Some(1) => c.fair.push(name),
            Some(0) => c.poor.push(name),
            _ => {}
        }
    }
    for l in [&mut c.good, &mut c.fair, &mut c.poor] {
        l.sort_by_key(|n| n.to_lowercase());
    }
    c
}

/// The shops that hide operation `op`.
fn cover(t: &Tables, op: usize) -> Cover<'_> {
    graded(fronts::shops(t).map(|id| (t.business_suspicion.rows[id].get(op), t.economics.businesses[id].name.as_str())))
}

/// The operations that shop `id` hides.
fn hidden(t: &Tables, id: usize) -> Cover<'_> {
    graded((0..operations(t)).map(|op| (t.business_suspicion.rows[id].get(op), t.illegal_economics[op].name.as_str())))
}

/// How well a shop's name answers a search: 0 it starts so, 1 one of its words does, 2 it has every word typed, and
/// 3, for want of better, one of them. Capitals, spaces and signs do not count.
fn answers(name: &str, typed: &str) -> Option<u8> {
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let (name, typed) = (words(name), words(typed));
    if typed.is_empty() {
        return Some(0);
    }
    let whole = typed.concat();
    if let Some(k) = (0..name.len()).find(|&k| name[k..].concat().starts_with(&whole)) {
        return Some(k.min(1) as u8);
    }
    // the middle of a word counts from three letters on
    let long = |w: &str| w.chars().count() >= 3;
    let has = |w: &String| name.iter().any(|n| n.starts_with(w) || long(w) && n.contains(w));
    if typed.iter().all(has) {
        return Some(2);
    }
    typed.iter().any(|w| long(w) && has(w)).then_some(3)
}

/// The shops that answer a search, the best first, then in name order.
fn matching(t: &Tables, typed: &str) -> Vec<usize> {
    let name = |id: usize| t.economics.businesses[id].name.as_str();
    let mut found: Vec<_> = fronts::shops(t).filter_map(|id| Some((answers(name(id), typed)?, name(id).to_lowercase(), id))).collect();
    found.sort();
    if found.first().is_some_and(|f| f.0 < 3) {
        found.retain(|f| f.0 < 3);
    }
    found.into_iter().map(|f| f.2).collect()
}

/// How many operations have a column of ratings.
fn operations(t: &Tables) -> usize {
    t.illegal_economics.len().min(formats::tables::crime::BusinessSuspicion::COLS)
}

/// The operations whose crime has a base suspicion that `reset_value`'s byte arithmetic does not wrap.
fn measurable(t: &Tables) -> impl Iterator<Item = usize> + '_ {
    (0..operations(t)).filter(|&op| t.crimes.get(crime_index(op as u8)).is_some_and(|c| (1..=63).contains(&c.suspicion)))
}

/// What a working front of rating `class` leaves of an operation's base suspicion, in percent of no front at all;
/// `None` when no pairing of the loaded tables has that class.
fn left(t: &Tables, class: u8) -> Option<i32> {
    measurable(t).find_map(|op| {
        let id = fronts::shops(t).find(|&id| t.business_suspicion.rows[id][op] == class)?;
        let with = reset_value(t, op as u8, Front::Legal { state: 0, business: id as u8 })?;
        Some(100 * i32::from(with) / i32::from(reset_value(t, op as u8, Front::None)?))
    })
}

fn left_text(percent: i32) -> String {
    match percent {
        25 => "a quarter".into(),
        50 => "half".into(),
        100 => "all of it".into(),
        p => format!("{p}%"),
    }
}

/// The operations a house in good order hides better than no front does.
fn housing(t: &Tables) -> String {
    measurable(t)
        .filter(|&op| reset_value(t, op as u8, Front::Kind9 { state: 0 }) < reset_value(t, op as u8, Front::None))
        .map(|op| t.illegal_economics[op].name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Close,
    Operation(usize),
    /// The search of Fronts, its cross, and a shop it found.
    Find,
    Clear,
    Shop(usize),
    /// Turn to this section.
    Section(usize),
    /// A row of the section's table.
    Row(usize),
    /// Turn sheet 0 (the tips), 1 (the clipped sheet) or 2 (the letter, or the shops found) by so many rows.
    Scroll(usize, i32),
}

/// One row of a sheet: pieces of text at an indent (frame pixels), and a star in the margin.
#[derive(Clone, Debug, Default)]
struct Row {
    star: Option<usize>,
    cells: Vec<(i32, u32, String)>,
}

/// A sheet of paper whose text may be longer than it: the first row shown, the rows there are and fit, and its place.
#[derive(Clone, Copy, Debug, Default)]
struct Sheet {
    top: i32,
    rows: i32,
    fit: i32,
    at: (i32, i32, i32, i32),
    /// The widest row (a test checks it).
    #[cfg(test)]
    wide: i32,
}

impl Sheet {
    fn scroll(&mut self, by: i32) {
        self.top = (self.top + by).min(self.rows - self.fit).max(0);
    }
}

/// The search for a shop: what is typed, the shops found when it was drawn last, and the one ringed (the first after
/// every letter).
#[derive(Debug, Default)]
struct Find {
    typed: String,
    list: Vec<usize>,
    shop: Option<usize>,
}

pub struct Book {
    pages: Vec<Page>,
    /// The open section, the operation ringed in Fronts and the table row ringed in the others.
    section: usize,
    op: usize,
    row: usize,
    /// Fronts shows its search instead of the operations.
    find: Option<Find>,
    sheets: [Sheet; 3],
    /// A remark was too long for its place.
    #[cfg(test)]
    cut: bool,
    hits: Vec<(i32, i32, i32, i32, Hit)>,
    /// The part of the frame it covers, as drawn last.
    area: (i32, i32, i32, i32),
}

/// The book in [`Ui`]: open or not, and whether the held left button was pressed on it (its release is then the book's
/// too, also when the press closed it).
#[derive(Default)]
pub struct State {
    open: Option<Book>,
    held: bool,
}

fn within((x, y, w, h): (i32, i32, i32, i32), px: i32, py: i32) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

impl State {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// The open book lies over UI-layer point (x, y).
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.open.as_ref().is_some_and(|b| within(b.area, x, y))
    }

    /// Over one of the book's buttons (the cursor).
    pub fn over(&self, x: i32, y: i32) -> bool {
        self.open.as_ref().is_some_and(|b| b.hit(x, y).is_some())
    }

    /// The end of a press the book took: true when the release is not for the windows under it.
    pub fn release(&mut self) -> bool {
        std::mem::take(&mut self.held) || self.is_open()
    }

    /// The mouse wheel over a sheet, `n` notches.
    pub fn wheel(&mut self, x: i32, y: i32, n: i32) {
        if let Some(s) = self.open.as_mut().and_then(|b| b.sheets.iter_mut().find(|s| within(s.at, x, y))) {
            s.scroll(-3 * n);
        }
    }
}

/// The book's icon under UI-layer point (x, y), with nothing in front of it that takes the mouse.
pub fn on_icon(ui: &Ui, art: &Art, x: i32, y: i32) -> bool {
    ui.rival.is_none()
        && ui.help_win.as_ref().and_then(|h| h.zone(x, y)).is_none()
        && ui.organiser.as_ref().is_some_and(|o| o.on_book(x, y) && !o.box_open() && !o.busy() && !o.wins_at(art, x, y))
}

/// A left press at UI-layer point (x, y): true when the book or its icon took it. A press on the tabs around the open
/// book closes it and goes on to them.
pub fn press(ui: &mut Ui, art: &Art, rules: &CityRules, x: i32, y: i32) -> bool {
    let icon = on_icon(ui, art, x, y);
    ui.book.held = false;
    match &mut ui.book.open {
        Some(b) if within(b.area, x, y) => match b.hit(x, y) {
            Some(Hit::Close) => ui.book.open = None,
            Some(Hit::Operation(op)) => {
                b.op = op;
                b.sheets[1].top = 0;
            }
            Some(Hit::Row(row)) => {
                b.row = row;
                b.sheets[1].top = 0;
            }
            Some(Hit::Find) if b.find.is_none() => b.search(Some(Find::default())),
            Some(Hit::Find) => {}
            Some(Hit::Clear) => b.search(None),
            Some(Hit::Shop(id)) => b.pick(id),
            Some(Hit::Section(k)) => b.turn_to(k),
            Some(Hit::Scroll(sheet, by)) => b.sheets[sheet].scroll(by),
            None => {}
        },
        Some(_) => {
            ui.book.open = None;
            if !icon {
                return false;
            }
        }
        None if icon => {
            ui.book.open = Some(Book::new(crate::org_art::game_dir(), &|id| is_on(rules, id)));
            ui.help = false;
        }
        None => return false,
    }
    ui.book.held = true;
    // no drag of the window under it starts
    ui.left_held = false;
    true
}

/// A key while the book is open: Esc ends the search or closes the book, Left and Right turn to the section before and
/// after, Up, Down, PgUp and PgDn go through the shops found, the others wait. True when the key was the book's.
pub fn key(ui: &mut Ui, k: u32) -> bool {
    let Some(b) = &mut ui.book.open else { return false };
    let n = b.pages.len().max(1);
    match k & 0xFFFF {
        0x1B if b.find.is_some() => b.search(None),
        0x1B => ui.book.close(),
        0x26 => b.step(-1),
        0x28 => b.step(1),
        0x21 => b.step(-(SHOP_LINES as i32)),
        0x22 => b.step(SHOP_LINES as i32),
        0x25 => b.turn_to((b.section + n - 1) % n),
        0x27 => b.turn_to((b.section + 1) % n),
        _ => {}
    }
    true
}

/// A typed character while the book is open: in Fronts it goes to the search, and the first one starts it. True when
/// the character was the book's.
pub fn typed(ui: &mut Ui, c: u32) -> bool {
    let Some(b) = &mut ui.book.open else { return false };
    let Some(c) = char::from_u32(c).filter(|_| b.pages.get(b.section).is_some_and(|p| p.key == FRONTS)) else { return true };
    let mut typed = b.find.as_ref().map_or(String::new(), |s| s.typed.clone());
    if c == '\u{8}' {
        if typed.pop().is_none() {
            return true;
        }
    } else if c.is_control() || typed.chars().count() >= TYPED || c == ' ' && (typed.is_empty() || typed.ends_with(' ')) {
        return true;
    } else {
        typed.push(c);
    }
    b.search(Some(Find { typed, ..Find::default() }));
    true
}

pub fn draw(f: &mut Frame, art: &Art, t: &Tables, book: &mut State) {
    let (Some(b), Some(oa)) = (&mut book.open, org_art::get()) else { return };
    let (small, clip) = (f.small, f.clip);
    b.draw(f, art, oa, t);
    (f.small, f.clip) = (small, clip);
}

/// Draws the icon in the organiser's corner (book origin `ox`, `oy`); returns its place in frame pixels.
pub fn draw_icon(f: &mut Frame, ox: i32, oy: i32) -> (i32, i32, i32, i32) {
    let small = std::mem::replace(&mut f.small, false);
    let (w, h) = black_book_icon::SIZES[usize::from(small)];
    let (x, y) = if small { (ox + 9, oy + 3) } else { (ox + 12, oy + 4) };
    for (i, p) in black_book_icon::pixels(small).iter().enumerate() {
        stain(f, x + i as i32 % w, y + i as i32 / w, u32::from_be_bytes([0, p[0], p[1], p[2]]), p[3]);
    }
    f.small = small;
    (x, y, w, h)
}

/// Mixes `colour` into a pixel, `cover` of 255 parts.
fn stain(f: &mut Frame, x: i32, y: i32, colour: u32, cover: u8) {
    if cover == 0 || x < 0 || y < 0 || x >= f.w || y >= f.h {
        return;
    }
    let (under, a) = (f.px[(y * f.w + x) as usize], u32::from(cover));
    let mix = |shift: u32| (((colour >> shift & 255) * a + (under >> shift & 255) * (255 - a)) / 255) << shift;
    f.fill(x, y, 1, 1, mix(16) | mix(8) | mix(0));
}

/// Lays a drawing `w` pixels wide on the paper.
fn lay(f: &mut Frame, (x, y): (i32, i32), w: i32, lead: &[u8], colour: u32) {
    for (i, &cover) in lead.iter().enumerate() {
        stain(f, x + i as i32 % w, y + i as i32 / w, colour, cover);
    }
}

/// What the page is drawn with: places are given in the organiser's 800 x 600 coordinates and become frame pixels here
/// (times 4/5 with the 640 set, whose pictures are smaller); everything drawn is in frame pixels.
struct Desk<'a> {
    oa: &'a OrgArt,
    art: &'a Art,
    /// The organiser's own lettering at this size.
    font: &'a [Sprite],
    /// Its line height, tighter than the game's lists.
    line: i32,
    small: bool,
    ox: i32,
    oy: i32,
    ink: u32,
    names: u32,
    red: u32,
}

impl Desk<'_> {
    fn n(&self, v: i32) -> i32 {
        if self.small { v * 4 / 5 } else { v }
    }

    fn at(&self, x: i32, y: i32) -> (i32, i32) {
        (self.ox + self.n(x), self.oy + self.n(y))
    }

    /// Draws a piece with its box at (x, y); returns the box (zero size when the art lacks it).
    fn put(&self, f: &mut Frame, piece: (u8, u16), (x, y): (i32, i32)) -> (i32, i32, i32, i32) {
        let Some(s) = self.oa.sprite(piece.0, piece.1) else { return (x, y, 0, 0) };
        f.sprite(&self.oa.rgb, s, x - i32::from(s.x), y - i32::from(s.y));
        (x, y, i32::from(s.w), i32::from(s.h))
    }

    /// The newspaper's headline letters, or its smaller ones when `s` is wider than `w`; returns the height.
    fn headline(&self, f: &mut Frame, x: i32, y: i32, w: i32, s: &str) -> i32 {
        let s = s.to_uppercase();
        let (big, gap) = self.art.sp(Sp::Headline);
        if Frame::ctext_width_sp(big, gap, &s) <= w {
            return self.print(f, Sp::Headline, x, y, &s);
        }
        let (font, gap) = self.art.sp(Sp::Leader);
        self.leader(f, x, y, &shorten_sp(font, gap, &s, w))
    }

    fn leader(&self, f: &mut Frame, x: i32, y: i32, s: &str) -> i32 {
        self.print(f, Sp::Leader, x, y, s)
    }

    fn print(&self, f: &mut Frame, which: Sp, x: i32, y: i32, s: &str) -> i32 {
        let (font, spacing) = self.art.sp(which);
        f.sp_text(which, font, spacing, &self.oa.rgb, x, y, s, 0);
        self.tall(which)
    }

    /// The height of the capitals of a newspaper font, with a little air.
    fn tall(&self, which: Sp) -> i32 {
        self.art.sp(which).0.get(usize::from(b'E')).map_or(16, |g| i32::from(g.h.max(g.frame_h.min(g.h + 4)))) + 2
    }

    /// Hangs the clipped sheet at `y`, headed `title`; returns the place for its rows and the edge of the paper.
    fn hang(&self, f: &mut Frame, y: i32, title: &str) -> ((i32, i32, i32, i32), i32) {
        let end = self.at(0, SHEET_TOP).1 + self.oa.sprite(CLIPPED_SHEET.0, CLIPPED_SHEET.1).map_or(0, |s| i32::from(s.h));
        f.set_clip(0, 0, f.w, end);
        let (x, y, w, h) = self.put(f, CLIPPED_SHEET, self.at(438, y));
        f.reset_clip();
        let edge = x + w;
        let (x, w) = (x + w * 34 / 277, w * 226 / 277);
        let top = y + h * 26 / 350;
        let top = top + self.headline(f, x, top, w + self.n(18), title) + self.n(6);
        ((x, top, w, end.min(y + h) - h * 12 / 350 - top), edge)
    }

    /// The place of a ring round `w` pixels of writing in `font` at (x, y): clear of its capitals and its tails.
    fn round(&self, font: &[Sprite], (x, y): (i32, i32), w: i32) -> (i32, i32, i32, i32) {
        let edge = |c: u8, foot: bool| font.get(usize::from(c)).map(|g| i32::from(g.y) + if foot { i32::from(g.h) } else { 0 });
        let (top, foot) = (edge(b'L', false).unwrap_or(0) - 3, edge(b'g', true).unwrap_or(self.line) + 2);
        (x - 8, y + top, w + 16, foot - top)
    }

    /// The middle of the small letters under the top of a line.
    fn mid(&self) -> i32 {
        self.font.get(usize::from(b'n')).map_or(self.line / 2, |g| i32::from(g.y) + i32::from(g.h) / 2)
    }

    /// A line in red with a star (0) or a half star (1), clear of it: it keeps its size.
    fn starred(&self, rows: &mut Vec<Row>, star: usize, s: String) {
        rows.push(Row { star: Some(star), cells: vec![(22, self.red, s)] });
    }

    /// Names as rows, in two columns where they leave room for them within `w`.
    fn names(&self, rows: &mut Vec<Row>, w: i32, names: &[&str]) {
        let widest = |l: &[&str]| l.iter().map(|s| Frame::ctext_width(self.font, s)).max().unwrap_or(0);
        let (one, two) = names.split_at(names.len().div_ceil(2));
        let second = (widest(one) + 10).max(w / 2);
        let (one, two) = if second + widest(two) <= w { (one, two) } else { (names, &[][..]) };
        for (i, s) in one.iter().enumerate() {
            if two.is_empty() && Frame::ctext_width(self.font, s) > w {
                self.flow(rows, w, 0, s);
                continue;
            }
            let mut cells = vec![(0, self.ink, s.to_string())];
            cells.extend(two.get(i).map(|s| (second, self.ink, s.to_string())));
            rows.push(Row { star: None, cells });
        }
    }

    /// `s` flowed to `w` as rows; the first `lead` letters in red.
    fn flow(&self, rows: &mut Vec<Row>, w: i32, lead: usize, s: &str) {
        let mut left = lead;
        for (l, _) in flow(self.font, s, w) {
            let cut = l.char_indices().filter(|c| c.1 != ' ').nth(left).map_or(l.len(), |c| c.0);
            left -= l[..cut].chars().filter(|&c| c != ' ').count();
            let x = Frame::ctext_width(self.font, &l[..cut]);
            let cells = vec![(0, self.red, l[..cut].to_string()), (x, self.ink, l[cut..].to_string())];
            rows.push(Row { star: None, cells });
        }
    }
}

/// A ring round a word, as if drawn with a red pencil: it does not quite meet itself. Its ends are full, not pointed,
/// so that it passes outside the first and last letters.
fn pencil_ring(f: &mut Frame, ink: u32, (x, y, w, h): (i32, i32, i32, i32)) {
    let (cx, cy) = (f64::from(2 * x + w) / 2.0, f64::from(2 * y + h) / 2.0);
    let full = |v: f64| v.signum() * v.abs().powf(0.6);
    // the stroke winds in by two pixels on its way round
    let at = |t: f64| {
        let a = -2.2 + 6.65 * t;
        (cx + full(a.cos()) * (f64::from(w) / 2.0 - 2.0 * t), cy + full(a.sin()) * (f64::from(h) / 2.0 - 2.0 * t), a.sin() > -0.3)
    };
    let steps = 2 * (w + h);
    let mut last = at(0.0);
    for i in 1..=steps {
        let next = at(f64::from(i) / f64::from(steps));
        let (dx, dy) = (next.0 - last.0, next.1 - last.1);
        let dots = dx.abs().max(dy.abs()).ceil().max(1.0);
        for k in 0..dots as i32 {
            let part = f64::from(k) / dots;
            let (px, py) = ((last.0 + dx * part).round() as i32, (last.1 + dy * part).round() as i32);
            f.fill(px, py, 1, if next.2 { 2 } else { 1 }, ink);
        }
        last = next;
    }
}

impl Book {
    /// The book, worded for the switches that are `on`.
    fn new(g: Option<&formats::GameDir>, on: &dyn Fn(&str) -> bool) -> Book {
        let (mut pages, names) = (pages(g, on), labels());
        for p in &mut pages {
            let tips = p.tips.iter_mut().flat_map(|t| [&mut t.0, &mut t.1]);
            for s in [&mut p.remark, &mut p.ask].into_iter().chain(tips).chain(&mut p.head).chain(p.rows.iter_mut().flatten()) {
                *s = spell(s, &names);
            }
        }
        Book { pages, section: 0, op: 0, row: 0, find: None, sheets: Default::default(), #[cfg(test)] cut: false, hits: Vec::new(), area: (0, 0, 0, 0) }
    }

    /// Opens section `k` at its top; the open one only without its search.
    fn turn_to(&mut self, k: usize) {
        if self.find.is_some() {
            self.search(None);
        }
        if k != self.section && k < self.pages.len() {
            (self.section, self.row, self.sheets) = (k, 0, Default::default());
        }
    }

    /// Starts, changes or ends the search of Fronts.
    fn search(&mut self, find: Option<Find>) {
        self.find = find;
        (self.sheets[1].top, self.sheets[2].top) = (0, 0);
    }

    /// Rings a shop the search found.
    fn pick(&mut self, id: usize) {
        if let Some(find) = &mut self.find {
            find.shop = Some(id);
            self.sheets[1].top = 0;
        }
    }

    /// Rings the shop `by` places on in the list, and turns the list to it.
    fn step(&mut self, by: i32) {
        let Some(find) = &self.find else { return };
        let Some(at) = find.list.iter().position(|&id| Some(id) == find.shop) else { return };
        let to = (at as i32 + by).clamp(0, find.list.len() as i32 - 1);
        self.pick(find.list[to as usize]);
        let s = &mut self.sheets[2];
        s.top = s.top.clamp((to + 1 - s.fit).max(0), to);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        // the last drawn lies on top
        self.hits.iter().rev().find(|h| within((h.0, h.1, h.2, h.3), x, y)).map(|h| h.4)
    }

    /// Two fresh pages in the organiser's own binder, over whatever page it is on.
    fn draw(&mut self, f: &mut Frame, art: &Art, oa: &OrgArt, t: &Tables) {
        self.hits.clear();
        self.op = self.op.min(operations(t).saturating_sub(1));
        let small = org_art::small();
        let (ox, oy) = if small { (0, 0) } else { ((f.w - 800) / 2, (f.h - 600) / 2) };
        f.small = small;
        let (x, y, w, h) = AREA;
        // the binder's edges, up to the corner the streets button lies in
        for (x0, y0, x1, y1) in [(x, y, 60, y + h), (740, y, 786, 550), (x, 560, x + w, y + h)] {
            f.set_clip(ox + x0, oy + y0, ox + x1, oy + y1);
            oa.book(f, ox, oy);
        }
        f.reset_clip();
        oa.draw(f, LEFT_PAGE.0, LEFT_PAGE.1, ox + 55, oy + 48);
        oa.draw(f, RIGHT_PAGE.0, RIGHT_PAGE.1, ox + 409, oy + 48);
        f.small = false;

        art.use_org_font.set(!small);
        art.use_compact_font.set(small);
        let ink = |i: u8| oa.ink(i);
        let desk = Desk {
            oa,
            art,
            font: art.glyphs(),
            line: if small { 14 } else { 16 },
            small,
            ox,
            oy,
            ink: ink(org_art::ink::TEXT),
            names: ink(org_art::ink::LIST),
            red: ink(org_art::ink::HIGHLIGHT),
        };
        let (ax, ay) = desk.at(x, y);
        self.area = (ax, ay, desk.n(w), desk.n(h));
        let r = desk.put(f, CLOSE, desk.at(690, 54));
        self.hits.push((r.0, r.1, r.2, r.3, Hit::Close));
        if let Some(page) = self.pages.get(self.section).cloned() {
            self.heading(f, &desk, &page);
            if page.key == FRONTS {
                self.fronts_left(f, &desk, t, &page);
                self.fronts_right(f, &desk, t);
            } else {
                self.letter(f, &desk, &page);
                self.table(f, &desk, &page);
            }
            self.contents(f, &desk);
        }
        art.use_org_font.set(false);
        art.use_compact_font.set(false);
    }

    /// Lays `rows` on sheet `k` within `at`, with the brass arrows at `edge`, beside the paper, when they are more than fit.
    fn sheet(&mut self, f: &mut Frame, d: &Desk, k: usize, at: (i32, i32, i32, i32), edge: i32, rows: &[Row]) {
        let s = &mut self.sheets[k];
        (s.rows, s.fit, s.at) = (rows.len() as i32, (at.3 / d.line).max(1), at);
        s.scroll(0);
        #[cfg(test)]
        {
            s.wide = rows.iter().flat_map(|r| &r.cells).map(|c| c.0 + Frame::ctext_width(d.font, &c.2)).max().unwrap_or(0);
        }
        let s = *s;
        f.set_clip(at.0, at.1, at.0 + at.2, at.1 + at.3);
        for (i, r) in rows.iter().skip(s.top as usize).take(s.fit as usize).enumerate() {
            let y = at.1 + i as i32 * d.line;
            if let Some(star) = r.star.and_then(|k| d.art.bw.get(STARS[k])) {
                f.sprite(&d.art.rgb, star, at.0, y);
            }
            for (x, ink, s) in &r.cells {
                f.ctext(d.font, *ink, at.0 + x, y, s);
            }
        }
        f.reset_clip();
        self.arrows(f, d, k, edge, s.fit - 1);
    }

    /// The brass arrows of sheet `k` at `edge`, which turn it by so many rows; none when all of them show.
    fn arrows(&mut self, f: &mut Frame, d: &Desk, k: usize, edge: i32, by: i32) {
        let s = self.sheets[k];
        if s.rows > s.fit {
            for (piece, dy, by) in [(ARROW_UP, 60, -by), (ARROW_DOWN, 30, by)] {
                let r = d.put(f, piece, (edge, s.at.1 + s.at.3 - d.n(dy)));
                self.hits.push((r.0, r.1, r.2, r.3, Hit::Scroll(k, by)));
            }
        }
    }

    /// The top of the left page: the old boss's drawing for the section, its title and his remark. A pack's section
    /// without a drawing starts at the edge of the page.
    fn heading(&mut self, f: &mut Frame, d: &Desk, page: &Page) {
        let side = if page.key == FRONTS { DRAWING_FRONTS } else { DRAWING[usize::from(d.small)] };
        let mut left = 70;
        if let Some(lead) = sketch::drawing(&page.key, d.n(side)) {
            lay(f, d.at(58, 50), d.n(side), &lead, GRAPHITE);
            left = 64 + side;
        }
        let (x, y) = d.at(left, 54);
        let w = d.n(364 - left);
        let mut y = y + d.headline(f, x, y, w, &page.title) + d.n(6);
        let end = d.at(0, 50 + side).1;
        for (l, _) in flow(d.font, &page.remark, w) {
            if y + d.line > end {
                #[cfg(test)]
                (self.cut = true);
                break;
            }
            f.ctext(d.font, d.red, x, y, &l);
            y += d.line;
        }
    }

    /// The foot of the left page: the sections, the open one ringed.
    fn contents(&mut self, f: &mut Frame, d: &Desk) {
        let (x, y) = d.at(74, 551);
        let n = self.pages.len() as i32;
        let room = d.n(296);
        let titles: Vec<&str> = self.pages.iter().map(|p| p.title.as_str()).collect();
        let (big, spacing) = d.art.sp(Sp::Leader);
        let wide = |s: &str| Frame::ctext_width_sp(big, spacing, s);
        let small = titles.iter().map(|s| wide(s)).sum::<i32>() + (n - 1) * d.n(18) > room;
        let widths: Vec<i32> = titles.iter().map(|s| if small { Frame::ctext_width(d.font, s) } else { wide(s) }).collect();
        // what the names leave is shared between them; when they need more than there is, the longest are shortened
        let spare = room - widths.iter().sum::<i32>();
        let gap = if n > 1 { (spare / (n - 1)).clamp(GAP, d.n(40)) } else { 0 };
        let most = (1..=room).rev().find(|&m| widths.iter().map(|&w| w.min(m)).sum::<i32>() + (n - 1) * GAP <= room).unwrap_or(1);
        let (mut x, tall) = (x, if small { d.line } else { d.tall(Sp::Leader) });
        for (k, (title, w)) in titles.into_iter().zip(widths).enumerate() {
            let w = w.min(most);
            if small {
                f.ctext(d.font, if k == self.section { d.red } else { d.names }, x, y, &shorten(d.font, title, w));
            } else {
                d.leader(f, x, y, title);
            }
            if k == self.section {
                pencil_ring(f, d.red, d.round(if small { d.font } else { big }, (x, y), w));
            }
            self.hits.push((x - gap / 2, y - 4, w + gap, tall + 6, Hit::Section(k)));
            x += w + gap;
        }
    }

    /// The notepaper at the foot of the left page with the tips that have a coloured start (`all`: every one).
    fn tips(&mut self, f: &mut Frame, d: &Desk, page: &Page, housing: &str, all: bool) {
        let (x, y, w, h) = d.put(f, NOTEPAPER, d.at(62, 328));
        let at = (x + w * 41 / 255, y + h * 24 / 213, w * 208 / 255, h * 184 / 213);
        let mut rows = Vec::new();
        for (lead, rest) in page.tips.iter().filter(|t| all || !t.0.is_empty()) {
            if rest.contains("{housing}") && housing.is_empty() {
                continue;
            }
            let text = format!("{lead} {}", rest.replace("{housing}", housing));
            d.flow(&mut rows, at.2, lead.chars().filter(|&k| k != ' ').count(), text.trim());
        }
        self.sheet(f, d, 0, at, x + w, &rows);
    }

    /// The left page of a section with a table: what the old boss wrote on it, and his tips.
    fn letter(&mut self, f: &mut Frame, d: &Desk, page: &Page) {
        let (x, y) = d.at(70, 57 + DRAWING[usize::from(d.small)]);
        let at = (x, y, d.n(290), d.at(0, 326).1 - y);
        let mut rows = Vec::new();
        for (_, text) in page.tips.iter().filter(|t| t.0.is_empty()) {
            if !rows.is_empty() {
                rows.push(Row::default());
            }
            d.flow(&mut rows, at.2, 0, text);
        }
        self.sheet(f, d, 2, at, x + at.2 + 2, &rows);
        self.tips(f, d, page, "", false);
    }

    /// The right page of a section with a table: the first two columns as a list, and the ringed row in full.
    fn table(&mut self, f: &mut Frame, d: &Desk, page: &Page) {
        let (x, y) = d.at(436, 54);
        d.leader(f, x, y, &page.ask);
        self.row = self.row.min(page.rows.len().saturating_sub(1));
        let Some(open) = page.rows.get(self.row) else { return };
        let room = d.n(292);
        let first = page.rows.iter().map(|r| Frame::ctext_width(d.font, &r[0])).max().unwrap_or(0).min(room / 2);
        let mid = d.mid();
        for (k, r) in page.rows.iter().enumerate() {
            let (x, y) = d.at(446, 88 + 18 * k as i32);
            let name = shorten(d.font, &r[0], first);
            f.ctext(d.font, if k == self.row { d.red } else { d.names }, x, y, &name);
            let second = x + first + d.n(16);
            f.ctext(d.font, d.ink, second, y, &shorten(d.font, &r[1], x + room - second));
            if k == self.row {
                pencil_ring(f, d.red, d.round(d.font, (x, y), Frame::ctext_width(d.font, &name)));
            }
            self.hits.push((x - 6, y + mid - d.n(9), room, d.n(18), Hit::Row(k)));
        }

        let (at, edge) = d.hang(f, 96 + 18 * page.rows.len() as i32, &open[0]);
        let mut rows = Vec::new();
        for (name, cell) in page.head.iter().zip(open).skip(1) {
            if !rows.is_empty() {
                rows.push(Row::default());
            }
            d.flow(&mut rows, at.2, usize::MAX, name);
            d.flow(&mut rows, at.2, 0, cell);
        }
        self.sheet(f, d, 1, at, edge, &rows);
    }

    /// The rest of the left page of Fronts: what each kind of front leaves of the suspicion, and the tips.
    fn fronts_left(&mut self, f: &mut Frame, d: &Desk, t: &Tables, page: &Page) {
        let bars: Vec<_> = [("Good front", 2), ("Fair front", 1), ("Poor front", 0)]
            .into_iter()
            .filter_map(|(name, class)| Some((name, left(t, class)?)))
            .collect();
        if !bars.is_empty() {
            let (x, y) = d.at(70, 183);
            d.leader(f, x, y, "Base suspicion left on a racket");
            let size = (d.n(112), d.n(20));
            for (k, (name, percent)) in bars.into_iter().chain([("No front", 100)]).enumerate() {
                let (bx, y) = d.at(154, 214 + 27 * k as i32);
                let half = (size.1 - d.line) / 2;
                f.ctext(d.font, d.ink, x, y + half, name);
                let [edge, fill] = sketch::bar(size, percent, k);
                lay(f, (bx, y), size.0, &fill, d.red);
                lay(f, (bx, y), size.0, &edge, GRAPHITE);
                f.ctext(d.font, d.ink, bx + size.0 + d.n(10), y + half, &left_text(percent));
            }
        }

        self.tips(f, d, page, &housing(t), true);
    }

    /// The right page of Fronts: the search, the operations, one of them ringed, and the shops that hide it; while
    /// something is searched, the shops found and what the ringed one hides.
    fn fronts_right(&mut self, f: &mut Frame, d: &Desk, t: &Tables) {
        let (x, y) = d.at(436, 48);
        d.leader(f, x, y, if self.find.is_some() { "What does it hide?" } else { "What are you hiding?" });
        let n = operations(t);
        if n == 0 {
            return;
        }
        self.search_line(f, d);
        if self.find.is_some() {
            return self.shops(f, d, t);
        }
        let tall = n.div_ceil(2);
        let names: Vec<_> = (0..n).map(|op| (t.illegal_economics[op].name.as_str(), Hit::Operation(op))).collect();
        self.list(f, d, &names, tall, (d.n(146), d.n(292)), Hit::Operation(self.op));
        let (at, edge) = d.hang(f, LIST.0 + LIST.1 * tall as i32 + 6, &t.illegal_economics[self.op].name);
        let rows = answer(d, at.2, &cover(t, self.op));
        self.sheet(f, d, 1, at, edge, &rows);
    }

    /// The box to type a shop's name in, with a cross at its end to be done with it.
    fn search_line(&mut self, f: &mut Frame, d: &Desk) {
        let (x, y) = d.at(440, 84);
        let (w, h) = (d.n(244), d.n(20));
        lay(f, (x, y), w, &sketch::bar((w, h), 0, 4)[0], GRAPHITE);
        self.hits.push((x, y, w, h, Hit::Find));
        lay(f, (x + 4, y), h, &sketch::glass(h), GRAPHITE);
        let (tx, ty) = (x + h + 6, y + h / 2 - d.mid() + 1);
        let Some(find) = &self.find else {
            f.ctext(d.font, d.names, tx, ty, "Find a business");
            return;
        };
        // the end of a long name
        let room = x + w - h - 6 - tx;
        let from = find.typed.char_indices().map(|c| c.0).find(|&c| Frame::ctext_width(d.font, &find.typed[c..]) <= room);
        let end = f.ctext(d.font, d.ink, tx, ty, &find.typed[from.unwrap_or(0)..]);
        f.fill(end + 1, y + 4, 1, h - 8, d.red);
        lay(f, (x + w - h - 2, y), h, &sketch::cross(h), d.red);
        self.hits.push((x + w - h - 2, y, h, h, Hit::Clear));
    }

    /// The shops the search found, and the sheet of the ringed one.
    fn shops(&mut self, f: &mut Frame, d: &Desk, t: &Tables) {
        let Some(find) = &mut self.find else { return };
        find.list = matching(t, &find.typed);
        find.shop = find.shop.filter(|id| find.list.contains(id)).or(find.list.first().copied());
        let (x, y) = d.at(446, LIST.0);
        let room = d.n(266);
        let Some(shop) = find.shop else {
            for (k, (l, _)) in flow(d.font, "No business by that name. Try a shorter word.", room).iter().enumerate() {
                f.ctext(d.font, d.ink, x, y + k as i32 * d.line, l);
            }
            (self.sheets[1], self.sheets[2]) = Default::default();
            return;
        };
        let name = |id: usize| t.economics.businesses[id].name.as_str();
        let s = &mut self.sheets[2];
        (s.rows, s.fit, s.at) = (find.list.len() as i32, 2 * SHOP_LINES as i32, (x - 6, y, room, d.n(LIST.1 * SHOP_LINES as i32)));
        s.scroll(0);
        let names: Vec<_> = find.list.iter().skip(s.top as usize).take(s.fit as usize).map(|&id| (name(id), Hit::Shop(id))).collect();
        self.list(f, d, &names, SHOP_LINES, (room / 2, room), Hit::Shop(shop));
        let (at, edge) = d.hang(f, LIST.0 + LIST.1 * SHOP_LINES as i32 + 6, name(shop));
        self.arrows(f, d, 2, edge, SHOP_LINES as i32);
        let rows = hides(d, at.2, &hidden(t, shop));
        self.sheet(f, d, 1, at, edge, &rows);
    }

    /// Names in two columns of `tall` lines, the chosen one ringed: the second column starts at `usual` of `room`
    /// unless its names need more.
    fn list(&mut self, f: &mut Frame, d: &Desk, names: &[(&str, Hit)], tall: usize, (usual, room): (i32, i32), chosen: Hit) {
        let widest = |part: &[(&str, Hit)]| part.iter().map(|n| Frame::ctext_width(d.font, n.0)).max().unwrap_or(0);
        let (first, second) = names.split_at(tall.min(names.len()));
        let [one, two] = columns(usual, room, widest(first), widest(second));
        let mid = d.mid();
        for (k, &(name, hit)) in names.iter().enumerate() {
            let (x, y) = d.at(446, LIST.0 + LIST.1 * (k % tall) as i32);
            let (x, w) = if k < tall { (x, one) } else { (x + one + GAP, two) };
            let name = &shorten(d.font, name, w);
            f.ctext(d.font, if hit == chosen { d.red } else { d.names }, x, y, name);
            if hit == chosen {
                let w = Frame::ctext_width(d.font, name);
                pencil_ring(f, d.red, d.round(d.font, (x, y), w));
            }
            self.hits.push((x - 6, y + mid - d.n(8), w + GAP - 2, d.n(LIST.1), hit));
        }
    }
}

/// Between two columns of names.
const GAP: i32 = 8;

/// The widths of the two columns: the second starts at `usual` unless its names need the room the first can spare.
fn columns(usual: i32, room: i32, one: i32, two: i32) -> [i32; 2] {
    let first = (room - GAP - two).max(one.min(room / 2 - GAP)).min(usual - GAP);
    [first, room - GAP - first]
}

/// `s`, ended with dots where it is wider than `w`.
fn shorten(font: &[Sprite], s: &str, w: i32) -> String {
    shorten_sp(font, crate::gfx::CTEXT_SPACING, s, w)
}

fn shorten_sp(font: &[Sprite], gap: i32, s: &str, w: i32) -> String {
    let mut out = s.to_string();
    while Frame::ctext_width_sp(font, gap, &out) > w && out.len() > 3 {
        let cut = out.trim_end_matches('.').char_indices().next_back().map_or(0, |c| c.0);
        out.truncate(cut);
        out.truncate(out.trim_end().len());
        out.push_str("...");
    }
    out
}

/// The shops that hide an operation, as rows of the clipped sheet.
fn answer(d: &Desk, w: i32, cover: &Cover) -> Vec<Row> {
    let mut rows = Vec::new();
    let count = |n: usize, kind: &str| match n {
        0 => format!("No {kind} fronts"),
        1 => format!("1 {kind} front"),
        n => format!("{n} {kind} fronts"),
    };
    d.starred(&mut rows, 0, count(cover.good.len(), "good"));
    // most shops will do: the ones to avoid are the shorter list
    let many = cover.good.len() > cover.fair.len() + cover.poor.len();
    if many {
        d.flow(&mut rows, w, 0, if cover.fair.is_empty() && cover.poor.is_empty() { "Any shop will do." } else { "All except those below." });
    } else {
        d.names(&mut rows, w, &cover.good);
    }
    if !cover.fair.is_empty() {
        rows.push(Row::default());
        d.starred(&mut rows, 1, count(cover.fair.len(), "fair"));
        d.flow(&mut rows, w, 0, &format!("{}.", cover.fair.join(", ")));
    }
    if !cover.poor.is_empty() {
        rows.push(Row::default());
        if many {
            d.flow(&mut rows, w, usize::MAX, "Stay away from these");
            d.flow(&mut rows, w, 0, &format!("{}.", cover.poor.join(", ")));
        } else {
            d.flow(&mut rows, w, usize::MAX, "Any other shop is poor cover.");
        }
    }
    rows
}

/// The operations a shop hides, as rows of the clipped sheet.
fn hides(d: &Desk, w: i32, hidden: &Cover) -> Vec<Row> {
    let mut rows = Vec::new();
    for (star, kind, names) in [(0, "Good", &hidden.good), (1, "Fair", &hidden.fair)] {
        if !names.is_empty() {
            if !rows.is_empty() {
                rows.push(Row::default());
            }
            d.starred(&mut rows, star, format!("{kind} front for"));
            d.names(&mut rows, w, names);
        }
    }
    if rows.is_empty() {
        d.flow(&mut rows, w, usize::MAX, "Poor cover for every racket.");
        d.flow(&mut rows, w, 0, "Don't hide anything here.");
    } else if !hidden.poor.is_empty() {
        rows.push(Row::default());
        d.flow(&mut rows, w, usize::MAX, "Poor cover for any other racket.");
    }
    rows
}

#[cfg(test)]
#[path = "black_book_tests.rs"]
mod tests;
