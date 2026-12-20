// SPDX-License-Identifier: GPL-3.0-or-later
//! Roster portraits affect the main thread random stream when a card is built.
//! Hold the cards on the hidden panels too. A redraw alone does not refill them.

use super::{list_scroll, player_gang, pool_hoods, rec_lists, squad_rows, Act, Hire, ObjId, Organiser, Page, Session};
use crate::portrait::{Cache, CardKey};
use sim::world::World;

#[derive(Default)]
pub(super) struct Cards {
    ready: bool,
    teams: Vec<CardKey>,
    pool: [Option<CardKey>; 4],
    gangs: [Option<CardKey>; 4],
    offers: [Option<CardKey>; 4],
}

/// 0x601390 and 0x601760 replace one row at a time. Releasing the whole page
/// first would lose photos that the next row could still reuse.
fn refill(faces: &mut Cache, w: &World, cards: &mut [Option<CardKey>], mut people: impl Iterator<Item = ObjId>) {
    for row in cards {
        if let Some(old) = row.take() {
            faces.release(old);
        }
        *row = people.next().map(|id| faces.acquire(w, id));
    }
}

impl Organiser {
    /// 0x5FD8A0 builds the team and pool cards before the gang and informer panels.
    pub(super) fn open_cards(&mut self, s: &Session) {
        if self.cards.ready {
            return;
        }
        self.cards.ready = true;
        self.team_cards(s);
        self.pool_cards(s);
        let w = &s.world;
        for g in &w.gangs {
            self.faces.acquire(w, g.boss);
        }
        self.gang_cards(s);
        for id in sim::informer::available(w) {
            self.faces.acquire(w, id);
        }
    }

    /// 0x5FF5E0 releases the old slots in order before building any new slots.
    fn team_cards(&mut self, s: &Session) {
        let w = &s.world;
        for old in self.cards.teams.drain(..) {
            self.faces.release(old);
        }
        for &lt in w.obj(player_gang(s)).child_list("t1f_a").iter().take(8) {
            for id in std::iter::once(lt).chain(squad_rows(w, lt)) {
                self.cards.teams.push(self.faces.acquire(w, id));
            }
        }
    }

    pub(super) fn gang_cards(&mut self, s: &Session) {
        if self.cards.ready {
            let shown = self.gangs_shown(s);
            refill(&mut self.faces, &s.world, &mut self.cards.gangs, shown.into_iter());
        }
    }

    pub(super) fn list_cards(&mut self, s: &Session) {
        if self.page == Page::Gangs {
            self.gang_cards(s);
        } else {
            self.pool_cards(s);
        }
    }

    pub(super) fn pool_cards(&mut self, s: &Session) {
        if !self.cards.ready {
            return;
        }
        let ids = pool_hoods(&s.world, player_gang(s), self.hl_skill as usize);
        let first = list_scroll(self.hl_scroll, ids.len(), true);
        refill(&mut self.faces, &s.world, &mut self.cards.pool, ids.into_iter().skip(first));
    }

    pub(super) fn recruit_cards(&mut self, s: &Session) {
        if !self.cards.ready {
            return;
        }
        let lists = rec_lists(s);
        let cat = self.rec_fill.unwrap_or(self.rec_cat).min(2);
        let cat = if lists[cat as usize].is_empty() { super::rec_first_cat(s) } else { cat };
        let ids = &lists[cat as usize];
        let mut first = self.rec_scroll;
        while first > 0 && first >= ids.len() {
            first = first.saturating_sub(4);
        }
        refill(&mut self.faces, &s.world, &mut self.cards.offers, ids.iter().copied().skip(first));
    }

    pub(super) fn card_lists(&self, s: &Session, member: Option<ObjId>) -> Lists {
        let w = &s.world;
        let gang = player_gang(s);
        let count = |name| w.obj(gang).child_list(name).len();
        Lists {
            squad: member.and_then(|id| sim::actions::squad_of(w, gang, id)),
            leaders: count("t1f_a"),
            pool: count("hoods_a") + count("hoods_b"),
            offers: count("any"),
        }
    }

    pub(super) fn refresh_cards(&mut self, s: &Session, member: Option<ObjId>, action: Act, old: Lists) {
        if !self.cards.ready {
            return;
        }
        let new = self.card_lists(s, member);
        if new == old {
            return;
        }
        self.team_cards(s);
        if old.pool != new.pool {
            self.pool_cards(s);
        }
        if old.offers != new.offers {
            self.recruit_cards(s);
            // 0x681460 refills the candidate cards a second time for a single pool hire.
            if action == Act::Hire(Hire::Pool) {
                self.recruit_cards(s);
            }
        }
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Lists {
    squad: Option<Option<ObjId>>,
    leaders: usize,
    pool: usize,
    offers: usize,
}
