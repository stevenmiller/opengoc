// SPDX-License-Identifier: GPL-3.0-or-later
//! The lieutenants' two unsaved week bytes (run 30 I; [`World::lieutenant_week_flags`]).
//!
//! - `+0x17A` ([`World::LT_RESCHEDULE`]) = 1: by `Lieutenant_schedule_cleanup` 0x494D50 for a schedule slot whose
//!   person is not alive and whose id (0x664E30) names one dead or arrested; by `Lieutenant_die` 0x496FF0 on
//!   himself; on the hood's lieutenant `+0xC0` by `Hood_die` 0x6F84B0 and `Hood_arrest` 0x6F8F90 (the base; the
//!   decompiler's 0x6F8FB4 is a split of it) when the hood's `+0xB8` bit 0 is set.
//! - `+0x280` ([`World::LT_ARRESTED`]) = 1: by 0x494D50 for a slot whose person is alive and arrested.
//! - Read only by the plan walk of `Lieutenant_report_orders` 0x49B700: a plan not started (`+0x54` = 0) with a
//!   type gives result 4 with `+0x17A`, else 7 with `+0x280`, else 2.
//! - Cleared by `Lieutenant_week` 0x48E140 right after vt `+0x160` (0x49B700), and by the ctor (so 0 after a load).

use super::{ObjData, ObjId, World};

impl World {
    /// `+0x17A` in [`World::lieutenant_week_flags`].
    pub const LT_RESCHEDULE: u8 = 1;
    /// `+0x280` in [`World::lieutenant_week_flags`].
    pub const LT_ARRESTED: u8 = 2;

    /// Sets `bit` (`LT_RESCHEDULE` / `LT_ARRESTED`) of lieutenant `lt`.
    pub fn lt_flag_set(&mut self, lt: ObjId, bit: u8) {
        *self.lieutenant_week_flags.entry(lt).or_insert(0) |= bit;
    }

    /// Whether `bit` of lieutenant `lt` is set.
    pub fn lt_flag(&self, lt: ObjId, bit: u8) -> bool {
        self.lieutenant_week_flags.get(&lt).is_some_and(|f| f & bit != 0)
    }

    /// 0x48E140 after the report virtual: both bytes = 0.
    pub fn lt_flags_clear(&mut self, lt: ObjId) {
        self.lieutenant_week_flags.remove(&lt);
    }

    /// The part shared by `Hood_die` 0x6F84B0 and `Hood_arrest` 0x6F8F90: the hood's lieutenant `+0xC0` gets
    /// `+0x17A` = 1 when the hood's `+0xB8` bit 0 is set.
    pub fn lt_flag_from_hood(&mut self, hood: ObjId) {
        let b8 = match &self.obj(hood).data {
            ObjData::Hood(h) => h.bits_b8,
            ObjData::T1C(t) => t.base.bits_b8,
            ObjData::T1F(t) => t.base.base.bits_b8,
            _ => return,
        };
        if b8 & 1 == 0 {
            return;
        }
        let lt = self.obj(hood).links.iter().find(|l| l.field == "+0xC0").and_then(|l| l.target.obj());
        if let Some(lt) = lt {
            self.lt_flag_set(lt, Self::LT_RESCHEDULE);
        }
    }
}
