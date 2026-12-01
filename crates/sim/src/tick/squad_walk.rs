// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gangster_squad_walk` 0x4C5550 (vtable slot `+0xCC`, found by the tail goal's walks): the gangster's head goal
//! (a tail goal, kind 6, with its own sub list `+0xC`) is handed to every living hood of the squad `+0x114`.
//! Decompiler output drops the `this` contexts, so this follows the disassembly.

use super::goals::{self, Goal};
use super::hood_goals;
use super::people::{self, PeopleRun, Person};
use crate::world::World;

/// The hood's goals are popped until a tail goal (kind 6) is at the head; none left: a new kind-6 goal
/// (0x561740 + `Goal_ctor(6)`) is appended. Its sub list becomes a copy of the gangster's tail goal's sub list
/// (0x562F00), re-planned from the hood's position (`GoalList_rebase` 0x565F00 on that list, [`super::goal_rebase`]), then the hood's slot `+0x80` (`Hood_start_goal`). At the end the
/// gangster's own tail goal sub list is smoothed from his position (`GoalList_smooth` 0x563670).
pub fn squad_walk(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(head) = p.goals.front().cloned() else { return };
    // detective slot +0xCC 0x744930 / FBI leader 0x582060: the same over the squad (+0x98 / +0x94; run 30 E)
    let list = if matches!(p.body.class, 0x12 | 0x14) { "members" } else { "hoods" };
    for m in w.obj(p.id).child_list(list).to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.body.life != 0 {
            continue;
        }
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        while mp.goals.front().is_some_and(|g| g.kind() != 6) {
            mp.goals.pop_front();
        }
        if mp.goals.is_empty() {
            let mut g = Goal::new(6);
            // 0x5617B0 (kind 6): `+4`, `+5`, `+8` (u32), `+0x10` (6 bytes), `+0x18` bits 0-6 and `+0x1C`; the sub
            // list is copied below
            g.b[4] = head.b[4];
            g.b[8..0xC].copy_from_slice(&head.b[8..0xC]);
            g.b[0x10..0x16].copy_from_slice(&head.b[0x10..0x16]);
            g.b[0x18] = (g.b[0x18] & !0x7F) | (head.b[0x18] & 0x7F);
            g.b[0x1C] = head.b[0x1C];
            mp.goals.push_back(g);
        }
        let from = mp.body.pos;
        let sub = mp.goals.front_mut().map(|g| {
            g.sub = head.sub.clone();
            std::mem::take(&mut g.sub)
        });
        if let Some(mut sub) = sub {
            super::goal_rebase::rebase(&mut sub, from, r.d.map, &mut w.rng); // GoalList_rebase 0x565F00
            if let Some(g) = mp.goals.front_mut() {
                g.sub = sub;
            }
        }
        hood_goals::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
    let from = p.body.pos;
    if let Some(g) = p.goals.front_mut() {
        goals::list::smooth(&mut g.sub, from);
    }
}
