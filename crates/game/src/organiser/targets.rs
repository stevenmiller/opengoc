// SPDX-License-Identifier: GPL-3.0-or-later
//! The job card's target lists and their selectable grids (run 34 piece Q; docs/systems/ui.md "Job card map
//! picks").
//!
//! `Organiser_ctor` 0x5FC220 → `Organiser_init_dir` 0x5FC8F0 (every time the organiser window is made, and at a new
//! city / a load) → 0x5A9CE0 (the job card part at organiser `+0x2DAC` zeroed) → **`Org_build_target_lists`
//! 0x5AB500**. It fills 25 target lists, list n at organiser `+0x3314 + 8 n` (pointer, count): each is built in the
//! sorted pointer set `+0x2DAC + 0x560 / 0x564` (0x5AFFC0 adds an object once, ascending by address; 0 is not added)
//! and copied out; besides each list it marks the tiles the job card may pick in the working grid `+0x2E08`
//! (BitGrid_set of the tile, and for a building tile vt `+0x70` = 0x528660 adds the building's other tiles) and
//! copies that grid to the list's own grid (BitGrid_assign; the grids lie at `+0x2E48`.. in no regular order).
//!
//! A job card (0x5B1D70 per class) then hands the class's list to 0x5AB150: the class's grid becomes the selectable
//! grid `+0x2E08` (layer 1 of the map windows), and the per-tile target table `+0x33DC` (`+0x2DAC + 0x630`, one
//! pointer per tile) is cleared and filled: every target whose position (`+4` / `+6`) lies on a selectable tile is
//! that tile's entry (a later one overwrites), and 0x528C00 gives the building's other tiles (the tile set of vt
//! `+0x70`) the target when they have none. The select modes read it: a person prompt (mode 5) takes the person of
//! the pressed tile from it (0x5B7AD0).
//!
//! Lists (n, organiser offset, the classes of 0x5B1D70 that use it, what the builder takes):
//!
//! | n | `+0x3314 + 8n` | class | targets (tiles of the selectable grid) |
//! |--:|---------------:|-------|-----------------------------------------|
//! | 0 | `+0x3314` | Explore | per block, inner 3 × 3: kinds 1..9 that are their own anchor and unknown to the player (vt `+0x90`); controllers of the non-illegal ones (dead first pass: its result is not used) |
//! | 1 | `+0x331C` | Collect protection | per block, inner 3 × 3: anchors of kind 1..10 we protect (vt `+0x64`) and do not control (vt `+0x5C`), vt `+0x88` bit 3 clear |
//! | 0x16 | `+0x33C4` | Adjust protection | the same tiles as list 1 (no first pass) |
//! | 2 | `+0x3324` | Extort | anchors of kind 1..10 but 6, not ours, not protected, group (vt `+0x40`) 0 / 1 / 7 |
//! | 3 | `+0x332C` | Smash up / Torch / Bomb | not-ours buildings by group with the juror / squealer / `+0xA0` / rival tests, and the people on them |
//! | 4 | `+0x3334` | Buy premises | anchors not ours (or rival-controlled and unknown), group 0 / 1 / 7 / 9 / 2, near our territory (0x5B05E0) |
//! | 5 | `+0x333C` | Ambush | per block with an anchor in its inner 3 × 3: every building |
//! | 6 | `+0x3344` | Patrol | per block with one of our / protected buildings: every building; ours / protected controllers |
//! | 7 | `+0x334C` | Go to | every street tile on the network (`Pos_on_network` 0x609060); no targets |
//! | 8 | `+0x3354` | Run business | our anchors of kind 2..10 (an illegal one not of type 10) |
//! | 9 | `+0x335C` | Guard business | our anchors |
//! | 0xA | `+0x3364` | Assault | as list 3 with other tests, and the people on buildings |
//! | 0xB | `+0x336C` | Intimidate | not-ours businesses / charities, and witnesses / squealers / type 0x18 / 0x19 / 0x23 on them |
//! | 0xC | `+0x3374` | Donate | churches and orphanages (kind 7, type 1 / 2) |
//! | 0xD | `+0x337C` | Bribe | citizens who are witnesses / squealers / in a church, jurors / squealers of the actors, reporters |
//! | 0xE | `+0x3384` | (lawyer) Bribe | municipal kind 8 of subtype 0 / 1 / 7, and the police / judges on them |
//! | 0xF | `+0x338C` | Recruit (hoods 0x1D) | the recruiting places, rival HQ hoods, known unattached gangsters and pool hoods |
//! | 0x10 | `+0x3394` | Recruit (0x1A) | business types 0 / 0x43; no targets |
//! | 0x11 | `+0x339C` | Recruit (0x1B) | business type 0x46, municipal subtype 1; no targets |
//! | 0x12 | `+0x33A4` | Raid | anchors of group 0 / 1 / 7, not ours, not protected |
//! | 0x13 | `+0x33AC` | Kidnap | known hoods of other gangs standing on buildings |
//! | 0x14 | `+0x33B4` | Kill | as list 3 / 0xA with other tests |
//! | 0x15 | `+0x33BC` | (none found) | every building anchor; people of type 0x11 / 0x12 on any anchor tile |
//! | 0x17 | `+0x33CC` | Audit | our buildings; their 0x1C controllers |
//! | 0x18 | `+0x33D4` | Export | our kind-6 buildings with goods (`+0x64` / `+0x66` / `+0x68`) |
//!
//! At the end the builder marks our empty lots (group 2): their centre tiles in `+0x2EB8`, the others in `+0x2EC8`;
//! 0x5AF9B0 then makes the grids of the larger business sizes and takes out lone centres ([`Lots`], run 34 piece
//! W). Then 0x5AB220 sets the order verbs' states ([`TargetLists::verb_states`]) and Set up business's largest size
//! ([`Lots::max_size`]). Copies besides: list 0's grid also to `+0x2E58`, list 1's to `+0x2E78`, list 6's to
//! `+0x2F28`, list 0x15's to `+0x30E8`.
//!
//! The original's sets are sorted by object address, here by object id: on a loaded save the two orders are the same
//! (the loader allocates the objects in the save's order; Week 25.011: all 22 non-empty lists, 11 582 entries, in
//! the emulator's order, test `target_lists_week25_order`), so the target table picks the same one of two targets on
//! a tile. Objects made later in play may get heap addresses below older ones (freed memory reused), which object
//! ids do not follow; decided (run 50 f5): that order depends on the whole process's heap history (front end,
//! earlier games), so it has no fixed value to match, and the id order stands. The global 0x7C0088 that makes every
//! list-3 building a target is taken as 0.

use super::clipboard::{tile_ref, Ctx};
use super::law_card::building_vt70;
use formats::save::city::TileBody;
use formats::save::objects::BitGrid;
use sim::plans::{self, gbit, gset};
use sim::world::{ObjData, ObjId, World};
use std::collections::{BTreeSet, HashMap};

/// Number of target lists (`+0x3314 + 8 n`, n < 0x19).
pub const N_LISTS: usize = 25;

/// The target lists and grids of 0x5AB500.
#[derive(Debug, Clone)]
pub struct TargetLists {
    /// List n: the set's objects (ascending object id).
    pub lists: Vec<Vec<ObjId>>,
    /// List n's selectable grid (tiles).
    pub grids: Vec<BitGrid>,
    /// Unreserved Explore, Collect and Adjust grids for viewing or cancelling a block plan.
    /// The original shares the last two, but GO6 removes empty shops from Collect only.
    block_masks: [BitGrid; 3],
    /// Only Intimidate orders given during this visit took tiles from list 0xB. A loaded order
    /// may have been issued with different GU46 settings, or overlap another team's new order.
    pub(super) intimidate_tiles: HashMap<i32, BitGrid>,
    /// Our empty lots by the business sizes of Set up business (bizcard.rs).
    pub lots: Lots,
    /// The order verbs' states as 0x5AB220 stored them when the lists were built (organiser `+0x3118`): fixed for
    /// the visit, so a given order that takes tiles out of a grid (orders.rs `drop_given_tiles`) does not grey a verb.
    pub verbs: [[u8; 8]; 4],
}

/// Our empty lots (group 2, vt `+0x5C`) at the end of 0x5AB500 and in 0x5AF9B0, the job card part's grids
/// `+0x2EB8..+0x2EF8` (organiser offsets). Set up business's type panel makes one of them the selectable grid by the
/// business's size (0x5AAE30: 0 = an illegal business, 1 / 3 / 8 / 9 = the record's Size `+0x40`).
#[derive(Debug, Clone)]
pub struct Lots {
    /// `+0x2EB8`: the block centres (`x % 5 == 2 && y % 5 == 2`) with one of our buildings on a neighbour tile
    /// (0x5AF9B0 takes the others out by list 0x17's grid, the Audit list of our buildings).
    pub centre: BitGrid,
    /// `+0x2EC8`: the other lots (one tile each).
    pub single: BitGrid,
    /// `+0x2ED8`: three lots in a row on a side of a block's inner 3 × 3 (the middle one at `x % 5 == 2`, `y % 5` 1 / 3
    /// with its left / right neighbours, or `y % 5 == 2`, `x % 5` 1 / 3 with those above / below).
    pub three: BitGrid,
    /// `+0x2EE8`: the eight tiles around a block's centre when all four corners are in `three`.
    pub ring: BitGrid,
    /// `+0x2EF8`: the whole inner 3 × 3 when the ring is there and the centre is in `centre`.
    pub nine: BitGrid,
    /// 0x5AB220's `+0x3148` / `+0x314C` as stored when the lists were built ([`Self::max_size`]).
    pub sizes: (i32, bool),
}

impl Lots {
    /// 0x5AAE30: the grid of business size `size` (0 for an illegal business); `None` for the other sizes (the
    /// panel then makes every tile selectable, 0x5AAD00 → 0x411F60).
    pub fn of_size(&self, size: u8) -> Option<&BitGrid> {
        match size {
            0 => Some(&self.centre),
            1 => Some(&self.single),
            3 => Some(&self.three),
            8 => Some(&self.ring),
            9 => Some(&self.nine),
            _ => None,
        }
    }

    /// The end of 0x5AB500 (`centre` / `single` from our group-2 tiles) and 0x5AF9B0 (`three`, `ring`, `nine`, the
    /// lone centres out); `ours` = list 0x17's grid (organiser `+0x2F88`).
    fn build(mut centre: BitGrid, single: BitGrid, ours: &BitGrid) -> Lots {
        let (w, h) = (single.w as i32, single.h as i32);
        let mut three = BitGrid { data: vec![0; single.data.len()].into(), ..single.clone() };
        let (mut ring, mut nine) = (three.clone(), three.clone());
        for y in 0..h {
            for x in 0..w {
                if !gbit(&single, x, y) {
                    continue;
                }
                let (mx, my) = (x % 5, y % 5);
                if mx == 2 && (my == 1 || my == 3) && gbit(&single, x - 1, y) && gbit(&single, x + 1, y) {
                    for d in -1..=1 {
                        gset(&mut three, x + d, y);
                    }
                }
                if (mx == 1 || mx == 3) && my == 2 && gbit(&single, x, y - 1) && gbit(&single, x, y + 1) {
                    for d in -1..=1 {
                        gset(&mut three, x, y + d);
                    }
                }
            }
        }
        let mut y = 2;
        while y < h {
            let mut x = 2;
            while x < w {
                let corners = [(x - 1, y - 1), (x + 1, y - 1), (x - 1, y + 1), (x + 1, y + 1)];
                if corners.iter().all(|&(cx, cy)| gbit(&three, cx, cy)) {
                    for (dx, dy) in RING {
                        gset(&mut ring, x + dx, y + dy);
                    }
                    if gbit(&centre, x, y) {
                        for (dx, dy) in RING.into_iter().chain([(0, 0)]) {
                            gset(&mut nine, x + dx, y + dy);
                        }
                    }
                }
                // a centre lot with none of our buildings around (the eight neighbours in list 0x17's grid) is out
                if gbit(&centre, x, y) && !RING.iter().any(|&(dx, dy)| gbit(ours, x + dx, y + dy)) {
                    plans::gclear(&mut centre, x, y);
                }
                x += 5;
            }
            y += 5;
        }
        let mut l = Lots { centre, single, three, ring, nine, sizes: (0, false) };
        l.sizes = l.compute_max_size();
        l
    }

    /// 0x5AB220's business sizes: `+0x3148` = the largest of 1 / 3 / 8 / 9 whose grid has a tile (0 none), `+0x314C`
    /// = a centre lot exists (illegal businesses may be offered).
    pub fn max_size(&self) -> (i32, bool) {
        self.sizes
    }

    /// [`Self::max_size`]'s rule on the grids as they are now (stored once when the lists are built: a given order
    /// that takes a lot out, orders.rs `drop_given_tiles`, leaves the type panel as the visit began).
    pub fn compute_max_size(&self) -> (i32, bool) {
        let mut m = 0;
        for (g, v) in [(&self.single, 1), (&self.three, 3), (&self.ring, 8), (&self.nine, 9)] {
            if plans::gcount(g) != 0 {
                m = v;
            }
        }
        (m, plans::gcount(&self.centre) != 0)
    }

    /// Whether every lot grid is empty (0x5AB220: the Set up business verb disabled).
    pub fn none(&self) -> bool {
        [&self.single, &self.centre, &self.nine, &self.ring, &self.three].iter().all(|g| plans::gcount(g) == 0)
    }
}

/// The eight neighbours (0x5AF9B0's ring order does not matter).
const RING: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The list of a job card class (0x5B1D70: the pair handed to 0x5AB150) and, for Recruit, of its person type
/// (`+0x3169`, 0x5AB030: 0x1D the default, 0x1A, 0x1B). `None` for the classes without one (Set up business, Employ
/// police, the lawyer's other classes).
pub fn class_list(class: u8, recruit: u8) -> Option<usize> {
    Some(match class {
        1 => 4,
        3 => 8,
        4 => 1,
        5 => 0x16,
        6 => 0x18,
        7 => 0xC,
        8 => 9,
        9 => 6,
        10 => 0,
        0xB => match recruit {
            0x1A => 0x10,
            0x1B => 0x11,
            _ => 0xF,
        },
        0xC => 7,
        0xD => 0xD,
        0xE => 0xB,
        0xF => 2,
        0x10 => 0x12,
        0x11 => 0x13,
        0x12 | 0x14 | 0x15 => 3,
        0x13 => 0xA,
        0x16 => 0x14,
        0x17 => 5,
        0x18 => 0x17,
        0x19 => 0xE,
        _ => return None,
    })
}

/// Tile vt `+0x5C` (0x61FB40) for the player `player`: a building controlled by his gang (Set up business's fronts,
/// 0x69DAB0).
pub fn tile_ours(w: &World, player: usize, x: i32, y: i32) -> bool {
    let (tw, th) = tile_dims(w);
    (0..tw).contains(&x) && (0..th).contains(&y) && B::new(w, &Ctx::new(w, player)).ours(x, y)
}

/// The map tile size of the World (blocks × 5).
pub fn tile_dims(w: &World) -> (i32, i32) {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    let bh = if c.blocks_h > 0 { c.blocks_h as i32 } else { (c.blocks.len() as i32) / bw.max(1) };
    (bw * 5, bh * 5)
}

/// An empty tile grid of the map's size.
pub fn tile_grid(w: &World) -> BitGrid {
    let (tw, th) = tile_dims(w);
    plans::galloc(tw, th)
}

/// Schools and hospitals are municipal tiles, not charity people. Never use a
/// resident as a stand-in for a building that has no donation recipient.
pub(super) fn civic_donation(w: &World, x: i32, y: i32) -> bool {
    w.city_rules.civic_donations && tile_ref(w, x, y).is_some_and(|t| {
        matches!(&t.body, TileBody::Kind8 { b_44, .. } if w.city_rules.accepts_civic_donation(t.kind, *b_44))
    })
}

/// The set tiles of a grid (y outer, x inner).
pub fn cells(g: &BitGrid) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for y in 0..g.h as i32 {
        for x in 0..g.w as i32 {
            if gbit(g, x, y) {
                v.push((x, y));
            }
        }
    }
    v
}

/// 0x5AB150's target table: the selectable tile → its target (later targets overwrite, a building's other tiles
/// (vt `+0x70`'s set, 0x528C00) take the target when they have none).
pub fn target_table(w: &World, list: &[ObjId], grid: &BitGrid) -> HashMap<(i32, i32), ObjId> {
    let mut t = HashMap::new();
    for &o in list {
        let Some((x, y)) = obj_pos(w, o) else { continue };
        if !gbit(grid, x, y) {
            continue;
        }
        t.insert((x, y), o);
        // 0x528C00 on the tile at (x, y): kinds 3 / 5 / 9 by anchor, 6 / 8 / 10 by kind, 7 when nine tiles
        for c in building_vt70(w, x, y) {
            t.entry(c).or_insert(o);
        }
    }
    t
}

/// An object's `+4` / `+6` (its tile position); `None` for objects without one. A gang (type 0x1E, a business
/// controller) is a civilian-derived actor (`Actor_ctor` -> `TileSub_ctor`, the World's `ObjData::Gang` with its
/// civilian base), so its saved `+4` / `+6` are read as the original's 0x5AB150 reads them (run 50 f).
pub fn obj_pos(w: &World, o: ObjId) -> Option<(i32, i32)> {
    if w.is_removed(o) {
        return None;
    }
    w.obj(o).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)))
}

/// Inverse switches in 0x5B9C00 and 0x5BA630. Only the selectable grids change, not the verb states or lists.
#[derive(Clone, Copy)]
pub(super) enum TileChange {
    Reserve,
    Release,
}

impl TileChange {
    fn apply(self, grid: &mut BitGrid, sel: &BitGrid) {
        if (grid.w, grid.h) != (sel.w, sel.h) {
            return;
        }
        for (b, &mask) in grid.data.iter_mut().zip(sel.data.iter()) {
            match self {
                Self::Reserve => *b &= !mask, // 0x412480
                Self::Release => *b |= mask, // 0x412420
            }
        }
    }
}

impl TargetLists {
    pub(super) fn plan_layer(&self, list: usize) -> Option<&BitGrid> {
        match list {
            0 | 1 => Some(&self.block_masks[list]),
            0x16 => Some(&self.block_masks[2]),
            _ => self.grids.get(list),
        }
    }

    pub(super) fn change_tiles(&mut self, class: u8, sel: &BitGrid, change: TileChange) {
        match class {
            1 | 4 | 5 | 6 | 8 | 10 | 14 | 15 => {
                if let Some(n) = class_list(class, 0) {
                    change.apply(&mut self.grids[n], sel);
                    if class == 14 && matches!(change, TileChange::Release) {
                        for held in self.intimidate_tiles.values() {
                            TileChange::Reserve.apply(&mut self.grids[n], held);
                        }
                    }
                }
            }
            2 => self.change_lots(sel, change),
            _ => {}
        }
    }

    /// Set up business (0x5BA1E0 / 0x5BA740): split off a selected block centre and rebuild the
    /// larger sizes (0x5AF9B0). The largest size stays as stored for the visit.
    fn change_lots(&mut self, sel: &BitGrid, change: TileChange) {
        let Some((x, y)) = plans::gcentre(sel) else { return };
        let (mut centre, mut single) = (self.lots.centre.clone(), self.lots.single.clone());
        let mut rest = sel.clone();
        if x % 5 == 2 && y % 5 == 2 && gbit(sel, x, y) {
            match change {
                TileChange::Reserve => plans::gclear(&mut centre, x, y),
                TileChange::Release => gset(&mut centre, x, y),
            }
            plans::gclear(&mut rest, x, y);
        }
        change.apply(&mut single, &rest);
        let sizes = self.lots.sizes;
        self.lots = Lots { sizes, ..Lots::build(centre, single, &self.grids[0x17]) };
    }
}

/// The builder's state: the World's tile virtuals (the clipboard's [`Ctx`]), the working grid `+0x2E08` and the
/// sorted set.
struct B<'a> {
    c: &'a Ctx<'a>,
    w: &'a World,
    tw: i32,
    th: i32,
    g: BitGrid,
    set: BTreeSet<ObjId>,
    /// Game `+0x505`.
    me: u8,
    /// Game `+0x210`, the player's gang object.
    gang: Option<ObjId>,
    /// Run 80 b: the tile tests the lists ask again and again, worked out once for every tile before the lists
    /// ([`Tiles`]; [`TargetLists::build`] only: the World does not change while it runs, so a kept answer is the one
    /// the test gives).
    tab: Option<&'a Tiles>,
}

/// Per tile (`y * tw + x`), the answers of the [`B`] tile tests ([`UNSET`]: not worked out, asked again), at the
/// indices [`M_KIND`] .. [`M_RIVAL_OWNED`]; the controller (vt `+0xA8`; `None`: not worked out); the building's other
/// tiles (vt `+0x70`, [`building_vt70`]) of the kind 1..10 tiles; and the tiles of kind 1..10 (vt `+0x20`, or the
/// tile's own kind byte), y outer, x inner. Worked out in bands of rows on several threads ([`Tiles::new`]).
struct Tiles {
    tests: Vec<[u16; 8]>,
    ctrl: Vec<Option<Option<ObjId>>>,
    vt70: Vec<Option<Vec<(i32, i32)>>>,
    buildings: Vec<(i32, i32)>,
}

const M_KIND: usize = 0;
const M_ANCHOR: usize = 1;
const M_KNOWN: usize = 2;
const M_OURS: usize = 3;
const M_PROTECTED: usize = 4;
const M_GROUP: usize = 5;
const M_RIVAL_CTRL: usize = 6;
const M_RIVAL_OWNED: usize = 7;
const UNSET: u16 = u16::MAX;

impl Tiles {
    /// Every tile's answers for the player `player`: kind and anchor of every tile; known, group, the controller,
    /// ours / protected / rival tests and vt `+0x70` of the tiles of kind 1..10 (the others: [`UNSET`], worked out
    /// when asked).
    fn new(w: &World, c: &Ctx, threads: usize) -> Tiles {
        let (tw, th) = tile_dims(w);
        let n = (tw.max(0) * th.max(0)) as usize;
        let mut t = Tiles { tests: vec![[UNSET; 8]; n], ctrl: vec![None; n], vt70: vec![None; n], buildings: Vec::new() };
        if n == 0 {
            return t;
        }
        let tw_u = tw as usize;
        let band = (th as usize).div_ceil(threads.max(1)) * tw_u;
        let job = |i0: usize, tests: &mut [[u16; 8]], ctrl: &mut [Option<Option<ObjId>>], vt70: &mut [Option<Vec<(i32, i32)>>]| {
            let b = B::new(w, c);
            for (j, ((m, c), v)) in tests.iter_mut().zip(ctrl.iter_mut()).zip(vt70.iter_mut()).enumerate() {
                let i = i0 + j;
                let (x, y) = ((i % tw_u) as i32, (i / tw_u) as i32);
                let kind = b.kind(x, y);
                m[M_KIND] = u16::from(kind);
                m[M_ANCHOR] = u16::from(b.anchor(x, y));
                if (1..=10).contains(&kind) || b.building(x, y) {
                    m[M_KNOWN] = u16::from(b.known(x, y));
                    m[M_GROUP] = u16::from(b.group(x, y));
                    m[M_OURS] = u16::from(b.ours(x, y));
                    m[M_PROTECTED] = u16::from(b.protected(x, y));
                    m[M_RIVAL_CTRL] = u16::from(b.rival_ctrl(x, y));
                    m[M_RIVAL_OWNED] = u16::from(b.rival_owned(x, y));
                    *c = Some(b.controller(x, y));
                    if (1..=10).contains(&kind) {
                        *v = Some(building_vt70(w, x, y));
                    }
                }
            }
        };
        if threads <= 1 {
            job(0, &mut t.tests, &mut t.ctrl, &mut t.vt70);
        } else {
            std::thread::scope(|sc| {
                for (k, ((m, c), v)) in t.tests.chunks_mut(band).zip(t.ctrl.chunks_mut(band)).zip(t.vt70.chunks_mut(band)).enumerate() {
                    let job = &job;
                    sc.spawn(move || job(k * band, m, c, v));
                }
            });
        }
        t.buildings = (0..n).filter(|&i| t.ctrl[i].is_some()).map(|i| ((i % tw_u) as i32, (i / tw_u) as i32)).collect();
        t
    }
}

impl<'a> B<'a> {
    /// On the tile virtuals `c` (run 80 b: one [`Ctx`], with its map, for every thread of a build).
    fn new(w: &'a World, c: &'a Ctx<'a>) -> B<'a> {
        let (tw, th) = tile_dims(w);
        let me = c.me;
        let gang = c.gang;
        B { c, w, tw, th, g: plans::galloc(tw, th), set: BTreeSet::new(), me, gang, tab: None }
    }

    /// The index of tile (x, y) in the kept answers (none outside the map or without them).
    #[inline]
    fn at(&self, x: i32, y: i32) -> Option<(&'a Tiles, usize)> {
        let t = self.tab?;
        (x >= 0 && y >= 0 && x < self.tw && y < self.th).then(|| (t, (y * self.tw + x) as usize))
    }

    /// Test `t` of tile (x, y): the kept answer, else `f()`.
    #[inline]
    fn memo_u8(&self, t: usize, x: i32, y: i32, f: impl FnOnce() -> u8) -> u8 {
        match self.at(x, y).map(|(tab, i)| tab.tests[i][t]) {
            Some(v) if v != UNSET => v as u8,
            _ => f(),
        }
    }

    #[inline]
    fn memo_bool(&self, t: usize, x: i32, y: i32, f: impl FnOnce() -> bool) -> bool {
        self.memo_u8(t, x, y, || u8::from(f())) != 0
    }

    /// Vt `+0xA8` (the controller; [`Ctx::controller`]).
    fn controller(&self, x: i32, y: i32) -> Option<ObjId> {
        match self.at(x, y).and_then(|(tab, i)| tab.ctrl[i]) {
            Some(v) => v,
            None => self.c.controller(x, y),
        }
    }

    /// The set as a list and the working grid as the list's grid (BitGrid_assign), both emptied for the next list
    /// (0x5AFE30 / BitGrid_clear).
    fn take(&mut self) -> (Vec<ObjId>, BitGrid) {
        let list = std::mem::take(&mut self.set).into_iter().collect();
        let grid = std::mem::replace(&mut self.g, plans::galloc(self.tw, self.th));
        (list, grid)
    }

    fn add(&mut self, o: Option<ObjId>) {
        if let Some(o) = o.filter(|&o| !self.w.is_removed(o)) {
            self.set.insert(o);
        }
    }

    /// The tile's own kind byte `+7`.
    fn own_kind(&self, x: i32, y: i32) -> u8 {
        tile_ref(self.w, x, y).map_or(0, |t| t.kind)
    }

    /// Vt `+0x20`: the kind (a linked part of a kind-3 / 9 building answers its anchor's, 0x6B79A0).
    fn kind(&self, x: i32, y: i32) -> u8 {
        self.memo_u8(M_KIND, x, y, || {
            let (fx, fy) = self.c.fwd(x, y);
            tile_ref(self.w, fx, fy).map_or(0, |t| t.kind)
        })
    }

    /// `Tile_anchor` 0x5C4610(x, y) gives (x, y) back.
    fn anchor(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.tw || y >= self.th {
            return false;
        }
        self.memo_bool(M_ANCHOR, x, y, || self.anchor_now(x, y))
    }

    fn anchor_now(&self, x: i32, y: i32) -> bool {
        let bw = self.w.game.city.blocks_w as i32;
        let bi = ((y / 5) * bw + x / 5) as usize;
        let k = ((y % 5) * 5 + x % 5) as usize;
        bi < self.w.game.city.blocks.len() && sim::building_remove::is_anchor(self.w, &self.c.map, bi, k)
    }

    /// Vt `+0x90`(game `+0x505`): the player knows the building (`Tile_gang_knows` 0x5256A0).
    fn known(&self, x: i32, y: i32) -> bool {
        self.memo_bool(M_KNOWN, x, y, || self.c.tile_known(x, y, self.me))
    }

    fn building(&self, x: i32, y: i32) -> bool {
        (1..=10).contains(&self.own_kind(x, y))
    }

    /// The type byte `+0x0A` of an object.
    fn ty(&self, o: ObjId) -> u8 {
        self.c.ty(o)
    }

    /// A hood's gang `+0x74`.
    fn pgang(&self, o: ObjId) -> Option<ObjId> {
        self.w.obj(o).link("+0x74").and_then(|r| r.obj())
    }

    /// `HoodBase_marked_for_gang` 0x461600(game `+0x505`): `+0x84` bit 8 + g.
    fn pknown(&self, o: ObjId) -> bool {
        if self.me < 4 {
            (self.c.f84(o) >> (8 + u32::from(self.me))) & 1 != 0
        } else {
            // a Fan gang 4..7 (run 82 ac)
            sim::gang_bits::hood_knows(self.c.w, o, usize::from(self.me))
        }
    }

    /// Vt `+0x5C` 0x61FB40: kind byte 1..10 and the controller (vt `+0xA8`) is a 0x1C / 0x1D / 0x1F whose gang `+0x74`
    /// is the player's, or the player's gang itself (0x1E).
    fn ours(&self, x: i32, y: i32) -> bool {
        self.memo_bool(M_OURS, x, y, || self.ours_now(x, y))
    }

    fn ours_now(&self, x: i32, y: i32) -> bool {
        if !self.building(x, y) {
            return false;
        }
        let Some(c) = self.controller(x, y) else { return false };
        match self.ty(c) {
            0x1C | 0x1D | 0x1F => self.gang.is_some() && self.pgang(c) == self.gang,
            0x1E => Some(c) == self.gang,
            _ => false,
        }
    }

    /// Vt `+0x50` 0x61FAD0: the controller is a 0x1C / 0x1D / 0x1F of another gang or another gang (0x1E).
    fn rival_ctrl(&self, x: i32, y: i32) -> bool {
        self.memo_bool(M_RIVAL_CTRL, x, y, || self.rival_ctrl_now(x, y))
    }

    fn rival_ctrl_now(&self, x: i32, y: i32) -> bool {
        if !self.building(x, y) {
            return false;
        }
        let Some(c) = self.controller(x, y) else { return false };
        match self.ty(c) {
            0x1C | 0x1D | 0x1F => self.pgang(c) != self.gang,
            0x1E => Some(c) != self.gang,
            _ => false,
        }
    }

    /// Vt `+0x64` 0x61FBB0: the owner (vt `+0xB0`) is the player's gang.
    fn protected(&self, x: i32, y: i32) -> bool {
        self.memo_bool(M_PROTECTED, x, y, || self.building(x, y) && self.gang.is_some() && self.c.owner(x, y) == self.gang)
    }

    /// Vt `+0x54` 0x61FCE0: an owner whose gang index `+0xF8` is not game `+0x505`.
    fn rival_owned(&self, x: i32, y: i32) -> bool {
        self.memo_bool(M_RIVAL_OWNED, x, y, || self.rival_owned_now(x, y))
    }

    fn rival_owned_now(&self, x: i32, y: i32) -> bool {
        if !self.building(x, y) {
            return false;
        }
        match self.c.owner(x, y).map(|o| &self.w.obj(o).data) {
            Some(ObjData::Gang(g)) => g.gang_index != self.me,
            Some(_) => true,
            None => false,
        }
    }

    fn group(&self, x: i32, y: i32) -> u8 {
        self.memo_u8(M_GROUP, x, y, || self.c.group(x, y))
    }

    fn body(&self, x: i32, y: i32) -> Option<&'a TileBody> {
        let (fx, fy) = self.c.fwd(x, y);
        tile_ref(self.w, fx, fy).map(|t| &t.body)
    }

    /// Vt `+0x88` (`BuildingTile_flags` 0x5275A0: `+0x38` bits 3..13).
    fn flags88(&self, x: i32, y: i32) -> u16 {
        let (fx, fy) = self.c.fwd(x, y);
        sim::buildings::flags_at(self.w, fx as i16, fy as i16).unwrap_or(0)
    }

    /// Vt `+0xA0`(game `+0x505`) 0x527920: nibble g of `+0x40` bits 8..23 (g < 4, else 0).
    fn nib_a0(&self, x: i32, y: i32) -> u8 {
        if self.me >= 4 {
            return 0;
        }
        let (fx, fy) = self.c.fwd(x, y);
        sim::buildings::building_at(self.w, fx as i16, fy as i16).map_or(0, |b| ((b.bits_40_hi >> (4 * u16::from(self.me))) & 0xF) as u8)
    }

    /// Vt `+0x12C` (`LegalBusiness_type` 0x626CF0, kinds 3 / 5 / 9): the business record `+0x44`.
    fn btype(&self, x: i32, y: i32) -> u8 {
        match self.body(x, y) {
            Some(TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. }) => k3.b_44,
            _ => 0,
        }
    }

    /// `Charity_type` 0x55EBD0: kind-7 `+0x44`.
    fn charity(&self, x: i32, y: i32) -> u32 {
        match self.body(x, y) {
            Some(TileBody::Kind7 { v_44, .. }) => v_44[0],
            _ => 0,
        }
    }

    /// `Kind8_subtype` 0x6FD860: kind-8 `+0x44`.
    fn sub8(&self, x: i32, y: i32) -> u8 {
        match self.body(x, y) {
            Some(TileBody::Kind8 { b_44, .. }) => *b_44,
            _ => 0,
        }
    }

    /// Kind 2 `+0x54`.
    fn b54(&self, x: i32, y: i32) -> u8 {
        match self.body(x, y) {
            Some(TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }) => k2.b_54,
            _ => 0,
        }
    }

    /// Kind 6 `+0x64` / `+0x66` / `+0x68` (0x52CB30 / 0x52CCC0 / 0x52CE40 give `(v + 99) / 100`).
    fn goods(&self, x: i32, y: i32) -> [u16; 3] {
        match self.body(x, y) {
            Some(TileBody::Kind6 { w_64, .. }) => *w_64,
            _ => [0; 3],
        }
    }

    /// BitGrid_set of the tile (its own `+4` / `+5`) and, for kinds 1..10 (vt `+0x20`), vt `+0x70` = 0x528660 on the
    /// working grid (the building's other tiles).
    fn mark(&mut self, x: i32, y: i32) {
        gset(&mut self.g, x, y);
        if !(1..=10).contains(&self.kind(x, y)) {
            return;
        }
        match self.at(x, y).and_then(|(tab, i)| tab.vt70[i].as_ref()) {
            Some(v) => {
                for &(tx, ty) in v {
                    gset(&mut self.g, tx, ty);
                }
            }
            None => {
                for (tx, ty) in building_vt70(self.w, x, y) {
                    gset(&mut self.g, tx, ty);
                }
            }
        }
    }

    /// Lists 1 (Collect) and 0x16 (Adjust). Only Collect skips empty shops with GO6.
    fn protection(&mut self, skip_empty: bool) {
        for (x0, y0) in self.blocks() {
            for (x, y) in Self::inner(x0, y0) {
                if !(1..=10).contains(&self.kind(x, y)) || !self.anchor(x, y)
                    || !self.protected(x, y) || self.ours(x, y) || self.flags88(x, y) & 8 != 0
                {
                    continue;
                }
                if skip_empty && sim::buildings::building_at(self.w, x as i16, y as i16).is_some_and(|b| b.bits_28 & 0x10 != 0) {
                    continue;
                }
                self.mark(x, y);
                self.add(self.controller(x, y));
            }
        }
    }

    /// The entities on the tile, head first (`Tile_first_object` 0x61EF40 / `Tile_next_object` 0x61EF60).
    fn people(&self, x: i32, y: i32) -> Vec<ObjId> {
        self.w.tile_people.at(x as i16, y as i16).iter().copied().filter(|&o| !self.w.is_removed(o)).collect()
    }

    /// A hood of another gang that the player knows (the 0x1A..0x1F case of the person switches).
    fn rival_hood(&self, p: ObjId) -> bool {
        self.pknown(p) && self.c.f84(p) & 0x1F != u32::from(self.me) && self.pgang(p) != self.gang
    }

    /// The inner 3 × 3 tiles of the block whose inner corner is (x0, y0), x outer, y inner.
    fn inner(x0: i32, y0: i32) -> impl Iterator<Item = (i32, i32)> {
        (x0..x0 + 3).flat_map(move |x| (y0..y0 + 3).map(move |y| (x, y)))
    }

    /// The blocks' inner corners (y outer from 1 by 5, x inner from 1 by 5).
    fn blocks(&self) -> Vec<(i32, i32)> {
        let mut v = Vec::new();
        let mut y = 1;
        while y < self.th {
            let mut x = 1;
            while x < self.tw {
                v.push((x, y));
                x += 5;
            }
            y += 5;
        }
        v
    }

    /// Every tile, y outer, x inner.
    fn all(&self) -> Vec<(i32, i32)> {
        (0..self.th).flat_map(|y| (0..self.tw).map(move |x| (x, y))).collect()
    }
}

impl TargetLists {
    /// 0x5AB220 (after 0x5AB500 in 0x5A9CE0): the states of the order verbs, organiser `+0x3118 + 8 · category`
    /// (reports.rs `VERB_KINDS` order): 2 (disabled) when the verb's list has neither a selectable tile nor an entry,
    /// else 0. Buy premises list 4, Set up business every lot grid empty ([`Lots::none`]), Run business list 8,
    /// Collect protection list 1, Adjust protection list 0x16, Export list 0x18 (grid only), Donate 0; Guard list 9,
    /// Patrol list 6, Explore list 0, Recruit / Go to 0; Bribe list 0xD, the second verb (Intimidate) **list 2**
    /// (Extort's), the third and fourth 0, the fifth (Kidnap) 2 in a network game; the violent crimes 0.
    pub fn verb_states(&self) -> [[u8; 8]; 4] {
        self.verbs
    }

    /// 0x5AB220's rule on the lists and grids as they are now (see [`Self::verb_states`]).
    pub fn compute_verb_states(&self) -> [[u8; 8]; 4] {
        let off = |n: usize| -> u8 { if plans::gcount(&self.grids[n]) == 0 && self.lists[n].is_empty() { 2 } else { 0 } };
        let mut v = [[0u8; 8]; 4];
        v[0][0] = off(4);
        v[0][1] = if self.lots.none() { 2 } else { 0 };
        v[0][2] = off(8);
        v[0][3] = off(1);
        v[0][4] = off(0x16);
        v[0][5] = if plans::gcount(&self.grids[0x18]) == 0 { 2 } else { 0 };
        v[1][0] = off(9);
        v[1][1] = off(6);
        v[1][2] = off(0);
        v[2][0] = off(0xD);
        v[2][1] = off(2);
        v
    }

    /// 0x5AB500 for the player `player` (gang slot) on the World. Run 80 b: the tile tests first, for every tile
    /// at once ([`Tiles`], in bands of rows on several threads), then the lists in four parts on their own threads
    /// (each list is independent: its own set and grid; the parts read the World and the tests only); the same
    /// lists as one after another.
    pub fn build(w: &World, player: usize) -> TargetLists {
        TargetLists::build_with(w, player, true)
    }

    /// [`TargetLists::build`], with BUGS.md GL11 (gameplay improvement, `gl11` = [`sim::week::WeekOptions::bribe_detective`])
    /// the lawyer's Bribe Officials list 0xE also holds every detective who works on a case of the player's gang
    /// ([`sim::tick::lawyer_orders::gang_case_detectives`]). The original's list is the same without the switch.
    /// The detective stays in the station; the order takes the lawyer to his home tile (`Order_bribe_step` 0x75F940),
    /// so no tile of the list's grid is added for him.
    pub fn build_for(w: &World, player: usize, gl11: bool) -> TargetLists {
        let mut t = TargetLists::build(w, player);
        if crate::fixes::global().has("GU46") {
            t.include_closed_squealers(w, player);
        }
        if gl11 {
            let list = &mut t.lists[0xE];
            list.extend(sim::tick::lawyer_orders::gang_case_detectives(w, player).into_iter().map(|(d, _)| d));
            list.sort();
            list.dedup();
        }
        t
    }

    /// GU46: the lieutenant's Bribe list still has the shopkeeper after the business closes.
    /// Offer that person on the other three cards without reopening the shop or changing its group.
    fn include_closed_squealers(&mut self, w: &World, player: usize) {
        let c = Ctx::new(w, player);
        for i in 0..self.lists[0xD].len() {
            let id = self.lists[0xD][i];
            if c.ty(id) != 0xF || !c.squealer(id) || w.obj(id).data.life_state() != Some(0) {
                continue;
            }
            let Some((x, y)) = obj_pos(w, id) else { continue };
            if !tile_ref(w, x, y).is_some_and(|t| t.kind == 3 && t.a == -1)
                || c.group(x, y) != 2 || c.controller(x, y) != Some(id)
            {
                continue;
            }
            let tiles = building_vt70(w, x, y);
            for n in [0xA, 0xB, 0x14] {
                if let Err(at) = self.lists[n].binary_search(&id) {
                    self.lists[n].insert(at, id);
                }
                gset(&mut self.grids[n], x, y);
                for &(tx, ty) in &tiles {
                    gset(&mut self.grids[n], tx, ty);
                }
            }
        }
    }

    /// [`TargetLists::build`], or with `fast` false the plain way the run 80 b speed-up is checked against (test
    /// `fast_build_is_the_plain_build`): every tile test worked out when asked, every list's loop over every tile,
    /// the lists one after another on this thread.
    fn build_with(w: &World, player: usize, fast: bool) -> TargetLists {
        let threads = if fast { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) } else { 1 };
        let c = &Ctx::new(w, player);
        // the tile tests: more than four threads gain nothing (measured)
        let tab = fast.then(|| Tiles::new(w, c, threads.min(4)));
        let tab = tab.as_ref();
        let parts: Vec<Part> = if threads < 2 {
            (0..PARTS).map(|i| TargetLists::build_part(w, c, tab, i)).collect()
        } else {
            std::thread::scope(|sc| {
                let others: Vec<_> = (1..PARTS).map(|i| sc.spawn(move || TargetLists::build_part(w, c, tab, i))).collect();
                let mut v = vec![TargetLists::build_part(w, c, tab, 0)];
                v.extend(others.into_iter().map(|h| h.join().expect("a target list part")));
                v
            })
        };
        let mut lists = vec![Vec::new(); N_LISTS];
        let mut grids = vec![tile_grid(w); N_LISTS];
        let mut lots = None;
        for part in parts {
            for (n, l, g) in part.lists {
                lists[n] = l;
                grids[n] = g;
            }
            lots = lots.or(part.lots);
        }
        let (centre, other) = lots.unwrap_or_else(|| (tile_grid(w), tile_grid(w)));
        let lots = Lots::build(centre, other, &grids[0x17]);
        let block_masks = [grids[0].clone(), grids[1].clone(), grids[0x16].clone()];
        let mut t = TargetLists { lists, grids, block_masks, intimidate_tiles: HashMap::new(), lots, verbs: [[0; 8]; 4] };
        t.verbs = t.compute_verb_states();
        t
    }

    /// The lists of part `part` ([`PART_OF`]; with the lot grids for the part of list 0x17).
    fn build_part<'a>(w: &'a World, c: &'a Ctx<'a>, tab: Option<&'a Tiles>, part: usize) -> Part {
        let mut b = B::new(w, c);
        b.tab = tab;
        // Run 80 b: the tiles of kind 1..10 (vt `+0x20`, or the tile's own kind byte), y outer, x inner: the lists
        // whose tile loop rejects every other tile at its first test (before any other effect) walk only these (the
        // plain way: every tile).
        let every = if tab.is_none() { b.all() } else { Vec::new() };
        let bt = tab.map_or(every.as_slice(), |t| t.buildings.as_slice());
        let want = |n: usize| PART_OF[n] == part;
        let mut done = Part { lists: Vec::new(), lots: None };
        let mut put = |b: &mut B, n: usize| {
            let (l, g) = b.take();
            done.lists.push((n, l, g));
        };
        // n = 0, Explore: per block's inner tiles, unknown anchors of kind 1..9
        if want(0) {
            for (x0, y0) in b.blocks() {
                for (x, y) in B::inner(x0, y0) {
                    let k = b.kind(x, y);
                    if (1..10).contains(&k) && b.anchor(x, y) && !b.known(x, y) {
                        b.mark(x, y);
                        if b.kind(x, y) != 2 || b.known(x, y) {
                            let c = b.controller(x, y);
                            b.add(c);
                        }
                    }
                }
            }
            put(&mut b, 0);
        }

        if want(1) {
            b.protection(crate::fixes::global().has("GO6"));
            put(&mut b, 1);
        }
        if want(0x16) {
            b.protection(false);
            put(&mut b, 0x16);
        }

        // n = 2, Extort
        if want(2) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if (1..=10).contains(&k) && !b.ours(x, y) && !b.protected(x, y) && b.anchor(x, y) && matches!(b.group(x, y), 0 | 7 | 1) && k != 6 {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 2);
        }

        // n = 3, Smash up / Torch / Bomb
        if want(3) {
            for &(x, y) in bt {
                if !(1..=10).contains(&b.kind(x, y)) || b.ours(x, y) {
                    continue;
                }
                let g = b.group(x, y);
                let municipal = g == 6 && matches!(b.sub8(x, y), 0 | 7 | 1 | 3);
                if (matches!(g, 0 | 1 | 7 | 9) || municipal) && b.anchor(x, y) {
                    let c = b.controller(x, y);
                    let mut u = false;
                    if matches!(g, 0 | 1 | 7) {
                        if let Some(c) = c {
                            u = b.c.juror(c) || b.c.squealer(c) || b.nib_a0(x, y) == 2;
                        }
                        if b.known(x, y) {
                            u |= b.rival_ctrl(x, y) || b.rival_owned(x, y);
                        }
                    } else if g == 9 {
                        u = b.known(x, y);
                    } else {
                        u = true;
                    }
                    if u {
                        b.mark(x, y);
                        b.add(c);
                    }
                }
                for p in b.people(x, y) {
                    let t = b.ty(p);
                    if t <= 0xE {
                        continue;
                    }
                    let take = match t {
                        0x13..=0x16 | 0x20..=0x22 => true,
                        0x1A..=0x1F => b.c.f84(p) & 0x1F != u32::from(b.me) && b.pgang(p) != b.gang && b.pknown(p) && b.known(x, y),
                        _ => false,
                    };
                    if take {
                        b.add(Some(p));
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                    }
                }
            }
            put(&mut b, 3);
        }

        // n = 4, Buy premises
        if want(4) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if (1..=10).contains(&k)
                    && (!b.ours(x, y) || (b.rival_ctrl(x, y) && !b.known(x, y)))
                    && b.anchor(x, y)
                    && matches!(b.group(x, y), 0 | 1 | 7 | 9 | 2)
                    && near_territory(w, b.gang, x, y)
                {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 4);
        }

        // n = 5, Ambush: blocks with an anchor building in their inner tiles
        if want(5) {
            for (x0, y0) in b.blocks() {
                if !B::inner(x0, y0).any(|(x, y)| b.anchor(x, y) && (1..=10).contains(&b.kind(x, y))) {
                    continue;
                }
                for (x, y) in B::inner(x0, y0) {
                    let k = b.kind(x, y);
                    if (1..=10).contains(&k) {
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                        if k != 2 || b.known(x, y) {
                            let c = b.controller(x, y);
                            b.add(c);
                        }
                    }
                }
            }
            put(&mut b, 5);
        }

        // n = 6, Patrol: blocks with one of our / protected anchors
        if want(6) {
            let ours_or_prot = |b: &B, x: i32, y: i32| b.ours(x, y) || b.protected(x, y);
            for (x0, y0) in b.blocks() {
                if !B::inner(x0, y0).any(|(x, y)| b.anchor(x, y) && (1..=10).contains(&b.kind(x, y)) && ours_or_prot(&b, x, y)) {
                    continue;
                }
                for (x, y) in B::inner(x0, y0) {
                    let k = b.kind(x, y);
                    if (1..=10).contains(&k) {
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                        if ours_or_prot(&b, x, y) && (k != 2 || b.known(x, y)) {
                            let c = b.controller(x, y);
                            b.add(c);
                        }
                    }
                }
            }
            put(&mut b, 6);
        }

        // n = 7, Go to: the street network
        if want(7) {
            for (x, y) in b.all() {
                if sim::path::on_network(&b.c.map, x as i16, y as i16) {
                    b.mark(x, y);
                }
            }
            put(&mut b, 7);
        }

        // n = 8, Run business
        if want(8) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if (2..=10).contains(&k) && b.anchor(x, y) && b.ours(x, y) && (k != 2 || b.b54(x, y) != 10) {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 8);
        }

        // n = 9, Guard business
        if want(9) {
            for &(x, y) in bt {
                if b.anchor(x, y) && (1..=10).contains(&b.kind(x, y)) && b.ours(x, y) {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 9);
        }

        // n = 0xA, Assault
        if want(0xA) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if !(1..=10).contains(&k) {
                    continue;
                }
                let g = b.group(x, y);
                if !b.ours(x, y) && (matches!(g, 0 | 1 | 7) || (g == 6 && matches!(b.sub8(x, y), 0 | 7 | 3))) {
                    let c = b.controller(x, y);
                    let mut u = false;
                    if matches!(g, 0 | 1 | 7) {
                        if let Some(c) = c {
                            u = b.c.juror(c) || b.c.squealer(c) || b.nib_a0(x, y) != 0 || (g == 1 && k == 3 && b.btype(x, y) == 0x8B);
                        }
                        if b.known(x, y) {
                            u |= b.rival_ctrl(x, y) || b.rival_owned(x, y);
                        }
                    } else {
                        u = true;
                    }
                    if u {
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                        b.add(c);
                    }
                }
                b.people_attack(x, y);
            }
            put(&mut b, 0xA);
        }

        // n = 0xB, Intimidate
        if want(0xB) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if !(1..=10).contains(&k) {
                    continue;
                }
                let g = b.group(x, y);
                if !b.ours(x, y) && (matches!(g, 0 | 1 | 7) || (g == 5 && b.charity(x, y) != 2)) {
                    let c = b.controller(x, y);
                    let u = if matches!(g, 0 | 1 | 7) {
                        c.is_some_and(|c| {
                            b.c.juror(c) || b.c.squealer(c) || b.nib_a0(x, y) != 0 || b.ty(c) == 0x23 || (g == 1 && k == 3 && b.btype(x, y) == 0x8B)
                        })
                    } else {
                        true
                    };
                    if u {
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                        b.add(c);
                    }
                }
                for p in b.people(x, y) {
                    let take = match b.ty(p) {
                        0x10 => b.c.witness(p) || b.c.squealer(p),
                        0x18 | 0x19 | 0x23 => true,
                        _ => false,
                    };
                    if take {
                        b.add(Some(p));
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                    }
                }
            }
            put(&mut b, 0xB);
        }

        // n = 0xC, Donate: churches and orphanages
        if want(0xC) {
            for &(x, y) in bt {
                if b.kind(x, y) == 7 && matches!(b.charity(x, y), 1 | 2) {
                    if b.anchor(x, y) {
                        b.mark(x, y);
                    }
                    let c = b.controller(x, y);
                    b.add(c);
                } else if civic_donation(w, x, y) {
                    // Walk every part, rather than marking unrelated municipal tiles on a mixed block.
                    gset(&mut b.g, x, y);
                }
            }
            put(&mut b, 0xC);
        }

        // n = 0xD, Bribe: game lists +0x04 (citizens), +0x27C (actors), +0x44 (reporters); each by its tile `+0x3E`
        if want(0xD) {
            let at = |b: &B, p: ObjId| b.w.obj(p).data.actor().map(|a| (i32::from(a.f_3e), i32::from(a.f_3f)));
            for &p in &w.lists.residents {
                if w.is_removed(p) {
                    continue;
                }
                let t = at(&b, p);
                let hit = |b: &mut B| {
                    b.add(Some(p));
                    if let Some((x, y)) = t.filter(|&(x, y)| tile_ref(w, x, y).is_some()) {
                        b.mark(x, y);
                    }
                };
                if b.c.witness(p) {
                    hit(&mut b);
                }
                if b.c.squealer(p) {
                    hit(&mut b);
                }
                if t.is_some_and(|(x, y)| b.kind(x, y) == 7 && b.charity(x, y) == 1) {
                    hit(&mut b);
                }
            }
            for &p in &w.lists.actors {
                if w.is_removed(p) {
                    continue;
                }
                let t = at(&b, p);
                for take in [b.c.juror(p), b.c.squealer(p)] {
                    if take {
                        b.add(Some(p));
                        if let Some((x, y)) = t.filter(|&(x, y)| tile_ref(w, x, y).is_some()) {
                            b.mark(x, y);
                        }
                    }
                }
            }
            for &p in &w.lists.t23 {
                if w.is_removed(p) {
                    continue;
                }
                b.add(Some(p));
                if let Some((x, y)) = at(&b, p).filter(|&(x, y)| tile_ref(w, x, y).is_some()) {
                    b.mark(x, y);
                }
            }
            put(&mut b, 0xD);
        }

        // n = 0xE, the lawyer's Bribe: municipal buildings of subtype 0 / 1 / 7 and the officials on them
        if want(0xE) {
            for &(x, y) in bt {
                if b.kind(x, y) == 8 && matches!(b.sub8(x, y), 0 | 1 | 7) {
                    if b.anchor(x, y) {
                        b.mark(x, y);
                    }
                    for p in b.people(x, y) {
                        if matches!(b.ty(p), 0x15 | 0x16 | 0x20 | 0x21) {
                            b.add(Some(p));
                        }
                    }
                }
            }
            put(&mut b, 0xE);
        }

        // n = 0xF, Recruit (hoods): the recruiting places, rival HQ hoods, known unattached / pool hoods
        if want(0xF) {
            for &(x, y) in bt {
                if !(b.anchor(x, y) && (1..=10).contains(&b.kind(x, y))) {
                    continue;
                }
                let k = b.kind(x, y);
                if k == 3 && b.btype(x, y) == 0x39 {
                    b.mark(x, y);
                }
                if k == 3 && b.btype(x, y) == 0x5B {
                    b.mark(x, y);
                }
                if k == 8 && b.sub8(x, y) == 2 {
                    b.mark(x, y);
                }
                if k == 3 && b.btype(x, y) == 0x7C {
                    b.mark(x, y);
                }
            }
            for slot in w.gangs.iter().take(4) {
                // 0x5B0240(gang): not the player's gang; the HQ spot +0x2D0 and the HQ tile +0x2D6
                if Some(slot.boss) == b.gang {
                    continue;
                }
                let ObjData::Gang(gd) = &w.obj(slot.boss).data else { continue };
                for p in [&gd.pos_2d0, &gd.pos_2d6] {
                    for o in b.people(i32::from(p.x), i32::from(p.y)) {
                        if matches!(b.ty(o), 0x1C | 0x1D | 0x1F) {
                            b.add(Some(o));
                        }
                    }
                }
            }
            for &p in w.lists.mixed_a.iter().chain(&w.lists.hoods) {
                if !w.is_removed(p) && b.pknown(p) {
                    b.add(Some(p));
                }
            }
            put(&mut b, 0xF);
        }

        // n = 0x10 / 0x11, Recruit 0x1A / 0x1B: places only
        if want(0x10) {
            for &(x, y) in bt {
                if b.anchor(x, y) && (1..=10).contains(&b.kind(x, y)) && b.kind(x, y) == 3 && matches!(b.btype(x, y), 0 | 0x43) {
                    b.mark(x, y);
                }
            }
            put(&mut b, 0x10);
        }
        for &(x, y) in bt {
            if !(b.anchor(x, y) && (1..=10).contains(&b.kind(x, y))) {
                continue;
            }
            let k = b.kind(x, y);
            if (k == 3 && b.btype(x, y) == 0x46) || (k == 8 && b.sub8(x, y) == 1) {
                b.mark(x, y);
            }
        }
        put(&mut b, 0x11);

        // n = 0x12, Raid
        if want(0x12) {
            for &(x, y) in bt {
                if b.anchor(x, y) && (1..=10).contains(&b.kind(x, y)) && matches!(b.group(x, y), 0 | 1 | 7) && !b.ours(x, y) && !b.protected(x, y) {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 0x12);
        }

        // n = 0x13, Kidnap: known hoods of other gangs (not gang 0xF) on buildings
        if want(0x13) {
            for &(x, y) in bt {
                if !(1..=10).contains(&b.kind(x, y)) {
                    continue;
                }
                for p in b.people(x, y) {
                    let t = b.ty(p);
                    let g = b.c.f84(p) & 0x1F;
                    if (0x1A..=0x1D).contains(&t) || t == 0x1F {
                        if g != u32::from(b.me) && b.pgang(p) != b.gang && g != 0xF && b.pknown(p) {
                            b.add(Some(p));
                            if b.known(x, y) {
                                b.mark(x, y);
                            }
                        }
                    }
                }
            }
            put(&mut b, 0x13);
        }

        // n = 0x14, Kill
        if want(0x14) {
            for &(x, y) in bt {
                let k = b.kind(x, y);
                if !(1..=10).contains(&k) {
                    continue;
                }
                let g = b.group(x, y);
                let municipal = g == 6 && matches!(b.sub8(x, y), 0 | 1 | 7 | 3);
                let charity = g == 5 && b.charity(x, y) == 0;
                if !b.ours(x, y) && (matches!(g, 0 | 1 | 7) || municipal || charity) {
                    let c = b.controller(x, y);
                    let mut u = false;
                    if matches!(g, 0 | 1 | 7 | 5) {
                        if let Some(c) = c {
                            u = b.c.juror(c) || b.c.squealer(c) || b.nib_a0(x, y) == 2 || (g == 1 && k == 3 && b.btype(x, y) == 0x8B);
                        }
                        if b.known(x, y) {
                            u |= b.rival_ctrl(x, y) || b.rival_owned(x, y);
                        }
                    } else {
                        u = true;
                    }
                    if u {
                        if b.anchor(x, y) {
                            b.mark(x, y);
                        }
                        b.add(c);
                    }
                }
                b.people_attack(x, y);
            }
            put(&mut b, 0x14);
        }

        // n = 0x15: every building anchor; people of type 0x11 / 0x12 on any anchor tile
        if want(0x15) {
            for (x, y) in b.all() {
                if !b.anchor(x, y) {
                    continue;
                }
                if (1..=10).contains(&b.kind(x, y)) {
                    b.mark(x, y);
                }
                for p in b.people(x, y) {
                    if matches!(b.ty(p), 0x11 | 0x12) {
                        b.add(Some(p));
                    }
                }
            }
            put(&mut b, 0x15);
        }

        // n = 0x17, Audit: our buildings, their 0x1C controllers
        if want(0x17) {
            for &(x, y) in bt {
                if b.anchor(x, y) && (1..=10).contains(&b.kind(x, y)) && b.ours(x, y) {
                    b.mark(x, y);
                    let c = b.controller(x, y).filter(|&c| b.ty(c) == 0x1C);
                    b.add(c);
                }
            }
            put(&mut b, 0x17);
        }

        // n = 0x18, Export: our kind-6 buildings with goods
        if want(0x18) {
            for &(x, y) in bt {
                if b.anchor(x, y) && b.kind(x, y) == 6 && b.ours(x, y) && b.goods(x, y).iter().any(|&v| v > 0) {
                    b.mark(x, y);
                    let c = b.controller(x, y);
                    b.add(c);
                }
            }
            put(&mut b, 0x18);
        }

        // our empty lots (group 2, vt +0x5C): centre tiles / the rest (vt +0x50 / +0x64 / +0x4C are called, unused)
        if want(0x17) {
            let (mut centre, mut other) = (tile_grid(w), tile_grid(w));
            for &(x, y) in bt {
                if b.group(x, y) == 2 && b.ours(x, y) {
                    if x % 5 == 2 && y % 5 == 2 {
                        gset(&mut centre, x, y);
                    } else {
                        gset(&mut other, x, y);
                    }
                }
            }
            done.lots = Some((centre, other));
        }
        done
    }
}

/// The lists of one part of [`TargetLists::build`] (list n, its set, its grid) and, for the part of list 0x17, our
/// lot grids (centre tiles, the others).
struct Part {
    lists: Vec<(usize, Vec<ObjId>, BitGrid)>,
    lots: Option<(BitGrid, BitGrid)>,
}

/// The parts of [`TargetLists::build`].
const PARTS: usize = 4;

/// The part of each list (by the work: about the same in each).
const PART_OF: [usize; N_LISTS] = [0, 0, 1, 1, 1, 3, 3, 3, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 1, 2, 1, 3, 0, 0, 0];

impl B<'_> {
    /// The people switch of lists 0xA (Assault) and 0x14 (Kill) on a tile of kind 1..10: witnesses / squealers
    /// (0x10, 0x24), type 0x11 / 0x12 (listed without a tile), the officials and police (0x13..0x16, 0x19,
    /// 0x20..0x23), known hoods of other gangs; a taken person's tile is marked when it is its own anchor (an illegal
    /// business only when known).
    fn people_attack(&mut self, x: i32, y: i32) {
        for p in self.people(x, y) {
            let t = self.ty(p);
            if t <= 0xE {
                continue;
            }
            let take = match t {
                0x10 | 0x24 => self.c.witness(p) || self.c.squealer(p),
                0x11 | 0x12 => {
                    self.add(Some(p));
                    false
                }
                0x13..=0x16 | 0x19 | 0x20..=0x23 => true,
                0x1A..=0x1F => self.rival_hood(p),
                _ => false,
            };
            if take {
                self.add(Some(p));
                if self.anchor(x, y) && (self.kind(x, y) != 2 || self.known(x, y)) {
                    self.mark(x, y);
                }
            }
        }
    }
}

/// 0x5B05E0(x, y): the block of tile (x, y) or one near it is in the player's territory (gang `+0x54C`): the block
/// itself, two and one to the left / right / up / down and the four diagonal neighbours, with the original's bounds
/// (the left / up steps need the block index above 2 / 1, so blocks 0..2 never look at block 0).
fn near_territory(w: &World, gang: Option<ObjId>, x: i32, y: i32) -> bool {
    let Some(ObjData::Gang(g)) = gang.map(|g| &w.obj(g).data) else { return false };
    let grid = &g.grid_b;
    let bw = w.game.city.blocks_w as i32;
    let bh = tile_dims(w).1 / 5;
    let (bx, by) = (x / 5, y / 5);
    let b = |dx: i32, dy: i32| gbit(grid, bx + dx, by + dy);
    b(0, 0)
        || (bx > 2 && b(-2, 0))
        || (bx > 1 && b(-1, 0))
        || (bx < bw - 2 && b(2, 0))
        || (bx < bw - 1 && b(1, 0))
        || (by > 2 && b(0, -2))
        || (by > 1 && b(0, -1))
        || (by < bh - 2 && b(0, 2))
        || (by < bh - 1 && b(0, 1))
        || (bx > 1 && ((by > 1 && b(-1, -1)) || (by < bh - 1 && b(-1, 1))))
        || (bx < bw - 1 && ((by > 1 && b(1, -1)) || (by < bh - 1 && b(1, 1))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    fn session() -> Option<Session> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        crate::names::init(&g);
        crate::testdata::session(&g, "Week 25.011")
    }

    fn living_shopkeeper(w: &World, me: usize) -> (ObjId, i32, i32) {
        let c = Ctx::new(w, me);
        w.lists.actors.iter().find_map(|&id| {
            let (x, y) = obj_pos(w, id)?;
            let tile = tile_ref(w, x, y)?;
            (c.ty(id) == 0xF && tile.kind == 3 && tile.a == -1 && c.controller(x, y) == Some(id)
                && w.obj(id).data.life_state() == Some(0)).then_some((id, x, y))
        }).expect("a living shopkeeper")
    }

    #[test]
    fn go6_removes_the_empty_shop_and_keeper_from_collect_only() {
        let Some(dir) = formats::test_game_dir() else { return };
        let mut s = Session::load(&dir, "Scene2.dat").unwrap();
        let me = s.player();
        let w = &mut s.world;
        let (id, x, y) = living_shopkeeper(w, me);
        let (bi, k) = sim::tick::building_attack::save_tile(w, x as i16, y as i16).unwrap();
        let gang = w.gangs[me].boss;
        sim::tile_controller::set_owner(w, bi, k, Some(gang));
        let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body else { panic!() };
        building.bits_28 |= 0x10;
        building.bits_38_b &= !8;
        let c = Ctx::new(w, me);
        let mut b = B::new(w, &c);
        for skip in [false, true] {
            b.protection(skip);
            let (list, grid) = b.take();
            assert_eq!(list.contains(&id), !skip);
            assert_eq!(gbit(&grid, x, y), !skip);
        }
    }

    #[test]
    fn gu46_closed_shop_keeps_a_live_squealer_pickable() {
        let Some(dir) = formats::test_game_dir() else { return };
        let mut s = Session::load(&dir, "Scene2.dat").unwrap();
        let me = s.player();
        let w = &mut s.world;
        let (id, x, y) = living_shopkeeper(w, me);
        let (b, k) = sim::tick::building_attack::save_tile(w, x as i16, y as i16).unwrap();
        let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body else { panic!() };
        building.bits_28 |= 0x10;
        w.obj_mut(id).data.actor_mut().unwrap().bits_24.0[8] |= 1 << me;
        let mut t = TargetLists::build(w, me);
        assert!(t.lists[0xD].contains(&id));
        for n in [0xA, 0xB, 0x14] {
            assert!(!t.lists[n].contains(&id));
        }
        let before = t.clone();
        t.include_closed_squealers(w, me);
        for n in [0xA, 0xB, 0x14] {
            assert!(t.lists[n].binary_search(&id).is_ok() && gbit(&t.grids[n], x, y));
        }
        assert_eq!(t.lists[0xD], before.lists[0xD]);
        w.obj_mut(id).data.actor_mut().unwrap().bits_24b = 2;
        let mut dead = before.clone();
        dead.include_closed_squealers(w, me);
        assert_eq!(dead.lists, before.lists);
    }

    /// #290. The saved order was given with GU46. Edit opens a new card under the current settings.
    #[test]
    fn editing_a_saved_order_respects_the_current_shop_targets() {
        use super::super::Organiser;
        use sim::plans::world::{add_plan, tile_area, OrderCard};
        let Some(dir) = formats::test_game_dir() else { return };
        crate::org_art::init(&dir);
        crate::names::init(&dir);
        let mut s = Session::new_game(&dir, "Scene2.dat").unwrap();
        let me = s.player();
        let w = &mut s.world;
        let lt = w.obj(w.gangs[me].boss).child_list("t1f_a")[0];
        let (id, x, y) = living_shopkeeper(w, me);
        let (b, k) = sim::tick::building_attack::save_tile(w, x as i16, y as i16).unwrap();
        let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body else { panic!() };
        building.bits_28 |= 0x10;
        w.obj_mut(id).data.actor_mut().unwrap().bits_24.0[8] |= 1 << me;
        let mut t = TargetLists::build(w, me);
        assert!(!gbit(&t.grids[0xB], x, y));
        for enabled in [false, true] {
            if enabled {
                t.include_closed_squealers(&s.world, me);
            }
            for n in [0xA, 0xB, 0x14] {
                assert!(t.lists[n].windows(2).all(|pair| pair[0] < pair[1]), "sorted targets for Edit");
            }
            for kind in [0x13, 0x18, 0x1A] {
                let mut o = Organiser::new();
                o.targets = Some(std::rc::Rc::new(t.clone()));
                let mut card = OrderCard::new(kind);
                card.target = Some(id);
                (card.pos.x, card.pos.y) = (x as i16, y as i16);
                let (i, _, _) = s.with_serial(|w, n| add_plan(w, lt, &card, n));
                o.view_open(&s, lt, i);
                o.view_edit(&mut s);
                let edit = o.ord.sel.as_ref().unwrap();
                assert!(o.targets.as_ref().unwrap().grids[0xB] == t.grids[0xB], "Edit changed the Intimidate grid");
                assert_eq!((edit.person, edit.confirm), (enabled.then_some(id), enabled), "kind {kind}");
            }
        }
        // A saved area overlaps a different order given this visit. Editing the old order must
        // keep both the already booked tile and the now ineligible shop off the new card.
        let mut t = TargetLists::build(&s.world, me);
        let sites: Vec<_> = cells(&t.grids[0xB]).into_iter().filter(|&(a, b)| {
            tile_ref(&s.world, a, b).is_some_and(|t| t.kind == 3 && t.a == -1)
        }).take(3).collect();
        assert_eq!(sites.len(), 3);
        t.change_tiles(14, &tile_area(&sites[..1]), TileChange::Reserve);
        let mut o = Organiser::new();
        o.targets = Some(std::rc::Rc::new(t));
        let mut card = OrderCard::new(0x13);
        card.area = Some(tile_area(&[sites[0], sites[1], sites[2], (x, y)]));
        let (i, _, _) = s.with_serial(|w, n| add_plan(w, lt, &card, n));
        o.view_open(&s, lt, i);
        o.view_edit(&mut s);
        let edit = o.ord.sel.as_ref().unwrap();
        for (pos, expected) in [((x, y), false), (sites[0], false), (sites[1], true), (sites[2], true)] {
            assert_eq!(gbit(&edit.layer1, pos.0, pos.1), expected);
            assert_eq!(gbit(&edit.sel, pos.0, pos.1), expected);
        }
        assert!(edit.confirm);
    }

    /// #18: undo one order, not the whole visit. Also check the centre/single split
    /// and the three larger lot grids without needing installed scenario data.
    #[test]
    fn cancelling_releases_only_the_selected_tiles() {
        let empty = plans::galloc(10, 10);
        let mut sites = empty.clone();
        gset(&mut sites, 1, 1);
        gset(&mut sites, 6, 6);
        let mut centre = empty.clone();
        gset(&mut centre, 2, 2);
        let mut ring = empty.clone();
        for (dx, dy) in RING {
            gset(&mut ring, 2 + dx, 2 + dy);
        }
        let mut t = TargetLists {
            lists: vec![vec![]; N_LISTS],
            grids: vec![sites.clone(); N_LISTS],
            block_masks: [sites.clone(), sites.clone(), sites.clone()],
            intimidate_tiles: HashMap::new(),
            lots: Lots::build(centre, ring, &sites),
            verbs: [[0; 8]; 4],
        };
        let mut first = empty.clone();
        gset(&mut first, 1, 1);
        for (class, n) in [(1, 4), (4, 1), (5, 0x16), (6, 0x18), (8, 9), (10, 0), (14, 0xB), (15, 2)] {
            t.change_tiles(class, &sites, TileChange::Reserve);
            assert_eq!(t.grids[n], empty);
            t.change_tiles(class, &first, TileChange::Release);
            assert_eq!(t.grids[n], first);
        }
        // GO6: viewing or cancelling an adjustment still includes the empty shop.
        t.block_masks[1] = first.clone();
        assert_eq!(t.plan_layer(1), Some(&first));
        assert_eq!(t.plan_layer(0x16), Some(&sites));
        let lots = t.lots.clone();
        assert_eq!(plans::gcount(&lots.nine), 9);
        t.change_tiles(2, &lots.nine, TileChange::Reserve);
        assert!(t.lots.none());
        t.change_tiles(2, &lots.nine, TileChange::Release);
        for size in [0, 1, 3, 8, 9] {
            assert_eq!(t.lots.of_size(size), lots.of_size(size));
        }
    }

    /// "<set bits> <fnv64>" of a grid: FNV-1a 64 over the set bit indices `y · w + x` (each one u64 xor), as
    /// tools/ghidra_scripts/EmuTargets.java prints it.
    pub(super) fn grid_line(g: &BitGrid) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut n = 0;
        for i in 0..u64::from(g.w * g.h) {
            if g.data.get((i >> 3) as usize).is_some_and(|b| b & (0x80 >> (i & 7)) != 0) {
                n += 1;
                h = (h ^ i).wrapping_mul(0x100_0000_01b3);
            }
        }
        format!("{n} {h:x} {}x{}", g.w, g.h)
    }

    /// The lists in EmuTargets.java's format, each list's entries sorted by id (the original's are in address
    /// order).
    pub(super) fn dump(w: &World, t: &TargetLists) -> Vec<String> {
        let mut out = Vec::new();
        for (n, l) in t.lists.iter().enumerate() {
            out.push(format!("tlist {n} {}", l.len()));
            let mut e: Vec<(u32, String)> = l
                .iter()
                .map(|&o| {
                    let ob = w.obj(o);
                    let id = ob.data.actor().map_or(0, |a| a.game_id);
                    let (x, y) = ob.data.entity().map_or((0, 0), |e| (e.pos.x, e.pos.y));
                    (id, format!("t {n} {id} {:x} {x} {y}", ob.class.type_id().unwrap_or(0)))
                })
                .collect();
            e.sort();
            out.extend(e.into_iter().map(|(_, s)| s));
        }
        for (n, g) in t.grids.iter().enumerate() {
            out.push(format!("tgrid {n} {}", grid_line(g)));
        }
        out.push(format!("tlots c {}", grid_line(&t.lots.centre)));
        out.push(format!("tlots o {}", grid_line(&t.lots.single)));
        out
    }

    /// Every list's entries in list order ("t n id type x y", EmuTargets' lines).
    pub(super) fn entry_lines(w: &World, t: &TargetLists) -> Vec<String> {
        let mut out = Vec::new();
        for (n, l) in t.lists.iter().enumerate() {
            for &o in l {
                let ob = w.obj(o);
                let id = ob.data.actor().map_or(0, |a| a.game_id);
                let (x, y) = ob.data.entity().map_or((0, 0), |e| (e.pos.x, e.pos.y));
                out.push(format!("t {n} {id} {:x} {x} {y}", ob.class.type_id().unwrap_or(0)));
            }
        }
        out
    }

    /// FNV-1a 64 of the emulator's 11 582 entry lines in its list order (the sets' address order; run 34 piece W
    /// from re/notes/run34_emutargets_week25.txt.gz).
    const EMU_ORDER_HASH: u64 = 0xe895_9fef_f798_dd27;

    /// Run 80 b: the fast build (the tile tests worked out once on several threads, the lists on four threads,
    /// the building tiles only) gives the plain build's lists, grids and lots on every save and scenario at hand, for
    /// every gang slot.
    #[test]
    fn fast_build_is_the_plain_build() {
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok() else { return };
        if !g.has_executable() {
            return;
        }
        crate::names::init(&g);
        let mut seen = 0;
        for name in ["Week 25.011", "Week 26.012", "sadasd.01", "sds.02"] {
            let Ok(s) = Session::load(&g, name) else { continue };
            for player in 0..s.world.gang_count() {
                let (fast, plain) = (TargetLists::build_with(&s.world, player, true), TargetLists::build_with(&s.world, player, false));
                assert_eq!(fast.lists, plain.lists, "{name} player {player}");
                assert_eq!(dump(&s.world, &fast), dump(&s.world, &plain), "{name} player {player}");
                for (a, b) in [(&fast.lots.three, &plain.lots.three), (&fast.lots.ring, &plain.lots.ring), (&fast.lots.nine, &plain.lots.nine)] {
                    assert_eq!(grid_line(a), grid_line(b), "{name} player {player}");
                }
                seen += 1;
            }
        }
        if seen == 0 {
            eprintln!("skipped: the install has no saved game Week 25.011 / Week 26.012 / sadasd.01 / sds.02");
        }
    }

    /// Timing of the build on Week 25.011, fast and plain (run 80 b; release: `cargo test --release -p game
    /// bench_target_lists -- --ignored --nocapture`): the best of ten.
    #[test]
    #[ignore]
    fn bench_target_lists() {
        let Some(s) = session() else { return };
        let (w, p) = (&s.world, s.player());
        for fast in [false, true] {
            let mut best = f64::MAX;
            for _ in 0..10 {
                let t = std::time::Instant::now();
                std::hint::black_box(TargetLists::build_with(w, p, fast));
                best = best.min(t.elapsed().as_secs_f64() * 1e3);
            }
            println!("build {}: {best:.2} ms", if fast { "fast" } else { "plain" });
        }
    }

    /// The lists' order (by object id here) is the original's address order on Week 25.011: every list, entry by
    /// entry (`TARGETS_ORDER=<file>` writes the lines). The loader allocates the objects in the save's order, which is
    /// the object id order.
    #[test]
    fn target_lists_week25_order() {
        let Some(s) = session() else { return };
        let t = TargetLists::build(&s.world, s.player());
        let lines = entry_lines(&s.world, &t);
        if let Ok(p) = std::env::var("TARGETS_ORDER") {
            std::fs::write(p, lines.join("\n") + "\n").unwrap();
        }
        assert_eq!(lines.len(), EMU_COUNTS.iter().sum::<usize>());
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in lines.iter().flat_map(|l| l.bytes().chain([b'\n'])) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        assert_eq!(h, EMU_ORDER_HASH);
    }

    /// The original's list counts on Week 25.011 (0x5AB500 run in the emulator on a fresh job card part,
    /// tools/ghidra_scripts/EmuTargets.java, run 34 piece Q; output re/notes/run34_emutargets_week25.txt.gz).
    const EMU_COUNTS: [usize; N_LISTS] =
        [964, 967, 974, 146, 1224, 2008, 1020, 0, 50, 53, 760, 149, 5, 8, 25, 114, 0, 0, 974, 88, 664, 368, 967, 52, 2];

    /// FNV-1a 64 of the whole dump (every list's entries sorted by id, then the grid and lot lines): equal to the
    /// emulator's (its entries sorted the same way; every list, entry, grid count and grid hash matched).
    const EMU_DUMP_HASH: u64 = 0xd6ae_a76a_87ca_ee26;

    /// The lists of Week 25.011 against the emulator (`TARGETS_DUMP=<file>` writes the dump).
    #[test]
    fn target_lists_week25() {
        let Some(s) = session() else { return };
        let t = TargetLists::build(&s.world, s.player());
        let lines = dump(&s.world, &t);
        if let Ok(p) = std::env::var("TARGETS_DUMP") {
            std::fs::write(p, lines.join("\n") + "\n").unwrap();
        }
        let counts: Vec<usize> = t.lists.iter().map(Vec::len).collect();
        assert_eq!(counts, EMU_COUNTS);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in lines.iter().flat_map(|l| l.bytes().chain([b'\n'])) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        assert_eq!(h, EMU_DUMP_HASH);
        // two of the emulator's grid lines
        assert_eq!(grid_line(&t.grids[7]), "18610 e0f3843bcf7d52f7 200x160");
        assert_eq!(grid_line(&t.lots.centre), "2 9d6b9b075a1574bf 200x160");
        assert_eq!(t.lists.len(), N_LISTS);
        // lists 1 and 0x16 are built by the same test
        assert_eq!(t.lists[1], t.lists[0x16]);
        assert_eq!(grid_line(&t.grids[1]), grid_line(&t.grids[0x16]));
        // Go to: street tiles only, no targets
        assert!(t.lists[7].is_empty() && sim::plans::gcount(&t.grids[7]) > 1000);
    }
}
