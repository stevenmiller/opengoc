// SPDX-License-Identifier: GPL-3.0-or-later
//! Mayor elections (docs/systems/election.md): the weekly step `Election_week` 0x4BD310 on the election object at
//! game `+0x2554` (save chunk 23), the vote shares 0x4BC1D0 / 0x4BC3F0, the winner and the candidate list.

/// A person's attitude toward gang `g` (`Actor_attitude` 0x5A4400): `(a[g] - b[g] + 256) >> 1`, 0..=255, 128 =
/// neutral. `a` = byte `+0x18 + g` (hostility), `b` = byte `+0x1C + g` (fear) of the person — names from the
/// Constants.txt comment of the split threshold, see docs/systems/gang_split.md. For `g > 3` the game returns 128.
pub fn attitude(a: u8, b: u8) -> u8 {
    ((i32::from(a) - i32::from(b) + 256) >> 1) as u8
}

/// Vote share of the two civilian candidates when no gang runs (0x4BC1D0), in percent; the second gets the rest.
///
/// `gang_blocks[g]` = blocks in gang `g`'s territory grid (`+0x54C`, popcount), `neutral` = blocks in no gang's
/// territory after the filter 0x4BC9C0 (see the doc), `att1[g]` = [`attitude`] of candidate 1 toward gang `g`.
/// A gang's blocks give candidate 1 the share `(256 - att1[g]) / 256`; the neutral blocks split evenly (odd: the
/// extra half block goes to candidate 1).
///
/// Any width (run 82 ab, Fan "up to 8 gangs"): the original's four, or a column per gang slot (a slot without a
/// gang has 0 blocks and adds nothing). The original adds the gangs in the order 0, 3, 2, 1; the sum wraps, so the
/// order does not matter.
pub fn two_candidate_shares<const N: usize>(neutral: i32, gang_blocks: [i32; N], att1: [u8; N]) -> (i32, i32) {
    let total = gang_blocks.iter().fold(neutral, |s, &n| s.wrapping_add(n));
    let mut num = ((neutral + (neutral & 1)) >> 1) << 8;
    for g in 0..N {
        num = num.wrapping_add((256 - i32::from(att1[g])).wrapping_mul(gang_blocks[g]));
    }
    let v1 = if total == 0 { 0 } else { num.wrapping_mul(100) / (total << 8) };
    (v1, 100 - v1)
}

/// Raw (not yet percent) votes of the two civilian candidates when gangs run (0x4BC5A0–0x4BC625):
/// `voters = max(neutral, 500)`; `sum1`, `sum2` = sum over the 4 gangs of each candidate's [`attitude`].
/// Note the crossing: candidate 1's count grows with candidate 2's attitudes.
pub fn civilian_votes(neutral: i32, sum1: i32, sum2: i32) -> (i32, i32) {
    let n = neutral.max(500);
    let a = sum1 >> 2;
    let b = (sum2 >> 2) + 1;
    let v1 = n.wrapping_mul(b) / (a + b + 1);
    (v1, n - v1)
}

/// Turns the 6 raw vote counts (candidate 1, candidate 2, up to 4 gang candidates) into percentages (0x4BC685):
/// each `v * 100 / total` (C division), and whatever is missing to 100 is added to candidate 1.
/// `total` = civilian voters + the gang candidates' counts.
pub fn to_percent(votes: [i32; 6], total: i32) -> [i32; 6] {
    let mut out = [0; 6];
    let mut sum = 0i32;
    for (o, v) in out.iter_mut().zip(votes) {
        *o = v.wrapping_mul(100) / total;
        sum = sum.wrapping_add(*o);
    }
    if sum < 100 {
        out[0] += 100 - sum;
    }
    out
}

/// The winner at the end of week 6 (0x4BD4D0): the first slot `1..=count` with the strictly highest share
/// (`votes[slot - 1]`), or `None` when every share is 0 (the original then reads through a null pointer).
pub fn winner(votes: [i32; 6], count: u8) -> Option<usize> {
    let mut best = 0;
    let mut slot = None;
    for s in 1..=usize::from(count).min(6) {
        if best < votes[s - 1] {
            best = votes[s - 1];
            slot = Some(s);
        }
    }
    slot
}

/// The election object (game `+0x2554`, chunk 23), as far as the weekly step is concerned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Election {
    /// `+0x01`: week of the election, 0 = no election.
    pub week: u8,
    /// `+0x04` (bit 7 of the saved packed byte): skip the next week increment once.
    pub hold: bool,
    /// `+0x08`: number of candidates (civilians + gangs).
    pub count: u8,
    /// `+0x0C`, `+0x10`: the two civilian candidates (ids; `None` = slot empty).
    pub civilians: [Option<u32>; 2],
    /// `+0x14..+0x20`: gang candidates (gang index), packed to the front.
    pub gangs: [Option<u8>; 4],
    /// `+0x24..+0x38`: shares in percent: civilian 1, civilian 2, gangs.
    pub votes: [i32; 6],
}

/// What [`Election::week_step`] asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing more this week (or no election running).
    None,
    /// Week 6: slot 1/2 = civilian candidate, 3.. = gang candidate `slot - 3`. A gang winner sets that gang's
    /// `+0x4CC` (its boss is mayor); a civilian winner becomes the new mayor object (game `+0x2A4`, type 0x20).
    Elected(usize),
    /// The election ended (week 7): the object is cleared.
    Ended,
}

impl Election {
    /// 0x4BCCC0 (gang): whether gang `g` is a candidate — the four gang slots `+0x14..+0x20` are searched whatever
    /// the count; `Some(3 + slot)` (the original's return byte) when found. Verified (emulator, `election_golden`).
    pub fn is_candidate(&self, g: u8) -> Option<u8> {
        self.gangs.iter().position(|&x| x == Some(g)).map(|i| 3 + i as u8)
    }

    /// `Election_enter` 0x4BC040 (gang): the first `count − 2` gang slots are compared by the gangs' index byte
    /// `+0xF8` (already in → nothing); then, unless that left the index at 4, the gang goes into slot
    /// `max(count − 2, 0)` and the count grows by one (so with fewer than 2 candidates the gang takes slot 0).
    /// A count above 6 would read / write past the four slots: not reachable (run 48 b): the count starts at 1 or 2
    /// (0x4BCD00) and only this function raises it, and only when the compare loop stopped below index 4, i.e. with
    /// `count − 2 <= 3`, so it never passes 6.
    /// Verified (emulator, `election_golden`).
    pub fn enter(&mut self, g: u8) {
        let n = i32::from(self.count) - 2;
        let mut i = 0usize;
        while (i as i32) < n {
            match self.gangs.get(i) {
                Some(&Some(x)) if x == g => return,
                Some(_) => i += 1,
                None => return,
            }
        }
        if i != 4 {
            self.gangs[i] = Some(g);
            self.count = self.count.wrapping_add(1);
        }
    }

    /// `Election_withdraw` 0x4BC0A0: removes gang `g` from the gang candidates (only when there are more than 2
    /// candidates; the later ones move down).
    pub fn withdraw(&mut self, g: u8) {
        if self.count <= 2 {
            return;
        }
        let n = usize::from(self.count) - 2;
        if let Some(i) = self.gangs[..n.min(4)].iter().position(|&x| x == Some(g)) {
            for k in i..n - 1 {
                self.gangs[k] = self.gangs[k + 1];
            }
            self.gangs[n - 1] = None;
            self.count -= 1;
        }
    }

    /// Recounts after the candidate lists changed: civilians + gangs (as the game does in 0x4BD090).
    pub fn recount(&mut self) {
        let c = self.civilians.iter().filter(|c| c.is_some()).count() + self.gangs.iter().filter(|g| g.is_some()).count();
        self.count = c as u8;
    }

    /// The week counter part of 0x4BD310, after the shares were computed: returns what happens this week.
    /// (`votes` must already hold this week's shares.)
    pub fn week_step(&mut self) -> Outcome {
        if self.week == 0 {
            return Outcome::None;
        }
        if self.hold {
            self.hold = false;
        } else {
            self.week = self.week.wrapping_add(1);
        }
        match self.week {
            0..=5 => Outcome::None,
            6 => match winner(self.votes, self.count) {
                Some(s) => Outcome::Elected(s),
                None => Outcome::None,
            },
            _ => {
                *self = Election::default();
                Outcome::Ended
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attitude_values() {
        assert_eq!(attitude(200, 10), 223);
        assert_eq!(attitude(0, 0), 128);
        assert_eq!(attitude(0, 255), 0);
        assert_eq!(attitude(255, 0), 255);
    }

    /// Golden: 0x4BC1D0 run in the emulator on fabricated gangs/grids (docs/systems/election.md "Verified").
    #[test]
    fn two_candidates_golden() {
        let att = [attitude(200, 10), attitude(100, 100), attitude(50, 200), attitude(0, 0)];
        assert_eq!(two_candidate_shares(8, [4, 2, 0, 2], att), (40, 60));
        assert_eq!(two_candidate_shares(0, [0; 4], att), (0, 100));
    }

    #[test]
    fn gang_election() {
        let (c1, c2) = civilian_votes(10, 4 * 128, 4 * 200);
        assert_eq!((c1, c2), (500 * 201 / 330, 500 - 500 * 201 / 330));
        let p = to_percent([c1, c2, 7, 7, 0, 0], 514);
        assert_eq!(p.iter().sum::<i32>(), 100);
    }

    /// Golden: 0x4BC3F0 in the emulator with 2 gang candidates whose vote helper 0x4BDA70 was stubbed to 7 each,
    /// 8 neutral blocks (-> 500 voters), candidate 1 = the attitudes of `two_candidates_golden`, candidate 2 all 128.
    #[test]
    fn gang_election_golden() {
        let sum1: i32 = [attitude(200, 10), attitude(100, 100), attitude(50, 200), attitude(0, 0)].iter().map(|&a| i32::from(a)).sum();
        let (c1, c2) = civilian_votes(8, sum1, 4 * 128);
        assert_eq!((c1, c2), (245, 255));
        assert_eq!(to_percent([c1, c2, 7, 7, 0, 0], 500 + 14), [49, 49, 1, 1, 0, 0]);
    }

    #[test]
    fn winner_and_withdraw() {
        assert_eq!(winner([30, 30, 40, 0, 0, 0], 3), Some(3));
        assert_eq!(winner([50, 50, 0, 0, 0, 0], 2), Some(1));
        assert_eq!(winner([0; 6], 2), None);
        let mut e = Election { week: 1, count: 4, civilians: [Some(1), Some(2)], gangs: [Some(0), Some(3), None, None], ..Default::default() };
        e.withdraw(0);
        assert_eq!((e.count, e.gangs), (3, [Some(3), None, None, None]));
        e.withdraw(2);
        assert_eq!(e.count, 3);
        let mut f = Election { week: 5, hold: true, count: 2, votes: [55, 45, 0, 0, 0, 0], ..Default::default() };
        assert_eq!(f.week_step(), Outcome::None);
        assert_eq!(f.week_step(), Outcome::Elected(1));
        assert_eq!(f.week_step(), Outcome::Ended);
        assert_eq!(f, Election::default());
    }
}
