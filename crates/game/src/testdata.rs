// SPDX-License-Identifier: GPL-3.0-or-later
//! Private game data for the game crate's tests (`docs/test-status.md`).
//!
//! The tests were measured on a reference install that also holds the saved games `Week 25.011` and friends; a
//! checkout whose install does not ship them (or has no install at all) must report those tests as skipped, not
//! failed. These helpers say so on stderr and return `None`; a file that *is* there but does not load stays a hard
//! error, so a broken install is never hidden.
#![cfg(test)]

use formats::GameDir;

/// True when the install (or the working directory) has the named saved game / scenario / tutorial.
pub(crate) fn has(g: &GameDir, name: &str) -> bool {
    crate::session::find_save(g, name).is_some()
}

/// The saved game `name`, or `None` with a "skipped" note when the install does not ship it.
pub(crate) fn session(g: &GameDir, name: &str) -> Option<crate::session::Session> {
    if !has(g, name) {
        eprintln!("skipped: the install has no saved game {name}");
        return None;
    }
    Some(crate::session::Session::load(g, name).unwrap_or_else(|e| panic!("saved game {name} does not load: {e}")))
}

/// [`session`] as the parsed save (`Session::load` without the game state), for the tests that build a `World`
/// themselves.
pub(crate) fn save(g: &GameDir, name: &str) -> Option<formats::save::Save> {
    let Some(p) = crate::session::find_save(g, name) else {
        eprintln!("skipped: the install has no saved game {name}");
        return None;
    };
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    Some(formats::save::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
}

/// A note for a test that needs reference data the install does not carry in the expected form, then `None`.
pub(crate) fn absent(what: &str) -> Option<()> {
    eprintln!("skipped: {what}");
    None
}
