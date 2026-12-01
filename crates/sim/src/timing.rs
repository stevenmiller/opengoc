// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase timings for the performance audit (`docs/status/perf.md`), switched on with `GX_TIMING=1`.
//!
//! No external crates and no allocation on the hot path when it is off: [`phase`] only tests one atomically cached
//! flag. When it is on, each named phase's total and call count are accumulated (a `Mutex` taken once per phase call,
//! which is acceptable for a measuring run) and [`report`] prints them sorted by total time. The numbers are
//! wall-clock on the measuring machine; they never enter the simulation, so a run with and without `GX_TIMING` gives
//! the same results.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 0 = not checked yet, 1 = off, 2 = on.
static STATE: AtomicU8 = AtomicU8::new(0);

/// Whether the timings are on (`GX_TIMING` set and not empty/0).
pub fn enabled() -> bool {
    match STATE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => {
            let on = std::env::var_os("GX_TIMING").is_some_and(|v| !v.is_empty() && v != "0");
            STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
    }
}

struct Entry {
    total: Duration,
    calls: u64,
}

static PHASES: Mutex<Option<Vec<(&'static str, Entry)>>> = Mutex::new(None);

/// Runs `f`, adding its time to the phase `name` when [`enabled`].
#[inline]
pub fn phase<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    if !enabled() {
        return f();
    }
    let t = Instant::now();
    let out = f();
    let d = t.elapsed();
    let Ok(mut g) = PHASES.lock() else { return out };
    let v = g.get_or_insert_with(Vec::new);
    match v.iter_mut().find(|(n, _)| *n == name) {
        Some((_, e)) => {
            e.total += d;
            e.calls += 1;
        }
        None => v.push((name, Entry { total: d, calls: 1 })),
    }
    out
}

/// Adds a measured duration to `name` (for a phase whose timer the caller took).
pub fn add(name: &'static str, d: Duration) {
    let Ok(mut g) = PHASES.lock() else { return };
    let v = g.get_or_insert_with(Vec::new);
    match v.iter_mut().find(|(n, _)| *n == name) {
        Some((_, e)) => {
            e.total += d;
            e.calls += 1;
        }
        None => v.push((name, Entry { total: d, calls: 1 })),
    }
}

/// [`add`] with a name built at run time (e.g. a goal-tree node kind).
pub fn add_str(name: &str, d: Duration) {
    let Ok(mut g) = PHASES.lock() else { return };
    let v = g.get_or_insert_with(Vec::new);
    match v.iter_mut().find(|(n, _)| *n == name) {
        Some((_, e)) => {
            e.total += d;
            e.calls += 1;
        }
        None => v.push((Box::leak(name.to_string().into_boxed_str()), Entry { total: d, calls: 1 })),
    }
}

/// Prints the accumulated phases (total ms, calls, ms per call), largest total first, then clears them.
pub fn report(label: &str) {
    if !enabled() {
        return;
    }
    let Ok(mut g) = PHASES.lock() else { return };
    let Some(mut v) = g.take() else { return };
    v.sort_by(|a, b| b.1.total.cmp(&a.1.total));
    let mut line = format!("timing {label}:");
    for (n, e) in &v {
        let ms = e.total.as_secs_f64() * 1e3;
        line += &format!(" {n} {ms:.1} ms/{} calls ({:.3} ms/call);", e.calls, ms / e.calls.max(1) as f64);
    }
    eprintln!("{line}");
}
