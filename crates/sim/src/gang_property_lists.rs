// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_rebuild_property_lists` 0x6E0890 (this = gang boss; `Week_end` step 15, once per gang; decoded in
//! docs/systems/weekly_turn_B.md). Helper "run9_weekly", 2026-10-28. No random numbers.
//!
//! Empties the gang's tile lists `+0x1DC`, `+0x1FC`, `+0x23C`, `+0x25C` (not `+0x21C`) and scans the map x = 0..199
//! outer, y = 0..159 inner. A tile that is its own anchor (`Tile_anchor` 0x5C4610; here: the linked parts of a
//! kind-3 / 9 business, `a != -1`, are not) and has a controller `c` (vt `+0xA8`) is "ours" when `c` is this gang
//! (type 0x1E) or a gangster 0x1C whose `+0x74` is this gang; it is then taken when its state (vt `+0xC8`,
//! `+0x38 & 7`) is not 3, the flag 0x80 of vt `+0x88` is clear and vt `+0xB8` is 0:
//!
//! | kind | list |
//! |------|------|
//! | 2 | `+0x1FC` |
//! | 3, 9 | `+0x1DC`; a controller that is neither 0x1C nor 0x1E: `+0x21C` when the owner (vt `+0xB0`) is this gang, the state is **0**, flag 0x80 clear and vt `+0xB8` = 0 |
//! | 6 | `+0x23C` |
//! | 7 | `+0x25C` |
//!
//! Each list is "add unique", appended at the tail (0x434C60 / 0x434F60 / 0x435260 / 0x435560 are one template: a
//! walk for an equal key, else a node (from the free list or new) linked after the tail `+4`; run 47 V2).
//! World mapping (as `gang_ai_handlers9::hq_tile_at`): vt `+0x88` = `bits_38_b` (bit 0x80), vt `+0xC8` =
//! `bits_38_a & 7`, vt `+0xB8` = `b_34` (run 49 c, the exe's vtables: kinds 3 0x780AC0 and 9 0x77FF68 use
//! `Building_is_bankrupt` 0x526870 = byte `+0x34`, `BuildingTile_flags` 0x5275A0 = `+0x38 >> 3 & 0x7FF` and
//! `Building_state` 0x5268B0; the linked part 0x781260 forwards all three to its anchor `+0x6C` and is skipped here);
//! controller / owner = the tile's chunk-12
//! links `+0x2C` / `+0x30` (kinds 6 / 7: the door search of vt `+0xA8` taken as the tile itself, as
//! `election_shares`).

use crate::world::{GangTiles, ObjId, Ref, World};
use formats::save::city::TileBody;

/// What one [`rebuild_property_lists`] produced (list lengths after the rebuild).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PropertyLists {
    pub n_1dc: usize,
    pub n_1fc: usize,
    pub n_21c_added: usize,
    pub n_23c: usize,
    pub n_25c: usize,
}

fn building(b: &TileBody) -> Option<&formats::save::city::Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn add_unique(l: &mut Vec<[u16; 2]>, p: [u16; 2]) -> bool {
    if l.contains(&p) {
        return false;
    }
    l.push(p);
    true
}

/// `Gang_rebuild_property_lists` 0x6E0890 on gang slot `gi` (see the module notes).
pub fn rebuild_property_lists(w: &mut World, gi: usize) -> PropertyLists {
    let Some(slot) = w.gangs.get(gi) else { return PropertyLists::default() };
    let me = slot.boss;
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    let bw = w.game.city.blocks_w as i32;
    let (mw, mh) = (bw * 5, w.game.city.blocks_h as i32 * 5);
    let mut t = GangTiles { tiles_21c: w.gangs[gi].tiles.tiles_21c.clone(), ..GangTiles::default() };
    let mut added_21c = 0;
    let ours = |c: ObjId| -> Option<bool> {
        match w.obj(c).class.type_id() {
            Some(0x1E) => Some(c == me),
            Some(0x1C) => Some(w.obj(c).links.iter().any(|l| l.field == "+0x74" && l.at == [0; 3] && l.target == Ref::To(me))),
            _ => None,
        }
    };
    // run 82 k: the exe's 200 x 160 (`MapSize::FIXED`); a Fan large city's whole map (before, its gangs' buildings
    // outside the top-left 40 x 32 blocks were in no property list)
    let (tw, th) = w.rule_size().tiles();
    for x in 0..tw as i32 {
        for y in 0..th as i32 {
            if x >= mw || y >= mh {
                continue;
            }
            let Some(tile) = crate::gang_ai_recruit::saved_tile(w, x, y) else { continue };
            let kind = tile.kind;
            if (kind == 3 || kind == 9) && tile.a != -1 {
                continue; // a linked part: its anchor is elsewhere
            }
            if !matches!(kind, 2 | 3 | 6 | 7 | 9) {
                continue;
            }
            let key = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
            let (ctrl, owner) = links.get(&key).copied().unwrap_or((Ref::Null, Ref::Null));
            let Some(c) = ctrl.obj() else { continue };
            let Some(b) = building(&tile.body) else { continue };
            let state = b.bits_38_a & 7;
            let usable = b.bits_38_b & 0x80 == 0 && b.b_34 == 0;
            let p = [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))];
            match ours(c) {
                Some(true) if state != 3 && usable => {
                    let l = match kind {
                        2 => &mut t.tiles_1fc,
                        3 | 9 => &mut t.tiles_1dc,
                        6 => &mut t.tiles_23c,
                        _ => &mut t.tiles_25c,
                    };
                    add_unique(l, p);
                }
                None if (kind == 3 || kind == 9) && owner.obj() == Some(me) && state == 0 && usable => {
                    added_21c += usize::from(add_unique(&mut t.tiles_21c, p));
                }
                _ => {}
            }
        }
    }
    let r = PropertyLists {
        n_1dc: t.tiles_1dc.len(),
        n_1fc: t.tiles_1fc.len(),
        n_21c_added: added_21c,
        n_23c: t.tiles_23c.len(),
        n_25c: t.tiles_25c.len(),
    };
    w.gangs[gi].tiles = t;
    r
}
