// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional per-game rules (the menu's Game Rules page, docs/player/game-rules.md). Code 0 of every rule is
//! OpenGOC's Standard value; for detectives and expansion that is also the 1998 game's value, for witnesses it is
//! the GL9 bar (16) and the 1998 value is [`Witnesses::Rare`]. These affect AI planning, police assignments and
//! who counts as a witness, never human orders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CityRules {
    pub detectives: Detectives,
    pub expansion: Expansion,
    pub witnesses: Witnesses,
}

/// How easily a civilian who sees a crime becomes a witness (BUGS.md GL9): he must dislike the criminal's gang
/// more than he fears it by more than [`Witnesses::min`]. Only the game binary applies it
/// (`PeopleOptions::witness_by_rule`); the sim harnesses keep the 1998 bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Witnesses {
    /// OpenGOC's recommended bar, 16 (`crime_commit::GL9_WITNESS_MIN`).
    #[default]
    Standard,
    /// The 1998 game's bar, 64 (`crime_commit::WITNESS_MIN`): police street-crime cases are almost never solved.
    Rare,
    /// Any civilian who dislikes the gang more than he fears it (bar 0).
    Common,
}

impl Witnesses {
    /// The hostility-minus-fear margin a civilian must exceed.
    pub fn min(self) -> i32 {
        match self {
            Self::Standard => crate::tick::crime_commit::GL9_WITNESS_MIN,
            Self::Rare => crate::tick::crime_commit::WITNESS_MIN,
            Self::Common => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Detectives {
    #[default]
    Standard,
    More,
    Many,
}

impl Detectives {
    pub fn limit(self) -> i32 {
        match self {
            Self::Standard => 40,
            Self::More => 60,
            Self::Many => 80,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Expansion {
    #[default]
    Normal,
    Slow,
    Fast,
}

impl Expansion {
    /// Slow gangs plan new purchases, protection takeovers and extortion
    /// every other week. Other goals, including collections, still run.
    pub fn defer(self, kind: u8, week: u32) -> bool {
        self == Self::Slow && week % 2 == 1 && matches!(kind, 3 | 15 | 48)
    }

    pub fn search_budget(self, original: i32) -> i32 {
        match self {
            Self::Normal => original,
            Self::Slow => original / 2,
            Self::Fast => original.saturating_mul(2),
        }
    }

    /// Lower numbers get first choice of staff. Applies to all sources
    /// of buy-premises and extort orders, including rival protection.
    pub fn priority(self, kind: u8, original: u8) -> u8 {
        match (kind, self) {
            (6 | 18, Self::Fast) => original.saturating_sub(4),
            (6 | 18, Self::Slow) => original.saturating_add(4),
            _ => original,
        }
    }
}

impl CityRules {
    /// The 1998 game's value of every rule (the Game Rules page's Classic preset).
    pub const CLASSIC: CityRules = CityRules { detectives: Detectives::Standard, expansion: Expansion::Normal, witnesses: Witnesses::Rare };
    /// OpenGOC's recommended values: what a new game got before the Game Rules page (= `default()`).
    pub const STANDARD: CityRules = CityRules { detectives: Detectives::Standard, expansion: Expansion::Normal, witnesses: Witnesses::Standard };
    /// The Easier preset: rivals grow more slowly and the police rarely find a witness against your hoods.
    pub const EASIER: CityRules = CityRules { detectives: Detectives::Standard, expansion: Expansion::Slow, witnesses: Witnesses::Rare };
    /// The Harder preset: rivals grow faster, more minor crimes get a detective and witnesses are common.
    pub const HARDER: CityRules = CityRules { detectives: Detectives::Many, expansion: Expansion::Fast, witnesses: Witnesses::Common };

    pub fn from_codes(detectives: u8, expansion: u8) -> Self {
        Self::from_all_codes(detectives, expansion, 0)
    }

    /// From the stored codes (0/1/2 each; anything else is code 0).
    pub fn from_all_codes(detectives: u8, expansion: u8, witnesses: u8) -> Self {
        Self {
            detectives: match detectives {
                1 => Detectives::More,
                2 => Detectives::Many,
                _ => Detectives::Standard,
            },
            expansion: match expansion {
                1 => Expansion::Slow,
                2 => Expansion::Fast,
                _ => Expansion::Normal,
            },
            witnesses: match witnesses {
                1 => Witnesses::Rare,
                2 => Witnesses::Common,
                _ => Witnesses::Standard,
            },
        }
    }

    const TAG: u8 = 0x25;
    /// The witness rule has its own record, so a build that knows only the 0x25 record still reads detectives and
    /// expansion from a newer save (and skips this one).
    const TAG_WITNESSES: u8 = 0x26;

    /// Length-delimited extensions, skipped by readers predating these rules. Standard values write no bytes.
    pub fn append(self, fan: &mut Option<Vec<u8>>) {
        self.append_with(fan, false);
    }

    /// [`CityRules::append`]; `witnesses_always`: write the witness record also for Standard. The game does so under
    /// original behaviour, where a save without the record loads with the Classic (1998) witnesses
    /// ([`CityRules::read_or`]), so a Standard game saved there keeps Standard.
    pub fn append_with(self, fan: &mut Option<Vec<u8>>, witnesses_always: bool) {
        if (self.detectives, self.expansion) != (Detectives::default(), Expansion::default()) {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG, 2, 0, 0, 0, self.detectives as u8, self.expansion as u8]);
        }
        if witnesses_always || self.witnesses != Witnesses::default() {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_WITNESSES, 1, 0, 0, 0, self.witnesses as u8]);
        }
    }

    /// The rules of a save's extension block; a missing, unknown or truncated record is the Standard value (older
    /// saves and saves made by the 1998 game have none).
    pub fn read(block: &[u8]) -> Self {
        Self::read_or(block, Witnesses::Standard)
    }

    /// [`CityRules::read`] with the witnesses a save without the witness record gets: the current mode's default
    /// (Standard, or the 1998 Rare under original behaviour). Missing detectives / expansion are code 0, which is
    /// the 1998 value and the Standard one alike.
    pub fn read_or(mut block: &[u8], missing: Witnesses) -> Self {
        let (mut d, mut e, mut wit) = (0, 0, None);
        while block.len() >= 5 {
            let tag = block[0];
            let len = u32::from_le_bytes(block[1..5].try_into().unwrap()) as usize;
            block = &block[5..];
            if len > block.len() {
                break;
            }
            match (tag, len) {
                (Self::TAG, 2) => (d, e) = (block[0], block[1]),
                (Self::TAG_WITNESSES, 1) => wit = Some(block[0]),
                _ => {}
            }
            block = &block[len..];
        }
        let mut r = Self::from_all_codes(d, e, wit.unwrap_or(0));
        if wit.is_none() {
            r.witnesses = missing;
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_rules_round_trip_and_skip_unknown_records() {
        let mut plain = None;
        CityRules::default().append(&mut plain);
        assert_eq!(plain, None);
        for d in 0..3 {
            for e in 0..3 {
                let rules = CityRules::from_codes(d, e);
                assert_eq!(rules.detectives.limit(), [40, 60, 80][d as usize]);
                let mut fan = Some(vec![0xfe, 1, 0, 0, 0, 8]);
                rules.append(&mut fan);
                let bytes = fan.unwrap();
                assert_eq!(CityRules::read(&bytes), rules);
                assert_eq!(CityRules::read(&bytes[..bytes.len() - 1]), CityRules::default());
            }
        }
        assert_eq!(CityRules::from_codes(3, 255), CityRules::default());
    }

    #[test]
    fn witness_rule_has_its_own_record() {
        assert_eq!(CityRules::default(), CityRules::STANDARD);
        assert_eq!([Witnesses::Rare, Witnesses::Standard, Witnesses::Common].map(Witnesses::min), [64, 16, 0]);
        for (d, e, wit) in [(0, 0, 1), (0, 0, 2), (2, 1, 1), (1, 2, 2)] {
            let rules = CityRules::from_all_codes(d, e, wit);
            let mut fan = None;
            rules.append(&mut fan);
            let bytes = fan.unwrap();
            assert_eq!(CityRules::read(&bytes), rules);
            // a build that knows only the detectives / expansion record (len 2, tag 0x25) still finds it first
            let old = |b: &[u8]| b.len() >= 7 && b[0] == 0x25 && b[1] == 2;
            assert_eq!(old(&bytes), (d, e) != (0, 0));
            // a truncated witness record is ignored, the other rules kept
            assert_eq!(CityRules::read(&bytes[..bytes.len() - 1]), CityRules { witnesses: Witnesses::Standard, ..rules });
        }
        // a save of the first rules build (detectives / expansion only) loads with Standard witnesses
        assert_eq!(CityRules::read(&[0x25, 2, 0, 0, 0, 2, 2]), CityRules { detectives: Detectives::Many, expansion: Expansion::Fast, witnesses: Witnesses::Standard });
        assert_eq!(CityRules::read(&[]), CityRules::STANDARD);
        // under original behaviour a save without the record takes Classic; one with the record keeps it
        assert_eq!(CityRules::read_or(&[], Witnesses::Rare), CityRules::CLASSIC);
        assert_eq!(CityRules::read_or(&[0x25, 2, 0, 0, 0, 2, 2], Witnesses::Rare).witnesses, Witnesses::Rare);
        let mut fan = None;
        CityRules::STANDARD.append_with(&mut fan, true);
        let bytes = fan.unwrap();
        assert_eq!(bytes, [0x26, 1, 0, 0, 0, 0]);
        assert_eq!(CityRules::read_or(&bytes, Witnesses::Rare), CityRules::STANDARD);
        for wit in [Witnesses::Rare, Witnesses::Common] {
            let mut fan = None;
            CityRules { witnesses: wit, ..CityRules::STANDARD }.append(&mut fan);
            assert_eq!(CityRules::read_or(&fan.unwrap(), Witnesses::Standard).witnesses, wit);
        }
    }

    #[test]
    fn only_expansion_orders_change_pace() {
        for kind in 0..=255 {
            assert_eq!(Expansion::Normal.priority(kind, 8), 8);
            assert!(!Expansion::Normal.defer(kind, 1));
            assert_eq!(Expansion::Slow.defer(kind, 1), matches!(kind, 3 | 15 | 48));
            assert!(!Expansion::Slow.defer(kind, 2));
            assert_eq!(Expansion::Fast.priority(kind, 8), if matches!(kind, 6 | 18) { 4 } else { 8 });
        }
        assert_eq!([Expansion::Slow, Expansion::Normal, Expansion::Fast].map(|e| e.search_budget(100)), [50, 100, 200]);
    }
}
