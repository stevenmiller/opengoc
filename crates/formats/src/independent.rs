// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent mode (stage 5 step 2, docs/status/stage5-step2.md): the explicit setting that makes every
//! pack-supplied input required, with no install fallback, and fails clearly naming whatever is still read from
//! the install. Ids are the loader ids of docs/design/asset-stage5.md, not contents.
//!
//! The inventory is a list of ids, not a trace of reads: an input is "from the pack" when this crate routes it
//! (`tables::pack_families::ROUTED`, or the actor description) and the pack has the file. Everything else counts
//! as read from the install until a later step routes it. Presentation categories are covered separately: the
//! mode implies pack-only presentation reads, which already fail on a missing pack file.

use crate::{Error, GameDir, Result};

/// Every input a new game reads that the stage 5 design lists, by id. Table families use the
/// `formats::tables::files` constant names; the others use the design's names (scenario state files, location
/// and damage data, actor metadata, portrait metadata, names, street lists, executable text and records,
/// help and tooltips, tutorial slides, the volume curve, the ranking file and the UI layout records).
pub const INPUTS: &[&str] = &[
    "CONSTANTS", "ECONOMICS", "RUNNING_COSTS", "INCOME_GROUPS", "EMPTY_LAND_COST", "MARKET_SHARE",
    "LAND_VALUE_REDUCTIONS", "ILLEGAL_ECONOMICS", "ILLEGAL_PROFIT", "BUSINESS_SUSPICION", "CRIME", "CART",
    "ACTIONS", "HIT_TABLE", "DAMAGE_TABLE", "HOODS", "CHARACTER_GENERATION", "LAST_WEEK_REPORT",
    "REPORT_MESSAGES", "DEFAULT_HST", "SCENARIO", "SCENARIO_MULTIPLAYER", "TUTORIAL",
    "SCENARIO_STATE", "LOCATIONS", "DAMAGE_DAT", "ACTORS", "HEADS", "NAMES", "STREETS", "EXE_TEXT",
    "EXE_RULES", "HELP_TEXT", "TUTORIAL_SLIDES", "AUDIO_LOG", "HALL_OF_FAME", "UI_LAYOUT",
];

pub const BOOK_FILE: &str = "world/book.bin";

/// The non-table inputs this crate routes to a pack file that is required in independent mode: `(id, pack path)`.
pub const ROUTED_FILES: &[(&str, &str)] = &[
    ("EXE_RULES", crate::tables::exe::PACK_ENCOUNTERS),
    ("UI_LAYOUT", BOOK_FILE),
    ("EXE_TEXT", crate::tables::exe::PACK_WORDS),
    ("NAMES", crate::names::PACK_FILE),
    ("STREETS", crate::streets::PACK_FILE),
    ("HEADS", crate::heads::PACK_FILE),
    ("LOCATIONS", crate::locations::PACK_LOCATIONS),
    ("DAMAGE_DAT", crate::locations::PACK_DAMAGE),
];

/// The pack file an input is read from when the pack supplies it, if this crate routes the input at all.
pub fn pack_path(id: &str) -> Option<String> {
    if crate::tables::pack_families::ROUTED.contains(&id) {
        return Some(format!("tables/{id}.txt"));
    }
    ROUTED_FILES.iter().find(|(i, _)| *i == id).map(|(_, p)| p.to_string())
}

/// Every input independent mode requires from the pack: the routed table families, then [`ROUTED_FILES`].
pub fn required_ids() -> Vec<&'static str> {
    crate::tables::pack_families::ROUTED.iter().copied().chain(ROUTED_FILES.iter().map(|(i, _)| *i)).collect()
}

/// The city template is the first scenario. Every single-player entry
/// needs its own file, including when the install allowance is unrestricted.
fn scenario_files(g: &GameDir) -> Result<Vec<String>> {
    let bytes = g.pack_table(crate::tables::pack_families::SCENARIO)?.unwrap_or_default();
    let entries = crate::tables::text::MenuEntry::parse_pack_all(&bytes)?;
    if entries.is_empty() {
        return Err(Error::Invalid("empty pack scenario list".into()));
    }
    Ok(entries.into_iter().map(|e| format!("Scenarios/{}", e.file)).collect())
}

/// Whether the selected pack supplies input `id` (and this crate reads it from there).
pub fn supplied_by_pack(g: &GameDir, id: &str) -> bool {
    if let Some(path) = pack_path(id) {
        return g.pack_has(&path);
    }
    if id == "SCENARIO_STATE" {
        return scenario_files(g).is_ok_and(|paths| paths.iter().all(|p| g.pack_has(p)));
    }
    id == "ACTORS" && (g.pack_has("actors.json") || g.pack_has("actors.toml"))
}

/// Legacy allowance names remain valid, but independent readers never
/// consult installed help, slides, volume curves or score records.
const OPTIONAL: &[&str] = &["HELP_TEXT", "TUTORIAL_SLIDES", "AUDIO_LOG", "HALL_OF_FAME"];

/// Required inputs a start would still read from the install.
pub fn from_install(g: &GameDir) -> Vec<&'static str> {
    INPUTS.iter().copied().filter(|id| !OPTIONAL.contains(id) && !supplied_by_pack(g, id)).collect()
}

/// The check an independent-mode start runs before it reads anything. `Ok` outside independent mode.
/// Fails, naming ids, when
/// - a family this crate can route is missing from the pack (required, never allowed to fall back), or
/// - an input still read from the install is not in the allow list, or
/// - the allow list names an id that is not an input.
pub fn check(g: &GameDir) -> Result<()> {
    if !g.is_independent() {
        return Ok(());
    }
    let allow = g.independent_allow();
    let all = allow.iter().any(|a| a == "*");
    let mut problems = Vec::new();
    let unknown: Vec<&str> = allow.iter().map(String::as_str).filter(|a| *a != "*" && !INPUTS.contains(a)).collect();
    if !unknown.is_empty() {
        problems.push(format!("the install allow list names unknown inputs: {}", unknown.join(", ")));
    }
    let routed = required_ids();
    let missing: Vec<String> = routed
        .iter()
        .filter(|id| !supplied_by_pack(g, id))
        .map(|id| format!("{id} ({})", pack_path(id).unwrap_or_default()))
        .collect();
    if !missing.is_empty() {
        problems.push(format!("required from the pack but missing: {}", missing.join(", ")));
    }
    if g.pack_has("tables/SCENARIO.txt") {
        match scenario_files(g) {
            Ok(paths) => problems.extend(paths.into_iter().filter(|p| !g.pack_has(p)).map(|p| format!("missing SCENARIO_STATE ({p})"))),
            Err(e) => problems.push(format!("tables/SCENARIO.txt: {e}")),
        }
    }
    let unallowed: Vec<&str> = from_install(g)
        .into_iter()
        .filter(|id| !routed.contains(id) && !all && !allow.iter().any(|a| a == id))
        .collect();
    if !unallowed.is_empty() {
        problems.push(format!("still read from the install and not allowed: {}", unallowed.join(", ")));
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "independent mode: {}. Supply the missing pack files; an input that no pack can supply yet is accepted only by naming it in OPENGOC_ASSET_INSTALL_ALLOW (a mixed, non-independent start)",
        problems.join("; ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("opengoc-indep-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pack/tables")).unwrap();
        std::fs::create_dir_all(root.join("pack/world")).unwrap();
        (root.clone(), root.join("pack"))
    }

    fn install_only_ids() -> Vec<String> {
        INPUTS.iter().filter(|id| !required_ids().contains(id) && **id != "ACTORS").map(|s| s.to_string()).collect()
    }

    #[test]
    fn outside_independent_mode_nothing_is_checked() {
        let (root, pack) = temp("off");
        let g = GameDir::new(&root);
        assert!(g.check_independent().is_ok());
        assert!(g.clone().with_pack(&pack, true).check_independent().is_ok());
        // no pack: with_independent has no effect
        assert!(!g.with_independent(vec![]).is_independent());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn independent_mode_names_what_is_missing_and_what_is_still_the_installs() {
        let (root, pack) = temp("names");
        let base = GameDir::new(&root).with_pack(&pack, false);
        let strict = base.clone().with_independent(vec![]);
        assert!(strict.is_independent());
        let e = strict.check_independent().unwrap_err().to_string();
        for id in required_ids() {
            assert!(e.contains(&format!("{id} ({})", pack_path(id).unwrap())), "{e}");
        }
        assert!(e.contains("still read from the install and not allowed") && e.contains("CONSTANTS") && e.contains("SCENARIO_STATE") && e.contains("ACTORS"), "{e}");
        // an allow list naming the unrouted inputs is accepted once the routed files exist
        for id in required_ids() {
            let file = pack.join(pack_path(id).unwrap());
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        std::fs::write(pack.join("tables/SCENARIO.txt"), "1\nTest quay\n[Check boat.]\nQuay.dat\n").unwrap();
        assert!(base.clone().with_independent(vec!["*".into()]).check_independent().unwrap_err().to_string().contains("Scenarios/Quay.dat"));
        let seed = pack.join("Scenarios/Quay.dat");
        std::fs::create_dir_all(seed.parent().unwrap()).unwrap();
        std::fs::write(seed, "").unwrap();
        let mut allow = install_only_ids();
        let mut ok = base.clone().with_independent(allow.clone());
        assert!(ok.check_independent().unwrap_err().to_string().contains("ACTORS"));
        allow.push("ACTORS".into());
        ok = base.clone().with_independent(allow);
        assert!(ok.check_independent().is_ok());
        assert!(base.clone().with_independent(vec!["*".into()]).check_independent().is_ok());
        // with the actor description in the pack, ACTORS no longer needs the allow list
        std::fs::write(pack.join("actors.json"), "{}").unwrap();
        assert!(base.clone().with_independent(install_only_ids()).check_independent().is_ok());
        assert!(from_install(&strict).is_empty());
        strict.check_independent().unwrap();
        // one routed family missing again: required, and the star does not excuse it
        std::fs::remove_file(pack.join(format!("tables/{}.txt", crate::tables::pack_families::ROUTED[0]))).unwrap();
        let e = base.clone().with_independent(vec!["*".into()]).check_independent().unwrap_err().to_string();
        assert!(e.contains("required from the pack but missing") && e.contains(crate::tables::pack_families::ROUTED[0]), "{e}");
        // the name pools are required the same way
        std::fs::write(pack.join(format!("tables/{}.txt", crate::tables::pack_families::ROUTED[0])), "").unwrap();
        std::fs::remove_file(pack.join(crate::names::PACK_FILE)).unwrap();
        let e = base.clone().with_independent(vec!["*".into()]).check_independent().unwrap_err().to_string();
        assert!(e.contains("required from the pack but missing: NAMES (world/names.json)"), "{e}");
        // a typo in the allow list is an error, not silently ignored
        let e = base.with_independent(vec!["CONSTANT".into()]).check_independent().unwrap_err().to_string();
        assert!(e.contains("unknown inputs: CONSTANT"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn independent_implies_pack_only_presentation_reads() {
        let (root, pack) = temp("presentation");
        std::fs::write(root.join("art.dat"), b"install").unwrap();
        let g = GameDir::new(&root).with_pack(&pack, false).with_independent(vec!["*".into()]);
        assert!(g.read_cat(crate::AssetCategory::UiArt, "art.dat").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
