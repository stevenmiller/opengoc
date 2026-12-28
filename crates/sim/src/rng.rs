// SPDX-License-Identifier: GPL-3.0-or-later
//! Random numbers (docs/systems/rng.md).

use std::cell::RefCell;
use std::panic::Location;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug)]
struct DrawTrace {
    week: u32,
    tick: u32,
    count: u32,
    object: u32,
}

thread_local! {
    static DRAW_TRACE: RefCell<Option<DrawTrace>> = const { RefCell::new(None) };
}

static DRAW_TRACE_ON: AtomicBool = AtomicBool::new(false);

/// Starts the private per-draw trace used by the live-loop comparison harness.
pub fn draw_trace_begin(week: u32, tick: u32) {
    DRAW_TRACE.with(|trace| {
        *trace.borrow_mut() = Some(DrawTrace {
            week,
            tick,
            count: 0,
            object: 0,
        })
    });
    DRAW_TRACE_ON.store(true, Ordering::Relaxed);
}

/// Ends the private per-draw trace and records the seed after this tick.
pub fn draw_trace_end(seed: u32) {
    DRAW_TRACE_ON.store(false, Ordering::Relaxed);
    DRAW_TRACE.with(|trace| {
        if let Some(trace) = trace.borrow_mut().take() {
            eprintln!(
                "PORTDR_END week={} tick={} draws={} seed={seed:08x}",
                trace.week, trace.tick, trace.count
            );
        }
    });
}

/// Updates per-draw attribution while tracing; no work is done in normal simulation runs.
pub fn draw_trace_set_object(id: u32) {
    if !DRAW_TRACE_ON.load(Ordering::Relaxed) {
        return;
    }
    DRAW_TRACE.with(|trace| {
        if let Some(trace) = trace.borrow_mut().as_mut() {
            trace.object = id;
        }
    });
}

pub fn draw_trace_active() -> bool {
    DRAW_TRACE_ON.load(Ordering::Relaxed)
}

#[track_caller]
fn trace_draw(seed: u32, next_seed: u32) {
    if !DRAW_TRACE_ON.load(Ordering::Relaxed) {
        return;
    }
    let caller = Location::caller();
    let file = caller.file().replace('\\', "/");
    let site = if let Some((_, tail)) = file.rsplit_once("/crates/sim/") {
        format!("crates/sim/{tail}").replace('/', "\\")
    } else {
        file
    };
    DRAW_TRACE.with(|trace| {
        if let Some(trace) = trace.borrow_mut().as_mut() {
            let value = GameRng::value_of(next_seed);
            eprintln!("PORTDR week={} tick={} n={} seed={seed:08x} value={value} arg=- object={} site={site}:{}",
                trace.week, trace.tick, trace.count, trace.object, caller.line());
            trace.count += 1;
        }
    });
}

/// The game's own generator (`rand` 0x712500): the Microsoft C runtime LCG on a seed of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct GameRng {
    /// Current state (global 0x9008E4).
    pub seed: u32,
    /// The value last passed to `srand` (global 0x9008E0).
    pub initial_seed: u32,
}

impl GameRng {
    /// `srand` (0x7124F0).
    pub fn new(seed: u32) -> GameRng {
        GameRng { seed, initial_seed: seed }
    }

    fn step(seed: u32) -> u32 {
        seed.wrapping_mul(214_013).wrapping_add(2_531_011)
    }

    /// Run 82 u: the multiplier and increment of `k` steps at once (`seed` after `k` draws = `a·seed + c`).
    pub const fn jump(k: u32) -> (u32, u32) {
        let (mut a, mut c, mut i) = (1u32, 0u32, 0);
        while i < k {
            a = a.wrapping_mul(214_013);
            c = c.wrapping_mul(214_013).wrapping_add(2_531_011);
            i += 1;
        }
        (a, c)
    }

    /// Run 82 an: [`GameRng::jump`] for any `k` in O(log k) steps (the affine map `seed -> a·seed + c` squared).
    pub fn jump_by(mut k: u64) -> (u32, u32) {
        let (mut a, mut c) = (1u32, 0u32);
        let (mut pa, mut pc) = (214_013u32, 2_531_011u32);
        while k != 0 {
            if k & 1 != 0 {
                // apply the power after the steps so far: seed -> pa·(a·seed + c) + pc
                a = pa.wrapping_mul(a);
                c = pa.wrapping_mul(c).wrapping_add(pc);
            }
            pc = pa.wrapping_mul(pc).wrapping_add(pc);
            pa = pa.wrapping_mul(pa);
            k >>= 1;
        }
        (a, c)
    }

    /// The value of a draw that left the seed at `seed` (as [`GameRng::next`] returns it).
    #[inline]
    pub const fn value_of(seed: u32) -> u32 {
        (seed >> 16) & 0x7FFF
    }

    /// `rand()`: 0..=32767.
    #[track_caller]
    pub fn next(&mut self) -> i32 {
        let seed = self.seed;
        let next_seed = Self::step(seed);
        trace_draw(seed, next_seed);
        self.seed = next_seed;
        ((self.seed >> 16) & 0x7FFF) as i32
    }

    /// `rand_peek` (0x712530): the next value without advancing.
    pub fn peek(&self) -> i32 {
        ((Self::step(self.seed) >> 16) & 0x7FFF) as i32
    }

    /// `rand() % n` as the game writes it (C `%` on non-negative ints; `n` must not be 0 — the original would
    /// raise a divide error).
    #[track_caller]
    pub fn below(&mut self, n: i32) -> i32 {
        self.next() % n
    }

    /// What a save stores in chunk 2: the next random value (0x65D320), not the seed.
    pub fn save_value(&self) -> u32 {
        self.peek() as u32
    }

    /// Loading a save reseeds with the stored value (0x657D90): the sequence differs from playing on.
    pub fn after_load(stored: u32) -> GameRng {
        GameRng::new(stored)
    }
}

/// The C runtime `rand()` (0x76B160): same formula, per-thread state starting at 1, never seeded or saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct CrtRng {
    pub holdrand: u32,
}

impl Default for CrtRng {
    fn default() -> CrtRng {
        CrtRng { holdrand: 1 }
    }
}

impl CrtRng {
    pub fn next(&mut self) -> i32 {
        self.holdrand = self.holdrand.wrapping_mul(214_013).wrapping_add(2_531_011);
        ((self.holdrand >> 16) & 0x7FFF) as i32
    }
}

/// Run 82 u: `a % d` for a draw `a` (0..=32767) and `1 <= d < 32768` by a multiply (exact there: test
/// `rem15_is_the_remainder`); the divide was most of the draw loops' time.
#[derive(Debug, Clone, Copy)]
pub struct Rem15 {
    d: u32,
    m: u64,
}

impl Rem15 {
    pub fn new(d: u32) -> Rem15 {
        assert!((1..32768).contains(&d));
        Rem15 { d, m: u64::from(u32::MAX) / u64::from(d) + 1 }
    }

    #[inline]
    pub fn rem(self, a: u32) -> u32 {
        let q = ((u64::from(a) * self.m) >> 32) as u32;
        a - q * self.d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run 82 an: `jump_by(k)` is `k` single steps.
    #[test]
    fn jump_by_is_k_steps() {
        for k in (0..300u64).chain([1000, 4097, 199_999, 200_000]) {
            let (a, c) = GameRng::jump_by(k);
            for seed in [0u32, 1, 12345, 0xDEAD_BEEF, u32::MAX] {
                let mut r = GameRng::new(seed);
                for _ in 0..k {
                    r.next();
                }
                assert_eq!(a.wrapping_mul(seed).wrapping_add(c), r.seed, "k {k} seed {seed}");
            }
        }
    }

    #[test]
    fn rem15_is_the_remainder() {
        for d in (1..2100).chain([4095, 4096, 4097, 8191, 16383, 16384, 32767]) {
            let r = Rem15::new(d);
            for a in 0..32768 {
                assert_eq!(r.rem(a), a % d, "{a} % {d}");
            }
        }
    }

    #[test]
    fn jump_is_k_steps() {
        let mut g = GameRng::new(0x1234_5678);
        for k in 0..20 {
            let (a, c) = GameRng::jump(k);
            assert_eq!(a.wrapping_mul(0x1234_5678).wrapping_add(c), g.seed, "k = {k}");
            g.next();
        }
    }

    #[test]
    fn matches_msvc_rand() {
        // Microsoft C rand() after srand(1): 41, 18467, 6334, 26500, 19169
        let mut r = GameRng::new(1);
        let v: Vec<i32> = (0..5).map(|_| r.next()).collect();
        assert_eq!(v, [41, 18467, 6334, 26500, 19169]);
        let mut c = CrtRng::default();
        assert_eq!(c.next(), 41);
    }

    #[test]
    fn peek_does_not_advance() {
        let mut r = GameRng::new(12345);
        let p = r.peek();
        assert_eq!(r.next(), p);
    }

    #[test]
    fn save_and_load_reseeds_from_the_next_value() {
        let mut playing = GameRng::new(777);
        playing.next();
        let stored = playing.save_value();
        let mut loaded = GameRng::after_load(stored);
        assert_eq!(stored as i32, playing.next()); // the stored value is the value playing on would draw next
        assert_ne!(loaded.next(), playing.next()); // after loading the sequences diverge
    }
}
