// SPDX-License-Identifier: GPL-3.0-or-later
//! The order allocation of the computer gangs' weekly planning, `Gang_ai_plan` 0x6D4690 (docs/systems/gang_ai.md
//! "Planning"): the goal tree's orders are grouped into **jobs** (`Gang_ai_group_jobs` 0x6D4290), the jobs sorted by
//! priority (the random-pivot list quicksort 0x6E9D80 = [`crate::plans::rand_sort`]), each job's manpower and skill
//! mask worked out (`Gang_ai_job_manpower` 0x6D5BA0) and the gang's free hoods shared out over the jobs: the first
//! man of a job becomes its lieutenant (`Gang_ai_new_lieutenant` 0x6D5870), the others join his squad, each the best
//! free hood for the job's mask (`Gang_ai_best_hood` 0x6D55E0, [`crate::gang_ai::best_hood`]).
//!
//! Pure functions on small views; the World glue (creating the type-0x1F lieutenants, giving them the orders with
//! `sim::plans`) is not done yet.

use crate::gang_ai::HoodView;
use crate::rng::GameRng;

/// Order types whose manpower byte `+0x15` counts towards a job's points (`+0x34`) in 0x6D4290: the block / place
/// orders. For any other type the **previous** counted order's manpower is used again (the local is not reset).
pub const POINT_TYPES: [u8; 15] = [0, 1, 2, 6, 7, 9, 12, 14, 15, 18, 19, 20, 23, 24, 26];

/// One order of the planning list as 0x6D4290 sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanOrder {
    /// `+0x04` the id of the goal-tree node that made it.
    pub node: i32,
    /// `+0x14` order type (`crime.txt` record).
    pub kind: u8,
    /// `+0x15` manpower (`crime.txt` record `+0x04`).
    pub men: u8,
    /// `+0x54` priority bonus (node `+0x40`; lower = earlier).
    pub bonus: i32,
}

/// A job (0x38 bytes, ctor 0x6E75C0).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Job {
    /// `+0x04` node id shared by its orders.
    pub node: i32,
    /// `+0x30` priority (lower first).
    pub priority: i32,
    /// `+0x34` points (the job takes no more orders from 10 on).
    pub points: i32,
    /// `+0x08` its orders (indices into the order list given to [`group_jobs`]), in order.
    pub orders: Vec<usize>,
}

/// `Gang_ai_group_jobs` 0x6D4290. `ai_priority(type)` = `crime.txt` AI priority byte (game `+0x1714 + 0x20 type`).
///
/// For each order in list order: it joins the first job with the same node id that has fewer than 10 points
/// (points += the counted manpower, priority = min(priority, AI priority + bonus)); each job with that node id that
/// is already full adds 4 to a penalty. Without such a job a new job is appended with priority = AI priority +
/// penalty — **without** the order's bonus (the bonus only counts for orders that join an existing job) — and
/// points = the counted manpower. Golden: tools/jobcases.py (test `gang_ai_jobs`).
pub fn group_jobs(orders: &[PlanOrder], ai_priority: &dyn Fn(u8) -> u8) -> Vec<Job> {
    group_jobs_with(orders, ai_priority, false)
}

/// [`group_jobs`] with the option to fix GA12 (BUGS.md): `fix_ga12` adds the first order's bonus to a new job's
/// priority and counts 0 points for the order types outside [`POINT_TYPES`]. What was intended is not observable in
/// the binary; the fix's form is a choice (run 50 c).
pub fn group_jobs_with(orders: &[PlanOrder], ai_priority: &dyn Fn(u8) -> u8, fix_ga12: bool) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    let mut carry = 0i32;
    for (i, o) in orders.iter().enumerate() {
        if POINT_TYPES.contains(&o.kind) {
            carry = i32::from(o.men);
        } else if fix_ga12 {
            carry = 0;
        }
        let mut penalty = 0;
        let mut added = false;
        for j in jobs.iter_mut() {
            if j.node != o.node {
                continue;
            }
            if j.points < 10 {
                if !j.orders.contains(&i) {
                    j.orders.push(i);
                }
                j.points += carry;
                let p = i32::from(ai_priority(o.kind)) + o.bonus;
                if p < j.priority {
                    j.priority = p;
                }
                added = true;
                break;
            }
            penalty += 4;
        }
        if !added {
            let bonus = if fix_ga12 { o.bonus } else { 0 };
            jobs.push(Job { node: o.node, priority: i32::from(ai_priority(o.kind)) + penalty + bonus, points: carry, orders: vec![i] });
        }
    }
    jobs
}

/// The jobs sorted by priority in `Gang_ai_plan` (0x6E9D80 with comparator 0x4027D4, random pivots: draws rand
/// when there are at least two jobs). Comparator 0x4027D4 → 0x6DA340: −1 when job a's `+0x30` < b's, 1 when
/// greater, else 0, the sign of `a − b` used here (run 48 C).
pub fn sort_jobs(jobs: &mut Vec<Job>, rng: &mut GameRng) {
    let mut idx: Vec<usize> = (0..jobs.len()).collect();
    let pr: Vec<i32> = jobs.iter().map(|j| j.priority).collect();
    crate::plans::rand_sort(&mut idx, rng, &mut |p, n| pr[p] - pr[n]);
    let old = std::mem::take(jobs);
    let mut slots: Vec<Option<Job>> = old.into_iter().map(Some).collect();
    *jobs = idx.into_iter().map(|i| slots[i].take().unwrap()).collect();
}

/// `+0x2A` of a job after 0x6D5BA0: the largest single manpower of its orders (the men the job needs at least).
pub fn job_min_men(plans: &[(u8, u8)]) -> i16 {
    plans.iter().map(|&(_, m)| i16::from(m)).max().unwrap_or(0).max(0)
}

/// `Gang_ai_new_lieutenant` 0x6D5870's choice: the free hood (not busy) with the highest
/// `(intelligence + Σ mask skills) / (1 + mask bits) + skill 9` (`+0xB5`), the first one on ties.
pub fn lieutenant_hood(mask: u16, hoods: &[HoodView]) -> Option<usize> {
    let mut best = None;
    let mut best_score = -1;
    for (i, h) in hoods.iter().enumerate() {
        if h.busy {
            continue;
        }
        let mut n = 1;
        let mut sum = i32::from(h.intelligence);
        for k in 0..10 {
            if mask & (1 << k) != 0 {
                n += 1;
                sum += i32::from(h.skills[k]);
            }
        }
        let s = sum / n + i32::from(h.skills[9]);
        if best_score < s {
            best_score = s;
            best = Some(i);
        }
    }
    best
}

/// A job as the allocation sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JobNeed {
    /// `+0x28` manpower (capped at 10).
    pub men: i16,
    /// `+0x2A` the largest single manpower.
    pub min: i16,
    /// `+0x2C` skill mask.
    pub mask: u16,
}

/// Who a job got: its lieutenant (`None` when 0x6D5870 found nobody) and the squad, as indices into the hood list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobMen {
    pub lieutenant: Option<usize>,
    /// The lieutenant slot was filled (0x6D5870 was called; a `None` lieutenant still counts as a man).
    pub has_lieutenant: bool,
    pub squad: Vec<usize>,
}

/// The man-sharing loops of `Gang_ai_plan` 0x6D4690 (code 0x6D4930..0x6D4BEE) over the sorted jobs and the gang's
/// plain hoods (list `+0x13C` in order). Chosen hoods leave the list (0x6D55E0 / 0x6D5870 remove them).
///
/// 1. Per job in order: while `men > 0`, `min > 0` and free hoods are left: lieutenant first, then squad members;
///    each man takes one off `men`, `min` and the free count.
/// 2. Rounds r = 1, 2, …: the first r jobs (counting only jobs with `men > 0`) get one more man each (`men` − 1);
///    stops when a round adds nobody or no free hood is left.
/// 3. Everyone left is spread over all jobs in turn (a job without lieutenant gets one first).
pub fn allocate_men(jobs: &mut [JobNeed], hoods: &[HoodView]) -> Vec<JobMen> {
    let mut left: Vec<usize> = (0..hoods.len()).collect();
    let mut free = hoods.iter().filter(|h| !h.busy).count() as i32;
    let mut out = vec![JobMen::default(); jobs.len()];
    let views = |left: &Vec<usize>| left.iter().map(|&i| hoods[i]).collect::<Vec<_>>();
    // one man for job j: Some(true) placed, Some(false) lieutenant slot filled by nobody, None no hood
    let take = |j: usize, left: &mut Vec<usize>, out: &mut Vec<JobMen>, mask: u16| -> bool {
        if !out[j].has_lieutenant {
            out[j].has_lieutenant = true;
            if let Some(k) = lieutenant_hood(mask, &views(left)) {
                out[j].lieutenant = Some(left.remove(k));
            }
            true
        } else if let Some(k) = crate::gang_ai::best_hood(mask, &views(left)) {
            out[j].squad.push(left.remove(k));
            true
        } else {
            false
        }
    };
    for j in 0..jobs.len() {
        if free <= 0 {
            break;
        }
        while jobs[j].men > 0 {
            if jobs[j].min < 1 || free < 1 {
                break;
            }
            if take(j, &mut left, &mut out, jobs[j].mask) {
                free -= 1;
                jobs[j].men -= 1;
                jobs[j].min -= 1;
            } else {
                // not reachable (run 47 V): the original loops forever here, but `free` counts the non-busy hoods
                // left and only drops when one is taken (or a lieutenant slot stays empty), and both pickers take
                // any non-busy hood (score >= 0 > -1), so a pick never fails while free > 0
                break;
            }
        }
    }
    let mut progress = true;
    let mut round = 0;
    if free > 0 {
        loop {
            if !progress {
                break;
            }
            round += 1;
            let mut k = 0;
            progress = false;
            for j in 0..jobs.len() {
                if jobs[j].men > 0 {
                    k += 1;
                    if take(j, &mut left, &mut out, jobs[j].mask) {
                        free -= 1;
                        progress = true;
                        jobs[j].men -= 1;
                    }
                }
                if !(k < round && free > 0) {
                    break;
                }
            }
            if free <= 0 {
                break;
            }
        }
        while free > 0 {
            let before = free;
            for j in 0..jobs.len() {
                if take(j, &mut left, &mut out, jobs[j].mask) {
                    free -= 1;
                }
                if free <= 0 {
                    break;
                }
            }
            if free == before || jobs.is_empty() {
                break; // the original loops forever here (0x6D4B34..0x6D4BF5, bug GA30 in docs/BUGS.md)
            }
        }
    }
    out
}

/// Comparator 0x4079DC → 0x6DA250 → `JobOrder_cmp` 0x6DA270(gang, a, b): by the `crime.txt` AI priority of the
/// order types (game `+0x1714 + 0x20 type`, unsigned bytes), then by the distance (`Pos_distance` 0x60ACF0) of each
/// order's end position (`Order_end_pos` 0x5674D0 on the plan's order at `+0x08`) from the gang's HQ position
/// `+0x2D0`; −1 / 0 / 1. The end positions are only worked out on a priority tie (and may draw rand there).
pub fn job_order_cmp(prio_a: u8, prio_b: u8, dist: &mut dyn FnMut() -> (i32, i32)) -> i32 {
    if prio_a < prio_b {
        return -1;
    }
    if prio_b < prio_a {
        return 1;
    }
    let (da, db) = dist();
    if da < db {
        -1
    } else {
        i32::from(db < da)
    }
}

/// `JobOrders_sort` 0x6E78A0 (the random-pivot list quicksort template of 0x4A1FB0 / 0x6E9D80,
/// [`crate::plans::rand_sort`]) with a comparator that itself needs the game's rand (its end-position search
/// `Pos_spiral_to_street` 0x608B00 draws): the same partition steps, `cmp(rng, pivot, node)`.
pub fn rand_sort_rng<T: Copy>(list: &mut Vec<T>, rng: &mut GameRng, cmp: &mut dyn FnMut(&mut GameRng, T, T) -> i32) {
    fn part<T: Copy>(
        list: &[T],
        pivot: T,
        rng: &mut GameRng,
        cmp: &mut dyn FnMut(&mut GameRng, T, T) -> i32,
    ) -> (Vec<T>, Vec<T>, Vec<T>) {
        let (mut g, mut e, mut l) = (Vec::new(), Vec::new(), Vec::new());
        for &node in list {
            let c = cmp(rng, pivot, node);
            if c < 0 {
                l.insert(0, node);
            } else if c > 0 {
                g.insert(0, node);
            } else {
                e.insert(0, node);
            }
        }
        (g, e, l)
    }
    fn sub<T: Copy>(list: &mut Vec<T>, rng: &mut GameRng, cmp: &mut dyn FnMut(&mut GameRng, T, T) -> i32) {
        let r = (rng.next() % list.len() as i32) as usize;
        let pivot = list.remove(r);
        let (mut g, e, mut l) = part(list, pivot, rng, cmp);
        if g.len() < l.len() {
            g.insert(0, pivot);
        } else {
            l.insert(0, pivot);
        }
        if g.len() > 1 {
            sub(&mut g, rng, cmp);
        }
        if l.len() > 1 {
            sub(&mut l, rng, cmp);
        }
        list.clear();
        list.extend(g);
        list.extend(e);
        list.extend(l);
    }
    let n = list.len();
    if n < 2 {
        return;
    }
    let r = (rng.next() % n as i32) as usize;
    let pivot = list[r];
    let (mut g, e, mut l) = part(list, pivot, rng, cmp);
    if g.len() > 1 {
        let r2 = (rng.next() % g.len() as i32) as usize;
        let p2 = g.remove(r2);
        let (mut g2, e2, mut l2) = part(&g, p2, rng, cmp);
        if l2.len() > g2.len() {
            g2.insert(0, p2);
        } else {
            l2.insert(0, p2);
        }
        if g2.len() > 1 {
            sub(&mut g2, rng, cmp);
        }
        if l2.len() > 1 {
            sub(&mut l2, rng, cmp);
        }
        g = g2;
        g.extend(e2);
        g.extend(l2);
    }
    if l.len() > 1 {
        sub(&mut l, rng, cmp);
    }
    list.clear();
    list.extend(g);
    list.extend(e);
    list.extend(l);
}

/// `Gang_ai_arm` 0x6DBFE0: the danger one order adds to its holder's arming score: by type goto / others 1, guard
/// (1) 5, patrol (14) 20, raid (21) 10, ambush (23) 30, kill (26) 10 with flag bit 2 (`+0x0C & 4`) else 20; plus the
/// place's risk (0x567660): 3 → 2, 1 → 1, anything else → 5.
pub fn arm_order_danger(kind: u8, flags: u32, risk: u8) -> i32 {
    let d = match kind {
        1 => 5,
        0xE => 20,
        0x15 => 10,
        0x17 => 30,
        0x1A => {
            if flags & 4 == 0 {
                20
            } else {
                10
            }
        }
        _ => 1,
    };
    d + match risk {
        3 => 2,
        1 => 1,
        _ => 5,
    }
}

/// The weapon hand-out at the end of `Gang_ai_arm` 0x6DBFE0, in the sorted member order — **lowest score first**:
/// the top-level partition (0x6DCD76..) calls `Score_compare` 0x6DD1E0 with ECX = pivot, EDX = node and puts the
/// nodes scoring below the pivot first, so the least exposed members get the best weapons (proposed bug GA15;
/// the recursive part 0x4A3EC0 = `ListSort`, EmuCall-verified in `crate::gang_ai_arm::list_sort`)). From local copies of the
/// gang's stock (`stock` = counts of weapon 10 `+0x32C`, 3 `+0x33C`, 1 `+0x338`, 2 `+0x334`, 9 `+0x330`) each member
/// gets the first kind still in stock in that order (one is used up), else 9. The gang's stock itself is not
/// changed. Each result goes to `Hood_set_weapon` 0x6F9970 (draws `rand() % 3` for weapons 1–3).
pub fn arm_handout(stock: [i32; 5], members: usize) -> Vec<u8> {
    const KINDS: [u8; 5] = [10, 3, 1, 2, 9];
    let mut left = stock;
    (0..members)
        .map(|_| match left.iter().position(|&c| c > 0) {
            Some(k) => {
                left[k] -= 1;
                KINDS[k]
            }
            None => 9,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rand_sort_rng_matches_rand_sort() {
        for n in 0..12usize {
            let keys: Vec<i32> = (0..n).map(|i| ((i * 7 + 3) % 5) as i32).collect();
            let mut a: Vec<usize> = (0..n).collect();
            let mut b = a.clone();
            let (mut ra, mut rb) = (GameRng::new(0x1234 + n as u32), GameRng::new(0x1234 + n as u32));
            crate::plans::rand_sort(&mut a, &mut ra, &mut |p, q| keys[p] - keys[q]);
            rand_sort_rng(&mut b, &mut rb, &mut |_, p, q| keys[p] - keys[q]);
            assert_eq!(a, b);
            assert_eq!(ra.seed, rb.seed);
        }
        assert_eq!(job_order_cmp(3, 5, &mut || unreachable!()), -1);
        assert_eq!(job_order_cmp(5, 3, &mut || unreachable!()), 1);
        assert_eq!(job_order_cmp(4, 4, &mut || (10, 2)), 1);
        assert_eq!(job_order_cmp(4, 4, &mut || (2, 2)), 0);
    }

    #[test]
    fn arming_pieces() {
        assert_eq!(arm_handout([1, 0, 2, 0, 1], 6), vec![10, 1, 1, 9, 9, 9]);
        assert_eq!(arm_handout([0, 1, 0, 1, 0], 3), vec![3, 2, 9]);
        assert_eq!(arm_order_danger(0x1A, 4, 3), 12);
        assert_eq!(arm_order_danger(0x1A, 0, 0), 25);
        assert_eq!(arm_order_danger(0x17, 0, 1), 31);
        assert_eq!(arm_order_danger(0, 0, 2), 6);
    }

    fn h(i: u8, s9: u8, busy: bool) -> HoodView {
        let mut skills = [10; 10];
        skills[9] = s9;
        HoodView { intelligence: i, skills, busy }
    }

    #[test]
    fn allocation_rounds() {
        let hoods: Vec<HoodView> = (0..7).map(|k| h(40 + k as u8, 0, k == 6)).collect();
        let mut jobs = [JobNeed { men: 3, min: 2, mask: 0 }, JobNeed { men: 2, min: 1, mask: 0 }];
        let r = allocate_men(&mut jobs, &hoods);
        // phase 1: job 0 gets 2 (lieutenant + 1), job 1 gets 1 (lieutenant); phase 2 round 1: job 0 +1;
        // round 2: job 0 has men 0 now → job 1 +1; then nothing left with men > 0, the last free hood is spread
        let n: Vec<usize> = r.iter().map(|m| m.squad.len() + usize::from(m.has_lieutenant)).collect();
        assert_eq!(n.iter().sum::<usize>(), 6);
        assert_eq!(r[0].lieutenant, Some(5));
        assert_eq!(r[1].lieutenant, Some(3));
    }
}
