// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly patrol allocation `Police_allocate_patrols` 0x577450 (end of the police weekly 0x56D5E0): how many
//! patrols the police run, which 4 × 4-block cells of the city get them, and which policemen walk them.
//! docs/systems/patrols.md, "Patrol allocation".
//!
//! A patrol is a detective (type 0x12) on the police list `+0x138` whose order is a patrol (type 0xE) over the
//! blocks of one cell; the police keep the patrols of each cell in a list at `+0x1D8 + 0x100·cx + 0x20·cy`
//! (13 × 8 cells at most) and count the patrols over each gang's cells at `+0xED8 + 4·g`.

use crate::gang_slots::MAX_GANGS;
use crate::rng::GameRng;

/// The block fields the allocation reads (`*game[0]` block table, row by row).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlockInfo {
    /// `+0x68`: density / land value.
    pub density: u8,
    /// `+0x74`: the crime heat map of the last `Week_end` (`+0x76 × 255 / max`, not in the save;
    /// docs/systems/trouble.md, `crate::trouble`).
    pub f_74: u8,
    /// `+0x6A + g` ≠ 0: gang g is present in the block (saved as the u32 `+0x6A`; run 82 z: 8 gangs wide).
    pub gangs: [bool; MAX_GANGS],
}

/// The inputs of the patrol count and the cell scores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocInput {
    /// Map size in blocks (game `+0x2C8`, `+0x2CC`).
    pub blocks_w: i32,
    pub blocks_h: i32,
    pub blocks: Vec<BlockInfo>,
    /// Policemen in the pool (`+0x1C4`) and patrols (count `+0x144` of list `+0x138`).
    pub pool: i32,
    pub patrols: i32,
    /// `Actor_attitude` 0x5A4400 of the police's civilian part (`+0x48`) towards each gang slot.
    pub attitude: [u8; MAX_GANGS],
    /// The mayor (game `+0x2A4`): his civilian part's hostility and fear towards each gang slot (past the gangs in
    /// play 0, which adds nothing).
    pub mayor: Option<[(u8, u8); MAX_GANGS]>,
    /// The gang passes (run 82 z): `World::gang_bytes` (the original's four in a game of up to four gangs).
    pub gangs: usize,
    /// `g_const_police_patrol_divisor` 0x902B38 (Constants.txt; 1320 in the shipped file).
    pub divisor: i32,
}

/// The number of patrols: pool + patrols, at most 100; with a mayor `Mayor_patrols` 0x4C3190 makes it
/// `((Σ_g (hostility_g − fear_g) >> 2) + 355) · n / divisor` (arithmetic shift, C division).
pub fn patrol_total(i: &AllocInput) -> i32 {
    let n = (i.pool + i.patrols).min(100);
    match i.mayor {
        None => n,
        Some(m) => {
            let s: i32 = m.iter().map(|&(h, f)| i32::from(h) - i32::from(f)).sum();
            ((s >> 2) + 0x163) * n / i.divisor
        }
    }
}

/// One 4 × 4-block cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cell {
    /// `(Σ attitude part) / 16 + (Σ density) / 16 + (Σ f_74) / 16` over its blocks inside the map; a block's
    /// attitude part is the average police attitude towards the gangs present (integer division), 0x80 if none.
    pub score: i32,
    /// Gangs present in any of its blocks.
    pub gangs: [bool; MAX_GANGS],
    /// Patrols it gets.
    pub alloc: i32,
}

/// The cells (`cells[cx][cy]`, `blocks_w / 4` × `blocks_h / 4`, C division — the last partial cells are left
/// out) with their scores and shares: `alloc = score · total / Σ score` (0 when the sum is 0), then the patrols
/// left over go one at a time to random cells (`cx = rand() % cells_w`, `cy = rand() % cells_h`; 2 draws each).
pub fn cells(i: &AllocInput, total: i32, rng: &mut GameRng) -> Vec<Vec<Cell>> {
    let (cw, ch) = (i.blocks_w / 4, i.blocks_h / 4);
    let mut cells = vec![vec![Cell::default(); ch.max(0) as usize]; cw.max(0) as usize];
    let mut sum = 0;
    for cx in 0..cw {
        for cy in 0..ch {
            let cell = &mut cells[cx as usize][cy as usize];
            let (mut att, mut dens, mut f74) = (0i32, 0i32, 0i32);
            for dx in 0..4 {
                let bx = cx * 4 + dx;
                if bx >= i.blocks_w {
                    break;
                }
                for dy in 0..4 {
                    let by = cy * 4 + dy;
                    if by >= i.blocks_h {
                        break;
                    }
                    let b = &i.blocks[(by * i.blocks_w + bx) as usize];
                    f74 += i32::from(b.f_74);
                    dens += i32::from(b.density);
                    let (mut n, mut a) = (0, 0);
                    for g in 0..i.gangs.min(MAX_GANGS) {
                        if b.gangs[g] {
                            n += 1;
                            a += i32::from(i.attitude[g]);
                            cell.gangs[g] = true;
                        }
                    }
                    att += if n == 0 { 0x80 } else { a / n };
                }
            }
            cell.score = att / 16 + dens / 16 + f74 / 16;
            sum += cell.score;
        }
    }
    let mut left = total;
    for col in cells.iter_mut() {
        for c in col.iter_mut() {
            c.alloc = if sum == 0 { 0 } else { c.score * total / sum };
            left -= c.alloc;
        }
    }
    while left > 0 {
        let cx = rng.next() % cw;
        let cy = rng.next() % ch;
        cells[cx as usize][cy as usize].alloc += 1;
        left -= 1;
    }
    cells
}

/// A policeman as the sorts see him: an id and his `Actor_attitude` towards each gang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Officer<T> {
    pub id: T,
    pub attitude: [u8; MAX_GANGS],
}

/// `List_sort` 0x57F1F0 / 0x57F4A0 (the recursive quicksort of linked lists with a random pivot): `rand() % n`
/// names the pivot, which is taken out; every other node goes by `Patrol_cmp` 0x5783F0 / 0x578440 (attitude of
/// the pivot vs the node's towards the gang being processed, police `+0xEF8`) to the front of one of three lists —
/// lower, equal, higher — so each list is in reverse order; the pivot joins the lower list when it is shorter than
/// the higher one, else the higher one (at its front); the lower and higher lists are sorted again when they hold
/// more than one node; the result is lower + equal + higher.
pub fn sort_rec<T: Copy>(rng: &mut GameRng, v: Vec<Officer<T>>, gang: usize) -> Vec<Officer<T>> {
    let n = v.len() as i32;
    let r = (rng.next() % n) as usize;
    let pivot = v[r];
    let a = pivot.attitude[gang];
    let (mut lower, mut equal, mut higher) = (Vec::new(), Vec::new(), Vec::new());
    for (k, o) in v.into_iter().enumerate() {
        if k == r {
            continue;
        }
        let b = o.attitude[gang];
        if b > a {
            higher.push(o);
        } else if b < a {
            lower.push(o);
        } else {
            equal.push(o);
        }
    }
    // run 82 r: pushed and turned round (the same order as the original's insertions at the front, which were
    // quadratic: 24 ms of a Huge week end for the police's 1 600 officers)
    lower.reverse();
    equal.reverse();
    higher.reverse();
    if lower.len() < higher.len() {
        lower.insert(0, pivot);
    } else {
        higher.insert(0, pivot);
    }
    if lower.len() > 1 {
        lower = sort_rec(rng, lower, gang);
    }
    if higher.len() > 1 {
        higher = sort_rec(rng, higher, gang);
    }
    lower.extend(equal);
    lower.extend(higher);
    lower
}

#[cfg(test)]
mod sort_tests {
    use super::{sort_top, Officer};
    use crate::rng::GameRng;

    /// The sort as it was before run 82 r (insertions at the front), for [`sort_matches_the_front_insertions`].
    fn old_rec(rng: &mut GameRng, v: Vec<Officer<u32>>, gang: usize) -> Vec<Officer<u32>> {
        let n = v.len() as i32;
        let r = (rng.next() % n) as usize;
        let pivot = v[r];
        let a = pivot.attitude[gang];
        let (mut lower, mut equal, mut higher) = (Vec::new(), Vec::new(), Vec::new());
        for (k, o) in v.into_iter().enumerate() {
            if k == r {
                continue;
            }
            let b = o.attitude[gang];
            if b > a {
                higher.insert(0, o);
            } else if b < a {
                lower.insert(0, o);
            } else {
                equal.insert(0, o);
            }
        }
        if lower.len() < higher.len() {
            lower.insert(0, pivot);
        } else {
            higher.insert(0, pivot);
        }
        if lower.len() > 1 {
            lower = old_rec(rng, lower, gang);
        }
        if higher.len() > 1 {
            higher = old_rec(rng, higher, gang);
        }
        lower.extend(equal);
        lower.extend(higher);
        lower
    }

    fn old_top(rng: &mut GameRng, v: Vec<Officer<u32>>, gang: usize) -> Vec<Officer<u32>> {
        if v.len() < 2 {
            return v;
        }
        let r = (rng.next() % v.len() as i32) as usize;
        let a = v[r].attitude[gang];
        let (mut lower, mut equal, mut higher) = (Vec::new(), Vec::new(), Vec::new());
        for o in v {
            let b = o.attitude[gang];
            if b > a {
                higher.insert(0, o);
            } else if b < a {
                lower.insert(0, o);
            } else {
                equal.insert(0, o);
            }
        }
        if lower.len() > 1 {
            lower = old_rec(rng, lower, gang);
        }
        if higher.len() > 1 {
            higher = old_rec(rng, higher, gang);
        }
        lower.extend(equal);
        lower.extend(higher);
        lower
    }

    /// Run 82 r: the pushed-and-reversed lists give the same order and the same draws as the front insertions.
    #[test]
    fn sort_matches_the_front_insertions() {
        let mut gen = GameRng::new(3);
        for case in 0..200 {
            let n = gen.below(60) as u32;
            let v: Vec<Officer<u32>> = (0..n).map(|id| Officer { id, attitude: [gen.below(5) as u8, gen.below(40) as u8, 0, 1, 0, 0, 0, 0] }).collect();
            let gang = (case % 4) as usize;
            let (mut a, mut b) = (GameRng::new(case), GameRng::new(case));
            let new: Vec<u32> = sort_top(&mut a, v.clone(), gang).iter().map(|o| o.id).collect();
            let old: Vec<u32> = old_top(&mut b, v, gang).iter().map(|o| o.id).collect();
            assert_eq!(new, old, "case {case}");
            assert_eq!(a.seed, b.seed, "case {case}: draws");
        }
    }
}

/// The outer level of the sort, written out inside 0x577450 for the pool and for a cell's list (when they hold
/// two or more): the same as [`sort_rec`] except that the pivot stays in the walk and lands in the **equal** list
/// (compared with itself), and the equal list is never sorted further.
pub fn sort_top<T: Copy>(rng: &mut GameRng, v: Vec<Officer<T>>, gang: usize) -> Vec<Officer<T>> {
    if v.len() < 2 {
        return v;
    }
    let r = (rng.next() % v.len() as i32) as usize;
    let a = v[r].attitude[gang];
    let (mut lower, mut equal, mut higher) = (Vec::new(), Vec::new(), Vec::new());
    for o in v {
        let b = o.attitude[gang];
        if b > a {
            higher.push(o);
        } else if b < a {
            lower.push(o);
        } else {
            equal.push(o);
        }
    }
    // run 82 r: as `sort_rec`
    lower.reverse();
    equal.reverse();
    higher.reverse();
    if lower.len() > 1 {
        lower = sort_rec(rng, lower, gang);
    }
    if higher.len() > 1 {
        higher = sort_rec(rng, higher, gang);
    }
    lower.extend(equal);
    lower.extend(higher);
    lower
}

/// The police's patrol state the allocation changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patrols<T> {
    /// The policeman pool (`+0x1B8`), in list order.
    pub pool: Vec<Officer<T>>,
    /// The patrols of each cell (`[cx][cy]`), in list order.
    pub cells: Vec<Vec<Vec<Officer<T>>>>,
}

/// What the allocation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocResult<T> {
    /// `+0xED8 + 4·g`: patrols over the cells of gang g (the cell's share, counted in that gang's pass).
    pub per_gang: [i32; MAX_GANGS],
    /// The cells with their scores and shares.
    pub cells: Vec<Vec<Cell>>,
    /// Patrols dismissed (removed from their cell and list `+0x138`, back in the pool as a new policeman, 0x519950).
    pub dismissed: Vec<T>,
    /// Patrols set up: the policeman taken from the pool and his cell.
    pub created: Vec<(T, usize, usize)>,
    /// The pool sorts (0x577986 / 0x57F1F0): gang, seed before the pivot draw, random draws taken (pivot included).
    pub pool_sorts: Vec<(usize, u32, u32)>,
    /// Every dismissal and set-up in the original's order (run 35 K: the objects are copied one by one, a patrol
    /// set up and dismissed again in a later pass is two copies).
    pub events: Vec<AllocEvent<T>>,
}

/// One step of [`AllocResult::events`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocEvent<T> {
    /// A patrol back into the pool (`Policeman_from_detective` 0x519950).
    Dismissed(T),
    /// A pool policeman made the patrol of cell (cx, cy) (0x748A60, his order, `Patrol_start_pos`).
    Created(T, usize, usize),
}

/// Options for the original bugs of the allocation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AllocFixes {
    /// Proposed GP5: a cell where several gangs are present is processed in each of their passes, and every pass
    /// after the first finds its share already set to 0 and dismisses all its patrols — such cells end the week
    /// without patrols. The fix processes each cell once.
    pub gp5: bool,
}

/// `Police_allocate_patrols` 0x577450 after the cells: passes for gangs 0, 1, 2, 3 and then "none" (0xF); in each
/// pass every cell column by column, row by row:
/// - a gang pass takes the cells where that gang is present; it adds the cell's share to `per_gang[g]`, sorts the
///   pool ([`sort_top`], when it holds two or more) and the cell's patrols (the same) by attitude towards g, then
///   adjusts; the "none" pass takes the cells without any gang and only adjusts;
/// - adjust: while the cell has more patrols than its share the **last** one is dismissed (back to the end of the
///   pool); while it has fewer and the pool is not empty the pool's **first** policeman becomes a patrol of the
///   cell (a new detective, `Investigator12` copied by 0x748A60; his patrol order from a template of type 0xE
///   whose grid holds the cell's blocks; `place` is called for his start position, [`super::point::start_pos`],
///   which draws random numbers); then the share is set to 0.
///
/// Ascending attitude: the pool's front holds the policemen **least** hostile to the gang, so they patrol its
/// cells (the sort order is decoded, `sort_top`; the designers' intent behind it is not a code question).
pub fn allocate<T: Copy>(
    i: &AllocInput,
    state: &mut Patrols<T>,
    rng: &mut GameRng,
    fixes: AllocFixes,
    place: impl FnMut(&mut GameRng, T, usize, usize),
) -> AllocResult<T> {
    allocate_with(i, state, rng, fixes, place, |o| o)
}

/// [`allocate`] where a dismissed patrol goes back to the pool as `copy(id)`: the original appends a new object
/// (`Person11_ctor` + `Policeman_from_detective` 0x519950), not the patrol itself, so a cell entry that is still a
/// pool policeman (the weekly reference fix followed a dissolved patrol's id to him) leaves him in the pool and
/// adds his copy (run 35 K2, emulator: sadasd.01's third played week, two patrols with the id 0x120D). The event
/// is `Dismissed(copy)`; the copy's source is the cell's entry popped just before it.
pub fn allocate_with<T: Copy>(
    i: &AllocInput,
    state: &mut Patrols<T>,
    rng: &mut GameRng,
    fixes: AllocFixes,
    mut place: impl FnMut(&mut GameRng, T, usize, usize),
    mut copy: impl FnMut(T) -> T,
) -> AllocResult<T> {
    let total = patrol_total(i);
    let mut cells = cells(i, total, rng);
    let (cw, ch) = (cells.len(), cells.first().map_or(0, |c| c.len()));
    if state.cells.len() < cw {
        state.cells.resize(cw, Vec::new());
    }
    for col in state.cells.iter_mut() {
        if col.len() < ch {
            col.resize(ch, Vec::new());
        }
    }
    let mut done = vec![vec![false; ch]; cw];
    let mut res = AllocResult { per_gang: [0; MAX_GANGS], cells: Vec::new(), dismissed: Vec::new(), created: Vec::new(), pool_sorts: Vec::new(), events: Vec::new() };
    // the gang passes, then "none" (run 82 z: one pass per gang in play, four in a game of up to four gangs)
    let none = i.gangs.min(MAX_GANGS);
    for pass in 0..=none {
        for cx in 0..cw {
            for cy in 0..ch {
                let c = cells[cx][cy];
                let take = if pass == none { !c.gangs.iter().any(|&b| b) } else { c.gangs[pass] };
                if !take || (fixes.gp5 && done[cx][cy]) {
                    continue;
                }
                done[cx][cy] = true;
                let list = &mut state.cells[cx][cy];
                if pass < none {
                    res.per_gang[pass] += c.alloc;
                    if state.pool.len() > 1 {
                        let before = *rng;
                        state.pool = sort_top(rng, std::mem::take(&mut state.pool), pass);
                        let (mut r, mut n) = (before, 0u32);
                        while r.seed != rng.seed {
                            r.next();
                            n += 1;
                        }
                        res.pool_sorts.push((pass, before.seed, n));
                    }
                    if list.len() > 1 {
                        *list = sort_top(rng, std::mem::take(list), pass);
                    }
                }
                while list.len() as i32 > c.alloc {
                    let mut o = list.pop().expect("non-empty");
                    res.dismissed.push(o.id);
                    o.id = copy(o.id);
                    res.events.push(AllocEvent::Dismissed(o.id));
                    state.pool.push(o);
                }
                while (list.len() as i32) < c.alloc {
                    if state.pool.is_empty() {
                        break;
                    }
                    let o = state.pool.remove(0);
                    place(rng, o.id, cx, cy);
                    res.created.push((o.id, cx, cy));
                    res.events.push(AllocEvent::Created(o.id, cx, cy));
                    list.push(o);
                }
                cells[cx][cy].alloc = 0;
            }
        }
    }
    res.cells = cells;
    res
}
