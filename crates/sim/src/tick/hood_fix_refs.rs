// SPDX-License-Identifier: GPL-3.0-or-later
//! The gangster's reference repair every 64 ticks (`Hood1C_tick` 0x4C3EBC..0x4C3EEB, docs/systems/tick_stubs.md):
//! when `(counter + 0x10) & 0x3F == 0`, `Hood_week_fix_refs` 0x6F9680 on the gangster himself, then slot `+0x54`
//! of every hood of his squad `+0x114` (a 0x1D: 0x6F9680 again, vtable 0x781878).
//!
//! Since run 9 both are the weekly rules of [`crate::fix_refs_people`] (EmuCall goldens of 0x5A41B0, 0x5DD6B0,
//! 0x462590 there): [`crate::fix_refs_people::hood_fix`] (hood-base step = civilian step — seen list `+0x2C..`
//! with the skip-after-remove quirk, sender `+0x48`, held `+0x68`, current route `+0x54` dropped when its target is
//! gone (0x568E80) —, `RouteList_drop_dead` 0x5698C0 on the queue `+0x88`, `+0x78` strict, `+0xA4`; then `+0xC0` /
//! `+0xBC` follow a replaced target) and [`crate::fix_refs_people::slot54`] for the squad hoods by class.

use crate::fix_refs_people::{self, PeopleFix};
use crate::world::{ObjId, World};

/// The every-64-ticks step of `Hood1C_tick`: 0x6F9680 on the gangster `g`, then slot `+0x54` of each squad hood
/// (`+0x114`, the World's `hoods` list; removed ones skipped). The caller must have the gangster stored in the
/// World (his current route `+0x54` may be deleted here).
pub fn gangster_tick_fix(w: &mut World, g: ObjId) -> PeopleFix {
    let mut f = PeopleFix::default();
    fix_refs_people::hood_fix(w, g, &mut f);
    for h in w.obj(g).child_list("hoods").to_vec() {
        if h.index() >= w.objects.len() || w.is_removed(h) {
            continue;
        }
        fix_refs_people::slot54(w, h, &mut f);
    }
    f
}
