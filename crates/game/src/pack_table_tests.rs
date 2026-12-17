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
    let g = formats::GameDir::new(&dir);
    let ok = crate::asset_source(g, Some(dir.clone().into_os_string()), Some("independent"), Some("*")).unwrap();
    assert!(ok.is_independent());
    let _ = std::fs::remove_dir_all(&dir);
}
