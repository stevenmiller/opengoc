// SPDX-License-Identifier: GPL-3.0-or-later
//! The Lieutenants page's drag and drop of people (owner report 2026-11-10 P2, run 58 e; `Org_lt_left_update`
//! 0x5E6C20, `Org_hoods_right_update` 0x5E7990, `Org_card_drag` 0x5ED7A0, the global drag object 0x62F800..0x62F860).
//!
//! A drag starts in the per-frame update while the left button is held away from the point it was pressed at
//! (0x62F820), no drag is active and the hovered zone `+0x94` is a person's picture; 0x5ED7A0(item, person) puts the
//! person's portrait (0x53EC30) on the drag object:
//!
//! | item | from | when |
//! |------|------|------|
//! | 1 | a pool card of right page 5 (0x5E7990, hit 0x62B0F0 zone 0xDE) | the card's record flags `+0x23` / `+0x24` (arrested / captive) clear; the hood list is unselected (0x4170D0), the pay editor closed (0x416BF0), `+0x263C` = 0 |
//! | 2 | the lieutenant card's portrait (zone 0xDA) | not while a new order is placed (`+0x2E34` = 0) |
//! | 3 | the squad hood card's portrait (zone 0xDB) | as 2 |
//!
//! The drop comes on the first update with the button up (0x62F830; 0x62F860 ends it, the pay editors close
//! 0x416A70(1) / 0x416B20(1)):
//!
//! - item 1 over the left page (x between the tab group `+0x660` and the card records' `+0x7EA`): on a lieutenant
//!   tab (zones 0x2C5..0x2CC) with at most 7 lieutenants, or anywhere without a lieutenant: Promote Hood
//!   (0x5EDA60, its "Promoting %s will cost an extra..." box); elsewhere the hood joins the shown lieutenant
//!   (`Org_give_pool_hood` 0x67ED30) unless his squad holds 9; then the hood list is unselected (0x4170D0);
//! - item 2 over the mode group's Pool item (zone 0x2E3) or right page 5 (x > `+0x13C8 + 0xEE`): Demote Lieutenant
//!   (0x67D340, as the card's button zone 0x68);
//! - item 3 over the Pool item or right page 5: Send Hood to Pool (0x67E330, as zone 0x6C); over a lieutenant tab:
//!   Promote Hood (0x5EDB40, as zone 0x6F).
//!
//! - item 6 (run 73 l) over the left page (x between the tab group `+0x660` and the right navigation group
//!   `+0x13C8`): over the Pool item (zone 0x2E3) Recruit to Pool (0x5EE040, as the button 0x9B); over a lieutenant
//!   tab with at most 7 lieutenants an accountant / lawyer (0x1A / 0x1B) takes Recruit to Team (0x5EDE80, 0x9F)
//!   and anyone else Recruit as New Lieutenant (0x5EDC40, 0x9D); elsewhere on the page New Lieutenant without a
//!   lieutenant, else Recruit to Team of the shown lieutenant (`+0x13C`), for a hood only while his squad holds at
//!   most 8; then the Pay Demand panel closes (0x4171A0). The three calls are the hire buttons' own, with their
//!   Yes / No boxes; they do nothing for a 0x1C / 0x1F candidate.
//!
//! Items 4 / 5 have drop handlers in 0x5E6C20 but nothing starts them (0x5ED7A0's only callers pass 1, 2, 3 and 6).
//! Item 6, the Recruit page's candidate, starts in 0x5E8140 from a shown card's portrait (zone 0xDE at the card
//! record's `+0x8E` / `+0x92`): the Pay Demand panel closes (0x4171A0), the candidate becomes the selected one
//! (`+0x36FC` = his slot, 0x4181E0). The hit of a pool card is taken as its
//! portrait (the original's records `+0x8E` / `+0x92` of the card were not decoded), the left page's right bound as
//! the right navigation group (`+0x13C8`; the original reads the card records' `+0x7EA`), and the dragged portrait
//! is drawn centred on the mouse (0x62F470's offset not decoded).

use super::{player_gang, squad_full, Act, Class, Hire, Organiser, Page, Session};
use crate::gfx::Frame;
use crate::org_art;
use sim::world::ObjId;

/// One person picture a drag can start from: its box (button coordinates), the item and the person.
pub(super) type DragSrc = (i32, i32, i32, i32, u8, ObjId);

/// Where a dragged person is dropped, from the hit test and the mouse x (button coordinates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DropAt {
    /// A lieutenant tab (zones 0x2C5..0x2CC).
    Tab,
    /// The mode group's Pool item (zone 0x2E3).
    Pool,
    /// Elsewhere on the left page.
    Left,
    /// Right page 5 (the hood list).
    Right,
    Other,
}

/// What a drop does (0x5E6C20 / 0x5E7990): `lts` = the gang's lieutenants, `squad_full` = the shown lieutenant's
/// squad holds 9 hoods, `pool_page` = right page 5 is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DropOp {
    /// 0x5EDA60: Promote Hood of a pool hood (with its cost box).
    PromotePool,
    /// 0x67ED30: the pool hood joins the shown lieutenant.
    Give,
    /// 0x67D340: Demote Lieutenant.
    Demote,
    /// 0x67E330: Send Hood to Pool.
    ToPool,
    /// 0x5EDB40: Promote Hood of a squad hood.
    PromoteSquad,
}

pub(super) fn drop_op(item: u8, at: DropAt, lts: usize, squad_full: bool, pool_page: bool) -> Option<DropOp> {
    match (item, at) {
        (1, DropAt::Tab) => (lts <= 7).then_some(DropOp::PromotePool),
        (1, DropAt::Left) if lts == 0 => Some(DropOp::PromotePool),
        (1, DropAt::Left) => (!squad_full).then_some(DropOp::Give),
        (2, DropAt::Pool) => Some(DropOp::Demote),
        (2, DropAt::Right) if pool_page => Some(DropOp::Demote),
        (3, DropAt::Pool) => Some(DropOp::ToPool),
        (3, DropAt::Right) if pool_page => Some(DropOp::ToPool),
        (3, DropAt::Tab) => Some(DropOp::PromoteSquad),
        _ => None,
    }
}

/// Which Recruit button's work a dropped candidate (item 6) gets (0x5E6C20): `lts` = the gang's lieutenants,
/// `officer` = an accountant / lawyer candidate (0x1A / 0x1B), `squad_full` = the shown lieutenant's squad holds 9.
pub(super) fn recruit_drop(at: DropAt, lts: usize, officer: bool, squad_full: bool) -> Option<RecruitAs> {
    match at {
        DropAt::Pool => Some(RecruitAs::Pool),
        DropAt::Tab if lts > 7 => None,
        DropAt::Tab if officer => Some(RecruitAs::Team),
        DropAt::Tab => Some(RecruitAs::NewLt),
        DropAt::Left if lts == 0 => Some(RecruitAs::NewLt),
        DropAt::Left if officer || !squad_full => Some(RecruitAs::Team),
        _ => None,
    }
}

/// The Recruit page's three hire buttons: as New Lieutenant (0x5EDC40), to Team (0x5EDE80), to Pool (0x5EE040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecruitAs {
    NewLt,
    Team,
    Pool,
}

#[cfg(test)]
impl Organiser {
    /// The middle of the last frame's first person picture a drag of `item` starts from (1 a pool card, 2 the
    /// lieutenant card's portrait, 3 a squad hood's, 6 a recruit candidate's) in frame pixels, and the person
    /// (the multiplayer smoke test's drags).
    pub(crate) fn drag_source(&self, item: u8) -> Option<((i32, i32), ObjId)> {
        let at = |x: i32, y: i32| if self.small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        self.lt_drag_src.iter().find(|d| d.4 == item).map(|d| (at(d.0 + d.2 / 2, d.1 + d.3 / 2), d.5))
    }

    /// A person is being dragged (the item and the person).
    pub(crate) fn dragging(&self) -> Option<(u8, ObjId)> {
        self.lt_drag
    }

    /// The lieutenant whose card the Lieutenants page shows.
    pub(crate) fn shown_lieutenant(&self, s: &Session) -> Option<ObjId> {
        self.card_lt(s)
    }
}

impl Organiser {
    /// The held mouse: a drag starts from the person picture under the mouse once it is away from the press point.
    pub(super) fn lt_held(&mut self, x: i32, y: i32) {
        if !matches!(self.page, Page::Lieutenants | Page::Recruit) || self.lt_drag.is_some() || self.res_press.is_none_or(|p| p == (x, y)) {
            return;
        }
        let (vx, vy) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        let Some(&(_, _, _, _, item, id)) =
            self.lt_drag_src.iter().rev().find(|&&(bx, by, bw, bh, _, _)| vx >= bx && vy >= by && vx < bx + bw && vy < by + bh)
        else {
            return;
        };
        if item == 1 {
            // 0x4170D0 / 0x416BF0 / `+0x263C` = 0: the hood list's selection and pay editor go
            if self.sel == Some(id) {
                self.sel = None;
            }
            self.pay_edit = None;
            self.pay_squad = false;
        }
        if item == 6 {
            // 0x5E8140: 0x4171A0 closes the Pay Demand panel, the candidate becomes the selected one (0x4181E0)
            self.rec_pay = false;
            self.sel = Some(id);
        }
        self.lt_drag = Some((item, id));
    }

    /// Left button up: the dragged person is dropped and the drag ends.
    pub(super) fn lt_drop(&mut self, s: &mut Session, x: i32, y: i32) {
        let Some((item, id)) = self.lt_drag.take() else { return };
        if s.world.is_removed(id) {
            return;
        }
        let (vx, vy) = if self.small { Frame::unmap(x, y) } else { (x, y) };
        let at = self.drop_at(vx, vy);
        let g = player_gang(s);
        let w = &s.world;
        let lts = ["t1f_a", "t1f_b"].iter().map(|l| w.obj(g).child_list(l).len()).sum::<usize>();
        let card = self.card_lt(s);
        let full = card.is_some_and(|l| squad_full(w, l));
        if item == 6 {
            // only over the left page (0x5E6C20: `+0x660` < x < `+0x13C8`; the Pool item and the tabs lie on it)
            let officer = matches!(w.obj(id).class, Class::T1A | Class::T1B);
            let Some(to) = recruit_drop(at, lts, officer, full) else { return };
            let to = match to {
                RecruitAs::NewLt => Hire::Lieutenant,
                RecruitAs::Pool => Hire::Pool,
                // an accountant / lawyer is hired as such whatever the button (0x6808C0 / 0x6813A0)
                RecruitAs::Team => card.map_or(Hire::Pool, Hire::Team),
            };
            self.pay_close(s);
            self.sel = Some(id);
            self.rec_pay = false;
            self.hire_go(s, to);
            return;
        }
        let Some(op) = drop_op(item, at, lts, full, self.pool_on) else { return };
        // 0x416A70(1) / 0x416B20(1): the pay editors close first
        self.pay_close(s);
        match op {
            DropOp::PromotePool => {
                self.sel = Some(id);
                self.promote_hood_ask(s, id);
                self.sel = None;
            }
            DropOp::Give => {
                self.sel = Some(id);
                if let Some(l) = card {
                    self.act(s, Act::Give(l));
                }
                self.sel = None;
            }
            // run 78 h: `act_on` keeps the Recruit page's selected candidate (items 2 / 3 drag there too)
            DropOp::Demote => self.act_on(s, Act::Demote, id),
            DropOp::ToPool => self.act_on(s, Act::ToPool, id),
            DropOp::PromoteSquad => self.promote_hood_ask(s, id),
        }
    }

    fn drop_at(&self, vx: i32, vy: i32) -> DropAt {
        // run 78 g: `Organiser_hit_list` 0x62A940 on the mode group `+0x828` == 0x2E3 tests the Pool item's place
        // only (the group's mask, then the item boxes): also a disabled Pool (no pool hoods yet, or the Orders latch
        // `+0x3ADC` = 2), whatever record lies in front (the hit test's order is not consulted)
        if self.mode_boxes.first().is_some_and(|&(bx, by, bw, bh)| vx >= bx && vy >= by && vx < bx + bw && vy < by + bh) {
            return DropAt::Pool;
        }
        if self.lt_tab_boxes.iter().any(|&(bx, by, bw, bh)| vx >= bx && vy >= by && vx < bx + bw && vy < by + bh) {
            return DropAt::Tab;
        }
        let Some((tabs, nav, edge)) = super::resdrag::pics().map(|p| p.bounds.r800) else { return DropAt::Other };
        let px = vx - self.ox;
        if tabs < px && px < nav {
            DropAt::Left
        } else if px > edge {
            DropAt::Right
        } else {
            DropAt::Other
        }
    }

    /// The dragged person's portrait at the mouse (0x62F470 draws the drag object before the cursor).
    pub(super) fn draw_lt_drag(&mut self, f: &mut Frame, s: &Session) {
        let (Some((_, id)), Some(oa)) = (self.lt_drag, org_art::get()) else { return };
        if s.world.is_removed(id) || !matches!(s.world.obj(id).class, Class::Hood | Class::T1F | Class::T1A | Class::T1B | Class::T1C) {
            return;
        }
        let (mx, my) = if self.small { Frame::unmap(self.res_mouse.0, self.res_mouse.1) } else { self.res_mouse };
        let half = crate::portrait::SIZE / 2;
        f.reset_clip();
        self.faces.draw(f, &oa.rgb, &s.world, id, mx - half, my - half);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Btn;
    use super::*;

    /// 0x5E6C20 / 0x5E7990: the drops of the three items.
    #[test]
    fn drop_ops() {
        use DropAt::*;
        // a pool hood: on a tab promoted while there are at most 7 lieutenants; on the page given to the shown
        // lieutenant (not to a full squad), promoted without a lieutenant
        assert_eq!(drop_op(1, Tab, 7, false, true), Some(DropOp::PromotePool));
        assert_eq!(drop_op(1, Tab, 8, false, true), None);
        assert_eq!(drop_op(1, Left, 3, false, true), Some(DropOp::Give));
        assert_eq!(drop_op(1, Left, 3, true, true), None);
        assert_eq!(drop_op(1, Left, 0, false, true), Some(DropOp::PromotePool));
        assert_eq!(drop_op(1, Pool, 3, false, true), None);
        // the lieutenant: demoted on the Pool item or the hood list page
        assert_eq!(drop_op(2, Pool, 3, false, false), Some(DropOp::Demote));
        assert_eq!(drop_op(2, Right, 3, false, true), Some(DropOp::Demote));
        assert_eq!(drop_op(2, Right, 3, false, false), None);
        assert_eq!(drop_op(2, Tab, 3, false, true), None);
        // a squad hood: to the pool, or promoted on a tab
        assert_eq!(drop_op(3, Pool, 3, false, false), Some(DropOp::ToPool));
        assert_eq!(drop_op(3, Right, 3, false, true), Some(DropOp::ToPool));
        assert_eq!(drop_op(3, Tab, 8, false, true), Some(DropOp::PromoteSquad));
        assert_eq!(drop_op(3, Left, 3, false, true), None);
    }

    /// 0x5E6C20 item 6: the Recruit candidate's drops.
    #[test]
    fn recruit_drops() {
        use DropAt::*;
        use RecruitAs::{NewLt, Team};
        assert_eq!(recruit_drop(Pool, 3, false, true), Some(RecruitAs::Pool));
        assert_eq!(recruit_drop(Pool, 0, true, false), Some(RecruitAs::Pool));
        // a lieutenant tab: a hood becomes a new lieutenant, an accountant / lawyer takes "to Team"; not with 8
        assert_eq!(recruit_drop(Tab, 7, false, false), Some(NewLt));
        assert_eq!(recruit_drop(Tab, 3, true, false), Some(Team));
        assert_eq!(recruit_drop(Tab, 8, false, false), None);
        assert_eq!(recruit_drop(Tab, 8, true, false), None);
        // the page: new lieutenant without one, else the shown lieutenant's team (a hood not into a full squad)
        assert_eq!(recruit_drop(Left, 0, false, false), Some(NewLt));
        assert_eq!(recruit_drop(Left, 3, false, false), Some(Team));
        assert_eq!(recruit_drop(Left, 3, false, true), None);
        assert_eq!(recruit_drop(Left, 3, true, true), Some(Team));
        assert_eq!(recruit_drop(Right, 3, false, false), None);
        assert_eq!(recruit_drop(Other, 3, false, false), None);
    }

    /// #81. A squad promotion goes through the same pay check by button or drop.
    #[test]
    #[ignore = "requires installed scenario data"]
    fn squad_promotion_confirmation() {
        use sim::actions;
        let g = formats::test_game_dir().expect("select installed game");
        let tables = formats::tables::Tables::load(&g).unwrap();
        for drag in [false, true] {
            for extra in [false, true] {
                let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
                let gang = player_gang(&s);
                let leaders = s.world.obj(gang).child_list("t1f_a").to_vec();
                let lt = leaders[0];
                let hood = s.world.obj(lt).child_list("hoods_a")[0];
                let person = s.world.obj(hood).game_id.unwrap();
                let price = actions::demand_kept(&s.world, hood, sim::hoods::HoodClass::Lieutenant);
                let current = if extra { price - 30 } else { price };
                actions::hood_part_mut(&mut s.world.obj_mut(hood).data).unwrap().base.wage_demanded = current as u16;
                let bill = sim::hoods::wage_bill(&s.world, gang);
                let mut o = Organiser::new();
                o.small = false;
                o.buttons.push((100, 100, 40, 20, Btn::Act(Act::Promote)));
                o.card_tgt.push((100, 100, 40, 20, hood));
                o.lt_tab_boxes.push((100, 100, 40, 20));
                let request = |o: &mut Organiser, s: &mut Session| {
                    if drag {
                        o.lt_drag = Some((3, hood));
                        o.lt_drop(s, 110, 110);
                    } else {
                        o.click(s, 110, 110);
                        o.release(s, 110, 110);
                    }
                };
                request(&mut o, &mut s);
                assert_eq!(o.box_open(), extra);
                if extra {
                    assert_eq!(s.world.obj(gang).child_list("t1f_a"), leaders);
                    o.top_answer(&mut s, 3);
                    assert!(!o.box_open());
                    assert_eq!(sim::hoods::wage_bill(&s.world, gang), bill);
                    assert!(s.world.obj(lt).child_list("hoods_a").contains(&hood));
                    request(&mut o, &mut s);
                    assert!(o.box_open());
                    o.top_answer(&mut s, 2);
                }
                assert!(!o.box_open());
                assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), leaders.len() + 1);
                assert!(!s.world.obj(lt).child_list("hoods_a").contains(&hood));
                let promoted = *s.world.obj(gang).child_list("t1f_a").last().unwrap();
                assert_eq!(s.world.obj(promoted).game_id, Some(person));
            }
        }
    }

    fn setup() -> Option<(crate::gfx::Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((crate::gfx::Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    /// A press at `a`, the held mouse moved to `b` in steps with a draw before each, the release at `b`; returns
    /// the drag item seen.
    fn drag(o: &mut Organiser, f: &mut Frame, art: &crate::gfx::Art, s: &mut Session, a: (i32, i32), b: (i32, i32)) -> Option<u8> {
        o.draw(f, art, s);
        o.click(s, a.0, a.1);
        o.release(s, a.0, a.1);
        o.click(s, a.0, a.1);
        let mut item = None;
        // small steps: the drag starts from the picture under the mouse once it moved (0x5E6C20 reads the hovered
        // zone `+0x94` of that frame)
        for i in 1..=64 {
            o.draw(f, art, s);
            o.held(a.0 + (b.0 - a.0) * i / 64, a.1 + (b.1 - a.1) * i / 64);
            item = item.or(o.lt_drag.map(|d| d.0));
        }
        o.release(s, b.0, b.1);
        o.draw(f, art, s);
        item
    }

    fn src(o: &Organiser, item: u8) -> Option<((i32, i32), ObjId)> {
        o.lt_drag_src.iter().find(|d| d.4 == item).map(|d| ((d.0 + d.2 / 2, d.1 + d.3 / 2), d.5))
    }

    /// Week 25.011, Lieutenants page: a pool card dropped on the page joins the shown lieutenant's squad (0x67ED30),
    /// the lieutenant's portrait dropped on the Pool item demotes him (0x67D340).
    #[test]
    fn drag_people_week25() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.pool_on = true;
        // a lieutenant whose squad has room (Week 25.011's first one is full)
        let g0 = player_gang(&s);
        o.lt = ["t1f_a", "t1f_b"].iter().flat_map(|l| s.world.obj(g0).child_list(l).iter().copied()).find(|&l| !squad_full(&s.world, l));
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        if squad_full(&s.world, card) {
            return;
        }
        let ((px, py), hood) = src(&o, 1).expect("a pool card");
        let ((lx, ly), lt) = src(&o, 2).expect("the lieutenant's portrait");
        assert_eq!(lt, card);
        // the drop point: the card's middle, below the portrait (the left page)
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, (px, py), (lx + 60, ly + 60)), Some(1));
        assert!(s.world.obj(card).child_list("hoods_a").contains(&hood), "{}", o.msg);
        assert_eq!(o.lt_drag, None);
        // the lieutenant onto the Pool item of the mode group (zone 0x2E3: the first `Mode(0)` record; the last one
        // is the `+0x91E` button, zone 0xA5, which is not the drop zone of 0x5E6C20)
        o.draw(&mut f, &art, &s);
        let ((lx, ly), _) = src(&o, 2).expect("the lieutenant's portrait");
        let pool = o.buttons.iter().find(|b| b.4 == Btn::Mode(0)).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2));
        let Some(pool) = pool else { return };
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, (lx, ly), pool), Some(2));
        // 0x5E6C20: drag item 2 with the hit 0x62A940(`+0x13C4 + 0x828`) = 0x2E3 -> 0x67D340 -> single player
        // 0x67D3D0 at once (no box): demoted. Run 58 j: run 58 h's test dropped on the zone-0xA5 button instead (the
        // port's drop was right)
        assert_eq!(o.lt_drag, None);
        let g = player_gang(&s);
        assert!(!["t1f_a", "t1f_b"].iter().any(|l| s.world.obj(g).child_list(l).contains(&card)), "{}", o.msg);
        assert!(o.msg.contains("demoted"), "{}", o.msg);
    }
    /// Week 25.011, Recruit page: a hood candidate's portrait dropped on the Pool item joins the pool (0x5EE040 ->
    /// 0x6813A0, no box); another dropped on a lieutenant tab asks the New Lieutenant "$50" box (0x5EDC40) and Yes
    /// makes him a lieutenant.
    #[test]
    fn drag_recruit_week25() {
        let Some((art, mut s)) = setup() else { return };
        let gang = player_gang(&s);
        let free: Vec<ObjId> = s.world.lists.mixed_a.iter().copied().filter(|&h| s.world.obj(h).class == Class::Hood).take(2).collect();
        assert_eq!(free.len(), 2);
        for &h in &free {
            s.world.lists.mixed_a.retain(|&x| x != h);
            sim::actions::attach(&mut s.world, h, gang, "any");
        }
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let ((cx, cy), c) = src(&o, 6).expect("a candidate portrait");
        let pool = o.buttons.iter().find(|b| b.4 == Btn::Mode(0)).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2)).expect("the Pool item");
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, (cx, cy), pool), Some(6));
        assert!(s.world.obj(gang).child_list("hoods_a").contains(&c), "{}", o.msg);
        assert!(!s.world.obj(gang).child_list("any").contains(&c));
        assert_eq!(o.lt_drag, None);
        // the other one onto the second lieutenant tab
        o.draw(&mut f, &art, &s);
        let ((cx, cy), c2) = src(&o, 6).expect("the other candidate");
        assert_ne!(c2, c);
        let lts = ["t1f_a", "t1f_b"].iter().map(|l| s.world.obj(gang).child_list(l).len()).sum::<usize>();
        assert!(lts <= 7);
        let &(tx, ty, tw, th) = o.lt_tab_boxes.get(1).expect("no lieutenant tab");
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, (cx, cy), (tx + tw / 2, ty + th / 2)), Some(6));
        assert!(o.box_text().is_some_and(|t| t.contains("extra $50")), "{:?}", o.box_text());
        let lt0 = s.world.obj(gang).child_list("t1f_a").len();
        o.top_answer(&mut s, 2);
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), lt0 + 1);
        assert!(!s.world.obj(gang).child_list("any").contains(&c2));
    }

    /// Run 78 e, GU24: on the squad panel 0x58F810 hit-tests the shown squad record's portrait (zone 0xDB, the hood
    /// card's place (59, 214)) although 0x46FD00 draws it only with the hood card: Legacy has an undrawn drag source
    /// of that hood (record 0, then the last squad row clicked, kept when the card closes, record 0 again after a
    /// team action), dropped on the Pool item he goes to the pool; also under a viewed job card. `--fix-bug GU24`:
    /// none without the card.
    #[test]
    fn squad_ghost_portrait_gu24() {
        let Some((art, mut s)) = setup() else { return };
        let legacy = !crate::fixes::global().has("GU24");
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        assert!(rows.len() >= 3, "Week 25.011's first lieutenant has a squad");
        assert!(!o.skills && o.shown_card(&s).is_none(), "the squad panel");
        let ghost = |o: &Organiser| src(o, 3);
        let at = (59 + 40, 214 + 40);
        assert_eq!(ghost(&o), legacy.then_some((at, rows[0])), "record 0's undrawn portrait");
        // a squad row: his card (the real portrait); the panel button back to the squad panel keeps the record
        let row = |o: &Organiser, h: ObjId| o.buttons.iter().rev().find(|b| b.4 == Btn::Person(h)).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2)).unwrap();
        let (rx, ry) = row(&o, rows[1]);
        o.click(&mut s, rx, ry);
        o.release(&mut s, rx, ry);
        o.draw(&mut f, &art, &s);
        assert_eq!(o.shown_card(&s), Some(rows[1]));
        assert_eq!(ghost(&o), Some((at, rows[1])), "the hood card's own portrait");
        let pb = o.buttons.iter().find(|b| b.4 == Btn::Skills(false)).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2)).expect("the panel button");
        o.click(&mut s, pb.0, pb.1);
        o.release(&mut s, pb.0, pb.1);
        o.draw(&mut f, &art, &s);
        assert!(o.shown_card(&s).is_none() && !o.skills);
        assert_eq!(ghost(&o), legacy.then_some((at, rows[1])), "the shown record stays");
        // a viewed job card: still there (0x5E6C20 refuses the drag only while a new order is placed)
        let has_plan = !sim::order_issue::plan_lines(&s.world, card).is_empty();
        if has_plan {
            o.view_open(&s, card, 0);
            o.draw(&mut f, &art, &s);
            assert_eq!(ghost(&o), legacy.then_some((at, rows[1])), "under a viewed card");
            o.ord = Default::default();
            o.draw(&mut f, &art, &s);
        }
        if !legacy {
            return;
        }
        // the undrawn portrait dragged onto the Pool item: he goes to the pool (drag item 3, 0x5E6C20 -> ToPool)
        let pool = o.buttons.iter().find(|b| b.4 == Btn::Mode(0)).map(|b| (b.0 + b.2 / 2, b.1 + b.3 / 2)).expect("the Pool item");
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, at, pool), Some(3));
        assert!(!s.world.obj(card).child_list("hoods_a").contains(&rows[1]), "{}", o.msg);
        // the slot rebuild after the action: record 0 again
        o.draw(&mut f, &art, &s);
        let rows2 = super::super::squad_rows(&s.world, card);
        assert_eq!(ghost(&o), Some((at, rows2[0])));
    }

    /// Run 78 g, GU24 on the Recruit page (left page 3 with right page 6, `Org_recruit_first_cat` 0x418230 ->
    /// set_pages(0, 6)): 0x58F810 and 0x5E6C20 have no right-page case, so the squad panel's undrawn portrait of the
    /// shown record is a drag source there too, and its drop is the Lieutenants page's (0x5E8140, the page's own
    /// update, handles no drop): on the Pool item Send Hood to Pool (0x67E330), also with the Pool item disabled
    /// (Week 25.011: the player has no pool hoods; `Organiser_hit_list` 0x62A940 does not look at the state).
    #[test]
    fn squad_ghost_recruit_page_gu24() {
        let Some((art, mut s)) = setup() else { return };
        let legacy = !crate::fixes::global().has("GU24");
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        assert!(!rows.is_empty() && !o.skills && o.shown_card(&s).is_none(), "the squad panel with a squad");
        let at = (59 + 40, 214 + 40);
        assert_eq!(src(&o, 3), legacy.then_some((at, rows[0])), "record 0's undrawn portrait on the Recruit page");
        if !legacy {
            return;
        }
        let g = player_gang(&s);
        let pool_hoods = |s: &Session| ["hoods_a", "hoods_b"].iter().map(|l| s.world.obj(g).child_list(l).len()).sum::<usize>();
        let before = pool_hoods(&s);
        let &(bx, by, bw, bh) = o.mode_boxes.first().expect("the mode group");
        if before == 0 {
            assert!(!o.buttons.iter().any(|b| b.4 == Btn::Mode(0)), "no pool hoods: the Pool item is disabled");
        }
        assert_eq!(drag(&mut o, &mut f, &art, &mut s, at, (bx + bw / 2, by + bh / 2)), Some(3));
        assert_eq!(o.page, Page::Recruit);
        assert_eq!(pool_hoods(&s), before + 1, "{}", o.msg);
        assert!(!super::super::squad_rows(&s.world, card).contains(&rows[0]));
    }

    fn mid(b: &(i32, i32, i32, i32, Btn)) -> (i32, i32) {
        (b.0 + b.2 / 2, b.1 + b.3 / 2)
    }

    fn press(o: &mut Organiser, f: &mut Frame, art: &crate::gfx::Art, s: &mut Session, at: (i32, i32)) {
        o.click(s, at.0, at.1);
        o.release(s, at.0, at.1);
        o.draw(f, art, s);
    }

    /// `hoods` hood candidates (and with `acc` one accountant) for the player's gang from the free people of Week
    /// 25.011.
    fn candidates(s: &mut Session, hoods: usize, acc: bool) -> Vec<ObjId> {
        let gang = player_gang(s);
        let free = |s: &Session, c: Class| -> Vec<ObjId> { s.world.lists.mixed_a.iter().copied().filter(|&h| s.world.obj(h).class == c && s.world.obj(h).owner.is_none()).collect() };
        let mut out: Vec<ObjId> = free(s, Class::Hood).into_iter().take(hoods).collect();
        if acc {
            out.extend(free(s, Class::T1A).into_iter().take(1));
        }
        for &h in &out {
            s.world.lists.mixed_a.retain(|&x| x != h);
            sim::actions::attach(&mut s.world, h, gang, "any");
        }
        out
    }

    fn rep_btn(o: &Organiser, r: super::super::reports::RepBtn) -> Option<(i32, i32)> {
        o.buttons.iter().find(|b| b.4 == Btn::Rep(r)).map(mid)
    }

    /// A leader hire keeps its target for Yes but releases the candidate controls (0x5EDC40).
    #[test]
    #[ignore = "requires installed scenario data"]
    fn recruit_confirmation_releases_the_selection() {
        let g = formats::test_game_dir().expect("select installed game");
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        let gang = player_gang(&s);
        let offered = candidates(&mut s, 2, false);
        assert_eq!(offered.len(), 2);
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        let button = |o: &Organiser, btn| mid(o.buttons.iter().find(|b| b.4 == btn).unwrap());
        o.draw(&mut f, &art, &s);
        let card = button(&o, Btn::Person(offered[0]));
        press(&mut o, &mut f, &art, &mut s, card);
        let pool = button(&o, Btn::Act(Act::Hire(Hire::Pool)));
        let leader = button(&o, Btn::Act(Act::Hire(Hire::Lieutenant)));
        press(&mut o, &mut f, &art, &mut s, leader);
        assert!(o.box_open());
        assert_eq!(o.sel, None);
        o.top_answer(&mut s, 3);
        o.draw(&mut f, &art, &s);
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Act(Act::Hire(_)))));
        press(&mut o, &mut f, &art, &mut s, pool);
        assert_eq!(s.world.obj(gang).child_list("any"), offered);
        // The drop path asks the same question. Yes still acts on that person.
        press(&mut o, &mut f, &art, &mut s, card);
        let count = s.world.obj(gang).child_list("t1f_a").len();
        o.hire_go(&mut s, Hire::Lieutenant);
        assert!(o.box_open());
        assert_eq!(o.sel, None);
        o.top_answer(&mut s, 2);
        assert_eq!(s.world.obj(gang).child_list("any"), &[offered[1]]);
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), count + 1);
    }

    /// Run 78 h: the Recruit page (left page 3 with right page 6) keeps the Lieutenants left page's controls: the squad
    /// rows are clickable (0x58F810 rows `+0x4DA`, 0x5E5E70 zones 0x79..0x81 -> 0x417AF0(1)), the squad hood card is
    /// drawn (0x46FD00) with its buttons acting on its hood and its portrait as drag item 3; the row's 0x416EB0 on
    /// right page 6 drops the selected candidate and releases report tab 5 while the page stays; a candidate chosen
    /// then leaves the hood card; the card's Sack asks about the hood (not the candidate) and its Yes keeps the
    /// candidate selected; the lieutenant card's Sack asks about the lieutenant; tab 5 pressed in the released state
    /// stays on the page, pressed again goes back.
    #[test]
    fn recruit_page_squad_panel_r78h() {
        use super::super::reports::RepBtn;
        let Some((art, mut s)) = setup() else { return };
        let cands = candidates(&mut s, 2, false);
        assert_eq!(cands.len(), 2);
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        assert!(rows.len() >= 2);
        // a candidate: his portrait box selects him (zone 0xA6); the plate below it does not
        let cb = *o.buttons.iter().find(|b| b.4 == Btn::Person(cands[0])).expect("the candidate's portrait");
        assert_eq!((cb.2, cb.3), (crate::portrait::SIZE, crate::portrait::SIZE));
        press(&mut o, &mut f, &art, &mut s, (cb.0 + cb.2 + 30, cb.1 + 20));
        assert_eq!(o.sel, None, "the card's name plate is background");
        press(&mut o, &mut f, &art, &mut s, mid(&cb));
        assert_eq!(o.sel, Some(cands[0]));
        assert!(o.buttons.iter().any(|b| b.4 == Btn::RecPay), "the candidate's buttons");
        // a squad row: his card, the candidate goes, tab 5 released, the page stays
        let row = *o.buttons.iter().rev().find(|b| b.4 == Btn::Person(rows[1])).expect("a squad row on the Recruit page");
        press(&mut o, &mut f, &art, &mut s, mid(&row));
        assert_eq!(o.page, Page::Recruit);
        assert_eq!(o.shown_card(&s), Some(rows[1]));
        assert_eq!(o.sel, None, "0x416EB0: no candidate");
        assert!(o.rec_tab_off);
        assert!(!o.buttons.iter().any(|b| b.4 == Btn::RecPay), "no candidate buttons");
        let _ = std::fs::write(std::env::temp_dir().join("recruit_squad_row.png"), platform::png::encode(&f.px, 800, 600));
        assert_eq!(src(&o, 3), Some(((59 + 40, 214 + 40), rows[1])), "the hood card's portrait drags");
        let tgt = |o: &Organiser, b: Btn| o.buttons.iter().rev().filter(|x| x.4 == b).find_map(|x| o.card_target(x.0 + 1, x.1 + 1));
        for b in [Btn::Act(Act::ToPool), Btn::Act(Act::Promote), Btn::HoodPay] {
            assert_eq!(tgt(&o, b), Some(rows[1]), "{b:?} of the hood card");
        }
        for b in [Btn::LtDemote, Btn::LtPay] {
            assert!(o.buttons.iter().any(|x| x.4 == b), "{b:?} of the lieutenant card");
        }
        // a candidate again: selected, the hood card stays
        press(&mut o, &mut f, &art, &mut s, mid(&cb));
        assert_eq!((o.sel, o.shown_card(&s)), (Some(cands[0]), Some(rows[1])));
        let _ = std::fs::write(std::env::temp_dir().join("recruit_hood_card.png"), platform::png::encode(&f.px, 800, 600));
        // the hood card's Sack: the hood's box; Yes sacks him, the candidate stays selected
        let sacks: Vec<((i32, i32), ObjId)> = o.buttons.iter().filter(|x| x.4 == Btn::Act(Act::Sack)).filter_map(|x| o.card_target(x.0 + 1, x.1 + 1).map(|t| (mid(x), t))).collect();
        let hs = sacks.iter().find(|t| t.1 == rows[1]).expect("the hood card's Sack").0;
        let ls = sacks.iter().find(|t| t.1 == card).expect("the lieutenant card's Sack, whatever is selected").0;
        press(&mut o, &mut f, &art, &mut s, hs);
        let (_, nick, _) = crate::names::parts(&s.world, rows[1]).unwrap();
        assert!(o.box_text().is_some_and(|t| t.contains(nick.as_ref())), "{:?}", o.box_text());
        o.top_answer(&mut s, 2);
        assert!(!super::super::squad_rows(&s.world, card).contains(&rows[1]), "{}", o.msg);
        assert_eq!(o.sel, Some(cands[0]), "the candidate stays selected");
        o.draw(&mut f, &art, &s);
        // the lieutenant card's Sack asks about the lieutenant (answered No)
        press(&mut o, &mut f, &art, &mut s, ls);
        let (_, nick, _) = crate::names::parts(&s.world, card).unwrap();
        assert!(o.box_text().is_some_and(|t| t.contains(nick.as_ref())), "{:?}", o.box_text());
        o.top_answer(&mut s, 3);
        assert!(!s.world.is_removed(card) && s.world.obj(card).owner.is_some());
        o.draw(&mut f, &art, &s);
        // report tab 5 in the released state: the page stays (0x418230 again), the tab pressed again; then back
        let tab5 = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, tab5);
        assert_eq!((o.page, o.rec_tab_off, o.sel), (Page::Recruit, false, None));
        press(&mut o, &mut f, &art, &mut s, tab5);
        assert_eq!(o.page, Page::Lieutenants);
    }

    /// Run 78 h, GU27: report tab 5 pressed with the tab released (a squad row clicked on the Recruit page) runs
    /// `Org_recruit_first_cat` 0x418230 (the first category with candidates) but set_pages(0, 6) on right page 6 does
    /// not refill the cards (0x601760): the Accountants tab shows over the hood cards, whose buttons are the tab's
    /// (Pay Demand, Recruit = to the pool) and no Hire All. `--fix-bug GU27`: refilled at once.
    #[test]
    fn recruit_tab_stale_cards_gu27() {
        use super::super::reports::RepBtn;
        let Some((art, mut s)) = setup() else { return };
        let legacy = !crate::fixes::global().has("GU27");
        let cands = candidates(&mut s, 2, true);
        assert_eq!(cands.len(), 3);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, at);
        assert_eq!((o.page, o.rec_cat), (Page::Recruit, 0), "0x418230: the accountants first");
        let hoods = *o.buttons.iter().find(|b| b.4 == Btn::RecCat(2)).expect("the Hoods tab");
        press(&mut o, &mut f, &art, &mut s, mid(&hoods));
        assert!(o.buttons.iter().any(|b| b.4 == Btn::Person(cands[0])));
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        let row = *o.buttons.iter().rev().find(|b| b.4 == Btn::Person(rows[0])).expect("a squad row");
        press(&mut o, &mut f, &art, &mut s, mid(&row));
        assert!(o.rec_tab_off);
        let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, at);
        assert_eq!((o.page, o.rec_cat, o.rec_tab_off), (Page::Recruit, 0, false));
        let shows = |o: &Organiser, id: ObjId| o.buttons.iter().any(|b| b.4 == Btn::Person(id));
        assert_eq!(shows(&o, cands[0]), legacy, "the hood cards stay (GU27)");
        assert_eq!(shows(&o, cands[2]), !legacy, "the accountant's card");
        if !legacy {
            return;
        }
        let cb = *o.buttons.iter().find(|b| b.4 == Btn::Person(cands[0])).unwrap();
        press(&mut o, &mut f, &art, &mut s, mid(&cb));
        assert!(o.buttons.iter().any(|b| b.4 == Btn::Act(Act::Hire(Hire::Pool))));
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Act(Act::Hire(Hire::Lieutenant | Hire::Team(_)) | Act::HireAll))));
    }

    #[test]
    fn gu43_recruit_skill_order() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        assert_eq!(candidates(&mut s, 6, false).len(), 6);
        let original = super::super::rec_lists(&s)[2].clone();
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::RecSort(_))));
        o.rec_sort_enabled = true;
        o.draw(&mut f, &art, &s);
        let button = |o: &Organiser, btn| mid(o.buttons.iter().find(|b| b.4 == btn).unwrap());
        let down = button(&o, Btn::RecScroll(4));
        press(&mut o, &mut f, &art, &mut s, down);
        let first = button(&o, Btn::Person(original[original.len() - 4]));
        let sort = button(&o, Btn::RecSort(2));
        let mut expected = original.clone();
        expected.sort_by_key(|&id| std::cmp::Reverse(sim::hoods::abilities(&s.world, id).unwrap().1.skills.unwrap()[3]));
        press(&mut o, &mut f, &art, &mut s, sort);
        assert_eq!((o.rec_sort, o.rec_scroll), (Some(2), 0));
        assert_eq!(o.hit(first.0, first.1), Some(Btn::Person(expected[0])));
        press(&mut o, &mut f, &art, &mut s, first);
        assert_eq!(o.sel, Some(expected[0]));
        press(&mut o, &mut f, &art, &mut s, sort);
        assert_eq!((o.rec_sort, o.sel), (None, None));
        assert_eq!(o.hit(first.0, first.1), Some(Btn::Person(original[0])));
        assert_eq!(super::super::rec_lists(&s)[2], original);
        // Sorting is a view. Its extra portrait builds must not reseed the main thread.
        let before = crate::crt::main_of(&s.world);
        press(&mut o, &mut f, &art, &mut s, sort);
        assert_eq!(crate::crt::main_of(&s.world).holdrand, before.holdrand);
        press(&mut o, &mut f, &art, &mut s, first);
        let pool = button(&o, Btn::Act(Act::Hire(Hire::Pool)));
        press(&mut o, &mut f, &art, &mut s, pool);
        assert!(!super::super::rec_lists(&s)[2].contains(&expected[0]));
        assert_eq!(o.hit(first.0, first.1), Some(Btn::Person(expected[1])));
    }

    /// After a hire on the last page the same screen point can name a different person.
    #[test]
    #[ignore = "requires installed scenario data"]
    fn hire_refills_the_last_recruit_page() {
        let g = formats::test_game_dir().expect("select installed game");
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = crate::gfx::Art::load(&g).unwrap();
        let tables = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
        let gang = player_gang(&s);
        assert_eq!(candidates(&mut s, 6, false).len(), 6);
        let ids = super::super::rec_lists(&s)[2].clone();
        assert_eq!(ids.len(), 6);
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        let button = |o: &Organiser, btn| mid(o.buttons.iter().find(|b| b.4 == btn).unwrap());
        o.draw(&mut f, &art, &s);
        let down = button(&o, Btn::RecScroll(4));
        press(&mut o, &mut f, &art, &mut s, down);
        assert_eq!(o.rec_scroll, 2);
        let first = button(&o, Btn::Person(ids[2]));
        let third = button(&o, Btn::Person(ids[4]));
        press(&mut o, &mut f, &art, &mut s, third);
        let pool = button(&o, Btn::Act(Act::Hire(Hire::Pool)));
        press(&mut o, &mut f, &art, &mut s, pool);
        assert_eq!(o.rec_scroll, 1);
        assert_eq!(o.hit(first.0, first.1), Some(Btn::Person(ids[1])));
        press(&mut o, &mut f, &art, &mut s, first);
        press(&mut o, &mut f, &art, &mut s, pool);
        assert_eq!(o.rec_scroll, 0);
        assert!(s.world.obj(gang).child_list("hoods_a").ends_with(&[ids[4], ids[1]]));
    }

    /// Run 78 h: the Recruit page's scroll (0x5E8140 cases 0xE7 / 0xE8, 0x601760): Down by 4 but to the count - 4
    /// when fewer than 8 are left from the old position (6 candidates: 2..5), Up by 4 down to 0.
    #[test]
    fn recruit_scroll_r78h() {
        let Some((art, mut s)) = setup() else { return };
        let cands = candidates(&mut s, 6, false);
        if cands.len() < 6 {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let n = super::super::rec_lists(&s)[2].len();
        assert!((6..8).contains(&n), "{n}");
        let down = *o.buttons.iter().find(|b| b.4 == Btn::RecScroll(4)).expect("Down");
        press(&mut o, &mut f, &art, &mut s, mid(&down));
        assert_eq!(o.rec_scroll, n - 4);
        assert!(!o.buttons.iter().any(|b| b.4 == Btn::RecScroll(4)));
        let up = *o.buttons.iter().find(|b| b.4 == Btn::RecScroll(-4)).expect("Up");
        press(&mut o, &mut f, &art, &mut s, mid(&up));
        assert_eq!(o.rec_scroll, 0);
    }

    /// Run 78 h: Orders (zone 0x77) on the Recruit page: 0x5E5E70 set_pages(0, 2), the Lieutenants page with the City
    /// Plan, and 0x417780(1): the squad panel, no hood card.
    #[test]
    fn recruit_orders_leaves_r78h() {
        use super::super::reports::RepBtn;
        let Some((art, mut s)) = setup() else { return };
        candidates(&mut s, 1, false);
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        let row = *o.buttons.iter().rev().find(|b| b.4 == Btn::Person(rows[0])).expect("a squad row");
        press(&mut o, &mut f, &art, &mut s, mid(&row));
        assert_eq!(o.shown_card(&s), Some(rows[0]));
        let ord = rep_btn(&o, RepBtn::Orders).expect("Orders");
        press(&mut o, &mut f, &art, &mut s, ord);
        assert_eq!((o.page, o.lt_right(), o.shown_card(&s)), (Page::Lieutenants, 2, None));
    }

    /// Run 78 j: the squad panel, skills panel and hood card flags are each lieutenant slot's own (organiser `+0x144 +
    /// 0x214 i`: `+0x3E`, `+0x32`, record `+0x20` of the shown record `+0x28`). On the Recruit page with report tab 5
    /// on, a lieutenant tab (`Org_lt_select_tab` 0x5EE200's first branch) only turns the new slot's squad panel on: a
    /// hood card shown in slot 0 stays and is drawn again over slot 0's squad panel when its tab is chosen again.
    /// With the tab released the tab first closes the old slot's panels and card (0x416C90(1)).
    #[test]
    fn lt_slot_flags_recruit_r78j() {
        use super::super::reports::RepBtn;
        let Some((art, mut s)) = setup() else { return };
        let _ = candidates(&mut s, 2, false);
        let lts = super::super::reports::lt_slots(&s.world, player_gang(&s));
        if lts.len() < 2 {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, at);
        assert_eq!(o.page, Page::Recruit);
        let rows = super::super::squad_rows(&s.world, lts[0]);
        assert!(rows.len() >= 3);
        let btn = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(mid);
        let p = btn(&o, Btn::Person(rows[1])).expect("a squad row");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!((o.shown_card(&s), o.rec_tab_off), (Some(rows[1]), true));
        // report tab 5 on again (the other-tab path): the flags stay
        let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, at);
        assert_eq!((o.shown_card(&s), o.rec_tab_off), (Some(rows[1]), false));
        // slot 1: its squad panel
        let p = btn(&o, Btn::TeamLt(lts[1])).expect("slot 1's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!((o.card_lt(&s), o.shown_card(&s)), (Some(lts[1]), None));
        if let Some(&h) = super::super::squad_rows(&s.world, lts[1]).first() {
            assert!(btn(&o, Btn::Person(h)).is_some(), "slot 1's squad rows");
        }
        // slot 0 again: its hood card is still on, drawn over its squad panel (the rows are not hit)
        let p = btn(&o, Btn::TeamLt(lts[0])).expect("slot 0's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!(o.shown_card(&s), Some(rows[1]));
        assert!(o.lt_slots[0].squad && o.lt_slots[1].squad);
        assert!(btn(&o, Btn::Person(rows[0])).is_none(), "the card over the squad panel");
        assert_eq!(src(&o, 3), Some(((59 + 40, 214 + 40), rows[1])));
        let _ = std::fs::write(std::env::temp_dir().join("r78j_slot0_card_again.png"), platform::png::encode(&f.px, 800, 600));
        // the panel button: the squad panel (0x417780(1), whose 0x416EB0 releases the tab)
        let p = btn(&o, Btn::Skills(false)).expect("the panel button");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!((o.shown_card(&s), o.rec_tab_off), (None, true));
        // with the tab released: a card in slot 0, slot 1's tab closes it (0x416C90(1)), slot 0 comes back on the
        // squad panel
        let p = btn(&o, Btn::Person(rows[2])).expect("a squad row");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!(o.shown_card(&s), Some(rows[2]));
        let p = btn(&o, Btn::TeamLt(lts[1])).expect("slot 1's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        let p = btn(&o, Btn::TeamLt(lts[0])).expect("slot 0's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!(o.shown_card(&s), None);
        assert!(btn(&o, Btn::Person(rows[0])).is_some(), "slot 0's squad panel");
    }

    /// Run 78 j: the Lieutenants page's skills mode (`+0x45F9`, the card's button zone 0x67) carries over to a tab
    /// (0x5EE200 -> 0x417390(1)); the panel button on the skills panel alone does nothing (0x5E5E70 case 0x6B tests
    /// the card flag and the squad flag); a team action on a squad hood ends on the squad panel (0x686F40: the
    /// rebuilt slot's record 0 holds a hood).
    #[test]
    fn lt_skills_mode_r78j() {
        let Some((art, mut s)) = setup() else { return };
        let lts = super::super::reports::lt_slots(&s.world, player_gang(&s));
        if lts.len() < 2 {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let btn = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(mid);
        let p = btn(&o, Btn::SkillsMode).expect("the card's skills button");
        press(&mut o, &mut f, &art, &mut s, p);
        assert!(o.skills && o.lt_slots[0].skills && !o.lt_slots[0].squad && o.skills_btn == 1);
        let rows = super::super::squad_rows(&s.world, lts[0]);
        assert!(btn(&o, Btn::Person(rows[0])).is_none(), "the skills panel");
        let before = f.px.clone();
        let p = btn(&o, Btn::Skills(true)).expect("the panel button");
        press(&mut o, &mut f, &art, &mut s, p);
        assert!(o.lt_slots[0].skills && f.px == before, "0x6B on the skills panel: nothing");
        let p = btn(&o, Btn::Person(lts[1])).expect("slot 1's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        assert!(o.lt_slots[1].skills && !o.lt_slots[0].skills, "the mode carries over, slot 0 closed");
        // back to the squad mode, a hood card, then Send Hood to Pool from it: the squad panel again
        let p = btn(&o, Btn::Person(lts[0])).expect("slot 0's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        let p = btn(&o, Btn::SkillsMode).expect("the card's skills button");
        press(&mut o, &mut f, &art, &mut s, p);
        assert!(!o.skills && o.lt_slots[0].squad);
        let p = btn(&o, Btn::Person(rows[2])).expect("a squad row");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!(o.shown_card(&s), Some(rows[2]));
        o.act_on(&mut s, Act::ToPool, rows[2]);
        o.draw(&mut f, &art, &s);
        assert!(!super::super::squad_rows(&s.world, lts[0]).contains(&rows[2]), "{}", o.msg);
        assert_eq!((o.shown_card(&s), o.lt_slots[0].squad, o.lt_slots[0].shown), (None, true, 0));
    }

    /// Run 78 j: a squad row's ink 1 is the row under the mouse (0x5E6C20 sets record `+0x21` of the hovered zone
    /// 0x79..0x81 every frame), not the selected person.
    #[test]
    fn squad_row_hover_ink_r78j() {
        let Some((art, s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(card) = o.card_lt(&s) else { return };
        let rows = super::super::squad_rows(&s.world, card);
        let b = *o.buttons.iter().rev().find(|x| x.4 == Btn::Person(rows[1])).expect("a squad row");
        let area = |f: &Frame| (b.1 - 2..b.1 + b.3 + 2).flat_map(|y| (b.0..b.0 + b.2).map(move |x| (x, y))).map(|(x, y)| f.px[(y * 800 + x) as usize]).collect::<Vec<_>>();
        let plain = area(&f);
        o.sel = Some(rows[1]);
        o.draw(&mut f, &art, &s);
        assert_eq!(area(&f), plain, "the selection does not ink the row");
        o.sel = None;
        o.hover(b.0 + b.2 / 2, b.1 + b.3 / 2);
        assert_eq!(o.squad_hover, Some(rows[1]));
        o.draw(&mut f, &art, &s);
        assert_ne!(area(&f), plain, "the hovered row in ink 1");
        o.hover(5, 5);
        o.draw(&mut f, &art, &s);
        assert_eq!(area(&f), plain);
        // run 78 l: the mouse out of the window to the left of the row: at the frame's edge, no row
        o.hover(b.0 + b.2 / 2, b.1 + b.3 / 2);
        assert_eq!(o.squad_hover, Some(rows[1]));
        o.hover_window(-40, b.1 + b.3 / 2, 800, 600);
        assert_eq!(o.squad_hover, None, "left the window");
    }

    /// Run 78 j: a 0x1F candidate (a rival HQ lieutenant won over by a Recruit order) under the Hoods tab gets the
    /// tab's four hood buttons (0x590FD0 / 0x473B40: `+0x36F8` == 2); their releases do nothing for his class (GU17:
    /// only Hire All takes him, and the port's Hire All leaves him).
    #[test]
    fn recruit_rival_lt_hood_buttons_r78j() {
        let Some((art, mut s)) = setup() else { return };
        let g = player_gang(&s);
        let _ = candidates(&mut s, 1, false);
        let mine = super::super::reports::lt_slots(&s.world, g);
        let Some(lt) = (0..s.world.objects.len() as u32)
            .map(ObjId)
            .find(|&id| !s.world.is_removed(id) && s.world.obj(id).class == Class::T1F && !mine.contains(&id) && s.world.obj(id).owner.is_some())
        else {
            return;
        };
        sim::actions::attach(&mut s.world, lt, g, "any");
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.rec_cat = 2;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let cb = o.buttons.iter().find(|b| b.4 == Btn::Person(lt)).map(mid).expect("his card under the Hoods tab");
        press(&mut o, &mut f, &art, &mut s, cb);
        assert_eq!(o.sel, Some(lt));
        let has = |o: &Organiser, b: Btn| o.buttons.iter().any(|x| x.4 == b);
        assert!(has(&o, Btn::RecPay) && has(&o, Btn::Act(Act::Hire(Hire::Lieutenant))) && has(&o, Btn::Act(Act::Hire(Hire::Pool))));
        let pool = o.buttons.iter().find(|b| b.4 == Btn::Act(Act::Hire(Hire::Pool))).map(mid).unwrap();
        press(&mut o, &mut f, &art, &mut s, pool);
        assert!(o.box_text().is_none(), "no question");
        assert!(s.world.obj(g).child_list("any").contains(&lt), "Recruit to Pool does nothing for him");
        assert_eq!(s.world.obj(lt).class, Class::T1F);
    }

    /// Run 78 l: the card's slot `+0x13C` is a number. Sack of the card's lieutenant (`Org_sack_lieutenant`
    /// 0x67C390: 0x416C90(1), 0x5FF5E0, 0x686D80(1), 0x417390(1)) shows the lieutenant now in that place with that
    /// slot's flags (skills panel on), not slot 0; sacking the last one clamps to the new last slot. A new lieutenant
    /// hired on the Recruit page (0x680E40 -> 0x5EE200(+0x138 - 1)) becomes the card, with his slot's squad panel on.
    #[test]
    fn lt_slot_number_kept_r78l() {
        let Some((art, mut s)) = setup() else { return };
        let g = player_gang(&s);
        let lts = super::super::reports::lt_slots(&s.world, g);
        if lts.len() < 3 {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let btn = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(mid);
        let p = btn(&o, Btn::Person(lts[1])).expect("slot 1's tab");
        press(&mut o, &mut f, &art, &mut s, p);
        assert_eq!(o.card_lt(&s), Some(lts[1]));
        o.lt_slots[2].squad = false;
        o.act_on(&mut s, Act::Sack, lts[1]);
        o.draw(&mut f, &art, &s);
        let now = super::super::reports::lt_slots(&s.world, g);
        assert!(!now.contains(&lts[1]), "{}", o.msg);
        assert_eq!((o.card_lt(&s), o.lt_ix), (Some(lts[2]), 1), "the next lieutenant in slot 1");
        assert!(o.lt_slots[1].skills && !o.lt_slots[1].squad && o.skills_btn == 1, "0x417390(1) on slot 1");
        assert!(!o.lt_slots[2].squad, "slot 2's flags stay with slot 2");
        let _ = std::fs::write(std::env::temp_dir().join("r78l_sack_next.png"), platform::png::encode(&f.px, 800, 600));
        // the last slot: clamped back to the new last one
        let last = *now.last().unwrap();
        let p = btn(&o, Btn::Person(last)).expect("the last tab");
        press(&mut o, &mut f, &art, &mut s, p);
        o.act_on(&mut s, Act::Kill, last);
        o.draw(&mut f, &art, &s);
        let now = super::super::reports::lt_slots(&s.world, g);
        assert_eq!((o.card_lt(&s), o.lt_ix), (now.last().copied(), now.len() - 1));
        // a new lieutenant from the Recruit page: his tab is chosen (tab 5 on: his squad panel, the button up)
        if now.len() >= 8 {
            return;
        }
        let cand = candidates(&mut s, 1, false);
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        let at = rep_btn(&o, super::super::reports::RepBtn::Tab(5)).expect("report tab 5");
        press(&mut o, &mut f, &art, &mut s, at);
        assert_eq!(o.page, Page::Recruit);
        o.lt_slots[now.len()] = super::super::LtSlot { skills: true, squad: false, shown: 0, card: [false; 9] };
        o.act_on(&mut s, Act::Hire(Hire::Lieutenant), cand[0]);
        let after = super::super::reports::lt_slots(&s.world, g);
        assert_eq!(after.len(), now.len() + 1, "{}", o.msg);
        assert_eq!((o.card_lt(&s), o.lt_ix), (after.last().copied(), now.len()));
        let sl = o.lt_slots[now.len()];
        assert!(sl.squad && sl.skills && o.skills_btn == 0, "0x5EE200's first branch: squad on, the skills flag kept");
        // Promote of a squad hood (0x67DC90, no 0x5EE200): the card stays on his old lieutenant
        let rows = super::super::squad_rows(&s.world, after[0]);
        if after.len() >= 8 || rows.is_empty() {
            return;
        }
        let mut o = Organiser::new();
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        assert_eq!(o.card_lt(&s), Some(after[0]));
        o.act_on(&mut s, Act::Promote, rows[0]);
        o.draw(&mut f, &art, &s);
        assert_eq!(super::super::reports::lt_slots(&s.world, g).len(), after.len() + 1, "{}", o.msg);
        assert_eq!((o.card_lt(&s), o.lt_ix), (Some(after[0]), 0), "the slot number stays");
    }

    /// GU28 (run 78 l): with report tab 5 on, a lieutenant tab (0x5EE200's first branch) leaves a slot's hood card,
    /// which comes back over its squad panel; entering left page 3 in the skills mode (0x600EF0) leaves the slot's
    /// squad flag, so the squad panel is drawn over the skills panel with the skills button pressed. Legacy keeps
    /// both; `--fix-bug GU28` closes them.
    #[test]
    fn stale_slot_flags_gu28() {
        use super::super::reports::RepBtn;
        let Some((art, mut s)) = setup() else { return };
        let _ = candidates(&mut s, 2, false);
        let lts = super::super::reports::lt_slots(&s.world, player_gang(&s));
        if lts.len() < 2 {
            return;
        }
        let rows = super::super::squad_rows(&s.world, lts[0]);
        let btn = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(mid);
        for fix in [false, true] {
            let mut o = Organiser::new();
            o.slot_fix = fix;
            o.page = Page::Lieutenants;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
            press(&mut o, &mut f, &art, &mut s, at);
            let p = btn(&o, Btn::Person(rows[1])).expect("a squad row");
            press(&mut o, &mut f, &art, &mut s, p);
            let at = rep_btn(&o, RepBtn::Tab(5)).expect("report tab 5");
            press(&mut o, &mut f, &art, &mut s, at);
            assert_eq!((o.page, o.rec_tab_off, o.shown_card(&s)), (Page::Recruit, false, Some(rows[1])));
            for l in [lts[1], lts[0]] {
                let p = btn(&o, Btn::TeamLt(l)).expect("a lieutenant tab");
                press(&mut o, &mut f, &art, &mut s, p);
            }
            assert_eq!(o.shown_card(&s), (!fix).then_some(rows[1]), "fix {fix}: the old hood card");
            assert_eq!(btn(&o, Btn::Person(rows[0])).is_some(), fix, "fix {fix}: the squad rows");
            // the skills mode, then left page 3 entered again (0x600EF0) with the slot's squad flag on
            let sh = o.lt_slots[0].shown;
            o.lt_slots[0].card[sh] = false;
            o.skills = true;
            o.page = Page::Lieutenants;
            o.lt_entry_panels(&s);
            o.draw(&mut f, &art, &s);
            let sl = o.lt_slots[0];
            assert_eq!((sl.skills, sl.squad, o.skills_btn), (true, !fix, 1), "fix {fix}");
            assert_eq!(btn(&o, Btn::Person(rows[0])).is_some(), !fix, "fix {fix}: squad rows over the skills panel");
            let name = if fix { "gu28_fixed_skills_entry.png" } else { "gu28_legacy_skills_entry.png" };
            let _ = std::fs::write(std::env::temp_dir().join(name), platform::png::encode(&f.px, 800, 600));
        }
    }
}
