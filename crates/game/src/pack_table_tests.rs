// SPDX-License-Identifier: GPL-3.0-or-later
//! Stage 5 step 1 (docs/status/stage5-step1.md): a new game takes the hit table from the selected asset pack and
//! everything else from the install. Synthetic pack files only; the tests need an install for the scenario and
//! the other tables and return early without one (`OPENGOC_GAME_DIR` / `OPENGOC_GAME_EXE`).

use crate::session::Session;

/// A valid 9-row table whose every cell is `v` (a sentinel no install table is expected to equal).
fn flat_table(v: i32) -> String {
    "9\n".to_string() + &format!("3\n{v} {v} {v}\n").repeat(9)
}

fn pack_dir(label: &str, table: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("opengoc-pack-session-{}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tables")).unwrap();
    if let Some(t) = table {
        std::fs::write(dir.join("tables/HIT_TABLE.txt"), t).unwrap();
    }
    dir
}

/// Sentinel files for the other three families (step 2): damage 3 everywhere (24 entries per row, enough for the
/// 3 hit ranges of [`flat_table`]), suspicion class 1 everywhere, income group 16 in 64 columns.
fn add_step2_families(dir: &std::path::Path) {
    let damage = "8\n".to_string() + &format!("24\n{}\n", ["3"; 24].join(" ")).repeat(8);
    let suspicion: String = (0..150).map(|_| ["1"; 15].join(" ") + "\n").collect();
    let income = "64\n".to_string() + &format!("{}\n", ["16"; 64].join(" ")).repeat(16);
    std::fs::write(dir.join("tables/DAMAGE_TABLE.txt"), damage).unwrap();
    std::fs::write(dir.join("tables/BUSINESS_SUSPICION.txt"), suspicion).unwrap();
    std::fs::write(dir.join("tables/INCOME_GROUPS.txt"), income).unwrap();
}

#[test]
fn new_game_uses_the_pack_hit_table_and_runs() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    // install only: no pack family, and the install table is not the sentinel
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    assert!(plain.world.tables.pack_families.is_empty());
    assert_ne!(plain.world.tables.hit_table.rows[0], vec![61, 61, 61]);
    // pack: the sentinel table, in mixed and pack-only mode, and the rest of the tables unchanged
    for packonly in [false, true] {
        let dir = pack_dir(if packonly { "only" } else { "mixed" }, Some(&flat_table(61)));
        let mut s = Session::new_game(&g.clone().with_pack(&dir, packonly), "Scene1.dat").unwrap();
        assert_eq!(s.world.tables.pack_families, vec!["HIT_TABLE"]);
        assert_eq!(s.world.tables.hit_table.rows, vec![vec![61, 61, 61]; 9]);
        assert_eq!(s.world.tables.damage_table, plain.world.tables.damage_table);
        assert_eq!(s.world.tables.constants.civilians, plain.world.tables.constants.civilians);
        for _ in 0..300 {
            s.tick();
        }
        s.end_week();
        assert!(s.game_over.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn new_game_uses_all_four_pack_families_and_runs() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    let dir = pack_dir("all", Some(&flat_table(61)));
    add_step2_families(&dir);
    let mut s = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").unwrap();
    let t = &s.world.tables;
    assert_eq!(t.pack_families, vec!["HIT_TABLE", "DAMAGE_TABLE", "BUSINESS_SUSPICION", "INCOME_GROUPS"]);
    assert_eq!(t.damage_table.rows, vec![vec![3; 24]; 8]);
    assert!(t.business_suspicion.rows.iter().all(|r| r == &[1u8; 15]));
    assert_eq!((t.income_groups.columns, t.income_groups.rows[5][63]), (64, 16));
    // the other tables are the install's
    assert_eq!(t.constants.civilians, plain.world.tables.constants.civilians);
    assert_eq!(t.crimes.len(), plain.world.tables.crimes.len());
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // a hit/damage pair that disagrees is refused at the start, naming both
    std::fs::write(dir.join("tables/DAMAGE_TABLE.txt"), "8\n".to_string() + &format!("8\n{}\n", ["3"; 8].join(" ")).repeat(8)).unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("HIT_TABLE with DAMAGE_TABLE"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn independent_mode_refuses_a_start_with_a_family_missing() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let dir = pack_dir("indep", Some(&flat_table(61)));
    let strict = g.with_pack(&dir, false).with_independent(vec!["*".into()]);
    let e = Session::new_game(&strict, "Scene1.dat").err().expect("must fail");
    assert!(e.contains("independent mode") && e.contains("DAMAGE_TABLE") && e.contains("BUSINESS_SUSPICION") && e.contains("INCOME_GROUPS"), "{e}");
    assert!(!e.contains("HIT_TABLE ("), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn standalone_discovery_ignores_the_executable_selector() {
    let root = pack_dir("standalone", None);
    let args = vec!["--game-dir".to_string(), root.to_string_lossy().into_owned(),
        "--game-exe".into(), root.join("missing.exe").to_string_lossy().into_owned()];
    let dir = crate::game_directory(&args, Some("independent"), Some(root.as_os_str())).unwrap();
    assert_eq!(dir.root(), root);
    assert!(dir.executable().is_none());
    assert!(crate::game_directory(&args, Some("mixed"), Some(root.as_os_str())).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_source_reads_the_mode() {
    let g = || formats::GameDir::new(std::env::temp_dir());
    let pack = || Some(std::ffi::OsString::from(std::env::temp_dir().join("opengoc-no-such-pack")));
    // mixed (default) and packonly never run the independent check
    assert!(crate::asset_source(g(), None, None, None).unwrap().check_independent().is_ok());
    assert!(!crate::asset_source(g(), pack(), None, None).unwrap().is_independent());
    assert!(!crate::asset_source(g(), pack(), Some("packonly"), None).unwrap().is_independent());
    // independent without a pack folder, or with one that lacks the families, stops the start naming them
    assert!(crate::asset_source(g(), None, Some("independent"), None).unwrap_err().contains("OPENGOC_ASSET_PACK"));
    let e = crate::asset_source(g(), pack(), Some("independent"), Some("*")).unwrap_err();
    assert!(e.contains("independent mode") && e.contains("HIT_TABLE") && e.contains("INCOME_GROUPS"), "{e}");
    let e = crate::asset_source(g(), pack(), Some("independent"), Some("CONSTANT")).unwrap_err();
    assert!(e.contains("unknown inputs: CONSTANT"), "{e}");
}

#[test]
fn an_invalid_pack_hit_table_stops_the_new_game_instead_of_using_the_install() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    for (label, text) in [("range", flat_table(101)), ("rows", "8\n".to_string() + &"3\n1 1 1\n".repeat(8)), ("empty", String::new())] {
        let dir = pack_dir(label, Some(&text));
        let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
        assert!(e.contains("pack table HIT_TABLE"), "{label}: {e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---- stage 5 step 3 (docs/status/stage5-step3.md): CART, CHARACTER_GENERATION, HOODS and the name pools ----

/// A distinct all-letter name for index `i` (base 26), with a prefix.
fn word(prefix: &str, i: usize) -> String {
    let mut n = i;
    let mut s = String::new();
    loop {
        s.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
        if n == 0 {
            break;
        }
    }
    format!("{prefix}{s}")
}

fn names_json(per_list: usize) -> String {
    names_json_with(per_list, per_list)
}

/// `per_list` entries in every name list and `nicks` nicknames.
fn names_json_with(per_list: usize, nicks: usize) -> String {
    let list = |p: &str, n: usize| format!("[{}]", (0..n).map(|i| format!("\"{}\"", word(p, i))).collect::<Vec<_>>().join(","));
    let group = format!("{{\"male\":{},\"female\":{},\"surnames\":{}}}", list("Ma", per_list), list("Fe", per_list), list("Su", per_list));
    format!("{{\"provenance\":\"test\",\"groups\":[{}],\"nicknames\":{}}}", vec![group; 15].join(","), list("Ni", nicks))
}

/// Sentinels: 16 attack types of one result per list (hit lists do damage 9 with result id 7), 17 types of weight 7,
/// two hoods (group 0, first name 1, surname 2, nickname 3) and 256-entry name lists.
fn add_step3_families(dir: &std::path::Path) {
    let one = |hit: bool| format!("1\n7 0 0 0 {}\n", if hit { 9 } else { 0 });
    let cart = "16\n".to_string() + &(0..16).map(|t| format!("{t}\n{}{}{}{}", one(false), one(true), one(false), one(true))).collect::<String>();
    let cg = "17\n".to_string() + &(0..17).map(|_| format!("7 10 20\n{}", "1 20\n".repeat(10))).collect::<String>();
    let hoods = "2\n".to_string() + &format!("0 100 {} 0 1 2 3 4 1 2 0 3\n", ["20"; 10].join(" ")).repeat(2);
    std::fs::write(dir.join("tables/CART.txt"), cart).unwrap();
    std::fs::write(dir.join("tables/CHARACTER_GENERATION.txt"), cg).unwrap();
    std::fs::write(dir.join("tables/HOODS.txt"), hoods).unwrap();
    std::fs::create_dir_all(dir.join("world")).unwrap();
    std::fs::write(dir.join("world/names.json"), names_json(256)).unwrap();
}

#[test]
fn new_game_uses_the_step_3_families_and_runs() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    assert!(!plain.world.tables.names_from_pack);
    let dir = pack_dir("step3", Some(&flat_table(61)));
    add_step2_families(&dir);
    add_step3_families(&dir);
    let mut s = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").unwrap();
    let t = &s.world.tables;
    assert_eq!(t.pack_families.len(), 7);
    assert_eq!(&t.pack_families[4..], ["CART", "CHARACTER_GENERATION", "HOODS"]);
    assert!(t.names_from_pack);
    assert_eq!((t.cart.attacks.len(), t.cart.attacks[3].hit_front[0].damage, t.cart.attacks[3].miss_front[0].damage), (16, 9, 0));
    assert_eq!((t.character_generation.types.len(), t.character_generation.total_weight), (17, 119));
    assert_eq!((t.hoods.len(), t.hoods[1].nickname, t.hoods[1].second_name), (2, 3, 2));
    // the name pools are the pack's: the lists the world draws from, by `Name_get`
    let a = s.world.assets.as_ref().unwrap();
    assert_eq!((a.nicknames, a.name_get(0, 0, 3, 0), a.name_get(1, 4, 1, 0), a.name_get(2, 4, 2, 0)), (256, Some(&b"Nia"[..]), Some(&b"Mab"[..]), Some(&b"Suc"[..])));
    assert_eq!(a.name_get(255, 14, 1, 1), Some(word("Fe", 255).as_bytes()));
    // the install's other tables are untouched
    assert_eq!(t.constants.civilians, plain.world.tables.constants.civilians);
    assert_eq!(t.crimes.len(), plain.world.tables.crimes.len());
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pack_with_names_the_saved_pool_cannot_use_or_hoods_naming_missing_names_is_refused() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    let dir = pack_dir("step3-bad", Some(&flat_table(61)));
    add_step2_families(&dir);
    add_step3_families(&dir);
    // lists shorter than the scenario's saved name pool: refused, naming the group and the need
    std::fs::write(dir.join("world/names.json"), names_json(30)).unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack names (world/names.json)") && e.contains("saved name pool draws from"), "{e}");
    // hoods that name a nickname the pool does not have: refused at the tables, naming both
    std::fs::write(dir.join("world/names.json"), names_json(256)).unwrap();
    let hoods = "1\n".to_string() + &format!("0 100 {} 0 1 2 3 4 1 2 0 3\n", ["20"; 10].join(" "));
    std::fs::write(dir.join("tables/HOODS.txt"), hoods.replace(" 0 1 2 3 4 1 2 0 3", " 0 1 2 255 4 1 2 0 3")).unwrap();
    assert!(Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").is_ok(), "255 exists in a 256-entry list");
    // ... but not in a pool of 255 nicknames (index 255 does not exist): refused, naming hood and pool
    std::fs::write(dir.join("world/names.json"), names_json_with(256, 255)).unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("HOODS with the name pools") && e.contains("hood 0: nickname index 255 but there are 255"), "{e}");
    // an invalid file stops the start instead of reading the install
    std::fs::write(dir.join("tables/CART.txt"), "15\n").unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table CART"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn independent_start_with_every_routed_family_is_complete() {
    // the strict mode names the new families and the name pools when the pack lacks them
    let dir = pack_dir("step3-indep", Some(&flat_table(61)));
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["DAMAGE_TABLE", "CART (tables/CART.txt)", "CHARACTER_GENERATION", "HOODS", "NAMES (world/names.json)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    add_step2_families(&dir);
    add_step3_families(&dir);
    // the step 4 families and the street lists are required too
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["ILLEGAL_ECONOMICS (tables/ILLEGAL_ECONOMICS.txt)", "ILLEGAL_PROFIT", "CRIME (tables/CRIME.txt)", "STREETS (world/streets.json)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("NAMES"), "{e}");
    add_step4_families(&dir);
    // the step 5 families are required too
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["MARKET_SHARE (tables/MARKET_SHARE.txt)", "LAND_VALUE_REDUCTIONS (tables/LAND_VALUE_REDUCTIONS.txt)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("CRIME") && !e.contains("STREETS"), "{e}");
    add_step5_families(&dir);
    // the constants (step 7)
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    assert!(e.contains("CONSTANTS (tables/CONSTANTS.txt)") && !e.contains("MARKET_SHARE"), "{e}");
    // and the economy block (step 8), after the constants
    std::fs::write(dir.join("tables/CONSTANTS.txt"), constants_sentinel()).unwrap();
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["ECONOMICS (tables/ECONOMICS.txt)", "RUNNING_COSTS (tables/RUNNING_COSTS.txt)", "EMPTY_LAND_COST (tables/EMPTY_LAND_COST.txt)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("CONSTANTS"), "{e}");
    add_step8_families(&dir, [117, 33, 1, 1, 1, 3, 14, 1]);
    // and the text families (step 9)
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["LAST_WEEK_REPORT (tables/LAST_WEEK_REPORT.txt)", "REPORT_MESSAGES (tables/REPORT_MESSAGES.txt)", "DEFAULT_HST (tables/DEFAULT_HST.txt)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("ECONOMICS"), "{e}");
    add_step9_families(&dir);
    // and the action table, the portrait tables, the location set and the marker scripts (step 10)
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["ACTIONS (tables/ACTIONS.txt)", "HEADS (world/heads.json)", "LOCATIONS (world/locations.json)", "DAMAGE_DAT (world/damage.json)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("DEFAULT_HST"), "{e}");
    add_step10_files(&dir);
    // and the menu lists (step 11)
    let g = formats::GameDir::new(&dir);
    let e = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    for id in ["SCENARIO (tables/SCENARIO.txt)", "SCENARIO_MULTIPLAYER (tables/SCENARIO_MULTIPLAYER.txt)", "TUTORIAL (tables/TUTORIAL.txt)"] {
        assert!(e.contains(id), "{id}: {e}");
    }
    assert!(!e.contains("ACTIONS"), "{e}");
    std::fs::write(dir.join("tables/SCENARIO.txt"), "1\nTest quay\n[Check boat.]\nQuay.dat\n").unwrap();
    let seed = dir.join("Scenarios/Quay.dat");
    std::fs::create_dir_all(seed.parent().unwrap()).unwrap();
    std::fs::write(seed, "").unwrap();
    for id in ["SCENARIO_MULTIPLAYER", "TUTORIAL"] {
        std::fs::write(dir.join(format!("tables/{id}.txt")), "0\n").unwrap();
    }
    let g = formats::GameDir::new(&dir);
    let err = crate::asset_source(g.clone(), Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap_err();
    assert!(err.contains("EXE_TEXT (world/words.json)"), "{err}");
    assert!(err.contains("UI_LAYOUT (world/book.bin)") && err.contains("EXE_RULES (world/encounters.bin)"), "{err}");
    std::fs::write(dir.join(formats::independent::BOOK_FILE), "").unwrap();
    std::fs::write(dir.join(formats::tables::exe::PACK_ENCOUNTERS), "").unwrap();
    // Presence only, like the other world files. The generated start tests parsing.
    std::fs::write(dir.join(formats::tables::exe::PACK_WORDS), "{}").unwrap();
    let ok = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap();
    assert!(ok.is_independent());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Presence-only files for the step 10 inputs (the loaders validate them when a start reads them).
fn add_step10_files(dir: &std::path::Path) {
    let actions: String = (0..13).map(|_| (0..51).map(|c| c.to_string()).collect::<Vec<_>>().join(" ") + "\n").collect();
    std::fs::write(dir.join("tables/ACTIONS.txt"), actions).unwrap();
    for f in ["heads", "locations", "damage"] {
        std::fs::write(dir.join(format!("world/{f}.json")), "{}").unwrap();
    }
}

// ---- stage 5 step 4 (docs/status/stage5-step4.md): CRIME, ILLEGAL_ECONOMICS, ILLEGAL_PROFIT and the street lists ----

/// 15 illegal business records: income group 0, capacity group 0, building reference 0, set-up cost `setup`, the five
/// goods flags 0.
fn illegal_text(setup: i32) -> String {
    (0..15).map(|i| format!("Venture {i}\n0 0 0 20 90 3 1 2 4 5 1 1 0\n{setup}\n1 8 0 0 0 0 0\na\nThe\nAt the\nOf the\nOn the\n")).collect()
}

/// 61 order types: time 6000, manpower 2 to 4, names "Order <i>", newspaper "0".
fn crime_text() -> String {
    (0..61).map(|i| format!("6000 2 4 1 2 3 4 5 6\nOrder {i}\n0\n")).collect()
}

fn streets_json() -> String {
    let list = |p: &str, n: usize| format!("[{}]", (0..n).map(|i| format!("\"{p}{i} Ave\"")).collect::<Vec<_>>().join(","));
    format!("{{\"provenance\":\"test\",\"vertical\":{},\"horizontal\":{}}}", list("Vert", 81), list("Hor", 65))
}

/// Sentinels for the step 4 families: set-up cost 777, a 2 by 3 profit table of 10s, the order types above and
/// street lists of "Vert<i> Ave" and "Hor<i> Ave".
fn add_step4_families(dir: &std::path::Path) {
    std::fs::write(dir.join("tables/ILLEGAL_ECONOMICS.txt"), illegal_text(777)).unwrap();
    std::fs::write(dir.join("tables/ILLEGAL_PROFIT.txt"), "2 3\n10 10 10\n10 10 10\n").unwrap();
    std::fs::write(dir.join("tables/CRIME.txt"), crime_text()).unwrap();
    std::fs::create_dir_all(dir.join("world")).unwrap();
    std::fs::write(dir.join("world/streets.json"), streets_json()).unwrap();
}

#[test]
fn new_game_uses_the_step_4_tables_and_runs() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    let dir = pack_dir("step4", None);
    add_step4_families(&dir);
    let mut s = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").unwrap();
    let t = &s.world.tables;
    assert_eq!(t.pack_families, vec!["ILLEGAL_ECONOMICS", "ILLEGAL_PROFIT", "CRIME"]);
    assert_eq!((t.illegal_economics.len(), t.illegal_economics[3].setup_cost, t.illegal_economics[3].name.as_str()), (15, 777, "Venture 3"));
    assert_eq!((t.illegal_profit.rows, t.illegal_profit.cols, t.illegal_profit.get(1, 2)), (2, 3, 10));
    assert_eq!((t.crimes.len(), t.crimes[17].order_time, t.crimes[17].manpower, t.crimes[26].name.as_str()), (61, 6000, 2, "Order 26"));
    // the install's other tables are untouched
    assert_eq!(t.constants.civilians, plain.world.tables.constants.civilians);
    assert_eq!(t.hoods.len(), plain.world.tables.hoods.len());
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // a pack ILLEGAL_ECONOMICS whose groups the other tables cannot index is refused, naming both
    std::fs::write(dir.join("tables/ILLEGAL_PROFIT.txt"), "2 1\n10\n10\n").unwrap();
    std::fs::write(dir.join("tables/ILLEGAL_ECONOMICS.txt"), illegal_text(777).replacen("\n0 0 0 20 90", "\n0 1 0 20 90", 1)).unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("ILLEGAL_ECONOMICS and ILLEGAL_PROFIT") && e.contains("capacity group 1"), "{e}");
    // an invalid file stops the start instead of reading the install
    std::fs::write(dir.join("tables/CRIME.txt"), "6000 0 4 1 2 3 4 5 6\nOrder 0\n0\n").unwrap();
    let e = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table ILLEGAL_ECONOMICS") || e.contains("pack table CRIME"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_city_takes_its_street_names_and_illegal_records_from_the_pack() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let setup = crate::setup::Setup::default();
    let leader = crate::setup::Leader::default();
    let plain = Session::new_city(&g, &setup, &leader, 1).unwrap();
    assert!(!plain.world.game.street_names.vertical.iter().any(|n| n.starts_with(b"Vert")));
    let dir = pack_dir("step4-city", None);
    add_step4_families(&dir);
    let mut s = Session::new_city(&g.clone().with_pack(&dir, false), &setup, &leader, 1).unwrap();
    let names = &s.world.game.street_names;
    assert_eq!((names.vertical.len(), names.horizontal.len()), (41, 33));
    assert!(names.vertical.iter().all(|n| n.starts_with(b"Vert") && n.ends_with(b" Ave")), "{:?}", names.vertical);
    assert!(names.horizontal.iter().all(|n| n.starts_with(b"Hor") && n.ends_with(b" Ave")));
    // the illegal records the new city starts from are the pack's (the set-up cost is saved in 16 bits)
    assert!(s.world.game.economy.illegal.iter().all(|r| r.u_68 == 777));
    for _ in 0..300 {
        s.tick();
    }
    // a Fan large city takes its extra streets from the same lists
    #[cfg(feature = "fan-edition")]
    {
        let huge = Session::new_city_sized(&g.clone().with_pack(&dir, false), &setup, &leader, 2, &[], sim::map_size::MapSize::HUGE).unwrap();
        let names = &huge.world.game.street_names;
        assert_eq!((names.vertical.len(), names.horizontal.len()), (81, 65));
        assert!(names.vertical.iter().chain(&names.horizontal).any(|n| n.starts_with(b"Vert") || n.starts_with(b"Hor")));
    }
    // an invalid street file stops the new city; in independent mode a missing one does too
    std::fs::write(dir.join("world/streets.json"), "{}").unwrap();
    let e = Session::new_city(&g.clone().with_pack(&dir, false), &setup, &leader, 1).err().expect("must fail");
    assert!(e.contains("pack streets (world/streets.json)"), "{e}");
    std::fs::remove_file(dir.join("world/streets.json")).unwrap();
    let e = Session::new_city(&g.clone().with_pack(&dir, false).with_independent(vec!["*".into()]), &setup, &leader, 1).err().expect("must fail");
    assert!(e.contains("STREETS") || e.contains("required from the pack"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- stage 5 step 5 (docs/status/stage5-step5.md): MARKET_SHARE and LAND_VALUE_REDUCTIONS ----

/// Sentinels: three market share entries of 77 percent, five land value reductions of 7.
fn add_step5_families(dir: &std::path::Path) {
    std::fs::write(dir.join("tables/MARKET_SHARE.txt"), "3\n1 77\n2 77\n3 77\n").unwrap();
    std::fs::write(dir.join("tables/LAND_VALUE_REDUCTIONS.txt"), "7 7 7 7 7\n").unwrap();
}

#[test]
fn a_new_game_and_a_new_city_start_with_the_pack_economy_tables() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    assert_ne!(plain.world.game.economy.market_share, vec![77; 3]);
    let dir = pack_dir("step5", None);
    add_step5_families(&dir);
    let pg = g.clone().with_pack(&dir, false);
    let mut s = Session::new_game(&pg, "Scene1.dat").unwrap();
    assert_eq!(s.world.tables.pack_families, vec!["MARKET_SHARE", "LAND_VALUE_REDUCTIONS"]);
    assert_eq!((s.world.tables.market_share.factors.clone(), s.world.tables.land_value_reductions.kidnaps), (vec![77; 3], 7));
    // the economy chunk the weekly rules read starts from the pack's tables; other economy tables are the scenario's
    assert_eq!((s.world.game.economy.market_share.clone(), s.world.game.economy.land_value_reductions), (vec![77; 3], [7; 5]));
    assert_eq!(s.world.game.economy.running_costs, plain.world.game.economy.running_costs);
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // a loaded save keeps its own economy chunk, even with the pack selected
    let loaded = Session::load(&pg, "Scene1.dat").unwrap();
    assert_eq!(loaded.world.game.economy.market_share, plain.world.game.economy.market_share);
    // a new city starts from the pack's tables too
    let setup = crate::setup::Setup::default();
    let leader = crate::setup::Leader::default();
    let plain_city = Session::new_city(&g, &setup, &leader, 1).unwrap();
    let mut city = Session::new_city(&pg, &setup, &leader, 1).unwrap();
    assert_ne!(plain_city.world.game.economy.market_share, vec![77; 3]);
    assert_eq!((city.world.game.economy.market_share.clone(), city.world.game.economy.land_value_reductions), (vec![77; 3], [7; 5]));
    for _ in 0..300 {
        city.tick();
    }
    // an invalid file stops the start instead of reading the install
    for (file, text, what) in [("MARKET_SHARE", "2\n1 77\n3 77\n", "pack table MARKET_SHARE"), ("LAND_VALUE_REDUCTIONS", "1 2 3 4 300\n", "pack table LAND_VALUE_REDUCTIONS")] {
        std::fs::write(dir.join(format!("tables/{file}.txt")), text).unwrap();
        let e = Session::new_game(&pg, "Scene1.dat").err().expect("must fail");
        assert!(e.contains(what), "{e}");
        add_step5_families(&dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- stage 5 steps 6 and 7 (docs/status/stage5-step6.md, stage5-step7.md): the CONSTANTS family ----

/// A valid constants text: attitude ranges 32 with bases 64, 777 civilians, the lower limit (at least 1) elsewhere.
fn constants_sentinel() -> String {
    use formats::tables::constants::{Constants, GLOBALS};
    GLOBALS
        .iter()
        .map(|(n, _)| {
            let (lo, hi) = Constants::pack_limit(n);
            let v = if *n == "civilians" { 777 } else if n.ends_with("_range") { 32 } else if n.ends_with("_base") && hi == 255 { 64 } else { lo.max(1).min(hi) };
            format!("{v}\n")
        })
        .collect()
}

#[test]
fn a_pack_constants_file_is_used_and_validated() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    assert_ne!(plain.world.tables.constants.civilians, 777);
    let dir = pack_dir("step6", None);
    std::fs::write(dir.join("tables/CONSTANTS.txt"), constants_sentinel()).unwrap();
    let pg = g.clone().with_pack(&dir, false);
    let mut s = Session::new_game(&pg, "Scene1.dat").unwrap();
    assert_eq!(s.world.tables.pack_families, vec!["CONSTANTS"]);
    assert_eq!((s.world.tables.constants.civilians, s.world.tables.constants.hood_fear_range), (777, 32));
    assert_eq!(s.world.tables.crimes.len(), plain.world.tables.crimes.len());
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // an invalid file stops the start naming the family, not a fall back to the install's
    std::fs::write(dir.join("tables/CONSTANTS.txt"), constants_sentinel().replacen("777", "5", 1)).unwrap();
    let e = Session::new_game(&pg, "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table CONSTANTS") && e.contains("civilians is 5, expected 12 to 10240"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- stage 5 step 8 (docs/status/stage5-step8.md): ECONOMICS, RUNNING_COSTS and EMPTY_LAND_COST ----

/// The engine's shape of a business list with `counts` records per group, every record's set-up cost 777, profit
/// group its index in the group modulo 15, building reference 3, land values 10 to 130, capacities 2112 / 1478 / 2746.
fn economics_sentinel(counts: [i32; 8]) -> String {
    let total: i32 = counts.iter().sum();
    let mut out = format!("{total}\n8\n");
    for (g, n) in counts.iter().enumerate() {
        out += &format!("{n} {g}\n");
        for k in 0..*n {
            out += &format!("Trade {g} {k}\n{} 2112 1478 2746 0\n2 10 130 2 50 5\n0 0 0 0 1 0 1 5 20 3\n777\n0 0 0 0 0 0 0\n0 0 0 0 0\n0 0\nA\nThe\nAt the\nOf the\nOn the\n", k % 15);
        }
    }
    out
}

fn add_step8_families(dir: &std::path::Path, counts: [i32; 8]) {
    std::fs::write(dir.join("tables/ECONOMICS.txt"), economics_sentinel(counts)).unwrap();
    std::fs::write(dir.join("tables/RUNNING_COSTS.txt"), "8\n".to_string() + &format!("{}\n", ["9"; 8].join(" ")).repeat(16)).unwrap();
    std::fs::write(dir.join("tables/EMPTY_LAND_COST.txt"), "1\n".to_string() + &"55\n".repeat(16)).unwrap();
}

#[test]
fn the_pack_economy_block_reaches_the_economy_chunk_of_a_new_game_and_a_new_city() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    let dir = pack_dir("step8", None);
    add_step8_families(&dir, [117, 33, 1, 1, 1, 3, 14, 1]);
    let pg = g.clone().with_pack(&dir, false);
    let mut s = Session::new_game(&pg, "Scene1.dat").unwrap();
    assert_eq!(s.world.tables.pack_families, vec!["ECONOMICS", "RUNNING_COSTS", "EMPTY_LAND_COST"]);
    let (e, pe) = (&s.world.game.economy, &plain.world.game.economy);
    // the numbers are the pack's; the structure and the number present are the scenario's
    assert_eq!(e.businesses.len(), 171);
    for (r, p) in e.businesses.iter().zip(&pe.businesses) {
        assert_eq!((r.i_58[5], r.i_58[0], r.i_58[1], r.i_58[2], r.lv_min, r.lv_max, r.b_3c[9], r.b_3c[8]), (777, 2112, 1478, 2746, 10, 130, 3, 20));
        assert_eq!((r.b_3c[4], r.b_3c[3], r.b_3c[17], r.i_58[3], r.pout, r.b_4e), (p.b_3c[4], p.b_3c[3], p.b_3c[17], p.i_58[3], p.pout, p.b_4e));
    }
    assert_eq!((e.running_costs.clone(), e.empty_land_cost.clone()), (vec![vec![9; 8]; 16], vec![vec![55]; 16]));
    assert_ne!(pe.running_costs, e.running_costs);
    // the names are the pack's too
    assert_eq!(s.world.tables.economics.businesses[31].name, "Trade 0 31");
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // a loaded save keeps its own chunk
    let loaded = Session::load(&pg, "Scene1.dat").unwrap();
    assert_eq!(loaded.world.game.economy.running_costs, pe.running_costs);
    // a new city generates from the same numbers
    let (setup, leader) = (crate::setup::Setup::default(), crate::setup::Leader::default());
    let mut city = Session::new_city(&pg, &setup, &leader, 1).unwrap();
    assert!(city.world.game.economy.businesses.iter().all(|r| r.i_58[5] == 777 && r.i_58[0] == 2112 && r.lv_max == 130), "the generator started from the pack's numbers");
    assert_eq!(city.world.game.economy.running_costs, vec![vec![9; 8]; 16]);
    for _ in 0..300 {
        city.tick();
    }
    // a list of another shape needs a scenario of its own: refused naming the group
    add_step8_families(&dir, [116, 34, 1, 1, 1, 3, 14, 1]);
    let e = Session::new_game(&pg, "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table ECONOMICS group 0 has 116 records but the scenario's economy has 117"), "{e}");
    // an invalid file stops the start naming the family
    std::fs::write(dir.join("tables/EMPTY_LAND_COST.txt"), "2\n").unwrap();
    let e = Session::new_game(&pg, "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table EMPTY_LAND_COST") || e.contains("pack table ECONOMICS"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- stage 5 step 9 (docs/status/stage5-step9.md): LAST_WEEK_REPORT, REPORT_MESSAGES and DEFAULT_HST ----

fn add_step9_families(dir: &std::path::Path) {
    let report: String = (0..13).map(|i| if [5, 6, 7, 11].contains(&i) { format!("Sentinel line {i} %s\n") } else { format!("Sentinel line {i}\n") }).collect();
    let messages: String = (0..65).map(|i| format!("Sentinel message {i}\n")).collect();
    let ranking = "11\n".to_string() + &(0..11).map(|i| format!("Zed\nQuill\nGrey Owl\n{} 100 50 9000 30 1 2 10 1 2 0 3\n", 5000 - i)).collect::<String>();
    std::fs::write(dir.join("tables/LAST_WEEK_REPORT.txt"), report).unwrap();
    std::fs::write(dir.join("tables/REPORT_MESSAGES.txt"), messages).unwrap();
    std::fs::write(dir.join("tables/DEFAULT_HST.txt"), ranking).unwrap();
}

#[test]
fn the_pack_text_families_reach_the_report_the_log_and_the_default_ranking() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    assert_ne!(plain.world.tables.report_messages.lines.get(35).map(String::as_str), Some("Sentinel message 35"));
    let dir = pack_dir("step9", None);
    add_step9_families(&dir);
    let pg = g.clone().with_pack(&dir, false);
    let mut s = Session::new_game(&pg, "Scene1.dat").unwrap();
    assert_eq!(s.world.tables.pack_families, vec!["LAST_WEEK_REPORT", "REPORT_MESSAGES", "DEFAULT_HST"]);
    let t = &s.world.tables;
    assert_eq!((t.last_week_report.lines[5].as_str(), t.report_messages.lines.len(), t.report_messages.lines[64].as_str()), ("Sentinel line 5 %s", 65, "Sentinel message 64"));
    assert_eq!((t.default_hall_of_fame.len(), t.default_hall_of_fame[2].score, t.default_hall_of_fame[0].first_name.as_str()), (11, 4998, "Zed"));
    // the scenario start copies the report lines into the save's report phrases (chunk 18)
    let phrase = |i: usize| String::from_utf8_lossy(s.world.game.report.phrases.as_ref().unwrap()[i].split(|&c| c == 0).next().unwrap()).into_owned();
    assert_eq!((phrase(0), phrase(5)), ("Sentinel line 0".to_string(), "Sentinel line 5 %s".to_string()));
    // the default ranking the game builds is the pack's: entry 0's first name and score
    let hof = crate::hof::Table::defaults(&pg);
    assert_eq!((&hof.entries[0].raw[0x14..0x17], i32::from_le_bytes(hof.entries[0].raw[0..4].try_into().unwrap())), (&b"Zed"[..], 5000));
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // an invalid file stops the start naming the family
    std::fs::write(dir.join("tables/REPORT_MESSAGES.txt"), "short\n").unwrap();
    let e = Session::new_game(&pg, "Scene1.dat").err().expect("must fail");
    assert!(e.contains("pack table REPORT_MESSAGES") && e.contains("expected at least 65"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- stage 5 step 10 (docs/status/stage5-step10.md): the generated people and vehicle timing, ACTIONS, HEADS, LOCATIONS, DAMAGE_DAT ----

/// Writes the pack the generators write (`tools/make_data_pack.py`: every family) and the generated actor description
/// rule (`actors.json`, what `tools/make_art_pack.py` writes). `false` when no Python could be started.
pub(crate) fn generated_pack(label: &str) -> Option<std::path::PathBuf> {
    let tool = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/make_data_pack.py");
    let dir = pack_dir(label, None);
    let ran = ["python", "python3", "py"].iter().any(|py| crate::editor_build_tests::hidden_command(py).arg(&tool).arg(&dir).output().is_ok_and(|o| o.status.success()));
    if !ran {
        eprintln!("skipped: missing input: a Python interpreter");
        return None;
    }
    std::fs::write(dir.join("actors.json"), r#"{"generated":"procedural-v2"}"#).unwrap();
    Some(dir)
}

fn independent_pack(label: &str) -> Option<(formats::GameDir, std::path::PathBuf)> {
    if let Some(g) = formats::test_game_dir() {
        crate::names::init(&g);
    }
    let dir = generated_pack(label)?;
    let g = formats::GameDir::without_executable(dir.join("absent")).with_pack(&dir, false).with_independent(vec![]);
    Some((g, dir))
}

#[test]
fn independent_replay_uses_the_saved_seed_and_options() {
    let Some((g, dir)) = independent_pack("city-replay") else { return };
    let setup = crate::setup::Setup { economy: 2, opponents: 0, money: 8600, hoods: 8, businesses: 5, ..Default::default() };
    let entries = formats::tables::Tables::load(&g).unwrap().scenarios;
    let acre = entries.iter().find(|e| e.file == "Acre.dat").unwrap();
    let seed = Session::new_game(&g, &acre.title).unwrap().world.game.city.g_86d4;
    let launch = crate::mainmenu::Launch::NewCity { setup, leader: Default::default(), seed: Some(seed), huge: false };
    assert!(crate::independent_city::start(&g, &setup, &Default::default(), true, Some(seed), None).is_err());
    let first = crate::mainmenu::start(&g, launch.clone(), None, None).unwrap().unwrap();
    let second = crate::mainmenu::start(&g, launch, None, None).unwrap().unwrap();
    assert_eq!(first.world.map_size(), sim::map_size::MapSize::ORIGINAL);
    assert_eq!(first.launch.g25a8, setup.to_g25a8());
    let bytes = crate::save_out::file_bytes_copy(&first).unwrap();
    assert!(bytes == crate::save_out::file_bytes_copy(&second).unwrap(), "same seed and options should replay the whole city");
    let path = dir.join("replay.01");
    std::fs::write(&path, bytes).unwrap();
    let back = Session::load(&g, &path.to_string_lossy()).unwrap();
    assert_eq!(back.world.game.city.g_86d4, seed);
    assert_eq!(back.world.map_size(), first.world.map_size());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn independent_scenarios_have_playable_starts() {
    let Some((g, dir)) = independent_pack("city-list") else { return };
    g.check_independent().unwrap();
    let entries = formats::tables::Tables::load(&g).unwrap().scenarios;
    assert_eq!(entries.len(), 7);
    let mut seeds = std::collections::HashSet::new();
    for e in entries {
        let city = crate::direct_start(&g, &["--new".into(), e.title.clone()], None).unwrap();
        crate::city_audit::validate(&city);
        let w = &city.world;
        assert!(seeds.insert(w.game.city.g_86d4));
        assert_eq!(city.launch.text.as_ref(), Some(&e.description));
        assert_eq!(e.description.lines().count(), 3);
        assert_eq!(crate::independent_city::screen(w), Ok(()), "{}", e.title);
        assert_eq!(w.map_size(), sim::map_size::MapSize::ORIGINAL);
        if e.file == "Acre.dat" {
            let mut broken = (*w.place_map_shared()).clone();
            let gap = broken.tiles.iter_mut().find(|t| t.kind == 0 && t.street_kind == 0x25).unwrap();
            gap.street_kind = 0;
            assert_eq!(crate::independent_city::check_tracks(w, &broken), Err("broken tram track"));
        }
        if e.file == "Cinder.dat" {
            assert!(!w.place_map_shared().blocks.iter().any(|b| matches!(b.kind, 9 | 0x25)));
        }
        if e.file == "Bend.dat" {
            assert_eq!(w.place_map_shared().g_2dc, 40);
        }
        for i in 0..4 {
            assert_eq!(sim::week::gang_data(w, i).cash, city.launch.g25a8[6]);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn independent_menu_and_direct_start_share_normal_defaults() {
    // init installs process-wide switches. Run alone, outside any player
    // configuration, so other tests cannot replace the defaults with an
    // empty switch set or inherit the choices made here.
    const CHILD: &str = "OPENGOC_DEFAULTS_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let cwd = pack_dir("defaults-cwd", None);
        let name = "pack_table_tests::independent_menu_and_direct_start_share_normal_defaults";
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(CHILD, "1")
            .current_dir(&cwd)
            .output().unwrap();
        let _ = std::fs::remove_dir_all(&cwd);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        return;
    }
    crate::fixes::init(&[], crate::edition::Edition::Legacy);
    crate::fixes::init_rules(&[], None);
    // The launcher sends no fix arguments for Recommended. Include future
    // registry entries automatically and compare the actual session options.
    let Some((g, dir)) = independent_pack("start-defaults") else { return };
    let title = formats::tables::Tables::load(&g).unwrap().scenarios[0].title.clone();
    let args = vec!["--new".to_owned(), title.clone()];
    let defaults = crate::fixes::FixSet::for_game(&[], None);
    assert_eq!(defaults, crate::fixes::FixSet::recommended());
    assert_eq!(crate::fixes::global(), &defaults);
    assert_eq!(crate::fixes::FixSet::for_game(&args, None), defaults);
    let rules = crate::fixes::rule_switches().new_game(crate::mainmenu::new_game_rules(crate::fixes::original_mode()));
    let launch = crate::mainmenu::Launch::Scenario { title, leader: Default::default(), rules };
    let menu = crate::mainmenu::start(&g, launch, None, None).unwrap().unwrap();
    let direct = crate::direct_start(&g, &args, None).unwrap();
    let check = |s: &Session| {
        assert_eq!(s.world.city_rules, rules);
        assert_eq!(s.opts, crate::fixes::global().week_options());
        assert_eq!(s.tick.opts, crate::fixes::global().tick_options());
    };
    check(&menu);
    check(&direct);
    if let Some(install) = formats::test_game_dir() {
        let name = formats::tables::Tables::load(&install).unwrap().scenarios[0].title.clone();
        check(&crate::direct_start(&install, &["--new".into(), name], None).unwrap());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_independent_start_takes_timing_actions_doors_and_markers_from_the_generated_pack() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let Some(dir) = generated_pack("step10") else { return };
    let plain = Session::new_game(&g, "Scene1.dat").unwrap();
    let ig = g.clone().with_pack(&dir, false).with_independent(vec![]);
    ig.check_independent().unwrap();
    assert!(formats::independent::from_install(&ig).is_empty());
    assert!(crate::mainmenu::overview_slides(&ig, 0).is_none());
    assert!(ig.optional_resource("Data/Log.dat").is_none());
    let mut s = Session::new_game(&ig, "Dockside Dues").unwrap();
    assert!(s.source.ends_with("Harbour.dat"));
    let words = &s.world.tables.exe;
    assert_eq!(words.leader_first, "Robin");
    assert_eq!(words.goal_name(49), Some("Plan 49"));
    assert_eq!(words.news(formats::tables::exe_news::News::River), "WATERWAY");
    let rules = dir.join(formats::tables::exe::PACK_ENCOUNTERS);
    assert_eq!(words.order_fight.as_slice(), std::fs::read(&rules).unwrap());
    let good_rules = words.order_fight;
    assert!(good_rules.iter().all(|&k| k <= 2));
    // The generator must bootstrap planning, not just build a readable city.
    // Run on a copy so the regular session test still starts at turn zero.
    for gi in 1..s.world.gangs.len() {
        // The generated scenario should open at peace, not ceasefire:
        // Attack Enemy can already expand its children at ceasefire.
        let rival = sim::week::gang_data(&s.world, gi);
        let home = &sim::week::gang_data(&s.world, 0).pos_2d0;
        assert_eq!(rival.stance[0], 1);
        let dx = i32::from(rival.pos_2d0.x) - i32::from(home.x);
        let dy = i32::from(rival.pos_2d0.y) - i32::from(home.y);
        assert!(dx * dx + dy * dy >= 80 * 80);
        let tree = sim::gang_ai_turn::goal_tree(&s.world, gi);
        let root = sim::gang_ai::node::WIN_GAME as usize;
        assert_eq!((tree.present[root], tree.counts[root], tree.next_id), (1, 1, 1));
        let turn = sim::gang_ai_turn::tree_turn(&mut s.world.clone(), gi);
        assert_eq!(turn.ran.first(), Some(&(root as u8)));
        assert!(turn.ran.len() > 1);
    }
    assert!(s.world.game.settings.objective.is_some());
    // The seed supplies the people cloned into an independent city. Leaders
    // must tick their squads (0x4C3DD0) or they keep waiting for a stationary team.
    let mut leaders = 0;
    for obj in s.world.objects.iter() {
        if let Some(c) = obj.data.civilian() {
            if matches!(c.base.base.base.kind, 0x1C | 0x1F) {
                leaders += 1;
                assert_ne!(sim::tick::people::flags64_from_saved(&c.bits_64) & (1 << 19), 0);
            }
        }
    }
    assert!(leaders > 0);
    // the action table is the pack's: every body set's action c plays animation c
    let t = &s.world.tables;
    assert!(t.pack_families.contains(&"ACTIONS") && t.actions.rows.iter().all(|r| r.iter().enumerate().all(|(c, &a)| a == c as i16)));
    assert_ne!(plain.world.tables.actions, t.actions);
    // the people animations are the generated rule's: walking has 12 frames at 2 sub-units, one frame standing
    let a = &s.tick.anims;
    assert_eq!((a.frames(0, 0), a.step(0, 0, 5), a.frames(1, 3), a.step(1, 3, 0), a.frames(2, 0), a.frames(13, 4), a.step(13, 4, 0)), (12, 2, 12, 4, 1, 12, -1));
    assert_ne!(plain.tick.anims, *a);
    // the menu lists are the pack's: our single-player scenarios, no multiplayer scenarios or tutorials
    assert!(t.pack_families.contains(&"SCENARIO"));
    assert_eq!((t.scenarios.len(), t.scenarios[0].title.as_str(), t.scenarios[0].file.as_str(), t.multiplayer_scenarios.len(), t.tutorials.len()), (7, "Dockside Dues", "Harbour.dat", 0, 0));
    assert_ne!(plain.world.tables.scenarios.len(), 1);
    // the door table is the location set's: doors on every side except category 11 (records 270 to 305)
    let assets = s.world.assets.as_ref().unwrap();
    assert_eq!(assets.doors.len(), 308);
    assert_eq!((assets.doors[0], assets.doors[100], assets.doors[270], assets.doors[305], assets.doors[306]), ([48; 4], [48; 4], [-1; 4], [-1; 4], [48; 4]));
    assert_eq!(assets.category_start, vec![0, 95, 95, 95, 245, 245, 245, 246, 249, 263, 267, 270, 306, 307]);
    // the marker scripts are the pack's: a burning building runs 16 steps, a destroyed one 12, one bank of 16 frames
    let m = assets.markers.as_ref().unwrap();
    assert_eq!((m.scripts.len(), m.scripts[0].len(), m.scripts[1].len(), m.bank_frames.clone()), (2, 16, 12, vec![16]));
    // the door parts of the generated vehicles (cars with two doors) and the manoeuvres reach the tick
    assert_eq!((s.tick.vehicle_anims.parts[9].len(), s.tick.vehicle_anims.parts[18].len(), s.tick.vehicle_anims.parts[0].len()), (2, 3, 0));
    assert_eq!(s.tick.maneuvers.0.len(), 14);
    for _ in 0..300 {
        s.tick();
    }
    s.end_week();
    assert!(s.game_over.is_none());
    // a new city starts and runs from the same files
    let setup = crate::setup::Setup::default();
    let leader = crate::setup::Leader::default();
    let mut c = Session::new_city(&ig, &setup, &leader, 1).unwrap();
    for _ in 0..300 {
        c.tick();
    }
    // a mixed start with the same pack keeps the install's animations and its action table (the pack's table
    // numbers the pack's own animations, which only an independent start uses)
    let mixed = Session::new_game(&g.clone().with_pack(&dir, false), "Scene1.dat").unwrap();
    assert_eq!(mixed.world.tables.exe, plain.world.tables.exe);
    assert_eq!(mixed.world.tables.actions, plain.world.tables.actions);
    assert_eq!(mixed.world.tables.scenarios, plain.world.tables.scenarios);
    assert_eq!(mixed.world.tables.tutorials, plain.world.tables.tutorials);
    assert_eq!(mixed.tick.anims, plain.tick.anims);
    // a pack that lacks the description cannot use its own action table in an independent start
    std::fs::remove_file(dir.join("actors.json")).unwrap();
    let e = Session::new_game(&ig, "Harbour.dat").err().expect("must fail");
    assert!(e.contains("ACTIONS") && e.contains("actor description") || e.contains("ACTORS"), "{e}");
    std::fs::write(dir.join("actors.json"), r#"{"generated":"procedural-v2"}"#).unwrap();
    for bad in [vec![0; 63], vec![3; 64]] {
        std::fs::write(&rules, bad).unwrap();
        let e = Session::new_game(&ig, "Harbour.dat").err().expect("bad encounter classes");
        assert!(e.contains("encounters.bin"), "{e}");
    }
    std::fs::write(&rules, good_rules).unwrap();
    let catalogue = dir.join(formats::tables::exe::PACK_WORDS);
    std::fs::write(&catalogue, "{}").unwrap();
    let e = Session::new_game(&ig, "Harbour.dat").err().expect("empty catalogue");
    assert!(e.contains("words.json"), "{e}");
    std::fs::remove_file(catalogue).unwrap();
    assert!(ig.check_independent().unwrap_err().to_string().contains("EXE_TEXT"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bad_portrait_location_or_marker_file_stops_a_start() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: missing input: an installed game");
        return;
    };
    crate::names::init(&g);
    let Some(dir) = generated_pack("step10-bad") else { return };
    let ig = g.clone().with_pack(&dir, false).with_independent(vec!["*".into()]);
    assert!(Session::new_game(&ig, "Harbour.dat").is_ok());
    for (file, what) in [("world/locations.json", "pack locations"), ("world/damage.json", "pack damage")] {
        let good = std::fs::read(dir.join(file)).unwrap();
        std::fs::write(dir.join(file), "{}").unwrap();
        let e = Session::new_game(&ig, "Harbour.dat").err().expect("must fail");
        assert!(e.contains(what) && e.contains(file), "{e}");
        std::fs::write(dir.join(file), good).unwrap();
    }
    // the portrait tables are read with the front end's portraits, not the session's: the loader names its file
    let good = std::fs::read(dir.join("world/heads.json")).unwrap();
    std::fs::write(dir.join("world/heads.json"), "{}").unwrap();
    let e = Session::new_game(&ig, "Harbour.dat").err().expect("must fail");
    assert!(e.contains("pack heads") && e.contains("world/heads.json"), "{e}");
    std::fs::write(dir.join("world/heads.json"), good).unwrap();
    assert!(Session::new_game(&ig, "Harbour.dat").is_ok());
    std::fs::remove_file(dir.join("Scenarios/Harbour.dat")).unwrap();
    let e = Session::new_game(&ig, "Dockside Dues").err().expect("missing template");
    assert!(e.contains("Scenarios/Harbour.dat"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}
