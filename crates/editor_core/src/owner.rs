// SPDX-License-Identifier: GPL-3.0-or-later
//! Owner / controller of a building (run 66 a, docs/map_editor.md §10): the map side of the "change owner" edit.
//!
//! The change itself is the original's `Tile_set_controller` 0x525710 / `Tile_set_owner` 0x526570 (the building
//! window's give-business action 0x29), which also moves and retires people; the editor app runs it on the game's
//! World (`crates/editor/src/owner.rs`). Here: which buildings may change hands ([`City::owner_site`]), the gang a
//! chunk-12 reference names ([`City::gang_of_ref`]) and the owner checks of [`City::validate`] ([`City::owner_issues`]).

use crate::{refuse, City, Result, BLOCK, FLAG_SALE, FLAG_SHUT};
use formats::save::city::{Building, TileBody};

/// A building whose owner / controller may change ([`City::owner_site`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerSite {
    /// The building's anchor tile (a linked kind-3 / 9 part means its anchor).
    pub at: (u32, u32),
    /// Tile kind: 2 (illegal business), 3 (business) or 9 (house).
    pub kind: u8,
    /// Chunk 12 `+0x2C` / `+0x30` (file references).
    pub controller: Option<u32>,
    pub owner: Option<u32>,
    /// The gang slot (0..3; Fan 0..7) of the owner reference ([`City::gang_of_ref`]).
    pub owner_gang: Option<usize>,
}

impl City {
    /// The gang slots' gang object ids (the boss `+0x40`, what chunk-12 references name).
    /// (Fan, run 82 aa: every gang slot, also gangs 4..7 of a city of more than four gangs.)
    pub fn gang_ids(&self) -> Vec<u32> {
        self.gang_objs().iter().map(|g| g.base.base.base.base.game_id).collect()
    }

    /// The gang slot whose gang object a chunk-12 reference names (`None`: a person, nobody).
    pub fn gang_of_ref(&self, r: Option<u32>) -> Option<usize> {
        let r = r?;
        self.gang_ids().iter().position(|&id| id == r)
    }

    /// The chunk-12 controller / owner of tile (x, y).
    pub fn tile_refs(&self, (x, y): (u32, u32)) -> (Option<u32>, Option<u32>) {
        let Some((bi, k)) = self.tile_index(x, y) else { return (None, None) };
        self.save.refs.tiles.iter().find(|r| r.block as usize == bi && usize::from(r.tile) == k).map_or((None, None), |r| (r.f_2c, r.f_30))
    }

    /// Checks the map side of an owner change of the building at `at` (any tile of it) and gives its site. Refused
    /// (each rule's source in docs/map_editor.md §10):
    /// - not a kind-2 / 3 / 9 building: kind 1 is a lot, 4 / 5 / 6 / 7 are not changed by this edit (6 / 7 forward
    ///   the controller to an anchor found by search), 8 is municipal (the no-money-here line, building
    ///   window), 10 is outside the city limit;
    /// - a gang's HQ or hideaway tile, any HQ business (kind 2, illegal type 10) and the office building an HQ
    ///   business's front `+0x56` names: the window's Give / Sack / Pay are off on the HQ, Shut down / Sell off for
    ///   the office; an HQ changes hands only with Move HQ / New HQ;
    /// - state `+0x38 & 7` not 0 (being built / raided: the weekly 0x6ED000 pays the construction from the
    ///   controller gang; the window shows only the construction switch);
    /// - for sale (0x200: `Gang_sell_property` 0x6D8E60 sells it for the controller at the week end, no NULL test) or
    ///   shut down (0x80): the window disables its actions.
    pub fn owner_site(&self, at: (u32, u32)) -> Result<OwnerSite> {
        let Some(t) = self.tile(at.0, at.1) else { return refuse(format!("{at:?} is off the map")) };
        let at = t.anchor.unwrap_or(at);
        let (bi, k) = self.tile_index(at.0, at.1).expect("on the map");
        let tile = &self.save.game.city.blocks[bi].tiles[k];
        let building: &Building = match &tile.body {
            TileBody::Kind2 { building, k2 } => {
                if k2.b_54 == 10 {
                    return refuse(format!("{at:?} is an HQ business (illegal type 10): use Move HQ / New HQ"));
                }
                building
            }
            TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. } => building,
            _ => {
                let why = match tile.kind {
                    1 => "a lot",
                    8 => "a municipal building",
                    10 => "off the city map",
                    0 | 12 | 13 => "no building",
                    _ => "a building kind this edit does not change",
                };
                return refuse(format!("{at:?} is {why} (kind {}); owner changes take kind 2, 3 or 9", tile.kind));
            }
        };
        let p = Some((at.0 as i16, at.1 as i16));
        if self.hqs().contains(&p) || self.hideaways().contains(&p) {
            return refuse(format!("{at:?} is a gang HQ or hideaway"));
        }
        if let Some(c) = self.office_of(at) {
            return refuse(format!("{at:?} is the office of the HQ business at {c:?}: use Move HQ / New HQ"));
        }
        if building.bits_38_a & 7 != 0 {
            return refuse(format!("{at:?} is in state {} (being built / raided): the game allows no change then", building.bits_38_a & 7));
        }
        if building.bits_38_b & (FLAG_SALE | FLAG_SHUT) != 0 {
            return refuse(format!("{at:?} is for sale or shut down: take it off sale first (F) / the game allows no change then"));
        }
        let (controller, owner) = self.tile_refs(at);
        Ok(OwnerSite { at, kind: tile.kind, controller, owner, owner_gang: self.gang_of_ref(owner) })
    }

    /// The HQ business (kind 2 / 4 of illegal type 10 on the block centre) whose front `+0x56` is a tile of the
    /// building at `at` (its anchor), if any.
    pub fn office_of(&self, at: (u32, u32)) -> Option<(u32, u32)> {
        let centre = (at.0 - at.0 % BLOCK + 2, at.1 - at.1 % BLOCK + 2);
        let (TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }) = &self.raw_tile(centre.0, centre.1)?.body else { return None };
        if k2.b_54 != 10 {
            return None;
        }
        let front = (u32::from(k2.rec_56.a), u32::from(k2.rec_56.b));
        let f = self.tile(front.0, front.1)?;
        (f.anchor.unwrap_or(front) == at).then_some(centre)
    }

    /// The owner checks of [`City::validate`]: every entry of a gang's lists `+0x1DC` / `+0x21C` (kinds 3 / 9) and
    /// `+0x1FC` (kind 2) is a tile of that kind, and a tile run by a gang object is in its list (as
    /// `Tile_set_controller` keeps them; `Gang_end` 0x6E01B0 walks the lists to free the gang's tiles); a tile owned
    /// by a gang has the gang's bit in `+0x28` (`Tile_set_owner`: the window's "known" test reads it).
    pub(crate) fn owner_issues(&self, issue: &mut dyn FnMut(String)) {
        let ids = self.gang_ids();
        for (g, (l, _)) in self.save.refs.gangs.iter().enumerate().take(self.gang_count()) {
            for (name, list, kinds) in [("+0x1DC", &l.tiles_1dc, &[3u8, 9][..]), ("+0x21C", &l.tiles_21c, &[3, 9]), ("+0x1FC", &l.tiles_1fc, &[2, 4])] {
                for p in list {
                    let k = self.tile(u32::from(p[0]), u32::from(p[1])).map(|t| t.kind);
                    if !k.is_some_and(|k| kinds.contains(&k)) {
                        issue(format!("gang {g}: list {name} holds ({}, {}), a tile of kind {k:?}", p[0], p[1]));
                    }
                }
            }
        }
        let bw = self.save.game.city.blocks_w;
        for r in &self.save.refs.tiles {
            let (bi, k) = (r.block, u32::from(r.tile));
            let at = ((bi % bw) * BLOCK + k % BLOCK, (bi / bw) * BLOCK + k / BLOCK);
            let Some(t) = self.raw_tile(at.0, at.1) else { continue };
            let xy = [at.0 as u16, at.1 as u16];
            if let Some(g) = r.f_2c.and_then(|c| ids.iter().position(|&id| id == c)) {
                let l = &self.save.refs.gangs[g].0;
                let listed = match t.kind {
                    2 => l.tiles_1fc.contains(&xy),
                    3 | 9 => l.tiles_1dc.contains(&xy),
                    _ => true,
                };
                if !listed {
                    issue(format!("{at:?} is run by gang {g} but not in its building list"));
                }
            }
            if let Some(g) = r.f_30.and_then(|o| ids.iter().position(|&id| id == o)) {
                let bits = match &t.body {
                    TileBody::Kind2 { building, .. } | TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. } => Some(building.bits_28),
                    _ => None,
                };
                // (the gang bits are the original's four, `+0x28 & 0x0F`: gangs 4..7 of a Fan city have none yet)
                if g < 4 && bits.is_some_and(|b| b & (1 << g) == 0) {
                    issue(format!("{at:?} is owned by gang {g} but lacks its gang bit (+0x28)"));
                }
            }
        }
    }
}
