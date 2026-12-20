// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-tree handlers met on `Week 25.011` once Court Cases / Attack Enemy run (docs/systems/gang_ai_handlers3.md):
//! **Bribe** (36, 0x4B3970), **Hit Boss** (60, 0x740100) and **Attack Accounts** (58, 0x73ED70), written against
//! [`Handlers`] so the emulator oracle (tools/handlers3case.py) can run them with stubbed children.

use crate::gang_ai_officials::add_child;
use crate::gang_ai_tree::{expand, GoalNode, GoalTree, Handlers};
use crate::world::{ObjId, World};

pub const GAIN_MONEY: u8 = 1;
pub const RECRUIT_LAWYER: u8 = 39;
pub const ATTACK_LBUSINESS: u8 = 57;
/// Order type 26 (kill).
pub const KILL: u8 = 26;
/// Lawyer order type 0x29 (bribe officials).
pub const LAWYER_BRIBE: u8 = 0x29;

/// What the handlers of this module leave besides the planning list (kept by `WorldHandlers` / `TreeTurn`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extra {
    /// Bribe tags whose lawyer order 0x29 was offered (allowance already taken).
    pub lawyer_bribes: Vec<u32>,
    /// (planning-list index, `+0x20` target tag) of the kill orders: Hit Boss = the gang index, Attack Accounts = the
    /// accountant's `ObjId` index.
    pub targets: Vec<(usize, u32)>,
    /// (planning-list index, money `+0x24`) of Donate 37 and the Assets bribe orders; the plan's `+0x20`.
    pub money: Vec<(usize, i32)>,
    /// Gang `+0x57C` (map blocks, not saved, cleared weekly by 0x6D08A0): the blocks the Obtain Info nodes took
    /// this turn (`crate::gang_ai_handlers7`); `None` until the first one runs.
    pub planned_57c: Option<formats::save::objects::BitGrid>,
    /// Our intel records on gangs 0..3 (gang `+0x5A4 + 0x94 g`, `crate::gang_intel`), rebuilt by
    /// [`crate::gang_ai_turn::tree_turn`] before the walk; empty = not built (as no intel).
    pub intel: Vec<crate::gang_intel::IntelRecord>,
    /// (planning-list index, flag bits) of the orders whose handler sets the order flags `+0x10` (head `+0x0C`):
    /// Attack IBusiness / LBusiness strategy 4's bomb / torch `|= 4` ([`crate::plans::flag::PRIVATE`]), which
    /// `Lieutenant_add_plan` 0x48F860 copies into the plan (run 34 U: emulator Week 25.011 after a played week, the
    /// plans 25 / 28 of gang 1 carry flags 0x24).
    pub order_flags: Vec<(usize, u16)>,
}

/// The person types Bribe acts on (others: done at once).
pub fn bribable(kind: u8) -> bool {
    matches!(kind, 0x11 | 0x12 | 0x15 | 0x16 | 0x20 | 0x21)
}

// ---------------------------------------------------------------------------------------------------------------
// Bribe (36)

/// What Bribe reads: the person `+0x08` (`None` = null), its type `+0x0A`, whether we have a lawyer (`+0x48C`) and
/// the price vt `+0x64`(our gang index `+0xF8`) (only read with a lawyer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BribeInput {
    pub person: Option<u8>,
    pub has_lawyer: bool,
    pub price: i32,
}

/// The child step of Bribe: the new child is expanded at once; 1 → kept (0x677A80), `+0x44` = 1, result 1;
/// 2 → deleted, **`+0x44` = 0, result 1**; 0 / other → deleted, `None` (the caller ends with `+0x44` = 1, 2).
fn bribe_child(tree: &mut GoalTree, node: &mut GoalNode, mut n: GoalNode, h: &mut dyn Handlers) -> Option<u8> {
    match expand(tree, &mut n, h) {
        1 => {
            add_child(tree, node, n);
            node.expanded = true;
            Some(1)
        }
        2 => {
            tree.delete(n);
            node.expanded = false;
            Some(1)
        }
        _ => {
            tree.delete(n);
            None
        }
    }
}

/// Bribe 0x4B3970 (not re-run). Null person → 0. A person of another type than [`bribable`] → `+0x44` = 1, 2.
/// Without a lawyer: a Recruit Lawyer (39) child unless one is in the tree (presence byte, tree `+0x33`), step
/// [`bribe_child`]. With a lawyer: price < allowance `+0x518` → allowance −= price and a 0x4C-byte lawyer order
/// 0x29 (`+0x18` = person) is offered to the lawyer (0x760A70, checked by 0x760880, withdrawn on a negative check
/// 0x760BF0; the outcome does not matter here: `*offered` = true); else a Gain Money (1) child with `+0x08` = price.
/// Every path that does not return early: `+0x44` = 1, result 2.
pub fn bribe(
    tree: &mut GoalTree,
    node: &mut GoalNode,
    inp: &BribeInput,
    budget: &mut i32,
    offered: &mut bool,
    h: &mut dyn Handlers,
) -> u8 {
    let Some(kind) = inp.person else { return 0 };
    if bribable(kind) {
        if !inp.has_lawyer {
            if tree.present[usize::from(RECRUIT_LAWYER)] == 0 {
                let n = tree.new_node(RECRUIT_LAWYER);
                if let Some(r) = bribe_child(tree, node, n, h) {
                    return r;
                }
            }
        } else if inp.price < *budget {
            *budget -= inp.price;
            *offered = true;
        } else {
            let mut n = tree.new_node(GAIN_MONEY);
            n.data[..4].copy_from_slice(&inp.price.to_le_bytes());
            if let Some(r) = bribe_child(tree, node, n, h) {
                return r;
            }
        }
    }
    node.expanded = true;
    2
}

/// `Police_event_of_detective` 0x579770: the first event of the police list `+0xF8` whose investigator `+0x2C` is
/// `det`.
pub fn event_of_detective(w: &World, det: ObjId) -> Option<ObjId> {
    let police = w.lists.t21?;
    w.obj(police)
        .child_list("events")
        .iter()
        .copied()
        .find(|&e| crate::court_week::linked(w, e, "+0x2C").first() == Some(&det))
}

/// Bribe price vt `+0x64`(g) of a detective (0x74AA20): with an event (0x579770) that has one of gang g's people
/// (0x724D50): `(attitude(g) + event +0x24) × POLICE_CASE_BRIBE_MULTIPLIER / 0x1FE + POLICE_CASE_BRIBE_BASE`, else
/// `attitude(g) × POLICE_BRIBE_MULTIPLIER / 0xFF + POLICE_BRIBE_BASE` (attitude = `Actor_attitude` 0x5A4400).
pub fn detective_price(attitude: u8, event_evidence: Option<i32>, c: &formats::tables::constants::Constants) -> i32 {
    match event_evidence {
        Some(ev) => (i32::from(attitude) + ev).wrapping_mul(c.police_case_bribe_multiplier) / 0x1FE + c.police_case_bribe_base,
        None => i32::from(attitude) * c.police_bribe_multiplier / 0xFF + c.police_bribe_base,
    }
}

/// Bribe price of the police chief (vt `+0x64` 0x579820 of the police object's actor part `+0x48`):
/// `attitude(g) × POLICE_CHIEF_BRIBE_MULTIPLIER / 0xFF + POLICE_CHIEF_BRIBE_BASE`.
pub fn chief_price(attitude: u8, c: &formats::tables::constants::Constants) -> i32 {
    i32::from(attitude) * c.police_chief_bribe_multiplier / 0xFF + c.police_chief_bribe_base
}

/// [`BribeInput`] of gang `gi`'s Bribe node with person tag `tag` (the `ObjId` index; 0 = null, as
/// `police_chief_tag`). The price is the person's vt `+0x64`(gi), the same call the lawyer's bribe order makes
/// ([`crate::tick::lawyer_orders::bribe_price`]: policeman 0x11 0x51B290, detective 0x12 0x74AA20, judge 0x15 0x487220,
/// attorney 0x16 0x4FBF20, mayor 0x20 0x4C3250, chief 0x21 0x579820). Always `Some` (kept as an `Option` for the
/// caller's unported path).
pub fn bribe_input(w: &World, gi: usize, tag: u32) -> Option<BribeInput> {
    if tag == 0 || tag as usize >= w.objects.len() {
        return Some(BribeInput { person: None, has_lawyer: false, price: 0 });
    }
    let p = ObjId(tag);
    if w.is_removed(p) {
        return Some(BribeInput { person: None, has_lawyer: false, price: 0 });
    }
    let kind = w.obj(p).class.type_id().unwrap_or(0);
    let has_lawyer = !w.obj(w.gangs[gi].boss).child_list("t1b").is_empty();
    let price = if !has_lawyer || !bribable(kind) { 0 } else { crate::tick::lawyer_orders::bribe_price(w, p, gi as u8) };
    Some(BribeInput { person: Some(kind), has_lawyer, price })
}

// ---------------------------------------------------------------------------------------------------------------
// Hit Boss (60)

/// What Hit Boss reads for target t (`+0x08`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitBossInput {
    /// `Game_gang_by_index` 0x666AC0(t) is a gang with `+0x24 & 0x38000000` clear.
    pub target_alive: bool,
    /// The target's HQ tile (`+0x2D0/+0x2D2`, 0x664D50) is kind 2 (vt `+0x20`) and known to us (vt `+0x90`(our
    /// index) = tile `+0x28` bit g).
    pub hq_known: bool,
    /// Our stance towards t (`+0x4BB + t`).
    pub stance: u8,
    /// The target's HQ position (`+0x2D0`, 6 bytes).
    pub hq: crate::behaviour::Pos,
}

/// A kill order (26) of Hit Boss / Attack Accounts: target (`+0x20`: the gang / the accountant), place `+0x18`,
/// manpower (`Some` = set by the handler).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KillOrder {
    pub target: u32,
    pub pos: crate::behaviour::Pos,
    pub men: Option<u8>,
}

/// Hit Boss 0x740100 (`+0x44` / `+0x46` untouched). Target missing or dead → 2. Stance not 3 / 4 or the HQ not a
/// known kind-2 tile → 0. Else a kill order (26) with `+0x20` = the target gang, manpower 4, at the HQ → 2.
pub fn hit_boss(inp: &HitBossInput, target_tag: u32) -> (u8, Option<KillOrder>) {
    if !inp.target_alive {
        return (2, None);
    }
    if !(3..=4).contains(&inp.stance) || !inp.hq_known {
        return (0, None);
    }
    (2, Some(KillOrder { target: target_tag, pos: inp.hq, men: Some(4) }))
}

/// [`HitBossInput`] of gang `gi` against target `t` on the World.
pub fn hit_boss_input(w: &World, gi: usize, t: u8) -> HitBossInput {
    let t = usize::from(t);
    let none = crate::path::NONE;
    if t >= w.gang_bytes() || t >= w.gangs.len() || !crate::week::gang_alive(w, t) {
        return HitBossInput { target_alive: false, hq_known: false, stance: 0, hq: none };
    }
    let g = crate::week::gang_data(w, t);
    let hq = crate::behaviour::Pos { x: g.pos_2d0.x, y: g.pos_2d0.y, sx: g.pos_2d0.f_4 as i8, sy: g.pos_2d0.f_5 as i8 };
    let hq_known = crate::gang_ai_recruit::saved_tile(w, i32::from(hq.x), i32::from(hq.y)).is_some_and(|tile| {
        tile.kind == 2
            && match &tile.body {
                formats::save::city::TileBody::Kind2 { building, .. } => {
                    // gangs 4..7 of a game of more gangs: crate::gang_bits (run 82 z)
                    building.bits_28 & 0x0F & (1u8.checked_shl(gi as u32).unwrap_or(0)) != 0
                        || (gi >= 4 && crate::gang_bits::knows_at(w, i32::from(hq.x), i32::from(hq.y), gi as usize))
                }
                _ => false,
            }
    });
    let stance = crate::week::gang_data(w, gi).stance[t];
    HitBossInput { target_alive: true, hq_known, stance, hq }
}

// ---------------------------------------------------------------------------------------------------------------
// Attack Accounts (58)

/// What Attack Accounts reads for target t: the gang object exists (0x666AC0, **dead gangs included**), the FBI
/// object exists (game `+0x2A0`), the target's accountant (`+0x488`: tag and position `+0x04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackAccountsInput {
    pub target: bool,
    pub fbi: bool,
    pub accountant: Option<(u32, crate::behaviour::Pos)>,
}

/// Attack Accounts 0x73ED70 (not re-run). With the target gang and the FBI object: an Attack LBusiness (57) child
/// (`+0x08` = t, no "already in the tree" test): 1 → kept, `+0x44` = 1; 2 → deleted, `+0x44` = 1; else deleted. Then
/// with the target's accountant a kill order (26, crime.txt manpower) at him, `+0x20` = him, `+0x44` = 1. End: with
/// children `+0x44` = 1 and 1; else 2 when `+0x44`, else 0.
pub fn attack_accounts(
    tree: &mut GoalTree,
    node: &mut GoalNode,
    inp: &AttackAccountsInput,
    h: &mut dyn Handlers,
) -> (u8, Option<KillOrder>) {
    let mut order = None;
    if inp.target && inp.fbi {
        let mut n = tree.new_node(ATTACK_LBUSINESS);
        n.data[0] = node.data[0];
        match expand(tree, &mut n, h) {
            1 => {
                add_child(tree, node, n);
                node.expanded = true;
            }
            2 => {
                node.expanded = true;
                tree.delete(n);
            }
            _ => tree.delete(n),
        }
        if let Some((tag, pos)) = inp.accountant {
            order = Some(KillOrder { target: tag, pos, men: None });
            node.expanded = true;
        }
    }
    if !node.children.is_empty() {
        node.expanded = true;
        return (1, order);
    }
    (if node.expanded { 2 } else { 0 }, order)
}

/// [`AttackAccountsInput`] of target `t` on the World (FBI object = `lists.t22`).
pub fn attack_accounts_input(w: &World, t: u8) -> AttackAccountsInput {
    let t = usize::from(t);
    if t >= w.gang_bytes() || t >= w.gangs.len() {
        return AttackAccountsInput { target: false, fbi: false, accountant: None };
    }
    let accountant = w
        .obj(w.gangs[t].boss)
        .child_list("t1a")
        .first()
        .and_then(|&a| crate::message_log::pos_of(w, a).map(|p| (a.0, p)));
    AttackAccountsInput { target: true, fbi: w.lists.t22.is_some(), accountant }
}
