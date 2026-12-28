// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared game in the ordinary game window. The driver keeps the committed session; the window draws and
//! edits a presentation copy of it (the view) whose local player slot is this machine's gang. Organiser and
//! street input on the view produce typed commands ([`super::commands`]); the view is replaced by a fresh copy
//! whenever the committed session moves on ([`super::window`]), so a change that produced no command cannot reach
//! the shared game.
use super::peer::Peer;
use super::*;
use std::cell::RefCell;

thread_local! {
    static NET: RefCell<Option<Net>> = const { RefCell::new(None) };
}

pub struct Net {
    pub peer: Peer,
    /// Why play stopped (a lost connection, a difference between the games).
    pub stopped: Option<String>,
    /// How a lost player comes back (the host's listener or the client's host address).
    pub rejoin: Option<super::transport::Rejoin>,
}

impl Net {
    pub fn driver(&self) -> Option<&Driver> {
        self.peer.driver.as_ref()
    }
}

pub fn stash(peer: Peer) {
    NET.with(|n| *n.borrow_mut() = Some(Net { peer, stopped: None, rejoin: None }));
}

/// A multiplayer game is running in this window.
pub fn active() -> bool {
    NET.with(|n| n.borrow().is_some())
}

pub fn with<R>(f: impl FnOnce(&mut Net) -> R) -> Option<R> {
    NET.with(|n| n.borrow_mut().as_mut().map(f))
}

pub fn leave() {
    NET.with(|n| *n.borrow_mut() = None);
}

/// A presentation copy of the committed session for this machine's player.
pub fn present(auth: &Session) -> Session {
    let mut v = auth.clone();
    if let Some(l) = v.local {
        v.world.values.g_505 = l.viewer;
        // The local gang's rival-claims grid and edge planes for this player's own maps (presentation).
        sim::plan_overlay::territory_edges(&mut v.world);
    }
    v
}

/// The first view after the lobby started the game.
pub fn view() -> Result<Session, String> {
    with(|n| n.driver().map(|d| present(&d.s)).ok_or_else(|| "The game did not start".to_string()))
        .unwrap_or_else(|| Err("No multiplayer game".into()))
}
