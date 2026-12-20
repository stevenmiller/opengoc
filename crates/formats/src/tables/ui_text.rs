// SPDX-License-Identifier: GPL-3.0-or-later
//! The original's interface text (button, menu and card wording), read from the player's install at run time.
//!
//! The front end shows text the original ships in `selected executable` (strings by virtual address) and in
//! `Help/tooltips.dat` (by tooltip id); this source keeps only the addresses and ids. [`exe`] and [`tip`] return
//! `"?"` when the install, the address or the id is missing (a different version, no install): the screen then shows a
//! visible gap instead of crashing, and never a wording of the original that was copied here.

use crate::GameDir;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// What a missing text shows.
pub const MISSING: &str = "?";

fn dir() -> Option<&'static GameDir> {
    static DIR: OnceLock<Option<GameDir>> = OnceLock::new();
    DIR.get_or_init(|| super::exe::install_dir()).as_ref()
}

fn image() -> Option<&'static [u8]> {
    static EXE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    EXE.get_or_init(|| dir()?.read_executable().ok()).as_deref()
}

/// None means install or mixed mode. A missing independent ID never falls
/// through to a PE read, even when other executable inputs are allowed.
pub fn independent_word(id: u32) -> Option<&'static str> {
    static WORDS: OnceLock<HashMap<u32, String>> = OnceLock::new();
    let d = dir()?;
    if !d.is_independent() {
        return None;
    }
    let words = WORDS.get_or_init(|| super::exe::pack_words(d).unwrap_or_default());
    Some(words.get(&id).map_or(MISSING, String::as_str))
}

/// The exe string at virtual address `va` (printable ASCII, NUL-terminated, at most 200 bytes), `"?"` if there is none.
pub fn exe(va: u32) -> &'static str {
    if let Some(s) = independent_word(va) {
        return s;
    }
    static CACHE: OnceLock<Mutex<HashMap<u32, &'static str>>> = OnceLock::new();
    let Ok(mut cache) = CACHE.get_or_init(Default::default).lock() else { return MISSING };
    *cache.entry(va).or_insert_with(|| {
        image()
            .and_then(|img| super::exe::text_at(img, va, 200))
            .map_or(MISSING, |s| &*Box::leak(s.into_boxed_str()))
    })
}

/// The exe string at `va` with its one `%i` / `%s` place replaced by `arg` (a template of the original's own
/// `Setup_describe` / `FE_save_description` style); the string as it is when it has no place, [`MISSING`] when the
/// install has no string at `va`.
pub fn fill(va: u32, arg: &str) -> String {
    filled(arg, exe(va))
}

/// The exe strings at `first` and `second` joined, `second` with its one `%s` filled (a sentence the exe stores in
/// two pieces).
pub fn joined(first: u32, second: u32, arg: &str) -> String {
    format!("{}{}", exe(first), filled(arg, exe(second)))
}

fn filled(arg: &str, text: &str) -> String {
    if let Some(at) = text.find("%i").or_else(|| text.find("%s")) {
        format!("{}{}{}", &text[..at], arg, &text[at + 2..])
    } else {
        text.to_string()
    }
}

/// The text of tooltip `id` (`Help/tooltips.dat`, `~` as a line break), `"?"` if there is none.
pub fn tip(id: u16) -> &'static str {
    static TIPS: OnceLock<Option<(Vec<crate::help::Entry>, Vec<u8>)>> = OnceLock::new();
    static CACHE: OnceLock<Mutex<HashMap<u16, &'static str>>> = OnceLock::new();
    let tips = TIPS.get_or_init(|| {
        let d = dir()?;
        Some((crate::help::parse_index(&d.optional_resource("Help/tooltips.idx")?).ok()?, d.optional_resource("Help/tooltips.dat")?))
    });
    let Ok(mut cache) = CACHE.get_or_init(Default::default).lock() else { return MISSING };
    *cache.entry(id).or_insert_with(|| {
        tips.as_ref()
            .and_then(|(idx, dat)| crate::help::text(idx, dat, usize::from(id)))
            .map_or(MISSING, |s| &*Box::leak(s.into_boxed_str()))
    })
}
