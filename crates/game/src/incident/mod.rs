// SPDX-License-Identifier: GPL-3.0-or-later
//! GU50. A single-player notebook. Facts are copied from the running game and never read back by the simulation.
//!
//! [`live`] keeps one entry per incident as it happens. [`weekly`] adds one entry per subject when a week closes.
//! The ordinary text holds only what our own people would know. Anything else goes in `extended` or in a `hidden`
//! entry, and only the GU51 cheat opens those.
mod art;
mod controls;
mod intel;
mod live;
mod storage;
#[cfg(test)]
mod tests;
mod view;
mod weekly;
pub(crate) use controls::Panel;

use crate::Session;
use intel::{Discovery, Rival};
use serde::{Deserialize, Serialize};
use sim::world::World;

/// A map tile.
type Place = (i32, i32);

/// The three parts of a week's page, in order.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Level { Urgent, Important, Routine }

/// Picks the photograph. `Politics` is from an earlier edition.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Category { Violence, Intel, Law, Money, Crew, #[serde(alias = "Politics")] Business }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    week: u32,
    /// Day and hour. The entries written when a week closes have none.
    time: Option<String>,
    level: Level,
    category: Category,
    title: String,
    /// One fact to a line. A tab sets a figure against the right margin.
    detail: String,
    /// The addresses in the text, in order.
    #[serde(default, alias = "pos", deserialize_with = "storage::places")]
    places: Vec<Place>,
    /// The rival boss this is about, for Rival watch. Only set when the ordinary text names him.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rival: Option<u32>,
    /// The same account with the facts that only the cheat may show.
    extended: Option<String>,
    /// Nothing in this entry is known to our people.
    hidden: bool,
}

impl Entry {
    fn new(level: Level, category: Category, title: impl Into<String>) -> Self {
        Self {
            week: 0, time: None, level, category, title: title.into(), detail: String::new(),
            places: Vec::new(), rival: None, extended: None, hidden: false,
        }
    }

    fn visible(&self, full: bool) -> bool { full || !self.hidden }

    fn text(&self, full: bool) -> &str { self.extended.as_deref().filter(|_| full).unwrap_or(&self.detail) }

    /// Add a line to both accounts. The private one is only kept from the first line that differs.
    fn add(&mut self, public: &str, full: &str) {
        if self.extended.is_none() && public != full { self.extended = Some(self.detail.clone()); }
        for (text, line) in [(Some(&mut self.detail), public), (self.extended.as_mut(), full)] {
            let Some(text) = text.filter(|t| !line.is_empty() && t.len() + line.len() < storage::TEXT) else { continue };
            if !text.is_empty() { text.push('\n'); }
            text.push_str(line);
        }
    }

    fn line(mut self, text: impl AsRef<str>) -> Self {
        self.add(text.as_ref(), text.as_ref());
        self
    }

    fn at(mut self, places: impl IntoIterator<Item = Place>) -> Self {
        self.places.extend(places);
        self
    }

    fn secret(mut self) -> Self { self.hidden = true; self }
}

/// "1 person", "2 people".
fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[derive(Clone, Default)]
pub(crate) struct Journal {
    entries: Vec<Entry>,
    /// Entries before this one have been seen.
    read: usize,
    /// How rivals came by the addresses they still have.
    sources: Vec<Discovery>,
    /// Taken when the book is opened. The game stands still while it is read.
    rivals: Vec<Rival>,
    recorder: sim::incidents::Recorder,
    /// This week's incidents that a nearby event may still add to.
    scenes: Vec<live::Scene>,
}

impl Journal {
    fn append(&mut self, week: u32, entries: impl IntoIterator<Item = Entry>) {
        self.entries.extend(entries.into_iter().map(|e| Entry { week, ..e }));
        // Keep long campaigns bounded without a front removal for every new line.
        if self.entries.len() > storage::LIMIT {
            let old = self.entries.len() - (storage::LIMIT - 256);
            self.entries.drain(..old);
            self.read = self.read.saturating_sub(old);
            self.scenes.clear();
        }
    }

    /// Who is at odds with us and who knows what, as of now.
    fn survey(&mut self, w: &World, me: usize) {
        self.rivals = intel::snapshot(w, me);
        self.sources.retain(|s| s.current(&self.rivals));
    }

    fn close_week(&mut self, w: &World, me: usize, week: u32) {
        self.scenes.clear();
        self.survey(w, me);
        let found = intel::found(&self.rivals, &self.sources, week);
        let mut rows: Vec<_> = weekly::report(w, me).into_iter().chain(found).collect();
        rows.extend(weekly::receipts(w, me, self.recorder.drain_shops()));
        // A matter that stood in last week's report word for word is no news.
        for e in rows.iter_mut().filter(|e| e.level == Level::Important) {
            let old = |o: &Entry| o.week + 1 == week && (&o.title, &o.detail) == (&e.title, &e.detail);
            if self.entries.iter().rev().take_while(|o| o.week + 1 >= week).any(old) { e.level = Level::Routine; }
        }
        self.append(week, rows);
    }
}

impl Session {
    /// Called after loading, or after a new city's final player and businesses have been assigned.
    pub(crate) fn start_book(&mut self, save: Option<&[u8]>) {
        if !crate::fixes::global().has(fix_registry::INCIDENT_BOOK) || crate::fixes::original_mode() || self.world.shared || self.world.gang_count() == 0 {
            return;
        }
        let mut book = Journal::default();
        if let Some(bytes) = save {
            if !book.restore(&self.source, bytes, &self.world, self.player()) {
                // A game saved without a book. Its last week can still be read back from the organiser.
                let (week, last) = (self.world.week(), weekly::recover(&self.world, self.player()));
                book.append(week, last);
            }
        }
        self.journal = Some(Box::new(book));
    }

    /// Run part of the game and write down what happened. `end`: the turn that closes a week.
    pub(crate) fn observe<R>(&mut self, end: bool, run: impl FnOnce(&mut Session) -> R) -> R {
        let Some(mut book) = self.journal.take() else { return run(self) };
        let (week, start) = (self.shown_week(), self.tick.clock.week_start);
        let result = book.recorder.capture(|| run(self));
        let me = self.player();
        let (incidents, found): (Vec<_>, Vec<_>) = (book.recorder.drain().collect(), book.recorder.drain_discoveries().collect());
        for e in &incidents { book.note(&self.world, me, week, start, e); }
        for mark in found.into_iter().filter(|m| m.target_gang == me && m.slot != me) {
            let source = Discovery::record(&self.world, mark, week, start, end);
            book.sources.retain(|s| (s.slot, s.pos) != (source.slot, source.pos));
            book.sources.push(source);
        }
        if end {
            book.close_week(&self.world, me, week);
        } else {
            // Construction can price a new shop midweek. Only the weekly close is a statement.
            drop(book.recorder.drain_shops());
        }
        self.journal = Some(book);
        result
    }
}
