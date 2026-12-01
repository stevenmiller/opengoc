// SPDX-License-Identifier: GPL-3.0-or-later
//! The port's tick throughput on one saved game: how long a tick costs (mean, median, p95, worst) and what the
//! weekly turn costs, so a speed regression (an accidental O(n²), a new per-tick allocation storm) is measured
//! before the owner plays. The game must run faster than the original's speed 1 clock: a week is 24,000 ticks, and
//! the original needs several minutes of real time for one, so a tick must stay well under a millisecond on a quiet
//! machine (the soak of docs/systems/soak.md measured about 2 ms per tick with the turns and the saves included).
//!
//!   TS_SAVEDIR=<dir> TS_SAVE=<save name> TS_SEED=<loader seed, hex> [TS_TICKS=24000] [TS_MAX_MS=2.0] [TS_WEEK=1] \
//!     cargo run --release -q -p sim --example tick_speed
//!
//! The save name and the folder come from the environment only (a shipped save's name is game data and stays out of
//! the repository, docs/keep-out.md). `TS_MAX_MS` is the budget for the mean tick: the tool exits 2 when the mean
//! exceeds it, 1 when the save or the install is missing. Nothing is written anywhere.
//!
//! This calls `sim` directly, not the game-session policy: simulation bug-fix switches default off, so the run uses
//! original behavior despite interactive game sessions enabling fixes by default.
use formats::GameDir;
use sim::rng::GameRng;
use sim::tick::{run_tick, TickState};
use sim::world::{GameAssets, World};
use std::path::Path;
use std::time::Instant;

fn game_dir() -> Option<GameDir> {
    GameDir::locate(&[]).ok()
}

/// As `game::session::load_assets` (the tick needs the tables and the sprite/action data).
fn assets(g: &GameDir) -> GameAssets {
    let loc = formats::locations::parse_locations(&g.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
    let heads = formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
    let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let names = formats::names::parse(&formats::pack::unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
    let mut a = GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people);
    if let Ok(d) = formats::locations::parse_damage(&g.read("Graphics/Damage.dat").unwrap()) {
        a = a.with_damage(&d);
    }
    let v = formats::vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").unwrap()).unwrap();
    a.with_vehicle_parts(&v)
}

/// As `Session::load`.
fn tick_state(g: &GameDir, w: &World) -> TickState {
    let ppl = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let mut st = TickState::new(w).with_people_sprites(&ppl);
    st.markers = sim::tick::arrest_marker::Markers::from_saved(&w.game.chunk20);
    let veh = formats::vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").unwrap()).unwrap();
    st = st.with_vehicle_sprites(&veh);
    st.with_vehicle_scripts(&formats::vehscript::parse(&g.read("Graphics/VehicleScript.vs").unwrap()).unwrap())
}

fn env_num<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(d)
}

fn seed() -> u32 {
    match std::env::var("TS_SEED") {
        Ok(v) => u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).expect("TS_SEED is hex"),
        Err(_) => 0,
    }
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn main() {
    let save = std::env::var("TS_SAVE").expect("TS_SAVE (a save file name; it stays out of the repository)");
    let dir = std::env::var("TS_SAVEDIR").expect("TS_SAVEDIR (a folder of copied saves)");
    let ticks: u32 = env_num("TS_TICKS", 24_000);
    let max_ms: f64 = env_num("TS_MAX_MS", 2.0);
    let week = std::env::var_os("TS_WEEK").is_some();
    let Some(g) = game_dir() else {
        eprintln!("no game folder: set OPENGOC_GAME_DIR to the install (read only)");
        std::process::exit(1);
    };
    let path = Path::new(&dir).join(&save);
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("cannot read the save: {}", path.display());
        std::process::exit(1);
    };
    let Ok(tables) = formats::tables::Tables::load(&g) else {
        eprintln!("the install's tables do not load");
        std::process::exit(1);
    };
    let Ok(s) = formats::save::parse(&bytes) else {
        eprintln!("the save does not parse");
        std::process::exit(1);
    };
    let raw = s.raw.clone();
    let t0 = Instant::now();
    let mut w = World::from_save(s, tables).after_game_load().with_assets(assets(&g));
    w.rng = GameRng::new(seed());
    w.crt.holdrand = 0x1234_5678;
    let mut st = tick_state(&g, &w);
    let load = t0.elapsed();
    // the first tick builds the tick map (`TickState::new`'s map is built already, the first tick then applies the
    // start-of-week state), so it is measured separately and left out of the percentiles
    let t_first = Instant::now();
    let first = run_tick(&mut w, &mut st);
    let first_ms = ms(t_first.elapsed());
    let mut per: Vec<(u32, f64)> = Vec::with_capacity(ticks as usize);
    let (mut fast, mut slow, mut noop) = (0u32, 0u32, 0u32);
    let (mut fast_ms, mut slow_ms) = (0.0f64, 0.0f64);
    let t_run = Instant::now();
    for k in 1..ticks {
        let t = Instant::now();
        let r = run_tick(&mut w, &mut st);
        let d = ms(t.elapsed());
        per.push((k, d));
        if !r.ran {
            noop += 1;
            continue;
        }
        if r.slow {
            slow += 1;
            slow_ms += d;
        } else {
            fast += 1;
            fast_ms += d;
        }
    }
    let run = t_run.elapsed();
    let mut sorted: Vec<f64> = per.iter().map(|(_, d)| *d).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let total_ms: f64 = sorted.iter().sum();
    let mean = if per.is_empty() { 0.0 } else { total_ms / per.len() as f64 };
    println!(
        "load and setup: {:.2} s; first tick: {:.2} ms{}",
        load.as_secs_f64(),
        first_ms,
        if first.ran { "" } else { " (did nothing)" }
    );
    println!(
        "{} ticks in {:.2} s: {:.3} ms/tick mean, p50 {:.3}, p95 {:.3}, max {:.3}; {:.0} ticks/s",
        ticks,
        run.as_secs_f64(),
        mean,
        pct(&sorted, 0.50),
        pct(&sorted, 0.95),
        sorted.last().copied().unwrap_or(0.0),
        1e3 / mean.max(1e-9)
    );
    // the slowest ticks by number: a spike on a fixed period (every 256th tick's draw, the 16-tick lists) or a
    // random one (an allocation, a GC pause) points at different code
    let mut slowest: Vec<(u32, f64)> = per.clone();
    slowest.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let top: Vec<String> = slowest.iter().take(5).map(|(k, d)| format!("tick {k}: {d:.2} ms")).collect();
    println!("slowest: {}", top.join(", "));
    println!(
        "fast half: {fast} ticks, {:.3} ms mean; slow half: {slow} ticks, {:.3} ms mean; no-op: {noop}",
        fast_ms / fast.max(1) as f64,
        slow_ms / slow.max(1) as f64
    );
    if week {
        let t = Instant::now();
        let opts = sim::week::WeekOptions { ai_turn: false, news_build: false, ..sim::week::WeekOptions::default() };
        let _ = sim::tick::week_turn::end_week(&mut w, &mut st, &opts);
        let opts2 = sim::week::WeekOptions { news_build: false, ..sim::week::WeekOptions::default() };
        let _ = sim::week::run_week_processing(&mut w, &opts2);
        let turn = ms(t.elapsed());
        println!("weekly turn (Week_end + the processing + the gang turns): {:.2} s", turn / 1e3);
        let t = Instant::now();
        let _ = w.game_save_with(raw, Some(&mut st));
        println!("Game_save: {:.2} s", ms(t.elapsed()) / 1e3);
    }
    if mean > max_ms {
        println!("verdict: SLOW -- {mean:.3} ms/tick is over the {max_ms:.2} ms budget");
        std::process::exit(2);
    }
    println!("verdict: OK -- {mean:.3} ms/tick within the {max_ms:.2} ms budget");
}
