// SPDX-License-Identifier: GPL-3.0-or-later
//! What happens to a gang that is out of the game (boss gone or bankrupt): `Gang_succession` 0x6D1410
//! (docs/systems/gang_split.md). If the gang is still strong compared with the others, its hoods form one or two
//! new gangs that take over its slot / a free slot and a share of its property and money.

/// What the succession test compares (one gang).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// `Gang_size` 0x6D8B80 (boss + accountant + `+0x48C` object + hood counts).
    pub size: i32,
    /// Blocks in the territory grid `+0x54C` (popcount).
    pub territory: i32,
    /// Cash `+0x514`.
    pub cash: i32,
}

/// The gang may live on (0x6D152B–0x6D166C) when, against the other gangs still in play: size ≥ the smallest
/// and ≥ largest / 5; territory likewise; cash ≥ 2000, ≥ the smallest and ≥ largest / 5. With no other gang in
/// play the minima stay at their start values (10000, 10000, 100 000 000), so the test fails.
pub fn qualifies(own: Standing, others: &[Standing]) -> bool {
    let (mut min_s, mut max_s, mut min_t, mut max_t, mut min_c, mut max_c) = (10_000, 0, 10_000, 0, 100_000_000, 0);
    for o in others {
        min_s = min_s.min(o.size);
        max_s = max_s.max(o.size);
        min_t = min_t.min(o.territory);
        max_t = max_t.max(o.territory);
        min_c = min_c.min(o.cash);
        max_c = max_c.max(o.cash);
    }
    own.size >= min_s
        && max_s / 5 <= own.size
        && own.territory >= min_t
        && max_t / 5 <= own.territory
        && own.cash >= 2000
        && min_c <= own.cash
        && max_c / 5 <= own.cash
}

/// Block types (block `+0x64`) that count as "free" for 0x666BC0 when no gang is present (block bytes
/// `+0x6A..+0x6D` all 0).
pub fn is_claimable_block_type(t: u32) -> bool {
    matches!(t, 1..=5 | 7 | 9..=18 | 0x2D | 0x31 | 0x32 | 0x35..=0x37)
}

/// A qualifying gang splits only if it has at least 3 hoods (`+0x148`) and the city has at least 100 free blocks
/// (0x666BC0); otherwise it just ends (0x6E01B0).
pub fn can_split(hoods: i32, free_blocks: i32) -> bool {
    hoods >= 3 && free_blocks >= 100
}

/// Sort key for choosing a new leader among the hoods (comparator 0x6D3810, highest first):
/// intelligence `+0x80` + 4 × byte `+0xB5` = skill 9 of the type-0x1D skill array `+0xAC` (struct order, the
/// last one: organisation, `formats::save::objects::person::Hood`; run 48 C).
pub fn leader_score(intelligence: u8, b5: u8) -> u32 {
    u32::from(intelligence) + 4 * u32::from(b5)
}

/// Share (percent) of a new gang: its hoods × 100 / the old gang's hood count before the split (C division).
pub fn share_pct(new_hoods: i32, old_hoods: i32) -> i32 {
    new_hoods.wrapping_mul(100) / old_hoods
}

/// The hood count the shares are taken of. The original reads the pool's count before the gangsters `+0x1BC` join it,
/// but splits them with the others (bug GX16): with most of them on the successor's side his share passes 100 %, and
/// the breakaway gets a rest below zero. `fix_gx16`: the count of everyone who is split.
pub fn share_base(pool: i32, with_gangsters: i32, fix_gx16: bool) -> i32 {
    if fix_gx16 {
        with_gangsters
    } else {
        pool
    }
}

/// Splits a value (`+0x32C..+0x340`, cash `+0x514`): the new gang gets `v * pct / 100`, the old keeps the rest.
pub fn split_value(v: i32, pct: i32) -> (i32, i32) {
    let n = pct.wrapping_mul(v) / 100;
    (n, v - n)
}

/// How many elements of a list (count `n`) go to the new gang: `n * pct / 100`, taken from the front of the list
/// (property lists) or at random (orders list `+0x19C`, see [`random_pick`]).
pub fn moved_count(n: i32, pct: i32) -> i32 {
    n.wrapping_mul(pct) / 100
}

/// Index of the order moved by one random pick (0x6D3097): `rand() % count` with the game RNG (0x712500); the
/// list is walked from the nearer end but the element is the same.
pub fn random_pick(r: i32, count: i32) -> i32 {
    r % count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GX16: 10 pool hoods and 4 gangsters; 13 follow the successor (12 and their leader), 1 breaks away. 10 rifles.
    #[test]
    fn gx16_the_breakaway_gets_no_less_than_nothing() {
        let rest = |fix| split_value(10, share_pct(12, share_base(10, 14, fix))).1;
        assert_eq!(rest(false), -2, "120 % of the rifles went to the successor");
        assert_eq!(rest(true), 2);
    }

    fn s(size: i32, territory: i32, cash: i32) -> Standing {
        Standing { size, territory, cash }
    }

    /// Golden: 0x6D1410 run in the emulator up to its decision (fabricated gangs: own vs sizes 20/5, territories
    /// 20/2, cash 10000/3000): qualifies for (10, 5, 5000), fails for territory 3 and for cash 2900.
    #[test]
    fn qualification_golden() {
        let others = [s(20, 20, 10_000), s(5, 2, 3000)];
        assert!(qualifies(s(10, 5, 5000), &others));
        assert!(!qualifies(s(10, 3, 5000), &others));
        assert!(!qualifies(s(10, 5, 2900), &others));
        assert!(!qualifies(s(10, 5, 5000), &[]));
    }

    #[test]
    fn split_arithmetic() {
        assert_eq!(share_pct(3, 10), 30);
        assert_eq!(split_value(5000, 30), (1500, 3500));
        assert_eq!(split_value(-999, 33), (-329, -670));
        assert_eq!(moved_count(7, 30), 2);
        assert!(can_split(3, 100) && !can_split(2, 500) && !can_split(5, 99));
        assert!(is_claimable_block_type(0x36) && !is_claimable_block_type(6));
        assert_eq!(leader_score(100, 50), 300);
        assert_eq!(random_pick(41, 7), 6);
    }
}
