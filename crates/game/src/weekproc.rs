// SPDX-License-Identifier: GPL-3.0-or-later
//! The week-processing box (window type 0x16, `WeekProcess_ctor` 0x766890, vtable 0x782700; docs/systems/ui.md
//! the streets button and the week-processing box), shown while the week's turns run when the organiser closes.
//!
//! - **Open**: `Organiser_close` 0x5FDDB0 (unless the game is being left, game `+0x16D0`) opens it with
//!   `Window_open`(100, 100, 0x8C, 100) and `WeekProcess_open` 0x766970: the text of 0x766D90 through
//!   `MessageBox_open` 0x4A5800 (modal, `+0x3C`) with no title and button set 9003 (no buttons), then
//!   `Window_center` 0x4A6010 (((screen w − client w) >> 1, (screen h − client h) >> 1)). The ctor sets the corner
//!   style `+0x44` = 3 (no close box), the step counter `+0x188` = 0, `+0x18C` = 1 (palette reload at step 0; the
//!   organiser clears it, 0x766E80) and `+0x190` = 0.
//! - **Steps**: `WeekProcess_update` 0x7669D0 runs one step per UI frame (`+0x188` += 1 at the end): 0 the set-up
//!   (`Players_assign_ai` 0x46AB20, 0x6686C0, FBI 0x4F4C60, police 0x57A260) and 0..3 `Gang_human_turn` of human gang
//!   i, 4..7 `Gang_ai_turn` of computer gang i − 4, 8 the goods ledgers (`+0x190` = 1: from here on the box is not
//!   drawn, 0x766E90 skips `MessageBox_draw` 0x4A5730), 9 `UI_enter_city` 0x738C50 (the clock runs again) and the
//!   close (`+0x34`). After each step the text is made again (0x766D90) and set with 0x4A5800 + `Window_center`.
//! - **Text** 0x766D90: "Waiting for computer gangsters:\n", then for every gang i still to come (i > step − 4),
//!   computer-controlled (`GangIsAi`) and playing (game byte `+0x20C + i`): "\n" and the gang's name `+0x2BC`.
//!
//! Here each step runs its own part (`Session::week_step`, `sim::week::run_week_processing_step`; run 35 N5, was
//! all at step 0): the box's text is made after the step that ran, as 0x766D90 does. Step 8's goods ledgers
//! (`GoodsLedger_reset` 0x41FA10 / `GoodsLedger_recalc_capacity` 0x41A1D0 per gang, `sim::goods_ledger`, run 35 N6)
//! run at the end of step 7 (`WeekOptions::goods_ledgers`; nothing else runs between them and the box is no longer
//! drawn from step 8), step 9 closes the box.

use crate::gfx::Art;
use crate::msgbox::MsgBox;
use crate::session::Session;

/// `Window_open`(x, y, client w, h) of `Organiser_close` 0x5FDDB0.
pub const OPEN: (i32, i32, i32, i32) = (100, 100, 0x8C, 100);
/// The button set of 0x4A5800 (no buttons).
const SET: i32 = 9003;
/// The step that sets `+0x190` (the box is drawn no more) and the last one (the close).
const HIDDEN: u32 = 8;
const LAST: u32 = 9;

/// The open box: its step counter `+0x188` (the next step to run) and whether the processing ran.
#[derive(Debug, Clone, Default)]
pub struct WeekProc {
    pub step: u32,
}

/// 0x766D90 after step `done` ran (`None`: at the open, as step 0): the waiting computer gangs.
pub fn text(s: &Session, done: Option<u32>) -> String {
    let w = &s.world;
    let mut t = String::from("Waiting for computer gangsters:\n");
    let first = done.map_or(-4, |d| d as i32 - 4);
    for i in 0..w.gang_count() {
        if (i as i32) > first && sim::week::gang_is_ai(w, i) && sim::week::gang_alive(w, i) {
            t.push('\n');
            let name = &sim::week::gang_data(w, i).f_2bc;
            t.extend(name.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)));
        }
    }
    t
}

impl WeekProc {
    /// `WeekProcess_open` 0x766970.
    pub fn open() -> WeekProc {
        WeekProc { step: 0 }
    }

    /// One `WeekProcess_update` 0x7669D0: the step's work (see the module doc). Returns (whether a step of the week
    /// processing ran, whether the box closed).
    pub fn update(&mut self, s: &mut Session) -> (bool, bool) {
        let ran = s.week_step(self.step);
        let closed = self.step >= LAST;
        self.step += 1;
        (ran, closed)
    }

    /// The box as drawn now (`None` once step 8 ran: 0x766E90 skips the draw): 0x4A5830's layout of the text,
    /// centred on the `screen`.
    pub fn msgbox(&self, art: &Art, s: &Session, screen: (i32, i32)) -> Option<MsgBox> {
        if self.step > HIDDEN {
            return None;
        }
        let done = self.step.checked_sub(1);
        let mut m = MsgBox::new(art, OPEN.0, OPEN.1, OPEN.2, 3, &text(s, done), SET);
        (m.x, m.y) = ((screen.0 - m.w) >> 1, (screen.1 - m.h) >> 1);
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts of 0x766D90 through the steps of a loaded game (Week 25.011: the player is gang 0; gang 3 is out of
    /// the game, so two computer gangs are listed), the processing at step 0 and the close after step 9.
    #[test]
    fn steps_and_texts() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let name = |s: &Session, i: usize| -> String { sim::week::gang_data(&s.world, i).f_2bc.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect() };
        let want = |s: &Session, after: i32| {
            let mut t = String::from("Waiting for computer gangsters:
");
            for i in (0..4).filter(|&i| i as i32 > after - 4 && sim::week::gang_is_ai(&s.world, i) && sim::week::gang_alive(&s.world, i)) {
                t += &format!("
{}", name(s, i));
            }
            t
        };
        let open = text(&s, None);
        assert_eq!(open, format!("Waiting for computer gangsters:

{}
{}", name(&s, 1), name(&s, 2)));
        let mut wp = WeekProc::open();
        assert!(s.processing_due);
        for k in 0..10u32 {
            let (ran, closed) = wp.update(&mut s);
            // steps 0..7 run the processing (0 the set-up + gang 0, then one gang a step), 8 / 9 the box's own
            assert_eq!(ran, k < 8, "step {k}");
            assert_eq!(closed, k == 9, "step {k}");
            assert_eq!(text(&s, Some(k)), want(&s, k as i32), "step {k}");
        }
        assert!(!s.processing_due);
        // gang i leaves the list with its own step 4 + i: gang 1 after step 5, gang 2 after step 6
        assert_eq!(text(&s, Some(5)), format!("Waiting for computer gangsters:

{}", name(&s, 2)));
        assert_eq!(text(&s, Some(6)), "Waiting for computer gangsters:
");
    }
    /// The processing in the box's steps (one per frame) leaves the same world as the whole processing at once
    /// (`sim::tick::week_turn::week_processing`): same random state and objects.
    #[test]
    fn steps_equal_the_whole_processing() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let Some(mut a) = crate::testdata::session(&g, "Week 25.011") else { return };
        let Some(mut b) = crate::testdata::session(&g, "Week 25.011") else { return };
        let mut wp = WeekProc::open();
        while !wp.update(&mut a).1 {}
        assert!(b.processing_due);
        b.processing_due = false;
        b.world.clear_hot_spots();
        sim::last_week_report::clear_entries(&mut b.world);
        let opts = b.opts;
        sim::tick::week_turn::week_processing(&mut b.world, &mut b.tick, &opts);
        assert_eq!(format!("{:?}", a.world.rng), format!("{:?}", b.world.rng));
        assert_eq!(a.world.objects.len(), b.world.objects.len());
        assert!(format!("{:?}", a.world.objects) == format!("{:?}", b.world.objects), "objects differ");
        assert!(a.proc_step.is_none() && a.proc_marks.is_none());
    }
}
