// SPDX-License-Identifier: GPL-3.0-or-later
//! Read tracing for independent mode (stage 5 step 3, docs/status/stage5-step3.md): a record of every path the
//! program asks the install for, through [`crate::GameDir`], so the list of what still comes from the install is
//! measured, not only inventoried.
//!
//! Off by default (one atomic load per call). `game` turns it on in independent mode. Each entry is a path
//! relative to the install root (lower case, `/` separators) with the kinds of access seen:
//!
//! - `read`: the bytes were read through `GameDir::read`, `read_cat` or `read_executable`;
//! - `path`: a caller asked `GameDir::path` and then reads, lists or writes the path itself;
//! - `exists`: a presence probe;
//! - `root` (path `.`): a caller took the install folder itself and builds paths from it.
//!
//! - `pack-miss`: a pack-only read (or path) of a presentation file the pack does not have, so the picture is simply
//!   absent. Recorded only while `OPENGOC_TRACE_PACK_MISS` is set (a measuring aid for the art audit,
//!   docs/status/art-audit.md); the path is the name the loader asked for.
//!
//! What it does not see: a caller that takes `GameDir::root` and builds a path itself through the public `root` field (listed in the step 3
//! document), and reads of files outside the install. Reads that go to the pack are not recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static ON: AtomicBool = AtomicBool::new(false);
static SEEN: Mutex<BTreeMap<String, BTreeSet<&'static str>>> = Mutex::new(BTreeMap::new());

/// Starts recording (and keeps what was recorded so far).
pub fn enable() {
    ON.store(true, Ordering::SeqCst);
}

pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Forgets everything recorded (tests).
pub fn clear() {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The key of a path: relative to `root` when inside it, lower case, `/` separators.
pub(crate) fn key(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let k = rel.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if k.is_empty() { ".".into() } else { k }
}

pub(crate) fn record(root: &Path, path: &Path, kind: &'static str) {
    if !enabled() {
        return;
    }
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).entry(key(root, path)).or_default().insert(kind);
}

/// A pack-only presentation read that found no file in the pack (kind `pack-miss`). Does nothing unless tracing is on
/// and `OPENGOC_TRACE_PACK_MISS` is set, so the normal report keeps its entries.
pub(crate) fn record_pack_miss(rel: &str) {
    if !enabled() || std::env::var_os("OPENGOC_TRACE_PACK_MISS").is_none() {
        return;
    }
    let k = rel.replace('\\', "/").to_ascii_lowercase();
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).entry(k).or_default().insert("pack-miss");
}

/// The sorted list, one line per path: `<path>\t<kinds, comma separated>`.
pub fn lines() -> Vec<String> {
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.iter().map(|(p, k)| format!("{p}\t{}", k.iter().copied().collect::<Vec<_>>().join(","))).collect()
}

/// The report as printed and written: a header with the count, then [`lines`].
pub fn report() -> String {
    let lines = lines();
    let mut out = format!("install read trace: {} paths\n", lines.len());
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    out
}

/// Prints [`report`] to stderr and, when `OPENGOC_READ_TRACE` names a file, writes it there. Does nothing unless
/// tracing is on. Failure to write the file is reported on stderr, never a panic.
pub fn finish() {
    finish_to(std::env::var_os("OPENGOC_READ_TRACE").filter(|f| !f.is_empty()).as_deref().map(Path::new));
}

/// [`finish`] with the file given (`None`: stderr only).
pub fn finish_to(file: Option<&Path>) {
    if !enabled() {
        return;
    }
    let text = report();
    eprint!("{text}");
    if let Some(file) = file {
        if let Err(e) = std::fs::write(file, &text) {
            eprintln!("could not write the read trace to {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetCategory, GameDir};

    /// Entries are keyed by path, so the assertions look at this test's own unique names (other tests in the process
    /// may record their own paths while tracing is on).
    #[test]
    fn install_paths_are_recorded_and_pack_paths_are_not() {
        let root = std::env::temp_dir().join(format!("opengoc-trace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Data")).unwrap();
        std::fs::create_dir_all(root.join("pack/tables")).unwrap();
        std::fs::create_dir_all(root.join("pack/Graphics")).unwrap();
        std::fs::write(root.join("Data/TraceRead.txt"), b"x").unwrap();
        std::fs::write(root.join("TraceExe.bin"), b"x").unwrap();
        std::fs::write(root.join("pack/tables/TRACE_FAMILY.txt"), b"x").unwrap();
        std::fs::write(root.join("pack/Graphics/TracePicture.dat"), b"x").unwrap();
        let g = GameDir::new(&root).with_pack(root.join("pack"), true);
        enable();
        // install reads: by name in any case, a presence probe, a path handed to the caller, and the folder itself
        g.read("data\\tracemissing.txt").unwrap_err(); // missing file: still recorded as an attempt
        g.read("DATA/TraceRead.txt").unwrap();
        assert!(!g.exists("Data/TraceProbe.txt"));
        let _ = g.path("Data/TraceDirect");
        let _ = g.root();
        // pack reads
        g.read_cat(AssetCategory::UiArt, "Graphics/TracePicture.dat").unwrap();
        g.pack_table("TRACE_FAMILY").unwrap().unwrap();
        assert!(g.pack_has("tables/TRACE_FAMILY.txt"));
        assert!(g.pack_file("Graphics/TracePicture.dat").unwrap().is_some());
        let lines = lines();
        assert!(lines.contains(&"data/traceprobe.txt\texists".to_string()));
        assert!(lines.contains(&"data/traceread.txt\tread".to_string()));
        assert!(lines.contains(&"data/tracemissing.txt\tread".to_string()));
        assert!(lines.contains(&"data/tracedirect\tpath".to_string()));
        assert!(lines.contains(&".\troot".to_string()));
        assert!(!lines.iter().any(|l| l.contains("tracepicture") || l.contains("trace_family")), "{lines:?}");
        // sorted, one line per path, and the report adds a header and goes to the named file
        assert!(lines.windows(2).all(|w| w[0].split('\t').next() < w[1].split('\t').next()));
        let file = root.join("trace.txt");
        finish_to(Some(&file));
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.starts_with("install read trace: ") && written.contains("data/traceread.txt\tread\n"), "{written}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A pack-only read of a presentation file the pack lacks is a `pack-miss` entry, but only with the variable set;
    /// a mixed pack, which falls back to the install, records the install read instead.
    #[test]
    fn pack_only_misses_are_recorded_on_request() {
        let root = std::env::temp_dir().join(format!("opengoc-trace-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pack/Graphics")).unwrap();
        std::fs::write(root.join("pack/Graphics/HavePic.dat"), b"x").unwrap();
        let g = GameDir::new(&root).with_pack(root.join("pack"), true);
        enable();
        g.read_cat(AssetCategory::UiArt, "Graphics/MissOff.dat").unwrap_err();
        let _ = g.path_cat(AssetCategory::MapTiles, "Graphics/MissOffPath.tyl");
        assert!(!lines().iter().any(|l| l.contains("missoff")), "{:?}", lines());
        std::env::set_var("OPENGOC_TRACE_PACK_MISS", "1");
        g.read_cat(AssetCategory::UiArt, "Graphics\\MissOn.dat").unwrap_err();
        let _ = g.path_cat(AssetCategory::MapTiles, "Graphics/MissOnPath.tyl");
        g.read_cat(AssetCategory::UiArt, "Graphics/HavePic.dat").unwrap();
        let _ = g.path_cat(AssetCategory::MapTiles, "Graphics/HavePic.dat");
        let mixed = GameDir::new(&root).with_pack(root.join("pack"), false);
        mixed.read_cat(AssetCategory::UiArt, "Graphics/MissMixed.dat").unwrap_err();
        std::env::remove_var("OPENGOC_TRACE_PACK_MISS");
        let lines = lines();
        assert!(lines.contains(&"graphics/misson.dat\tpack-miss".to_string()), "{lines:?}");
        assert!(lines.contains(&"graphics/missonpath.tyl\tpack-miss".to_string()), "{lines:?}");
        assert!(!lines.iter().any(|l| l.contains("havepic")), "{lines:?}");
        assert!(lines.contains(&"graphics/missmixed.dat\tread".to_string()), "{lines:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
