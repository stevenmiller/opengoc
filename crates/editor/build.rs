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
    "tests/play_original/avenue.txt",
    "tests/play_original/avenue_week.txt",
    "tests/play_original/avenue_wk.txt",
    "tests/play_original/avenue_wkend.txt",
    "tests/play_original/church_split.txt",
    "tests/play_original/church_split_week.txt",
    "tests/play_original/church_split_wk.txt",
    "tests/play_original/church_split_wkend.txt",
    "tests/play_original/clear_park.txt",
    "tests/play_original/clear_park_week.txt",
    "tests/play_original/clear_park_wk.txt",
    "tests/play_original/clear_park_wkend.txt",
    "tests/play_original/crossing_split.txt",
    "tests/play_original/crossing_split_week.txt",
    "tests/play_original/crossing_split_wk.txt",
    "tests/play_original/crossing_split_wkend.txt",
    "tests/play_original/export.txt",
    "tests/play_original/export_week.txt",
    "tests/play_original/export_wk.txt",
    "tests/play_original/export_wkend.txt",
    "tests/play_original/layout_noriver.txt",
    "tests/play_original/layout_noriver_week.txt",
    "tests/play_original/layout_noriver_wk.txt",
    "tests/play_original/layout_noriver_wkend.txt",
    "tests/play_original/layout_rail.txt",
    "tests/play_original/layout_rail_week.txt",
    "tests/play_original/layout_rail_wk.txt",
    "tests/play_original/layout_rail_wkend.txt",
    "tests/play_original/layout_river.txt",
    "tests/play_original/layout_river_week.txt",
    "tests/play_original/layout_river_wk.txt",
    "tests/play_original/layout_river_wkend.txt",
    "tests/play_original/layout_tram.txt",
    "tests/play_original/layout_tram_week.txt",
    "tests/play_original/layout_tram_wk.txt",
    "tests/play_original/layout_tram_wkend.txt",
    "tests/play_original/merge.txt",
    "tests/play_original/merge_week.txt",
    "tests/play_original/merge_wk.txt",
    "tests/play_original/merge_wkend.txt",
    "tests/play_original/move_hq.txt",
    "tests/play_original/move_hq_week.txt",
    "tests/play_original/move_hq_wk.txt",
    "tests/play_original/move_hq_wkend.txt",
    "tests/play_original/new_hq.txt",
    "tests/play_original/new_hq_lt.txt",
    "tests/play_original/new_hq_lt_week.txt",
    "tests/play_original/new_hq_lt_wk.txt",
    "tests/play_original/new_hq_lt_wkend.txt",
    "tests/play_original/new_hq_week.txt",
    "tests/play_original/new_hq_wk.txt",
    "tests/play_original/new_hq_wkend.txt",
    "tests/play_original/owner.txt",
    "tests/play_original/owner_week.txt",
    "tests/play_original/owner_wk.txt",
    "tests/play_original/owner_wkend.txt",
    "tests/play_original/rail_merge.txt",
    "tests/play_original/rail_merge_week.txt",
    "tests/play_original/rail_merge_wk.txt",
    "tests/play_original/rail_merge_wkend.txt",
    "tests/play_original/rail_split.txt",
    "tests/play_original/rail_split_week.txt",
    "tests/play_original/rail_split_wk.txt",
    "tests/play_original/rail_split_wkend.txt",
    "tests/play_original/remove.txt",
    "tests/play_original/remove_week.txt",
    "tests/play_original/remove_wk.txt",
    "tests/play_original/remove_wkend.txt",
    "tests/play_original/rename_swap.txt",
    "tests/play_original/rename_swap_week.txt",
    "tests/play_original/rename_swap_wk.txt",
    "tests/play_original/rename_swap_wkend.txt",
    "tests/play_original/retired_park.txt",
    "tests/play_original/retired_park_week.txt",
    "tests/play_original/retired_park_wk.txt",
    "tests/play_original/retired_park_wkend.txt",
    "tests/play_original/river_merge.txt",
    "tests/play_original/river_merge_week.txt",
    "tests/play_original/river_merge_wk.txt",
    "tests/play_original/river_merge_wkend.txt",
    "tests/play_original/river_split.txt",
    "tests/play_original/river_split_week.txt",
    "tests/play_original/river_split_wk.txt",
    "tests/play_original/river_split_wkend.txt",
    "tests/play_original/scene1.txt",
    "tests/play_original/scene1_week.txt",
    "tests/play_original/scene1_wk.txt",
    "tests/play_original/scene1_wkend.txt",
    "tests/play_original/sell_lots.txt",
    "tests/play_original/sell_lots_week.txt",
    "tests/play_original/sell_lots_wk.txt",
    "tests/play_original/sell_lots_wkend.txt",
    "tests/play_original/split.txt",
    "tests/play_original/split_week.txt",
    "tests/play_original/split_wk.txt",
    "tests/play_original/split_wkend.txt",
];

fn main() {
    windows_icon::embed("editor.ico");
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
