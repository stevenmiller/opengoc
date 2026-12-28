// SPDX-License-Identifier: GPL-3.0-or-later
//! Game rules tables: the commented text tables in `Data\` (encrypted `.xtx`, see [`crate::xtx`]) plus
//! `Graphics\actions.txt`. Spec: `docs/formats/tables.md`.
//!
//! Every parser reads the tokens in exactly the order the game's loader does (taken from the emulator logs
//! `re/extract/emu_*.tsv`), stores bytes/shorts the way the game truncates them, and keeps values the game reads
//! but ignores (documented per field). Read failures are reported as errors; the game usually attempts every
//! read and only then checks a combined success flag (see each loader in the spec).
//!
//! Not parsed here because the exe never loads them (they are only in the file checksum list at `0x79D928`, or
//! not even there): `ReportGroups`, `OrderFailed`, `Export Ratio`, `ProfitTableFactors`,
//! `Data\Names\Team Names`, `History`. `ReportMessages` is read, but by the simulation (it builds the message
//! log's text), not by a table loader of the original — see [`text::ReportMessages`].

pub mod cart;
pub mod combat;
pub mod constants;
pub mod exe;
pub mod exe_news;
pub mod ui_text;
pub mod crime;
pub mod economics;
pub mod hoods;
pub mod text;

pub use constants::Constants;

use crate::xtx::TextReader;
use crate::{Error, GameDir, Result};

/// File names exactly as the code asks for them (`.txt`; the loader falls back to the encrypted `.xtx`).
pub mod files {
    pub const CONSTANTS: &str = "Data\\Constants.txt";
    pub const ECONOMICS: &str = "Data\\economics.txt";
    pub const RUNNING_COSTS: &str = "Data\\RunningCosts.txt";
    pub const INCOME_GROUPS: &str = "Data\\Income Groups.txt";
    pub const EMPTY_LAND_COST: &str = "Data\\Empty Land Cost.txt";
    pub const MARKET_SHARE: &str = "Data\\Market Share.txt";
    pub const LAND_VALUE_REDUCTIONS: &str = "Data\\Land Value Reductions.txt";
    pub const ILLEGAL_ECONOMICS: &str = "Data\\illegal economics.txt";
    pub const ILLEGAL_PROFIT: &str = "Data\\illegal profit.txt";
    pub const LAST_WEEK_REPORT: &str = "Data\\LastWeekReport.txt";
    pub const CART: &str = "Data\\CART.txt";
    pub const BUSINESS_SUSPICION: &str = "Data\\Business Suspicion.txt";
    pub const CRIME: &str = "Data\\crime.txt";
    pub const ACTIONS: &str = "graphics\\actions.txt";
    pub const HOODS: &str = "data\\Hoods.txt";
    pub const CHARACTER_GENERATION: &str = "data\\Character Generation.txt";
    pub const HIT_TABLE: &str = "Data\\Hit Table.txt";
    pub const DAMAGE_TABLE: &str = "Data\\Damage Table.txt";
    pub const DEFAULT_HST: &str = "Data\\DefaultHST.txt";
    /// The log / week-report message texts (loader of `MessageLog_add`'s makers). Read by the simulation for the
    /// message it shows; the exe never loads the file itself, so it is not part of the original's table set.
    pub const REPORT_MESSAGES: &str = "Data\\ReportMessages.txt";
    pub const SCENARIO: &str = "Data\\Scenario.txt";
    pub const SCENARIO_MULTIPLAYER: &str = "Data\\ScenarioMultiplayer.txt";
    pub const TUTORIAL: &str = "Data\\Tutorial.txt";
}

/// Table families a selected pack may supply as `tables/<ID>.txt` (docs/status/stage5-step1.md, stage5-step2.md and
/// stage5-step3.md and stage5-step4.md); every other family still comes from the install.
pub mod pack_families {
    pub const HIT_TABLE: &str = "HIT_TABLE";
    pub const DAMAGE_TABLE: &str = "DAMAGE_TABLE";
    pub const BUSINESS_SUSPICION: &str = "BUSINESS_SUSPICION";
    pub const INCOME_GROUPS: &str = "INCOME_GROUPS";
    pub const CART: &str = "CART";
    pub const CHARACTER_GENERATION: &str = "CHARACTER_GENERATION";
    pub const HOODS: &str = "HOODS";
    pub const ILLEGAL_ECONOMICS: &str = "ILLEGAL_ECONOMICS";
    pub const ILLEGAL_PROFIT: &str = "ILLEGAL_PROFIT";
    pub const CRIME: &str = "CRIME";
    pub const MARKET_SHARE: &str = "MARKET_SHARE";
    pub const LAND_VALUE_REDUCTIONS: &str = "LAND_VALUE_REDUCTIONS";
    /// Routed in step 7 (docs/status/stage5-step7.md), after the playtest passed with the reworked `CRIME`.
    pub const CONSTANTS: &str = "CONSTANTS";
    /// Routed in step 8 (docs/status/stage5-step8.md), after the playtest passed with the three together.
    pub const ECONOMICS: &str = "ECONOMICS";
    pub const RUNNING_COSTS: &str = "RUNNING_COSTS";
    pub const EMPTY_LAND_COST: &str = "EMPTY_LAND_COST";
    /// Routed in step 9 (docs/status/stage5-step9.md): wording and structure only, no balance in them.
    pub const LAST_WEEK_REPORT: &str = "LAST_WEEK_REPORT";
    pub const REPORT_MESSAGES: &str = "REPORT_MESSAGES";
    pub const DEFAULT_HST: &str = "DEFAULT_HST";
    /// Routed in step 10 (docs/status/stage5-step10.md): the animation of each action, with the people animations of
    /// the pack's actor description.
    pub const ACTIONS: &str = "ACTIONS";
    /// Routed in step 11 (docs/status/stage5-step11.md): the menu lists (structure and wording only).
    pub const SCENARIO: &str = "SCENARIO";
    pub const SCENARIO_MULTIPLAYER: &str = "SCENARIO_MULTIPLAYER";
    pub const TUTORIAL: &str = "TUTORIAL";
    /// All routed table families, in the order `Tables::pack_families` lists them. Independent mode requires each
    /// (and the name pools and street name lists, `names::PACK_FILE` and `streets::PACK_FILE`, which are not tables).
    pub const ROUTED: &[&str] =
        &[HIT_TABLE, DAMAGE_TABLE, BUSINESS_SUSPICION, INCOME_GROUPS, CART, CHARACTER_GENERATION, HOODS, ILLEGAL_ECONOMICS, ILLEGAL_PROFIT, CRIME, MARKET_SHARE, LAND_VALUE_REDUCTIONS, CONSTANTS, ECONOMICS, RUNNING_COSTS, EMPTY_LAND_COST, LAST_WEEK_REPORT, REPORT_MESSAGES, DEFAULT_HST, ACTIONS, SCENARIO, SCENARIO_MULTIPLAYER, TUTORIAL];
}

/// Strict validation of a pack-supplied family's text (the limits are in each `parse_pack*`).
fn validate_pack_family(id: &str, bytes: &[u8]) -> Result<()> {
    match id {
        pack_families::HIT_TABLE => combat::WeaponTable::parse_pack_hit(bytes).map(drop),
        pack_families::DAMAGE_TABLE => combat::WeaponTable::parse_pack_damage(bytes).map(drop),
        pack_families::BUSINESS_SUSPICION => crime::BusinessSuspicion::parse_pack(bytes).map(drop),
        pack_families::INCOME_GROUPS => economics::LandValueTable::parse_pack_income(bytes).map(drop),
        pack_families::CART => combat::Cart::parse_pack(bytes).map(drop),
        pack_families::CHARACTER_GENERATION => hoods::CharacterGeneration::parse_pack(bytes).map(drop),
        pack_families::HOODS => hoods::Hood::parse_pack_all(bytes).map(drop),
        pack_families::ILLEGAL_ECONOMICS => economics::IllegalBusiness::parse_pack_all(bytes).map(drop),
        pack_families::ILLEGAL_PROFIT => economics::IllegalProfit::parse_pack(bytes).map(drop),
        pack_families::CRIME => crime::CrimeType::parse_pack_all(bytes).map(drop),
        pack_families::CONSTANTS => Constants::parse_pack(bytes).map(drop),
        pack_families::ECONOMICS => economics::Economics::parse_pack(bytes).map(drop),
        pack_families::RUNNING_COSTS => economics::LandValueTable::parse_pack_cost(bytes, "running costs", None).map(drop),
        pack_families::EMPTY_LAND_COST => economics::LandValueTable::parse_pack_cost(bytes, "empty_land_cost", Some(1)).map(drop),
        pack_families::LAST_WEEK_REPORT => text::LastWeekReport::parse_pack(bytes).map(drop),
        pack_families::REPORT_MESSAGES => text::ReportMessages::parse_pack(bytes).map(drop),
        pack_families::DEFAULT_HST => text::HallOfFameEntry::parse_pack_all(bytes).map(drop),
        pack_families::ACTIONS => combat::Actions::parse_pack(bytes).map(drop),
        pack_families::SCENARIO | pack_families::SCENARIO_MULTIPLAYER | pack_families::TUTORIAL => text::MenuEntry::parse_pack_all(bytes).map(drop),
        pack_families::MARKET_SHARE => economics::MarketShare::parse_pack(bytes).map(drop),
        pack_families::LAND_VALUE_REDUCTIONS => economics::LandValueReductions::parse_pack(bytes).map(drop),
        _ => Err(Error::Invalid(format!("table family {id} cannot come from a pack yet"))),
    }
}

/// A routed family's text and where it came from: `(bytes, from_pack)`. A selected pack that has
/// `tables/<id>.txt` supplies it, in mixed, pack-only and independent mode alike, and an invalid file is an error
/// naming the family: the install is never a quiet fallback for a family the pack supplies. Without the file the
/// install table `install_name` is read as before, except in independent mode, where the missing file is an
/// error. The pack route is non-exact (an invented table changes the game and the RNG use).
pub fn family_text(dir: &GameDir, id: &str, install_name: &str) -> Result<(Vec<u8>, bool)> {
    match dir.pack_table(id)? {
        Some(bytes) => {
            validate_pack_family(id, &bytes).map_err(|e| Error::Invalid(format!("pack table {id} (tables/{id}.txt): {e}")))?;
            Ok((bytes, true))
        }
        None if dir.is_independent() => {
            Err(Error::Invalid(format!("independent mode: table family {id} is required from the pack and tables/{id}.txt is missing")))
        }
        None => Ok((load(dir, install_name)?, false)),
    }
}

/// The hit table's text and where it came from (see [`family_text`]).
pub fn hit_table_text(dir: &GameDir) -> Result<(Vec<u8>, bool)> {
    family_text(dir, pack_families::HIT_TABLE, files::HIT_TABLE)
}

/// Loads a table like the game (`TextFile::open`: `.txt`, else decrypted `.xtx`). Windows file names are not
/// case-sensitive and the code mixes `data\`/`Data\`, so when the exact name is missing each path component is
/// matched ignoring ASCII case (needed on case-sensitive file systems only).
pub fn load(dir: &GameDir, name: &str) -> Result<Vec<u8>> {
    match crate::xtx::load(dir, name) {
        Ok(d) => Ok(d),
        Err(e) => {
            let stem = &name[..name.len().saturating_sub(4)];
            for cand in [name.to_string(), format!("{stem}.xtx")] {
                if let Some(real) = find_ignoring_case(dir, &cand) {
                    let d = dir.read(&real)?;
                    let encrypted = real.to_ascii_lowercase().ends_with(".xtx");
                    return Ok(if encrypted { crate::xtx::decrypt(&d) } else { d });
                }
            }
            Err(e)
        }
    }
}

fn find_ignoring_case(dir: &GameDir, rel: &str) -> Option<String> {
    let mut path = dir.root.clone();
    let mut out = Vec::new();
    for part in rel.split(['/', '\\']) {
        let hit = std::fs::read_dir(&path)
            .ok()?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.eq_ignore_ascii_case(part))?;
        path.push(&hit);
        out.push(hit);
    }
    Some(out.join("\\"))
}

/// `read_byte` (0x701E00 / 0x701E20): `read_int`, low 8 bits stored.
pub(crate) fn u8_(r: &mut TextReader) -> Result<u8> {
    Ok(r.int()? as u8)
}

/// `read_short` (0x701DA0): `read_int`, low 16 bits stored.
pub(crate) fn i16_(r: &mut TextReader) -> Result<i16> {
    Ok(r.int()? as i16)
}

pub(crate) fn invalid<T>(msg: String) -> Result<T> {
    Err(Error::Invalid(msg))
}

/// Every table the game loads, parsed from the user's install.
#[derive(Debug, Clone)]
#[derive(canonical::Encode)]
#[canonical(no_decode)]
pub struct Tables {
    pub constants: Constants,
    pub economics: economics::Economics,
    pub running_costs: economics::LandValueTable,
    pub income_groups: economics::LandValueTable,
    pub empty_land_cost: economics::LandValueTable,
    pub market_share: economics::MarketShare,
    pub land_value_reductions: economics::LandValueReductions,
    pub illegal_economics: Vec<economics::IllegalBusiness>,
    pub illegal_profit: economics::IllegalProfit,
    pub last_week_report: text::LastWeekReport,
    pub cart: combat::Cart,
    pub business_suspicion: crime::BusinessSuspicion,
    pub crimes: Vec<crime::CrimeType>,
    pub actions: combat::Actions,
    pub hoods: Vec<hoods::Hood>,
    pub character_generation: hoods::CharacterGeneration,
    pub hit_table: combat::WeaponTable,
    pub damage_table: combat::WeaponTable,
    pub default_hall_of_fame: Vec<text::HallOfFameEntry>,
    /// The original's user-visible strings, read from `selected executable` (fallbacks when absent).
    pub exe: exe::ExeTexts,
    /// The log's message texts, in file order (comments skipped): index 0 is the first string of
    /// `Data\ReportMessages.xtx`. The simulation picks the one it shows.
    pub report_messages: text::ReportMessages,
    pub scenarios: Vec<text::MenuEntry>,
    pub multiplayer_scenarios: Vec<text::MenuEntry>,
    pub tutorials: Vec<text::MenuEntry>,
    /// Families taken from the selected pack instead of the install (`pack_families` ids); empty for an
    /// install-only start. A non-empty list means a non-exact, mixed start.
    pub pack_families: Vec<&'static str>,
    /// Whether the name pools came from the pack (`names::PACK_FILE`), not the install: part of the same non-exact,
    /// mixed start as `pack_families`.
    pub names_from_pack: bool,
}

impl Tables {
    pub fn load(dir: &GameDir) -> Result<Tables> {
        use files::*;
        // independent mode: refuse before reading anything, naming what is missing or still the install's
        dir.check_independent()?;
        let f = |n: &str| load(dir, n);
        let mut pack_families = Vec::new();
        let mut routed = |id: &'static str, install: &str| -> Result<Vec<u8>> {
            let (text, from_pack) = family_text(dir, id, install)?;
            if from_pack {
                pack_families.push(id);
            }
            Ok(text)
        };
        let hit_text = routed(pack_families::HIT_TABLE, HIT_TABLE)?;
        let damage_text = routed(pack_families::DAMAGE_TABLE, DAMAGE_TABLE)?;
        let suspicion_text = routed(pack_families::BUSINESS_SUSPICION, BUSINESS_SUSPICION)?;
        let income_text = routed(pack_families::INCOME_GROUPS, INCOME_GROUPS)?;
        let cart_text = routed(pack_families::CART, CART)?;
        let cg_text = routed(pack_families::CHARACTER_GENERATION, CHARACTER_GENERATION)?;
        let hoods_text = routed(pack_families::HOODS, HOODS)?;
        let illegal_text = routed(pack_families::ILLEGAL_ECONOMICS, ILLEGAL_ECONOMICS)?;
        let illegal_profit_text = routed(pack_families::ILLEGAL_PROFIT, ILLEGAL_PROFIT)?;
        let crime_text = routed(pack_families::CRIME, CRIME)?;
        let market_text = routed(pack_families::MARKET_SHARE, MARKET_SHARE)?;
        let reductions_text = routed(pack_families::LAND_VALUE_REDUCTIONS, LAND_VALUE_REDUCTIONS)?;
        let constants_text = routed(pack_families::CONSTANTS, CONSTANTS)?;
        let economics_text = routed(pack_families::ECONOMICS, ECONOMICS)?;
        let running_text = routed(pack_families::RUNNING_COSTS, RUNNING_COSTS)?;
        let empty_land_text = routed(pack_families::EMPTY_LAND_COST, EMPTY_LAND_COST)?;
        let report_text = routed(pack_families::LAST_WEEK_REPORT, LAST_WEEK_REPORT)?;
        let messages_text = routed(pack_families::REPORT_MESSAGES, REPORT_MESSAGES)?;
        let hst_text = routed(pack_families::DEFAULT_HST, DEFAULT_HST)?;
        // the pack's action table numbers the animations of the pack's own actor description: it applies only where
        // that description drives the simulation (independent mode, or a strict pack that says so); otherwise the
        // install's animations stay and so does the install's table
        let own_animations = dir.simulation_actor_description()?.is_some();
        if dir.is_independent() && !own_animations {
            return Err(Error::Invalid("independent mode: ACTIONS numbers the pack's own people animations and the pack has no actor description (actors.json)".into()));
        }
        // the menu lists name the pack's own scenario files, so only an independent start takes them; a mixed start
        // keeps the install's lists (and its scenarios) next to the pack's other tables
        let (scenario_text, multiplayer_text, tutorial_text) = if dir.is_independent() {
            (routed(pack_families::SCENARIO, SCENARIO)?, routed(pack_families::SCENARIO_MULTIPLAYER, SCENARIO_MULTIPLAYER)?, routed(pack_families::TUTORIAL, TUTORIAL)?)
        } else {
            (f(SCENARIO)?, f(SCENARIO_MULTIPLAYER)?, f(TUTORIAL)?)
        };
        let actions_text = if own_animations { routed(pack_families::ACTIONS, ACTIONS)? } else { f(ACTIONS)? };
        let from_pack = |id: &str| pack_families.contains(&id);
        let (hit_pack, damage_pack, suspicion_pack, income_pack, hoods_pack, illegal_pack) = (
            from_pack(pack_families::HIT_TABLE),
            from_pack(pack_families::DAMAGE_TABLE),
            from_pack(pack_families::BUSINESS_SUSPICION),
            from_pack(pack_families::INCOME_GROUPS),
            from_pack(pack_families::HOODS),
            from_pack(pack_families::ILLEGAL_ECONOMICS) || from_pack(pack_families::ILLEGAL_PROFIT),
        );
        let t = Tables {
            constants: Constants::parse(&constants_text)?,
            economics: economics::Economics::parse(&economics_text)?,
            running_costs: economics::LandValueTable::parse(&running_text)?,
            income_groups: economics::LandValueTable::parse(&income_text)?,
            empty_land_cost: economics::LandValueTable::parse(&empty_land_text)?,
            market_share: economics::MarketShare::parse(&market_text)?,
            land_value_reductions: economics::LandValueReductions::parse(&reductions_text)?,
            illegal_economics: economics::IllegalBusiness::parse_all(&illegal_text)?,
            illegal_profit: economics::IllegalProfit::parse(&illegal_profit_text)?,
            last_week_report: text::LastWeekReport::parse(&report_text)?,
            cart: combat::Cart::parse(&cart_text)?,
            business_suspicion: crime::BusinessSuspicion::parse(&suspicion_text)?,
            crimes: crime::CrimeType::parse_all(&crime_text)?,
            actions: combat::Actions::parse(&actions_text)?,
            hoods: hoods::Hood::parse_all(&hoods_text)?,
            character_generation: hoods::CharacterGeneration::for_game(
                &cg_text,
                !from_pack(pack_families::CHARACTER_GENERATION) && !dir.exists(CHARACTER_GENERATION),
            )?,
            hit_table: combat::WeaponTable::parse(&hit_text)?,
            damage_table: combat::WeaponTable::parse_damage(&damage_text)?,
            default_hall_of_fame: text::HallOfFameEntry::parse_all(&hst_text)?,
            exe: exe::ExeTexts::try_load(dir)?,
            report_messages: text::ReportMessages::parse(&messages_text)?,
            scenarios: text::MenuEntry::parse_all(&scenario_text)?,
            multiplayer_scenarios: text::MenuEntry::parse_all(&multiplayer_text)?,
            tutorials: text::MenuEntry::parse_all(&tutorial_text)?,
            pack_families: Vec::new(),
            names_from_pack: false,
        };
        let opt = |id: &str| pack_families.contains(&id);
        let eco_pack = opt(pack_families::ECONOMICS) || opt(pack_families::RUNNING_COSTS);
        t.cross_check_pack(hit_pack, damage_pack, suspicion_pack, income_pack, illegal_pack || opt(pack_families::RUNNING_COSTS), eco_pack)?;
        let names_from_pack = if hoods_pack {
            // the predefined hoods name people by index: every index must exist in the name pools in use
            let (names, from_pack) = crate::names::load(dir)?;
            hoods::Hood::check_names(&t.hoods, &names).map_err(|e| Error::Invalid(format!("pack tables (HOODS with the name pools): {e}")))?;
            from_pack
        } else {
            dir.pack_has(crate::names::PACK_FILE)
        };
        Ok(Tables { pack_families, names_from_pack, ..t })
    }

    /// Cross-references between the families that came from the pack and the rest of the tables.
    fn cross_check_pack(&self, hit: bool, damage: bool, suspicion: bool, income: bool, illegal: bool, economics: bool) -> Result<()> {
        let wrap = |what: &str, e: Error| Error::Invalid(format!("pack tables ({what}): {e}"));
        if hit && damage {
            combat::WeaponTable::cross_check_pack(&self.hit_table, &self.damage_table).map_err(|e| wrap("HIT_TABLE with DAMAGE_TABLE", e))?;
        }
        if income {
            self.income_groups.cross_check_income(&self.economics).map_err(|e| wrap("INCOME_GROUPS with the economics table", e))?;
        }
        if illegal {
            // the groups of the illegal businesses index the income, running-cost and illegal profit tables in use
            economics::IllegalBusiness::cross_check_pack(&self.illegal_economics, self.income_groups.columns, self.running_costs.columns, self.illegal_profit.cols)
                .map_err(|e| wrap("ILLEGAL_ECONOMICS and ILLEGAL_PROFIT with the income groups and running costs tables", e))?;
        }
        if economics {
            // the legal records' groups index the income and running-cost tables in use, and the suspicion table has their rows
            self.economics
                .cross_check_pack(self.income_groups.columns, self.running_costs.columns, self.business_suspicion.rows.len())
                .map_err(|e| wrap("ECONOMICS with the income, running costs and business suspicion tables", e))?;
        }
        if suspicion && self.illegal_economics.len() > crime::BusinessSuspicion::COLS {
            return Err(wrap(
                "BUSINESS_SUSPICION with the illegal economics table",
                Error::Invalid(format!("{} illegal business types but only {} columns", self.illegal_economics.len(), crime::BusinessSuspicion::COLS)),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic 9-row hit table whose every cell is `v`.
    fn flat_hit_table(v: i32) -> String {
        "9\n".to_string() + &format!("2\n{v} {v}\n").repeat(9)
    }

    fn temp(label: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("opengoc-hit-pack-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Data")).unwrap();
        std::fs::create_dir_all(root.join("pack/tables")).unwrap();
        std::fs::write(root.join("Data/Hit Table.txt"), flat_hit_table(7)).unwrap();
        let pack = root.join("pack");
        (root, pack)
    }

    /// Sentinel: the pack's table (every cell 55) is the one `Tables` would parse; the install's (every cell 7) is not.
    #[test]
    fn pack_hit_table_is_selected_and_never_silently_replaced() {
        let (root, pack) = temp("select");
        let install = GameDir::new(&root);
        // no pack: the install table, as before
        let (text, from_pack) = hit_table_text(&install).unwrap();
        assert!(!from_pack);
        assert_eq!(combat::WeaponTable::parse(&text).unwrap().rows[0], vec![7, 7]);
        // a pack without the file: still the install
        for packonly in [false, true] {
            let (text, from_pack) = hit_table_text(&install.clone().with_pack(&pack, packonly)).unwrap();
            assert!(!from_pack);
            assert_eq!(combat::WeaponTable::parse(&text).unwrap().rows[0], vec![7, 7]);
        }
        // a pack with the file: the pack's table, in both modes (file name matched without case)
        std::fs::write(pack.join("tables/HIT_TABLE.txt"), flat_hit_table(55)).unwrap();
        for packonly in [false, true] {
            let (text, from_pack) = hit_table_text(&install.clone().with_pack(&pack, packonly)).unwrap();
            assert!(from_pack);
            let t = combat::WeaponTable::parse(&text).unwrap();
            assert_eq!((t.rows.len(), t.rows[8].clone()), (9, vec![55, 55]));
        }
        // an invalid pack file is an error naming the family, not a fall back to the (valid) install table
        std::fs::write(pack.join("tables/HIT_TABLE.txt"), flat_hit_table(101)).unwrap();
        let e = hit_table_text(&install.clone().with_pack(&pack, false)).unwrap_err().to_string();
        assert!(e.contains("pack table HIT_TABLE") && e.contains("row 0 cell 0 is 101"), "{e}");
        std::fs::write(pack.join("tables/HIT_TABLE.txt"), b"").unwrap();
        assert!(hit_table_text(&install.clone().with_pack(&pack, true)).is_err());
        // an unreadable pack entry (a folder where the file should be) is an error too
        std::fs::remove_file(pack.join("tables/HIT_TABLE.txt")).unwrap();
        std::fs::create_dir(pack.join("tables/HIT_TABLE.txt")).unwrap();
        assert!(hit_table_text(&install.with_pack(&pack, false)).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Valid synthetic text for each routed family, each with a sentinel in a different place.
    fn valid_text(id: &str, v: i32) -> String {
        match id {
            pack_families::HIT_TABLE => flat_hit_table(v),
            pack_families::DAMAGE_TABLE => "8\n".to_string() + &format!("8\n{}\n", vec![v.to_string(); 8].join(" ")).repeat(8),
            pack_families::BUSINESS_SUSPICION => (0..150).map(|_| vec![(v % 3).to_string(); 15].join(" ") + "\n").collect(),
            // 16 attack types, each four lists of one result (id 7, damage `v % 5` in the hit lists)
            pack_families::CART => {
                let one = |hit: bool| format!("1\n7 0 0 0 {}\n", if hit { v % 5 } else { 0 });
                "16\n".to_string() + &(0..16).map(|t| format!("{t}\n{}{}{}{}", one(false), one(true), one(false), one(true))).collect::<String>()
            }
            // 17 types: weight v, intelligence min 10 range v, ten skill rows min 1 range v
            pack_families::CHARACTER_GENERATION => {
                "17\n".to_string() + &(0..17).map(|_| format!("{v} 10 {v}\n{}", format!("1 {v}\n").repeat(10))).collect::<String>()
            }
            // 2 hoods: group 0, indices 1, 2 and nickname `v`
            pack_families::HOODS => "2\n".to_string() + &format!("0 100 {} 0 1 2 {v} 4 1 2 0 3\n", ["20"; 10].join(" ")).repeat(2),
            // 15 records of income group v % 5, one capacity group (0), building reference 0, set-up cost 100 * v
            pack_families::ILLEGAL_ECONOMICS => {
                (0..15).map(|i| format!("Venture {i}\n{} 0 0 20 90 3 1 2 4 5 1 1 0\n{}\n1 8 1 0 0 0 1\na\nThe\nAt the\nOf the\nOn the\n", v % 5, 100 * v)).collect()
            }
            // 2 rows by 3 columns, every cell 10 * v
            pack_families::ILLEGAL_PROFIT => format!("2 3\n{}", format!("{0} {0} {0}\n", 10 * v).repeat(2)),
            // 138 numbers: attitude ranges 32 and bases 64, 100 + v civilians, the lower limit (at least 1) elsewhere
            pack_families::CONSTANTS => constants::GLOBALS
                .iter()
                .map(|(n, _)| {
                    let (lo, hi) = Constants::pack_limit(n);
                    let x = if *n == "civilians" { 100 + v } else if n.ends_with("_range") { 32 } else if n.ends_with("_base") && hi == 255 { 64 } else { lo.max(1).min(hi) };
                    format!("{x}\n")
                })
                .collect(),
            // the engine's shape (117, 33, 1, 1, 1, 3, 14, 1 records), every record set-up cost 100 * v
            pack_families::ECONOMICS => {
                let counts = [117, 33, 1, 1, 1, 3, 14, 1];
                let mut out = format!("171\n8\n");
                for (g, n) in counts.iter().enumerate() {
                    out += &format!("{n} {g}\n");
                    for k in 0..*n {
                        out += &format!("Trade {g} {k}\n3 100 70 130 0\n2 10 130 2 50 5\n0 0 0 0 1 0 1 5 20 3\n{}\n0 0 0 0 0 0 0\n0 0 0 0 0\n0 0\nA\nThe\nAt the\nOf the\nOn the\n", 100 * v);
                    }
                }
                out
            }
            // 2 columns, every cell 7 * v; 1 column, every cell 50 * v
            pack_families::RUNNING_COSTS => "2\n".to_string() + &format!("{0} {0}\n", 7 * v).repeat(16),
            pack_families::EMPTY_LAND_COST => "1\n".to_string() + &format!("{}\n", 50 * v).repeat(16),
            // 13 report lines (the name lines with one `%s`), 65 messages, 11 ranking entries, each with `v` in it
            pack_families::LAST_WEEK_REPORT => (0..13).map(|i| if [5, 6, 7, 11].contains(&i) { format!("Report {v} line {i} %s\n") } else { format!("Report {v} line {i}\n") }).collect(),
            pack_families::REPORT_MESSAGES => (0..65).map(|i| format!("Message {v} line {i}\n")).collect(),
            pack_families::DEFAULT_HST => "11\n".to_string() + &(0..11).map(|i| format!("Ann\nBell\nBig Fox\n{} 100 50 9000 30 1 2 10 1 2 0 3\n", 1000 * v - i)).collect::<String>(),
            // 13 rows of 51 animation numbers, the identity shifted by v
            pack_families::ACTIONS => (0..13).map(|_| (0..51).map(|c| (c + v as usize).to_string()).collect::<Vec<_>>().join(" ") + "\n").collect(),
            // one entry whose title carries `v`, a one-line description, a file; or no entries
            pack_families::SCENARIO | pack_families::SCENARIO_MULTIPLAYER | pack_families::TUTORIAL => format!("1\nTitle {v}\n[Line {v}.]\nFile{v}.dat\n"),
            // 3 entries, factor 10 * v + k; 5 reductions of v
            pack_families::MARKET_SHARE => "3\n".to_string() + &(0..3).map(|k| format!("{} {}\n", k + 1, 10 * v + k)).collect::<String>(),
            pack_families::LAND_VALUE_REDUCTIONS => format!("{v} {v} {v} {v} {v}\n"),
            // 61 records, order time 100 * v, manpower v, max manpower v + 1
            pack_families::CRIME => (0..61).map(|i| format!("{} {v} {}  1 2 3 4 5 6\nOrder {i}\n0\n", 100 * v, v + 1)).collect(),
            _ => "2\n".to_string() + &format!("{v} {v}\n").repeat(16),
        }
    }

    #[test]
    fn every_routed_family_is_selected_from_the_pack_and_validated() {
        let (root, pack) = temp("families");
        // install-side files so the fallback is distinguishable
        std::fs::write(root.join("Data/Damage Table.txt"), valid_text(pack_families::DAMAGE_TABLE, 1)).unwrap();
        std::fs::write(root.join("Data/Business Suspicion.txt"), valid_text(pack_families::BUSINESS_SUSPICION, 0)).unwrap();
        std::fs::write(root.join("Data/Income Groups.txt"), valid_text(pack_families::INCOME_GROUPS, 3)).unwrap();
        let install = GameDir::new(&root);
        for id in [pack_families::CART, pack_families::CHARACTER_GENERATION, pack_families::HOODS] {
            let name = id.replace('_', " ");
            std::fs::write(root.join(format!("Data/{name}.txt")), valid_text(id, 1)).unwrap();
        }
        std::fs::create_dir_all(root.join("graphics")).unwrap();
        for (id, install_name) in [(pack_families::ACTIONS, files::ACTIONS), (pack_families::SCENARIO, files::SCENARIO), (pack_families::SCENARIO_MULTIPLAYER, files::SCENARIO_MULTIPLAYER), (pack_families::TUTORIAL, files::TUTORIAL), (pack_families::ILLEGAL_ECONOMICS, files::ILLEGAL_ECONOMICS), (pack_families::ILLEGAL_PROFIT, files::ILLEGAL_PROFIT), (pack_families::CRIME, files::CRIME), (pack_families::MARKET_SHARE, files::MARKET_SHARE), (pack_families::LAND_VALUE_REDUCTIONS, files::LAND_VALUE_REDUCTIONS), (pack_families::CONSTANTS, files::CONSTANTS), (pack_families::ECONOMICS, files::ECONOMICS), (pack_families::RUNNING_COSTS, files::RUNNING_COSTS), (pack_families::EMPTY_LAND_COST, files::EMPTY_LAND_COST), (pack_families::LAST_WEEK_REPORT, files::LAST_WEEK_REPORT), (pack_families::REPORT_MESSAGES, files::REPORT_MESSAGES), (pack_families::DEFAULT_HST, files::DEFAULT_HST)] {
            std::fs::write(root.join(install_name.replace('\\', "/")), valid_text(id, 1)).unwrap();
        }
        let names = [
            (pack_families::HIT_TABLE, files::HIT_TABLE),
            (pack_families::DAMAGE_TABLE, files::DAMAGE_TABLE),
            (pack_families::BUSINESS_SUSPICION, files::BUSINESS_SUSPICION),
            (pack_families::INCOME_GROUPS, files::INCOME_GROUPS),
            (pack_families::CART, "Data\\CART.txt"),
            (pack_families::CHARACTER_GENERATION, "Data\\Character Generation.txt"),
            (pack_families::HOODS, "Data\\Hoods.txt"),
            (pack_families::ILLEGAL_ECONOMICS, files::ILLEGAL_ECONOMICS),
            (pack_families::ILLEGAL_PROFIT, files::ILLEGAL_PROFIT),
            (pack_families::CRIME, files::CRIME),
            (pack_families::MARKET_SHARE, files::MARKET_SHARE),
            (pack_families::LAND_VALUE_REDUCTIONS, files::LAND_VALUE_REDUCTIONS),
            (pack_families::CONSTANTS, files::CONSTANTS),
            (pack_families::ECONOMICS, files::ECONOMICS),
            (pack_families::RUNNING_COSTS, files::RUNNING_COSTS),
            (pack_families::EMPTY_LAND_COST, files::EMPTY_LAND_COST),
            (pack_families::LAST_WEEK_REPORT, files::LAST_WEEK_REPORT),
            (pack_families::REPORT_MESSAGES, files::REPORT_MESSAGES),
            (pack_families::DEFAULT_HST, files::DEFAULT_HST),
            (pack_families::ACTIONS, files::ACTIONS),
            (pack_families::SCENARIO, files::SCENARIO),
            (pack_families::SCENARIO_MULTIPLAYER, files::SCENARIO_MULTIPLAYER),
            (pack_families::TUTORIAL, files::TUTORIAL),
        ];
        assert_eq!(names.map(|n| n.0), *pack_families::ROUTED);
        for (id, install_name) in names {
            let mixed = install.clone().with_pack(&pack, false);
            assert!(!family_text(&mixed, id, install_name).unwrap().1, "{id} without a pack file");
            std::fs::write(pack.join(format!("tables/{id}.txt")), valid_text(id, 2)).unwrap();
            let (text, from_pack) = family_text(&mixed, id, install_name).unwrap();
            assert!(from_pack && text == valid_text(id, 2).as_bytes(), "{id}");
            // an invalid file is an error naming the family, never the install's table
            std::fs::write(pack.join(format!("tables/{id}.txt")), "9999\n").unwrap();
            let e = family_text(&mixed, id, install_name).unwrap_err().to_string();
            assert!(e.contains(&format!("pack table {id} (tables/{id}.txt)")), "{e}");
            std::fs::write(pack.join(format!("tables/{id}.txt")), valid_text(id, 2)).unwrap();
        }
        // independent mode: a missing family is an error naming it, even though the install has the file
        let strict = install.with_pack(&pack, false).with_independent(vec!["*".into()]);
        for id in pack_families::ROUTED {
            assert!(family_text(&strict, id, "Data\\Hit Table.txt").is_ok());
        }
        std::fs::remove_file(pack.join("tables/DAMAGE_TABLE.txt")).unwrap();
        let e = family_text(&strict, pack_families::DAMAGE_TABLE, files::DAMAGE_TABLE).unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("DAMAGE_TABLE") && e.contains("missing"), "{e}");
        let e = Tables::load(&strict).err().expect("must fail").to_string();
        assert!(e.contains("independent mode") && e.contains("required from the pack but missing: DAMAGE_TABLE"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The generator (`tools/make_data_pack.py`) and the loader's validators must agree: every file the generator
    /// writes passes the strict parse and the hit/damage cross-check. Skipped when no Python can be started.
    #[test]
    fn generated_pack_passes_the_loader_validation() {
        let tool = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/make_data_pack.py");
        let out = std::env::temp_dir().join(format!("opengoc-gen-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let ran = ["python", "python3", "py"].iter().any(|py| {
            std::process::Command::new(py).arg(&tool).arg(&out).output().is_ok_and(|o| o.status.success())
        });
        if !ran {
            eprintln!("skipped: missing input: a Python interpreter");
            return;
        }
        let g = GameDir::new(&out).with_pack(&out, false);
        let k = Constants::parse_pack(&g.pack_table("CONSTANTS").unwrap().unwrap()).unwrap();
        assert_eq!((k.civilians, k.judges, k.attorneys), (1500, 4, 4));
        for id in pack_families::ROUTED {
            let bytes = g.pack_table(id).unwrap().unwrap_or_else(|| panic!("{id} not written"));
            validate_pack_family(id, &bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        // the portrait tables, the location set and the marker scripts the generator writes
        let heads = crate::heads::parse_pack(&g.pack_file(crate::heads::PACK_FILE).unwrap().expect("heads not written")).unwrap();
        let (men, women): (usize, usize) = heads.parts.iter().fold((0, 0), |a, p| (a.0 + p.0.len(), a.1 + p.1.len()));
        assert_eq!((heads.faces.len(), heads.parts.len(), men > 0 && women > 0), (62, 15, true));
        let places = crate::locations::parse_pack_locations(&g.pack_file(crate::locations::PACK_LOCATIONS).unwrap().expect("locations not written")).unwrap();
        assert_eq!((places.locations.len(), places.records.len(), places.table.len()), (551, 308, 14));
        let markers = crate::locations::parse_pack_damage(&g.pack_file(crate::locations::PACK_DAMAGE).unwrap().expect("damage not written")).unwrap();
        assert_eq!((markers.scripts.len(), markers.bank_frames.clone()), (2, vec![16]));
        // the action table names animations the generated actor description has (written by the art generator, not here)
        let actions = combat::Actions::parse_pack(&g.pack_table("ACTIONS").unwrap().unwrap()).unwrap();
        assert_eq!(actions.rows[5][13], 13);
        // the menu lists: our single-player scenarios, no multiplayer scenarios or tutorials
        let menu = |id: &str| text::MenuEntry::parse_pack_all(&g.pack_table(id).unwrap().unwrap()).unwrap();
        let (scen, multi, tut) = (menu("SCENARIO"), menu("SCENARIO_MULTIPLAYER"), menu("TUTORIAL"));
        assert_eq!((scen.len(), scen[0].title.as_str(), scen[0].file.as_str(), multi.len(), tut.len()), (7, "Dockside Dues", "Harbour.dat", 0, 0));
        let data = g.pack_file(&format!("Scenarios/{}", scen[0].file)).unwrap().unwrap();
        let seed = crate::save::parse_template(&data).unwrap();
        assert_eq!(seed.raw, crate::save::write_chunks::chunks(&seed));
        assert!(crate::save::parse_template(&data[..data.len() - 1]).is_err());
        // the name pools and the hoods that name people by index
        let names = crate::names::parse_pack(&g.pack_file(crate::names::PACK_FILE).unwrap().expect("names not written")).unwrap();
        hoods::Hood::check_names(&hoods::Hood::parse_pack_all(&g.pack_table("HOODS").unwrap().unwrap()).unwrap(), &names).unwrap();
        let hit = combat::WeaponTable::parse_pack_hit(&g.pack_table("HIT_TABLE").unwrap().unwrap()).unwrap();
        let damage = combat::WeaponTable::parse_pack_damage(&g.pack_table("DAMAGE_TABLE").unwrap().unwrap()).unwrap();
        combat::WeaponTable::cross_check_pack(&hit, &damage).unwrap();
        // the illegal business records index the income, running-cost and illegal profit tables (the generator's
        // pack has 64 income columns and the rule assumes at least 8 running-cost columns)
        let illegal = economics::IllegalBusiness::parse_pack_all(&g.pack_table("ILLEGAL_ECONOMICS").unwrap().unwrap()).unwrap();
        let income = economics::LandValueTable::parse_pack_income(&g.pack_table("INCOME_GROUPS").unwrap().unwrap()).unwrap();
        let profit = economics::IllegalProfit::parse_pack(&g.pack_table("ILLEGAL_PROFIT").unwrap().unwrap()).unwrap();
        economics::IllegalBusiness::cross_check_pack(&illegal, income.columns, 8, profit.cols).unwrap();
        assert!(illegal.len() <= crime::BusinessSuspicion::COLS);
        // the economy block (step 8): a list of the engine's shape, consistent with the generated income, running-cost,
        // suspicion and illegal tables
        let eco = economics::Economics::parse_pack(&g.pack_table("ECONOMICS").unwrap().unwrap()).unwrap();
        let running = economics::LandValueTable::parse_pack_cost(&g.pack_table("RUNNING_COSTS").unwrap().unwrap(), "running costs", None).unwrap();
        let land = economics::LandValueTable::parse_pack_cost(&g.pack_table("EMPTY_LAND_COST").unwrap().unwrap(), "empty_land_cost", Some(1)).unwrap();
        eco.cross_check_pack(income.columns, running.columns, crime::BusinessSuspicion::ROWS).unwrap();
        economics::IllegalBusiness::cross_check_pack(&illegal, income.columns, running.columns, profit.cols).unwrap();
        assert_eq!((eco.total, running.columns, land.columns, eco.groups.iter().map(|g| g.count).collect::<Vec<_>>()), (171, 8, 1, vec![117, 33, 1, 1, 1, 3, 14, 1]));
        // the street lists are long enough for the largest supported city
        let (vertical, horizontal) = crate::streets::parse_pack(&g.pack_file(crate::streets::PACK_FILE).unwrap().expect("streets not written")).unwrap();
        assert!(vertical.len() >= 81 && horizontal.len() >= 65);
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn independent_mode_stops_a_load_before_it_reads_the_install() {
        let (root, pack) = temp("indep-load");
        let strict = GameDir::new(&root).with_pack(&pack, false).with_independent(vec![]);
        let e = Tables::load(&strict).err().expect("must fail").to_string();
        assert!(e.contains("independent mode") && e.contains("CONSTANTS") && e.contains("HIT_TABLE (tables/HIT_TABLE.txt)"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pack_table_ids_are_checked() {
        let (root, pack) = temp("ids");
        let g = GameDir::new(&root).with_pack(&pack, false);
        for bad in ["", "hit_table", "../X", "A B", "A.B", "A/B"] {
            assert!(g.pack_table(bad).is_err(), "{bad:?}");
        }
        assert_eq!(g.pack_table("NOT_THERE").unwrap(), None);
        assert_eq!(GameDir::new(&root).pack_table("HIT_TABLE").unwrap(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn all_tables_load() {
        let Some(g) = crate::test_game_dir() else { return };
        let t = Tables::load(&g).unwrap();
        assert_eq!(t.constants.civilians, 2000);
        assert_eq!(t.economics.businesses.len(), 171);
        assert_eq!(t.crimes.len(), 61);
        // The message texts (Data\ReportMessages.xtx): non-empty lines, comments skipped; the count is the file's
        // own (do not pin it here — a different install may carry a different set).
        assert!(!t.report_messages.lines.is_empty() && t.report_messages.lines.iter().all(|l| !l.trim().is_empty()));
    }

    /// Every parser must make the same reads as the original loader: same file offsets, same values, same
    /// count. Compared against the EmuCall logs in `re/extract/emu_*.tsv` (made with
    /// `tools\ghidra.ps1 EmuCall.java …`, see docs/formats/tables.md); skipped when they are not there.
    #[test]
    fn reads_match_emulator_logs() {
        let Some(g) = crate::test_game_dir() else { return };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/extract");
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        let mut checked = std::collections::BTreeSet::new();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let small = e.metadata().map(|m| m.len() < 4 << 20).unwrap_or(false); // skip big save-game logs
            if !name.starts_with("emu_") || !name.ends_with(".tsv") || name.ends_with(".allocs.tsv") || !small {
                continue;
            }
            // EmuCall writes UTF-8 (Java); our strings map bytes 1:1 to chars, which compares equal
            let text = String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned();
            let mut by_file: Vec<(String, Vec<Vec<&str>>)> = Vec::new();
            for line in text.lines().skip(1) {
                let row: Vec<&str> = line.split('\t').collect();
                if !matches!(row[0], "int" | "str" | "u8" | "i16") {
                    continue;
                }
                match by_file.iter_mut().find(|(f, _)| f == row[1]) {
                    Some((_, rows)) => rows.push(row),
                    None => by_file.push((row[1].to_string(), vec![row])),
                }
            }
            for (file, rows) in by_file {
                let data = load(&g, &file).unwrap();
                let key = file.to_ascii_lowercase();
                let parse = || -> Option<Result<()>> {
                    Some(match key.rsplit('\\').next().unwrap() {
                        "constants.txt" => Constants::parse(&data).map(drop),
                        "economics.txt" => economics::Economics::parse(&data).map(drop),
                        "runningcosts.txt" | "income groups.txt" | "empty land cost.txt" => {
                            economics::LandValueTable::parse(&data).map(drop)
                        }
                        "market share.txt" => economics::MarketShare::parse(&data).map(drop),
                        "land value reductions.txt" => economics::LandValueReductions::parse(&data).map(drop),
                        "illegal economics.txt" => economics::IllegalBusiness::parse_all(&data).map(drop),
                        "illegal profit.txt" => economics::IllegalProfit::parse(&data).map(drop),
                        "lastweekreport.txt" => text::LastWeekReport::parse(&data).map(drop),
                        "cart.txt" => combat::Cart::parse(&data).map(drop),
                        "business suspicion.txt" => crime::BusinessSuspicion::parse(&data).map(drop),
                        "crime.txt" => crime::CrimeType::parse_all(&data).map(drop),
                        "actions.txt" => combat::Actions::parse(&data).map(drop),
                        "hoods.txt" => hoods::Hood::parse_all(&data).map(drop),
                        "character generation.txt" => hoods::CharacterGeneration::parse(&data).map(drop),
                        "hit table.txt" | "damage table.txt" => combat::WeaponTable::parse(&data).map(drop),
                        "defaulthst.txt" => text::HallOfFameEntry::parse_all(&data).map(drop),
                        "scenario.txt" | "scenariomultiplayer.txt" | "tutorial.txt" => {
                            text::MenuEntry::parse_all(&data).map(drop)
                        }
                        _ => return None, // a text file that is not a rules table
                    })
                };
                let (res, reads) = crate::xtx::trace::record(parse);
                let Some(res) = res else { continue };
                res.unwrap();
                assert_eq!(reads.len(), rows.len(), "{name} {file}: number of reads");
                for (i, ((at, v), row)) in reads.iter().zip(&rows).enumerate() {
                    let want = row[8];
                    let got = match row[0] {
                        "u8" => (v.parse::<i32>().unwrap() as u8).to_string(),
                        "i16" => (v.parse::<i32>().unwrap() as i16).to_string(),
                        _ => v.clone(),
                    };
                    assert_eq!((*at, got.as_str()), (row[2].parse().unwrap(), want), "{name} {file}: read {i}");
                }
                checked.insert(key);
            }
        }
        eprintln!("checked against emulator logs: {checked:?}");
    }
}
