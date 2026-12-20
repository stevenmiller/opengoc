// SPDX-License-Identifier: GPL-3.0-or-later
//! The test fixtures of this crate are the owner's emulator / editor goldens (`git archive` does not carry them:
//! they live in the .gitignore keep-out list). A clean checkout has none of them, so every `include!` /
//! `include_str!` of one would fail to build this crate's tests. This script stages each file under
//! `OUT_DIR/fixtures/<path relative to the crate root>`: the real file when it is there, an empty stub otherwise.
//! The test sources include from `OUT_DIR` and print "skipped: ..." when a staged file is empty.
use std::path::PathBuf;
#[path = "../../tools/windows_icon.rs"]
mod windows_icon;

/// Every fixture a test includes, relative to the crate root.
const FIXTURES: &[&str] = &[
    "tests/street_cut/audit_sadasd.txt",
    "tests/street_cut/audit_scene1_t800.txt",
    "tests/street_cut/audit_tutorial3.txt",
    "tests/street_cut/audit_week25.txt",
    "tests/street_cut/audit_week25_640.txt",
    "tests/street_cut/audit_week25_640_cut.txt",
    "tests/street_cut/audit_week25_t1500.txt",
    "tests/street_cut/audit_week25_throw120.txt",
    "tests/street_cut/audit_week25_throw40.txt",
    "tests/street_cut/audit_week25_throw60_k90.txt",
    "tests/street_cut/audit_week25_w1t1000.txt",
    "tests/street_cut/audit_week25_w1t7300_k6.txt",
    "tests/street_cut/audit_week25_w1t7310.txt",
    "tests/street_cut/audit_week26.txt",
    "tests/street_cut/audit_week3_t600.txt",
    "tests/street_cut/marks_week25_w1t1000s.txt",
    "tests/street_cut/marks_week25_w1t7310.txt",
    "tests/street_cut/marks_week25_w1t7310s.txt",
    "tests/street_cut/week3.txt",
    "tests/street_cut/week3_items.txt",
    "tests/street_sort/case1.order",
    "tests/street_sort/case1.spec",
    "tests/street_sort/case2.order",
    "tests/street_sort/case2.spec",
    "tests/street_sort/case3.order",
    "tests/street_sort/case3.spec",
    "tests/team_name/golden.txt",
];

// Local test builds may not supply the release builder's GX_BUILD_ID. Track HEAD and
// its branch ref (including linked worktrees) so feedback names the actual build.
fn feedback_commit() {
    println!("cargo:rerun-if-env-changed=GX_BUILD_ID");
    if std::env::var_os("GX_BUILD_ID").is_some() {
        return;
    }
    let git = |args: &[&str]| {
        let result = std::process::Command::new("git").args(args).output().ok()?;
        result.status.success().then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
    };
    if let Some(id) = git(&["rev-parse", "--short", "HEAD"]) {
        println!("cargo:rustc-env=FEEDBACK_COMMIT={id}");
        for name in [Some("HEAD".to_owned()), git(&["symbolic-ref", "-q", "HEAD"])].into_iter().flatten() {
            if let Some(path) = git(&["rev-parse", "--git-path", &name]) {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
}

fn main() {
    feedback_commit();
    windows_icon::embed("opengoc.ico");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    for rel in FIXTURES {
        let dst = out.join("fixtures").join(rel);
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir).expect("fixture dir");
        }
        let body = std::fs::read_to_string(rel).unwrap_or_default();
        std::fs::write(&dst, body).unwrap_or_else(|e| panic!("{}: {e}", dst.display()));
        println!("cargo:rerun-if-changed={rel}");
    }
}
