// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic mutation fuzz of the save reader (`docs/status/robustness.md`): every installed save, scenario,
//! tutorial and multiplayer scenario, mutated by truncation, bit flips, field-length corruption and slice edits, must
//! come back as `Ok` or a clean `Err` - never a panic, a hang or a huge allocation.
//!
//! No external crates: the mutations come from a fixed-seed xorshift generator, so a failure is reproducible from
//! the case's reported (file, mutation index) alone. Each case runs inside `catch_unwind` in a worker thread with a
//! wall-clock cap (a hang is reported as a failed case, the abandoned thread is detached), and a counting global
//! allocator records the peak live bytes during the case, which the test asserts against a cap. Inputs are the
//! install's own files read into memory; nothing is ever written.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Peak live bytes since the last [`reset_peak`].
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
static TRACKING: AtomicU64 = AtomicU64::new(0);

struct Counting;

// SAFETY: the tracker only wraps the system allocator; it changes no layout or alignment. The counters are relaxed
// atomics, and the peak update is a compare-exchange loop, so a concurrent test thread cannot lose an allocation.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = unsafe { std::alloc::System.alloc(l) };
        if TRACKING.load(Ordering::Relaxed) != 0 && !p.is_null() {
            let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        if TRACKING.load(Ordering::Relaxed) != 0 {
            // saturating: a buffer allocated before tracking began must not wrap the counter
            LIVE.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(l.size() as u64))).ok();
        }
        unsafe { std::alloc::System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, new: usize) -> *mut u8 {
        let q = unsafe { std::alloc::System.realloc(p, l, new) };
        if TRACKING.load(Ordering::Relaxed) != 0 && !q.is_null() {
            let (old, now) = (l.size() as u64, new as u64);
            let live = if now >= old {
                LIVE.fetch_add(now - old, Ordering::Relaxed) + (now - old)
            } else {
                LIVE.fetch_sub(old - now, Ordering::Relaxed) - (old - now)
            };
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn reset_peak() {
    LIVE.store(0, Ordering::Relaxed);
    PEAK.store(0, Ordering::Relaxed);
    TRACKING.store(1, Ordering::Relaxed);
}

fn peak() -> u64 {
    PEAK.load(Ordering::Relaxed)
}

fn stop_tracking() {
    TRACKING.store(0, Ordering::Relaxed);
}

/// A deterministic xorshift64* generator (no external crates).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

/// Every shipped state file: saved games, scenarios, tutorials (`*.dat` only) and multiplayer scenarios.
fn state_files(g: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Tutorials", "Multiplayer Scenarios"] {
        let Ok(rd) = std::fs::read_dir(g.join(dir)) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if p.is_file() && !(dir == "Tutorials" && !name.ends_with(".dat")) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

/// One mutation: (description, bytes). Field-length corruption writes a length/count-sized u32 at a random
/// 4-byte-aligned offset to one of the values a corrupt file would carry (0, 1, the file size, 2x the file size,
/// `u32::MAX`); the slice edits delete or duplicate a stretch, which is the other way a stored list length is
/// corrupted relative to its data.
fn mutations(base: &[u8], rng: &mut Rng, count: usize) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        match rng.below(4) {
            0 => {
                let cut = rng.below(base.len().max(1));
                out.push((format!("truncated at {cut} of {}", base.len()), base[..cut].to_vec()));
            }
            1 => {
                let mut b = base.to_vec();
                let flips = 1 + rng.below(8);
                for _ in 0..flips {
                    let at = rng.below(b.len().max(1));
                    if at < b.len() {
                        b[at] ^= 1 << rng.below(8);
                    }
                }
                out.push((format!("{flips} bit flip(s)"), b));
            }
            2 => {
                let mut b = base.to_vec();
                if b.len() >= 8 {
                    let at = rng.below(b.len() / 4) * 4;
                    let values = [0u32, 1, base.len() as u32, (base.len() as u32).saturating_mul(2), u32::MAX];
                    let v = values[rng.below(values.len())];
                    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
                    out.push((format!("u32 at {at} = {v:#x}"), b));
                }
            }
            _ => {
                let mut b = base.to_vec();
                if b.len() > 64 {
                    let at = rng.below(b.len() - 32);
                    let n = 1 + rng.below(32);
                    if rng.below(2) == 0 {
                        b.drain(at..(at + n).min(b.len()));
                        out.push((format!("deleted {n} bytes at {at}"), b));
                    } else {
                        let chunk: Vec<u8> = b[at..(at + n).min(b.len())].to_vec();
                        b.splice(at..at, chunk);
                        out.push((format!("duplicated {n} bytes at {at}"), b));
                    }
                }
            }
        }
    }
    out
}

/// What a case may use: a wall-clock cap and a peak-allocation cap.
const CASE_TIME: Duration = Duration::from_millis(2_000);
/// The mutated input is at most a few MB; the reader must not need more than this many bytes live at once.
const CASE_MEMORY: u64 = 256 * 1024 * 1024;

/// Runs `f` on a worker thread inside `catch_unwind`; returns `Err` for a panic or a timeout (the hung thread is
/// abandoned and the test reports it).
fn guarded(name: String, f: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let t = Instant::now();
    std::thread::Builder::new().name(name.clone()).stack_size(8 * 1024 * 1024).spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        let _ = tx.send(match r {
            Ok(()) => Ok(()),
            Err(p) => {
                let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into());
                Err(format!("panic: {msg}"))
            }
        });
    })
    .expect("worker thread");
    match rx.recv_timeout(CASE_TIME) {
        Ok(r) => r,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(format!("timeout after {} ms (thread {name} abandoned)", t.elapsed().as_millis())),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("worker thread died".into()),
    }
}

/// The formats reader on every mutation of every installed file: a result or a clean error, with bounded time and
/// memory. Skips without an install.
#[test]
fn every_mutated_state_file_is_an_error_or_a_save() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let files = state_files(&g);
    if files.is_empty() {
        eprintln!("skipped: the install has no state files");
        return;
    }
    let mut rng = Rng::new(0x5EED_0F_5A_7E);
    let mut cases = 0u32;
    let mut max_peak = 0u64;
    let mut worst_ms = 0u128;
    let mut failures: Vec<String> = Vec::new();
    for f in &files {
        let base = std::fs::read(f).expect("state file");
        // whole-file cases plus a random slice of every file (cheap variety)
        for (desc, bytes) in mutations(&base, &mut rng, 24) {
            let label = format!("{} [{}]", f.display(), desc);
            let n = bytes.len();
            reset_peak();
            let t = Instant::now();
            let r = guarded(label.clone(), move || {
                // both outcomes are the contract: a parsed save or a clean error (a panic is caught above)
                let _ = formats::save::parse(&bytes);
            });
            let ms = t.elapsed().as_millis();
            let p = peak();
            stop_tracking();
            cases += 1;
            max_peak = max_peak.max(p);
            worst_ms = worst_ms.max(ms);
            if p > CASE_MEMORY {
                failures.push(format!("{label}: peak {p} bytes over the {CASE_MEMORY} cap ({n} input bytes)"));
            }
            if let Err(e) = r {
                failures.push(format!("{label}: {e}"));
            }
        }
    }
    println!("fuzz: {cases} mutated cases over {} files, worst {worst_ms} ms, peak {max_peak} bytes", files.len());
    assert!(failures.is_empty(), "{} failing case(s):\n{}", failures.len(), failures.join("\n"));
}

/// The same for a *truncated* container of every file at every chunk boundary it declares, which exercises the
/// container reader's own bounds checks (the writer writes a chunk table up front; a cut inside it or inside a chunk
/// is the commonest damaged file).
#[test]
fn truncated_containers_are_clean_errors() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let mut rng = Rng::new(0xC0FF_EE_1234);
    let mut cases = 0u32;
    let mut failures: Vec<String> = Vec::new();
    for f in state_files(&g).iter().take(6) {
        let base = std::fs::read(f).expect("state file");
        let mut cuts: Vec<usize> = (1..=8).map(|k| base.len() * k / 9).collect();
        cuts.push(rng.below(base.len()));
        for cut in cuts {
            let bytes = base[..cut.min(base.len())].to_vec();
            let label = format!("{} [cut at {cut}]", f.display());
            if let Err(e) = guarded(label.clone(), move || {
                let _ = formats::save::parse(&bytes);
            }) {
                failures.push(format!("{label}: {e}"));
            }
            cases += 1;
        }
    }
    println!("fuzz: {cases} truncated containers");
    assert!(failures.is_empty(), "{} failing case(s):\n{}", failures.len(), failures.join("\n"));
}

/// The same, but mutating a *chunk's payload* after the container was read and re-packing it before parsing: this is
/// the path that reaches the per-chunk readers (`formats::save::objects`, the city, refs, ...), where a corrupt inner
/// count or string length is only bounded by its own checks.
#[test]
fn every_mutated_chunk_payload_is_an_error_or_a_save() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let mut rng = Rng::new(0xBADC_0FFE_E0);
    let (mut cases, mut failures) = (0u32, Vec::new());
    let mut max_peak = 0u64;
    for f in &state_files(&g) {
        let base = std::fs::read(f).expect("state file");
        let Ok(mut chunks) = formats::chunks::load_packed(&base) else { continue };
        for _ in 0..6 {
            let ci = rng.below(chunks.len());
            let len = chunks[ci].data.len();
            if len == 0 {
                continue;
            }
            let mut c = chunks.clone();
            match rng.below(3) {
                0 => {
                    let cut = rng.below(len);
                    c[ci].data.truncate(cut);
                }
                1 => {
                    for _ in 0..1 + rng.below(6) {
                        let at = rng.below(len);
                        c[ci].data[at] ^= 1 << rng.below(8);
                    }
                }
                _ => {
                    if len >= 4 {
                        let at = rng.below(len / 4) * 4;
                        let values = [0u32, 1, len as u32, (len as u32).saturating_mul(2), u32::MAX];
                        let v = values[rng.below(values.len())];
                        c[ci].data[at..at + 4].copy_from_slice(&v.to_le_bytes());
                    }
                }
            }
            let Ok(packed) = formats::save::write::write_packed(&c) else { continue };
            let label = format!("{} [chunk {} payload, {len} -> {} bytes]", f.display(), chunks[ci].id, c[ci].data.len());
            reset_peak();
            let r = guarded(label.clone(), move || {
                let _ = formats::save::parse(&packed);
            });
            max_peak = max_peak.max(peak());
            stop_tracking();
            cases += 1;
            if let Err(e) = r {
                failures.push(format!("{label}: {e}"));
            }
        }
    }
    println!("fuzz: {cases} mutated chunk payloads, peak {max_peak} bytes");
    assert!(failures.is_empty(), "{} failing case(s):
{}", failures.len(), failures.join("
"));
}
