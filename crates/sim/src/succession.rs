// SPDX-License-Identifier: GPL-3.0-or-later
//! The random parts of creating successor / breakaway gangs in `Gang_succession` 0x6D1410
//! (docs/systems/succession.md; the qualification and split arithmetic are in [`crate::gang_split`]):
//! the randomised list sort used on the property lists, the distance comparator, and the new gang object's
//! profile draw (`Gang_ctor` 0x6CAB20). The gang object's own init is [`crate::person::hoodbase_init`].

use crate::rng::GameRng;

/// A map position (`Pos`, 6 bytes): tile x, y and the sub-tile bytes (0..95, 0x30 = centre).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
    pub sx: i8,
    pub sy: i8,
}

impl Pos {
    /// A tile centre (`Pos_ctor` 0x606340 sub bytes 0x30, 0x30).
    pub fn tile(x: i16, y: i16) -> Pos {
        Pos { x, y, sx: 0x30, sy: 0x30 }
    }
}

/// `Pos_distance` 0x60ACF0 (`this` = a, arg b): with 96 sub-units per tile,
/// `dx = (b.x − a.x)·96 − a.sx + b.sx` (same for y), result `(int) sqrt(dx² + dy²)` (x87 `fsqrt`, truncated).
pub fn pos_distance(a: Pos, b: Pos) -> i32 {
    let dx = ((i32::from(b.x) - i32::from(a.x)) * 96 - i32::from(a.sx) + i32::from(b.sx)).abs();
    let dy = ((i32::from(b.y) - i32::from(a.y)) * 96 - i32::from(a.sy) + i32::from(b.sy)).abs();
    let d2 = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    f64::from(d2).sqrt() as i32
}

/// The property comparators 0x6D3860 / 0x6D3900 / 0x6D39A0 / 0x6D3A40 (identical; context = the gang, its
/// position `+0x2D0`): the properties' tiles are the bytes `+4`, `+5` of the list element (tile centres).
/// Returns −1 when `node` is farther from the gang than `pivot`, 1 when nearer, 0 on a tie.
pub fn property_compare(gang: Pos, pivot: (u16, u16), node: (u16, u16)) -> i32 {
    let dp = pos_distance(gang, Pos::tile((pivot.0 as i16), (pivot.1 as i16)));
    let dn = pos_distance(gang, Pos::tile((node.0 as i16), (node.1 as i16)));
    if dn > dp {
        -1
    } else {
        i32::from(dn < dp)
    }
}

/// One partition step: elements are taken in order and **prepended** to the list chosen by `cmp(pivot, e)`
/// (> 0, < 0, == 0), so each part comes out reversed.
fn partition<T: Clone>(
    items: Vec<T>,
    pivot: &T,
    cmp: &mut impl FnMut(&T, &T) -> i32,
) -> (Vec<T>, Vec<T>, Vec<T>) {
    // run 82 aj: each part is built by pushes and reversed at the end, the order the front insertions gave
    // (inserting at the front moved the whole part per element: quadratic for the gang AI's lists of 700 places)
    let (mut gt, mut lt, mut eq) = (Vec::new(), Vec::new(), Vec::new());
    for e in items {
        match cmp(pivot, &e) {
            c if c < 0 => lt.push(e),
            c if c > 0 => gt.push(e),
            _ => eq.push(e),
        }
    }
    gt.reverse();
    lt.reverse();
    eq.reverse();
    (gt, lt, eq)
}

/// The recursive step 0x4BA140 (`n` ≥ 2): pivot = element `rand() % n`, taken out; partition the rest; the
/// pivot is prepended to the "< 0" part, or to the "> 0" part when "< 0" is the bigger one; recurse into
/// "> 0" then "< 0" (each when it has ≥ 2 elements); result "> 0" ++ "== 0" ++ "< 0".
fn sort_rec<T: Clone>(mut items: Vec<T>, cmp: &mut impl FnMut(&T, &T) -> i32, rng: &mut GameRng) -> Vec<T> {
    let k = rng.below(items.len() as i32) as usize;
    let pivot = items.remove(k);
    let (mut gt, mut lt, eq) = partition(items, &pivot, cmp);
    if lt.len() > gt.len() {
        gt.insert(0, pivot);
    } else {
        lt.insert(0, pivot);
    }
    if gt.len() > 1 {
        gt = sort_rec(gt, cmp, rng);
    }
    if lt.len() > 1 {
        lt = sort_rec(lt, cmp, rng);
    }
    gt.extend(eq);
    gt.extend(lt);
    gt
}

/// `List_sort` 0x4FA550 (and its copies 0x6E7FD0, 0x6E8A10, 0x6E8F80 for the other property lists): a
/// randomised three-way quicksort on the linked list, `cmp(pivot, element)`; elements with `cmp > 0` come
/// first. Fewer than 2 elements: no draw. Top level: pivot = element `rand() % n`, **left in the list** (it
/// compares equal to itself); partition; the "> 0" part (if ≥ 2) gets the recursive step inlined (same as
/// 0x4BA140), then "< 0" (if ≥ 2) the recursive step; result "> 0" ++ "== 0" ++ "< 0". With the property
/// comparators the list ends up nearest first.
pub fn list_sort<T: Clone>(items: Vec<T>, cmp: &mut impl FnMut(&T, &T) -> i32, rng: &mut GameRng) -> Vec<T> {
    if items.len() < 2 {
        return items;
    }
    let k = rng.below(items.len() as i32) as usize;
    let pivot = items[k].clone();
    let (mut gt, mut lt, eq) = partition(items, &pivot, cmp);
    if gt.len() > 1 {
        gt = sort_rec(gt, cmp, rng);
    }
    if lt.len() > 1 {
        lt = sort_rec(lt, cmp, rng);
    }
    gt.extend(eq);
    gt.extend(lt);
    gt
}

/// The profile draw of `Gang_ctor` 0x6CAB20 (its only random number), by the difficulty byte game `+0x25BD`:
/// 0 → `rand() & 7`, 1 → `(rand() & 7) + 8`, 2 → `(rand() & 7) + 16`, other → `rand() % 24`. The 7 bytes of
/// record `idx` at game `+0x1628 + 7 idx` are copied to gang `+0x4B4..+0x4BA` (`+0x4B8` feeds the starting
/// hostility between gangs in `Gang_init` 0x6CBE10).
pub fn gang_profile(difficulty: u8, rng: &mut GameRng) -> u8 {
    let r = rng.next();
    match difficulty {
        0 => (r & 7) as u8,
        1 => (r & 7) as u8 + 8,
        2 => (r & 7) as u8 + 16,
        _ => (r % 24) as u8,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// `Gang_succession` 0x6D1410 on the World (helper "justice2", docs/systems/succession.md "On the World").
// ---------------------------------------------------------------------------------------------------------------

use crate::gang_split::{self, Standing};
use crate::gang_slots::MAX_GANGS;
use crate::world::{Class, ObjData, ObjId, World};

/// How a hood of the old gang leaves it (0x6D1C87..0x6D1CFA).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// Loyalty `+0x9C` > `g_const_split_loyalty_threshold` (192): released (vtable `+0x108`, for hire).
    Leaves,
    /// The successor gang (group A, `local_60`).
    Successor,
    /// The breakaway gang (group B, `EBP-0x90`): hostility − fear toward the old gang >
    /// `g_const_split_hostility_fear_threshold` (64) and more than one free slot.
    Breakaway,
}

/// The decision part of a hood (`+0x9C` loyalty, bytes `+0x18 + g` hostility / `+0x1C + g` fear toward the old
/// gang `g` = gang `+0xF8`, leader key `+0x80` intelligence and `+0xB5` organisation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitHood {
    pub loyalty: u8,
    pub hostility: u8,
    pub fear: u8,
    pub intelligence: u8,
    pub organisation: u8,
}

/// `fate` of each hood in list order: `hostility − fear` as ints (`BL − CL`), `> threshold` and `free > 1`.
pub fn hood_fate(h: SplitHood, free_slots: i32, loyalty_threshold: i32, hf_threshold: i32) -> Fate {
    if i32::from(h.loyalty) > loyalty_threshold {
        Fate::Leaves
    } else if i32::from(h.hostility) - i32::from(h.fear) > hf_threshold && free_slots > 1 {
        Fate::Breakaway
    } else {
        Fate::Successor
    }
}

/// The new leader of a group (0x6D1D5D / 0x6D26E7): the list is walked from its head keeping the best so far;
/// `Hood_leader_compare` 0x6D3810 (intelligence + 4 × organisation) replaces it only when strictly better, so the
/// first of equal ones wins. Groups are filled by **appending** (0x45C670 on a local list: unique, at the tail; run
/// 44 E, decompile and the emulator succ case: the successor's `+0x13C` keeps the old list order; run 42 E read it
/// as prepending): `idx` is in group order = the old list order.
pub fn pick_leader(group: &[SplitHood]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, h) in group.iter().enumerate() {
        let s = gang_split::leader_score(h.intelligence, h.organisation);
        if best.is_none_or(|b| s > gang_split::leader_score(group[b].intelligence, group[b].organisation)) {
            best = Some(i);
        }
    }
    best
}

/// A report entry of kind 0x13 / 0x14 (payload in `World::week_news`). Kind 0x13 (19) saves the pair (old gang,
/// successor) in chunk 12 (`report.pair`), kind 0x14 (20) the gang (`report.+8`). Run 44 E (emulator succ case:
/// entry 217 = (4784, 7786), header x = the count, no y): the header is left to the writer.
fn news_entry(w: &mut World, kind: u32, n: crate::world::WeekNews) {
    use formats::save::report::{Entry, EntryData};
    use crate::world::{Link, Ref};
    w.game.report.entries.push(Entry { kind, v0: 0, data: EntryData::Empty });
    let k = (w.game.report.entries.len() - 1) as u32;
    match n {
        crate::world::WeekNews::Succession { old, heir } => {
            w.game_links.push(Link { field: "report.pair", at: [k, 0, 0], target: Ref::To(old) });
            w.game_links.push(Link { field: "report.pair", at: [k, 1, 0], target: Ref::To(heir) });
        }
        // 0x439920(gang). Emulator: the `bank` field compare (tests/r42e_gang_end.rs `show_r45e`, a bankrupt gang 2,
        // the saved report entries included, run 45 E: 0 differences; re-run run 49 c)
        crate::world::WeekNews::Bankrupt(g) => {
            w.game_links.push(Link { field: "report.+8", at: [k, 0, 0], target: Ref::To(g) });
        }
    }
    w.week_news.push(n);
}

/// What [`world_succession`] found / did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SuccessionRun {
    pub qualified: bool,
    /// Qualified but fewer than 3 hoods or fewer than 100 free blocks.
    pub too_small: bool,
    pub free_slots: i32,
    pub hoods: i32,
    pub leaving: u32,
    pub successor: u32,
    pub breakaway: u32,
    /// A successor / breakaway gang would be made (leader and office found; breakaway also a free slot).
    pub successor_gang: bool,
    pub breakaway_gang: bool,
    /// Vehicles the successor takes at random (one draw each).
    pub vehicles_moved: i32,
    pub draws: u32,
    /// What `Gang_end` 0x6E01B0 did to the old gang ([`gang_end`]).
    pub end: Option<GangEnd>,
}

/// `Free_blocks` 0x666BC0: blocks of a claimable type (block `+0x64`) without any gang present (`+0x6A..+0x6D`).
pub fn free_blocks(w: &World) -> i32 {
    w.game.city.blocks.iter().filter(|b| gang_split::is_claimable_block_type(b.v_64) && b.v_6a == 0).count() as i32
}

fn standing(w: &World, i: usize) -> Option<Standing> {
    let g = w.gangs.get(i)?.boss;
    let ObjData::Gang(d) = &w.obj(g).data else { return None };
    let territory = d.grid_b.data.iter().map(|b| b.count_ones() as i32).sum();
    Some(Standing { size: crate::hoods::gang_size(w, g), territory, cash: d.cash as i32 })
}

fn split_hood(w: &World, o: ObjId, g: usize) -> Option<SplitHood> {
    let d = &w.obj(o).data;
    let hb = d.hood_base()?;
    let a = d.actor()?;
    let skills = match d {
        ObjData::Hood(p) => p.skills,
        ObjData::T1C(p) => p.base.skills,
        ObjData::T1F(p) => p.base.base.skills,
        _ => [0; 10],
    };
    Some(SplitHood {
        loyalty: hb.loyalty,
        hostility: a.hostility[g],
        fear: a.fear[g],
        intelligence: hb.intelligence,
        organisation: skills[9],
    })
}

/// `Gang_succession` 0x6D1410 for gang slot `gi` on the World, as far as the World can follow it:
///
/// 1. (cash < 0: bankruptcy report 0x439920; cash < 0 or `+0x4CD`: life state 2 — `gang_must_go` already holds.)
/// 2. Free slots (alive byte 0) and the other playing gangs' standings ([`gang_split::qualifies`]). Not
///    qualified: the gang ends (`Gang_end` 0x6E01B0, no draws; `TODO`: its World effects).
/// 3. Qualified: its own slot counts as free; lieutenants dissolved (0x6D6DA0 = [`crate::gang_ai_turn::dissolve_lieutenants`],
///    done on the World); recruits `+0x27C` released (`TODO`); the five property lists **sorted** nearest
///    first ([`list_sort`], draws; done on the World's tile lists); fewer than 3 pool hoods `+0x13C` or fewer than
///    100 [`free_blocks`]: the gang ends.
/// 4. Each gangster `+0x1BC` gives his business to the gang (tile virtual `+0xAC`) and becomes a plain hood
///    appended to `+0x13C`; then every hood of `+0x13C` gets its [`hood_fate`].
/// 5. Successor (group A has a leader ([`pick_leader`]) and an office: a kind-2 tile of `+0x1FC` of business type
///    10 that is not busy (virtual `+0xC8`), else the first one not busy, made type 10): `Gang_ctor` (profile draw,
///    [`gang_profile`]) + `Gang_init`(0) (`HoodBase_init`, person draws); breakaway likewise when group B has a
///    leader, an office is left and a slot is free.
/// 6. Shares `pct = group hoods × 100 / hoods`; the successor takes `n × pct / 100` from the front of each sorted
///    list and `vehicles × pct / 100` vehicles of `+0x19C` at random (`rand() % count` each), weapons
///    `+0x32C..+0x340` and cash; the breakaway gets the rest of the lists — but only **one** vehicle (bug GX1).
///
/// All steps are made on the World ([`new_gang`], [`gang_end`]); not modelled: the reports, the tiles'
/// controllers (virtual `+0xAC`), the goal tree, the new gang's fields that 0x6D1410 does not set (copied from the
/// old gang). Ending without a successor leaves the ended gang object in its slot (`run_week` clears the alive byte).
/// The office test (vt `+0xC8` = `Building_state`) is ported in [`pick_office`] (run 48 c2). End to end: the run 45 E
/// emulator case `succ` (0x6D1410 on gang 2 of `succ_in.bin`) compared as a whole save, every leaf
/// (`r42e_gang_end::show_succ`): 0 differences (runs 45 E, 49 c, 49 c2).
pub fn world_succession(w: &mut World, gi: usize) -> Option<SuccessionRun> {
    world_succession_with_clock(w, gi, None)
}

/// [`world_succession`] with the live uptime for a gang the call creates (`Gang_ctor` writes `+0x824` from
/// `GetTickCount`, 0x6CB406..0x6CB411; the emulator's stub is the deterministic 1000).
pub fn world_succession_with_clock(w: &mut World, gi: usize, clock: Option<fn() -> u32>) -> Option<SuccessionRun> {
    let mut run = SuccessionRun::default();
    let g = w.gangs.get(gi)?.boss;
    let seed0 = w.rng.seed;
    let alive = |w: &World, i: usize| w.game.city.g_20c[i] != 0;
    // the slots: the original's four; a Fan game of 2..3 or 5..8 gangs (run 82 ab) its own (no new slot is made)
    let slots = if w.few_gangs() || w.gang_count() > crate::gang_slots::ORIGINAL_GANGS { w.gang_count() } else { 4 };
    let mut free = [false; MAX_GANGS];
    let mut others = Vec::new();
    for (i, f) in free.iter_mut().enumerate().take(slots) {
        if !alive(w, i) {
            *f = true;
        } else if i != gi {
            others.extend(standing(w, i));
        }
    }
    let own = standing(w, gi)?;
    run.qualified = gang_split::qualifies(own, &others);
    // 0x6D1410 start: cash < 0 -> bankruptcy report 0x439920 (kind 0x14).
    let cash0 = standing(w, gi).map_or(0, |s| s.cash);
    if cash0 < 0 {
        news_entry(w, 0x14, crate::world::WeekNews::Bankrupt(g));
    }
    // ... and the gang's life bits `+0x24 = (& 0xD7FFFFFF) | 0x10000000` (life state 2), also when it is out of the
    // game (`+0x4CD`) (decompile of 0x6D1410; run 40 B: sadasd.01 week 64, bankrupt gang 2, so the week's
    // `Gang_week_update` 0x6CFB30 skips its in-play branch, 0x6CFFD1 tests `+0x24 & 0x38000000`)
    if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
        if cash0 < 0 || d.out_of_game != 0 {
            d.base.base.base.base.bits_24b = 2;
        }
    }
    if !run.qualified {
        run.end = Some(gang_end(w, g, Some(gi)));
        return Some(run);
    }
    free[gi] = true;
    run.free_slots = free.iter().filter(|&&f| f).count() as i32;
    crate::gang_ai_turn::dissolve_lieutenants(w, g);
    // Recruits +0x27C: those without a gang back for hire; all leave the list.
    for c in w.obj(g).child_list("any").to_vec() {
        drop_recruit(w, c);
    }
    // then `GangTree_clear` 0x677B10 on the old gang's tree, before the sorts (decompile of 0x6D1410; run 50 c2: the
    // emulator case `succ2` of tests/run50c2_week_cases.rs, an out-of-game gang too small to split, whose saved tree
    // the port kept: the tree root watched in the emulated `Week_end` goes between the entries of 0x6D1410 and
    // `Gang_end`)
    clear_tree(w, g);
    // The five property lists, sorted nearest first (the comparator reads the tile bytes +4/+5).
    let ObjData::Gang(d) = &w.obj(g).data else { return None };
    let at = Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 };
    let difficulty = w.game.settings.g_25a8[5].to_le_bytes()[1];
    let mut rng = w.rng;
    {
        let t = &mut w.gangs[gi].tiles;
        for l in [&mut t.tiles_1dc, &mut t.tiles_1fc, &mut t.tiles_21c, &mut t.tiles_23c, &mut t.tiles_25c] {
            let v = std::mem::take(l);
            *l = list_sort(v, &mut |p: &[u16; 2], n: &[u16; 2]| property_compare(at, (p[0], p[1]), (n[0], n[1])), &mut rng);
        }
    }
    w.rng = rng;
    let pool = w.obj(g).child_list("hoods_a").to_vec();
    run.hoods = pool.len() as i32;
    // The shares: the new gang's hood count `+0x148` (its group without the leader) * 100 / this count (`+0x148`
    // read before the split loop, before the gangsters of +0x1BC join the list). Run 43 E, emulator succ case: the
    // successor's count 16 (group 17), the old count 57 (after the lieutenants' dissolve): 28 %.
    let hoods_before = run.hoods;
    if !gang_split::can_split(run.hoods, free_blocks(w)) {
        run.too_small = true;
        run.end = Some(gang_end(w, g, Some(gi)));
        run.draws = draws_since(seed0, w.rng.seed);
        return Some(run);
    }
    let gidx = usize::from(match &w.obj(g).data {
        ObjData::Gang(d) => d.gang_index,
        _ => 0,
    } & 3);
    let (lt, hf) = (192, 64); // Constants.txt lines 157 / 158 (0x9026FC, 0x90284C)
    // 4. The gangsters of +0x1BC become plain hoods appended to +0x13C (0x6F1AC0 + 0x6F8B60; the gangster
    //    deleted). His business tile's virtual +0xAC(gang): below (run 42 E). His own +0x114 hoods stay with the
    //    retired gangster, out of the gang's lists, as in the original (run 49 c, decompile of 0x6D1410: the 0x1BC
    //    loop calls only vt +0xAC, the copy 0x6F8B60, `List_add` 0x45C670 to +0x13C and vt +8 = 0x4E05D0, which
    //    frees the order lists / current order and chains to 0x6F98F0 without touching +0x114; the only dissolve
    //    before it, 0x6D6DA0, handles the lieutenants). Bug GW10, latent: a +0x1BC gangster has no squad (run 49 c2;
    //    emulator case succ: 6 gangsters, all +0x114 empty).
    let map = w.place_map_shared();
    for c in w.obj(g).child_list("t1c").to_vec() {
        // run 42 E (decompile of 0x6D1410): the tile at his `+0x3E` / `+0x3F`, when of kind 1..10, gets the old gang
        // as controller (virtual `+0xAC(gang)`, unconditional), before he leaves `+0x1BC`
        if let Some((x, y)) = w.obj(c).data.hood_base().map(|h| (h.base.base.base.f_3e, h.base.base.base.f_3f)) {
            if let Some((bi, k)) = crate::tick::building_attack::save_tile(w, i16::from(x), i16::from(y)) {
                if (1..=10).contains(&w.game.city.blocks[bi].tiles[k].base.b_7) {
                    crate::tile_controller::set_controller_on(w, Some(&map), bi, k, Some(g));
                }
            }
        }
        if let Some(h) = crate::actions::convert_to_hood(w, c) {
            crate::actions::attach(w, h, g, "hoods_a");
            set_link(w, h, "+0x74", Some(g));
        }
    }
    let hoods: Vec<ObjId> = w.obj(g).child_list("hoods_a").to_vec();
    run.hoods = hoods.len() as i32;
    let hoods_before = gang_split::share_base(hoods_before, run.hoods, FIX_GX16.load(std::sync::atomic::Ordering::Relaxed));
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let (mut a_ids, mut b_ids) = (Vec::new(), Vec::new());
    for &h in &hoods {
        let Some(s) = split_hood(w, h, gidx) else { continue };
        // +0xBC = +0xC0 = 0, the current route deleted, out of +0x13C.
        set_link(w, h, "+0xBC", None);
        set_link(w, h, "+0xC0", None);
        clear_split_current_order(w, h);
        match hood_fate(s, run.free_slots, lt, hf) {
            Fate::Leaves => {
                run.leaving += 1;
                release_member(w, g, h);
            }
            Fate::Successor => {
                crate::actions::detach(w, h);
                a.push(s);
                a_ids.push(h);
            }
            Fate::Breakaway => {
                crate::actions::detach(w, h);
                b.push(s);
                b_ids.push(h);
            }
        }
    }
    run.successor = a.len() as u32;
    run.breakaway = b.len() as u32;
    // The old gang's property; the new gangs' lists are built from it.
    let mut old_tiles = std::mem::take(&mut w.gangs[gi].tiles);
    let explosives = w.tables.constants.start_explosives as u32;
    // 5. Successor in the old slot, then the breakaway in the first free slot.
    let succ = new_gang(w, g, difficulty, explosives, &mut a_ids, &a, &mut old_tiles, gi, None, clock);
    run.successor_gang = succ.is_some();
    if succ.is_none() {
        for h in a_ids.drain(..) {
            release_member(w, g, h);
        }
    }
    // The breakaway's slot: the loop over the free flags (0x6D27B0..0x6D27CE) increments its index once more after
    // the hit, so the slot taken is the first free one **plus one** (run 42 E: disassembly, and the emulated
    // 0x6D1410 on Week 25.011 gang 2 with the presence cleared: slot 3 free, breakaway "slot" 4: no slot pointer
    // written (switch default), its alive byte written at game +0x20C + 4 = the low byte of the player's gang pointer
    // +0x210 (0x10A15830 -> 0x10A15801), gang bits / `+0xF8` = 4). Slot 4 here: the gang is made (draws), its group
    // and its share go to it, but it sits in no slot; the player's pointer is not modelled (`stubs` note).
    // Bug GX9 (docs/BUGS.md): `--fix-bug GX9` takes the first free slot itself.
    // Fan, a game of other than four gangs (run 82 ab): the first free slot itself (the `+ 1` would reach past the
    // slots, or a gang of the game)
    let gx9 = FIX_GX9.load(std::sync::atomic::Ordering::Relaxed) || slots != 4;
    let slot = breakaway_slot(&free, slots, gi, succ.is_some(), gx9);
    let brk = match slot {
        Some(s) => new_gang(w, g, difficulty, explosives, &mut b_ids, &b, &mut old_tiles, s, Some(succ), clock),
        None => None,
    };
    run.breakaway_gang = brk.is_some();
    if brk.is_none() {
        for h in b_ids.drain(..) {
            release_member(w, g, h);
        }
    }
    // 6. Shares (of the hood count before the split).
    let mut vehicles: Vec<ObjId> = w.obj(g).child_list("vehicles").to_vec();
    let mut left_money = match &w.obj(g).data {
        ObjData::Gang(d) => [d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3, d.stock_explosives, d.cash],
        _ => [0; 7],
    };
    if let Some(ng) = succ {
        let pct = gang_split::share_pct(w.obj(ng).child_list("hoods_a").len() as i32, hoods_before);
        if pct != 0 {
            let mut moved: Vec<([u16; 2], bool)> = Vec::new();
            // the breakaway took the successor's slot (`slot1` above): its share goes to lists that are not saved
            let mut lost = crate::world::GangTiles::default();
            let lost_slot = brk.is_some() && slot == Some(gi);
            for li in 0..5 {
                let s = if lost_slot { &mut lost } else { &mut w.gangs[gi].tiles };
                let t = &mut old_tiles;
                let (from, to) = match li {
                    0 => (&mut t.tiles_1dc, &mut s.tiles_1dc),
                    1 => (&mut t.tiles_21c, &mut s.tiles_21c),
                    2 => (&mut t.tiles_1fc, &mut s.tiles_1fc),
                    3 => (&mut t.tiles_23c, &mut s.tiles_23c),
                    _ => (&mut t.tiles_25c, &mut s.tiles_25c),
                };
                let n = gang_split::moved_count(from.len() as i32, pct).max(0) as usize;
                let part: Vec<[u16; 2]> = from.drain(..n.min(from.len())).collect();
                to.extend(part.iter().copied());
                if li == 0 {
                    // the 1DC loop also takes the tile out of the old owner list `+0x21C` (0x4A87E0 twice: old
                    // `+0x1DC` and old `+0x21C`), so the 21C count is read after it (disassembly, run 43 E)
                    old_tiles.tiles_21c.retain(|p| !part.contains(p));
                }
                moved.extend(part.iter().map(|&xy| (xy, li == 1)));
            }
            // each tile handed over gets the successor as controller (virtual `+0xAC`), those of the owner list
            // `+0x21C` as owner (virtual `+0xB4(gang, 0)`). Run 44 E: `Gang_end` below then clears the owner of every
            // tile owned by gang index `+0xF8` = the successor's too, so its `+0x21C` ends empty (emulator succ case)
            share_tiles(w, moved, ng);
            run.vehicles_moved = gang_split::moved_count(vehicles.len() as i32, pct);
            for _ in 0..run.vehicles_moved.max(0) {
                if vehicles.is_empty() {
                    break;
                }
                let k = w.rng.below(vehicles.len() as i32) as usize;
                let v = vehicles.remove(k);
                crate::actions::attach(w, v, ng, "vehicles");
            }
            let mut share = [0u32; 7];
            for (i, v) in left_money.iter_mut().enumerate() {
                share[i] = (i64::from(*v as i32) * i64::from(pct) / 100) as u32;
                *v = v.wrapping_sub(share[i]);
            }
            set_money(w, ng, share, false);
            // ... and the old gang keeps the rest (decompile l.1076-1103: `old -= share`; run 44 E, emulator succ
            // case: retired gang's cash 132276 - 37037 = 95239). The breakaway copies these below.
            set_money(w, g, left_money, false);
        }
    }
    if let Some(ng) = brk {
        let pct = gang_split::share_pct(w.obj(ng).child_list("hoods_a").len() as i32, hoods_before);
        if pct != 0 {
            share_breakaway_tiles(w, ng, std::mem::take(&mut old_tiles));
            // Bug GX1: the original loop stops after one vehicle by using the property-list cursor.
            for v in breakaway_vehicles(&mut vehicles, FIX_GX1.load(std::sync::atomic::Ordering::Relaxed)) {
                crate::actions::attach(w, v, ng, "vehicles");
            }
            set_money(w, ng, left_money, false);
        }
    }
    // Report at the end of 0x6D1410: cash < 0 -> 0x439920 again, else with a successor 0x439830(old, A).
    // The old gang's cash after the successor's share (decompile l.1311); the breakaway gets no report.
    let cash_end = match &w.obj(g).data {
        ObjData::Gang(d) => d.cash as i32,
        _ => cash0,
    };
    if cash_end < 0 {
        news_entry(w, 0x14, crate::world::WeekNews::Bankrupt(g));
    } else if let Some(ng) = succ {
        news_entry(w, 0x13, crate::world::WeekNews::Succession { old: g, heir: ng });
    }
    // Gang_end on the old gang; the old object deleted (virtual +8).
    // Without a successor the slot keeps the ended gang object (property lists freed).
    run.end = Some(gang_end_with(w, g, if succ.is_some() { None } else { Some(gi) }, Some(&old_tiles)));
    if succ.is_some() {
        // Gang virtual +8 = 0x6E0840 (vtable 0x781428): list +0x344 emptied, +0x348 = 0, `+0x24` life bits
        // (`& 0xD7FFFFFF | 0x10000000`), off the map (Entity_unlink_from_map 0x712810 at 0x6E086A); freed (0x4633C0)
        // only when `Game_object_by_id` does not find it, so it stays in the game list +0x24 (run 43 E: emulator
        // succ case, the old gang saved in chunk 15)
        w.unlink_from_map(g);
        retire_gang(w, g);
    } else {
        // 0x6D3785: the full split also reaches Gang_delete when no leader gets an office.
        // Keep the old gang in its slot, but clear the tree owner at +0x348 (0x6E0853).
        set_link(w, g, "tree.+0x4", None);
    }
    w.reindex();
    run.draws = draws_since(seed0, w.rng.seed);
    Some(run)
}

static FIX_GX1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX1 fix used by [`world_succession`]. Original behavior remains the simulation default.
pub fn set_fix_gx1(on: bool) {
    FIX_GX1.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn breakaway_vehicles(vehicles: &mut Vec<ObjId>, fix_gx1: bool) -> Vec<ObjId> {
    if fix_gx1 {
        std::mem::take(vehicles)
    } else if vehicles.is_empty() {
        Vec::new()
    } else {
        vec![vehicles.remove(0)]
    }
}

static FIX_GX9: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX9 fix (docs/BUGS.md): the breakaway gang of 0x6D1410 takes the first free slot, not the one after it
/// (`false`, the default: the original's first free slot + 1, so slot 3 free gives the slot-less "slot 4").
pub fn set_fix_gx9(on: bool) {
    FIX_GX9.store(on, std::sync::atomic::Ordering::Relaxed);
}

static FIX_GX17: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX17 fix (docs/BUGS.md): the hoods of a new gang made by 0x6D1410 get its slot in their gang bits
/// (default off: the original's, they keep the old gang's).
pub fn set_fix_gx17(on: bool) {
    FIX_GX17.store(on, std::sync::atomic::Ordering::Relaxed);
}

static FIX_GX16: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX16 fix (docs/BUGS.md): the shares are taken of all the hoods that are split
/// ([`gang_split::share_base`]).
pub fn set_fix_gx16(on: bool) {
    FIX_GX16.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `GangTree_clear` 0x677B10 on gang `g`'s tree `+0x344`: the root deleted (each node's dtor 0x674840 takes one off
/// its kind's count `+0x394`), `+0x350..+0x38C` and the id counter `+0x34C` zeroed.
fn clear_tree(w: &mut World, g: ObjId) {
    let mut kinds = Vec::new();
    if let ObjData::Gang(d) = &w.obj(g).data {
        if let Some(r) = &d.tree.root {
            node_kinds(r, &mut kinds);
        }
    }
    w.store_tree(g, None, &[]);
    if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
        for k in kinds {
            let k = k as usize;
            if let Some(b) = d.f_394.get_mut(4 * k..4 * k + 4) {
                let c = i32::from_le_bytes(b.try_into().unwrap()).wrapping_sub(1);
                b.copy_from_slice(&c.to_le_bytes());
            }
        }
        d.tree.root = None;
        d.tree.f_350 = [0; 61];
        d.tree.f_34c = 0;
    }
}

/// The old gang after `Gang_end` in 0x6D1410: its virtual `+8` 0x6E0840 keeps it in the game list `+0x24` (chunk
/// 15) with life state 2 (`+0x24` bits 27-29) and its goal tree emptied (0x677B10).
fn retire_gang(w: &mut World, g: ObjId) {
    crate::actions::detach(w, g);
    w.list_remove(crate::world::GameList::Actors, g);
    // 0x677B10 on the tree `+0x344` (run 44 E, emulator succ case); already empty after the qualified path's own call
    clear_tree(w, g);
    // the saved tree names no gang (`+0x348`, the tree's `+4`: emulator None): `Gang_delete` 0x6E0840 (the old
    // gang's vt `+8`) writes `+0x348` = 0 at 0x6E0853, right after 0x677B10 on `+0x344` (run 48 c2, disassembly)
    set_link(w, g, "tree.+0x4", None);
    // the route goes as for every retired Entity (emulator: the saved old gang has none)
    w.obj_mut(g).links.retain(|l| !l.field.starts_with("route."));
    if let Some(c) = w.obj_mut(g).data.civilian_mut() {
        c.base.route = None;
    }
    // life state 3 (`& 0xD7FFFFFF | 0x10000000` of 0x6E0840, then Entity_unlink_from_map's bit; emulator: 3)
    if let Some(a) = w.obj_mut(g).data.actor_mut() {
        a.bits_24b = 3;
    }
    w.tile_people.leave(g);
    // 0x6E0840 last: when no other object has his id (`Game_object_by_id` 0x664E30), the hood-base delete 0x4633C0,
    // whose pointer writes are these (native Scenario 7 week 12: the old boss kept `+0xA4`, an FBI agent)
    if w.obj(g).game_id.and_then(|id| w.lookup_live(id)).is_none_or(|o| o == g) {
        w.obj_mut(g).links.retain(|l| !DELETED_GANG_LINKS.contains(&l.field));
    }
    w.list_add_unique(crate::world::GameList::Objects, g);
}

/// The breakaway's slot: the first free flag (not the old gang's own slot when its successor was made), plus one
/// unless the fix takes the slot itself (GX9). With no free flag the original's loop over them
/// (0x6D27B0..0x6D27CE) runs to the end with its index at 4, so the breakaway is still attempted in "slot 4": with an
/// empty breakaway group the call still makes the fallback office of the remaining property type 10 before it finds
/// no leader (Scenario 5 week 11). A Fan game (`gx9`) has no such slot.
fn breakaway_slot(free: &[bool], slots: usize, gi: usize, succ_made: bool, gx9: bool) -> Option<usize> {
    (0..slots)
        .find(|&i| free[i] && (i != gi || !succ_made))
        .map(|i| if gx9 { i } else { i + 1 })
        .or(if gx9 { None } else { Some(4) })
}

/// The pointers 0x4633C0 (`+0x74`, `+0x78`, `+0xA4`) and its civilian part 0x5DC040 (`+0x68`) zero.
const DELETED_GANG_LINKS: [&str; 4] = ["+0x74", "+0x78", "+0xA4", "+0x68"];

fn node_kinds(n: &formats::save::objects::person::TreeNode, out: &mut Vec<u32>) {
    out.push(n.head.f_04);
    n.children.iter().for_each(|c| node_kinds(c, out));
}

// The slot stores a pointer, not ownership. GX9 can displace a living gang, not just a successor.
fn install_gang_slot(w: &mut World, slot: usize, gang: ObjId) {
    let previous = w.gangs[slot].boss;
    let tiles = std::mem::take(&mut w.gangs[slot].tiles);
    w.gangs[slot].boss = gang;
    w.store_gang_tile_lists(previous, tiles);
}

/// One new gang of 0x6D1410 (successor or breakaway) in slot `slot`: the group's leader ([`pick_leader`]) and an
/// office ([`pick_office`]) are needed; `Gang_ctor` + `Gang_init`(0) (draws), the leader's person copied (0x461300)
/// and deleted, the office leaves the list and goes to the new gang with its tile as HQ `+0x2D0` / `+0x2D6`, the
/// slot's previous gang pointer overwritten without deletion, alive byte 1, the group's hoods join it (`+0x74`, gang bits).
/// `TODO`: the office's linked kind-3 tile (`+0x1DC`), the tiles' controllers (virtual `+0xAC`), 0x6E6F30 /
/// 0x6E7310 / 0x677B40, the hostility virtual `+0x68`.
#[allow(clippy::too_many_arguments)]
fn new_gang(w: &mut World, g: ObjId, difficulty: u8, explosives: u32, ids: &mut Vec<ObjId>, group: &[SplitHood], tiles: &mut crate::world::GangTiles, slot: usize, office_ctrl: Option<Option<ObjId>>, clock: Option<fn() -> u32>) -> Option<ObjId> {
    let li = pick_leader(group);
    let office = pick_office(w, &tiles.tiles_1fc);
    if let Some(o) = office {
        // 0x6D1E0x: the fallback office (no free type-10 tile) is made type 10, before the leader / office test
        let t = tiles.tiles_1fc[o];
        set_tile_b54(w, t[0], t[1], 10);
    }
    let (li, office) = (li?, office?);
    let leader = ids.remove(li);
    let id0 = w.game.city.g_16f4;
    // Fan (run 81 f): the difficulty of the slot the new gang takes (the game's unless the Fan menu chose one)
    let (profile, init) = person_draws(w, crate::gang_difficulty::level_in(&w.gang_difficulty, slot, difficulty));
    let office_xy = tiles.tiles_1fc.remove(office);
    // Gang_init's hostility reads each slot gang's `+0x4B8`; its branch is `GangIsAi(+0xF8)` with `+0xF8` = 0 from
    // `Gang_ctor` (0x6CB2..: set to the slot only after `Gang_init`), i.e. whether **gang 0** is a computer gang,
    // whatever the slot (run 46 E, emulator case `ai0`)
    let p4: [u8; MAX_GANGS] = std::array::from_fn(|k| match w.gangs.get(k).map(|s| &w.obj(s.boss).data) {
        Some(ObjData::Gang(o)) => o.personality[4],
        _ => 0,
    });
    let n = w.gang_bytes();
    let ai: [bool; MAX_GANGS] = std::array::from_fn(|k| k < n && crate::week::gang_is_ai(w, k));
    if ai[0] {
        // 0x6CBE7C: byte `+0x90` of game `+0x24D4 + 4 * (+0xF8)` = 1: gang 0's message log muted
        w.message_log.logs[0].muted = true;
    }
    let money = w.game.settings.g_25a8[6] as i32;
    let layout = w.layout;
    let size = w.map_size();
    let ObjData::Gang(old) = &w.obj(g).data else { return None };
    let mut d = old.clone();
    fresh_gang(&mut d, init.as_ref(), id0, profile, slot, explosives, money, p4, ai, n, layout, clock);
    // FL1 (run 82 ae): the new gang's grids at the city's size on a Fan large city (the old gang's may be a
    // template-size copy)
    size.fit_gang_grids(&mut d);
    if let (Some(a), Some(_)) = (w.assets.as_ref(), init.as_ref()) {
        gang_init_names(&mut d, a, layout);
        gang_set_name(&mut d);
    }
    d.pos_2d0.x = (office_xy[0] as i16);
    d.pos_2d0.y = (office_xy[1] as i16);
    d.pos_2d6.x = (office_xy[0] as i16);
    d.pos_2d6.y = (office_xy[1] as i16);
    // The temporary hood-base's assignment (0x6D2082 / 0x6D294E) copies the leader's queue.
    // It is discarded, but OrderQueue_copy (0x569660) still constructs each queued order.
    temporary_queue_copy(w, leader);
    // The leader's vt +8 retires him (life state 3, game list +0x24), rather than freeing him.
    crate::actions::detach(w, leader);
    crate::actions::retire(w, leader);
    let ng = w.add_object(Class::Gang, ObjData::Gang(d), None);
    // the goal tree's `+4` gang (its own tree object, made by `Gang_ctor`)
    set_link(w, ng, "tree.+0x4", Some(ng));
    // (`slot < 4` in a 4-gang game; any slot of a Fan game of 2..3 / 5..8 gangs, run 82 ab)
    if slot < w.gangs.len() {
        // 0x6D1410 overwrites the slot without destroying its old gang, whoever occupied it. Its people can
        // remain referenced although that gang is no longer a save root (GX9; also run 45 E `slot1`).
        install_gang_slot(w, slot, ng);
        // the slot's property lists are the new gang object's: empty before its office joins (run 45 E `slot1`:
        // the successor's lists are not the breakaway's)
        w.gangs[slot].tiles = Default::default();
        w.game.city.g_20c[slot] = 1;
        w.gangs[slot].tiles.tiles_1fc.push(office_xy);
        // The week's counters `+0x834` / `+0x838` / `+0x83C` and the intel records `+0x5A4` belong to the gang object
        // (`Gang_ctor` 0x6CAB20 and the record constructor 0x6DEC60): the new gang does not go on with the old one's.
        w.gang_week_crimes[slot] = 0;
        w.gang_week_takings[slot] = [0; 2];
        w.gang_intel_node[slot] = [56; crate::gang_slots::MAX_GANGS];
    } else if slot == 4 {
        // bug GX9: the alive byte at game +0x20C + 4 is the low byte of the player's gang pointer +0x210 (run 50 c3:
        // emulator case succ3, 0x10A15830 -> 0x10A15801 inside 0x6D1410; read by `GameEnd_check`, week.rs)
        w.player_ptr_low = Some(1);
    }
    // the gang object's `+0x84` bits 8..11 (`0xF00`, `Gang_init`'s mark-known loop over the gangs): gangs 4..7 in
    // `sim::gang_bits` (Fan, run 82 ab; nothing in a game of up to four gangs)
    crate::gang_bits::hood_know_all(w, ng);
    // run 42 E (decompile of 0x6D1410 l.700-800): the office becomes business type 10 (0x6D27DA), its controller
    // is the new gang (virtual `+0xAC`); its linked tile (`+0x56` / `+0x58`), when of kind 3, leaves the old gang's
    // `+0x1DC` and joins the new gang's `+0x1DC` (0x434F60) with the new gang as controller
    if let Some((bi, k)) = crate::tick::building_attack::save_tile(w, (office_xy[0] as i16), (office_xy[1] as i16)) {
        let mut linked = None;
        if let formats::save::city::TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
            k2.b_54 = 10;
            linked = Some((k2.rec_56.a as i16, k2.rec_56.b as i16));
        }
        let map = w.place_map_shared();
        // run 44 E (disassembly 0x6D2AF1..0x6D2AFC): the breakaway's office gets the **successor** (`[EBP-0x14]`)
        // as controller, not the breakaway (`[EBP-0x18]`), an original slip: the successor's `+0x1FC` then holds
        // both offices (emulator succ case: 2 entries; `office_ctrl` = `Some(successor)` for the breakaway)
        crate::tile_controller::set_controller_on(w, Some(&map), bi, k, office_ctrl.unwrap_or(Some(ng)));
        if let Some((lx, ly)) = linked {
            if let Some((lb, lk)) = crate::tick::building_attack::save_tile(w, lx, ly) {
                if w.game.city.blocks[lb].tiles[lk].base.b_7 == 3 {
                    let xy = crate::tile_controller::list_pos(w, lb, lk);
                    tiles.tiles_1dc.retain(|t| *t != xy);
                    tiles.tiles_21c.retain(|t| *t != xy);
                    // 0x434F60 on the new gang's `+0x1DC` (disassembly 0x6D2587 / 0x6D2B9B; run 44 E, was `+0x21C`)
                    if let Some(st) = w.gangs.get_mut(slot) {
                        if !st.tiles.tiles_1dc.contains(&xy) {
                            st.tiles.tiles_1dc.push(xy);
                        }
                    }
                    crate::tile_controller::set_controller_on(w, Some(&map), lb, lk, Some(ng));
                }
            }
        }
    }
    // The successor (0x6D25BC..0x6D263C) and breakaway (0x6D2BD9..0x6D2C6E) loops change the gang link
    // but not the gang bits. For the breakaway these can now disagree (GX17; sweep 430, seeds 437 and 458).
    let fix = FIX_GX17.load(std::sync::atomic::Ordering::Relaxed);
    for &h in ids.iter() {
        crate::actions::attach(w, h, ng, "hoods_a");
        set_link(w, h, "+0x74", Some(ng));
        if let Some(hb) = crate::actions::hb_mut(&mut w.obj_mut(h).data) {
            hb.flags = member_gang_bits(hb.flags, slot, fix);
        }
    }
    Some(ng)
}

/// A split gang member's flag word `+0x84` after 0x6D1410 put him into the new gang in `slot`: unchanged in the
/// original (GX17), the slot's index in the gang bits with the fix.
fn member_gang_bits(flags: u32, slot: usize, fix_gx17: bool) -> u32 {
    if fix_gx17 {
        (flags & !0x1F) | (slot as u32 & 0x1F)
    } else {
        flags
    }
}

/// The split loop deletes the current order (+0x54), not the queued orders (+0x88).
fn clear_split_current_order(w: &mut World, hood: ObjId) {
    if let Some(c) = w.obj_mut(hood).data.civilian_mut() {
        c.base.route = None;
    }
    w.obj_mut(hood).links.retain(|l| !l.field.starts_with("route."));
}

fn temporary_queue_copy(w: &mut World, leader: ObjId) {
    let queued = w.obj(leader).data.hood_base().map_or(0, |h| h.routes.len());
    w.order_serial = w.order_serial.wrapping_add(queued as i16);
}

/// The breakaway takes each list in turn (0x6D1410), using the controller setter even for the owner list
/// (run 45 E, case `brk`). A controller change can also transfer ownership. In particular, the old +0x1DC
/// tiles then lead the remaining +0x21C tiles in the new owner's list (sweep 430, seeds 437 and 458).
fn share_breakaway_tiles(w: &mut World, ng: ObjId, mut old: crate::world::GangTiles) {
    use crate::world::GangTiles;
    let give = |w: &mut World, list: Vec<[u16; 2]>, pick: fn(&mut GangTiles) -> &mut Vec<[u16; 2]>| {
        // No saved property lists for GX9's out-of-range gang, but still change the controllers.
        if let Some(dst) = w.gang_tile_lists_mut(ng) {
            pick(dst).extend_from_slice(&list);
        }
        share_tiles(w, list.into_iter().map(|xy| (xy, false)), ng);
    };
    give(w, old.tiles_1dc, |t| &mut t.tiles_1dc);
    // The old lists are local during succession, so set_owner cannot remove these entries itself.
    if let Some(dst) = w.gang_tile_lists(ng) {
        old.tiles_21c.retain(|xy| !dst.tiles_21c.contains(xy));
    }
    give(w, old.tiles_21c, |t| &mut t.tiles_21c);
    give(w, old.tiles_1fc, |t| &mut t.tiles_1fc);
    give(w, old.tiles_23c, |t| &mut t.tiles_23c);
    give(w, old.tiles_25c, |t| &mut t.tiles_25c);
}

/// The tiles handed to a new gang by 0x6D1410: `(list position, owner list)`: owner list -> `+0xB4(gang, 0)`
/// ([`crate::tile_controller::set_owner`]), else `+0xAC(gang)` ([`crate::tile_controller::set_controller_on`]).
fn share_tiles(w: &mut World, tiles: impl IntoIterator<Item = ([u16; 2], bool)>, ng: ObjId) {
    let map = w.place_map_shared();
    for (xy, owner) in tiles {
        let Some((bi, k)) = crate::tick::building_attack::save_tile(w, (xy[0] as i16), (xy[1] as i16)) else { continue };
        if owner {
            crate::tile_controller::set_owner(w, bi, k, Some(ng));
        } else {
            crate::tile_controller::set_controller_on(w, Some(&map), bi, k, Some(ng));
        }
    }
}

/// Released (vtable `+0x108`, [`crate::actions::release`]): `+0x74` none, the old gang kept in `+0x78`.
fn release_member(w: &mut World, g: ObjId, h: ObjId) {
    // a lieutenant / gangster is released as a plain-hood copy (`actions::release`); the retired object keeps
    // `+0x78` NULL (run 42 E: emulated `Gang_end` 0x6E01B0 on Week 25.011 gang 1, field compare of `Game_save`:
    // 10 lieutenants and 1 gangster, the copies on the for-hire list have `+0x78` = the gang)
    let converted = matches!(w.obj(h).class, crate::world::Class::T1F | crate::world::Class::T1C);
    crate::actions::release(w, g, h);
    // a member that was not alive was retired by the release (vtable `+8` cleared `+0x74` / `+0x78`): the original
    // does not name the gang again on it (native comparison of a torched own HQ, exact-orders lane)
    if crate::fix_refs::state(w, h) == 0 {
        set_link(w, h, "+0x74", None);
        if !converted {
            set_link(w, h, "+0x78", Some(g));
        }
    }
}

fn set_link(w: &mut World, id: ObjId, field: &'static str, target: Option<ObjId>) {
    crate::patrol::officer::set_link(w, id, field, target);
}

/// The office of a new gang (0x6D1D8x..0x6D1E1A): the first tile of `+0x1FC` with state 0 (vt `+0xC8`: kinds 2 / 4
/// vtables 0x781600 / 0x781B58 both `Building_state` 0x5268B0 = `+0x38 & 7`) and business type `+0x54` = 10, else
/// the first one with state 0, made type 10 (byte `+0x54` = 10, set by [`new_gang`]); no such tile: no office, the new
/// gang is not made (run 48 c2; was "the first tile, busy or not").
fn pick_office(w: &World, tiles: &[[u16; 2]]) -> Option<usize> {
    let free = |t: &[u16; 2]| tile_state(w, t[0], t[1]) == Some(0);
    tiles
        .iter()
        .position(|t| free(t) && tile_b54(w, t[0], t[1]) == Some(10))
        .or_else(|| tiles.iter().position(free))
}

/// State (`Building_state` 0x5268B0, `+0x38 & 7`) of the kind-2 / kind-4 tile at (x, y).
fn tile_state(w: &World, x: u16, y: u16) -> Option<u8> {
    use formats::save::city::TileBody;
    let t = map_tile(w, x, y)?;
    match &t.body {
        TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } => Some(building.bits_38_a & 7),
        _ => None,
    }
}

/// Business type `+0x54` of the kind-2 / kind-4 tile at (x, y).
fn tile_b54(w: &World, x: u16, y: u16) -> Option<u8> {
    use formats::save::city::TileBody;
    let t = map_tile(w, x, y)?;
    match &t.body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => Some(k2.b_54),
        _ => None,
    }
}

/// `Map_tile_at` 0x664D50 (run 34 AC: by the block's pointers, not the tiles' position bytes).
fn map_tile(w: &World, x: u16, y: u16) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let (x, y) = (usize::from(x), usize::from(y));
    c.blocks.get((y / 5) * c.blocks_w as usize + x / 5)?.tiles.get((y % 5) * 5 + x % 5)
}

/// Sets the business type `+0x54` of the kind-2 / kind-4 tile at (x, y) (the office fallback of 0x6D1410).
fn set_tile_b54(w: &mut World, x: u16, y: u16, v: u8) {
    use formats::save::city::TileBody;
    let c = &mut w.game.city;
    let (x, y) = (usize::from(x), usize::from(y));
    let bw = c.blocks_w as usize;
    if let Some(t) = c.blocks.get_mut((y / 5) * bw + x / 5).and_then(|b| b.tiles.get_mut((y % 5) * 5 + x % 5)) {
        if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = &mut t.body {
            k2.b_54 = v;
        }
    }
}

/// `Gang_ctor` 0x6CAB20 + `Gang_init` 0x6CBE10(0) draws ([`gang_profile`], [`crate::person::hoodbase_init`] with the
/// World's person kit); returns the profile index and the `HoodBase_init` record (`None` without assets).
fn person_draws(w: &mut World, difficulty: u8) -> (u8, Option<crate::person::HoodBaseInit>) {
    let mut rng = w.rng;
    let profile = gang_profile(difficulty, &mut rng);
    w.rng = rng;
    let (Some(assets), Some(mut kit)) = (w.assets.clone(), w.person_kit()) else { return (profile, None) };
    let views = assets.views();
    let init = {
        let (ic, nick) = (kit.illegal, kit.nicknames);
        let mut pw = kit.person_world(&views);
        crate::person::hoodbase_init(&mut pw, 0x1E, &ic, nick, Some(0x6A), |_, _, _| 0, &mut rng)
    };
    // `Person_init` 0x4A4380 (at 0x4A43D1): a new route, `Order_ctor` 0x568670 takes one order serial (run 43 E:
    // emulator X568670 probe of the succ case, one per new gang); the gang is saved without it, as the emulator's
    // save of the succ case (whole-save compare, 0 differences): only the serial is observable (run 49 c2)
    w.order_serial = w.order_serial.wrapping_add(1);
    w.rng = rng;
    w.store_person_kit(&kit);
    (profile, Some(init))
}

/// The end of `Gang_init` 0x6CBE10 without a player record (0x6CC0FE..): the names of the person `HoodBase_init`
/// drew, `Name_get` 0x58DEC0 through the HoodBase getters 0x461A90 (first name: index `+0x3C`, kind 1), 0x461AC0
/// (surname: `+0x3D`, kind 2) and 0x461AF0 (nickname: `+0x70`, kind 3), group `+0x28` bits 1-4, sex bit 0, copied
/// with `strcpy` to `+0x7F4`, `+0x802`, `+0x810` in that order (run 45 E, emulator case `succ`: "Charlton" "Kaplan"
/// "The Hill"). A name longer than 13 bytes runs on into the next field, as the original's copies do (the
/// nickname into `+0x81E..`: [`names_image`]; run 46 E: no shipped name is longer than 12 bytes).
fn gang_init_names(d: &mut formats::save::objects::person::Gang, a: &crate::world::GameAssets, layout: formats::save::header::Layout) {
    let act = &d.base.base.base.base;
    let Some((sex, group)) = crate::new_game::sex_and_group(layout, act) else { return };
    let (face, part, nick) = (act.face, act.face_part, d.base.nickname);
    let (f, sn, n) = (a.name_get(face, group, 1, sex), a.name_get(part, group, 2, sex), a.name_get(nick, group, 3, sex));
    gang_init_names_from(d, [f, sn, n], true);
}

/// The three `strcpy`s of `Gang_init` for the strings `[first name, surname, nickname]` (`None` = no string, copies
/// an empty one); shared with the new-city path (`new_city::gangs::gang_names`, run 46 E2: the same function builds
/// those names).
pub(crate) fn gang_init_names_from(d: &mut formats::save::objects::person::Gang, names: [Option<&[u8]>; 3], keep_hostility: bool) {
    // a fresh object: `Gang_ctor` 0x6CB2AE writes byte 0 of each name; the bytes after a name's NUL are the new
    // allocation's (zero in the emulator, run 45 E case `slot1`; heap garbage in the real game, not reproducible: zero kept, run 49 c2)
    let mut img = names_image(d);
    // `d` holds the old gang's data: the names start as the fresh object's (zero)
    strcpy_names(&mut img, names);
    // 0x6D1410 copies the old gang's `+0x81E..+0x821` over the new gang's after `Gang_init` (in `fresh_gang`)
    // (`keep_hostility`; the new-city path has no such copy, so a long nickname's run-on stays there)
    let dh = d.diplomacy_hostility;
    set_names_image(d, &img);
    if keep_hostility {
        d.diplomacy_hostility = dh;
    }
}

/// The three `strcpy`s into the names image `+0x7F4..` (first at 0, surname at 14, nickname at 28), from zero bytes.
fn strcpy_names(img: &mut [u8; 0x3C], names: [Option<&[u8]>; 3]) {
    img[..42].fill(0);
    for (at, name) in [0usize, 14, 28].into_iter().zip(names) {
        strcpy(img, at, name.unwrap_or(&[]));
    }
}

/// `strcpy(img + at, s)` cut at the image's end (the original has no bound; run 46 E: no shipped name is longer than
/// 12 bytes, `r42e_gang_end::r46e_name_lengths`, so only a modded `Names.dat` gets here).
fn strcpy(img: &mut [u8], at: usize, s: &[u8]) {
    let n = s.len().min(img.len() - 1 - at);
    img[at..at + n].copy_from_slice(&s[..n]);
    img[at + n] = 0;
}

/// The NUL-terminated string at `img[at..]` (to the image's end without a NUL).
fn cstr_at(img: &[u8], at: usize) -> &[u8] {
    let b = &img[at.min(img.len())..];
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

/// The gang's bytes `+0x7F4..+0x830` in the original's layout: first name, surname, nickname (14 bytes each),
/// `+0x81E` diplomacy hostility, `+0x822` two bytes not saved (0 here), `+0x824` `f_824`, `+0x828` `ai_hire_mask`,
/// `+0x82C` `f_82c` (0x844-byte object). A name longer than 13 bytes runs on into the next field (`strcpy`), the
/// last one into the fields after the nickname: the image holds them up to `+0x830`. Run 47 J: that is every name
/// a `Names.dat` record can hold (char[32], so at most 31 bytes and the NUL: a nickname ends by `+0x82F`); only a
/// record of 32 bytes without a NUL (none shipped, a broken file) would read on into the bytes after it and past
/// `+0x830`; not followed (cut).
fn names_image(d: &formats::save::objects::person::Gang) -> [u8; 0x3C] {
    let mut img = [0u8; 0x3C];
    img[..14].copy_from_slice(&d.first_name);
    img[14..28].copy_from_slice(&d.second_name);
    img[28..42].copy_from_slice(&d.nick_name);
    img[42..46].copy_from_slice(&d.diplomacy_hostility.to_le_bytes());
    img[48..52].copy_from_slice(&d.f_824.to_le_bytes());
    img[52..56].copy_from_slice(&d.ai_hire_mask.to_le_bytes());
    img[56..60].copy_from_slice(&d.f_82c.to_le_bytes());
    img
}

fn set_names_image(d: &mut formats::save::objects::person::Gang, img: &[u8; 0x3C]) {
    let u = |at: usize| u32::from_le_bytes(img[at..at + 4].try_into().unwrap());
    d.first_name.copy_from_slice(&img[..14]);
    d.second_name.copy_from_slice(&img[14..28]);
    d.nick_name.copy_from_slice(&img[28..42]);
    d.diplomacy_hostility = crate::gang_slots::GangBytes::from_u32(u(42));
    d.f_824 = u(48);
    d.ai_hire_mask = u(52);
    d.f_82c = u(56);
}

/// `Gang_set_name` 0x46C010(gang, 0) as 0x6D1410 calls it for each new gang: `wsprintf("%s", vt +0x70(0xF))` =
/// the first name `+0x7F4` (0x6DE960), bytes 1 / 2 set to '.' / ' ', then `wsprintf(buf + 3, "%s", vt +0x74(0xF))`
/// = the surname `+0x802` (0x6DE970); `strcpy` to the short name `+0x2BC` (with a name argument: that string).
/// Run 46 E: nothing is cut. The surname is read to its NUL, so a 14-byte surname runs on into the nickname; the
/// `strcpy` of more than 19 bytes runs on from `+0x2BC` (20 bytes) into the HQ positions `+0x2D0` / `+0x2D6` (whose
/// x / y 0x6D1410 sets right after, so only their bytes `+4` / `+5` keep it). Cut at `+0x2DC`; shipped names give at
/// most 15 bytes. Run 47 J (disassembly 0x46C010): the buffer is the 40-byte local (`SUB ESP,0x28`), followed by the
/// return address, the gang argument and the name argument (read again after the `wsprintf`s); a `wsprintf` that
/// writes more than 40 bytes (a first name read with run-on of 40+ characters, or "F. " and a surname read of 37+)
/// smashes the return address (the original crashes), and a short name of 32..39 characters overwrites the gang's
/// list head `+0x2DC` (gang_week.md: walked and freed when the gang is out), memory the port does not have. Both
/// need names longer than any shipped one (a surname of 29+ characters, or 14+ with a nickname of 15+): not
/// followed, the cut stays.
pub(crate) fn gang_set_name(d: &mut formats::save::objects::person::Gang) {
    let names = names_image(d);
    let s = short_name(cstr_at(&names, 0), cstr_at(&names, 14));
    let mut img = [0u8; 32];
    img[..20].copy_from_slice(&d.f_2bc);
    for (at, p) in [(20, &d.pos_2d0), (26, &d.pos_2d6)] {
        img[at..at + 2].copy_from_slice(&p.x.to_le_bytes());
        img[at + 2..at + 4].copy_from_slice(&p.y.to_le_bytes());
        img[at + 4] = p.f_4;
        img[at + 5] = p.f_5;
    }
    strcpy(&mut img, 0, &s);
    d.f_2bc.copy_from_slice(&img[..20]);
    for (at, p) in [(20, &mut d.pos_2d0), (26, &mut d.pos_2d6)] {
        p.x = i16::from_le_bytes([img[at], img[at + 1]]);
        p.y = i16::from_le_bytes([img[at + 2], img[at + 3]]);
        p.f_4 = img[at + 4];
        p.f_5 = img[at + 5];
    }
}

/// The string `Gang_set_name` builds from two NUL-terminated names (without the NUL): "F. Surname"; an empty first
/// name gives "" (its NUL stays at byte 0).
fn short_name(first: &[u8], second: &[u8]) -> Vec<u8> {
    let cstr = |b: &[u8]| b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec();
    let f = cstr(first);
    if f.is_empty() {
        return Vec::new();
    }
    let mut buf = vec![f[0], b'.', b' '];
    buf.extend(cstr(second));
    buf
}

/// `Gang_init` 0x6CBE10's hostility towards gang k = 0..3 (through the setter 0x6DF6C0, at least 0x6A), `own` = the
/// new gang's `+0x4B8` after the branch, `p4[k]` = slot k's gang's `+0x4B8`: `((own + p4[k]) / 0x7E) * 0x21 + 0x7A`
/// (IDIV quotient, `IMUL CL` in 8 bits), except 0x7A towards an AI gang when gang 0 is AI (the AI branch 0x6CBE7C).
fn init_hostility(own: u8, p4: [u8; MAX_GANGS], ai: [bool; MAX_GANGS], n: usize) -> [u8; MAX_GANGS] {
    std::array::from_fn(|k| {
        if k >= n {
            return 0;
        }
        let v = if ai[0] && ai[k] {
            0x7A
        } else {
            let q = ((u32::from(own) + u32::from(p4[k])) / 0x7E) as u8;
            q.wrapping_mul(0x21).wrapping_add(0x7A)
        };
        crate::gang_ai::set_gang_hostility(i32::from(v))
    })
}

/// Stance and stance weight of `Gang_init` 0x6CBE10 for a hostility byte (thresholds 0x7B / 0x9C / 0xBD / 0xDE).
fn init_stance(h: u8) -> (u8, u8) {
    match h {
        0..=0x7A => (1, 2),
        0x7B..=0x9B => (1, 7),
        0x9C..=0xBC => (2, 0xC),
        0xBD..=0xDD => (3, 0x11),
        _ => (4, 0x16),
    }
}

/// The new gang object's fields (run 43 E, emulator succession case `succ`): `Gang_ctor` 0x6CAB20 (stocks, cash,
/// incomes, records, AI fields, `+0x394`, `+0x2BC`, the grids zero; `+0x824` = `GetTickCount()`, 1000 in the
/// emulator; an empty goal tree; personality row `profile`), then `Gang_init`(0) on it: the `HoodBase_init` person
/// `init`; `+0xF8` is still 0, so `ai[0]` (gang 0 a computer gang) picks the branch: human: `+0x4B8` = 0x7E and the
/// hostility towards gang k = `((0x7E + gang k +0x4B8) / 0x7E) * 0x21 + 0x7A`; AI (run 46 E): `+0x4B8` stays the
/// profile's, 0x7A towards the AI gangs, the formula with the profile's value towards the human gangs; through the
/// setter 0x6DF6C0; attitudes 0; `+0x490..` 0x7F;
/// stance / offer / last stance / weight from that hostility; cash = game `+0x25C0`, allowance half of it. Then
/// 0x6D1410: `+0x54` = 0, kind 0x1E, `+0x24 &= 0xC7FFFFFF`, gang bits and `+0xF8` = slot, hostility to the own slot
/// = 0 (floor 0x6A), goal tree root 0x31, `+0x340` = START_EXPLOSIVES; the stances `+0x4BB..+0x4BE` and
/// `+0x81E..+0x821` copied from the old gang (`d` holds the old gang's data on entry).
///
/// **The leader's person is not copied**: the `HoodBase_copy_from` 0x461300 call at 0x6D2082 copies into a stack
/// temporary built from the new gang (inlined copy-ctor 0x6D1F8F..0x6D2074, destroyed by 0x6D2659), so the new gang
/// keeps the random person of `Gang_init` (emulator: face, hostility, nickname, loyalty are not the leader's).
/// The names: [`gang_init_names`], [`gang_set_name`]; `HoodBase_mark_known` of `Gang_init`: `+0x84` bits 8-11 (run 45 E).
#[allow(clippy::too_many_arguments)]
fn fresh_gang(
    d: &mut formats::save::objects::person::Gang,
    init: Option<&crate::person::HoodBaseInit>,
    id: u32,
    profile: u8,
    slot: usize,
    explosives: u32,
    money: i32,
    p4: [u8; MAX_GANGS],
    ai: [bool; MAX_GANGS],
    n: usize,
    layout: formats::save::header::Layout,
    clock: Option<fn() -> u32>,
) {
    let old_stance = d.stance;
    let old_dh = d.diplomacy_hostility;
    // Gang_ctor
    d.personality = crate::gang_ai::PERSONALITIES[usize::from(profile) % 24];
    d.lawyer_weeks = 0;
    d.size = 1; // `Gang_size` after the root is set: the gang alone (its hoods join later)
    d.legal_income = 0;
    d.illegal_income = 0;
    d.other_income = 0;
    d.wages = 0;
    d.f_500 = 0;
    d.f_504 = 0;
    d.f_508 = 0;
    d.tax = 0;
    d.tax_paid = 0;
    if let Some(x) = &mut d.wage_mode.0 {
        *x = 0;
    }
    d.stock_weapon10 = 0;
    d.stock_weapon9 = 0;
    d.stock_weapon2 = 0;
    d.stock_weapon1 = 0;
    d.stock_weapon3 = 0;
    d.ai_power = Default::default();
    d.hostility_memory = [0; 16];
    d.f_520 = 0;
    d.f_524 = 0;
    d.running_for_mayor = 0;
    d.f_4cc = 0;
    d.out_of_game = 0;
    d.f_4d0 = 0;
    d.record_blocks = 0;
    d.record_size = 0;
    d.record_net_worth = 0;
    d.record_income = 0;
    d.f_4ec = 0;
    d.ai_wants_car = 0;
    d.f_590 = 0;
    // Gang_ctor 0x6CB406..0x6CB411: GetTickCount, 1000 under the emulator's stub
    d.f_824 = clock.map_or(1000, |c| c());
    d.f_394 = [0; 0xF4];
    d.f_2bc = [0; 20];
    d.ai_hire_mask = 0;
    d.f_82c = 0;
    if let Some(x) = &mut d.hidden_tax.0 {
        *x = 0;
    }
    for grid in [&mut d.grid_a, &mut d.grid_b, &mut d.grid_c] {
        grid.data.iter_mut().for_each(|x| *x = 0);
    }
    d.pairs.clear();
    // Gang_init(0): HoodBase_init's person
    if let Some(init) = init {
        let ci = &init.civilian;
        let hb = &mut d.base;
        hb.bits_a0 = 0;
        hb.nickname = init.b70;
        hb.suspicion = 0;
        hb.wage_paid = 0;
        hb.wage_demanded = 0;
        hb.intelligence = init.b80;
        hb.loyalty = init.loyalty;
        hb.f_98 = 15; // `HoodBase_ctor` 0x460209 (`+0x98` = 0xF); `HoodBase_init` leaves it (run 45 E)
        hb.f_9d = 0;
        hb.f_a8 = 0;
        hb.routes.clear();
        let c = &mut hb.base;
        c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
        c.f_60 = ci.facing;
        c.street_kind = if ci.pos.is_some() { 0x29 } else { 0x36 };
        c.bits_64 = [0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 0]; // `Civilian_ctor` 0x5D1D20: +0x64 bits 3 / 4 and 19 set, 0..2 / 5..18 / 20..23 cleared (as the emulator's)
        let p = &mut c.base;
        p.f_58 = 0;
        p.anim = 0;
        p.route = None;
        let a = &mut p.base;
        a.base.f_0c = 0;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        a.base.f_10 = 0;
        a.base.f_11 = 0;
        let (px, py) = ci.pos.unwrap_or((0, 0));
        a.base.pos.x = px;
        a.base.pos.y = py;
        a.base.pos.f_4 = 0x30;
        a.base.pos.f_5 = 0x30;
        a.tick_counter = ci.actor.b44;
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(init.fear);
        a.attitude = crate::gang_slots::GangBytes::from_u32(0);
        a.face = init.face.0;
        a.face_part = init.face.1;
        let (hx, hy) = ci.home.unwrap_or((0, 0));
        a.f_3e = crate::map_size::coord(hx);
        a.f_3f = crate::map_size::coord(hy);
        a.f_4c = 0;
        a.bits_24.0.iter_mut().for_each(|b| *b = 0);
        crate::new_city::gangs::set_body_bits(d, layout, init.body, init.flags);
    }
    // bits 8-11: `Gang_init`'s per-gang loop (k = 0..3, 0x6CBEF0..0x6CBFB7) calls `HoodBase_mark_known(k)` 0x4615A0
    // (`+0x84 |= 0x100 << k`) after `HoodBase_init` cleared them (run 45 E; emulator 0xF02 in slot 2)
    d.base.flags = 0xF00 | slot as u32;
    d.base.base.base.base.game_id = id;
    d.base.base.base.base.base.kind = 0x1E;
    d.base.base.base.base.bits_24b = 0;
    // the branch on `GangIsAi(+0xF8 = 0)` (0x6CBE2C): human: `+0x4B8` = 0x7E, every gang by the formula; AI
    // (0x6CBE7C, run 46 E case `ai0`): `+0x4B8` keeps `Gang_ctor`'s profile value, the AI gangs get 0x7A, the human
    // gangs the formula with that own value
    if !ai[0] {
        d.personality[4] = 0x7E;
    }
    // (Fan, run 82 ab: over the `n` = `World::gang_bytes` gangs in play; the original's four in a 4-gang game)
    let mut host = init_hostility(d.personality[4], p4, ai, n);
    let (mut st, mut wt) = ([0u8; MAX_GANGS], [0u8; MAX_GANGS]);
    for k in 0..n {
        (st[k], wt[k]) = init_stance(host[k]);
    }
    d.f_490 = crate::gang_slots::GangBytes::ZERO;
    for k in 0..n {
        d.f_490[k] = 0x7F;
    }
    d.diplomacy_offer = crate::gang_slots::GangBytes::from_le_bytes(st);
    d.last_stance = crate::gang_slots::GangBytes::from_le_bytes(st);
    d.stance_weight = crate::gang_slots::GangBytes::from_le_bytes(wt);
    d.cash = money as u32;
    d.allowance = (money / 2) as u32;
    // 0x6D1410
    if slot < n {
        host[slot] = crate::gang_ai::set_gang_hostility(0);
    }
    d.base.base.base.base.hostility = crate::gang_slots::GangBytes::from_le_bytes(host);
    // the breakaway "slot 4" (bug GX9): nothing is written (run 48 c2; was fear byte 0): the gang's vt `+0x68`
    // 0x6DF6C0 clamps and calls `Actor_set_hostility` 0x5A2C50, which writes `+0x18 + g` only for g 0..3
    // (0x5A2C57..0x5A2C68, else straight to the return 0x5A2CBE)
    d.gang_index = slot as u8;
    d.stock_explosives = explosives;
    d.stance = old_stance;
    d.diplomacy_hostility = old_dh;
    let mut t = crate::gang_ai_tree::GoalTree { root: None, present: [0; 61], next_id: 0, counts: [0; 61] };
    t.set_root(0x31);
    d.tree.root = t.root.as_ref().map(crate::gang_ai_turn::tree_node);
    d.tree.f_350.copy_from_slice(&t.present);
    d.tree.f_34c = t.next_id;
    for (k, c) in t.counts.iter().enumerate() {
        d.f_394[4 * k..4 * k + 4].copy_from_slice(&c.to_le_bytes());
    }
}

/// The six stock values `+0x32C..+0x340` and the cash of a new gang: the successor's are **set** to its share
/// (0x6D1410 decompile: `new[0xCB..0xD0] = pct * old / 100`, the old keeps the rest; this overwrites the
/// START_EXPLOSIVES of `Gang_init`), the breakaway gets the rest copied (run 48 c2; every caller passes
/// `add = false`).
fn set_money(w: &mut World, ng: ObjId, v: [u32; 7], add: bool) {
    let ObjData::Gang(d) = &mut w.obj_mut(ng).data else { return };
    let slots = [&mut d.stock_weapon10, &mut d.stock_weapon9, &mut d.stock_weapon2, &mut d.stock_weapon1, &mut d.stock_weapon3, &mut d.stock_explosives];
    for (s, x) in slots.into_iter().zip(v) {
        *s = if add { s.wrapping_add(x) } else { x };
    }
    // run 43 E (decompile l.1076-1103 / 1303-1309, emulator): only the stocks and the cash; the allowance stays
    // `Gang_init`'s half of game `+0x25C0`
    d.cash = v[6];
}

/// What [`gang_end`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GangEnd {
    pub released: u32,
    pub vehicles_removed: u32,
    pub recruits_dropped: u32,
}

/// `Gang_end` 0x6E01B0 (no draws): the accountant `+0x488` and lawyer `+0x48C` released (vtable `+0x108`);
/// lieutenants `+0xFC`, `+0x11C` and gangsters `+0x1BC` out and released; the vehicles `+0x19C` deleted; the
/// property lists freed (here: the slot's lists, when `slot` is given); hoods `+0x13C`, `+0x15C` out and
/// released; recruits `+0x27C` dropped (list nodes only). Run 40 B: the controller lists and the kind 1..10 tile scan
/// (`tile_controller::gang_end_lists` / `gang_end_scan`) when the slot keeps the ended gang. `TODO`: list `+0x17C`;
/// the scan with a successor in the slot.
pub fn gang_end(w: &mut World, g: ObjId, slot: Option<usize>) -> GangEnd {
    gang_end_with(w, g, slot, None)
}

/// [`gang_end`] with the old gang's own property lists given (0x6D1410: they were taken out of the slot, which the
/// successor holds now): its tiles that it still controls get none ([`crate::tile_controller::gang_end_tiles`]).
fn gang_end_with(w: &mut World, g: ObjId, _slot: Option<usize>, own: Option<&crate::world::GangTiles>) -> GangEnd {
    if let Some(tiles) = own {
        w.store_gang_tile_lists(g, tiles.clone());
    }
    let mut r = GangEnd::default();
    for field in ["t1a", "t1b", "t1f_a", "t1f_b", "t1c"] {
        for p in w.obj(g).child_list(field).to_vec() {
            release_member(w, g, p);
            r.released += 1;
        }
    }
    for v in w.obj(g).child_list("vehicles").to_vec() {
        // List_remove from +0x19C, the passenger list +0x28 freed, vtable +8 0x618CD0: retired into game list
        // +0x24, not freed (run 15 vehicle15, was `remove_object`)
        crate::vehicle_retire::retire_vehicle(w, v, true);
        r.vehicles_removed += 1;
    }
    // 0x6E03B4..0x6E0611 frees the four controller lists, not the owner list +0x21C.
    // These belong to the gang object even after a successor takes its player slot.
    // The map scan below removes actual owned tiles; stale entries for other owners survive.
    crate::tile_controller::gang_end_lists(w, g);
    for field in ["hoods_a", "hoods_b"] {
        for p in w.obj(g).child_list(field).to_vec() {
            release_member(w, g, p);
            r.released += 1;
        }
    }
    // recruits +0x27C: only the list nodes are freed (0x4867F0(1) per node, then the list zeroed); the people keep
    // their `+0x84` and are not put in game list +0x124 (run 40 B: sadasd.01 week 64, the 29 recruits of the ended
    // gang 2 were not among the original's people for hire; emulator dump of game +0x124)
    for c in w.obj(g).child_list("any").to_vec() {
        crate::actions::detach(w, c);
        r.recruits_dropped += 1;
    }
    // every kind 1..10 tile owned by the gang's index loses its owner, bit `+0x28` cleared (run 40 B). Also with a
    // successor (run 41 b, decompile of 0x6D1410): the successor gets the old slot's index `+0xF8` and its share
    // of the tiles (owner virtual `+0xB4`, controller `+0xAC`) before `Gang_end` runs on the old gang, and the scan
    // tests the owner's index (0x61FCA0), not the object: the successor's tiles lose their owner and its `+0x28` bit
    // too (an original slip, reproduced). Emulator: the `succ` field compare (tests/r42e_gang_end.rs `show_succ`,
    // Week 25.011 gang 2 with successor + breakaway, run 45 E: 0 differences; re-run run 49 c).
    {
        let gi = crate::actions::gang_index(w, g);
        crate::tile_controller::gang_end_scan(w, gi);
    }
    // the captive list +0x17C last (run 41 b, decompile of 0x6E01B0): every record leaves the list (0x6E8690, the
    // node to the free pool; the record itself is not freed) and gets `Captive_release` 0x4A7CD0 (record +0x55 = 1,
    // the victim's +0x84 bits 0x80 / 0x80000 cleared), also for a record released already. Emulator: the `cap`
    // field compare (tests/r42e_gang_end.rs `show_cap`, records +0x55 = 0 and 1, run 42 E: 0 differences; re-run
    // run 49 c).
    end_captives(w, g);
    w.reindex();
    r
}

/// The `+0x17C` loop at the end of `Gang_end` 0x6E01B0 (see [`gang_end`]); returns the number of records.
fn end_captives(w: &mut World, g: ObjId) -> usize {
    let n = match &w.obj(g).data {
        ObjData::Gang(d) => d.paths.len(),
        _ => return 0,
    };
    for k in 0..n {
        let victim = w.obj(g).links.iter().find(|l| l.field == "paths.+0x4" && l.at[0] == k as u32).and_then(|l| l.target.obj());
        if let Some(h) = victim.and_then(|v| crate::tick::people::hood_base_mut(&mut w.obj_mut(v).data)) {
            h.flags &= !0x8_0080;
        }
    }
    let o = w.obj_mut(g);
    o.links.retain(|l| !l.field.starts_with("paths."));
    if let ObjData::Gang(d) = &mut o.data {
        d.paths.clear();
    }
    n
}

/// A recruit of `+0x27C` leaves the list; one without a gang (`+0x74` none) gets `+0x84 = (& ~0x10) | 0xF` and
/// goes back for hire (0x434960; game list `+0x124`).
fn drop_recruit(w: &mut World, c: ObjId) {
    let free = w.obj(c).link("+0x74").and_then(|r| r.obj()).is_none();
    crate::actions::detach(w, c);
    if free {
        if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(c).data) {
            h.flags = (h.flags & !0x10) | 0xF;
        }
        w.list_add_unique(crate::world::GameList::MixedA, c);
    }
}

fn draws_since(a: u32, b: u32) -> u32 {
    let mut r = GameRng::new(a);
    let mut n = 0;
    while r.seed != b && n < 10_000_000 {
        r.next();
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_overwrite_keeps_the_displaced_gang_and_its_people() {
        let Ok(game) = formats::GameDir::locate(&[]) else {
            eprintln!("SKIP: installed scenario templates required");
            return;
        };
        let save = formats::save::parse(&game.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&game).unwrap());
        let (slot, child) = w.gangs.iter().enumerate().skip(1).find_map(|(i, gang)| {
            w.obj(gang.boss).child_list("t1f_a").iter().copied()
                .find(|&p| w.obj(p).data.life_state() == Some(0)).map(|p| (i, p))
        }).expect("live template subordinate");
        let previous = w.gangs[slot].boss;
        let previous_tiles = w.gangs[slot].tiles.clone();
        let mut data = w.obj(previous).data.clone();
        data.actor_mut().unwrap().game_id = w.new_game_id();
        let replacement = w.add_object(Class::Gang, data, None);
        install_gang_slot(&mut w, slot, replacement);
        assert_eq!(w.gangs[slot].boss, replacement);
        assert!(!w.is_removed(previous), "slot assignment is not a destructor");
        assert!(!w.is_removed(child), "the displaced gang's people remain allocated");
        assert_eq!(w.obj(child).data.life_state(), Some(0));
        assert_eq!(w.gang_tile_lists(previous).unwrap().tiles_21c, previous_tiles.tiles_21c);
        assert!(w.gangs[slot].tiles.tiles_21c.is_empty());
        assert!(!w.id_search_order().contains(&child), "the old gang is no longer a lookup root");
    }

    #[test]
    fn split_keeps_the_queue_and_counts_its_discarded_copy() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skip: installed scenario needed for the synthetic order check");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let hood = w.list(crate::world::GameList::Hoods).iter().copied()
            .find(|&h| w.obj(h).class == Class::Hood).expect("a hood");
        let order = formats::save::objects::person::Route {
            head: crate::tick::people::new_order(&mut w.order_serial), steps: Vec::new(),
        };
        let ObjData::Hood(h) = &mut w.obj_mut(hood).data else { unreachable!() };
        h.base.routes = vec![order.clone(), order.clone()];
        h.base.base.base.route = Some(order);
        let target = w.gangs[0].boss;
        set_link(&mut w, hood, "route.+0x1C", Some(target));
        set_link(&mut w, hood, "routes_88[0].+0x1C", Some(target));
        w.order_serial = i16::MAX;
        let seed = w.rng.seed;
        clear_split_current_order(&mut w, hood);
        temporary_queue_copy(&mut w, hood);
        assert!(w.obj(hood).data.civilian().unwrap().base.route.is_none());
        assert_eq!(w.obj(hood).data.hood_base().unwrap().routes.len(), 2);
        assert!(w.obj(hood).link("route.+0x1C").is_none());
        assert_eq!(w.obj(hood).link("routes_88[0].+0x1C").and_then(|r| r.obj()), Some(target));
        assert_eq!(w.order_serial, i16::MAX.wrapping_add(2));
        assert_eq!(w.rng.seed, seed);
    }

    /// A gang made after its leader's death is a new object (`Gang_ctor` 0x6CAB20): it does not go on with the old
    /// gang's counters of the week or intel records, and its ledger belongs to it after the weekly recalculation.
    #[test]
    fn a_new_gang_starts_with_its_own_counters_and_ledger() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let slot = 1;
        let old = w.gangs[slot].boss;
        let ids: Vec<ObjId> = w.obj(old).child_list("t1f_a").iter().chain(w.obj(old).child_list("hoods_a").iter()).copied().collect();
        let (mut ids, group): (Vec<ObjId>, Vec<SplitHood>) = ids.into_iter().filter_map(|h| Some((h, split_hood(&w, h, slot)?))).unzip();
        let mut tiles = std::mem::take(&mut w.gangs[slot].tiles);
        w.gang_week_crimes[slot] = 7;
        w.gang_week_takings[slot] = [8, 9];
        w.gang_intel_node[slot][0] = 3;
        w.gang_week_crimes[2] = 5;
        let new = new_gang(&mut w, old, 1, 0, &mut ids, &group, &mut tiles, slot, None, None).expect("a successor");
        assert_ne!(new, old);
        assert_eq!(w.gang_week_crimes[slot], 0);
        assert_eq!(w.gang_week_takings[slot], [0; 2]);
        assert_eq!(w.gang_intel_node[slot], [56; crate::gang_slots::MAX_GANGS]);
        assert_eq!(w.gang_week_crimes[2], 5, "the other gangs keep theirs");
        crate::goods_ledger::ledger_step(&mut w, slot);
        assert_eq!(w.gangs[slot].stats_88.obj(), Some(new));
    }

    /// A synthetic succession keeps the old object's stale owner entry, including across a reload.
    #[test]
    fn retired_gang_keeps_its_own_property_lists_after_succession() {
        use formats::save::{objects::chunks::Object as SavedObject, refs::{GangRefs, ObjectRefs}, Save};

        fn retired_refs(save: &Save, game_id: u32) -> &GangRefs {
            let index = save.objects.chunk15.objects.iter().position(|o| {
                matches!(o, SavedObject::Gang(g) if g.base.base.base.base.game_id == game_id)
            }).expect("the old gang is saved among the retired objects") as u32;
            match &save.refs.objects.iter().find(|(i, _)| *i == index).expect("retired gang references").1 {
                ObjectRefs::Gang(r) => r,
                _ => panic!("expected gang references"),
            }
        }

        let Ok(dir) = formats::GameDir::locate(&[]) else {
            eprintln!("skipped: installed scenario required for synthetic succession");
            return;
        };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let raw = save.raw.clone();
        let mut w = World::from_save(save, tables.clone());
        crate::new_game::to_saved_layout(&mut w);
        let slot = 1;
        let old = w.gangs[slot].boss;
        let old_id = w.obj(old).game_id.unwrap();
        let xy = w.gangs[0].tiles.tiles_21c[0];
        let mut tiles = crate::world::GangTiles::default();
        tiles.tiles_21c.push(xy);
        tiles.tiles_1dc.push(xy);

        let mut heir_data = w.obj(old).data.clone();
        heir_data.actor_mut().unwrap().game_id = w.new_game_id();
        let heir = w.add_object(crate::world::Class::Gang, heir_data, None);
        w.gangs[slot].boss = heir;
        w.gangs[slot].tiles = Default::default();
        gang_end_with(&mut w, old, None, Some(&tiles));
        retire_gang(&mut w, old);

        let saved = w.to_save(raw);
        let refs = retired_refs(&saved, old_id);
        assert_eq!(refs.tiles_21c, [xy], "the stale owner entry belongs to the old object, not its heir's slot");
        assert!(refs.tiles_1dc.is_empty(), "the controller list is freed by Gang_end");
        let chunks = formats::save::write_chunks::chunks(&saved);
        let packed = formats::save::write::write_packed(&chunks).unwrap();
        let loaded = formats::save::parse(&packed).unwrap();
        let raw = loaded.raw.clone();
        let loaded = World::from_save(loaded, tables).after_game_load();
        assert_eq!(retired_refs(&loaded.to_save(raw), old_id).tiles_21c, [xy]);
        let [x, y] = xy.map(usize::from);
        let bi = (y / 5) * w.game.city.blocks_w as usize + x / 5;
        let k = (y % 5) * 5 + x % 5;
        assert!(matches!(crate::building_remove::remove_destroyed(&mut w, bi, k), crate::building_remove::Removed::Done(_)));
        assert_eq!(w.gang_tile_lists(old).unwrap().tiles_21c, [crate::building_remove::FREED_TILE],
            "the deleted tile must not alias its replacement through the retired object's list");
        w.remove_object(old);
        assert!(w.gang_tile_lists(old).is_none(), "freeing the object also frees its property lists");
    }

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn gang_end_keeps_owner_list_entries_owned_by_another_gang() {
        let g = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&g).unwrap();
        let bytes = std::fs::read(g.path("Scenarios/Scene1.dat")).unwrap();
        let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        let xy = w.gangs[1].tiles.tiles_21c[0];
        let (bi, k) = crate::tick::building_attack::save_tile(&w, (xy[0] as i16), (xy[1] as i16)).unwrap();
        let owner = w.gangs[1].boss;
        crate::tile_controller::set_owner(&mut w, bi, k, Some(owner));
        w.gangs[0].tiles.tiles_21c.push(xy);
        let ended = w.gangs[0].boss;
        gang_end(&mut w, ended, Some(0));
        assert!(w.gangs[0].tiles.tiles_21c.contains(&xy));
        let t = &w.gangs[0].tiles;
        assert!(t.tiles_1dc.is_empty() && t.tiles_1fc.is_empty() && t.tiles_23c.is_empty() && t.tiles_25c.is_empty());
    }

    #[test]
    fn breakaway_takes_control_of_a_shop_from_the_owner_list_alone() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped breakaway shop test without installed data");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let (old, new) = (w.gangs[0].boss, w.gangs[1].boss);
        let tiles = &w.gangs[0].tiles;
        let (xy, bi, k, keeper) = tiles.tiles_21c.iter().find_map(|&xy| {
            let (bi, k) = crate::tick::building_attack::save_tile(&w, xy[0] as i16, xy[1] as i16)?;
            let links = w.tile_links.find(bi, k)?;
            let keeper = links.f_2c.obj()?;
            (links.f_30.obj() == Some(old) && !tiles.tiles_1dc.contains(&xy)
                && w.obj(keeper).class == Class::Actor && w.obj(keeper).data.life_state() == Some(0))
                .then_some((xy, bi, k, keeper))
        }).expect("a protected shop run by its shopkeeper");
        let links = |w: &World| {
            let tile = w.tile_links.find(bi, k).unwrap();
            (tile.f_30.obj(), tile.f_2c.obj())
        };
        let before = crate::week::net_worth(&mut w.clone(), 1).legal;

        // #302. Isolate the two transfer calls at 0x6D1410, before the old gang's cleanup.
        let mut heir = w.clone();
        share_tiles(&mut heir, [(xy, true)], new);
        assert_eq!(links(&heir), (Some(new), Some(keeper)));
        assert_eq!(crate::week::net_worth(&mut heir, 1).legal, before);

        let mut share = crate::world::GangTiles::default();
        share.tiles_21c.push(xy);
        share_breakaway_tiles(&mut w, new, share);
        assert_eq!(links(&w), (Some(new), Some(new)));
        assert_eq!(w.obj(keeper).data.life_state(), Some(3));
        assert!(w.gangs[1].tiles.tiles_1dc.contains(&xy));
        assert!(crate::week::net_worth(&mut w, 1).legal > before);
    }

    #[test]
    fn breakaway_gets_controlled_tiles_before_the_rest_of_the_owner_list() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let old = w.gangs[0].boss;
        let ng = w.gangs[1].boss;
        let [a, b, c] = std::array::from_fn(|i| w.gangs[0].tiles.tiles_21c[i]);
        for [x, y] in [a, b, c] {
            let (bi, k) = crate::tick::building_attack::save_tile(&w, x as i16, y as i16).unwrap();
            crate::tile_controller::set_owner(&mut w, bi, k, Some(old));
        }
        w.gangs[1].tiles = Default::default();
        let mut tiles = crate::world::GangTiles::default();
        tiles.tiles_1dc = vec![c, a];
        tiles.tiles_21c = vec![a, b, c];
        share_breakaway_tiles(&mut w, ng, tiles);
        assert_eq!(w.gangs[1].tiles.tiles_21c, [c, a, b]);
    }

    /// GX17 (sweep 430, seed 437 week 14, native save): 0x6D1410's member loops do not write the gang bits, so a
    /// breakaway hood of gang 2 put into slot 1 keeps 2; the fix gives him the slot. Other flag bits are untouched.
    #[test]
    fn gx17_breakaway_hoods_keep_the_old_gang_bits_unless_fixed() {
        let other_bits = 0xAAAA_AAA0;
        let flags = other_bits | 2;
        assert_eq!(member_gang_bits(flags, 1, false), flags);
        assert_eq!(member_gang_bits(flags, 1, true), other_bits | 1);
        // the successor stays in the old slot: the same bits either way
        assert_eq!(member_gang_bits(flags, 2, true), flags);
    }

    #[test]
    fn gx1_original_transfers_one_breakaway_vehicle_fixed_transfers_all_remaining() {
        let mut original = vec![ObjId(1), ObjId(2), ObjId(3)];
        assert_eq!(breakaway_vehicles(&mut original, false), vec![ObjId(1)]);
        assert_eq!(original, vec![ObjId(2), ObjId(3)]);

        let mut fixed = vec![ObjId(1), ObjId(2), ObjId(3)];
        assert_eq!(breakaway_vehicles(&mut fixed, true), vec![ObjId(1), ObjId(2), ObjId(3)]);
        assert!(fixed.is_empty());
    }

    /// In the full succession path a group can qualify but have nowhere to go.
    /// Its old slot survives. The tree owner's link should not survive with it.
    #[test]
    fn no_office_after_the_split_clears_the_old_tree_owner() {
        use formats::save::city::TileBody;

        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let slot = 3;
        let old = w.gangs[slot].boss;
        let owner = |w: &World| w.obj(old).link("tree.+0x4").and_then(|r| r.obj());
        assert_eq!(owner(&w), Some(old));

        // Make every possible office unusable. Leave this gang's crew in place.
        for [x, y] in w.gangs[slot].tiles.tiles_1fc.clone() {
            let (bi, k) = crate::tick::building_attack::save_tile(&w, x as i16, y as i16).unwrap();
            if let TileBody::Kind2 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                building.bits_38_a = (building.bits_38_a & !7) | 2;
            }
        }
        crate::gang_week_update::gang_die(&mut w, slot);

        // A gang that fails the initial comparison exits before this cleanup.
        let mut early = w.clone();
        crate::week::gang_data_mut(&mut early, slot).cash = 0;
        assert!(!world_succession(&mut early, slot).unwrap().qualified);
        assert_eq!(owner(&early), Some(old));

        let result = world_succession(&mut w, slot).unwrap();
        assert!(result.qualified && !result.too_small);
        assert!(!result.successor_gang && !result.breakaway_gang);
        assert_eq!(w.gangs[slot].boss, old);
        assert!(crate::week::gang_data(&w, slot).tree.root.is_none());
        assert_eq!(owner(&w), None);
    }

    /// Golden values: the original 0x4FA550 and 0x6E7FD0 (identical results) run in the emulator on a
    /// fabricated 10-element list with the comparator 0x6D3860 and a fabricated gang position.
    /// `Gang_set_name` 0x46C010's short name (run 45 E; emulator succ case with `EMU_WSPRINTF`: "C. Kaplan").
    /// Run 48 c2: the office of a new gang skips busy tiles (`Building_state` != 0) and prefers a free type-10
    /// tile; the fallback is the first free tile, which [`new_gang`] makes type 10; all busy: none.
    #[test]
    fn pick_office_skips_busy_tiles() {
        use formats::save::city::TileBody;
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(bytes) = std::fs::read(g.path("Saved Games").join("Week 25.011")) else { return };
        let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        let tiles: Vec<[u16; 2]> = (0..4).flat_map(|k| w.gangs[k].tiles.tiles_1fc.clone()).take(3).collect();
        assert_eq!(tiles.len(), 3);
        let set = |w: &mut World, t: [u16; 2], state: u8, ty: u8| {
            let c = &mut w.game.city;
            let (x, y) = (usize::from(t[0]), usize::from(t[1]));
            let bw = c.blocks_w as usize;
            let tile = &mut c.blocks[(y / 5) * bw + x / 5].tiles[(y % 5) * 5 + x % 5];
            if let TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } = &mut tile.body {
                building.bits_38_a = (building.bits_38_a & !7) | state;
                k2.b_54 = ty;
            }
        };
        // busy type 10, free type 3, free type 10 -> the free type 10
        set(&mut w, tiles[0], 1, 10);
        set(&mut w, tiles[1], 0, 3);
        set(&mut w, tiles[2], 0, 10);
        assert_eq!(pick_office(&w, &tiles), Some(2));
        // no free type 10 -> the first free tile
        set(&mut w, tiles[2], 2, 10);
        assert_eq!(pick_office(&w, &tiles), Some(1));
        // all busy -> none (no new gang)
        set(&mut w, tiles[1], 3, 3);
        assert_eq!(pick_office(&w, &tiles), None);
    }

    #[test]
    fn init_hostility_branches() {
        fn w8<T: Copy + Default>(v: [T; 4]) -> [T; MAX_GANGS] {
            std::array::from_fn(|k| v.get(k).copied().unwrap_or_default())
        }
        // human branch: own 0x7E
        assert_eq!(init_hostility(0x7E, w8([0x7E, 0, 0xFF, 0x40]), w8([false, true, true, true]), 4)[..4], [0xBC, 0x9B, 0xDD, 0x9B]);
        // AI branch (gang 0 AI): 0x7A towards the AI gangs, the formula with the profile's value towards the others
        assert_eq!(init_hostility(0x10, w8([0x7E, 0x70, 0x30, 0x40]), w8([true, false, true, true]), 4)[..4], [0x7A, 0x9B, 0x7A, 0x7A]);
        assert_eq!(init_hostility(0x10, w8([0x7E, 0x60, 0x30, 0x40]), w8([true, false, false, false]), 4)[..4], [0x7A, 0x7A, 0x7A, 0x7A]);
    }

    #[test]
    fn long_names_run_on() {
        // `strcpy` chain of `Gang_init`: a 15-byte surname runs into the nickname, which then overwrites it
        let mut img = [0u8; 0x3C];
        strcpy(&mut img, 0, b"Al");
        strcpy(&mut img, 14, b"Abcdefghijklmno");
        strcpy(&mut img, 28, b"Nick");
        assert_eq!(cstr_at(&img, 14), b"AbcdefghijklmnNick");
        // a 20-byte nickname: bytes into +0x81E.. and the NUL at +0x824 (f_824's low byte)
        strcpy(&mut img, 28, b"ABCDEFGHIJKLMNOPQRST");
        assert_eq!(&img[42..48], b"OPQRST");
        assert_eq!(img[48], 0);
        // cut at the image's end
        strcpy(&mut img, 28, &[b'x'; 40]);
        assert_eq!(img[0x3B], 0);
        assert_eq!(img[0x3A], b'x');
        assert_eq!(short_name(cstr_at(&img, 0), cstr_at(&img, 14)).len(), 3 + 14 + 31);
    }

    #[test]
    fn new_city_names_run_on() {
        // the new-city path (`gangs::gang_names`) runs the same copies, from zero bytes, without 0x6D1410's restore
        let mut img = [0xEEu8; 0x3C];
        strcpy_names(&mut img, [Some(b"Al"), Some(b"Abcdefghijklmno"), Some(b"ABCDEFGHIJKLMNOPQRST")]);
        assert_eq!(&img[..3], b"Al ");
        assert_eq!(cstr_at(&img, 14), b"AbcdefghijklmnABCDEFGHIJKLMNOPQRST");
        assert_eq!(&img[42..48], b"OPQRST");
        // a missing string copies an empty one
        strcpy_names(&mut img, [None, Some(b"B"), None]);
        assert_eq!(&img[..3], &[0, 0, 0]);
        assert_eq!(&img[14..16], b"B ");
    }

    #[test]
    fn set_name_short() {
        assert_eq!(short_name(b"Charlton      ", b"Kaplan        "), b"C. Kaplan");
        assert_eq!(short_name(b" x", b"Kaplan "), b"");
        assert_eq!(short_name(b"A", b""), b"A. ");
    }

    #[test]
    fn golden_sort() {
        let xy: [(u16, u16); 10] = [(10, 10), (12, 9), (3, 4), (10, 11), (20, 20), (9, 10), (11, 10), (0, 0), (10, 10), (15, 2)];
        let centre = Pos { x: 10, y: 10, sx: 48, sy: 48 };
        // (seed, gang position) -> (order of the original indices, draws, seed after)
        let cases: [(u32, Pos, [usize; 10], i32); 4] = [
            (12345, centre, [0, 8, 3, 5, 6, 1, 2, 9, 7, 4], -1_765_508_516),
            (999, centre, [8, 0, 5, 6, 3, 1, 2, 9, 4, 7], -577_035_214),
            (4242, Pos { x: 5, y: 7, sx: 0, sy: 90 }, [2, 5, 0, 8, 3, 6, 1, 7, 9, 4], -1_762_214_045),
            (7, centre, [0, 8, 3, 6, 5, 1, 2, 9, 7, 4], -1_720_422_067),
        ];
        for (seed, g, want, after) in cases {
            let mut rng = GameRng::new(seed);
            let mut cmp = |p: &usize, n: &usize| property_compare(g, xy[*p], xy[*n]);
            let got = list_sort((0..10).collect(), &mut cmp, &mut rng);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(rng.seed as i32, after, "seed {seed}");
        }
        // 2 and 3 elements: one and two draws; 1 element: none
        let o = Pos { x: 0, y: 0, sx: 48, sy: 48 };
        let mut rng = GameRng::new(5);
        let mut cmp = |p: &usize, n: &usize| property_compare(o, xy[*p], xy[*n]);
        assert_eq!(list_sort(vec![0, 1], &mut cmp, &mut rng), [0, 1]);
        assert_eq!(rng.seed, 3_601_076);
        let mut rng = GameRng::new(5);
        assert_eq!(list_sort(vec![0], &mut cmp, &mut rng), [0]);
        assert_eq!(rng.seed, 5);
        let mut rng = GameRng::new(77);
        let mut cmp = |p: &usize, n: &usize| property_compare(centre, xy[*p], xy[*n]);
        assert_eq!(list_sort(vec![0, 1, 2], &mut cmp, &mut rng), [0, 1, 2]);
        assert_eq!(rng.seed, 1_058_199_855);
    }

    /// Golden values: `Gang_ctor` 0x6CAB20 run in the emulator for difficulties 0, 1, 2, 3, 7 (one draw each;
    /// record i of the fabricated profile table starts with byte 7 i).
    #[test]
    fn golden_profile() {
        for (d, seed, idx, after) in [(0, 12345, 0, -1_650_445_800), (1, 999, 12, 216_329_998), (2, 4242, 19, 910_374_157), (3, 7, 13, 4_029_102), (7, 31337, 12, -1_880_878_200)] {
            let mut rng = GameRng::new(seed);
            assert_eq!(gang_profile(d, &mut rng), idx, "difficulty {d}");
            assert_eq!(rng.seed as i32, after);
        }
    }

    struct Flat;

    impl crate::person::PlaceMap for Flat {
        fn blocks(&self) -> (i32, i32) {
            (2, 1)
        }
        fn tile_kind(&self, _x: i32, _y: i32) -> Option<i8> {
            Some(9)
        }
        fn land_value(&self, x: i32, _y: i32) -> u8 {
            [40, 200][(x / 5) as usize]
        }
        fn street_door(&self, _x: i32, _y: i32, _rng: &mut GameRng) -> bool {
            true
        }
    }

    struct NoGangs;

    impl crate::person::Territory for NoGangs {
        fn in_area(&self, _gang: usize, _x: i16, _y: i16) -> bool {
            false
        }
    }

    /// Golden values: a new gang object as `Gang_succession` makes it — `Gang_ctor` 0x6CAB20 (difficulty 0) then
    /// `Gang_init` 0x6CBE10(0) — run in the emulator with the world of `person::golden_civilian`; the only draws
    /// of 0x6CBE10 are those of `HoodBase_init` (gang virtuals: hostility at least 0x6A, attitude 0). 0x6CBE10
    /// then overwrites the hostility bytes without drawing.
    #[test]
    fn golden_gang_object() {
        use crate::new_business::{BodyTables, FaceSlot, OwnerConsts};
        use crate::person::*;
        let owner = OwnerConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100, squeal_base: 125 };
        let civ = CivilianConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100 };
        let ic = IllegalConsts { hostility_base: 0, hostility_range: 256, fear_base: 0, fear_range: 128, loyalty_base: 64, loyalty_range: 192 };
        let bodies: [[&[u32]; 2]; 14] = [[&[5, 70, 2], &[1, 3]]; 14];
        let parts: Vec<[i32; 4]> = (0..8).map(|b| [3 + b % 2, 5, 2, 7]).collect();
        let sets: [[&[u16]; 2]; 3] = [[&[7, 8, 9], &[100]], [&[20], &[200, 201]], [&[30, 31], &[300]]];
        let body_set: Vec<i16> = (0..8).map(|b| b % 3).collect();
        // (seed) -> (fear +0x1C as LE i32, loyalty +0x9C, +0x80, seed after)
        for (seed, fear, loyalty, b80, after) in [(12345u32, 55_051_529i32, 0xA4u8, 0x8Fu8, -1_836_119_353i32), (999, 106_711_672, 123, 91, 1_784_356_471)] {
            let mut faces = vec![FaceSlot { cols: [3, 2], rows: 2, used: Default::default() }; 14];
            let mut id = 40;
            let mut w = PersonWorld {
                owner,
                civilian: civ,
                faces: &mut faces,
                bodies: BodyTables { bodies: &bodies, parts: &parts },
                sprites: SpriteTables { sets: &sets, body_set: &body_set },
                map: &Flat,
                territory: &NoGangs,
                next_id: &mut id,
            };
            let mut rng = GameRng::new(seed);
            gang_profile(0, &mut rng);
            let r = hoodbase_init(&mut w, 0x1E, &ic, 7, Some(0x6A), |_, _, _| 0, &mut rng);
            assert_eq!((r.fear, r.loyalty, r.b80, r.attitude), (fear.to_le_bytes(), loyalty, b80, [0; 4]), "seed {seed}");
            assert_eq!(rng.seed as i32, after, "seed {seed}");
        }
    }

    /// Hood split rules of 0x6D1C87: loyalty above 192 leaves; hostility − fear above 64 with two free slots goes
    /// to the breakaway gang; the leader is the first best by intelligence + 4 × organisation.
    #[test]
    fn split_rules() {
        let h = |loyalty, hostility, fear, intelligence, organisation| SplitHood { loyalty, hostility, fear, intelligence, organisation };
        assert_eq!(hood_fate(h(193, 0, 0, 0, 0), 4, 192, 64), Fate::Leaves);
        assert_eq!(hood_fate(h(192, 200, 135, 0, 0), 2, 192, 64), Fate::Breakaway);
        assert_eq!(hood_fate(h(192, 200, 136, 0, 0), 2, 192, 64), Fate::Successor);
        assert_eq!(hood_fate(h(0, 255, 0, 0, 0), 1, 192, 64), Fate::Successor);
        let g = [h(0, 0, 0, 100, 10), h(0, 0, 0, 120, 5), h(0, 0, 0, 80, 20), h(0, 0, 0, 140, 0)];
        // scores 140, 140, 160, 140: the third.
        assert_eq!(pick_leader(&g), Some(2));
        assert_eq!(pick_leader(&g[..2]), Some(0));
        assert_eq!(pick_leader(&[]), None);
    }
}

#[cfg(test)]
mod breakaway_slot_tests {
    use super::breakaway_slot;

    #[test]
    fn no_free_slot_still_tries_slot_four() {
        let free = [false, false, false, true, false, false, false, false];
        // gang 3 itself is the only free flag and its successor was made: no slot, the loop ends at 4
        assert_eq!(breakaway_slot(&free, 4, 3, true, false), Some(4));
        // a free slot 1 gives slot 1 + 1 (the loop's extra increment)
        let free = [false, true, false, true, false, false, false, false];
        assert_eq!(breakaway_slot(&free, 4, 3, true, false), Some(2));
        // the old gang's slot is free again when no successor was made
        assert_eq!(breakaway_slot(&[false, false, false, true, false, false, false, false], 4, 3, false, false), Some(4));
        // the fix and a Fan game take the slot itself, or none
        assert_eq!(breakaway_slot(&free, 4, 3, true, true), Some(1));
        assert_eq!(breakaway_slot(&[false; 8], 4, 3, true, true), None);
    }
}
