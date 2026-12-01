// SPDX-License-Identifier: GPL-3.0-or-later
//! Seed checkpoints for draw-exact tick checks (run 30 piece J, tests/run30_tick_draws.rs): the tick code calls
//! [`mark`] at the points where the emulated original has a "Q" probe (tools/tickdrawcase.py: the call sites of
//! `Game_tick` 0x663EF0 and the per-object tick entries), with the original's instruction address, the object's
//! game id and the seed. Off (a thread-local `None`) unless a test calls [`start`]; then each mark is appended.

use crate::world::{ObjId, World};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

/// One checkpoint: the original's address, the object's game id (0 = none) and the game seed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub pc: u32,
    pub id: u32,
    pub seed: u32,
}

thread_local! {
    static LOG: RefCell<Option<Vec<Probe>>> = const { RefCell::new(None) };
}

/// Run 61 b: set once any thread starts recording probes or notes (never cleared). While it is false no thread
/// records, so [`mark`], [`mark_obj`] and [`note`] skip their thread-local lookups (a tick makes thousands of them:
/// a few percent of a full-speed tick); once it is set they look as before.
static EVER_ON: AtomicBool = AtomicBool::new(false);

#[inline]
fn ever_on() -> bool {
    EVER_ON.load(Ordering::Relaxed)
}

/// Starts recording on this thread (clears what was recorded).
pub fn start() {
    EVER_ON.store(true, Ordering::Relaxed);
    LOG.with(|l| *l.borrow_mut() = Some(Vec::new()));
}

/// Stops recording and returns the checkpoints.
pub fn take() -> Vec<Probe> {
    LOG.with(|l| l.borrow_mut().take()).unwrap_or_default()
}

/// Records a checkpoint when recording is on.
#[inline]
pub fn mark(pc: u32, id: u32, seed: u32) {
    if crate::rng::draw_trace_active() {
        crate::rng::draw_trace_set_object(id);
    }
    if !ever_on() {
        return;
    }
    LOG.with(|l| {
        if let Some(v) = l.borrow_mut().as_mut() {
            v.push(Probe { pc, id, seed });
        }
    });
}

/// [`mark`] with the game id of an object (0 when it has none).
#[inline]
pub fn mark_obj(pc: u32, w: &World, id: ObjId) {
    if !ever_on() && !crate::rng::draw_trace_active() {
        return;
    }
    let gid = if w.is_removed(id) {
        0
    } else {
        w.obj(id).data.game_id().unwrap_or(0)
    };
    crate::rng::draw_trace_set_object(gid);
    if !ever_on() {
        return;
    }
    LOG.with(|l| {
        if let Some(v) = l.borrow_mut().as_mut() {
            v.push(Probe { pc, id: gid, seed: w.rng.seed });
        }
    });
    // run 35 L4: the order-serial global with each object probe (note "QS pc id serial"; tests/run35_aifuzz.rs)
    note(|| format!("QS {pc:x} {:x} {:x}", if w.is_removed(id) { 0 } else { w.obj(id).data.game_id().unwrap_or(0) }, w.order_serial as u16));
}


/// Attributes per-draw traces to an object without adding a checkpoint to the normal draw-probe sequence.
pub fn trace_obj(w: &World, id: ObjId) {
    if crate::rng::draw_trace_active() {
        let gid = if w.is_removed(id) {
            0
        } else {
            w.obj(id).data.game_id().unwrap_or(0)
        };
        crate::rng::draw_trace_set_object(gid);
    }
}

thread_local! {
    static NOTES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Starts recording text notes on this thread (run 34 J: e.g. the job order lists of `Gang_ai_plan`, compared with
/// the emulator's "J" probe lines of tools/ghidra_scripts/EmuMarker.java).
pub fn start_notes() {
    EVER_ON.store(true, Ordering::Relaxed);
    NOTES.with(|l| *l.borrow_mut() = Some(Vec::new()));
}

/// Stops recording notes and returns them.
pub fn take_notes() -> Vec<String> {
    NOTES.with(|l| l.borrow_mut().take()).unwrap_or_default()
}

/// Records a note (built only when recording is on).
#[inline]
pub fn note(f: impl FnOnce() -> String) {
    if !ever_on() {
        return;
    }
    NOTES.with(|l| {
        if let Some(v) = l.borrow_mut().as_mut() {
            v.push(f());
        }
    });
}

/// Whether notes are being recorded.
pub fn notes_on() -> bool {
    ever_on() && NOTES.with(|l| l.borrow().is_some())
}
