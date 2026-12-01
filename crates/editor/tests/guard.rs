// SPDX-License-Identifier: GPL-3.0-or-later
//! The unsaved-changes question of Esc (back to the list) and of closing the window (`src/guard.rs`, included here:
//! the editor binary has no unit tests of its own).

#[path = "../src/guard.rs"]
mod guard;

use guard::{Guard, Leave};

#[test]
fn clean_city_leaves_at_once() {
    let mut g = Guard::default();
    assert_eq!(g.request(Leave::Close, false), Ok(()));
    assert_eq!(g.request(Leave::ToList, false), Ok(()));
}

#[test]
fn unsaved_close_asks_once() {
    let mut g = Guard::default();
    let q = g.request(Leave::Close, true).unwrap_err();
    assert!(q.contains("close the window again"), "{q}");
    assert_eq!(g.asked(), Some(Leave::Close));
    assert_eq!(g.request(Leave::Close, true), Ok(()), "the second close quits");
}

#[test]
fn questions_do_not_mix() {
    let mut g = Guard::default();
    assert!(g.request(Leave::ToList, true).is_err());
    // an Esc question does not let the close box quit, and the other way round
    assert!(g.request(Leave::Close, true).is_err());
    assert!(g.request(Leave::ToList, true).is_err());
    assert_eq!(g.request(Leave::ToList, true), Ok(()));
}

#[test]
fn edit_or_save_asks_again() {
    let mut g = Guard::default();
    assert!(g.request(Leave::Close, true).is_err());
    g.reset();
    assert!(g.request(Leave::Close, true).is_err(), "after an edit the close asks again");
    // saved in between: nothing to ask
    g.reset();
    assert_eq!(g.request(Leave::Close, false), Ok(()));
}
