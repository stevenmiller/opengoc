// SPDX-License-Identifier: GPL-3.0-or-later
//! Both Advanced pages share one selection. Recommended uses each row's default.
//! Original turns both pages off; changing a row from there keeps the other rows off.
//! Registry IDs travel through fixes_off / fixes_on. Wheel zoom keeps its own setting and flag.

use std::collections::BTreeSet;

use fix_registry::{Fix, Group, Kind, FIXES, FULL_INTELLIGENCE, INCIDENT_BOOK};

pub const WHEEL: Fix = fix_registry::extra(true, "Mouse wheel zoom", Group::Interface,
    "Zoom between map views at the pointer, including on the organiser's maps.");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Fixes,
    Extras,
}

impl Page {
    fn includes(self, f: &Fix) -> bool {
        (f.kind == Kind::Extra) == (self == Self::Extras)
    }
}

fn row_for(id: &str) -> Option<&'static Fix> {
    if id == WHEEL.id { Some(&WHEEL) } else { fix_registry::find(id).filter(|f| f.player_switch()) }
}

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
    pub fn from_settings(original: bool, off: &[String], on: &[String], wheel_zoom: bool) -> FixChoice {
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
        let mut choice = FixChoice { original: false, off: pick(off, false), on: pick(on, true) };
        // Never revive a dormant cheat when the player enables the book later.
        if !choice.on.contains(INCIDENT_BOOK) { choice.on.remove(FULL_INTELLIGENCE); }
        choice.set(WHEEL.id, wheel_zoom);
        choice
    }

    /// The settings file's `original_bugs`.
    pub fn original_bugs(&self) -> bool {
        self.original
    }

    /// The settings file's `fixes_off` (recommended fixes turned off), in id order.
    pub fn off_ids(&self) -> Vec<String> {
        self.off.iter().filter(|&&id| id != WHEEL.id).map(|s| s.to_string()).collect()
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
        let Some(f) = row_for(id) else { return false };
        self.enabled(f)
    }

    fn enabled(&self, f: &Fix) -> bool {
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
        let Some(f) = row_for(id) else { return };
        if self.is_on(f.id) == enabled {
            return;
        }
        if self.original {
            self.original = false;
            self.off = player_fixes().chain([&WHEEL]).filter(|f| f.on_by_default()).map(|f| f.id).collect();
            self.on.clear();
        }
        // Checking the cheat also checks its parent. The reverse is never true.
        if f.id == FULL_INTELLIGENCE && enabled { self.on.insert(INCIDENT_BOOK); }
        if f.id == INCIDENT_BOOK && !enabled { self.on.remove(FULL_INTELLIGENCE); }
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

    /// Compare actual ticks, not just the override lists: Original leaves both lists empty.
    fn differs(&self, f: &Fix) -> bool {
        self.enabled(f) != f.on_by_default()
    }

    /// How many player switches differ from their recommended state.
    pub fn changed(&self) -> usize {
        self.changed_on(Page::Fixes) + self.changed_on(Page::Extras)
    }

    pub fn changed_on(&self, page: Page) -> usize {
        player_fixes().chain([&WHEEL]).filter(|f| page.includes(f) && self.differs(f)).count()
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

    pub fn short_summary(&self) -> String {
        match self.selection() {
            Selection::Custom => format!("Custom ({} changed)", self.changed()),
            s => s.label().to_owned(),
        }
    }

    pub fn summary(&self, page: Page) -> String {
        let count = self.changed_on(page);
        if count == 0 {
            "Using the recommended set".into()
        } else {
            format!("{count} changed from recommended")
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
    /// The recommendation, plus the player's setting when different (also readable without colour).
    pub recommended: &'static str,
    pub checked: bool,
    pub changed: bool,
}

/// The note under the Experimental heading.
pub const EXPERIMENTAL_NOTE: &str = "Opt-in fixes whose intended behavior is not certain. Off unless you tick them.";
/// The Experimental group's row when this build has no experimental fix.
pub const NO_EXPERIMENTAL: &str = "No experimental fixes in this version.";

/// The page's rows for a choice: each area's heading and fixes, then the Experimental heading and its fixes (or a
/// line saying there are none).
pub fn rows(choice: &FixChoice) -> Vec<FixRow> {
    visible_rows(choice, Page::Fixes, false)
}

/// The changed-only view omits empty groups, including Experimental.
pub fn visible_rows(choice: &FixChoice, page: Page, only_changed: bool) -> Vec<FixRow> {
    let mut out = Vec::new();
    for (name, mut fixes) in fix_registry::player_groups(FIXES) {
        let experimental = name == fix_registry::EXPERIMENTAL_LABEL;
        if page == Page::Extras && name == Group::Interface.label() {
            fixes.push(&WHEEL);
        }
        fixes.retain(|f| page.includes(f) && (!only_changed || choice.differs(f)));
        if fixes.is_empty() && (only_changed || !experimental || page == Page::Extras) {
            continue;
        }
        out.push(FixRow {
            fix: None,
            label: name.to_string(),
            line: if experimental { EXPERIMENTAL_NOTE.to_string() } else { String::new() },
            recommended: "",
            checked: false,
            changed: false,
        });
        if experimental && fixes.is_empty() {
            out.push(FixRow { fix: None, label: String::new(), line: NO_EXPERIMENTAL.to_string(), recommended: "", checked: false, changed: false });
        }
        for f in fixes {
            let changed = choice.differs(f);
            out.push(FixRow {
                fix: Some(f),
                label: f.id.to_string(),
                line: f.line.to_string(),
                recommended: match (f.on_by_default(), changed) {
                    (true, false) => "On",
                    (false, false) => "Off",
                    (true, true) => "On (yours: Off)",
                    (false, true) => "Off (yours: On)",
                },
                checked: choice.enabled(f),
                changed,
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
        assert_eq!(c.summary(Page::Fixes), "Using the recommended set");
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
        assert_eq!(c.short_summary(), format!("Custom ({} changed)", recommended_ids().len()));
        // the box from Custom selects Original behavior; from there it goes back to Recommended
        c.set_original(true);
        assert_eq!(c.short_summary(), "Original behavior");
        c.set_original(false);
        assert_eq!(c, FixChoice::recommended());
    }

    #[test]
    fn diplomacy_extras_can_be_selected_separately() {
        for id in ["GU56", "GU57"] {
            let mut choice = FixChoice::recommended();
            let rows = visible_rows(&choice, Page::Extras, false);
            assert!(!rows.iter().find(|r| r.label == id).unwrap().checked);
            choice.set(id, true);
            assert_eq!(choice.args(), ["--fix-bug", id]);
        }
    }

    #[test]
    fn private_intelligence_is_an_explicit_extra_with_a_visible_parent() {
        let mut choice = FixChoice::recommended();
        let rows = visible_rows(&choice, Page::Extras, false);
        let cheat = rows.iter().find(|r| r.label == FULL_INTELLIGENCE).unwrap();
        assert!(!cheat.checked && cheat.line.contains("CHEAT") && cheat.line.contains("debugging"));
        assert!(!choice.is_on(INCIDENT_BOOK));
        choice.set(INCIDENT_BOOK, true);
        assert_eq!(choice.args(), ["--fix-bug", "GU50"]);
        choice.set(FULL_INTELLIGENCE, true);
        assert_eq!(choice.changed_on(Page::Extras), 2);
        assert_eq!(choice.args(), ["--fix-bug", "GU50,GU51"]);
        assert_eq!(FixChoice::from_settings(false, &[], &choice.on_ids(), true), choice);
        choice.set(INCIDENT_BOOK, false);
        assert_eq!(choice, FixChoice::recommended());
        choice.set(FULL_INTELLIGENCE, true);
        assert!(choice.is_on(INCIDENT_BOOK));
        choice.set(FULL_INTELLIGENCE, false);
        assert_eq!(choice.args(), ["--fix-bug", "GU50"]);
        choice.set(FULL_INTELLIGENCE, true);
        choice.set_original(true);
        assert!(!choice.is_on(FULL_INTELLIGENCE));
        choice.reset();
        assert!(choice.args().is_empty());
        let mut stale = FixChoice::from_settings(false, &[], &["GU51".into()], true);
        stale.set(INCIDENT_BOOK, true);
        assert_eq!(stale.args(), ["--fix-bug", "GU50"]);
    }

    #[test]
    fn custom_choices_and_reset() {
        let mut c = FixChoice::recommended();
        c.set("ga1", false);
        c.set("GP2", false);
        c.set("GP2", false);
        assert_eq!(c.selection(), Selection::Custom);
        assert_eq!(c.changed(), 2);
        assert_eq!(c.summary(Page::Fixes), "2 changed from recommended");
        assert_eq!(c.short_summary(), "Custom (2 changed)");
        // registry order: GA1 comes before GP2
        assert_eq!(c.args(), ["--keep-bug", "GA1,GP2"]);
        c.set("GP2", true);
        assert_eq!(c.args(), ["--keep-bug", "GA1"]);
        assert_eq!(c.summary(Page::Fixes), "1 changed from recommended");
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
    fn changed_rows_include_both_directions_and_only_their_headings() {
        let mut c = FixChoice::recommended();
        assert_eq!(c.changed(), 0);
        assert!(visible_rows(&c, Page::Fixes, true).is_empty());
        c.set("GC1", false);
        c.set("GC2", true);
        assert_eq!(c.changed(), 2);
        let filtered = visible_rows(&c, Page::Fixes, true);
        let labels: Vec<_> = filtered.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Combat", "GC1", fix_registry::EXPERIMENTAL_LABEL, "GC2"]);
        assert_eq!(filtered[1].recommended, "On (yours: Off)");
        assert_eq!(filtered[3].recommended, "Off (yours: On)");
        assert_eq!(filtered[2].line, EXPERIMENTAL_NOTE);
        assert!(filtered.iter().all(|r| r.changed == r.fix.is_some()));
        assert_eq!(rows(&c).iter().filter(|r| r.changed).count(), c.changed());
        c.set("GC1", true);
        assert_eq!(visible_rows(&c, Page::Fixes, true), &filtered[2..]);
        c.reset();
        assert!(rows(&c).iter().all(|r| !r.changed));
        assert_eq!(c.changed(), 0);
    }

    #[test]
    fn extras_filter_count_original_and_reset_include_the_wheel() {
        let mut c = FixChoice::original();
        assert!(visible_rows(&c, Page::Extras, false).iter().all(|r| !r.checked));
        c.set("GU40", true);
        assert!(!c.is_on(WHEEL.id));
        c.reset();
        c.set(WHEEL.id, false);
        c.set("GU40", true);
        assert_eq!(c.changed_on(Page::Extras), 2);
        assert_eq!(c.changed_on(Page::Fixes), 0);
        let filtered = visible_rows(&c, Page::Extras, true);
        assert_eq!(filtered.iter().filter_map(|r| r.fix.map(|f| f.id)).collect::<Vec<_>>(), ["GU40", WHEEL.id]);
        assert_eq!(c.args(), ["--fix-bug", "GU40"]);
        assert!(c.off_ids().is_empty());
        c.reset();
        assert!(c.is_on(WHEEL.id) && !c.is_on("GU40"));
    }

    #[test]
    fn gu46_is_an_opt_in_under_individual_fixes_experimental() {
        let mut c = FixChoice::recommended();
        assert!(!c.is_on("GU46"));
        assert!(!FixChoice::original().is_on("GU46"));
        c.set("GU46", true);
        let changed = visible_rows(&c, Page::Fixes, true);
        assert_eq!(changed.len(), 2);
        assert_eq!(changed[0].label, fix_registry::EXPERIMENTAL_LABEL);
        assert_eq!(changed[1].label, "GU46");
        assert!(changed[1].checked);
        assert!(visible_rows(&c, Page::Extras, true).is_empty());
        assert_eq!(c.args(), ["--fix-bug", "GU46"]);
    }

    #[test]
    fn original_only_marks_fixes_recommended_on() {
        let c = FixChoice::original();
        let n = c.changed_on(Page::Fixes);
        assert_eq!(c.changed(), recommended_ids().len() + 1);
        assert_eq!(c.summary(Page::Fixes), format!("{n} changed from recommended"));
        assert!(rows(&c).iter().all(|r| r.changed == r.fix.is_some_and(|f| f.on_by_default())));
        assert_eq!(visible_rows(&c, Page::Fixes, true).iter().filter(|r| r.fix.is_some()).count(), n);
    }

    #[test]
    fn settings_values_round_trip_and_unknown_ids_are_dropped() {
        let mut c = FixChoice::recommended();
        c.set("GU35", false);
        c.set("K7", false);
        let back = FixChoice::from_settings(c.original_bugs(), &c.off_ids(), &c.on_ids(), true);
        assert_eq!(back, c);
        let odd = FixChoice::from_settings(false, &["gu35".into(), "ZZ9".into(), "GL9".into()], &["GA1".into()], true);
        assert_eq!(odd.off_ids(), ["GU35"]);
        assert!(odd.on_ids().is_empty(), "a recommended fix in the opt-in list changes nothing");
        assert_eq!(FixChoice::from_settings(true, &["GA1".into()], &[], true), FixChoice::original());
        assert!(valid_id_list("GA1, gp2,K7") && valid_id_list("") && !valid_id_list("GA1;rm") && !valid_id_list("../x"));
        assert_eq!(split_ids(" ga1 ,,GP2").collect::<Vec<_>>(), ["GA1", "GP2"]);
    }

    #[test]
    fn the_page_lists_every_player_switch_once_with_its_area_and_line() {
        let c = FixChoice::recommended();
        let rows = rows(&c);
        let extras = visible_rows(&c, Page::Extras, false);
        assert!(extras.iter().filter_map(|r| r.fix).all(|f| f.kind == Kind::Extra));
        assert!(rows.iter().filter_map(|r| r.fix).all(|f| f.kind != Kind::Extra));
        let ids: Vec<&str> = rows.iter().chain(&extras).filter_map(|r| r.fix.map(|f| f.id)).collect();
        assert_eq!(ids.len(), player_fixes().count() + 1);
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
        assert!(!rows.iter().any(|r| r.line == NO_EXPERIMENTAL));
        for id in ["GC2", "GC5"] {
            assert!(rows.iter().any(|r| r.label == id && !r.checked));
            let mut opt_in = FixChoice::recommended();
            opt_in.set(id, true);
            assert_eq!(opt_in.args(), ["--fix-bug", id]);
            assert_eq!(FixChoice::from_settings(false, &[], &opt_in.on_ids(), true), opt_in);
        }
    }
}
