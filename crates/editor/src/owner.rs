// SPDX-License-Identifier: GPL-3.0-or-later
//! **Owner change** of a building (docs/map_editor.md §10, run 66 a), two edits:
//! - **owner** (`--owner`, key P): the owner `+0x30` alone = gang G or nobody (`Tile_set_owner` 0x526570): the
//!   gang's protection of a business someone else runs (the shipped cities: most gang-owned buildings are run by
//!   their civilian owner); as `Gang_new_city`'s business claims (0x657BE0) and the `Gang_end` 0x6E01B0 map scan;
//! - **controller** (`--controller`, Shift+P): the gang runs it itself: `Tile_set_controller` 0x525710 with the gang
//!   object (the building window's give-business action 0x29), which also makes it the owner; to nobody
//!   `Tile_set_controller(0)` (owner none too).
//!
//! Both are the sim's own functions (`sim::tile_controller`, called, not changed). They keep every derived piece the
//! original ties to the owner: chunk-12 controller / owner, the gang building lists `+0x1DC` / `+0x1FC` / owner list
//! `+0x21C`, the tile's gang bits `+0x28` (and the block centre's), the block presence byte `+0x6A + g`, the
//! territory grid `+0x54C`; an old civilian controller (0x0F / 0x18) retires (life state 3), an old gangster (0x1C /
//! 0x1F) goes home to his gang's HQ (`Civilian_set_pos` with the map, as `Gangster_released` 0x4D93F0).
//! To nobody: `Tile_set_controller(0)`: owner none, `+0x28` bit 4 (empty) and countdown `+0x34` = 4, as when a
//! gang ends (`Gang_end` 0x6E01B0) or a controller dies (`Legal_week`).
//!
//! Also kept up to date (the original refreshes them elsewhere):
//! - the gang statistics counts of `Business_tally_week` 0x669390 (chunk 1: per business record and gang the
//!   buildings run `+0x70 + 2g` and owned `+0x78 + 2g`, illegal records `+0x56` / `+0x5E`, game totals owned
//!   `+0xA0C + 4g` and run `+0xA1C + 4g`; read by the legend window and the City Plan's Owned / Protected buttons).
//!   The original counts them only in the week turn, so after a give they lag until the week's end; the editor adds
//!   the change the next tally would make (`sim::week::business_tally` before and after, the difference added to
//!   the file's counts; every shipped file holds a fresh tally, so it is the same as a recount there);
//! - chunk 3 (territory edge planes, `Plan_territory_edges` 0x5C3C80): the planes of the gangs the edit touches,
//!   redone when the file's plane is the original's own result for the unedited city (as New HQ, §8).

use editor_core::OwnerSite;
use formats::GameDir;
use sim::world::{Class, ObjId, Ref, World};

/// The file bytes of `core` with the building at `at` given to gang `to` (`None`: nobody), the chunk ids that
/// changed and the site.
pub fn change_owner_file(g: &GameDir, core: &editor_core::City, at: (u32, u32), to: Option<usize>, run: bool) -> Result<(Vec<u8>, Vec<u8>, OwnerSite), String> {
    let site = core.owner_site(at).map_err(|e| e.to_string())?;
    if let Some(gi) = to {
        // (Fan, run 82 aa: gangs 4..7 of a city of more than four gangs)
        if gi >= core.gang_count() {
            return Err(format!("no gang {gi} (0..={})", core.gang_count() - 1));
        }
    }
    let (bytes, changed) = crate::hq::edit_world(g, core, "the owner change", |w| change_owner(w, &site, to, run))?;
    Ok((bytes, changed, site))
}

/// The gang slot of a controller / owner reference on the World: a gang object by its slot, a gangster / hood by his
/// gang `+0x74`.
pub fn gang_slot(w: &World, r: Ref) -> Option<usize> {
    let id = r.obj()?;
    let g = match w.obj(id).class {
        Class::Gang => id,
        Class::T1A | Class::T1B | Class::T1C | Class::Hood | Class::T1F => sim::actions::gang_of(w, id)?,
        _ => return None,
    };
    w.gangs.iter().position(|s| s.boss == g)
}

fn tile_at(w: &World, (x, y): (u32, u32)) -> (usize, usize) {
    let bw = w.game.city.blocks_w as usize;
    (((y / 5) as usize) * bw + (x / 5) as usize, ((y % 5) * 5 + x % 5) as usize)
}

fn link(w: &World, (bi, k): (usize, usize)) -> (Ref, Ref) {
    w.tile_links.iter().find(|l| l.block as usize == bi && usize::from(l.tile) == k).map_or((Ref::Null, Ref::Null), |l| (l.f_2c, l.f_30))
}

/// The owner change on the World (see the module docs): `run` = the controller edit, else the owner alone. Refused
/// when nothing would change, and (owner alone) when a gang or its man runs the building and the owner would not be
/// that gang (a gang runs only what it owns: `Tile_set_controller` always sets the owner with it).
pub fn change_owner(w: &mut World, site: &OwnerSite, to: Option<usize>, run: bool) -> Result<(), String> {
    let t = tile_at(w, site.at);
    let new: Option<ObjId> = match to {
        Some(gi) => Some(w.gangs.get(gi).map(|s| s.boss).ok_or_else(|| format!("gang {gi} has no gang object"))?),
        None => None,
    };
    let (ctrl, owner) = link(w, t);
    let who = to.map_or("nobody".to_string(), |g| format!("gang {g}"));
    if run && ctrl.obj() == new && owner.obj() == new {
        return Err(format!("the building at {:?} is already run and owned by {who}", site.at));
    }
    if !run {
        if owner.obj() == new {
            return Err(format!("the building at {:?} is already owned by {who}", site.at));
        }
        if let Some(cg) = gang_slot(w, ctrl) {
            if to != Some(cg) {
                return Err(format!("the building at {:?} is run by gang {cg} (or its man): change its controller instead", site.at));
            }
        }
    }
    let mut touched: Vec<usize> = [gang_slot(w, ctrl), gang_slot(w, owner), to].into_iter().flatten().collect();
    touched.sort_unstable();
    touched.dedup();
    let derived = Derived::before(w);
    if run {
        let map = w.place_map();
        sim::tile_controller::set_controller_on(w, Some(&map), t.0, t.1, new);
    } else {
        sim::tile_controller::set_owner(w, t.0, t.1, new);
    }
    derived.after(w, &touched);
    Ok(())
}

/// The derived data the original refreshes outside the owner primitive (module docs): the tally counts (chunk 1)
/// and the territory edge planes (chunk 3) with the rival-claims grids `+0x53C` (written by the same pass).
pub(crate) struct Derived {
    counts0: Counts,
    maps0: Vec<Vec<u8>>,
    grids0: Vec<Option<formats::save::objects::BitGrid>>,
    exact: Vec<bool>,
}

impl Derived {
    /// Snapshot before the edit (leaves the World as it was).
    pub(crate) fn before(w: &mut World) -> Derived {
        let file_counts = Counts::of(w);
        let e0 = w.game.economy.clone();
        sim::week::business_tally(w);
        let counts0 = Counts::of(w);
        w.game.economy = e0;
        debug_assert!(Counts::of(w) == file_counts);
        let (maps0, grids0) = crate::hq::territory_snapshot(w);
        sim::plan_overlay::territory_edges(w);
        let exact = (0..maps0.len()).map(|g| w.game.block_maps.maps.get(g) == maps0.get(g)).collect();
        crate::hq::territory_restore(w, &maps0, &grids0);
        Derived { counts0, maps0, grids0, exact }
    }

    /// After the edit: the tally difference added to the file's counts; the planes of `gangs` redone where exact.
    pub(crate) fn after(self, w: &mut World, gangs: &[usize]) {
        let file = Counts::of(w);
        let e0 = w.game.economy.clone();
        sim::week::business_tally(w);
        let counts1 = Counts::of(w);
        w.game.economy = e0;
        file.plus(&counts1, &self.counts0).put(w);
        sim::plan_overlay::territory_edges(w);
        let mut maps = self.maps0.clone();
        for &g in gangs {
            if self.exact.get(g) == Some(&true) {
                maps[g] = w.game.block_maps.maps[g].clone();
            }
        }
        crate::hq::territory_restore(w, &maps, &self.grids0);
    }
}

/// The tally fields of chunk 1 as numbers: per business record run / owned (u16 × 4 each), per illegal record the
/// same, the totals owned / run (i32 × 4).
#[derive(PartialEq, Eq)]
struct Counts {
    legal: Vec<[u16; 16]>,
    illegal: Vec<[u16; 16]>,
    totals: [i32; 16],
}

/// Run (gangs 0..7) then owned (gangs 0..7) counts of one record (run 82 z: eight gangs in memory).
fn u16s(a: &[u8; 16], b: &[u8; 16]) -> [u16; 16] {
    std::array::from_fn(|i| {
        let s = if i < 8 { a } else { b };
        let j = 2 * (i % 8);
        u16::from_le_bytes([s[j], s[j + 1]])
    })
}

fn table16(v: &[u16]) -> formats::save::objects::GangTable<16> {
    let mut o = formats::save::objects::GangTable::<16>::default();
    for (i, x) in v.iter().enumerate() {
        o[2 * i..2 * i + 2].copy_from_slice(&x.to_le_bytes());
    }
    o
}

impl Counts {
    fn of(w: &World) -> Counts {
        let e = &w.game.economy;
        let i32s = |b: &[u8; 32]| -> [i32; 8] { std::array::from_fn(|g| i32::from_le_bytes([b[4 * g], b[4 * g + 1], b[4 * g + 2], b[4 * g + 3]])) };
        let (o, r) = (i32s(&e.e_74), i32s(&e.e_84));
        Counts {
            legal: e.businesses.iter().map(|b| u16s(&b.b_70, &b.b_78)).collect(),
            illegal: e.illegal.iter().map(|b| u16s(&b.b_56, &b.b_5e)).collect(),
            totals: std::array::from_fn(|i| if i < 8 { o[i] } else { r[i - 8] }),
        }
    }

    /// `self + (a - b)`, wrapping as the game's counters.
    fn plus(&self, a: &Counts, b: &Counts) -> Counts {
        let add = |s: &[[u16; 16]], a: &[[u16; 16]], b: &[[u16; 16]]| -> Vec<[u16; 16]> {
            s.iter().zip(a).zip(b).map(|((s, a), b)| std::array::from_fn(|i| s[i].wrapping_add(a[i].wrapping_sub(b[i])))).collect()
        };
        Counts {
            legal: add(&self.legal, &a.legal, &b.legal),
            illegal: add(&self.illegal, &a.illegal, &b.illegal),
            totals: std::array::from_fn(|i| self.totals[i].wrapping_add(a.totals[i].wrapping_sub(b.totals[i]))),
        }
    }

    fn put(&self, w: &mut World) {
        let e = &mut w.game.economy;
        for (b, c) in e.businesses.iter_mut().zip(&self.legal) {
            b.b_70 = table16(&c[..8]);
            b.b_78 = table16(&c[8..]);
        }
        for (b, c) in e.illegal.iter_mut().zip(&self.illegal) {
            b.b_56 = table16(&c[..8]);
            b.b_5e = table16(&c[8..]);
        }
        let mut o = formats::save::objects::GangTable::<32>::default();
        let mut r = formats::save::objects::GangTable::<32>::default();
        for g in 0..8 {
            o[4 * g..4 * g + 4].copy_from_slice(&self.totals[g].to_le_bytes());
            r[4 * g..4 * g + 4].copy_from_slice(&self.totals[8 + g].to_le_bytes());
        }
        e.e_74 = o;
        e.e_84 = r;
    }
}

/// The next owner (`run` false, key **P**) or controller (Shift+P) the window gives the building at `at`: gang 0 ->
/// 1 -> 2 -> 3 -> nobody -> gang 0, after the present owner gang / controlling gang object (anything else -> gang 0).
pub fn next_owner(core: &editor_core::City, at: (u32, u32), run: bool) -> Option<usize> {
    let site = core.owner_site(at).ok()?;
    let now = if run { core.gang_of_ref(site.controller) } else { site.owner_gang };
    match now {
        None => Some(0),
        Some(3) => None,
        Some(g) => Some(g + 1),
    }
}

/// `--owner G:X,Y` / `--controller G:X,Y` (G = 0..=3, Fan 0..=7 in a city of more gangs, or `-` / `none` for nobody).
pub fn parse(opt: &str, s: &str) -> Result<(Option<usize>, (u32, u32)), String> {
    let bad = || format!("{opt} {s:?}: expected G:X,Y (gang 0..=3, 0..=7 in a Fan city of more gangs, or - for nobody; any tile of the building)");
    let (g, at) = s.split_once(':').ok_or_else(bad)?;
    let to = match g.trim() {
        "-" | "none" | "nobody" => None,
        g => Some(g.parse::<usize>().map_err(|_| bad())?),
    };
    let (x, y) = at.split_once(',').ok_or_else(bad)?;
    Ok((to, (x.trim().parse().map_err(|_| bad())?, y.trim().parse().map_err(|_| bad())?)))
}
