// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 69 e: edited cities played in the emulated ORIGINAL and in the port from the same file (docs/map_editor.md
//! section 16). Before this run the editor's files were only checked against the original's loaders (`EmuLoad.java`,
//! `EmuLoadDraws.java`); here each edited city plays whole `Game_tick` runs in the original (`EmuMarker.java`) and the
//! goldens compare every tick draw-exact: the seed before / after, the checkpoints of every object tick (gangs,
//! police, FBI, people, vehicles, trams) with their object ids, hashed (the format of `run30_tick_draws.rs` /
//! `run54_scen_ticks.rs`). The edits change tiles, buildings, lots, gang lists and HQs that the people, cars and
//! gangs route over and work on, so a city the original reads differently from the port differs in its draws.
//!
//! The cases are made by the editor binary itself (`editor <city> <edits> --save-as <file>`), from the install copy
//! in `re/original` (read only; nothing of it is committed). A saved game is loaded by both sides as it is; a scenario
//! (an edited shipped scenario, or a saved game exported as a scenario) is started as the front end does it
//! (`new_game::start_scenario`, default leader, CRT `srand(1)`) and written as a saved game first, as
//! `run54_scen_ticks.rs` (so a scenario case checks the edited city in play, not the original's scenario start).
//!
//! Making a golden (tools/tickdrawcase.py, a work dir without spaces):
//!
//!     EDPLAY_OUT=<dir> cargo test --release -p editor --test play_original -- --ignored write_states
//!     python -I tools/tickdrawcase.py spec <n> > t.spec
//!     tools\emustream.ps1 -Proj <p> -Out emu.txt -ScriptDir <frozen scripts> re\original <dir>\<case>.bin t.spec Yre\notes\doors_r20.bin trig <tickdrawcase.py probes>
//!     python -I tools/tickdrawcase.py golden emu.txt > full.txt; python -I tools/tickdrawcase.py compact full.txt > crates/editor/tests/play_original/<case>.txt
//!     EDPLAY_CASE=<case> EDPLAY_OUT=<dump> [EDPLAY_TICKS=<n>] cargo test --release -p editor --test play_original -- --ignored dump
//!     python -I tools/tickdrawcase.py diff full.txt <dump>
//!
//! Run 71 d, whole weeks (`WEEK_CASES`): the ticks from the case's `.bin` with `SAVEBIN=<dir>\<case>.bin
//! JVMCHUNKS=8 tools/tickchain.sh <proj> 1 23999 256 <dir>`, compact.txt lines 2001.. -> `<case>_wk.txt`; the week end
//! from the port's save of the week's end (`EDPLAY_CASE=<case> EDPLAY_OUT=<dir> ... --ignored write_week_end_states`,
//! `<case>_we.bin`) with `tools/week3case.py spec 3` (`spec 4` for a 4-gang scenario) + `args`, `week3case.py golden`
//! -> `<case>_wkend.txt`.
//!
//! The port starts from the seed the emulated loader leaves (the golden's tick-1 "seed before"). Skips (passes)
//! without the game install.

use formats::GameDir;
use sim::draw_probe::{self, Probe};
use sim::tick::{run_tick, TickState};
use sim::world::{GameAssets, World};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// a saved game: loaded as it is
    Save,
    /// a scenario file: started (`start_scenario`) and written as a saved game first
    Scenario,
}

/// (case, city, edits, what the edited file is). `@T1` / `@S1` in an edit is the path of `Tutorials/Tutorial1.dat` /
/// `Scenarios/Scene1.dat`; the
/// export case's file is the exported `.dat`.
const CASES: &[(&str, &str, &[&str], Kind)] = &[
    // Remove building (run 67 a): four buildings of three gangs / the city become lots
    ("remove", "Week 25.011", &["--remove", "177,7", "--remove", "16,6", "--remove", "28,13", "--remove", "102,62"], Kind::Save),
    // Clear block + Make park (run 66 b / 67 a)
    ("clear_park", "Week 25.011", &["--clear-block", "37,12", "--park", "37,12:2,2"], Kind::Save),
    // Clear block + sell the gang's lots (Shift+K)
    ("sell_lots", "Week 25.011", &["--clear-block", "177,67", "--sell-lots", "177,67"], Kind::Save),
    // Split a 4 x 2 lot group into parks (run 67 j)
    ("split", "Week 25.011", &["--split-lot", "147,147:147,157"], Kind::Save),
    // Split, then merge the blocks into Tutorial1's 4 x 2 lot group (run 68 b)
    ("merge", "Week 25.011", &["--split-lot", "147,147:147,157", "--lot-template", "@T1", "--merge-lot", "140,145:159,154:117,7"], Kind::Save),
    // Split beside the tram avenue column 13: the avenue blocks (13, 1), (13, 2) re-kinded (run 68 c)
    ("avenue", "Week 25.011", &["--split-lot", "72,7:147,157"], Kind::Save),
    // New HQ (run 65 c), and New HQ run by a new lieutenant (run 67 h)
    ("new_hq", "Week 25.011", &["--new-hq", "0:18,12"], Kind::Save),
    ("new_hq_lt", "Week 25.011", &["--new-hq", "0:18,12:lt"], Kind::Save),
    // Move HQ (run 65 b)
    ("move_hq", "Week 25.011", &["--move-hq", "0:7,57"], Kind::Save),
    // Owner and controller change (run 66 a), building state (open / close, for sale)
    ("owner", "Week 25.011", &["--owner", "1:16,6", "--close", "16,6", "--controller", "-:106,102"], Kind::Save),
    // Street renames, one-tile and multi-tile look swaps (run 59 a / d)
    ("rename_swap", "Week 25.011", &["--rename", "h:1:Editor st", "--rename", "v:3:Key ave", "--swap", "16,6:17,6", "--multi", "166,2:166,12"], Kind::Save),
    // A shipped scenario edited (remove, clear, park, new HQ) and saved as a scenario
    ("scene1", "Scene1.dat", &["--remove", "82,11", "--clear-block", "62,12", "--park", "62,12:2,2"], Kind::Scenario),
    // A saved game with edits exported as a scenario (`to_scenario_layout`, station squads restored)
    ("export", "Week 25.011", &["--remove", "16,6", "--export-scenario", "@DIR", "--file", "EdExport.dat"], Kind::Scenario),
    // Run 69 g: lot edits beside the river and the railway (docs/map_editor.md section 17). Merge the park blocks
    // (0, 14..17) on the west map edge, beside the river, into Scene1's 1 x 4 lot group (three junctions removed)
    ("river_merge", "Week 25.011", &["--lot-template", "@S1", "--merge-lot", "0,70:4,89:7,52"], Kind::Save),
    // Merge (31..32, 0) beside the railway column 33 into Scene1's 2 x 1 lot group
    ("rail_merge", "Week 25.011", &["--lot-template", "@S1", "--merge-lot", "155,0:164,4:112,7"], Kind::Save),
    // The same, then split the new lot group beside the railway into parks again (template park (29, 31))
    ("rail_split", "Week 25.011", &["--lot-template", "@S1", "--merge-lot", "155,0:164,4:112,7", "--split-lot", "157,2:147,157"], Kind::Save),
    // Scene5's 4 x 1 lot group (1..4, 10) beside the river split into parks (template park (0, 10)), started
    ("river_split", "Scene5.dat", &["--split-lot", "7,52:2,52"], Kind::Scenario),
    // Run 69 h: the step-8 two-block lots (docs/map_editor.md section 18). Split the lot (1, 5) + church block (1, 6)
    // into parks: the church's door tile (8, 32) removed first (Building_remove_destroyed, the priest retires), the
    // record +0x2486 unset
    ("church_split", "Week 25.011", &["--split-lot", "7,27:147,157"], Kind::Save),
    // (Run 69 h's `church_remove`, `--remove 8,32 --clear-block 177,37`, is refused since run 79 i: its door-less
    // church parts stopped the emulated original at tick 19 764, editor/src/remove.rs module docs.)
    // Run 70 b: Scene5's 1 x 2 lot group (30, 22..23) east of the avenue column 29, whose block (29, 23) lies north of
    // the crossing (29, 24): the crossing's row pass re-kinds that avenue block's corner after the column pass
    // (docs/map_editor.md section 19; refused before), split into parks, started
    ("crossing_split", "Scene5.dat", &["--split-lot", "152,112:2,52"], Kind::Scenario),
    // Run 70 b: Make park counts no retired people. Split the church lot group (as church_split: priest 4778 retires
    // on the door tile (8, 32)), then lay the new park block (1, 6) again with block (0, 0)'s layout over him
    ("retired_park", "Week 25.011", &["--split-lot", "7,27:147,157", "--park", "7,32:2,2"], Kind::Save),
    // Run 72 h: a generated city with a chosen layout (docs/map_editor.md section 20). Seed 7 with its tram avenue
    // column 1 at 12 (drawn 11) and row 2 at 23 (drawn 21): the whole city built by the generator on that plan
    ("layout_tram", "new:7:cols=-,12,-,-:rows=-,-,23,-", &[], Kind::Save),
    // Seed 7 with another river course (start row 16, drawn 19; the bends down at the first two stretches)
    ("layout_river", "new:7:river=0/3,7/3,7", &[], Kind::Save),
    // Run 72 j: seed 7 with the railway in column 6 (drawn 35, the other draw range) and its station in row 9 (drawn 24)
    ("layout_rail", "new:7:rail=6:station=9", &[], Kind::Save),
    // Seed 7 without a river (the seed draws railway and river)
    ("layout_noriver", "new:7:river=off", &[], Kind::Save),
];

/// The golden of a case (`play_original/<case>.txt`), empty when not made.
fn golden_text(case: &str) -> &'static str {
    match case {
        "remove" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/remove.txt")),
        "clear_park" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/clear_park.txt")),
        "sell_lots" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/sell_lots.txt")),
        "split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/split.txt")),
        "merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/merge.txt")),
        "avenue" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/avenue.txt")),
        "new_hq" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq.txt")),
        "new_hq_lt" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_lt.txt")),
        "move_hq" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/move_hq.txt")),
        "owner" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/owner.txt")),
        "rename_swap" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rename_swap.txt")),
        "scene1" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/scene1.txt")),
        "export" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/export.txt")),
        "river_merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_merge.txt")),
        "rail_merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_merge.txt")),
        "river_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_split.txt")),
        "rail_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_split.txt")),
        "church_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/church_split.txt")),
        "crossing_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/crossing_split.txt")),
        "retired_park" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/retired_park.txt")),
        "layout_tram" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_tram.txt")),
        "layout_river" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_river.txt")),
        "layout_rail" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_rail.txt")),
        "layout_noriver" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_noriver.txt")),
        _ => "",
    }
}

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opengoc-editor-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The edited city of a case, made by the editor binary into `dir`: the file the player would load / start.
fn make_case(g: &Path, dir: &Path, case: &str) -> (PathBuf, Kind) {
    let &(_, city, edits, kind) = CASES.iter().find(|c| c.0 == case).unwrap_or_else(|| panic!("no case {case}"));
    let t1 = g.join("Tutorials/Tutorial1.dat").to_string_lossy().into_owned();
    let s1 = g.join("Scenarios/Scene1.dat").to_string_lossy().into_owned();
    let d = dir.to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![city.to_string()];
    args.extend(edits.iter().map(|a| a.replace("@T1", &t1).replace("@S1", &s1).replace("@DIR", &d)));
    let export = edits.contains(&"--export-scenario");
    let out = if export { dir.join("EdExport.dat") } else { dir.join(format!("{case}{}", if kind == Kind::Scenario { ".dat" } else { ".011" })) };
    if !export {
        args.extend(["--save-as".to_string(), out.to_string_lossy().into_owned()]);
    }
    let o = Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(&args).output().expect("editor runs");
    assert!(o.status.success(), "{case}: {}", String::from_utf8_lossy(&o.stderr));
    assert!(out.exists(), "{case}: {} not written\n{}", out.display(), String::from_utf8_lossy(&o.stdout));
    (out, kind)
}

fn assets(g: &GameDir) -> GameAssets {
    let loc = formats::locations::parse_locations(&g.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
    let heads = formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
    let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let veh = formats::vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").unwrap()).unwrap();
    let damage = formats::locations::parse_damage(&g.read("Graphics/Damage.dat").unwrap()).unwrap();
    let names = formats::names::parse(&formats::pack::unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
    GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people).with_vehicle_parts(&veh).with_damage(&damage)
}

/// The police station `+0xEE8` and the police HQ `+0x23F0` tile of a packed save.
fn station_and_hq(g: &GameDir, packed: &[u8]) -> ((i16, i16), (i16, i16)) {
    let w = World::from_save(formats::save::parse(packed).unwrap(), formats::tables::Tables::load(g).unwrap());
    let r = w.game.city.recs_23f0[0];
    match &w.obj(w.lists.t21.unwrap()).data {
        sim::world::ObjData::T21(p) => ((p.pos.x, p.pos.y), (r.a as i16, r.b as i16)),
        _ => unreachable!(),
    }
}

/// The packed saved game both sides load: the edited save itself, or the edited scenario started and saved. An edited
/// original city keeps the original's police station, on the police HQ (the editor moves neither; asserted), so the
/// run 79 m load repair is a no-op on it and [`load`]'s `after_game_load_exact` is the shipping loader there; a
/// generated city has it there too (run 79 j; the goldens of the layout cases are recorded on those files, run 80 a).
fn played_file(g: &GameDir, case: &str, file: &Path, kind: Kind) -> Option<Vec<u8>> {
    let packed = played_file_of(g, file, kind)?;
    let (station, hq) = station_and_hq(g, &packed);
    assert_eq!(station, hq, "{case}: the edited file has the police station on the police HQ");
    Some(packed)
}

fn played_file_of(g: &GameDir, file: &Path, kind: Kind) -> Option<Vec<u8>> {
    let Ok(bytes) = std::fs::read(file) else { eprintln!("skipped: private game data is not in this install"); return None; };
    Some(match kind {
        Kind::Save => bytes,
        Kind::Scenario => {
            let tables = formats::tables::Tables::load(g).unwrap();
            let save = formats::save::parse(&bytes).unwrap();
            let raw = save.raw.clone();
            let mut w = World::from_save(save, tables).after_game_load().with_assets(assets(g));
            let players = [Some(sim::new_game::LeaderDetails::default())];
            sim::new_game::start_scenario(&mut w, &players, &mut sim::rng::CrtRng::default());
            formats::save::write::write_packed(&formats::save::write_chunks::chunks(&w.to_save(raw))).unwrap()
        }
    })
}

/// The saved game loaded as the game session does, the generator at the emulated loader's seed. Without the run 79 m
/// station repair (`after_game_load_exact`), as the original's loader (on these files the repair is a no-op,
/// [`played_file`]).
fn load(g: &GameDir, packed: &[u8], seed: u32) -> (World, TickState) {
    let tables = formats::tables::Tables::load(g).unwrap();
    let mut w = World::from_save(formats::save::parse(packed).unwrap(), tables).after_game_load_exact().with_assets(assets(g));
    w.rng = sim::rng::GameRng::new(seed);
    let mut st = TickState::new(&w);
    if let Ok(b) = std::fs::read(g.path("Graphics/VehicleScript.vs")) {
        st = st.with_vehicle_scripts(&formats::vehscript::parse(&b).unwrap());
    }
    let ppl = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let veh = formats::vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").unwrap()).unwrap();
    (w, st.with_people_sprites(&ppl).with_vehicle_sprites(&veh))
}

/// As `run30_tick_draws.rs`: the probes whose object id is compared.
fn id_compared(pc: u32) -> bool {
    matches!(
        pc,
        0x611300 | 0x621020 | 0x664059 | 0x664153 | 0x66424D
            | 0x6646D4 | 0x664796 | 0x664805 | 0x664844 | 0x664892 | 0x6648E0 | 0x66493C | 0x6649B2 | 0x664A78 | 0x664CDC
            | 0x6D7C9A | 0x6D7CA9 | 0x6D7D0C | 0x6D7DAC | 0x6D7E2E | 0x6D7EAE | 0x6D7EFC
            | 0x56CDF2 | 0x56CE0E | 0x56CE2A | 0x56CE46 | 0x56CE62 | 0x4F3CCC
    )
}

fn fnv(v: &[Probe]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in v {
        for x in [p.pc, p.id, p.seed] {
            for b in x.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    h
}

/// Compact golden lines: (tick, seed before, seed after, checkpoints, hash).
fn golden(text: &str) -> Vec<(usize, u32, u32, usize, u64)> {
    let h = |s: &str| u32::from_str_radix(s, 16).unwrap();
    text.lines()
        .filter_map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            (t.first() == Some(&"tick")).then(|| (t[1].parse().unwrap(), h(t[2]), h(t[3]), t[4].parse().unwrap(), u64::from_str_radix(t[5], 16).unwrap()))
        })
        .collect()
}

#[test]
fn edited_cities_play_as_the_original() {
    let Some(gp) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let g = GameDir::new(gp.clone());
    if !g.root.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("play");
    let mut checked = 0;
    for &(case, ..) in CASES {
        let want = golden(golden_text(case));
        if want.is_empty() {
            continue;
        }
        let (file, kind) = make_case(&gp, &dir.join(case), case);
        let Some(played) = played_file(&g, case, &file, kind) else { return };
        let (mut w, mut st) = load(&g, &played, want[0].1);
        for (i, &(k, before, after, n, hash)) in want.iter().enumerate() {
            assert_eq!(k, i + 1, "{case}: golden ticks in order from 1");
            let b = w.rng.seed;
            draw_probe::start();
            run_tick(&mut w, &mut st);
            let got: Vec<Probe> = draw_probe::take().into_iter().map(|p| Probe { id: if id_compared(p.pc) { p.id } else { 0 }, ..p }).collect();
            assert!(
                b == before && w.rng.seed == after && got.len() == n && fnv(&got) == hash,
                "{case}: tick {k} differs: seed {b:x} -> {:x} (original {before:x} -> {after:x}), {} / {n} checkpoints",
                w.rng.seed,
                got.len()
            );
        }
        eprintln!("{case}: {} ticks draw-exact", want.len());
        checked += 1;
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{checked} edited cities checked");
}

/// The week-end golden of a case (`play_original/<case>_week.txt`, `tools/week3case.py golden`), empty when not made.
fn week_text(case: &str) -> &'static str {
    match case {
        "remove" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/remove_week.txt")),
        "clear_park" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/clear_park_week.txt")),
        "sell_lots" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/sell_lots_week.txt")),
        "split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/split_week.txt")),
        "merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/merge_week.txt")),
        "avenue" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/avenue_week.txt")),
        "new_hq" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_week.txt")),
        "new_hq_lt" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_lt_week.txt")),
        "move_hq" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/move_hq_week.txt")),
        "owner" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/owner_week.txt")),
        "rename_swap" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rename_swap_week.txt")),
        "scene1" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/scene1_week.txt")),
        "export" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/export_week.txt")),
        "river_merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_merge_week.txt")),
        "rail_merge" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_merge_week.txt")),
        "river_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_split_week.txt")),
        "rail_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_split_week.txt")),
        "church_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/church_split_week.txt")),
        "crossing_split" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/crossing_split_week.txt")),
        "retired_park" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/retired_park_week.txt")),
        "layout_tram" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_tram_week.txt")),
        "layout_river" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_river_week.txt")),
        "layout_rail" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_rail_week.txt")),
        "layout_noriver" => include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_noriver_week.txt")),
        _ => "",
    }
}

/// One lieutenant's plans as the emulator prints them (`sim/tests/run34_week3.rs` `plan_text`, without serials).
fn plan_text(w: &World, lt: sim::world::ObjId) -> (String, String) {
    let mut a = String::new();
    let mut b = String::new();
    if let sim::world::ObjData::T1F(f) = &w.obj(lt).data {
        for (k, p) in f.plans_a.iter().enumerate() {
            let tg = sim::plans::world::plan_link(w, lt, "plans_a.head", k).and_then(|t| w.obj(t).game_id);
            a += &format!("{:x}/{}/{:x}/{}#{:x};", p.head.f_10, p.head.f_11, sim::tick::people::order_flags(&p.head), tg.map_or("-".into(), |t| format!("{t:x}")), p.f_68);
        }
        for (k, p) in f.plans_b.iter().enumerate() {
            let tg = sim::plans::world::plan_link(w, lt, "plans_b.head", k).and_then(|t| w.obj(t).game_id);
            b += &format!("{:x}/{}/{:x}/{}#{:x};", p.head.f_10, p.head.f_11, sim::tick::people::order_flags(&p.head), tg.map_or("-".into(), |t| format!("{t:x}")), p.f_68);
        }
    }
    (a, b)
}

/// The emulator's "plans" lines of gang slot `i` (`run34_week3.rs` `plans_lines`).
fn plans_lines(w: &World, i: usize) -> Vec<String> {
    let g = w.gangs[i].boss;
    let mut out = Vec::new();
    for (off, f) in [(0xfc, "t1f_a"), (0x11c, "t1f_b")] {
        for (k, &lt) in w.obj(g).child_list(f).iter().enumerate() {
            let (a, b) = plan_text(w, lt);
            let at = sim::gang_meetings::place_of(w, lt);
            let n = |f: &str| w.obj(lt).child_list(f).len();
            out.push(format!(
                "plans g{i} {off:x}.{k} gid={:x} at={},{},{},{} n114={} n1a0={} n1c0={} a={a} b={b}",
                w.obj(lt).game_id.unwrap_or(0),
                at.x,
                at.y,
                at.sx as u8,
                at.sy as u8,
                n("hoods"),
                n("hoods_a"),
                n("type1c")
            ));
        }
    }
    out
}

/// The week end straight after the load, in both programs: `Week_end` 0x65FA00 whole and the week processing (the
/// human turn of gang 0, the computer gangs' turns), as `sim/tests/run34_week3.rs` (`tools/week3case.py spec 3`,
/// `nodraws`, the UI jumps and probes of `week3case.py args`; the organiser's `News_build` not run). Compared: the
/// seed after `Week_end` (about 400 000 draws over every business, gang, policeman and person: income, wages, the
/// take-overs, the police weekly), after the human turn, after each computer gang's turn, the order serials, the
/// seed at the end and every lieutenant's plans.
#[test]
fn edited_cities_end_the_week_as_the_original() {
    let Some(gp) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let g = GameDir::new(gp.clone());
    if !g.root.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("week");
    let mut checked = 0;
    for &(case, ..) in CASES {
        let text = week_text(case);
        if text.trim().is_empty() {
            continue;
        }
        let (file, kind) = make_case(&gp, &dir.join(case), case);
        let Some(played) = played_file(&g, case, &file, kind) else { return };
        let (mut w, _) = load(&g, &played, week_golden(text).0[0]);
        week_end_check(case, &mut w, text);
        checked += 1;
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{checked} edited cities' week ends checked");
}

/// The (seeds of the steps, plans lines, order serials at the start and the end, final seed) of a `week3case.py
/// golden` text.
fn week_golden(text: &str) -> (Vec<u32>, Vec<String>, Option<(u16, u16)>, u32) {
    let h = |s: &str| u32::from_str_radix(s, 16).unwrap();
    let mut steps = Vec::new();
    let mut plans = Vec::new();
    let mut serial_start = None;
    let mut serial_end = None;
    let mut seed_end = 0;
    for l in text.lines() {
        let t: Vec<&str> = l.split_whitespace().collect();
        match t.first() {
            Some(&"step") => steps.push(h(t[2])),
            Some(&"plans") => plans.push(l.to_string()),
            Some(&"serial") if t[1] == "0" => serial_start = Some(h(t[2]) as u16),
            Some(&"serial") if t[1] == "end" => serial_end = Some(h(t[2]) as u16),
            Some(&"seed") => seed_end = h(t[1]),
            _ => {}
        }
    }
    (steps, plans, serial_start.zip(serial_end), seed_end)
}

/// `Week_end` and the week processing of `w` (loaded at the golden's step-0 seed) against a `week3case.py golden`.
fn week_end_check(case: &str, w: &mut World, text: &str) {
    let (steps, plans, serial_end, seed_end) = week_golden(text);
    let opts = sim::week::WeekOptions { news_build: false, ..sim::week::WeekOptions::default() };
    let serial_start = w.order_serial as u16;
    let rep = sim::week::run_week(w, &opts);
    // (address, gang, seed after) of every drawing step record
    let mut r = sim::rng::GameRng::new(steps[0]);
    let mut seeds = Vec::new();
    for s in &rep.steps {
        for _ in 0..s.rng_draws {
            r.next();
        }
        if s.rng_draws > 0 {
            seeds.push((s.addr, s.gang, r.seed));
        }
    }
    let end = seeds.iter().position(|s| s.0 == 0x6D6860).expect("Gang_human_turn record");
    assert_eq!(seeds[end - 1].2, steps[1], "{case}: seed after Week_end");
    assert_eq!(seeds[end].2, steps[5], "{case}: seed after Gang_human_turn");
    for (k, &want) in steps[6..].iter().enumerate() {
        let last = seeds.iter().rev().find(|s| s.1 == Some(k + 1) && matches!(s.0, 0x6D4690 | 0x6D6390 | 0x6D6070 | 0x6DD950)).map(|s| s.2);
        assert_eq!(last, Some(want), "{case}: seed after Gang_ai_turn of gang {}", k + 1);
    }
    // The orders the processing takes: the `_wkend` goldens start from the port's own save of the week's end,
    // whose serial was the port's at the time it was written (before run 74 f the port's week took far fewer
    // serials than the original's), so the count, not the absolute serial, is compared.
    if let Some((start, end)) = serial_end {
        let got = rep.steps.last().map(|s| s.serial.wrapping_sub(serial_start));
        assert_eq!(got, Some(end.wrapping_sub(start)), "{case}: order serials taken by the processing");
    }
    assert_eq!(w.rng.seed, seed_end, "{case}: seed after the processing");
    let mut got = Vec::new();
    for i in 0..w.gangs.len().min(4) {
        got.extend(plans_lines(w, i));
    }
    for (a, b) in plans.iter().zip(&got) {
        assert_eq!(a, b, "{case}: lieutenant plans");
    }
    assert_eq!(plans.len(), got.len(), "{case}: lieutenants");
    eprintln!("{case}: week end draw-exact ({} plans lines)", plans.len());
}

/// Run 71 d: the cases played a whole week (docs/map_editor.md section 16): (case, ticks 2001 to the week's end
/// (`<case>_wk.txt`, compact tick lines as `<case>.txt`), the week end after them (`<case>_wkend.txt`,
/// `week3case.py golden` of the save the port writes at the week's end, `write_week_end_states`)).
const WEEK_CASES: &[(&str, &str, &str)] = &[
    ("church_split", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/church_split_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/church_split_wkend.txt"))),
    ("crossing_split", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/crossing_split_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/crossing_split_wkend.txt"))),
    ("new_hq_lt", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_lt_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_lt_wkend.txt"))),
    ("layout_tram", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_tram_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_tram_wkend.txt"))),
    ("layout_rail", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_rail_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_rail_wkend.txt"))),
    ("layout_river", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_river_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_river_wkend.txt"))),
    ("layout_noriver", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_noriver_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/layout_noriver_wkend.txt"))),
    ("owner", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/owner_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/owner_wkend.txt"))),
    ("move_hq", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/move_hq_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/move_hq_wkend.txt"))),
    ("river_merge", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_merge_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_merge_wkend.txt"))),
    ("export", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/export_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/export_wkend.txt"))),
    ("scene1", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/scene1_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/scene1_wkend.txt"))),
    ("retired_park", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/retired_park_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/retired_park_wkend.txt"))),
    ("remove", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/remove_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/remove_wkend.txt"))),
    ("clear_park", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/clear_park_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/clear_park_wkend.txt"))),
    ("sell_lots", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/sell_lots_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/sell_lots_wkend.txt"))),
    ("split", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/split_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/split_wkend.txt"))),
    ("merge", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/merge_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/merge_wkend.txt"))),
    ("avenue", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/avenue_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/avenue_wkend.txt"))),
    ("new_hq", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/new_hq_wkend.txt"))),
    ("rename_swap", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rename_swap_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rename_swap_wkend.txt"))),
    ("rail_merge", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_merge_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_merge_wkend.txt"))),
    ("rail_split", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_split_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/rail_split_wkend.txt"))),
    ("river_split", include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_split_wk.txt")), include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/play_original/river_split_wkend.txt"))),
];

/// The edited city of `case` loaded at `seed`, with the raw chunks of the played file (for `to_save`).
fn load_case(g: &GameDir, gp: &Path, dir: &Path, case: &str, seed: u32) -> Option<(World, TickState, Vec<formats::chunks::Chunk>)> {
    let (file, kind) = make_case(gp, dir, case);
    let packed = played_file(g, case, &file, kind)?;
    let raw = formats::save::parse(&packed).unwrap().raw;
    let (w, st) = load(g, &packed, seed);
    Some((w, st, raw))
}

/// The packed save the port writes of `w` (as `run55_scen_week.rs` `write_save`).
fn saved(w: &World, raw: Vec<formats::chunks::Chunk>) -> Vec<u8> {
    formats::save::write::write_packed(&formats::save::write_chunks::chunks(&w.to_save(raw))).unwrap()
}

/// Run 71 d: whole weeks. Ticks 1 to the week's end (the tick whose `end_of_week` is set is the last golden line)
/// draw-exact as `edited_cities_play_as_the_original` (ticks 1-2000 from `<case>.txt`, the rest from
/// `<case>_wk.txt`; emulator: `tools/tickchain.sh` in JVMCHUNKS mode, `SAVEBIN=<case>.bin` of `write_states`), then
/// the port's save of the week's end loaded again and its `Week_end` + processing against `<case>_wkend.txt` (as
/// run 55 c's `we<k>` stage). A week (23 999 ticks) takes the port about 25 s per case in a release build.
#[test]
fn edited_cities_play_a_whole_week_as_the_original() {
    let Some(gp) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let g = GameDir::new(gp.clone());
    if !g.root.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("wholeweek");
    let mut checked = 0;
    for &(case, ticks, end) in WEEK_CASES {
        if ticks.trim().is_empty() {
            continue;
        }
        let mut want = golden(golden_text(case));
        want.extend(golden(ticks));
        let Some((mut w, mut st, raw)) = load_case(&g, &gp, &dir.join(case), case, want[0].1) else { return };
        for (i, &(k, before, after, n, hash)) in want.iter().enumerate() {
            assert_eq!(k, i + 1, "{case}: golden ticks in order from 1");
            let b = w.rng.seed;
            draw_probe::start();
            let r = run_tick(&mut w, &mut st);
            let got: Vec<Probe> = draw_probe::take().into_iter().map(|p| Probe { id: if id_compared(p.pc) { p.id } else { 0 }, ..p }).collect();
            assert!(
                b == before && w.rng.seed == after && got.len() == n && fnv(&got) == hash,
                "{case}: tick {k} differs: seed {b:x} -> {:x} (original {before:x} -> {after:x}), {} / {n} checkpoints",
                w.rng.seed,
                got.len()
            );
            assert_eq!(r.end_of_week, k == want.len(), "{case}: tick {k}: the week ends with the last golden tick");
        }
        eprintln!("{case}: {} ticks (a whole week) draw-exact", want.len());
        if !end.trim().is_empty() {
            let packed = saved(&w, raw);
            let (mut w2, _) = load(&g, &packed, week_golden(end).0[0]);
            week_end_check(case, &mut w2, end);
        }
        checked += 1;
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{checked} edited cities played a whole week");
}

/// The emulator input of a whole week's end: `EDPLAY_CASE` from its golden's tick-1 seed ticked to the week's end,
/// written as `EDPLAY_OUT/<case>_we.bin` (unpacked container) and `.sav`; prints the number of ticks.
#[test]
#[ignore]
fn write_week_end_states() {
    let (Some(gp), Ok(out), Ok(case)) = (game_dir(), std::env::var("EDPLAY_OUT"), std::env::var("EDPLAY_CASE")) else { return };
    let g = GameDir::new(gp.clone());
    let out = PathBuf::from(out);
    let seed = golden(golden_text(&case))[0].1;
    let Some((mut w, mut st, raw)) = load_case(&g, &gp, &out.join(format!("make_we_{case}")), &case, seed) else { return };
    let mut n = 1;
    while !run_tick(&mut w, &mut st).end_of_week {
        n += 1;
        assert!(n < 60_000);
    }
    let packed = saved(&w, raw);
    std::fs::write(out.join(format!("{case}_we.bin")), formats::pack::unpack(&packed).unwrap()).unwrap();
    std::fs::write(out.join(format!("{case}_we.sav")), &packed).unwrap();
    println!("{case}: {n} ticks to the week's end, seed {:x}", w.rng.seed);
}

/// The emulator inputs: `EDPLAY_OUT/<case>.bin` (the unpacked container of the played file) and `<case>.sav`
/// (`EDPLAY_CASE=a,b`: only those cases).
#[test]
#[ignore]
fn write_states() {
    let (Some(gp), Ok(out)) = (game_dir(), std::env::var("EDPLAY_OUT")) else { return };
    let g = GameDir::new(gp.clone());
    let out = PathBuf::from(out);
    let only = std::env::var("EDPLAY_CASE").ok();
    for &(case, ..) in CASES.iter().filter(|c| only.as_deref().map_or(true, |o| o.split(',').any(|o| o == c.0))) {
        let (file, kind) = make_case(&gp, &out.join(format!("make_{case}")), case);
        let Some(packed) = played_file(&g, case, &file, kind) else { continue };
        std::fs::write(out.join(format!("{case}.bin")), formats::pack::unpack(&packed).unwrap()).unwrap();
        std::fs::write(out.join(format!("{case}.sav")), &packed).unwrap();
        println!("{case}: {}", out.join(format!("{case}.bin")).display());
    }
}

/// The port's probes of ticks 1..=`EDPLAY_TICKS` of `EDPLAY_CASE` (`tickdrawcase.py diff` format), from `EDPLAY_SEED`
/// (hex) or the golden's tick-1 seed.
#[test]
#[ignore]
fn dump() {
    let Some(gp) = game_dir() else { return };
    let g = GameDir::new(gp.clone());
    let case = std::env::var("EDPLAY_CASE").expect("EDPLAY_CASE");
    let n: usize = std::env::var("EDPLAY_TICKS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let seed = std::env::var("EDPLAY_SEED")
        .ok()
        .map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap())
        .unwrap_or_else(|| golden(golden_text(&case)).first().expect("EDPLAY_SEED or a golden").1);
    let dir = temp_dir("dump");
    let (file, kind) = make_case(&gp, &dir, &case);
    let Some(played) = played_file(&g, &case, &file, kind) else { return };
    let (mut w, mut st) = load(&g, &played, seed);
    let mut out = String::new();
    for k in 1..=n {
        let before = w.rng.seed;
        draw_probe::start();
        run_tick(&mut w, &mut st);
        out += &format!("tick {k} {before:x} {:x}\n", w.rng.seed);
        for p in draw_probe::take() {
            out += &format!("Q {:x} - {:x} {:x}\n", p.pc, p.id, p.seed);
        }
    }
    std::fs::write(std::env::var("EDPLAY_OUT").unwrap_or_else(|_| "edplay_dump.txt".into()), out).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
