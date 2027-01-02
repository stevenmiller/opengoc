// SPDX-License-Identifier: GPL-3.0-or-later
//! A separate, versioned notebook for each save. Never add bytes to the playable file.
use super::{Category, Discovery, Entry, Journal, Level, Place};
use serde::{Deserialize, Deserializer, Serialize};
use sim::world::World;
use std::{fs, io::{self, Read, Write}, path::{Path, PathBuf}};

/// Entries in a book, and bytes in one text.
pub(super) const LIMIT: usize = 4096;
pub(super) const TEXT: usize = 4096;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct BookFile {
    /// Version 1 had one entry for each fact and a single address in it.
    version: u8,
    save: canonical::Hash,
    entries: Vec<Entry>,
    #[serde(default)] // A first-edition book has no evidence of earlier discoveries.
    sources: Vec<Discovery>,
    read: usize,
    pending: Vec<u8>,
}

/// Version 1 wrote one address or none.
pub(super) fn places<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Place>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Pins { One(Option<Place>), Many(Vec<Place>) }
    Ok(match Pins::deserialize(d)? { Pins::One(one) => one.into_iter().collect(), Pins::Many(all) => all })
}

/// A book is a file that anybody can edit. Only lines and tabs are ours.
fn printable(text: &str) -> bool {
    text.len() <= TEXT && !text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

// Use the two rotating autosave slots even though the game changes their names every week.
// A renamed, unrelated or stale book is never trusted without matching the actual save bytes.
fn path_for(path: &Path) -> Option<PathBuf> {
    let mut name = path.file_name()?.to_owned();
    if let (Some(stem), Some(slot @ ("011" | "012"))) = (path.file_stem()?.to_str(), path.extension().and_then(|s| s.to_str())) {
        if stem.strip_prefix("Week ").and_then(|s| s.parse::<u32>().ok()).is_some() {
            name = format!("weekly.{slot}").into();
        }
    }
    name.push(".json");
    Some(path.parent()?.join("Incident Books").join(name))
}

fn read_file(path: &Path) -> io::Result<BookFile> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let book: BookFile = serde_json::from_slice(&bytes)?;
    if !matches!(book.version, 1 | 2) || book.entries.len() > LIMIT || book.read > book.entries.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(book)
}

fn write_file(path: &Path, book: &BookFile) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if let Err(e) = fs::create_dir(dir) {
        if e.kind() != io::ErrorKind::AlreadyExists { return Err(e); }
    }
    let root = dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !dir.symlink_metadata()?.is_dir() || dir.canonicalize()? != root.canonicalize()?.join("Incident Books") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // A selected save folder can contain unrelated data. Only replace a recognised notebook.
    match read_file(path) {
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let bytes = serde_json::to_vec(book)?;
    if bytes.len() as u64 > MAX_BYTES { return Err(io::ErrorKind::InvalidData.into()); }
    let tmp = path.with_extension(format!("{}.part", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = file.write_all(&bytes);
    drop(file);
    let result = result.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

impl Journal {
    pub(super) fn restore(&mut self, path: &Path, bytes: &[u8], w: &World, me: usize) -> bool {
        let Some(mut book) = path_for(path).and_then(|p| read_file(&p).ok()) else { return false };
        let weeks = 1..=w.week().saturating_add(1);
        if book.save != canonical::hash(bytes) || book.entries.iter().any(|e| {
            let texts = [&e.title, &e.detail].into_iter().chain(&e.time).chain(&e.extended);
            !weeks.contains(&e.week) || e.places.len() > LIMIT || !texts.into_iter().all(|s| printable(s))
        }) { return false; }
        // Version 1 kept some of the rivals' discoveries among the ordinary reports.
        for e in book.entries.iter_mut().filter(|e| book.version == 1 && e.category == Category::Intel) {
            e.hidden |= !e.detail.starts_with("Their stance");
        }
        book.sources.retain(|s| weeks.contains(&s.week) && [&s.who, &s.how, &s.time].into_iter().all(|s| printable(s)));
        *self = Self { entries: book.entries, read: book.read, sources: book.sources, ..Default::default() };
        self.survey(w, me);
        self.recorder.restore_pending(w, &book.pending);
        true
    }
}

impl crate::Session {
    /// Only after the real save has succeeded. An unavailable notebook must never make a playable save fail.
    pub(crate) fn save_book(&mut self, out: &Path, bytes: &[u8]) {
        let me = self.player();
        let Some(book) = self.journal.as_mut() else { return };
        let Some(path) = path_for(out) else { return };
        book.survey(&self.world, me);
        let data = BookFile {
            version: 2, save: canonical::hash(bytes), entries: book.entries.clone(),
            sources: book.sources.clone(), read: book.read, pending: book.recorder.pending_bytes(),
        };
        if let Err(e) = write_file(&path, &data) {
            eprintln!("Incident book could not be saved: {e}");
            book.append(self.world.week() + 1, [Entry::new(Level::Important, Category::Crew, "Book could not be filed")
                .line("The game was saved. These notes will stay in memory only. Check the save folder before saving again.")]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_weeks_keep_two_books_and_separate_manual_slots() {
        let name = |p: &str| path_for(Path::new(p)).unwrap();
        assert_eq!(name("Week 3.011"), name("Week 5.011"));
        assert_ne!(name("Week 3.011"), name("Week 4.012"));
        assert_ne!(name("Week 3.011"), name("Week 3.01"));
        assert_ne!(name("Older.01"), name("Later.01"));
    }

    #[test]
    fn writes_only_own_notebooks() {
        let root = std::env::temp_dir().join(format!("incident-storage-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let path = path_for(&root.join("test.01")).unwrap();
        let mut book = BookFile { version: 2, save: canonical::hash(b"a"), entries: vec![], sources: vec![], read: 0, pending: vec![] };
        write_file(&path, &book).unwrap();
        book.save = canonical::hash(b"b");
        write_file(&path, &book).unwrap();
        assert_eq!(read_file(&path).unwrap().save, book.save);
        fs::write(&path, b"unrelated").unwrap();
        assert!(write_file(&path, &book).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"unrelated");
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
