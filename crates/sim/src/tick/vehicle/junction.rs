// SPDX-License-Identifier: GPL-3.0-or-later
//! Junction queues (game table `+0x6F78`, 0x20-byte objects; docs/systems/vehicles.md "Junctions").
//!
//! A junction has a kind (byte 0), four 16-bit **go masks** (`+8 + 4·side`, side = approach side, bits 2–3 of a
//! vehicle's `+0x140`; nibble = lane, bits 4–5; bit = turn, bits 0–1) and a queue of vehicles (`+0x18` head,
//! `+0x1C` tail, linked through the vehicles' `+0x134` / `+0x138`). A vehicle may cross when its bit is set
//! (`Junction_may_go` 0x47CE20); a granted vehicle (`+0x140` bit 7) clears the bits of the movements that cross its
//! path (the claim functions, below). When the queue changes, the masks are reset to "all free" and the vehicles
//! are granted greedily in queue order, each granted one moved up behind the last granted one.
//!
//! The claim functions (0x47D450 kind 0, 0x47E0E0 / 0x47E9F0 kinds 1–6 by side, 0x47EC40 kinds 7–15) are leaf
//! functions of the form "if the vehicle may go: set (turn 3: clear) bit 7, AND the four masks, rotated by the
//! vehicle's side, with constants by lane and turn" — [`CLAIMS`] holds those constants, read from the original by
//! running each function in the emulator (`tools/junctioncase.py claims`; same for every side) and checked on
//! random masks (`tests/junction_cases`).

/// The `+0x140` lane bits of a vehicle, by the caller's vehicle id.
pub trait LaneBits {
    fn get(&self, v: u32) -> u32;
    fn set(&mut self, v: u32, bits: u32);
}

impl LaneBits for Vec<u32> {
    fn get(&self, v: u32) -> u32 {
        self[v as usize]
    }
    fn set(&mut self, v: u32, bits: u32) {
        self[v as usize] = bits;
    }
}

static FIX_GJ1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gj1(enabled: bool) {
    FIX_GJ1.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// One junction: kind, go masks, queue (front = head `+0x18`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Junction {
    pub kind: u8,
    pub masks: [u32; 4],
    pub queue: Vec<u32>,
}

/// One claim: the AND masks for the sides `side`, `side + 1`, `side + 2`, `side + 3` (16 bits; the upper half of
/// each mask is kept) and whether bit 7 ends up set (else cleared: turn 3 claims the junction without crossing).
type Claim = ([u16; 4], bool);

/// The four claim functions × lane (bits 4–5) × turn (bits 0–1).
#[rustfmt::skip]
pub const CLAIMS: [[[Claim; 4]; 4]; 4] = {
    const A0: [Claim; 4] = [([0xeeef, 0x1111, 0x3333, 0xffff], true), ([0xeeef, 0x1111, 0x3333, 0x0000], true), ([0x000f, 0x1111, 0x0000, 0x0000], true), ([0x0000, 0xeeee, 0xdddd, 0x3333], false)];
    const A1: [Claim; 4] = [([0xeef0, 0x1111, 0x3333, 0xffff], true), ([0xeef3, 0x1111, 0x3333, 0x0000], true), ([0x00f3, 0x1111, 0x0000, 0x0000], true), ([0x0000, 0xeeee, 0xdddd, 0x3333], false)];
    const A2: [Claim; 4] = [([0xef00, 0x1111, 0x3333, 0xffff], true), ([0xef33, 0x1111, 0x3333, 0x0000], true), ([0x0f33, 0x1111, 0x0000, 0x0000], true), ([0x0000, 0xeeee, 0xdddd, 0x3333], false)];
    const A3: [Claim; 4] = [([0xf000, 0x1111, 0x3333, 0xffff], true), ([0xf333, 0x1111, 0x3333, 0x0000], true), ([0xf333, 0x1111, 0x0000, 0x0000], true), ([0x0000, 0xeeee, 0xdddd, 0x3333], false)];
    const B0: [Claim; 4] = [([0xeeef, 0xfff1, 0x3333, 0xffff], true), ([0xeeef, 0xfff1, 0x3333, 0xfff0], true), ([0x000f, 0xfff1, 0x0000, 0xfff0], true), ([0x0000, 0xfff0, 0x0000, 0xfff0], false)];
    const B1: [Claim; 4] = [([0xeef0, 0xfff1, 0x3333, 0xffff], true), ([0xeef3, 0xfff1, 0x3333, 0xfff0], true), ([0x00f3, 0xfff1, 0x0000, 0xfff0], true), ([0x0000, 0xfff0, 0x0000, 0xfff0], false)];
    const B2: [Claim; 4] = [([0xef00, 0xfff1, 0x3333, 0xffff], true), ([0xef33, 0xfff1, 0x3333, 0xfff0], true), ([0x0f33, 0xfff1, 0x0000, 0xfff0], true), ([0x0000, 0xfff0, 0x0000, 0xfff0], false)];
    const B3: [Claim; 4] = [([0xf000, 0xfff1, 0x3333, 0xffff], true), ([0xf333, 0xfff1, 0x3333, 0xfff0], true), ([0xf333, 0xfff1, 0x0000, 0xfff0], true), ([0x0000, 0xfff0, 0x0000, 0xfff0], false)];
    const C: [Claim; 4] = [([0xffff, 0x1111, 0xfff3, 0xffff], true), ([0xffff, 0x1111, 0xfff3, 0x0000], true), ([0xffff, 0x1111, 0xfff0, 0x0000], true), ([0xfff0, 0x0000, 0xfff0, 0x0000], false)];
    const D: [Claim; 4] = [([0xffff, 0xfff1, 0xfff3, 0xffff], true), ([0xffff, 0xfff1, 0xfff3, 0xfff0], true), ([0xffff, 0xfff1, 0xfff0, 0xfff0], true), ([0xfff0, 0xfff0, 0xfff0, 0xfff0], false)];
    [[A0, A1, A2, A3], [B0, B1, B2, B3], [C, C, C, C], [D, D, D, D]]
};

/// Which claim function a junction kind uses for a vehicle (0x47D300): kind 0 → 0; 1–3 → 1 from sides 0 / 2 (bit
/// 2 clear), else 2; 4–6 the other way round; 7–15 → 3; other kinds none.
pub fn claim_fn(kind: u8, f140: u32) -> Option<usize> {
    let s2 = f140 & 4 != 0;
    match kind {
        0 => Some(0),
        1..=3 => Some(if s2 { 2 } else { 1 }),
        4..=6 => Some(if s2 { 1 } else { 2 }),
        7..=15 => Some(3),
        _ => None,
    }
}

impl Junction {
    /// `Junction_may_go` 0x47CE20(&f140): the vehicle's turn bit in the lane nibble of its side's mask.
    pub fn may_go(&self, f140: u32) -> bool {
        let side = ((f140 >> 2) & 3) as usize;
        let lane = (f140 >> 4) & 3;
        (self.masks[side] >> (4 * lane)) & (1 << (f140 & 3)) != 0
    }

    /// The claim (0x47D300 → 0x47D450 / 0x47E0E0 / 0x47E9F0 / 0x47EC40, by [`claim_fn`]).
    pub fn claim(&mut self, f140: &mut u32) {
        if let Some(f) = claim_fn(self.kind, *f140) {
            self.claim_with(f, f140);
        }
    }

    /// Claim function `f` (0 = 0x47D450, 1 = 0x47E0E0, 2 = 0x47E9F0, 3 = 0x47EC40): when the vehicle's turn bit is
    /// set in its side's mask — functions 0 / 1 test nibble 0 for lane 0 and **nibble 1 for lanes 1–3**, functions
    /// 2 / 3 nibble 0 whatever the lane (not the lane nibble `may_go` tests: GJ1) — bit 7 is set (turn 3: cleared)
    /// and the masks are ANDed with [`CLAIMS`] rotated by the side.
    pub fn claim_with(&mut self, f: usize, f140: &mut u32) {
        self.claim_lane(f, f140, FIX_GJ1.load(std::sync::atomic::Ordering::Relaxed));
    }

    fn claim_lane(&mut self, f: usize, f140: &mut u32, own_lane: bool) {
        let side = ((*f140 >> 2) & 3) as usize;
        let lane = ((*f140 >> 4) & 3) as usize;
        let turn = (*f140 & 3) as usize;
        // Reset only opens lane zero on narrow approaches.
        let nibble = if f >= 2 { 0 } else if own_lane { lane } else { lane.min(1) };
        if (self.masks[side] >> (4 * nibble)) & (1 << turn) == 0 {
            return;
        }
        let (and, go) = CLAIMS[f][lane][turn];
        *f140 = if go { *f140 | 0x80 } else { *f140 & !0x80 };
        for (k, a) in and.iter().enumerate() {
            self.masks[(side + k) & 3] &= 0xFFFF_0000 | u32::from(*a);
        }
    }

    /// `Junction_reset` 0x47D100(head): free the masks for the kind (kind 0: all of every side; 1–3: nibble 0 of
    /// every side, all of sides 0 / 2; 4–6: nibble 0, all of sides 1 / 3; 7–15: nibble 0 only), then claim for the
    /// head.
    fn reset(&mut self, lanes: &mut dyn LaneBits) {
        match self.kind {
            0 => self.masks.iter_mut().for_each(|m| *m |= 0xFFFF),
            1..=6 => {
                let odd = self.kind >= 4;
                for (i, m) in self.masks.iter_mut().enumerate() {
                    *m |= if (i & 1 == 1) == odd { 0xFFFF } else { 0xF };
                }
            }
            7..=15 => self.masks.iter_mut().for_each(|m| *m |= 0xF),
            _ => return,
        }
        if let Some(&h) = self.queue.first() {
            let mut f = lanes.get(h);
            self.claim(&mut f);
            lanes.set(h, f);
        }
    }

    /// Reset, then walk the queue from the head: every vehicle that may go now is moved up behind the last granted
    /// one and claims (the common tail of 0x47C910, 0x47CB50, 0x47EF00).
    fn regrant(&mut self, lanes: &mut dyn LaneBits) {
        self.reset(lanes);
        if self.queue.is_empty() {
            return;
        }
        let mut last = 0usize;
        for i in 1..self.queue.len() {
            let v = self.queue[i];
            let mut f = lanes.get(v);
            if self.may_go(f) {
                self.queue.remove(i);
                last += 1;
                self.queue.insert(last, v);
                self.claim(&mut f);
                lanes.set(v, f);
            }
        }
    }

    /// `Junction_enter` 0x47CB50(v): not yet queued (`+0x140` bit 6): queue it (bit 6 set, bit 7 cleared) — alone:
    /// reset and claim; may go now: in front of the queue and claim; else at the back. Already queued, not
    /// granted and at the head: reset and walk again. Returns `+0x140` bit 7 (may cross).
    pub fn enter(&mut self, v: u32, lanes: &mut dyn LaneBits) -> bool {
        let f = lanes.get(v);
        if f & 0x40 == 0 {
            let mut f = (f & !0x80) | 0x40;
            if self.queue.is_empty() {
                self.queue.push(v);
                lanes.set(v, f);
                self.reset(lanes);
            } else if self.may_go(f) {
                self.queue.insert(0, v);
                self.claim(&mut f);
                lanes.set(v, f);
            } else {
                self.queue.push(v);
                lanes.set(v, f);
            }
        } else if f & 0x80 == 0 && self.queue.first() == Some(&v) {
            self.regrant(lanes);
        }
        lanes.get(v) & 0x80 != 0
    }

    /// `Junction_leave` 0x47C910(v): when queued (bit 6) and the queue is not empty: out of the queue, bit 6
    /// cleared, reset and walk.
    pub fn leave(&mut self, v: u32, lanes: &mut dyn LaneBits) {
        let f = lanes.get(v);
        if self.queue.is_empty() || f & 0x40 == 0 {
            return;
        }
        self.queue.retain(|&x| x != v);
        lanes.set(v, f & !0x40);
        self.regrant(lanes);
    }

    /// `Junction_requeue` 0x47EF00(v) (v queued): to the back of the queue, reset and walk.
    pub fn requeue(&mut self, v: u32, lanes: &mut dyn LaneBits) {
        self.queue.retain(|&x| x != v);
        self.queue.push(v);
        self.regrant(lanes);
    }
}

#[cfg(test)]
mod lane_tests {
    use super::*;

    #[test]
    fn gj1_following_car_can_claim_its_open_lane() {
        for f in 0..=1 {
            let mut j = Junction { masks: [0xffff; 4], ..Default::default() };
            let mut head = 0x20;
            j.claim_lane(f, &mut head, false);
            assert_ne!(head & 0x80, 0);
            assert!(j.may_go(0x20));
            let mut next = 0x20;
            j.claim_lane(f, &mut next, false);
            assert_eq!(next, 0x20);
            j.claim_lane(f, &mut next, true);
            assert_eq!(next, 0xa0);
        }
    }

    #[test]
    fn gj1_only_changes_wide_approaches_and_upper_lanes() {
        for f in 0..4 {
            for lane in 0..4 {
                for mask in [1, 16, 256, 4096] {
                    let mut j = Junction { masks: [mask; 4], ..Default::default() };
                    let mut bits = lane << 4;
                    let mut old = j.clone();
                    let mut original = bits;
                    old.claim_lane(f, &mut original, false);
                    j.claim_lane(f, &mut bits, true);
                    if f >= 2 || lane < 2 {
                        assert_eq!((j, bits), (old, original));
                    } else {
                        assert_eq!(bits & 128 != 0, mask == 1 << (4 * lane));
                        assert_eq!(original & 128 != 0, mask == 16);
                    }
                }
            }
        }
    }
}
