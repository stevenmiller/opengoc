// SPDX-License-Identifier: GPL-3.0-or-later
//! Two facing pages. A week's reports with the chosen one beside them, or the rivals and what lies between us.
//! Logical UI pixels throughout. The view owns no world or file handles.
use super::{intel, Discovery, Entry, Level, Place, Rival};
use crate::gfx::{Art, Frame};
use std::borrow::Cow;

mod pages;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(super) struct Data<'a> {
    pub(super) entries: &'a [Entry],
    /// Entries before this one have been seen.
    pub(super) read: usize,
    pub(super) rivals: &'a [Rival],
    pub(super) sources: &'a [Discovery],
    /// Only with GU51. The book still opens on our own reports.
    pub(super) allow_full: bool,
}

impl Data<'_> {
    /// New trouble since the book was last open. This shows on the closed book, so it never counts a private entry.
    fn unread(&self) -> usize { self.entries[self.read..].iter().filter(|e| e.level == Level::Urgent && e.visible(false)).count() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action { None, Opened, Close, Locate(Vec<Place>) }

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rect(pub(super) i32, pub(super) i32, pub(super) i32, pub(super) i32);

impl Rect {
    pub(super) fn has(self, (x, y): Place) -> bool {
        (self.0..self.0 + self.2).contains(&x) && (self.1..self.1 + self.3).contains(&y)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Cmd {
    Close,
    /// Rival watch or the reports.
    Watch(bool),
    Full,
    /// Earlier or later.
    Week(i32),
    /// An entry by its place in the register, on whatever page it is.
    Pick(usize),
    Rival(usize),
    Move(i32),
    Leaf(i32),
    Locate,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct State {
    open: bool,
    full: bool,
    watch: bool,
    week: u32,
    /// The chosen entry. This is its place in the register, so that a change of view does not move it.
    pick: usize,
    rival: usize,
    leaf: usize,
    /// Entries from here on were new when the book was opened.
    fresh: usize,
    // Written while drawing. The mouse always acts on what the player saw.
    tab: Rect,
    hits: Vec<(Rect, Cmd)>,
    top: usize,
    leaves: usize,
    right: bool,
}

fn shift(index: usize, by: i32, n: usize) -> usize {
    index.saturating_add_signed(by as isize).min(n.saturating_sub(1))
}

impl State {
    pub(super) fn is_open(&self) -> bool { self.open }
    pub(super) fn is_full(&self) -> bool { self.full }
    pub(super) fn hit(&self, x: i32, y: i32) -> bool { self.open || self.tab.has((x, y)) }

    pub(super) fn open(&mut self, data: Data<'_>) -> Action {
        *self = Self { open: true, fresh: data.read, ..Default::default() };
        if let Some(e) = data.entries.iter().rfind(|e| e.visible(false)) { self.turn(e.week, data); }
        Action::Opened
    }

    pub(super) fn close(&mut self) { *self = Self::default(); }

    /// Weeks with something to read, oldest first.
    fn weeks(&self, data: Data<'_>) -> Vec<u32> {
        let mut weeks: Vec<_> = data.entries.iter().filter(|e| e.visible(self.full)).map(|e| e.week).collect();
        weeks.sort_unstable();
        weeks.dedup();
        weeks
    }

    /// One week's entries. Trouble comes first, and each part keeps the order in which things happened.
    fn rows(&self, week: u32, data: Data<'_>) -> Vec<usize> {
        let mut rows: Vec<_> = (0..data.entries.len()).filter(|&i| data.entries[i].week == week && data.entries[i].visible(self.full)).collect();
        rows.sort_by_key(|&i| data.entries[i].level);
        rows
    }

    /// Open a week at its first new piece of trouble.
    fn turn(&mut self, week: u32, data: Data<'_>) {
        let rows = self.rows(week, data);
        let news = rows.iter().find(|&&i| i >= self.fresh && data.entries[i].level == Level::Urgent);
        self.pick = news.or(rows.first()).copied().unwrap_or(0);
        (self.week, self.leaf, self.top) = (week, 0, 0);
    }

    /// Closing the private file can take away the chosen entry, or everything in its week.
    fn settle(&mut self, data: Data<'_>) {
        let weeks = self.weeks(data);
        if let Some(&week) = weeks.iter().min_by_key(|w| w.abs_diff(self.week)) {
            if week != self.week || !self.rows(week, data).contains(&self.pick) { self.turn(week, data); }
        }
    }

    fn check_scope(&mut self, data: Data<'_>) {
        if self.full && !data.allow_full {
            self.full = false;
            self.settle(data);
        }
    }

    /// The report on the right-hand page. What a rival knows is one for the cheat only.
    fn page<'a>(&self, data: Data<'a>) -> Option<Cow<'a, Entry>> {
        if self.watch {
            let rival = data.rivals.get(self.rival).filter(|_| self.full)?;
            return Some(Cow::Owned(intel::file(rival, data.sources)));
        }
        data.entries.get(self.pick).filter(|e| e.week == self.week && e.visible(self.full)).map(Cow::Borrowed)
    }

    fn perform(&mut self, cmd: Cmd, data: Data<'_>) -> Action {
        self.check_scope(data);
        match cmd {
            Cmd::Close => return Action::Close,
            Cmd::Locate => {
                let places = self.page(data).map(|e| e.places.clone()).unwrap_or_default();
                return if places.is_empty() { Action::None } else { Action::Locate(places) };
            }
            Cmd::Leaf(n) => {
                self.leaf = shift(self.leaf, n, self.leaves);
                return Action::None;
            }
            Cmd::Full if !data.allow_full => return Action::None,
            Cmd::Full => {
                self.full = !self.full;
                self.settle(data);
            }
            Cmd::Watch(watch) => self.watch = watch,
            Cmd::Week(n) if !self.watch => {
                let weeks = self.weeks(data);
                let at = weeks.iter().position(|&w| w == self.week).unwrap_or(0);
                if let Some(&week) = weeks.get(shift(at, n, weeks.len())).filter(|&&w| w != self.week) { self.turn(week, data); }
            }
            Cmd::Week(_) => return Action::None,
            Cmd::Pick(i) => {
                let Some(e) = data.entries.get(i).filter(|e| e.visible(self.full)) else { return Action::None };
                (self.watch, self.week, self.pick) = (false, e.week, i);
            }
            Cmd::Rival(i) => self.rival = i,
            Cmd::Move(n) if self.watch => self.rival = shift(self.rival, n, data.rivals.len()),
            Cmd::Move(n) => {
                let rows = self.rows(self.week, data);
                let at = rows.iter().position(|&i| i == self.pick).unwrap_or(0);
                if let Some(&i) = rows.get(shift(at, n, rows.len())) { self.pick = i; }
            }
        }
        self.leaf = 0;
        Action::None
    }

    pub(super) fn click(&mut self, x: i32, y: i32, data: Data<'_>) -> Action {
        let hit = self.hits.iter().rev().find(|(r, _)| r.has((x, y))).map(|h| h.1);
        hit.map_or(Action::None, |cmd| self.perform(cmd, data))
    }

    pub(super) fn key(&mut self, vk: u32, data: Data<'_>) -> Action {
        let cmd = match vk & 0xffff {
            0x1b | 0x4e => Cmd::Close,
            0x09 => Cmd::Watch(!self.watch),
            0x0d => Cmd::Locate,
            0x46 => Cmd::Full,
            0x24 => Cmd::Move(i32::MIN),
            0x23 => Cmd::Move(i32::MAX),
            0x26 => Cmd::Move(-1),
            0x28 => Cmd::Move(1),
            0x25 => Cmd::Week(-1),
            0x27 => Cmd::Week(1),
            0x21 | 0xbd | 0x6d => Cmd::Leaf(-1),
            0x22 | 0xbb | 0x6b => Cmd::Leaf(1),
            _ => return Action::None,
        };
        self.perform(cmd, data)
    }

    pub(super) fn wheel(&mut self, delta: i32, data: Data<'_>) -> Action {
        let n = delta.saturating_neg();
        self.perform(if self.right && self.leaves > 1 { Cmd::Leaf(n) } else { Cmd::Move(n) }, data)
    }

    pub(super) fn draw(&mut self, f: &mut Frame, art: &Art, data: Data<'_>, mouse: Place, organiser: bool) {
        self.check_scope(data);
        let (small, clip) = (f.small, f.clip);
        f.small = false;
        self.hits.clear();
        if self.open {
            self.right = mouse.0 >= f.w / 2;
            pages::book(f, art, data, mouse, self);
        } else {
            self.tab = pages::tab(f, art, data.unread(), mouse, organiser);
        }
        (f.small, f.clip) = (small, clip);
    }
}
