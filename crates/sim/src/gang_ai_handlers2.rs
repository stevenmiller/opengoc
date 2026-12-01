// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-tree handlers met on `Week 25.011` once Officials runs (docs/systems/gang_ai_handlers2.md): **PoliceChief**
//! (38, 0x4B1FB0), **Court Cases** (34, 0x4B2E90) and **Attack Enemy** (26, 0x73A3D0), written against
//! [`Handlers`] so the emulator oracle (tools/handlers2case.py) can run them with stubbed children.
//!
//! Node data that the original keeps as object pointers (Bribe `+0x08` = person, A Case `+0x0C` = court case) is
//! kept here as a tag in the same bytes: the person's `ObjId` index, the case's list index. A loaded node's tag
//! comes from its saved reference link, and a saved node writes the link back from the tag, as the loader 0x674C80
//! and the saver 0x674BA0 do (`crate::world::tree_links`: `bribe_node_tag`, `a_case_node_tag`; run 49 c5).

use crate::gang_ai_goals::case_importance;
use crate::gang_ai_officials::add_child;
use crate::gang_ai_tree::{expand, subtree_has, GoalNode, GoalTree, Handlers};
use crate::world::{ObjId, World};

pub const BRIBE: u8 = 36;
pub const DONATE: u8 = 37;
pub const A_CASE: u8 = 40;
/// Attack Enemy's fixed children: 60 (hit the boss), 58 (attack accounts), 59 (stop a winner).
pub const HIT_BOSS: u8 = 60;
pub const ATTACK_ACCOUNTS: u8 = 58;
pub const STOP_WINNER: u8 = 59;

// ---------------------------------------------------------------------------------------------------------------
// PoliceChief (38)

/// PoliceChief 0x4B1FB0 (not re-run): a Bribe (36) child with `+0x08` = the police chief (game `+0x29C` `+0x48`,
/// 0 without a police object; `chief` is its tag), then — only when the bribe failed (0) — a Donate (37) child.
/// No "already in the tree" test. A child returning 1 is kept (0x677A80), `+0x44` = 1, result 1; 2 → deleted,
/// `+0x44` = 1, result 2; 0 → deleted and the next one tried; both 0 → 0.
pub fn police_chief(tree: &mut GoalTree, node: &mut GoalNode, chief: u32, h: &mut dyn Handlers) -> u8 {
    for kind in [BRIBE, DONATE] {
        let mut n = tree.new_node(kind);
        if kind == BRIBE {
            n.data[..4].copy_from_slice(&chief.to_le_bytes());
        }
        match expand(tree, &mut n, h) {
            1 => {
                add_child(tree, node, n);
                node.expanded = true;
                return 1;
            }
            2 => {
                tree.delete(n);
                node.expanded = true;
                return 2;
            }
            _ => tree.delete(n),
        }
    }
    0
}

/// The tag of the police chief for [`police_chief`]: the police object's `ObjId` index (its actor part `+0x48` is
/// the chief), 0 without one.
pub fn police_chief_tag(w: &World) -> u32 {
    w.lists.t21.map_or(0, |p| p.0)
}

// ---------------------------------------------------------------------------------------------------------------
// Court Cases (34)

/// One court case as Court Cases reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseView {
    /// Case byte `+8` ("an A Case was made for it").
    pub handled: bool,
    /// Case byte `+0` (3 = closed).
    pub state: u8,
    /// Our people among the event's perpetrators (`+0x10`, count `+0x0C`; `+0x84 & 0x1F` = our gang index), in
    /// list order: (type `+0x0A`, vt `+0x10C` skill).
    pub ours: Vec<(u8, i32)>,
}

/// What Court Cases reads of the world, implemented by the World handlers and by the emulator-golden test.
pub trait CourtWorld {
    /// The detectives of the police list `+0x158` whose event (`+0xC0`) has one of our people
    /// (`CrimeEvent_has_gang` 0x724D50), in list order, as Bribe tags.
    fn court_bribe_targets(&mut self) -> Vec<u32>;
    /// Number of court cases (game `+0x6F20`).
    fn court_case_count(&mut self) -> usize;
    fn court_case(&mut self, k: usize) -> CaseView;
    /// 0x485B10 = `Court_verdict` 0x484670 on case `k` (draws; picks the judge).
    fn court_case_verdict(&mut self, k: usize) -> u8;
    /// Case byte `+8` = 1.
    fn court_case_mark(&mut self, k: usize);
}

/// Court Cases 0x4B2E90 (not re-run, `+0x44` never set: it runs again on every walk while kept).
///
/// 1. For each detective of [`CourtWorld::court_bribe_targets`]: a Bribe (36) child (`+0x08` = the detective), kept
///    on 1 (0x677A80), deleted on 0 / 2. No "already in the tree" test.
/// 2. For each case not handled (`+8`), not closed (state 3), whose verdict (0x485B10, **drawn again on every
///    walk**) is 2 (convicted): importance [`case_importance`] of our people (another type of ours → return 0 at
///    once); with fewer than 20 children an A Case (40, `+0x08` = importance, `+0x0C` = case) kept on 1 and the
///    case marked handled; with 20 the first A Case child of lower importance is replaced when the new one returns
///    1 (old one deleted after the new one was made: its dtor clears presence byte 40).
/// 3. Result 2 without children, else 1.
pub fn court_cases<H: Handlers + CourtWorld>(tree: &mut GoalTree, node: &mut GoalNode, h: &mut H) -> u8 {
    for d in h.court_bribe_targets() {
        let mut n = tree.new_node(BRIBE);
        n.data[..4].copy_from_slice(&d.to_le_bytes());
        if expand(tree, &mut n, h) == 1 {
            add_child(tree, node, n);
        } else {
            tree.delete(n);
        }
    }
    let count = h.court_case_count();
    for k in 0..count {
        let c = h.court_case(k);
        if c.handled || c.state == 3 || h.court_case_verdict(k) != 2 {
            continue;
        }
        let Some(imp) = case_importance(&c.ours) else { return 0 };
        let mk = |tree: &mut GoalTree| {
            let mut n = tree.new_node(A_CASE);
            n.data[..4].copy_from_slice(&imp.to_le_bytes());
            n.data[4..].copy_from_slice(&(k as u32).to_le_bytes());
            n
        };
        if node.children.len() < 20 {
            let mut n = mk(tree);
            if expand(tree, &mut n, h) == 1 {
                add_child(tree, node, n);
                h.court_case_mark(k);
            } else {
                tree.delete(n);
            }
        } else if let Some(i) = node
            .children
            .iter()
            .position(|c| c.kind == A_CASE && i32::from_le_bytes(c.data[..4].try_into().unwrap()) < imp)
        {
            let mut n = mk(tree);
            if expand(tree, &mut n, h) == 1 {
                let old = std::mem::replace(&mut node.children[i], n);
                tree.delete(old);
                h.court_case_mark(k);
            } else {
                tree.delete(n);
            }
        }
    }
    if node.children.is_empty() { 2 } else { 1 }
}

/// `Hood_skill_average` 0x6F95C0 (vt `+0x10C` of the hoods): `(intelligence / 4 + Σ skills) / 11`. Slot `+0x10C`
/// of the vtables (run 49 c): 0x1D 0x781878, 0x1C 0x77EF60 and 0x1F 0x77E848 all use 0x6F95C0; the accountant
/// 0x77EC80 and lawyer 0x782568 use `HoodBase_skill_average` 0x461B20 (`+0x80 >> 2`).
pub fn hood_skill_average(intelligence: u8, skills: &[u8; 10]) -> i32 {
    (i32::from(intelligence >> 2) + skills.iter().map(|&s| i32::from(s)).sum::<i32>()) / 11
}

/// The perpetrators (`+0x10`) of crime event `e` that belong to gang index `gi` (`+0x84 & 0x1F`), as
/// (type, vt `+0x10C`) in list order.
pub fn event_people_of(w: &World, e: ObjId, gi: usize) -> Vec<(u8, i32)> {
    crate::court_week::linked(w, e, "+0x10")
        .into_iter()
        .filter_map(|p| {
            let d = &w.obj(p).data;
            let hb = d.hood_base()?;
            if (hb.flags & 0x1F) as usize != gi {
                return None;
            }
            let t = w.obj(p).class.type_id().unwrap_or(0);
            let skill = match t {
                0x1C | 0x1D | 0x1F => hood_skill_average(hb.intelligence, &crate::gang_ai_turn::hood_view(w, p).skills),
                _ => i32::from(hb.intelligence >> 2),
            };
            Some((t, skill))
        })
        .collect()
}

/// `CrimeEvent_has_gang` 0x724D50(g) on event `e`: a perpetrator with `+0x84 & 0x1F == g`.
pub fn event_has_gang(w: &World, e: ObjId, gi: usize) -> bool {
    crate::court_week::linked(w, e, "+0x10")
        .into_iter()
        .any(|p| w.obj(p).data.hood_base().is_some_and(|h| (h.flags & 0x1F) as usize == gi))
}

/// The detectives of the police list `+0x158` (`type12.2`) investigating (`+0xC0`) an event with one of gang `gi`'s
/// people, as `ObjId` tags.
pub fn bribe_targets(w: &World, gi: usize) -> Vec<u32> {
    let Some(police) = w.lists.t21 else { return vec![] };
    w.obj(police)
        .child_list("type12.2")
        .iter()
        .filter(|&&d| !w.is_removed(d))
        .filter(|&&d| crate::court_week::linked(w, d, "+0xC0").first().is_some_and(|&e| event_has_gang(w, e, gi)))
        .map(|d| d.0)
        .collect()
}

/// [`CaseView`] of case `k` of the World for gang `gi`.
pub fn case_view(w: &World, k: usize, gi: usize) -> CaseView {
    let cases = crate::court_week::court_cases(w);
    let (c, b8) = cases[k];
    let ours = crate::court_week::case_event(w, k).map_or(vec![], |e| event_people_of(w, e, gi));
    CaseView { handled: b8 != 0, state: c.state, ours }
}

// ---------------------------------------------------------------------------------------------------------------
// Attack Enemy (26)

/// What Attack Enemy reads for its target gang t (`+0x08`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackEnemyInput {
    /// `Game_gang_by_index` 0x666AC0(t) is a gang with `+0x24 & 0x38000000` clear.
    pub target_alive: bool,
    /// Our stance towards t (gang `+0x4BB + t`; 0 alliance, 1 peace, 2 cease fire, 3 aggression, 4 war).
    pub stance: u8,
    /// Intel record `+0x00` for t (gang `+0x5A4 + 0x94 t`): the attack node 54–57.
    pub intel_type: u32,
}

/// Attack Enemy 0x73A3D0 (`+0x46` = 1, `+0x44` = 0 every run). Stance alliance / peace, or the target gone or
/// dead: every child deleted, `+0x44` = 1, `+0x46` = 0, result 2 — **the original leaves the child count `+0x45`
/// and the freed pointers in place** (the dtor 0x674840 does not unlink), so the parent's delete of this node runs
/// the children's dtors a second time (bug GA31: a double free whose outcome depends on the heap; here the children
/// are simply gone, the only defined outcome).
/// Else the children 60, the intel type, 58, 59 (each with byte `+0x08` = target) that the subtree lacks
/// (0x677970), each kept on 1 (0x677A80), deleted on 0 / 2. Result 1 with children, else 0. No self test (GA3).
pub fn attack_enemy(tree: &mut GoalTree, node: &mut GoalNode, inp: &AttackEnemyInput, h: &mut dyn Handlers) -> u8 {
    node.rerun = true;
    node.expanded = false;
    if inp.stance <= 1 || !inp.target_alive {
        for c in std::mem::take(&mut node.children) {
            tree.delete(c);
        }
        node.expanded = true;
        node.rerun = false;
        return 2;
    }
    let t = node.data[0];
    for kind in [u32::from(HIT_BOSS), inp.intel_type, u32::from(ATTACK_ACCOUNTS), u32::from(STOP_WINNER)] {
        let kind = kind as u8;
        if subtree_has(node, kind) {
            continue;
        }
        let mut n = tree.new_node(kind);
        n.data[0] = t;
        if expand(tree, &mut n, h) == 1 {
            add_child(tree, node, n);
        } else {
            tree.delete(n);
        }
    }
    u8::from(!node.children.is_empty())
}

/// [`AttackEnemyInput`] of gang `gi`'s Attack Enemy node with target `t` on the World: the intel type is gang gi's
/// record on t `+0x00` ([`World::gang_intel_node`], set weekly by 0x6DF4C0 in `Gang_week_update`; 56 after a load
/// until the first week end).
pub fn attack_enemy_input(w: &World, gi: usize, t: u8) -> AttackEnemyInput {
    let t = usize::from(t);
    if t >= w.gang_bytes() || t >= w.gangs.len() {
        return AttackEnemyInput { target_alive: false, stance: 0, intel_type: 0 };
    }
    let me = crate::week::gang_data(w, gi);
    let stance = me.stance[t];
    AttackEnemyInput { target_alive: crate::week::gang_alive(w, t), stance, intel_type: w.gang_intel_node[gi][t] }
}
