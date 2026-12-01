// SPDX-License-Identifier: GPL-3.0-or-later
//! `LastWeekReport_week` 0x43BDA0 (helper "run10_weekly"): the last-week report's part of `Week_fix_references`
//! 0x6635D0, run after the gangs' slot `+0x54` and before the game lists (docs/systems/object_lifecycle.md).
//!
//! The report (chunk 18, `g_last_week_report` 0x7C0038) keeps its entries in a main list (`+0x43C` head, entry
//! `+0x14/+0x18`) and a kind filter (`ReportFilter_select` 0x439A50: entries of one kind linked through
//! `+0x1C/+0x20`, head `+0x444`, count `+0x42C`, cursor `+0x430`). The function selects four kinds in turn:
//!
//! 1. kind 0: `ReportObject_fix_ref` 0x567490 on the entry's report object (`[entry+8]+0`);
//! 2. kind 2: the same when the entry has an object;
//! 3. kind 9: the crime event of the entry (`[[entry+8]+4]` = event, its `+0x08` = id) is looked up with
//!    `Type21_event_by_id` 0x5785E0 (police) then `Type22_event_by_id` 0x4F79D0 (FBI); when neither finds it the
//!    entry is removed (`Report_remove_entry` 0x437B50) and the walk **restarts at the first kind-9 entry with its
//!    counter set to 1** (the loop's `++` follows the reset to 0), so after a removal the last kind-9 entry of the
//!    shortened list is not looked at this week (original quirk, see [`kind9_removals`]);
//! 4. kind 4: 0x567490 on the entry's object.
//!
//! Kind 7 entries (which also own a report object) are not visited. 0x567490 changes the object's reference
//! `+0x18` only when its target was replaced (life state 3): it follows the id with `Game_object_by_id` 0x664E30
//! (NULL when not found); a target that is merely dead is kept (unlike the usual slot `+0x54` fix-up).
//! No random numbers are drawn. EmuCall golden: `tests/last_week_report_golden.rs`.

use crate::fix_refs::{lookup_self, state};
use crate::lifecycle::STATE_REPLACED;
use crate::world::{Lookup, Ref, World};

/// Indices (into the kind-9 entries, in list order) that the kind-9 pass removes, given whether each entry's
/// event is still found. Reproduces the restart of the original loop: after a removal the walk starts again at
/// the first kind-9 entry, but with its counter at 1, so it looks at one entry fewer than are left.
pub fn kind9_removals(found: &[bool]) -> Vec<usize> {
    // Live kind-9 entries, as indices into `found`.
    let mut list: Vec<usize> = (0..found.len()).collect();
    let mut removed = Vec::new();
    let mut count = list.len();
    let mut cursor = 0usize; // position in `list`
    let mut i = 0usize;
    while i < count {
        let e = list[cursor];
        if !found[e] {
            removed.push(e);
            list.remove(cursor);
            count = list.len();
            cursor = 0;
            i = 1; // local_4 = 0, then the loop's ++
        } else {
            // ReportFilter_next 0x43A330: stays on the last entry (bounded by the counter anyway).
            if cursor + 1 < list.len() {
                cursor += 1;
            }
            i += 1;
        }
    }
    removed
}

/// `ReportObject_fix_ref` 0x567490 on one reference: `None` = NULL (kept), alive / dead targets are kept, a
/// replaced target (state 3) is followed by its id (`Game_object_by_id`, `None` when not found).
fn object_ref_fix(w: &World, r: Ref) -> Ref {
    match r.obj() {
        Some(o) if state(w, o) == STATE_REPLACED => lookup_self(w, o).map_or(Ref::Null, Ref::To),
        _ => r,
    }
}

/// What [`last_week_report_update`] changed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReportFix {
    /// Report-object references (kinds 0, 2, 4) that followed a replaced target.
    pub followed: u32,
    /// Kind-9 entries removed (their crime event is no longer in the police / FBI lists).
    pub removed: u32,
    /// Kind-9 entries whose event is gone but that the quirk left for next week.
    pub left_dead: u32,
}

/// The event id of a kind-9 entry's link: the target's `+0x08`, or the stored id when it did not resolve
/// (the original would read through a NULL pointer then). Not reachable (run 48 d): the event pointer is NULL only
/// after loading a save whose entry names a freed event (load lookup 0x666B80). Events are freed only by
/// `Police_week` 0x56D5E0 / `Fbi_week` 0x4F4340 in the week end (and `Type21_dtor` 0x56C470 at tear-down), and every
/// entry is freed by `LastWeekReport_clear_entries` 0x437D70 at the streets button (`Organiser_close` 0x5FDDB0),
/// before the next 0x43BDA0; saves (also the autosave 0x7041E0, Organiser_update state 6) are written in the
/// organiser, so a stale entry loaded from one is cleared before any week end.
fn kind9_event_id(w: &World, r: Ref) -> Option<u32> {
    match r {
        Ref::To(o) => w.obj(o).game_id,
        Ref::Unresolved { id, .. } => Some(id),
        Ref::Null => None,
    }
}

/// `LastWeekReport_week` 0x43BDA0 on the World's report (`game.report` + the `report.*` game links).
pub fn last_week_report_update(w: &mut World) -> ReportFix {
    let mut out = ReportFix::default();
    // Passes 1, 2, 4 (kinds 0, 2, 4): they do not interact with pass 3, which only removes kind-9 entries.
    for l in 0..w.game_links.len() {
        let link = &w.game_links[l];
        if link.field != "report.object" {
            continue;
        }
        let k = link.at[0] as usize;
        let kind = w.game.report.entries.get(k).map(|e| e.kind);
        if !matches!(kind, Some(0 | 2 | 4)) {
            continue;
        }
        let new = object_ref_fix(w, link.target);
        if new != w.game_links[l].target {
            w.game_links[l].target = new;
            out.followed += 1;
        }
    }
    // Pass 3 (kind 9).
    let k9: Vec<usize> = (0..w.game.report.entries.len()).filter(|&k| w.game.report.entries[k].kind == 9).collect();
    let found: Vec<bool> = k9
        .iter()
        .map(|&k| {
            let r = w.game_links.iter().find(|l| l.field == "report.kind9" && l.at[0] == k as u32).map(|l| l.target);
            match r.and_then(|r| kind9_event_id(w, r)) {
                Some(id) => w.find(id, Lookup::EventOf21).or_else(|| w.find(id, Lookup::EventOf22)).is_some(),
                None => false, // NULL event pointer: not reachable, see kind9_event_id
            }
        })
        .collect();
    let mut rem: Vec<usize> = kind9_removals(&found).into_iter().map(|j| k9[j]).collect();
    out.removed = rem.len() as u32;
    out.left_dead = found.iter().filter(|f| !**f).count() as u32 - out.removed;
    rem.sort_unstable();
    for &k in rem.iter().rev() {
        remove_entry(w, k);
    }
    out
}

/// `LastWeekReport_clear_entries` 0x437D70 (from `Map_clear_hot_spots` 0x602E80, i.e. `Organiser_close` 0x5FDDB0 at
/// the streets button): every entry of the main list `+0x43C` freed (`Report_remove_entry` 0x437B50), the list heads
/// `+0x43C..+0x448` (main and kind filter) and the filter cursor `+0x430` = 0. The 8-byte records `+0x00`, the
/// history `+0x20` and `+0x320 / +0x324` are kept. So the week's newspaper (built from the entries at the week's end)
/// holds only what happened since the last streets button (run 33 G; Ghidra copy 17).
pub fn clear_entries(w: &mut World) {
    w.game.report.entries.clear();
    // the entries' references (report.object / report.kind9 / report.pair are all indexed by entry)
    w.game_links.retain(|l| !l.field.starts_with("report."));
    // the filter links are gone: no saved (x, y) header (the writer then stores x = count)
    w.game.report.x = None;
    w.game.report.y = None;
}

/// Removes report entry `k` with its game links (later entries' links move down by one).
fn remove_entry(w: &mut World, k: usize) {
    w.game.report.entries.remove(k);
    let k = k as u32;
    w.game_links.retain(|l| !(l.field.starts_with("report.") && l.at[0] == k));
    for l in &mut w.game_links {
        if l.field.starts_with("report.") && l.at[0] > k {
            l.at[0] -= 1;
        }
    }
    // The saved header x / y is the kind-filter state (writer 0x437510: x = leading entries with no filter link
    // `+0x1C`, y = kind of entry x); kept as loaded, y only while x < count, so the writer stays consistent.
    // No play effect (run 48 d): `ReportFilter_select` 0x439A50 rebuilds `+0x1C/+0x20` of every entry and
    // `+0x42C/+0x444/+0x448/+0x430` from scratch, and 0x43BDA0 selects before each pass. The exact x at save
    // time is a file-format detail (formats write_chunks.rs).
    let r = &mut w.game.report;
    if let Some(x) = r.x {
        if (x as i32) >= r.entries.len() as i32 && r.y.is_some() {
            r.y = None;
        }
    }
    if r.entries.is_empty() {
        r.x = None;
        r.y = None;
    }
}

#[cfg(test)]
mod tests {
    use super::kind9_removals;

    #[test]
    fn restart_quirk() {
        assert_eq!(kind9_removals(&[true, true]), Vec::<usize>::new());
        assert_eq!(kind9_removals(&[false, false, false]), vec![0, 1]);
        assert_eq!(kind9_removals(&[true, false, false]), vec![1]);
        assert_eq!(kind9_removals(&[false]), vec![0]);
        assert_eq!(kind9_removals(&[true, true, false]), vec![2]);
    }
}
