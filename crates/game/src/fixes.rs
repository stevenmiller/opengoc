// SPDX-License-Identifier: GPL-3.0-or-later
//! Session switches for Fixes and Extras (docs/BUGS.md). The registry defines defaults.
//! The launcher passes changes as `--keep-bug A,B` / `--fix-bug C`. G1 and GA16 are now
//! Game Rules: read old launcher opt-ins as fallbacks, not permanent overrides of a saved choice.
//!
//! `--fix-bug ID` and `--fix-bugs` remain available to explicitly enable fixes.

//! Config in `opengoc.toml`: `original_bugs = true` (or `fix_bugs = "GU3,GA1"`, or `"all"`).
//!
//! The original-bug switches are edition-independent; `--keep-bugs` (or `keep_bugs = true` in
//! `opengoc.toml`) keeps original behavior and lets explicitly listed fixes be enabled. This policy applies to every edition.
//!
//!
//! IDs are case-insensitive. `K7` is the kind-7 profit quirk at 0x55F540. Only IDs in [`SWITCHES`] do anything; unknown IDs are reported on stderr.

use sim::city_rules::CityRules;
use sim::crime_events::DetectiveFixes;
use sim::gang_ai_turn::AiPlanFixes;
use sim::tick::run::TickOptions;
use sim::week::WeekOptions;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// Every bug ID with a switch, in registry order: the ids of [`fix_registry::FIXES`], the one list (with each fix's
/// area, player line and default) that the launcher's Individual fixes page shows too. The others in BUGS.md are fixed
/// only by a function argument in `sim`, not yet reachable from the front end.
pub const SWITCHES: &[&str] = &fix_registry::IDS;

/// BUGS.md GL9: no longer a bug-fix switch for players (the witness bar is the Game Rules page's Witnesses rule). It
/// stays an id so that `--keep-bug GL9` still forces the original bar of 64 (the regression tools); it is on under
/// `--original-bugs` too, where the game's rule decides (Classic = 64 for a new game).
pub const GL9: &str = "GL9";

/// Whether this run asked for the original behaviour (`--original-bugs`, `--keep-bugs`, or `original_bugs = true` /
/// `keep_bugs = true` in `opengoc.toml`): the launcher's "Use original behavior". The menu starts a new game with the
/// Classic rules then and shows the note on the Game Rules page.
pub fn original_mode() -> bool {
    *ORIGINAL_MODE.get().unwrap_or(&false)
}

static ORIGINAL_MODE: OnceLock<bool> = OnceLock::new();

/// Old launcher files seed missing rules. Explicit command-line switches still override a save.
#[derive(Clone, Copy, Default)]
pub struct RuleSwitches {
    pub legacy_g1: bool,
    pub legacy_ga16: bool,
    g1: Option<bool>,
    ga16: Option<bool>,
}

static RULE_SWITCHES: OnceLock<RuleSwitches> = OnceLock::new();

pub fn rule_switches() -> RuleSwitches {
    RULE_SWITCHES.get().copied().unwrap_or_default()
}

pub fn init_rules(args: &[String], toml: Option<&str>) {
    let _ = RULE_SWITCHES.set(RuleSwitches::parse(args, toml));
}

impl RuleSwitches {
    fn parse(args: &[String], toml: Option<&str>) -> Self {
        let fixes = FixSet::for_game(args, toml);
        let listed = |flag: &str, id: &str| args.windows(2).any(|w| w[0] == flag && split_ids(&w[1]).any(|s| s == id));
        let explicit = |id: &str| if listed("--keep-bug", id) { Some(false) } else { fixes.has(id).then_some(true) };
        Self {
            legacy_g1: listed("--legacy-rules", "G1"),
            legacy_ga16: listed("--legacy-rules", "GA16"),
            g1: explicit("G1"),
            ga16: explicit("GA16"),
        }
    }

    pub fn apply(self, mut rules: CityRules) -> CityRules {
        rules.g1 = self.g1.unwrap_or(rules.g1);
        rules.ga16 = self.ga16.unwrap_or(rules.ga16);
        rules
    }

    pub fn new_game(self, mut rules: CityRules) -> CityRules {
        rules.g1 = self.legacy_g1;
        rules.ga16 = self.legacy_ga16;
        self.apply(rules)
    }

    pub fn load(self, bytes: &[u8]) -> (CityRules, bool) {
        let (rules, recorded) = CityRules::read_saved_rules(bytes, missing_witnesses(), self.legacy_g1, self.legacy_ga16);
        (self.apply(rules), recorded)
    }
}

/// The witnesses a loaded save without the witness record gets (older builds, the 1998 game's own saves): the
/// mode's new-game default, Standard, or the Classic (1998) Rare under original behaviour, so such a save played
/// with original behaviour keeps the original witness bar as before the Game Rules page.
pub fn missing_witnesses() -> sim::city_rules::Witnesses {
    if original_mode() {
        sim::city_rules::CityRules::CLASSIC.witnesses
    } else {
        sim::city_rules::CityRules::STANDARD.witnesses
    }
}

/// [`original_mode`] read from these program arguments and `opengoc.toml`, for the front end, which runs before
/// [`init`] (the switches are applied after the menu's pick).
pub fn original_mode_for(args: &[String]) -> bool {
    let toml = std::fs::read_to_string("opengoc.toml").ok();
    original_bugs(args, toml.as_deref())
}

/// BUGS.md GL10: whose arrests the improvement covers when its switch is on.
pub const GL10_SCOPE: sim::police_week::ArrestCase = sim::police_week::ArrestCase::Human;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixSet {
    ids: BTreeSet<String>,
}

fn split_ids(v: &str) -> impl Iterator<Item = String> + '_ {
    v.split(|c: char| c == ',' || c == '"' || c == '[' || c == ']' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase)
}

impl FixSet {
    /// Original behavior: no implemented bug corrections are active.
    pub fn original() -> FixSet {
        FixSet::default()
    }

    /// The launcher's "Use original behavior" (`--original-bugs`): every bug fix off; only [`GL9`] stays on, so the
    /// witness bar follows the game's Game Rules (a balance rule, not a bug fix).
    pub fn original_behaviour() -> FixSet {
        FixSet { ids: [GL9.to_string()].into() }
    }

    /// The default: every switch that is on by default (all but the experimental and optional ones).
    pub fn recommended() -> FixSet {
        FixSet {
            ids: fix_registry::FIXES.iter().filter(|f| f.on_by_default()).map(|f| f.id.to_string()).collect(),
        }
    }

    /// A blanket request for fixes leaves private intelligence, shop hints and both diplomacy extras off.
    pub fn all() -> FixSet {
        FixSet {
            ids: SWITCHES.iter().filter(|&&s| !matches!(s, fix_registry::FULL_INTELLIGENCE | "GU55" | "GU56" | "GU57")).map(|s| s.to_string()).collect(),
        }
    }

    /// From the program arguments and the text of `opengoc.toml` (if any).
    pub fn parse(args: &[String], toml: Option<&str>) -> FixSet {
        let mut ids: BTreeSet<String> = BTreeSet::new();
        if let Some(t) = toml {
            for l in t.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    if k.trim() == "fix_bugs" {
                        ids.extend(split_ids(v));
                    }
                }
            }
        }
        for w in args.windows(2) {
            if w[0] == "--fix-bug" {
                ids.extend(split_ids(&w[1]));
            }
        }
        if ids.remove("ALL") || args.iter().any(|a| a == "--fix-bugs") {
            ids.extend(Self::all().ids);
        }
        FixSet { ids }
    }

    /// Game-session policy: all known corrections are enabled unless original behavior is requested.
    /// Explicit `--fix-bug` settings are layered over either base; `--keep-bug` then restores the named bug.
    pub fn for_game(args: &[String], toml: Option<&str>) -> FixSet {
        let explicit_original = args.iter().any(|arg| arg == "--original-bugs");
        let mut fixes = if original_bugs(args, toml) {
            // GL9 is a balance rule now (the Game Rules page's Witnesses), not a bug fix: original behaviour leaves
            // the bar to the game's rule (a new game starts with the Classic preset, 64); only an explicit
            // `--keep-bug GL9` below forces the original 64 whatever the rule says
            FixSet::original_behaviour()
        } else {
            FixSet::recommended()
        };
        // A launcher-selected mode must not be undone by a stale fix_bugs setting in opengoc.toml.
        // Command-line --fix-bug / --fix-bugs can still deliberately opt back in.
        let selected = if explicit_original {
            FixSet::parse(args, None)
        } else {
            FixSet::parse(args, toml)
        };
        fixes.ids.extend(selected.ids);
        for pair in args.windows(2) {
            if pair[0] == "--keep-bug" {
                for id in split_ids(&pair[1]) {
                    if !SWITCHES.contains(&id.as_str()) {
                        fixes.ids.insert(id);
                    } else {
                        fixes.ids.remove(&id);
                    }
                }
            }
        }
        fixes
    }

    pub fn has(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    /// The switches that are on (the in-game feedback report's context).
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.ids.iter().map(String::as_str)
    }

    /// IDs that are listed but have no switch.
    pub fn unknown(&self) -> Vec<&str> {
        self.ids
            .iter()
            .map(String::as_str)
            .filter(|i| !SWITCHES.contains(i))
            .collect()
    }

    pub fn week_options(&self) -> WeekOptions {
        WeekOptions {
            fix_ga1: self.has("GA1"),
            fix_gn1: self.has("GN1"),
            fix_gl1: self.has("GL1"),
            fix_gl2: self.has("GL2"),
            fix_gl3: self.has("GL3"),
            fix_g4: self.has("G4"),
            fix_g7: self.has("G7"),
            fix_k7_record: self.has("K7"),
            fix_gp5: self.has("GP5"),
            ai: AiPlanFixes {
                go3: self.has("GO3"),
                ga15: self.has("GA15"),
                ga2: self.has("GA2"),
                ga3: self.has("GA3"),
                ga4: self.has("GA4"),
                ga5: self.has("GA5"),
                ga6: self.has("GA6"),
                ga7: self.has("GA7"),
                ga10: self.has("GA10"),
                ga12: self.has("GA12"),
                ga16: self.has("GA16"),
                ga17: self.has("GA17"),
                ga22: self.has("GA22"),
                ga23: self.has("GA23"),
                ga14: self.has("GA14"),
                ga19: self.has("GA19"),
                ga21: self.has("GA21"),
                ga9: self.has("GA9"),
                ga11: self.has("GA11"),
                ga13: self.has("GA13"),
            },
            fix_g8: self.has("G8"),
            fix_ge1: self.has("GE1"),
            detective: DetectiveFixes {
                gp1: self.has("GP1"),
                gp2: self.has("GP2"),
                gp7: self.has("GP7"),
            },
            fix_gw5: self.has("GW5"),
            fix_gp9: self.has("GP9"),
            fix_gw6: self.has("GW6"),
            // GL10 (gameplay improvement): an arrest of a hood named by an open police event brings the case to court
            arrest_case: if self.has("GL10") { GL10_SCOPE } else { sim::police_week::ArrestCase::Off },
            fix_gl12: self.has("GL10") && self.has("GL12"),
            // GL11 (gameplay improvement): the lawyer's Bribe Officials list offers the detectives on the gang's cases
            bribe_detective: self.has("GL11"),
            // week-processing step 8 (sim::goods_ledger), run 35 N6
            goods_ledgers: true,
            ..WeekOptions::default()
        }
    }

    pub fn tick_options(&self) -> TickOptions {
        let mut o = TickOptions::default();
        o.fix_gc1 = self.has("GC1");
        o.fix_gt2 = self.has("GT2");
        o.people.fix_gk1 = self.has("GK1");
        o.people.fix_gs1 = self.has("GS1");
        o.people.fix_gt1 = self.has("GT1");
        o.people.fix_gb2 = self.has("GB2");
        o.people.fix_gb3 = self.has("GB3");
        o.people.fix_gb4 = self.has("GB4");
        o.people.fix_gb7 = self.has("GB7");
        o.people.fix_gb8 = self.has("GB8");
        o.people.fix_go5 = self.has("GO5");
        o.people.fix_gp4 = self.has("GP4");
        o.people.fix_gp6 = self.has("GP6");
        o.people.fix_gp10 = self.has("GP10");
        o.people.fix_od1 = self.has("OD1");
        o.people.fix_gy1 = self.has("GY1");
        o.people.fix_gq10 = self.has("GQ10");
        o.people.fix_gq4 = self.has("GQ4");
        o.people.fix_gu39 = self.has("GU39");
        o.people.fix_gc5 = self.has("GC5");
        // GL9: on = the witness bar follows the game's Game Rules witnesses (`CityRules::witnesses`, Standard 16
        // unless the player chose otherwise); off (`--keep-bug GL9`, `FixSet::original()`) = the original's 64
        o.people.witness_by_rule = self.has(GL9);
        o
    }
}

/// `--original-bugs`, or the current and legacy configuration keys.
fn original_bugs(args: &[String], toml: Option<&str>) -> bool {
    let file = toml.is_some_and(|t| {
        t.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| {
            matches!(k.trim(), "original_bugs" | "keep_bugs")
                && v.trim().trim_matches('"').eq_ignore_ascii_case("true")
        })
    });
    file || args
        .iter()
        .any(|a| matches!(a.as_str(), "--original-bugs" | "--keep-bugs"))
}

static GLOBAL: OnceLock<FixSet> = OnceLock::new();

/// Before a menu pick, `global()` would lock in the fallback and prevent `init`
/// from applying the player's switches. Preview the launch settings without setting them.
pub fn for_feedback() -> FixSet {
    GLOBAL.get().cloned().unwrap_or_else(|| {
        let toml = std::fs::read_to_string("opengoc.toml").ok();
        FixSet::for_game(&std::env::args().collect::<Vec<_>>(), toml.as_deref())
    })
}

/// Reads the switches once at start-up; edition selection does not change the bug-fix set.
pub fn init(args: &[String], _edition: crate::edition::Edition) {
    let toml = std::fs::read_to_string("opengoc.toml").ok();
    let _ = ORIGINAL_MODE.set(original_bugs(args, toml.as_deref()));
    let f = FixSet::for_game(args, toml.as_deref());
    for u in f.unknown() {
        eprintln!(
            "warning: no switch for bug {u} (have: {})",
            SWITCHES.join(", ")
        );
    }
    sim::goods_ledger::set_fix_g6(f.has("G6"));
    sim::building_construct::set_fix_dock_cover(f.has("GX4"));
    sim::building_construct::set_fix_inner_pos(f.has("GX5"));
    sim::plans::set_fix_go1(f.has("GO1"));
    sim::tick::order_business::set_fix_go6(f.has("GO6"));
    sim::tick::order_business::set_fix_go7(f.has("GO7"));
    sim::vehicle_route::set_fix_gr4(f.has("GR4"));
    sim::election_week::set_fix_gl4(f.has("GL4"));
    sim::tick::hood_goals::set_fix_gb6(f.has("GB6"));
    sim::gang_ai_handlers6::set_fix_ga29(f.has("GA29"));
    sim::gang_ai_turn::set_fix_ga26(f.has("GA26"));
    sim::gang_assets::set_fix_ga25(f.has("GA25"));
    sim::order_run::set_fix_ga27(f.has("GA27"));
    sim::tick::goals::set_fix_gm3(f.has("GM3"));
    sim::tick::vehicle::junction::set_fix_gj1(f.has("GJ1"));
    sim::path::set_fix_gm2(f.has("GM2"));
    sim::combat::set_fix_gc2(f.has("GC2"));
    sim::tick::run::set_fix_gb9(f.has("GB9"));
    sim::car_riders::set_fix_gx7(f.has("GX7"));
    sim::street_order::set_fix_gq1(f.has("GQ1"));
    sim::captive_week::set_fix_gz1(f.has("GZ1"));
    sim::succession::set_fix_gx1(f.has("GX1"));
    sim::succession::set_fix_gx9(f.has("GX9"));
    sim::succession::set_fix_gx16(f.has("GX16"));
    sim::succession::set_fix_gx17(f.has("GX17"));
    sim::legal_week::set_fix_gx18(f.has("GX18"));
    sim::police_week::set_fix_gx2(f.has("GX2"));
    sim::police_week::set_fix_gx10(f.has("GX10"));
    sim::week_people::set_fix_gw7(f.has("GW7"));
    sim::legal_week::set_fix_gw15(f.has("GW15"));
    sim::world::set_fix_gx11(f.has("GX11"));
    sim::tick::lawyer_orders::set_fix_gl5(f.has("GL5"));
    sim::tick::leave_car::set_fix_gq6(f.has("GQ6"));
    sim::building_remove::set_fix_gx12(f.has("GX12"));
    sim::actions::set_fix_ge4(f.has("GE4"));
    sim::election_shares::set_fix_gx13(f.has("GX13"));
    sim::map_markers::set_fix_gw8(f.has("GW8"));
    sim::new_city::set_fix_nc1(f.has("NC1"));
    sim::new_city::steps::set_fix_nc2(f.has("NC2"));
    sim::takings::lt_week::set_fix_gw10(f.has("GW10"));
    sim::gang_week_update::set_fix_gl6(f.has("GL6"));
    sim::news::set_fix_ge5(f.has("GE5"));
    sim::crime_events::set_fix_gp8(f.has("GP8"));
    sim::population_week::set_fix_gw1(f.has("GW1"));
    sim::actions::set_fix_gw12(f.has("GW12"));
    // the save writer: the chunk-20 markers' people, which the original's own loader cannot read (GZ3)
    sim::world::set_fix_gl8(f.has("GL8"));
    sim::world::set_fix_gz3(f.has("GZ3"));
    sim::business_week::set_fix_g9(f.has("G9"));
    sim::news::set_fix_ge6(f.has("GE6"));
    // A second menu pick sets the same switches again. Anything else means that global() was read too early.
    if GLOBAL.set(f.clone()).is_err() && global() != &f {
        eprintln!("warning: the fix switches were read before they were set; this game runs without some of them");
    }
}

/// The switches of this run (empty before [`init`], i.e. in tests).
pub fn global() -> &'static FixSet {
    GLOBAL.get_or_init(FixSet::original)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cli_and_toml_reach_options() {
        let f = FixSet::parse(
            &a(&["x", "--fix-bug", "gu3,ga1", "--fix-bug", "GS1,GK1"]),
            Some("game_dir = \"x\"\nfix_bugs = [\"GP5\", \"GL1\"]\n"),
        );
        assert!(f.has("GU3") && f.has("GP5"));
        let w = f.week_options();
        assert!(w.fix_ga1 && w.fix_gl1 && w.fix_gp5 && !w.fix_gn1);
        let t = f.tick_options();
        assert!(t.people.fix_gs1 && t.people.fix_gk1 && !t.people.fix_gt1);
        assert!(FixSet::parse(&a(&["--fix-bug", "GQ10"]), None).tick_options().people.fix_gq10);
        assert!(!FixSet::original().tick_options().people.fix_gq10);
        assert!(FixSet::parse(&a(&["--fix-bug", "GQ4"]), None).tick_options().people.fix_gq4);
        assert!(!FixSet::original().tick_options().people.fix_gq4);
        // GL9 (witness bar): the game's Game Rules witnesses decide with every fix and under --original-bugs (saves
        // keep their own rule); an explicit --keep-bug GL9 forces the original 64; no tool override by default
        let by_rule = |f: &FixSet| f.tick_options().people.witness_by_rule;
        assert!(by_rule(&FixSet::all()) && !by_rule(&FixSet::original()));
        let kept = FixSet::for_game(&a(&["x", "--keep-bug", "GL9"]), None);
        assert!(!by_rule(&kept) && kept.has("GP1"));
        let original = FixSet::for_game(&a(&["x", "--original-bugs"]), None);
        assert!(by_rule(&original) && !original.has("GP1"));
        assert_eq!(original.ids().collect::<Vec<_>>(), [GL9]);
        assert!(by_rule(&FixSet::for_game(&[], Some("original_bugs = true"))));
        assert!(!by_rule(&FixSet::for_game(&a(&["x", "--original-bugs", "--keep-bug", "GL9"]), None)));
        assert!([FixSet::all(), FixSet::original(), kept, original].iter().all(|f| f.tick_options().people.witness_min.is_none()));
        // GL10 (an arrest of a hood named by an open case brings it to court): human gangs with every fix, off otherwise
        use sim::police_week::ArrestCase;
        assert_eq!(FixSet::all().week_options().arrest_case, GL10_SCOPE);
        assert_eq!(GL10_SCOPE, ArrestCase::Human);
        assert_eq!(FixSet::original().week_options().arrest_case, ArrestCase::Off);
        assert_eq!(FixSet::for_game(&a(&["x", "--keep-bug", "GL10"]), None).week_options().arrest_case, ArrestCase::Off);
        assert_eq!(FixSet::for_game(&a(&["x", "--original-bugs"]), None).week_options().arrest_case, ArrestCase::Off);
        let gl12 = |args: &[&str]| FixSet::for_game(&a(args), None).week_options().fix_gl12;
        assert!(!gl12(&["x"]));
        assert!(gl12(&["x", "--fix-bug", "GL12"]));
        assert!(!gl12(&["x", "--fix-bug", "GL12", "--keep-bug", "GL10"]));
        assert!(!gl12(&["x", "--original-bugs", "--fix-bug", "GL12"]));
        // GL11 (the lawyer's Bribe Officials list offers the detectives on the gang's cases): on with every fix, off otherwise
        assert!(FixSet::all().week_options().bribe_detective && FixSet::for_game(&a(&["x"]), None).week_options().bribe_detective);
        assert!(!FixSet::original().week_options().bribe_detective);
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GL11"]), None).week_options().bribe_detective);
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).week_options().bribe_detective);
        assert!(FixSet::for_game(&a(&["x"]), None).has("GU31"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU31"]), None).has("GU31"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU31"));
        // GU30 (the Kill card names a rival hood's role): on with every fix, off otherwise
        assert!(FixSet::all().has("GU30") && FixSet::for_game(&a(&["x"]), None).has("GU30"));
        assert!(!FixSet::original().has("GU30"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU30"]), None).has("GU30"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU30"));
        assert!(FixSet::for_game(&a(&["x", "--keep-bug", "GU30"]), None).has("GU15"));
        // GU32 (the hi-res view's UI fills the frame: the fractional Auto UI scale): on by default, off otherwise
        assert!(FixSet::all().has("GU32") && FixSet::for_game(&a(&["x"]), None).has("GU32"));
        assert!(!FixSet::original().has("GU32"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU32"]), None).has("GU32"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU32"));
        assert!(FixSet::for_game(&a(&["x", "--keep-bug", "GU32"]), None).has("GU31"));
        // GU33 (the business type list pages by the rows on the page, scrolls with the wheel, shows a count)
        assert!(FixSet::all().has("GU33") && FixSet::for_game(&a(&["x"]), None).has("GU33"));
        assert!(!FixSet::original().has("GU33"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU33"]), None).has("GU33"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU33"));
        assert!(FixSet::for_game(&a(&["x", "--keep-bug", "GU33"]), None).has("GU32"));
        // GU34 (a held level arrow of the Adjust protection card stops at Zero / Very high)
        assert!(FixSet::all().has("GU34") && FixSet::for_game(&a(&["x"]), None).has("GU34"));
        assert!(!FixSet::original().has("GU34"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU34"]), None).has("GU34"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU34"));
        assert!(FixSet::for_game(&a(&["x", "--keep-bug", "GU34"]), None).has("GU33"));
        // GU35 (the clipboard's Won't Pay Protection list shows the last week's refusals)
        assert!(FixSet::all().has("GU35") && FixSet::for_game(&a(&["x"]), None).has("GU35"));
        assert!(!FixSet::original().has("GU35"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU35"]), None).has("GU35"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU35"));
        assert!(FixSet::for_game(&a(&["x", "--keep-bug", "GU35"]), None).has("GU34"));
        assert!(FixSet::recommended().has("GU38"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU38"]), None).has("GU38"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU38"));
        // GU39: neutral recruitment is not reported as a death or desertion.
        assert!(FixSet::recommended().tick_options().people.fix_gu39);
        assert!(!FixSet::original().tick_options().people.fix_gu39);
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU39"]), None).tick_options().people.fix_gu39);
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).tick_options().people.fix_gu39);
        assert!(FixSet::for_game(&a(&["x", "--original-bugs", "--fix-bug", "GU39"]), None).tick_options().people.fix_gu39);
        assert!(FixSet::for_game(&a(&["x", "--no-wheel-zoom"]), None).has("GU52"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU52"]), None).has("GU52"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU52"));
        // GU36 (the help window's longer OpenGOC text)
        assert!(FixSet::all().has("GU36") && FixSet::for_game(&a(&["x"]), None).has("GU36"));
        assert!(!FixSet::original().has("GU36"));
        assert!(!FixSet::for_game(&a(&["x", "--keep-bug", "GU36"]), None).has("GU36"));
        assert!(!FixSet::for_game(&a(&["x", "--original-bugs"]), None).has("GU36"));
        assert!(f.unknown().is_empty());
        let g = FixSet::parse(
            &a(&["--fix-bug", "ga2,GA17,go3,g8,ge1,gp2"]),
            Some("fix_bugs = [\"GA23\", \"GP1\"]"),
        )
        .week_options();
        assert!(g.ai.ga2 && g.ai.ga17 && g.ai.go3 && g.ai.ga23 && !g.ai.ga3 && !g.ai.ga15);
        assert!(!FixSet::original().week_options().ai.ga9);
        assert!(
            FixSet::parse(&a(&["--fix-bug", "ga9"]), None)
                .week_options()
                .ai
                .ga9
        );
        assert!(FixSet::all().week_options().ai.ga9);
        assert!(g.fix_g8 && g.fix_ge1 && g.detective.gp1 && g.detective.gp2);
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gw5"]), None)
                .week_options()
                .fix_gw5
                && !g.fix_gw5
        );
        let all = FixSet::all().week_options();
        assert!(all.fix_g7);
        assert!(!FixSet::original().week_options().fix_g7);
        assert!(FixSet::all().tick_options().fix_gc1);
        assert!(!FixSet::original().tick_options().fix_gc1);
        assert!(FixSet::all().tick_options().fix_gt2);
        assert!(!FixSet::original().tick_options().fix_gt2);
        assert!(!FixSet::for_game(&a(&["game", "--keep-bug", "gt2"]), None).tick_options().fix_gt2);
        assert!(
            all.ai.ga4
                && all.ai.ga22
                && all.ai.ga12
                && all.ai.ga15
                && all.ai.ga10
                && all.ai.ga16
                && all.ai.ga5
                && all.ai.ga6
                && all.ai.ga7
                && all.ai.ga3
        );
        assert_eq!(
            FixSet::parse(&a(&["--fix-bug", "ZZ9"]), None).unknown(),
            vec!["ZZ9"]
        );
        // the game also runs week-processing step 8 (sim::goods_ledger), off in the sim default
        assert_eq!(
            FixSet::original().week_options(),
            WeekOptions {
                goods_ledgers: true,
                ..WeekOptions::default()
            }
        );
        assert_eq!(FixSet::original().tick_options(), TickOptions::default());
        assert!(
            FixSet::parse(&a(&["--fix-bugs"]), None)
                .week_options()
                .fix_gn1
        );
        assert!(FixSet::parse(&[], Some("fix_bugs = \"all\"")).has("GU3"));
        assert!(
            FixSet::parse(&a(&["--fix-bug", "ga26"]), None).has("GA26")
                && FixSet::all().has("GA26")
        );
        let a2 = FixSet::parse(&a(&["--fix-bug", "ga11,ga13"]), None).week_options();
        assert!(a2.ai.ga11 && a2.ai.ga13);
        assert!(!FixSet::original().week_options().ai.ga11 && !FixSet::original().week_options().ai.ga13);
        let t = FixSet::parse(&a(&["--fix-bug", "gb4,gb7,gb8"]), None).tick_options();
        assert!(t.people.fix_gb4 && t.people.fix_gb7 && t.people.fix_gb8);
        assert!(!FixSet::original().tick_options().people.fix_gb4);
        assert!(FixSet::parse(&a(&["--fix-bug", "gw6"]), None).week_options().fix_gw6);
        assert!(!FixSet::original().week_options().fix_gw6);
        assert!(
            FixSet::parse(&a(&["--fix-bug", "ga27"]), None).has("GA27")
                && FixSet::all().has("GA27")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gx7"]), None).has("GX7") && FixSet::all().has("GX7")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gx9"]), None).has("GX9") && FixSet::all().has("GX9")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gx10"]), None).has("GX10")
                && FixSet::all().has("GX10")
                && !FixSet::original().has("GX10")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gx11"]), None).has("GX11")
                && FixSet::all().has("GX11")
                && !FixSet::original().has("GX11")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gl6,gp8,gw12"]), None).has("GW12")
                && FixSet::all().has("GL6")
                && !FixSet::original().has("GL6")
        );
        assert!(
            FixSet::parse(&a(&["--fix-bug", "gy1"]), None)
                .tick_options()
                .people
                .fix_gy1
                && !FixSet::original().tick_options().people.fix_gy1
        );
    }

    #[test]
    fn every_fix_switch_defaults_on_and_can_be_restored_individually() {
        let recommended = FixSet::recommended();
        for f in fix_registry::FIXES {
            let id = &f.id;
            let fixed = FixSet::for_game(&a(&["game"]), None);
            assert_eq!(fixed.has(id), f.on_by_default(), "{id}: the game default is not the registry's");
            if !f.on_by_default() {
                assert!(FixSet::for_game(&a(&["game", "--fix-bug", id]), None).has(id), "--fix-bug {id} did not opt in");
            }

            let original = FixSet::for_game(&a(&["game", "--original-bugs"]), None);
            assert!(
                // GL9 is the Game Rules witness switch, on in every mode (the save's rule decides)
                original.has(id) == (*id == GL9),
                "{id} remains enabled in original-bugs mode"
            );

            let kept = FixSet::for_game(&a(&["game", "--keep-bug", id]), None);
            assert!(!kept.has(id), "--keep-bug {id} did not restore that bug");
            assert!(
                recommended.ids().filter(|other| *other != *id).all(|other| kept.has(other)),
                "--keep-bug {id} disabled another fix"
            );

            let selected =
                FixSet::for_game(&a(&["game", "--original-bugs", "--fix-bug", id]), None);
            assert_eq!(
                selected.ids.len(),
                if *id == GL9 { 1 } else { 2 },
                "--fix-bug {id} should select only that fix (and the GL9 rule switch) in original mode"
            );
            assert!(selected.has(id), "--fix-bug {id} did not enable that fix");
        }
    }

    #[test]
    fn legacy_launcher_rules_seed_new_games_and_old_saves_but_not_saved_choices() {
        let args = a(&["game", "--fix-bug", "GU40", "--legacy-rules", "G1,GA16"]);
        let switches = RuleSwitches::parse(&args, None);
        let set = FixSet::for_game(&args, None);
        assert!(set.has("GU40") && !set.week_options().ai.ga16);
        let both = CityRules { g1: true, ga16: true, ..CityRules::STANDARD };
        assert_eq!(switches.new_game(CityRules::STANDARD), both);
        assert_eq!(switches.load(&[]), (both, false));
        let mut fan = None;
        CityRules::STANDARD.append_rules(&mut fan, false, true);
        assert_eq!(switches.load(&fan.unwrap()), (CityRules::STANDARD, true));
        let mut fan = None;
        both.append(&mut fan);
        let keep = RuleSwitches::parse(&a(&["game", "--keep-bug", "G1,GA16"]), None);
        assert_eq!(keep.load(&fan.unwrap()), (CityRules::STANDARD, true));
        let old = RuleSwitches::parse(&a(&["game", "--fix-bug", "G1,GA16"]), None);
        assert_eq!(old.load(&[]), (both, false));
    }

    #[test]
    fn full_intelligence_requires_a_named_switch() {
        let private = fix_registry::FULL_INTELLIGENCE;
        for set in [
            FixSet::recommended(), FixSet::original_behaviour(), FixSet::all(),
            FixSet::for_game(&a(&["game", "--fix-bug", "GU50"]), None),
            FixSet::for_game(&a(&["game", "--fix-bugs"]), Some("fix_bugs = \"all\"")),
            FixSet::for_game(&a(&["game", "--fix-bug", "GU50,GU51", "--keep-bug", "GU51"]), None),
        ] {
            assert!(!set.has(private));
        }
        assert!(FixSet::for_game(&a(&["game", "--fix-bugs", "--fix-bug", "gu51"]), None).has(private));
        assert!(FixSet::for_game(&[], Some("fix_bugs = \"GU50,GU51\"")).has(private));
    }

    #[test]
    fn gc5_reaches_the_people_tick_only_when_enabled() {
        let enabled = |args: &[&str]| FixSet::for_game(&a(args), None).tick_options().people.fix_gc5;
        assert!(!enabled(&["game"]));
        assert!(!enabled(&["game", "--original-bugs"]));
        assert!(enabled(&["game", "--fix-bug", "GC5"]));
        assert!(enabled(&["game", "--original-bugs", "--fix-bug", "gc5"]));
        assert!(!enabled(&["game", "--fix-bugs", "--keep-bug", "GC5"]));
    }

    /// A named experiment needs an explicit opt-in.
    #[test]
    fn defaults_unchanged_by_the_registry() {
        assert_eq!(SWITCHES.len(), fix_registry::FIXES.len());
        assert!(!FixSet::recommended().has("GC2"));
        assert!(FixSet::for_game(&a(&["game", "--fix-bug", "GC2"]), None).has("GC2"));
        assert!(!FixSet::for_game(&a(&["game", "--fix-bugs", "--keep-bug", "GC2"]), None).has("GC2"));
        assert_eq!(FixSet::for_game(&a(&["game"]), None), FixSet::recommended());
    }

    /// What the launcher's Individual fixes page sends (`--keep-bug` for recommended fixes it turned off, `--fix-bug`
    /// for experimental ones it turned on) is exactly the set the game runs with.
    #[test]
    fn launcher_selection_reaches_the_game_exactly() {
        let off = ["GA1", "GP2", "GU32", "K7"];
        let got = FixSet::for_game(&a(&["game", "--keep-bug", &off.join(",")]), None);
        let want: BTreeSet<String> =
            FixSet::recommended().ids().filter(|id| !off.contains(id)).map(str::to_string).collect();
        assert_eq!(got.ids, want);
        // every player switch off one by one in a single argument: only GL9 (not a player switch) is left
        let every: Vec<&str> = fix_registry::FIXES.iter().filter(|f| f.player_switch() && f.on_by_default()).map(|f| f.id).collect();
        let none = FixSet::for_game(&a(&["game", "--keep-bug", &every.join(",")]), None);
        assert_eq!(none.ids().collect::<Vec<_>>(), [GL9]);
        assert!(none.unknown().is_empty());
        // an experimental fix opted in alongside
        let opt = FixSet::for_game(&a(&["game", "--keep-bug", "GA1", "--fix-bug", "GU46"]), None);
        assert!(!opt.has("GA1") && opt.has("GU46") && opt.ids.len() == FixSet::recommended().ids.len());
    }

    /// docs/BUGS.md and the registry agree both ways: a row whose Status names its own id as a switch (`fixed (`ID`` or
    /// `(`ID`, on by default`) is registered, so a documented fix without a registry entry (and so without a player
    /// line and area) fails here.
    #[test]
    fn bugs_md_switch_rows_are_registered() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/BUGS.md");
        let text = String::from_utf8_lossy(&std::fs::read(p).expect("docs/BUGS.md")).into_owned();
        let mut documented = BTreeSet::new();
        for l in text.lines() {
            let cells: Vec<&str> = l.split(" | ").collect();
            let Some(id) = cells.first().and_then(|c| c.strip_prefix("| ")) else { continue };
            if cells.len() < 3 || id == "ID" || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
                continue;
            }
            if cells[2].contains(&format!("`{id}`")) {
                documented.insert(id.to_string());
            }
        }
        let registered: BTreeSet<String> = SWITCHES.iter().filter(|s| **s != "K7").map(|s| s.to_string()).collect();
        let unregistered: Vec<_> = documented.difference(&registered).collect();
        assert!(unregistered.is_empty(), "BUGS.md switch rows with no fix_registry entry: {unregistered:?}");
        let undocumented: Vec<_> = registered.difference(&documented).collect();
        assert!(undocumented.is_empty(), "registered switches whose BUGS.md status does not name them: {undocumented:?}");
    }

    #[test]
    fn game_defaults_to_fixes_and_exposes_original_modes() {
        let all = FixSet::all();
        for id in ["GU55", "GU56", "GU57"] {
            assert!(!all.has(id) && !FixSet::recommended().has(id));
            assert!(FixSet::for_game(&a(&["game", "--fix-bug", id]), None).has(id));
        }
        // original behaviour: no bug fix; GL9 stays on (the witness bar is the game's Game Rules choice)
        let original = FixSet::original_behaviour();
        assert_eq!(original.ids().collect::<Vec<_>>(), [GL9]);
        assert_eq!(FixSet::for_game(&a(&["game"]), None), FixSet::recommended());
        assert_eq!(
            FixSet::for_game(&a(&["game", "--original-bugs"]), None),
            original
        );
        assert_eq!(
            FixSet::for_game(&a(&["game", "--original-bugs"]), Some("fix_bugs = \"all\"")),
            original
        );
        assert_eq!(
            FixSet::for_game(&[], Some("original_bugs = true")),
            original
        );
        assert_eq!(FixSet::for_game(&[], Some("keep_bugs = true")), original);
        assert_eq!(
            FixSet::for_game(&a(&["game", "--keep-bugs"]), None),
            original
        );

        let one_original = FixSet::for_game(&a(&["game", "--keep-bug", "ga1"]), None);
        assert_eq!(one_original.ids.len(), FixSet::recommended().ids.len() - 1);
        assert!(!one_original.has("GA1") && one_original.has("GA2"));
        let two_original = FixSet::for_game(&a(&["game", "--keep-bug", "ga1,gp1"]), None);
        assert!(!two_original.has("GA1") && !two_original.has("GP1") && two_original.has("GP2"));

        let explicit_fix =
            FixSet::for_game(&a(&["game", "--original-bugs", "--fix-bug", "GA1"]), None);
        assert_eq!(explicit_fix.ids, ["GA1".to_string(), GL9.to_string()].into_iter().collect());
        let all_explicit = FixSet::for_game(&a(&["game", "--original-bugs", "--fix-bugs"]), None);
        assert_eq!(all_explicit, all);
        assert_eq!(
            FixSet::for_game(&a(&["game", "--keep-bug", "ZZ9"]), None).unknown(),
            vec!["ZZ9"]
        );
        assert_eq!(
            FixSet::for_game(&a(&["game", "--fix-bug", "ZZ9"]), None).unknown(),
            vec!["ZZ9"]
        );
    }

    /// Every switch has exactly one docs/BUGS.md row (`| ID |`) and no ID has two rows (K7 has no ID).
    #[test]
    fn switches_match_bugs_md() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/BUGS.md");
        let text = String::from_utf8_lossy(&std::fs::read(p).expect("docs/BUGS.md")).into_owned();
        let mut rows: std::collections::BTreeMap<String, usize> = Default::default();
        for l in text.lines() {
            if let Some((id, _)) = l.strip_prefix("| ").and_then(|r| r.split_once(" |")) {
                if id != "ID" && !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
                    *rows.entry(id.to_string()).or_default() += 1;
                }
            }
        }
        let twice: Vec<_> = rows
            .iter()
            .filter(|(_, &n)| n > 1)
            .map(|(k, _)| k.as_str())
            .collect();
        assert!(
            twice.is_empty(),
            "IDs with more than one BUGS.md row: {twice:?}"
        );
        let missing: Vec<_> = SWITCHES
            .iter()
            .filter(|s| **s != "K7" && !rows.contains_key(**s))
            .collect();
        assert!(
            missing.is_empty(),
            "switches without a BUGS.md row: {missing:?}"
        );
        let mut seen = BTreeSet::new();
        assert!(
            SWITCHES.iter().all(|s| seen.insert(*s)),
            "an ID is listed twice in SWITCHES"
        );
    }
}
