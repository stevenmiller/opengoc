// SPDX-License-Identifier: GPL-3.0-or-later
//! Robustness of loading the player's own files (`docs/status/robustness.md`): the `formats` fuzz harness
//! (`crates/formats/tests/fuzz_save.rs`) covers the reader; this covers the whole load a player triggers — `Session::load`
//! on a mutated copy of every installed save. Each case must be a session or a clean `Err` with a message the front
//! end can show; never a panic or a hang. Deterministic (fixed seed), nothing is written into the install (the
//! mutated file goes to the temp folder and is deleted afterwards).
#![cfg(test)]

use crate::session::Session;
use formats::GameDir;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A deterministic xorshift64* generator (no external crates), as in the formats harness.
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

fn game_dir() -> Option<GameDir> {
    GameDir::locate(&[]).ok()
}

fn state_files(g: &GameDir) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Tutorials", "Multiplayer Scenarios"] {
        let Ok(rd) = std::fs::read_dir(g.path(dir)) else { continue };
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

/// One corrupted copy of `base`: a truncation, bit flips, a corrupted length/count-sized u32 or a slice edit.
fn mutate(base: &[u8], rng: &mut Rng) -> (String, Vec<u8>) {
    match rng.below(4) {
        0 => {
            let cut = rng.below(base.len().max(1));
            (format!("truncated at {cut}"), base[..cut].to_vec())
        }
        1 => {
            let mut b = base.to_vec();
            for _ in 0..1 + rng.below(8) {
                let at = rng.below(b.len().max(1));
                if at < b.len() {
                    b[at] ^= 1 << rng.below(8);
                }
            }
            ("bit flips".into(), b)
        }
        2 => {
            let mut b = base.to_vec();
            if b.len() >= 8 {
                let at = rng.below(b.len() / 4) * 4;
                let values = [0u32, 1, base.len() as u32, (base.len() as u32).saturating_mul(2), u32::MAX];
                let v = values[rng.below(values.len())];
                b[at..at + 4].copy_from_slice(&v.to_le_bytes());
                (format!("u32 at {at} = {v:#x}"), b)
            } else {
                ("unchanged (too short)".into(), b)
            }
        }
        _ => {
            let mut b = base.to_vec();
            if b.len() > 64 {
                let at = rng.below(b.len() - 32);
                let n = 1 + rng.below(32);
                if rng.below(2) == 0 {
                    b.drain(at..(at + n).min(b.len()));
                    (format!("deleted {n} bytes at {at}"), b)
                } else {
                    let chunk: Vec<u8> = b[at..(at + n).min(b.len())].to_vec();
                    b.splice(at..at, chunk);
                    (format!("duplicated {n} bytes at {at}"), b)
                }
            } else {
                ("unchanged (too short)".into(), b)
            }
        }
    }
}

/// The case's wall-clock cap: a load of a healthy file takes tens of milliseconds; a damaged one must fail fast.
const CASE_TIME: Duration = Duration::from_millis(20_000);

/// Runs `f` on a worker thread inside `catch_unwind`; `Err` for a panic or a timeout.
fn guarded(name: String, f: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let t = Instant::now();
    std::thread::Builder::new().name(name.clone()).stack_size(16 * 1024 * 1024).spawn(move || {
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

/// A mutated *chunk payload* of a file, re-packed: (description, packed bytes). The container and the chunk lengths
/// stay consistent, so this is the class that reaches `World::from_save` with structurally valid but nonsense data.
fn mutate_payload(base: &[u8], rng: &mut Rng) -> Option<(String, Vec<u8>)> {
    let mut chunks = formats::chunks::load_packed(base).ok()?;
    let ci = rng.below(chunks.len());
    let len = chunks[ci].data.len();
    if len == 0 {
        return None;
    }
    let id = chunks[ci].id;
    match rng.below(3) {
        0 => chunks[ci].data.truncate(rng.below(len)),
        1 => {
            for _ in 0..1 + rng.below(6) {
                let at = rng.below(len);
                chunks[ci].data[at] ^= 1 << rng.below(8);
            }
        }
        _ => {
            if len >= 4 {
                let at = rng.below(len / 4) * 4;
                let values = [0u32, 1, len as u32, (len as u32).saturating_mul(2), u32::MAX];
                let v = values[rng.below(values.len())];
                chunks[ci].data[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    let packed = formats::save::write::write_packed(&chunks).ok()?;
    Some((format!("chunk {id} payload ({len} bytes)"), packed))
}

/// A *semantic* corruption the container and chunk readers cannot catch: ids inside chunk 12 (the references) are
/// replaced with other, valid object ids, so the world builder links an object of the wrong class where a specific
/// class is expected. Returns the re-packed file.
fn mutate_refs(base: &[u8], rng: &mut Rng) -> Option<(String, Vec<u8>)> {
    // plausible ids: the ids chunk 12 itself carries (every list entry is a game id), taken as the distinct
    // 4-byte-aligned values in a sane range
    let mut chunks = formats::chunks::load_packed(base).ok()?;
    let ci = chunks.iter().position(|c| c.id == 12)?;
    let len = chunks[ci].data.len();
    if len < 64 {
        return None;
    }
    let mut ids: Vec<u32> = chunks[ci].data.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).filter(|&v| v != 0 && v < 1 << 24).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() < 4 {
        return None;
    }
    let mut hits = 0;
    for _ in 0..1 + rng.below(4) {
        let at = rng.below(len / 4) * 4;
        let v = ids[rng.below(ids.len())];
        chunks[ci].data[at..at + 4].copy_from_slice(&v.to_le_bytes());
        hits += 1;
    }
    let packed = formats::save::write::write_packed(&chunks).ok()?;
    Some((format!("{hits} reference id(s) repointed"), packed))
}

/// Every installed state file, mutated a few ways, loaded through `Session::load`: a session or a clean `Err` with a
/// non-empty message. `#[ignore]`d because a load builds the whole world (the formats-level fuzz runs by default).
#[test]
#[ignore]
fn every_mutated_save_loads_or_reports_an_error() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let files = state_files(&g);
    if files.is_empty() {
        eprintln!("skipped: the install has no state files");
        return;
    }
    let dir = std::env::temp_dir().join(format!("gx_robustness_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut rng = Rng::new(0x10AD_5EED);
    let (mut cases, mut failures) = (0u32, Vec::new());
    for f in &files {
        let base = std::fs::read(f).expect("state file");
        for k in 0..10 {
            let (desc, bytes) = match k {
                k if k < 6 => mutate(&base, &mut rng),
                6 | 7 => mutate_payload(&base, &mut rng).unwrap_or_else(|| mutate(&base, &mut rng)),
                _ => mutate_refs(&base, &mut rng).unwrap_or_else(|| mutate(&base, &mut rng)),
            };
            let tmp = dir.join(format!("m{k}.bin"));
            std::fs::write(&tmp, &bytes).expect("write the mutated copy");
            let label = format!("{} [{desc}]", f.display());
            let g2 = g.clone();
            let p2 = tmp.clone();
            let l2 = label.clone();
            let r = guarded(label.clone(), move || match Session::load(&g2, &p2.to_string_lossy()) {
                Ok(_) => {}
                Err(e) => assert!(!e.is_empty(), "{l2}: empty error message"),
            });
            cases += 1;
            if let Err(e) = r {
                failures.push(format!("{label}: {e}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("session fuzz: {cases} mutated loads over {} files", files.len());
    assert!(failures.is_empty(), "{} failing case(s):\n{}", failures.len(), failures.join("\n"));
}
