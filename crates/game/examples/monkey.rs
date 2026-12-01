// SPDX-License-Identifier: GPL-3.0-or-later
//! Run the same ignored 20-week headless action soak as the test, with a chosen seed and week count:
//! `cargo run --release -p game --example monkey -- [seed] [weeks]`.

use std::{env, process::Command};

fn main() {
    let mut args = env::args().skip(1);
    let seed = args.next().unwrap_or_else(|| "1".into());
    let weeks = args.next().unwrap_or_else(|| "20".into());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = env::var_os("CARGO")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let home = env::var_os("CARGO_HOME")
                .map(std::path::PathBuf::from)
                .or_else(|| {
                    env::var_os("USERPROFILE")
                        .or_else(|| env::var_os("HOME"))
                        .map(std::path::PathBuf::from)
                        .map(|p| p.join(".cargo"))
                })
                .unwrap_or_default();
            home.join("bin")
                .join(if cfg!(windows) { "cargo.exe" } else { "cargo" })
        });
    let status = Command::new(cargo)
        .current_dir(root)
        .env("MONKEY_SEED", seed)
        .env("MONKEY_WEEKS", weeks)
        .args([
            "test",
            "--release",
            "-p",
            "game",
            "--bin",
            "game",
            "seeded_player_actions_20_weeks",
            "--",
            "--ignored",
            "--nocapture",
        ])
        .status()
        .expect("start the cargo test runner");
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}
