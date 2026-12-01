// SPDX-License-Identifier: GPL-3.0-or-later
//! The C runtime generator per thread (docs/systems/rng.md "Threads", run 50 f5 / f6).
//!
//! `_rand` 0x76B160 / `_srand` 0x76B150 keep `_holdrand` in the per-thread CRT data (`__getptd()`; VS98 CRT: 1 for
//! every new thread). Three threads of the original draw from it:
//! - **the sim thread** (`_beginthreadex` 0x729D90 -> 0x729DD0 `Net_frame_update` + `Game_tick`), started by
//!   `App_start_game` 0x72BA90 after the load and again by `App_restore` 0x72D4E0 after each minimise (0x72DE90 clears
//!   the run flag `0x7C004C`, the thread ends; the handle stays, so 0x72D4E0 starts a new one): every CRT draw of a
//!   tick. The port's [`sim::world::World::crt`]; 1 at a game start and after each restore ([`restart_sim`]).
//! - **the main thread** (window procedure, `App_draw_frame` 0x729CB0, the UI): `Week_end` 0x65FA00 (from the clock
//!   panel's update 0x74DF20 -> 0x5C3BC0 in `App_draw_frame`), the week-processing box (`WeekProcess_update`
//!   0x7669D0), `News_build` when the organiser opens, every order the player gives (street view 0x6DA370 /
//!   0x6DA6D0, the organiser), the organiser's loads / restarts / new city and the scenario informer draws
//!   (0x444940), the portraits' `srand` (0x53D690 / 0x53DB80 / 0x53E090), the ambient scan (`Sound_scan_street`
//!   0x6A5E40 from the street view's update, 0x7093ED), and the music picks of the menu (0x634B20), of the CD panel
//!   (0x704BA0) and of a layer change (0x738AA0 / 0x738C50). Kept here per (main) thread ([`with_main`]); code
//!   that runs sim functions on the main thread enters it with [`enter`] / [`on_main`], which put it in
//!   `World::crt` for that time (the sim thread's state waits aside).
//! - **the multimedia timer thread** of winmm: `CD_play_track` 0x5155D0 plays without `MCI_NOTIFY` and arms a
//!   window timer (main thread) at the track's length - 2 s; its `CD_poll` 0x515830 finds the track still playing
//!   and hands over to `timeSetEvent(100)` (one-shot, re-armed), whose `CD_poll` sees the stop and calls the end
//!   callback 0x704E10 -> `CD_next_track` 0x515B40 on that thread ([`with_timer`]: one sequence from 1 per process).

use sim::rng::CrtRng;
use sim::world::World;
use std::cell::RefCell;

#[derive(Default)]
struct State {
    /// The main thread's generator while no world holds it.
    main: CrtRng,
    /// The sim thread's generator while the world holds the main thread's ([`enter`]).
    sim: CrtRng,
    /// [`enter`] depth.
    depth: u32,
    /// A portrait built inside an [`enter`] region: its `srand` state, taken at [`leave`].
    pending: Option<CrtRng>,
    /// The winmm timer thread's generator (track ends).
    timer: CrtRng,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State::default());
}

/// Main-thread work on `w` starts: `w.crt` becomes the main thread's generator (nested calls only count).
pub fn enter(w: &mut World) {
    enter_rng(&mut w.crt);
}

fn enter_rng(crt: &mut CrtRng) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.depth == 0 {
            s.sim = std::mem::replace(crt, s.main);
        }
        s.depth += 1;
    });
}

/// The end of [`enter`]: the main thread's generator goes back aside, `w.crt` is the sim thread's again. `w` may be
/// another world than the one entered (an organiser load replaced it): the sim thread goes on whatever the main
/// thread loads, so it gets the state put aside.
pub fn leave(w: &mut World) {
    leave_rng(&mut w.crt);
}

fn leave_rng(crt: &mut CrtRng) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        debug_assert!(s.depth > 0, "crt::leave without enter");
        s.depth = s.depth.saturating_sub(1);
        if s.depth == 0 {
            let here = s.pending.take().unwrap_or(*crt);
            s.main = here;
            *crt = s.sim;
        }
    });
}

/// `f` on the main thread ([`enter`] .. [`leave`]).
pub fn on_main<R>(w: &mut World, f: impl FnOnce(&mut World) -> R) -> R {
    enter(w);
    let r = f(w);
    leave(w);
    r
}

/// `f` on the sim thread: inside an [`enter`] region the sim thread's state is put in `w.crt` for that time.
pub fn on_sim<R>(w: &mut World, f: impl FnOnce(&mut World) -> R) -> R {
    if !in_main() {
        return f(w);
    }
    let main = ST.with(|s| std::mem::replace(&mut w.crt, s.borrow().sim));
    let r = f(w);
    ST.with(|s| s.borrow_mut().sim = std::mem::replace(&mut w.crt, main));
    r
}

#[cfg(test)]
fn on_sim_rng(crt: &mut CrtRng, f: impl FnOnce(&mut CrtRng)) {
    if !in_main() {
        return f(crt);
    }
    let main = ST.with(|s| std::mem::replace(crt, s.borrow().sim));
    f(crt);
    ST.with(|s| s.borrow_mut().sim = std::mem::replace(crt, main));
}

/// Inside an [`enter`] region.
pub fn in_main() -> bool {
    ST.with(|s| s.borrow().depth > 0)
}

/// The main thread's generator for code outside an [`enter`] region (the front end, the drawing, the sounds).
/// Inside one the world holds it: use `World::crt` there.
pub fn with_main<R>(f: impl FnOnce(&mut CrtRng) -> R) -> R {
    ST.with(|s| f(&mut s.borrow_mut().main))
}

/// A portrait builder's `srand(seed)` and draws left the main thread's generator at `r`. Inside an [`enter`] region
/// (portraits are built when drawn, outside one in the window loop) it replaces the world's state at [`leave`].
pub fn set_main(r: CrtRng) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.depth > 0 {
            s.pending = Some(r);
        } else {
            s.main = r;
        }
    });
}

/// The main thread's state for a read-only use of `w` (a draw from a copy): the world's inside a region.
pub fn main_of(w: &World) -> CrtRng {
    if in_main() { w.crt } else { with_main(|r| *r) }
}

/// `App_restore` 0x72D4E0 started a new sim thread (back from a minimise): its generator starts at 1.
pub fn restart_sim(w: &mut World) {
    restart_sim_rng(&mut w.crt);
}

fn restart_sim_rng(crt: &mut CrtRng) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.depth > 0 {
            s.sim = CrtRng::default();
        } else {
            *crt = CrtRng::default();
        }
    });
}

/// The winmm timer thread's generator (a track's end, `CD_next_track` from `CD_poll`).
pub fn with_timer<R>(f: impl FnOnce(&mut CrtRng) -> R) -> R {
    ST.with(|s| f(&mut s.borrow_mut().timer))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `World::crt` stands for the world's generator (the World API calls these with `&mut w.crt`).
    #[test]
    fn main_and_sim_threads_keep_their_own_state() {
        let mut w = CrtRng { holdrand: 77 };
        with_main(|r| *r = CrtRng { holdrand: 5 });
        enter_rng(&mut w);
        assert_eq!(w.holdrand, 5);
        w.next();
        // nested: the same state
        enter_rng(&mut w);
        w.next();
        leave_rng(&mut w);
        // a tick inside: the sim thread's
        on_sim_rng(&mut w, |w| {
            assert_eq!(w.holdrand, 77);
            w.next();
        });
        leave_rng(&mut w);
        let mut m = CrtRng { holdrand: 5 };
        m.next();
        m.next();
        assert_eq!(with_main(|r| *r), m);
        let mut t = CrtRng { holdrand: 77 };
        t.next();
        assert_eq!(w, t);
        // a minimise inside a region: the new sim thread starts at 1, the main thread goes on
        enter_rng(&mut w);
        restart_sim_rng(&mut w);
        assert_eq!(w, m);
        leave_rng(&mut w);
        assert_eq!(w, CrtRng::default());
        // a world replaced inside a region (an organiser load) keeps the sim thread's state put aside
        let mut w = CrtRng { holdrand: 9 };
        enter_rng(&mut w);
        let mut other = w;
        leave_rng(&mut other);
        assert_eq!(other.holdrand, 9);
        assert_eq!(with_main(|r| *r), m);
        // a portrait inside a region wins over the world's state
        enter_rng(&mut w);
        set_main(CrtRng { holdrand: 1234 });
        leave_rng(&mut w);
        assert_eq!(with_main(|r| r.holdrand), 1234);
        assert!(!in_main());
    }
}
