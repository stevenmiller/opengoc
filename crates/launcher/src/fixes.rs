// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's bug-fix choice: **Use original behavior** and the **Advanced → Individual fixes** page.
//!
//! The rows come from `fix_registry` (the game builds its switch list from the same table), so the page never
//! keeps a list of its own. The choice is one of three selections:
//!
//! - **Recommended** (the default): every fix at its default (on; an experimental or optional fix off). No argument.
//! - **Original behavior**: every fix off, as the game's `--original-bugs` (a new game then starts with the Classic
//!   rules). The rows all show unticked.
//! - **Custom**: any other mix. The game gets `--keep-bug A,B` for the recommended fixes turned off and
//!   `--fix-bug C` for the experimental fixes turned on. Changing a row while Original behavior is selected starts a
//!   Custom choice from "everything off".
//!
//! The settings file keeps the choice as `original_bugs`, `fixes_off` and `fixes_on` (pure data, unit tested here).

use std::collections::BTreeSet;

use fix_registry::{Fix, FIXES};

/// Which of the three selections the choice is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Recommended,
    Original,
    Custom,
}

impl Selection {
    pub fn label(self) -> &'static str {
        match self {
            Selection::Recommended => "Recommended",
            Selection::Original => "Original behavior",
            Selection::Custom => "Custom",
        }
    }
}

/// The player's bug-fix choice (see the module comment).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixChoice {
    original: bool,
    /// Recommended fixes the player turned off (registry ids).
    off: BTreeSet<&'static str>,
    /// Experimental fixes the player turned on (registry ids).
    on: BTreeSet<&'static str>,
}

/// The player switches, in registry order.
pub fn player_fixes() -> impl Iterator<Item = &'static Fix> {
    FIXES.iter().filter(|f| f.player_switch())
}

impl FixChoice {
    /// The default: Recommended.
    pub fn recommended() -> FixChoice {
        FixChoice::default()
    }

    pub fn original() -> FixChoice {
        FixChoice { original: true, ..FixChoice::default() }
    }

    /// From the settings file's values. Ids this build does not have, or that are not player switches, are dropped;
    /// an id in the wrong list (a recommended fix in `on`) is dropped too, since it would change nothing.
    pub fn from_settings(original: bool, off: &[String], on: &[String]) -> FixChoice {
        if original {
            return FixChoice::original();
        }
        let pick = |ids: &[String], experimental: bool| -> BTreeSet<&'static str> {
            ids.iter()
                .filter_map(|id| fix_registry::find(id))
                .filter(|f| f.player_switch() && f.on_by_default() != experimental)
                .map(|f| f.id)
                .collect()
        };
        FixChoice { original: false, off: pick(off, false), on: pick(on, true) }
    }

    /// The settings file's `original_bugs`.
    pub fn original_bugs(&self) -> bool {
        self.original
    }

    /// The settings file's `fixes_off` (recommended fixes turned off), in id order.
    pub fn off_ids(&self) -> Vec<String> {
        self.off.iter().map(|s| s.to_string()).collect()
    }

    /// The settings file's `fixes_on` (experimental fixes turned on), in id order.
    pub fn on_ids(&self) -> Vec<String> {
        self.on.iter().map(|s| s.to_string()).collect()
    }

    pub fn selection(&self) -> Selection {
        if self.original {
            Selection::Original
        } else if self.off.is_empty() && self.on.is_empty() {
            Selection::Recommended
        } else {
            Selection::Custom
        }
    }

    /// Whether the fix is on in this choice (unknown ids and non-player ids are off).
    pub fn is_on(&self, id: &str) -> bool {
        let Some(f) = fix_registry::find(id).filter(|f| f.player_switch()) else { return false };
        if self.original {
            false
        } else if !f.on_by_default() {
            self.on.contains(f.id)
        } else {
            !self.off.contains(f.id)
        }
    }

    /// Turns one fix on or off. Under Original behavior this starts a Custom choice from "every fix off".
    pub fn set(&mut self, id: &str, enabled: bool) {
        let Some(f) = fix_registry::find(id).filter(|f| f.player_switch()) else { return };
        if self.is_on(f.id) == enabled {
            return;
        }
        if self.original {
            self.original = false;
            self.off = player_fixes().filter(|f| f.on_by_default()).map(|f| f.id).collect();
            self.on.clear();
        }
        if !f.on_by_default() {
            if enabled {
                self.on.insert(f.id);
            } else {
                self.on.remove(f.id);
            }
        } else if enabled {
            self.off.remove(f.id);
        } else {
            self.off.insert(f.id);
        }
    }

    /// The **Use original behavior** box: ticked selects Original behavior; unticked goes back to Recommended.
    pub fn set_original(&mut self, original: bool) {
        *self = if original { FixChoice::original() } else { FixChoice::recommended() };
    }

    /// **Reset to recommended**.
    pub fn reset(&mut self) {
        *self = FixChoice::recommended();
    }

    /// How many player switches differ from their recommended state.
    pub fn changed(&self) -> usize {
        player_fixes().filter(|f| self.is_on(f.id) != f.on_by_default()).count()
    }

    /// The game's arguments for this choice.
    pub fn args(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.original {
            out.push("--original-bugs".to_string());
            return out;
        }
        // registry order, so the command line reads like the page
        let off: Vec<&str> = player_fixes().filter(|f| self.off.contains(f.id)).map(|f| f.id).collect();
        let on: Vec<&str> = player_fixes().filter(|f| self.on.contains(f.id)).map(|f| f.id).collect();
        if !off.is_empty() {
            out.push("--keep-bug".to_string());
            out.push(off.join(","));
        }
        if !on.is_empty() {
            out.push("--fix-bug".to_string());
            out.push(on.join(","));
        }
        out
    }

    /// The launcher window's few words: "Fixes: Recommended", "Fixes: Original behavior", "Fixes: Custom (3 changed)".
    pub fn short_summary(&self) -> String {
        match self.selection() {
            Selection::Custom => format!("Fixes: Custom ({} changed)", self.changed()),
            s => format!("Fixes: {}", s.label()),
        }
    }

    /// One line for the page: the selection and, for Custom, how many fixes differ from recommended.
    pub fn summary(&self) -> String {
        match self.selection() {
            Selection::Custom => {
                let n = self.changed();
                format!("Custom ({n} fix{} changed from recommended)", if n == 1 { "" } else { "es" })
            }
            s => s.label().to_string(),
        }
    }
}

/// One row of the Individual fixes page: a group heading (`fix` is `None`) or a fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixRow {
    pub fix: Option<&'static Fix>,
    /// The heading's text, or the fix id.
    pub label: String,
    /// The fix's player line (a heading's note for the Experimental group).
    pub line: String,
    /// "On" / "Off": the recommended state.
    pub recommended: &'static str,
    pub checked: bool,
}

/// The note under the Experimental heading.
pub const EXPERIMENTAL_NOTE: &str = "Opt-in fixes whose intended behavior is not certain. Off unless you tick them.";
/// The Experimental group's row when this build has no experimental fix.
pub const NO_EXPERIMENTAL: &str = "No experimental fixes in this version.";

/// The page's rows for a choice: each area's heading and fixes, then the Experimental heading and its fixes (or a
/// line saying there are none).
pub fn rows(choice: &FixChoice) -> Vec<FixRow> {
    let mut out = Vec::new();
    for (name, fixes) in fix_registry::player_groups(FIXES) {
        let experimental = name == fix_registry::EXPERIMENTAL_LABEL;
        out.push(FixRow {
            fix: None,
            label: name.to_string(),
            line: if experimental { EXPERIMENTAL_NOTE.to_string() } else { String::new() },
            recommended: "",
            checked: false,
        });
        if experimental && fixes.is_empty() {
            out.push(FixRow { fix: None, label: String::new(), line: NO_EXPERIMENTAL.to_string(), recommended: "", checked: false });
        }
        for f in fixes {
            out.push(FixRow {
                fix: Some(f),
                label: f.id.to_string(),
                line: f.line.to_string(),
                recommended: if f.on_by_default() { "On" } else { "Off" },
                checked: choice.is_on(f.id),
            });
        }
    }
    out
}

/// Whether a settings value is a list of ids (`A,B,C`, letters and digits, or empty).
pub fn valid_id_list(value: &str) -> bool {
    split_ids(value).all(|id| id.chars().all(|c| c.is_ascii_alphanumeric()) && id.len() <= 8)
}

/// The ids of a settings value, upper case.
pub fn split_ids(value: &str) -> impl Iterator<Item = String> + '_ {
    value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_ascii_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recommended_ids() -> Vec<&'static str> {
        player_fixes().filter(|f| f.on_by_default()).map(|f| f.id).collect()
    }

    #[test]
    fn recommended_is_the_default_and_sends_nothing() {
        let c = FixChoice::default();
        assert_eq!(c.selection(), Selection::Recommended);
        assert!(c.args().is_empty());
        assert!(player_fixes().all(|f| c.is_on(f.id) == f.on_by_default()));
        assert_eq!(c.summary(), "Recommended");
        assert!(!c.is_on("GL9"), "GL9 is not a player switch");
    }

    #[test]
    fn original_ticks_every_fix_off_and_a_row_change_makes_it_custom() {
        let mut c = FixChoice::recommended();
        c.set_original(true);
        assert_eq!(c.selection(), Selection::Original);
        assert_eq!(c.args(), ["--original-bugs"]);
        assert!(player_fixes().all(|f| !c.is_on(f.id)), "the list shows every fix off");
        assert!(rows(&c).iter().filter(|r| r.fix.is_some()).all(|r| !r.checked));
        // ticking one row: Custom, everything else still off, sent as --keep-bug of all the others
        c.set("GU32", true);
        assert_eq!(c.selection(), Selection::Custom);
        assert!(c.is_on("GU32"));
        assert!(player_fixes().filter(|f| f.id != "GU32").all(|f| !c.is_on(f.id)));
        let args = c.args();
        assert_eq!(args[0], "--keep-bug");
        let kept: Vec<&str> = args[1].split(',').collect();
        assert_eq!(kept, recommended_ids().into_iter().filter(|id| *id != "GU32").collect::<Vec<_>>());
        assert_eq!(args.len(), 2);
        assert_eq!(c.short_summary(), format!("Fixes: Custom ({} changed)", recommended_ids().len() - 1));
        // the box from Custom selects Original behavior; from there it goes back to Recommended
        c.set_original(true);
        assert_eq!(c.short_summary(), "Fixes: Original behavior");
        c.set_original(false);
        assert_eq!(c, FixChoice::recommended());
    }

    #[test]
    fn custom_choices_and_reset() {
        let mut c = FixChoice::recommended();
        c.set("ga1", false);
        c.set("GP2", false);
        c.set("GP2", false);
        assert_eq!(c.selection(), Selection::Custom);
        assert_eq!(c.changed(), 2);
        assert_eq!(c.summary(), "Custom (2 fixes changed from recommended)");
        assert_eq!(c.short_summary(), "Fixes: Custom (2 changed)");
        // registry order: GA1 comes before GP2
        assert_eq!(c.args(), ["--keep-bug", "GA1,GP2"]);
        c.set("GP2", true);
        assert_eq!(c.args(), ["--keep-bug", "GA1"]);
        assert_eq!(c.summary(), "Custom (1 fix changed from recommended)");
        c.set("GA1", true);
        assert_eq!(c.selection(), Selection::Recommended, "back at every default is Recommended again");
        c.set("GA1", false);
        c.set("ZZ9", false);
        c.set("GL9", false);
        assert_eq!(c.args(), ["--keep-bug", "GA1"], "unknown and non-player ids change nothing");
        c.reset();
        assert_eq!(c, FixChoice::recommended());
    }

    #[test]
    fn settings_values_round_trip_and_unknown_ids_are_dropped() {
        let mut c = FixChoice::recommended();
        c.set("GU35", false);
        c.set("K7", false);
        let back = FixChoice::from_settings(c.original_bugs(), &c.off_ids(), &c.on_ids());
        assert_eq!(back, c);
        let odd = FixChoice::from_settings(false, &["gu35".into(), "ZZ9".into(), "GL9".into()], &["GA1".into()]);
        assert_eq!(odd.off_ids(), ["GU35"]);
        assert!(odd.on_ids().is_empty(), "a recommended fix in the opt-in list changes nothing");
        assert_eq!(FixChoice::from_settings(true, &["GA1".into()], &[]), FixChoice::original());
        assert!(valid_id_list("GA1, gp2,K7") && valid_id_list("") && !valid_id_list("GA1;rm") && !valid_id_list("../x"));
        assert_eq!(split_ids(" ga1 ,,GP2").collect::<Vec<_>>(), ["GA1", "GP2"]);
    }

    #[test]
    fn the_page_lists_every_player_switch_once_with_its_area_and_line() {
        let c = FixChoice::recommended();
        let rows = rows(&c);
        let ids: Vec<&str> = rows.iter().filter_map(|r| r.fix.map(|f| f.id)).collect();
        assert_eq!(ids.len(), player_fixes().count());
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "a fix is listed twice");
        assert!(!ids.contains(&"GL9"));
        for r in rows.iter().filter(|r| r.fix.is_some()) {
            let on = r.fix.unwrap().on_by_default();
            assert!(!r.line.is_empty());
            assert_eq!(r.checked, on, "{}", r.label);
            assert_eq!(r.recommended, if on { "On" } else { "Off" });
        }
        // headings: the areas, then Experimental, which says when it is empty
        let headings: Vec<&str> = rows.iter().filter(|r| r.fix.is_none() && !r.label.is_empty()).map(|r| r.label.as_str()).collect();
        assert_eq!(headings.first(), Some(&"Combat"));
        assert_eq!(headings.last(), Some(&fix_registry::EXPERIMENTAL_LABEL));
        assert!(rows.iter().any(|r| r.label == "GC2" && !r.checked));
        assert!(!rows.iter().any(|r| r.line == NO_EXPERIMENTAL));
        let mut opt_in = FixChoice::recommended();
        opt_in.set("GC2", true);
        assert_eq!(opt_in.args(), ["--fix-bug", "GC2"]);
        assert_eq!(FixChoice::from_settings(false, &[], &opt_in.on_ids()), opt_in);
    }
}
