// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-tree handler Rob Business (12, 0x691F10) (docs/systems/gang_ai_handlers5.md), checked against the emulated
//! original (tools/handlers5case.py) with a fabricated candidate list.

use crate::gang_ai_goals::{raid_manpower, rob_business_picks, DivideByZero};
use crate::gang_ai_tree::GoalNode;
use crate::rng::GameRng;
use crate::succession::list_sort;

pub const ROB_BUSINESS: u8 = 12;

/// A candidate of 0x6911E0: the business tile's position (`+0x04/+0x05`) and the profit group of its business
/// type (economics record `+0x34`, game `+0x9E0 + 0x84 * vt +0x12C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RobCandidate {
    pub pos: (u16, u16),
    pub group: u8,
    /// `Tile_gang_bits` 0x528FB0(our slot) of the candidate's own tile: the raid's extra manpower (0x6920DE: ECX =
    /// the tile pointer just taken from the sorted list; run 49 c3, disassembly).
    pub bits: u8,
}

/// A raid order (21) of Rob Business: place `+0x18/+0x1A`, manpower `+0x15`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RobOrder {
    pub x: u16,
    pub y: u16,
    pub manpower: u8,
}

/// Rob Business (12): the candidates (0x6911E0, in list order) are sorted by profit group, highest first
/// (`List_sort` 0x4FA550 with 0x6917D0: draws), even when empty; none -> 0. Else `Gang_size / 2` raids (21) at the
/// picks of [`rob_business_picks`] (draws; bug GA5 when the candidates run out), manpower
/// `Tile_gang_bits + 2` of the picked candidate's tile ([`RobCandidate::bits`]); `+0x44` = 1, result 2.
pub fn rob_business(
    node: &mut GoalNode,
    candidates: Vec<RobCandidate>,
    gang_size: i32,
    rng: &mut GameRng,
    fix_ga5: bool,
) -> Result<(u8, Vec<RobOrder>), DivideByZero> {
    // 0x6917D0(a, b): -1 when a's group is higher, 1 when lower
    let sorted = list_sort(candidates, &mut |a: &RobCandidate, b: &RobCandidate| i32::from(b.group < a.group) * -1 + i32::from(a.group < b.group), rng);
    if sorted.is_empty() {
        return Ok((0, vec![]));
    }
    let picks = rob_business_picks(sorted.len(), gang_size, rng, fix_ga5)?;
    let orders = picks
        .into_iter()
        .map(|k| RobOrder { x: u16::from(sorted[k].pos.0), y: u16::from(sorted[k].pos.1), manpower: raid_manpower(sorted[k].bits) })
        .collect();
    node.expanded = true;
    Ok((2, orders))
}
