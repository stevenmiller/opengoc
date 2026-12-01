// SPDX-License-Identifier: GPL-3.0-or-later
//! **Remove building** (run 67 a, docs/map_editor.md §11): the map side. The removal itself is the original's own
//! `Building_remove_destroyed` 0x557AF0 (what the week turn does to a bombed / shut-down building,
//! `Block_tiles_week` 0x557A40), which also releases people and gang lists, so the editor app runs the sim's port
//! (`sim::building_remove::remove_destroyed`) on the game's World (`crates/editor/src/remove.rs`). Here: which
//! buildings may go ([`City::remove_site`], [`City::remove_site_with`]).
//!
//! Kinds 6 / 7 (run 67 e): their anchor is the original's door search (`Tile_anchor` 0x5C4610 -> 0x5C4950 /
//! 0x5C4700, `sim::path::kind67_anchor`), which needs the look records' door bytes, so the app finds it and passes it
//! in [`SiteContext::anchor67`].

use crate::{refuse, City, Result, BLOCK, FLAG_SALE};
use formats::save::city::{Building, TileBody};

/// A building the remove edit may take ([`City::remove_site`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveSite {
    /// The anchor tile (a linked kind-3 / 9 part means its anchor).
    pub at: (u32, u32),
    /// Tile kind: 2 (illegal business), 3 (business) or 9 (house).
    pub kind: u8,
    /// Every tile of the building (the anchor first), all turned into kind-1 lots.
    pub tiles: Vec<(u32, u32)>,
    /// Chunk 12 `+0x2C` / `+0x30` of the anchor.
    pub controller: Option<u32>,
    pub owner: Option<u32>,
}

/// What [`City::remove_site_with`] cannot work out from the file alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SiteContext {
    /// The anchor of a kind-6 / 7 tile as the original's `Tile_anchor` 0x5C4610 finds it (door search 0x5C4950 /
    /// 0x5C4700 on the look records' door bytes; `sim::path::kind67_anchor`). `None`: a kind-6 / 7 tile is refused.
    pub anchor67: Option<(u32, u32)>,
    /// The block centre's illegal business is removed before this building in the same edit (Clear block), so its
    /// front `+0x56` may go: the front check is skipped.
    pub centre_goes: bool,
}

impl City {
    /// [`City::remove_site_with`] without a door-search anchor (kinds 6 / 7 refused) and with the front check.
    pub fn remove_site(&self, at: (u32, u32)) -> Result<RemoveSite> {
        self.remove_site_with(at, SiteContext::default())
    }

    /// Checks the map side of removing the building at `at` (any tile of it). Refused (docs/map_editor.md §11):
    /// - kinds other than 2 / 3 / 6 / 7 / 9: 0x557AF0's switch does nothing for kinds 1, 4, 5, 8, 10 (its default
    ///   case: the original never removes them);
    /// - kinds 6 / 7 without `cx.anchor67`, or whose anchor is no kind-6 / 7 tile of the same block (the search
    ///   found no tile with a door: `Tile_anchor` gives (bx + 5, by + 5), another block, and the week's removal test
    ///   never sees an anchor); a tile whose position bytes `+4` / `+5` are not its own (0x557AF0 marks by them);
    ///   kind 6: another kind-6 tile of the block run or owned by someone (0x557AF0 marks **every** kind-6 tile of
    ///   the block but releases only the anchor's controller);
    /// - a gang's HQ / hideaway tile, an HQ business (kind 2, illegal type 10) and the front building `+0x56` of the
    ///   block centre's illegal business unless `cx.centre_goes` (the business is removed first: run 67 e);
    /// - a civic / city plan position (`recs_23f0`);
    /// - state `+0x38 & 7` not 0 (being built: the weekly 0x6ED000 still pays its instalments; raided);
    /// - for sale (0x200, a sale pending at the week end);
    /// - owned by someone but run by nobody: 0x557AF0 then leaves the freed tile in the owner's list `+0x21C`
    ///   (a dangling pointer the original saves as heap bytes, bug GX12), which no editor can write exactly.
    pub fn remove_site_with(&self, at: (u32, u32), cx: SiteContext) -> Result<RemoveSite> {
        let Some(t) = self.tile(at.0, at.1) else { return refuse(format!("{at:?} is off the map")) };
        let at = match t.kind {
            6 | 7 => {
                let Some(a) = cx.anchor67 else {
                    return refuse(format!(
                        "{at:?} is a kind-{} building, whose anchor is found by the original's door search (not given here)",
                        t.kind
                    ));
                };
                let same = |p: (u32, u32)| self.tile(p.0, p.1).is_some_and(|u| u.kind == t.kind);
                if a.0 / BLOCK != at.0 / BLOCK || a.1 / BLOCK != at.1 / BLOCK || !same(a) {
                    return refuse(format!(
                        "{at:?} is a kind-{} tile without a door tile in its building: the original's Tile_anchor gives {a:?}, so its removal never takes it",
                        t.kind
                    ));
                }
                a
            }
            _ => t.anchor.unwrap_or(at),
        };
        let (bi, k) = self.tile_index(at.0, at.1).expect("on the map");
        let tile = &self.save.game.city.blocks[bi].tiles[k];
        let building: &Building = match &tile.body {
            TileBody::Kind2 { building, k2 } => {
                if k2.b_54 == 10 {
                    return refuse(format!("{at:?} is an HQ business (illegal type 10): a gang's HQ is not removed"));
                }
                building
            }
            TileBody::Kind3 { building, .. }
            | TileBody::Kind9 { building, .. }
            | TileBody::Kind6 { building, .. }
            | TileBody::Kind7 { building, .. } => building,
            _ => {
                let why = match tile.kind {
                    0 | 12 | 13 => "no building".to_string(),
                    1 => "already a lot".to_string(),
                    k => format!("a kind-{k} building, which the original's removal 0x557AF0 never takes (its default case)"),
                };
                return refuse(format!("{at:?} is {why}; remove takes kind 2, 3, 6, 7 or 9"));
            }
        };
        let (x0, y0) = (at.0 - at.0 % BLOCK, at.1 - at.1 % BLOCK);
        let tiles = match tile.kind {
            2 | 7 => vec![at],
            // every kind-6 tile of the block (0x557AF0 case 6), the anchor first
            6 => std::iter::once(at)
                .chain(
                    (0..BLOCK * BLOCK)
                        .map(|k| (x0 + k % BLOCK, y0 + k / BLOCK))
                        .filter(|&p| p != at && self.tile(p.0, p.1).is_some_and(|u| u.kind == 6)),
                )
                .collect(),
            _ => self.building_group(at)?,
        };
        if matches!(tile.kind, 6 | 7) {
            for &p in &tiles {
                let u = self.tile(p.0, p.1).expect("on the map");
                if (u32::from(u.own_pos.0), u32::from(u.own_pos.1)) != p {
                    return refuse(format!("{p:?}: its position bytes are {:?} (0x557AF0 marks the tiles by them)", u.own_pos));
                }
                if p != at && self.tile_refs(p) != (None, None) {
                    return refuse(format!(
                        "{p:?} is a kind-6 tile run or owned by someone; the removal of the block's kind-6 building at {at:?} takes it without releasing them"
                    ));
                }
            }
        }
        let hq: Vec<(i16, i16)> = self.hqs().into_iter().chain(self.hideaways()).flatten().collect();
        let civic: Vec<(u16, u16)> = self.save.game.city.recs_23f0.iter().map(|r| (r.a, r.b)).collect();
        for &(x, y) in &tiles {
            if hq.contains(&(x as i16, y as i16)) {
                return refuse(format!("({x}, {y}) is a gang HQ or hideaway"));
            }
            if civic.contains(&(x as u16, y as u16)) {
                return refuse(format!("({x}, {y}) is a civic / city plan position"));
            }
        }
        if !cx.centre_goes {
            if let Some(c) = self.front_of(at) {
                return refuse(format!(
                    "{at:?} is the front of the illegal business at {c:?}: remove that first (or clear the block, which removes it first)"
                ));
            }
        }
        if building.bits_38_a & 7 != 0 {
            return refuse(format!("{at:?} is in state {} (being built / raided)", building.bits_38_a & 7));
        }
        if building.bits_38_b & FLAG_SALE != 0 {
            return refuse(format!("{at:?} is for sale: take it off sale first (F)"));
        }
        let (controller, owner) = self.tile_refs(at);
        if controller.is_none() && owner.is_some() {
            return refuse(format!(
                "{at:?} is owned but run by nobody: the original's removal leaves a freed tile in the owner's list then (bug GX12); give it a controller or no owner first"
            ));
        }
        Ok(RemoveSite { at, kind: tile.kind, tiles, controller, owner })
    }

    /// The block centre's illegal business (kind 2 / 4, any type) whose front `+0x56` is a tile of the building at
    /// `at` (its anchor), if any.
    pub fn front_of(&self, at: (u32, u32)) -> Option<(u32, u32)> {
        let centre = (at.0 - at.0 % BLOCK + 2, at.1 - at.1 % BLOCK + 2);
        if centre == at {
            return None;
        }
        let (TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }) = &self.raw_tile(centre.0, centre.1)?.body else { return None };
        let front = (u32::from(k2.rec_56.a), u32::from(k2.rec_56.b));
        let f = self.tile(front.0, front.1)?;
        (f.anchor.unwrap_or(front) == at).then_some(centre)
    }

    /// The buildings of the block of tile `at` that [`City::remove_site`] would take, by anchor (each once), and the
    /// first refusal of another building of the block (lots, plain, park and street tiles are no buildings).
    pub fn block_buildings(&self, at: (u32, u32)) -> (Vec<(u32, u32)>, Option<String>) {
        self.block_buildings_with(at, &|_| None)
    }

    /// [`City::block_buildings`] for Clear block (run 67 e): kind-6 / 7 tiles get their anchor from `anchor67` (the
    /// app's door search; `None` refuses them), and the front of the block centre's illegal business may go when
    /// that business itself is removable (Clear block removes it first).
    pub fn block_buildings_with(&self, at: (u32, u32), anchor67: &dyn Fn((u32, u32)) -> Option<(u32, u32)>) -> (Vec<(u32, u32)>, Option<String>) {
        let (x0, y0) = (at.0 - at.0 % BLOCK, at.1 - at.1 % BLOCK);
        let centre = (x0 + 2, y0 + 2);
        let centre_goes = self.tile(centre.0, centre.1).is_some_and(|t| t.kind == 2) && self.remove_site(centre).is_ok();
        let mut out: Vec<(u32, u32)> = Vec::new();
        let mut why = None;
        for k in 0..BLOCK * BLOCK {
            let p = (x0 + k % BLOCK, y0 + k / BLOCK);
            let Some(t) = self.tile(p.0, p.1) else { continue };
            if matches!(t.kind, 0 | 1 | 10 | 12 | 13) {
                continue;
            }
            let cx = SiteContext { anchor67: if matches!(t.kind, 6 | 7) { anchor67(p) } else { None }, centre_goes };
            match self.remove_site_with(p, cx) {
                Ok(s) if !out.contains(&s.at) => out.push(s.at),
                Ok(_) => {}
                Err(e) if why.is_none() => why = Some(e.to_string()),
                Err(_) => {}
            }
        }
        (out, why)
    }
}
