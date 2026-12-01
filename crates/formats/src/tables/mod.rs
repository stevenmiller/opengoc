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
    let mut path = dir.root().to_path_buf();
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
}

impl Tables {
    pub fn load(dir: &GameDir) -> Result<Tables> {
        use files::*;
        let f = |n: &str| load(dir, n);
        Ok(Tables {
            constants: Constants::parse(&f(CONSTANTS)?)?,
            economics: economics::Economics::parse(&f(ECONOMICS)?)?,
            running_costs: economics::LandValueTable::parse(&f(RUNNING_COSTS)?)?,
            income_groups: economics::LandValueTable::parse(&f(INCOME_GROUPS)?)?,
            empty_land_cost: economics::LandValueTable::parse(&f(EMPTY_LAND_COST)?)?,
            market_share: economics::MarketShare::parse(&f(MARKET_SHARE)?)?,
            land_value_reductions: economics::LandValueReductions::parse(&f(LAND_VALUE_REDUCTIONS)?)?,
            illegal_economics: economics::IllegalBusiness::parse_all(&f(ILLEGAL_ECONOMICS)?)?,
            illegal_profit: economics::IllegalProfit::parse(&f(ILLEGAL_PROFIT)?)?,
            last_week_report: text::LastWeekReport::parse(&f(LAST_WEEK_REPORT)?)?,
            cart: combat::Cart::parse(&f(CART)?)?,
            business_suspicion: crime::BusinessSuspicion::parse(&f(BUSINESS_SUSPICION)?)?,
            crimes: crime::CrimeType::parse_all(&f(CRIME)?)?,
            actions: combat::Actions::parse(&f(ACTIONS)?)?,
            hoods: hoods::Hood::parse_all(&f(HOODS)?)?,
            character_generation: hoods::CharacterGeneration::parse(&f(CHARACTER_GENERATION)?)?,
            hit_table: combat::WeaponTable::parse(&f(HIT_TABLE)?)?,
            damage_table: combat::WeaponTable::parse(&f(DAMAGE_TABLE)?)?,
            default_hall_of_fame: text::HallOfFameEntry::parse_all(&f(DEFAULT_HST)?)?,
            exe: exe::ExeTexts::load(dir),
            report_messages: text::ReportMessages::parse(&f(REPORT_MESSAGES)?)?,
            scenarios: text::MenuEntry::parse_all(&f(SCENARIO)?)?,
            multiplayer_scenarios: text::MenuEntry::parse_all(&f(SCENARIO_MULTIPLAYER)?)?,
            tutorials: text::MenuEntry::parse_all(&f(TUTORIAL)?)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
