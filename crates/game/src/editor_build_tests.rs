// SPDX-License-Identifier: GPL-3.0-or-later
//! The map editor (`crates/editor`) compiles about thirty of this crate's source files into its own binary by
//! `#[path]` (`crates/editor/src/main.rs`), so a change here can break the editor's build while every game test still
//! passes; it happened on 2026-12-16, 12-17 and 12-19 and was found only by a later workspace build. This test runs
//! `cargo check --release -p editor --bins --tests` (the editor binary and its integration tests; the editor's own
//! unit-test build is empty on purpose, so `cargo test --workspace --bins` does not compile the editor's code) and
//! fails with the compiler's messages. The first run checks the editor's dependencies (about two minutes); later runs
//! only what changed. Set `OPENGOC_SKIP_EDITOR_CHECK=1` to skip it (it says so). docs/dev-rules.md, rule 9.

use std::path::Path;
use std::process::Command;

#[test]
fn the_map_editor_still_compiles() {
    if std::env::var_os("OPENGOC_SKIP_EDITOR_CHECK").is_some() {
        return eprintln!("skipped: OPENGOC_SKIP_EDITOR_CHECK is set (the map editor's build is not checked)");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let o = Command::new(cargo)
        .current_dir(&root)
        .args(["check", "--release", "-p", "editor", "--bins", "--tests", "--message-format", "short", "--quiet"])
        .output()
        .expect("cargo runs");
    let err = String::from_utf8_lossy(&o.stderr);
    let errors: Vec<&str> = err.lines().filter(|l| l.contains("error")).take(40).collect();
    assert!(
        o.status.success(),
        "the map editor (crates/editor) no longer compiles: a game source file it includes by #[path] \
         (crates/editor/src/main.rs) changed. Fix the editor in the same change.\n{}",
        if errors.is_empty() { err.to_string() } else { errors.join("\n") }
    );
}
