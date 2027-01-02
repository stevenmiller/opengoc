// SPDX-License-Identifier: GPL-3.0-or-later
//! Both pages use this run's organiser and newspaper fonts, including replacement packs.
//! A row is drawn and made clickable in one go, so the two cannot drift apart.
use super::{intel, Cmd, Data, Entry, Level, Place, Rect, State};
use super::super::{art::{self, BRASS, GREEN, INK, LEATHER, RED, UMBER}, Category};
use crate::gfx::{Art, Frame, Sp};
use formats::spr::Sprite;

const OCHRE: u32 = 0x814815;
const LIGHT: u32 = 0xfff4d6;
const RULE: u32 = 0xcbb993;
const PICK: u32 = 0xe9d3a3;

/// Some packs supply white newspaper lettering for a dark background.
/// Keep the font's shading if it already has dark strokes on paper.
fn headline_palette<'a>(pixels: &[u8], rgb: &'a [u32; 256]) -> &'a [u32; 256] {
    let dark = pixels.iter().any(|&index| {
        let c = rgb[index as usize];
        index != 0 && ((c >> 16) & 255) + ((c >> 8) & 255) + (c & 255) < 3 * 128
    });
    if dark { rgb } else { &[INK; 256] }
}

#[test]
fn white_heading_ink_changes_on_paper_but_shaded_ink_stays() {
    let mut rgb = [0xffffff; 256];
    rgb[0] = 0;
    rgb[2] = 0x302010;
    assert_eq!(headline_palette(&[0, 1], &rgb)[1], INK);
    assert_eq!(headline_palette(&[0, 1, 2], &rgb), &rgb);
}

/// The three parts of a week.
fn part(level: Level) -> (&'static str, u32) {
    match level {
        Level::Urgent => ("Trouble", RED),
        Level::Important => ("Needs attention", OCHRE),
        Level::Routine => ("For the record", GREEN),
    }
}

fn report_strip(e: &Entry, small: bool) -> String {
    let name = part(e.level).0;
    let time = e.time.as_deref().unwrap_or("At the close");
    // The week is already on the left. Keep room for the time at 640.
    if small { format!("{name} / {time}") } else { format!("{name}   /   Week {}   {time}", e.week) }
}

#[test]
fn small_report_strip_keeps_the_time_without_repeating_the_week() {
    let mut e = Entry::new(Level::Important, Category::Crew, "Report");
    e.week = 12;
    assert_eq!(report_strip(&e, true), "Needs attention / At the close");
    e.time = Some("Thu  Hour 12".into());
    assert_eq!(report_strip(&e, true), "Needs attention / Thu  Hour 12");
    assert!(report_strip(&e, false).contains("Week 12"));
}

fn fits(font: &[Sprite], text: &str, w: i32) -> usize {
    text.char_indices().map(|(i, c)| i + c.len_utf8()).take_while(|&end| {
        Frame::ctext_width(font, &text[..end]) <= w
    }).last().unwrap_or(0)
}

fn shorten<'a>(font: &[Sprite], text: &'a str, w: i32) -> std::borrow::Cow<'a, str> {
    if Frame::ctext_width(font, text) <= w { return text.into(); }
    let dots = "...";
    let end = fits(font, text, w - Frame::ctext_width(font, dots));
    format!("{}{dots}", text[..end].trim_end()).into()
}

/// Rare long single-word names must flow as well. Break only at character boundaries.
pub(super) fn lines(font: &[Sprite], text: &str, w: i32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.lines() {
        for (row, _) in crate::gfx::flow(font, paragraph, w) {
            let mut rest = row.as_str();
            while Frame::ctext_width(font, rest) > w {
                let cut = fits(font, rest, w);
                if cut == 0 { break; }
                out.push(rest[..cut].into());
                rest = &rest[cut..];
            }
            out.push(rest.into());
        }
    }
    out
}

fn text(f: &mut Frame, font: &[Sprite], rect: Rect, colour: u32, s: &str, centred: bool) {
    let Rect(x, y, w, h) = rect;
    let s = shorten(font, s, w);
    let ox = if centred { (w - Frame::ctext_width(font, &s)) / 2 } else { 0 };
    let base = font.get(b'H' as usize).map_or(6, |g| i32::from(g.y) + i32::from(g.h) / 2);
    let bottom = font.get(b'g' as usize).map_or(h, |g| i32::from(g.y) + i32::from(g.h));
    let dy = (h/2 - base).min(h - bottom);
    let clip = f.clip;
    f.clip = (clip.0.max(x), clip.1.max(y), clip.2.min(x + w), clip.3.min(y + h));
    f.ctext(font, colour, x + ox, y + dy, &s);
    f.clip = clip;
}

/// An envelope with a wax seal. Drawn at the same size on the map's toolbar and on the organiser.
fn envelope(f: &mut Frame, x: i32, y: i32) {
    f.fill(x + 1, y + 2, 22, 14, 0x2a1d12);
    f.fill(x, y, 22, 14, LIGHT);
    f.rect(x, y, 22, 14, BRASS);
    for i in 0..10 {
        for u in [x + i, x + 21 - i] {
            f.fill(u, y + 1 + i * 2 / 3, 1, 1, UMBER);
            f.fill(u, y + 12 - i * 2 / 3, 1, 1, BRASS);
        }
    }
    f.fill(x + 8, y + 6, 6, 4, RED);
    f.fill(x + 9, y + 5, 4, 6, RED);
    f.fill(x + 9, y + 6, 2, 1, 0xea8170);
}

fn tooltip(f: &mut Frame, font: &[Sprite], x: i32, y: i32, label: &str) {
    let w = (Frame::ctext_width(font, label) + 16).min(f.w);
    let (x, y) = (x.min(f.w - w - 4).max(0), if y > f.h - 42 { y - 30 } else { y + 18 });
    f.fill(x + 2, y + 2, w, 23, INK);
    f.fill(x, y, w, 23, LIGHT);
    f.rect(x, y, w, 23, UMBER);
    text(f, font, Rect(x + 4, y, w - 8, 23), INK, label, true);
}

pub(super) fn tab(f: &mut Frame, a: &Art, unread: usize, mouse: Place, organiser: bool) -> Rect {
    let small = f.w < 800 || f.h < 600;
    let rect = if organiser {
        // Below the eighth lieutenant, clear of the newspaper strip and gang labels.
        if small { Rect(3, 459, 40, 20) } else { Rect((f.w - 800) / 2 + 5, (f.h - 600) / 2 + 573, 50, 24) }
    } else {
        // Between the overlay strip (ending at x436) and message buttons (x = width - 136).
        let w = (f.w - 579).clamp(1, 146);
        Rect(f.w - 140 - w, 22, w, 22)
    };
    let Rect(x, y, w, h) = rect;
    let over = rect.has(mouse);
    let ink = if unread > 0 { RED } else { GREEN };
    f.fill(x, y, w, h, if over { UMBER } else { ink });
    f.rect(x, y, w, h, INK);
    f.rect(x + 1, y + 1, w - 2, h - 2, if over { LIGHT } else { BRASS });
    // Closing the book always hides intelligence, including colour and hover hints.
    let limit = if w < 60 { 9 } else { 99 };
    let count = if unread > limit { format!("{limit}+") } else { unread.to_string() };
    let slip = if unread == 0 { 0 } else { Frame::ctext_width(&a.font, &count) + if w < 45 { 2 } else { 6 } };
    if slip > 0 {
        f.fill(x+w-slip-3, y+3, slip, h-6, LIGHT);
        text(f, &a.font, Rect(x+w-slip-3, y+3, slip, h-6), RED, &count, true);
    }
    let room = w - slip - 4;
    if room >= 25 {
        let label = if Frame::ctext_width(&a.font, "Notes [N]") <= room - 24 { "Notes [N]" } else { "N" };
        if Frame::ctext_width(&a.font, label) <= room - 24 {
            envelope(f, x+3, y+(h-14)/2);
            text(f, &a.font, Rect(x+26,y,room-24,h), LIGHT, label, true);
        } else {
            envelope(f, x+(room-22)/2+2, y+(h-14)/2);
        }
    } else {
        text(f, &a.font, Rect(x+2,y,room,h), LIGHT, "N", true);
    }
    if over {
        let news = if unread > 0 { format!("    New trouble - {unread}") } else { String::new() };
        tooltip(f, &a.font, mouse.0, mouse.1, &format!("Incident Book  [N]{news}"));
    }
    rect
}

struct Desk<'a> {
    f: &'a mut Frame,
    a: &'a Art,
    font: &'a [Sprite],
    mouse: Place,
    small: bool,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    width: i32,
    hint: Option<&'static str>,
}

impl Desk<'_> {
    /// The size for the larger book or the compact one.
    fn size(&self, large: i32, compact: i32) -> i32 { if self.small { compact } else { large } }

    fn hit(&mut self, s: &mut State, r: Rect, cmd: Cmd, hint: &'static str) -> bool {
        s.hits.push((r, cmd));
        let hot = r.has(self.mouse);
        if hot { self.hint = (!hint.is_empty()).then_some(hint); }
        hot
    }

    fn rule(&mut self, x: i32, y: i32) {
        self.f.fill(x, y, self.width, 1, BRASS);
        self.f.fill(x, y + 2, self.width, 1, BRASS);
    }

    fn button(&mut self, s: &mut State, r: Rect, cmd: Cmd, title: &str, selected: Option<u32>, tip: &'static str) {
        let Rect(x, y, w, h) = r;
        let over = self.hit(s, r, cmd, tip);
        let fill = selected.unwrap_or(if over { PICK } else { 0xeee0bd });
        self.f.fill(x, y, w, h, fill);
        self.f.rect(x, y, w, h, if over { INK } else { selected.unwrap_or(BRASS) });
        if selected.is_some() { self.f.rect(x + 2, y + 2, w - 4, h - 4, if over { LIGHT } else { BRASS }); }
        text(self.f, self.font, Rect(x+3, y, w-6, h), if selected.is_some() { LIGHT } else { INK }, title, true);
    }

    fn arrow(&mut self, s: &mut State, r: Rect, cmd: Cmd, direction: i32, enabled: bool, hint: &'static str) {
        let Rect(x, y, w, h) = r;
        let over = enabled && self.hit(s, r, cmd, hint);
        if over { self.f.fill(x, y, w, h, PICK); }
        self.f.rect(x, y, w, h, if enabled { BRASS } else { RULE });
        for i in 0..6 {
            self.f.fill(x + w/2 + direction * (2-i), y + h/2-i, 1, 2*i+1, if enabled { LEATHER } else { RULE });
        }
    }

    fn headline(&mut self, r: Rect, style: Sp, title: &str, centre: bool) {
        let Rect(x, y, w, h) = r;
        let (font, gap) = self.a.sp(style);
        let width = Frame::ctext_width_sp(font, gap, title);
        let ox = if centre { (w - width)/2 } else { 0 };
        if let Some(org) = crate::org_art::get().filter(|_| width <= w && gap == 0) {
            let clip = self.f.clip;
            self.f.clip = (x.max(clip.0), y.max(clip.1), (x+w).min(clip.2), (y+h).min(clip.3));
            let mid = font.get(b'H' as usize).map_or(h/2, |g| i32::from(g.y) + i32::from(g.h)/2);
            let palette = font.get(b'H' as usize).map_or(&org.rgb, |g| headline_palette(&g.pixels, &org.rgb));
            self.f.sp_text(style, font, gap, palette, x + ox, y + h/2 - mid, title, 0);
            self.f.clip = clip;
        } else {
            text(self.f, self.font, r, INK, title, centre);
        }
    }

    /// One line of a list, with a note against the right edge. A seal marks what is new.
    fn row(&mut self, s: &mut State, r: Rect, cmd: Cmd, title: &str, note: (&str, u32), mark: Option<u32>, fresh: bool) {
        let Rect(x, y, w, h) = r;
        let hot = self.hit(s, r, cmd, "");
        if mark.is_some() || hot { self.f.fill(x, y, w, h, if mark.is_some() { PICK } else { LIGHT }); }
        if let Some(ink) = mark { self.f.fill(x, y, 4, h, ink); }
        if fresh {
            self.f.fill(x + 7, y + h/2 - 2, 5, 3, RED);
            self.f.fill(x + 8, y + h/2 - 3, 3, 5, RED);
        }
        self.f.fill(x, y + h - 1, w, 1, RULE);
        let len = if note.0.is_empty() { 0 } else { Frame::ctext_width(&self.a.font, note.0) + 6 };
        text(self.f, self.font, Rect(x + 17, y, w - 21 - len, h - 1), INK, title, false);
        text(self.f, &self.a.font, Rect(x + w - len, y, len, h - 1), note.1, note.0, false);
    }

    /// A small heading over a part of a list.
    fn heading(&mut self, r: Rect, ink: u32, name: &str) {
        let Rect(x, y, w, h) = r;
        text(self.f, &self.a.font, Rect(x, y + 2, w, h - 2), ink, name, false);
        let len = Frame::ctext_width(&self.a.font, name) + 8;
        self.f.fill(x + len, y + h/2 + 1, w - len, 1, ink);
    }

    /// The cover title and the two dividers. Returns where the page starts.
    fn heads(&mut self, s: &mut State) -> i32 {
        let (x, y, w, h, th) = (self.left, self.top, self.width, self.size(47, 39), self.size(29, 24));
        self.headline(Rect(x, y-2, w, h), Sp::Title, "Incident Book", true);
        if !self.small {
            for k in [x, x+w-26] {
                self.f.fill(k, y+20, 26, 1, UMBER);
                self.f.fill(k, y+24, 26, 1, UMBER);
            }
        }
        let watch = s.watch;
        self.button(s, Rect(x, y+h, w/2-1, th), Cmd::Watch(false), "Reports", (!watch).then_some(GREEN), "What happened, week by week  [Tab]");
        self.button(s, Rect(x+w/2+1, y+h, w/2-1, th), Cmd::Watch(true), "Rival watch", watch.then_some(GREEN), "Where we stand with the other gangs  [Tab]");
        let size = self.size(34, 30);
        let close = Rect(self.right+w-size, y+2, size, size);
        let hot = self.hit(s, close, Cmd::Close, "Close the book  [N]");
        self.f.fill(close.0, close.1, size, size, if hot { RED } else { LEATHER });
        self.f.rect(close.0+2, close.1+2, size-4, size-4, if hot { LIGHT } else { BRASS });
        for i in -6..=6 {
            self.f.fill(close.0+size/2+i-1, close.1+size/2+i-1, 2, 2, LIGHT);
            self.f.fill(close.0+size/2-i-1, close.1+size/2+i-1, 2, 2, LIGHT);
        }
        y + h + th + 6
    }

    /// The left page of a week. One line to an entry, in three parts. Nearly every week fits.
    fn week(&mut self, s: &mut State, data: Data<'_>, y: i32) {
        let (x, w, h) = (self.left, self.width, self.size(26, 23));
        let weeks = s.weeks(data);
        let (older, newer) = (weeks.first().is_some_and(|&v| v < s.week), weeks.last().is_some_and(|&v| v > s.week));
        // Trouble nobody has read can lie a few weeks back.
        let missed = data.entries.iter().skip(s.fresh).any(|e| e.week < s.week && e.level == Level::Urgent && e.visible(s.full));
        self.arrow(s, Rect(x, y, h, h), Cmd::Week(-1), -1, older, if missed { "New trouble in an earlier week  [Left]" } else { "Earlier week  [Left]" });
        if missed { for i in 0..2 { self.f.rect(x+i, y+i, h-2*i, h-2*i, RED); } }
        self.arrow(s, Rect(x+w-h, y, h, h), Cmd::Week(1), 1, newer, "Later week  [Right]");
        let title = if weeks.is_empty() { "No reports yet".into() } else { format!("Week {}", s.week) };
        self.headline(Rect(x+h, y, w-2*h, h), Sp::Leader, &title, true);

        // Headings are lines of their own. The selection keeps its heading in sight at the top of the page.
        let mut list: Vec<Result<usize, Level>> = Vec::new();
        for i in s.rows(s.week, data) {
            let level = data.entries[i].level;
            if !matches!(list.last(), Some(&Ok(j)) if data.entries[j].level == level) { list.push(Err(level)); }
            list.push(Ok(i));
        }
        let (y, step) = (y + h + 5, self.size(20, 18));
        let (all, foot) = (list.len(), self.bottom - 21);
        let fits = |end: i32| ((end - y) / step) as usize;
        let fit = if all > fits(self.bottom) { fits(foot) } else { all };
        let at = list.iter().position(|l| *l == Ok(s.pick)).unwrap_or(0);
        s.top = s.top.min(at.saturating_sub(1)).max((at + 1).saturating_sub(fit)).min(all - fit);
        for (n, line) in list.iter().skip(s.top).take(fit).enumerate() {
            let r = Rect(x, y + n as i32 * step, w, step);
            match *line {
                Err(level) => {
                    let (name, ink) = part(level);
                    self.heading(r, ink, name);
                }
                Ok(i) => {
                    let e = &data.entries[i];
                    let mark = (s.pick == i).then_some(part(e.level).1);
                    let note = if e.hidden { ("Cheat", RED) } else { (e.time.as_deref().unwrap_or(""), UMBER) };
                    self.row(s, r, Cmd::Pick(i), &e.title, note, mark, i >= s.fresh);
                }
            }
        }
        if fit < all {
            self.arrow(s, Rect(x, foot, 26, 21), Cmd::Move(-(fit as i32)), -1, s.top > 0, "Further up  [Up]");
            self.arrow(s, Rect(x+w-26, foot, 26, 21), Cmd::Move(fit as i32), 1, s.top + fit < all, "Further down  [Down]");
            let count = format!("{} reports this week", list.iter().flatten().count());
            text(self.f, &self.a.font, Rect(x+30, foot, w-60, 21), UMBER, &count, true);
        }
    }

    fn rivals(&mut self, s: &mut State, data: Data<'_>, y: i32) {
        let (x, w, step) = (self.left, self.width, self.size(28, 25));
        let title = if data.rivals.is_empty() { "No rival gangs left" } else { "Rival gangs" };
        self.headline(Rect(x, y, w, 26), Sp::Leader, title, true);
        for (i, r) in data.rivals.iter().enumerate() {
            let ink = if r.stance == intel::WAR { RED } else { GREEN };
            let area = Rect(x, y + 32 + i as i32 * step, w, step);
            self.row(s, area, Cmd::Rival(i), &r.name, (intel::stance(r.stance), ink), (s.rival == i).then_some(ink), false);
        }
    }

    /// The strip over the right page, a photograph and a title. Returns where the text starts.
    fn opening(&mut self, strip: &str, ink: u32, category: Category, title: &str) -> i32 {
        let (x, w, h) = (self.right, self.width, self.size(34, 30));
        self.f.fill(x, self.top+2, w-h-6, h, ink);
        self.f.rect(x+2, self.top+4, w-h-10, h-4, BRASS);
        text(self.f, self.font, Rect(x+6, self.top+2, w-h-18, h), LIGHT, strip, true);
        let (pw, ph) = art::PLATE[self.small as usize];
        let y = self.top + self.size(53, 45);
        art::picture(self.f, x + (w-pw)/2, y, self.small, category);
        let mut y = y + ph + self.size(13, 10);
        for line in lines(self.a.sp(Sp::Leader).0, title, w).iter().take(2) {
            self.headline(Rect(x, y, w, 26), Sp::Leader, line, false);
            y += 26;
        }
        self.rule(x, y + 1);
        y + 9
    }

    /// The bottom of the text on the right page.
    fn end(&self) -> i32 { self.bottom - self.size(72, 66) }

    fn record(&mut self, s: &mut State, e: &Entry, strip: &str, ink: u32) {
        let y = self.opening(strip, ink, e.category, &e.title);
        let (x, w, step) = (self.right, self.width, self.size(19, 17));
        // Figures stand against the right margin. A long one takes a line of its own.
        let mut body: Vec<(String, &str)> = Vec::new();
        for line in e.text(s.full).lines() {
            let (label, figure) = line.split_once('\t').unwrap_or((line, ""));
            let width = Frame::ctext_width(self.font, figure);
            let len = if figure.is_empty() { 0 } else { width + 16 };
            body.extend(lines(self.font, label, if len > w*2/3 { w } else { w - len }).into_iter().map(|l| (l, "")));
            // A value wider than the page would start across the spine when right-aligned.
            if width > w {
                body.extend(lines(self.font, figure, w).into_iter().map(|l| (l, "")));
                continue;
            }
            match body.last_mut() {
                Some(last) if Frame::ctext_width(self.font, &last.0) + len <= w => last.1 = figure,
                _ => body.push((String::new(), figure)),
            }
        }
        let rows = ((self.end() - y) / step).max(1) as usize;
        s.leaves = body.len().div_ceil(rows).max(1);
        s.leaf = s.leaf.min(s.leaves - 1);
        for (n, (label, figure)) in body.iter().skip(s.leaf * rows).take(rows).enumerate() {
            let top = y + n as i32 * step;
            text(self.f, self.font, Rect(x, top, w, step), INK, label, false);
            if figure.is_empty() { continue; }
            let len = Frame::ctext_width(self.font, figure);
            let from = if label.is_empty() { w - len } else { Frame::ctext_width(self.font, label) + 6 };
            for dot in (from..w - len - 5).step_by(4) { self.f.fill(x + dot, top + step - 6, 1, 1, UMBER); }
            text(self.f, self.font, Rect(x + w - len, top, len, step), INK, figure, false);
        }
        let y = self.end() + 6;
        if !e.places.is_empty() {
            let label = if e.places.len() == 1 { "Show on the map".into() } else { format!("Show {} places", e.places.len()) };
            self.button(s, Rect(x, y, 140, 25), Cmd::Locate, &label, Some(GREEN), "Open the map  [Enter]");
        }
        if s.leaves > 1 {
            self.arrow(s, Rect(x+w-116, y, 26, 25), Cmd::Leaf(-1), -1, s.leaf > 0, "Previous sheet  [PgUp]");
            text(self.f, &self.a.font, Rect(x+w-90, y, 64, 25), UMBER, &format!("{} / {}", s.leaf+1, s.leaves), true);
            self.arrow(s, Rect(x+w-26, y, 26, 25), Cmd::Leaf(1), 1, s.leaf+1 < s.leaves, "Next sheet  [PgDn]");
        }
    }

    /// Whatever our own reports say about one rival, newest first.
    fn between(&mut self, s: &mut State, data: Data<'_>) {
        let Some(rival) = data.rivals.get(s.rival) else {
            self.opening("Rival watch", GREEN, Category::Intel, "Nobody left to watch");
            return;
        };
        let ink = if rival.stance == intel::WAR { RED } else { GREEN };
        let y = self.opening(intel::stance(rival.stance), ink, Category::Intel, &rival.name);
        let (x, w, step) = (self.right, self.width, self.size(20, 18));
        let history = data.entries.iter().enumerate().rev().filter(|(_, e)| e.visible(false) && rival.boss.is_some() && e.rival == rival.boss);
        self.heading(Rect(x, y, w, step), ink, "From our reports");
        let mut n = 1;
        for (i, e) in history.take(((self.end() - y) / step - 1).max(0) as usize) {
            self.row(s, Rect(x, y + n * step, w, step), Cmd::Pick(i), &e.title, (&format!("Week {}", e.week), UMBER), None, false);
            n += 1;
        }
        if n == 1 { text(self.f, self.font, Rect(x, y + step, w, step), UMBER, "Nothing on file between us.", false); }
    }

    /// The keys, or the switch to the private file.
    fn foot(&mut self, s: &mut State, allow_full: bool, map: bool) {
        let (x, w, h) = (self.right, self.width, self.size(28, 24));
        let y = self.bottom - h;
        self.rule(x, y - 9);
        if allow_full {
            let stamp = if s.full { 104 } else { 0 };
            if s.full {
                self.f.rect(x, y, stamp-4, h, RED);
                self.f.rect(x+2, y+2, stamp-8, h-4, RED);
                text(self.f, &self.a.font, Rect(x+2, y, stamp-8, h), RED, "CHEAT MODE", true);
            }
            let label = if s.full { "Back to our reports" } else { "Full intelligence (CHEAT)" };
            self.button(s, Rect(x+stamp, y, w-stamp, h), Cmd::Full, label, Some(if s.full { GREEN } else { RED }), "Show what our people cannot know, for debugging  [F]");
            return;
        }
        let keys = [("Tab", if s.watch { "Reports" } else { "Rivals" }), ("Enter", "Map"), ("N", "Close")];
        for (i, (key, does)) in keys.into_iter().enumerate().filter(|k| map || k.0 != 1) {
            let (kw, span) = (Frame::ctext_width(&self.a.font, key) + 10, w/3);
            let left = x + i as i32*span + ((span-kw-5-Frame::ctext_width(&self.a.font, does))/2).max(0);
            self.f.fill(left, y+3, kw, 21, GREEN);
            self.f.rect(left+1, y+4, kw-2, 19, BRASS);
            text(self.f, &self.a.font, Rect(left, y+3, kw, 21), LIGHT, key, true);
            text(self.f, &self.a.font, Rect(left+kw+4, y+3, span-kw-4, 21), UMBER, does, false);
        }
    }
}

pub(super) fn book(f: &mut Frame, a: &Art, data: Data<'_>, mouse: Place, s: &mut State) {
    let small = f.w < 800 || f.h < 600;
    let (w, h) = art::SIZE[small as usize];
    let (x, y) = ((f.w-w)/2, (f.h-h)/2);
    let border = if small { 20 } else { 26 };
    f.fill(x+4, y+5, w, h, 0x201510);
    art::binding(f, x, y, small);
    let font = if a.org_font.is_empty() { &a.font } else { &a.org_font };
    let mut d = Desk {
        f, a, font, mouse, small, left: x+border, right: x+w/2+border, width: w/2-2*border,
        top: y+border, bottom: y+h-border, hint: None,
    };
    let top = d.heads(s);
    s.leaves = 1;
    if s.watch { d.rivals(s, data, top); } else { d.week(s, data, top); }
    let page = s.page(data);
    let map = page.as_ref().is_some_and(|e| !e.places.is_empty());
    match page {
        Some(e) if s.watch => d.record(s, &e, "Addresses they have", RED),
        Some(e) => {
            d.record(s, &e, &report_strip(&e, small), part(e.level).1);
        }
        None if s.watch => d.between(s, data),
        None => {
            let note = Entry::new(Level::Routine, Category::Crew, "From your underboss")
                .line("I'll write down any trouble on the streets as it happens, and sum up the books at the end of each week.");
            d.record(s, &note, "Nothing to report", GREEN);
        }
    }
    d.foot(s, data.allow_full, map);
    if let Some(tip) = d.hint { tooltip(d.f, &a.font, mouse.0, mouse.1, tip); }
}
