// SPDX-License-Identifier: GPL-3.0-or-later
//! Retry Order for the accountant's and the lawyer's orders (run 35 N2; 0x4AF560 card modes 2 / 3 -> 0x5B9A00 ->
//! `Org_jobcard_confirm` 0x5B9C00).
//!
//! 0x4AF490 enables Retry Order on a Last Week's Orders card of an Audit (0x24) or a lawyer order (0x26..0x29) as
//! on any other (it has no test for them), and 0x4AF560 sets the card mode `+0x3170` = 2 / 3 for them. 0x5B9C00
//! then gives the entry's copy (reports.rs [`super::reports::retry_head`]):
//! - **mode 2**: `Accountant_give_order` 0x4C0390 on the accountant `+0x371C`: an equal order queued already ->
//!   the repeat-order question (`+0x3178`; Yes 0x5BC030
//!   confirms without a second give, No leaves the order queued as the Audit card's own box does); not taken (the
//!   result 0) -> 0x5BBEE0(0, sex) (no speech sample); else the badge `+0x3728` = 0x602FE0(game `+0x86E8`);
//! - **mode 3**: `Lawyer_job_add` 0x760A70 on the lawyer `+0x3904` (the same box for an equal job; it is added
//!   all the same), then `Lawyer_jobs_check` 0x760880: negative -> the job removed (0x760BF0) and 0x5BBEE0(code,
//!   sex); else the badge `+0x3910` and Go straight (0x27) ends the game (game `+0x16D0` = 4, 0x667D10).
//!
//! A give that worked clears the entry's flag bit 0 (0x5B9C00's tail with the placement off and the rolodex card
//! shown), so its Retry Order turns disabled. Without an accountant / lawyer the original calls 0x4C0390 / 0x760A70
//! on a null object (`this` from `+0x371C` / `+0x3904`, disassembly 0x5B9CAF / 0x5B9E08) and crashes on the null
//! page (bug GU11, run 35 N3); here nothing happens.

use super::confirm::Ask;
#[cfg(test)]
use super::confirm::Slot;
use super::reports::{retry_done, retry_head};
use super::{player_gang, Organiser, Session};
use sim::order_issue as oi;
use sim::world::ObjId;

impl Organiser {
    /// The the repeat box box of 0x5B9C00 (`+0x3178`) is up.
    #[cfg(test)]
    pub(super) fn box_up_3178(&self) -> bool {
        self.boxes.iter().any(|b| b.slot == Slot::H3178)
    }

    /// Retry Order of entry `k` in card mode 2 (`law` false: Audit) or 3 (a lawyer order).
    pub(super) fn retry_staff(&mut self, s: &mut Session, k: usize, law: bool) {
        let g = player_gang(s);
        let Some(staff) = s.world.obj(g).child_list(if law { "t1b" } else { "t1a" }).first().copied() else { return };
        // a multiplayer game: the same give on the host (commands.rs `RetryStaff`)
        crate::organiser::net(crate::multiplayer::commands::Org::RetryStaff { entry: k as u16, law });
        let Some((mut head, target)) = s.with_serial(|w, n| retry_head(w, k, n)) else { return };
        if !law {
            let r = s.with_serial(|w, n| sim::tick::accountant_orders::give_order(w, staff, &mut head, target, n));
            if !r.queued {
                self.acc.badge = 0;
                self.msg = "The accountant cannot do that.".into();
                return;
            }
            if r.duplicate {
                self.open_box(Ask::AgainStaff { k, law, staff, handle: 0 }, super::audit_card::again_text(), super::confirm::W_BEGIN, 4, None);
                return;
            }
            self.retry_staff_yes(s, k, law, staff, 0);
        } else {
            let r = s.with_serial(|w, n| oi::lawyer_give(w, staff, &mut head, target, n));
            if r.duplicate {
                self.open_box(Ask::AgainStaff { k, law, staff, handle: r.handle }, super::audit_card::again_text(), super::confirm::W_BEGIN, 4, None);
                return;
            }
            self.retry_staff_yes(s, k, law, staff, r.handle);
        }
    }

    /// The give's second half (also the box's Yes, 0x5BC030: `+0x3174` = 1, no second give).
    pub(super) fn retry_staff_yes(&mut self, s: &mut Session, k: usize, law: bool, staff: ObjId, handle: u32) {
        if !law {
            // `+0x3728` = 0x602FE0(game `+0x86E8`), as the Audit card's Confirm (audit_card.rs)
            self.acc.badge = super::accountant::rank_of_time(12_000);
            retry_done(&mut s.world, k);
            self.msg = "Audit order given.".into();
            return;
        }
        let gi = s.player();
        let code = oi::lawyer_check_player(&mut s.world, gi, staff);
        if code < 0 {
            oi::lawyer_job_remove(&mut s.world, staff, handle);
            if let Some(n) = super::jobcard::give_sample(code) {
                self.voice = Some((n, super::law_card::person_sex_female(&s.world, staff)));
            }
            self.msg = "The lawyer cannot do that.".into();
            return;
        }
        // the job just added is the last of `+0xF0`
        let is_go_straight = matches!(&s.world.obj(staff).data, sim::world::ObjData::T1B(p) if p.items.last().is_some_and(|it| it.head.f_10 == 0x27));
        if is_go_straight {
            if crate::multiplayer::commands::capturing() {
                // a multiplayer game: this player's game ends, the computer takes the gang over (multiplayer.rs
                // `Driver::go_straight`)
                self.msg = super::law_card::STRAIGHT_MP.into();
                return;
            }
            // Go straight: game `+0x16D0` = 4 and 0x667D10, the game over (law_card.rs)
            s.game_over = crate::gameover::week_end(&mut s.world, Some(4), &mut s.hof_rank);
            self.msg = "Your gang goes straight.".into();
            return;
        }
        retry_done(&mut s.world, k);
        self.msg = "Lawyer order given.".into();
    }
}

#[cfg(test)]
mod tests {
    use super::super::reports::{last_week_entries, retry_ok};
    use super::super::{Btn, Page};
    use super::*;
    use crate::gfx::{Art, Frame};
    use formats::save::report::EntryData;
    use sim::world::{ObjData, Ref, World};

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    /// Entry `k` turned into an unfinished order of `kind` on `target` (result 4, flag bit 0 as every copy has).
    fn make_entry(w: &mut World, k: usize, kind: u8, target: Option<ObjId>) {
        if let EntryData::WithList { object, v4, .. } = &mut w.game.report.entries[k].data {
            object.b_c = kind;
            *v4 = 4;
            let f = sim::orders::OrderFlags::from_saved(object.flags).0 | 1;
            object.flags = sim::tick::people::order_flags_to_saved(f);
        }
        w.game_links.retain(|l| !(l.field == "report.object" && l.at[0] == k as u32));
        if let Some(t) = target {
            w.game_links.push(sim::world::Link { field: "report.object", at: [k as u32, 0, 0], target: Ref::To(t) });
        }
    }

    fn retry_at(o: &mut Organiser, f: &mut Frame, art: &Art, s: &mut Session, i: usize, k: usize) -> bool {
        o.rep.cur = i;
        o.draw(f, art, s);
        let Some(&(x, y, w, h, _)) = o.buttons.iter().rev().find(|b| b.4 == Btn::Rep(super::super::reports::RepBtn::Retry(k))) else { return false };
        o.click(s, x + w / 2, y + h / 2);
        o.release(s, x + w / 2, y + h / 2);
        true
    }

    /// Run 35 N2: Retry Order of an Audit (0x24, card mode 2) queues it on the accountant and disables the button
    /// (the entry's flag bit 0 cleared); a second Audit retry of an equal order asks the repeat box. A lawyer order
    /// (0x29 bribe, mode 3) goes to the lawyer's job list, then his check: kept with a non-negative check, else removed.
    #[test]
    fn retry_audit_and_lawyer() {
        let Some((art, mut s)) = setup() else { return };
        let g = player_gang(&s);
        let Some(&lt) = super::super::reports::lt_slots(&s.world, g).first() else { return };
        let lw = last_week_entries(&s.world);
        let target = s.world.obj(g).child_list("t1f_a").get(1).copied().or(Some(lt));
        make_entry(&mut s.world, lw[0], 0x24, target);
        // lw[1]: the same order as lw[0]
        let copy = s.world.game.report.entries[lw[0]].data.clone();
        s.world.game.report.entries[lw[1]].data = copy;
        make_entry(&mut s.world, lw[1], 0x24, target);
        make_entry(&mut s.world, lw[2], 0x29, target);
        assert!(retry_ok(&s.world, lw[0], Some(lt)) && retry_ok(&s.world, lw[2], Some(lt)));
        let acc = s.world.obj(g).child_list("t1a").first().copied();
        let law = s.world.obj(g).child_list("t1b").first().copied();
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(lt);
        o.rep.tab = Some(1);
        let mut f = Frame::new(800, 600);
        if let Some(acc) = acc {
            let q = oi::accountant_queue(&s.world, acc).len();
            assert!(retry_at(&mut o, &mut f, &art, &mut s, 0, lw[0]), "Retry Order on the Audit card");
            assert_eq!(oi::accountant_queue(&s.world, acc).len(), q + 1);
            assert_eq!(o.msg, "Audit order given.");
            assert!(!retry_ok(&s.world, lw[0], Some(lt)), "done: disabled");
            assert!(!retry_at(&mut o, &mut f, &art, &mut s, 0, lw[0]));
            // the equal order again: queued all the same, the box asks
            assert!(retry_at(&mut o, &mut f, &art, &mut s, 1, lw[1]));
            assert_eq!(oi::accountant_queue(&s.world, acc).len(), q + 2);
            assert!(o.box_up_3178(), "the box asks again");
            assert!(retry_ok(&s.world, lw[1], Some(lt)), "not done until Yes");
            o.boxes.clear();
        }
        if let Some(law) = law {
            let n = |s: &Session| match &s.world.obj(law).data {
                ObjData::T1B(p) => p.items.len(),
                _ => 0,
            };
            let before = n(&s);
            assert!(retry_at(&mut o, &mut f, &art, &mut s, 2, lw[2]), "Retry Order on the lawyer card");
            if o.msg == "Lawyer order given." {
                assert_eq!(n(&s), before + 1);
                assert!(!retry_ok(&s.world, lw[2], Some(lt)));
            } else {
                assert_eq!((n(&s), o.msg.as_str()), (before, "The lawyer cannot do that."));
            }
        }
    }

    /// Multiplayer: Retry Order for the accountant on a capturing view sends one `RetryStaff` command, and the
    /// host's game after that command is the same as the view after the click.
    #[test]
    fn staff_retry_on_a_multiplayer_view_is_a_command() {
        use crate::multiplayer::commands::{capture, Live, Org};
        let (mut d, _) = crate::multiplayer::tests::pair("lan-retry-view");
        let at = d.digest();
        d.compare(d.prefix(), &at).unwrap();
        let g = usize::from(d.roster.gangs[0]);
        let lt = crate::overlays::lieutenants(&d.s.world, g)[0];
        crate::multiplayer::tests::hire_staff(&mut d, g, sim::world::Class::T1A);
        let k = crate::multiplayer::tests::retry_entry(&mut d, 0x24, lt);
        let mut view = crate::multiplayer::game::present(&d.s);
        let mut o = Organiser::new();
        let ((), got) = capture(|| o.retry_staff(&mut view, k, false));
        let cmd = Org::RetryStaff { entry: k as u16, law: false };
        assert_eq!(got, vec![Live::Org(cmd.clone())]);
        assert_eq!(o.msg, "Audit order given.");
        let r = d.command(0, vec![cmd]);
        assert!(d.apply(0, &r).unwrap()[0].is_ok());
        let host = crate::multiplayer::game::present(&d.s);
        assert_eq!(canonical::differences(&host.fingerprint(0u32), &view.fingerprint(0u32)), Vec::<&str>::new());
    }

    /// Bug GU9: a Retry Order takes a bomb by the class of the last card opened or viewed (`+0x2DD0` = 0x15), not
    /// by the retried order; a Bomb verb card opened before retrying an Extort takes one from the gang's stock.
    #[test]
    fn retry_takes_bomb_by_stale_card_class() {
        let Some((art, mut s)) = setup() else { return };
        let g = player_gang(&s);
        let lw = last_week_entries(&s.world);
        let Some(&lt) = super::super::reports::lt_slots(&s.world, g).first() else { return };
        let Some(i) = lw.iter().position(|&k| retry_ok(&s.world, k, Some(lt))) else { return };
        let stock = |s: &Session| match &s.world.obj(g).data {
            ObjData::Gang(p) => p.stock_explosives,
            _ => 0,
        };
        if let ObjData::Gang(p) = &mut s.world.obj_mut(g).data {
            p.stock_explosives = 5;
        }
        if let ObjData::T1F(f) = &mut s.world.obj_mut(lt).data {
            f.f_198 = 0;
            f.f_19c = 0;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(lt);
        o.rep.tab = Some(1);
        o.card_class = 0x15;
        let mut f = Frame::new(800, 600);
        assert!(retry_at(&mut o, &mut f, &art, &mut s, i, lw[i]));
        assert_eq!(stock(&s), 4, "a bomb taken for a non-bomb order");
        // the class of a viewed / opened non-bomb card: none
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.lt = Some(lt);
        o.rep.tab = Some(1);
        o.card_class = 0x12;
        if let Some(j) = lw.iter().position(|&k| retry_ok(&s.world, k, Some(lt))) {
            retry_at(&mut o, &mut f, &art, &mut s, j, lw[j]);
            assert_eq!(stock(&s), 4);
        }
    }

    /// Run 35 N2: a Kill's Yes plays `Samples/ManDie.wav` for a man and the original's `WomenDie.wav` for a woman
    /// (bug GU2), on the lieutenant card (0x67C7B0) and a squad hood (0x67CED0).
    #[test]
    fn kill_plays_the_die_sample() {
        let Some((_, mut s)) = setup() else { return };
        let g = player_gang(&s);
        let w = &s.world;
        let female = |w: &World, p: ObjId| w.obj(p).data.actor().and_then(|x| sim::new_game::sex_and_group(w.layout, x)).is_some_and(|(x, _)| x & 1 != 0);
        let Some(&lt) = super::super::reports::lt_slots(w, g).first() else { return };
        let want = if female(w, lt) { "Samples/WomenDie.wav" } else { "Samples/ManDie.wav" };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.sel = Some(lt);
        o.act(&mut s, super::super::Act::Kill);
        assert_eq!(o.sample.as_deref(), Some(want));
        assert!(s.world.obj(lt).data.life_state().unwrap_or(0) != 0 || s.world.is_removed(lt));
    }
}

