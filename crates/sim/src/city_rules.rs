// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional per-game rules (the menu's Game Rules page, docs/player/game-rules.md). Code 0 of every rule is
//! OpenGOC's Standard value; for detectives and expansion that is also the 1998 game's value, for witnesses it is
//! the GL9 bar (16) and the 1998 value is [`Witnesses::Rare`]. These affect AI planning, police assignments and
//! who counts as a witness, and the mix of random hood types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct CityRules {
    pub detectives: Detectives,
    pub expansion: Expansion,
    pub witnesses: Witnesses,
    /// Use labelled skill order (G1) and allow the two relative weights below.
    pub g1: bool,
    /// Let rivals find robbery targets using their map positions (GA16).
    pub ga16: bool,
    pub top_hoods: Frequency,
    pub businessmen: Frequency,
    pub evaluate_block: bool,
    /// Add schools and hospitals to the places a gang can donate to.
    pub civic_donations: bool,
    /// Give well-funded AI gangs an occasional extra chance to plan a donation.
    pub rival_donations: bool,
    /// GRBRIBE: give well-funded AI gangs a regular chance to bribe the police chief.
    pub rival_bribes: bool,
    /// GRCARS: an AI gang's bought cars are placed by turns at its buildings, not all at the HQ.
    pub rival_cars: bool,
    /// No squealer tips (Game Rule `GTIP`, off by default): the attitude-triggered police tips of the order acts
    /// (`crime_commit::tip` / `tip_simple`) are not made, for every gang. Unconditional crime reports stay.
    pub no_tips: bool,
    pub collection: Collection,
}

/// Extra blocks reached from a paying stop on the player's collection route.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
#[derive(canonical::Encode)]
pub enum Collection {
    #[default]
    Block,
    Sides,
    Surrounding,
}

impl Collection {
    pub fn covers(self, dx: i32, dy: i32) -> bool {
        match self {
            Self::Block => dx == 0 && dy == 0,
            Self::Sides => dx.abs() + dy.abs() <= 1,
            Self::Surrounding => dx.abs().max(dy.abs()) <= 1,
        }
    }
}

/// Relative type weights, not guaranteed proportions of the resulting population.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
#[derive(canonical::Encode)]
pub enum Frequency {
    #[default]
    Standard,
    Fewer,
    More,
}

impl Frequency {
    fn decode(code: u8) -> Self {
        match code {
            1 => Self::Fewer,
            2 => Self::More,
            _ => Self::Standard,
        }
    }

    fn halves(self) -> i32 {
        match self {
            Self::Fewer => 1,
            Self::Standard => 2,
            Self::More => 3,
        }
    }
}

/// How easily a civilian who sees a crime becomes a witness (BUGS.md GL9): he must dislike the criminal's gang
/// more than he fears it by more than [`Witnesses::min`]. Only the game binary applies it
/// (`PeopleOptions::witness_by_rule`); the sim harnesses keep the 1998 bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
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
    pub const CLASSIC: CityRules = CityRules { witnesses: Witnesses::Rare, ..Self::STANDARD };
    /// OpenGOC's recommended values: what a new game got before the Game Rules page (= `default()`).
    pub const STANDARD: CityRules = CityRules {
        detectives: Detectives::Standard, expansion: Expansion::Normal, witnesses: Witnesses::Standard,
        g1: false, ga16: false, top_hoods: Frequency::Standard, businessmen: Frequency::Standard,
        collection: Collection::Block, evaluate_block: false, civic_donations: false, rival_donations: false,
        rival_bribes: false, rival_cars: false, no_tips: false,
    };
    /// The Easier preset: rivals grow more slowly and the police rarely find a witness against your hoods.
    pub const EASIER: CityRules = CityRules { expansion: Expansion::Slow, collection: Collection::Sides, evaluate_block: true, ..Self::CLASSIC };
    /// The Harder preset: rivals grow faster, more minor crimes get a detective and witnesses are common.
    pub const HARDER: CityRules = CityRules { detectives: Detectives::Many, expansion: Expansion::Fast, witnesses: Witnesses::Common, ..Self::STANDARD };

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
            ..Self::STANDARD
        }
    }

    pub fn with_collection(mut self, code: u8) -> Self {
        self.collection = match code {
            1 => Collection::Sides,
            2 => Collection::Surrounding,
            _ => Collection::Block,
        };
        self
    }

    pub fn with_hood_mix(mut self, top: u8, business: u8) -> Self {
        self.top_hoods = Frequency::decode(top);
        self.businessmen = Frequency::decode(business);
        self
    }

    /// Reweight a fresh copy for HoodGen_roll (0x4F2730). The labelled legacy table identifies
    /// type 4 as the all-rounder and 6/7 as business specialists. Use half units so even the
    /// smallest positive weight can be halved. Never rescale Standard: it would change rand % total.
    /// Forced types and all skill ranges stay untouched.
    pub fn hood_table(self, source: &formats::tables::hoods::CharacterGeneration) -> formats::tables::hoods::CharacterGeneration {
        let mut table = source.clone();
        if !self.g1 {
            return table;
        }
        table.align_legacy_rows();
        if !source.supports_mix() || (self.top_hoods, self.businessmen) == (Frequency::Standard, Frequency::Standard) {
            return table;
        }
        // Keep every row reachable by the 15-bit generator. Ignore invalid or oversized overrides.
        if source.types.iter().any(|t| !(1..=formats::tables::hoods::CharacterGeneration::PACK_MAX_WEIGHT).contains(&t.weight)) {
            return table;
        }
        for (id, t) in table.types.iter_mut().enumerate() {
            t.weight *= match id {
                4 => self.top_hoods,
                6 | 7 => self.businessmen,
                _ => Frequency::Standard,
            }.halves();
        }
        table.total_weight = table.types.iter().map(|t| t.weight).sum();
        if table.total_weight > 32768 {
            let mut unchanged = source.clone();
            unchanged.align_legacy_rows();
            unchanged
        } else {
            table
        }
    }

    fn rival_ai_bits(self) -> u8 {
        (if self.rival_bribes { Self::RIVAL_AI_BRIBES } else { 0 }) | (if self.rival_cars { Self::RIVAL_AI_CARS } else { 0 })
            | (if self.no_tips { Self::RULE_NO_TIPS } else { 0 })
    }

    /// Kind 8 subtype at +0x44 (0x6FD860), not the block type or a translated name.
    pub fn accepts_civic_donation(self, kind: u8, subtype: u8) -> bool {
        self.civic_donations && kind == 8 && matches!(subtype, 5 | 11)
    }

    const TAG_RIVAL_DONATIONS: u8 = 0x2E;
    /// The on / off Game Rules of this record, one bit each: 1 GRBRIBE, 2 GRCARS, 4 GTIP (a reader that does not know
    /// a bit ignores it).
    const TAG_RIVAL_AI: u8 = 0x34;
    const RIVAL_AI_BRIBES: u8 = 1;
    const RIVAL_AI_CARS: u8 = 2;
    const RULE_NO_TIPS: u8 = 4;
    const TAG_DONATIONS: u8 = 0x2D;
    const TAG_EVALUATE: u8 = 0x2A;
    const TAG_COLLECTION: u8 = 0x29;
    const TAG: u8 = 0x25;
    const TAG_HOOD_MIX: u8 = 0x27;
    const TAG_BALANCE: u8 = 0x28;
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
        self.append_rules(fan, witnesses_always, false);
    }

    /// Keep both choices even when off if already recorded or overriding a legacy launcher setting.
    pub fn append_rules(self, fan: &mut Option<Vec<u8>>, witnesses_always: bool, record_balance: bool) {
        if record_balance || self.g1 || self.ga16 {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_BALANCE, 2, 0, 0, 0, self.g1 as u8, self.ga16 as u8]);
        }
        if (self.detectives, self.expansion) != (Detectives::default(), Expansion::default()) {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG, 2, 0, 0, 0, self.detectives as u8, self.expansion as u8]);
        }
        if (self.top_hoods, self.businessmen) != (Frequency::Standard, Frequency::Standard) {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_HOOD_MIX, 2, 0, 0, 0, self.top_hoods as u8, self.businessmen as u8]);
        }
        if self.rival_donations {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_RIVAL_DONATIONS, 1, 0, 0, 0, 1]);
        }
        if self.rival_ai_bits() != 0 {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_RIVAL_AI, 1, 0, 0, 0, self.rival_ai_bits()]);
        }
        if self.civic_donations {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_DONATIONS, 1, 0, 0, 0, 1]);
        }
        if self.evaluate_block {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_EVALUATE, 1, 0, 0, 0, 1]);
        }
        if self.collection != Collection::Block {
            fan.get_or_insert_with(Vec::new).extend_from_slice(&[Self::TAG_COLLECTION, 1, 0, 0, 0, self.collection as u8]);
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
    pub fn read_or(block: &[u8], missing: Witnesses) -> Self {
        Self::read_rules(block, missing, false, false)
    }

    /// Older saves left G1 and GA16 to the launcher. A saved choice takes precedence, including off.
    pub fn read_rules(block: &[u8], missing: Witnesses, g1: bool, ga16: bool) -> Self {
        Self::read_saved_rules(block, missing, g1, ga16).0
    }

    /// Also report whether the save supplied G1 and GA16, so saving again preserves an explicit off.
    pub fn read_saved_rules(mut block: &[u8], missing: Witnesses, g1: bool, ga16: bool) -> (Self, bool) {
        let mut balance = None;
        let mut rival_donations = false;
        let mut rival_ai = 0;
        let mut donations = false;
        let mut evaluate = false;
        let (mut top, mut business) = (0, 0);
        let mut collection = 0;
        let (mut d, mut e, mut wit) = (0, 0, None);
        while block.len() >= 5 {
            let tag = block[0];
            let len = u32::from_le_bytes(block[1..5].try_into().unwrap()) as usize;
            block = &block[5..];
            if len > block.len() {
                break;
            }
            match (tag, len) {
                (Self::TAG_RIVAL_DONATIONS, 1) => rival_donations = block[0] == 1,
                (Self::TAG_RIVAL_AI, 1) => rival_ai = block[0],
                (Self::TAG_DONATIONS, 1) => donations = block[0] == 1,
                (Self::TAG_EVALUATE, 1) => evaluate = block[0] == 1,
                (Self::TAG, 2) => (d, e) = (block[0], block[1]),
                (Self::TAG_BALANCE, 2) => balance = Some((block[0] == 1, block[1] == 1)),
                (Self::TAG_HOOD_MIX, 2) => (top, business) = (block[0], block[1]),
                (Self::TAG_COLLECTION, 1) => collection = block[0],
                (Self::TAG_WITNESSES, 1) => wit = Some(block[0]),
                _ => {}
            }
            block = &block[len..];
        }
        let mut r = Self::from_all_codes(d, e, wit.unwrap_or(0)).with_hood_mix(top, business);
        r.rival_donations = rival_donations;
        r.rival_bribes = rival_ai & Self::RIVAL_AI_BRIBES != 0;
        r.rival_cars = rival_ai & Self::RIVAL_AI_CARS != 0;
        r.no_tips = rival_ai & Self::RULE_NO_TIPS != 0;
        r.civic_donations = donations;
        r.evaluate_block = evaluate;
        r = r.with_collection(collection);
        (r.g1, r.ga16) = balance.unwrap_or((g1, ga16));
        if wit.is_none() {
            r.witnesses = missing;
        }
        (r, balance.is_some())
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
    fn hood_mix_reweights_only_recognised_random_types_and_round_trips() {
        use formats::tables::hoods::{CharacterGeneration, HoodType};
        let mut cg = CharacterGeneration {
            types: vec![HoodType { weight: 3, ..Default::default() }; 18],
            total_weight: 54, g1_available: false,
        };
        let aligned = CityRules { g1: true, ..CityRules::STANDARD };
        let rules = aligned.with_hood_mix(1, 2);
        assert_eq!(rules.hood_table(&cg), cg);
        cg.g1_available = true;
        assert_eq!(CityRules::STANDARD.hood_table(&cg), cg);
        let mixed = rules.hood_table(&cg);
        assert_eq!(mixed.total_weight, 111);
        for (id, t) in mixed.types.iter().enumerate() {
            assert_eq!(t.weight, match id { 4 => 3, 6 | 7 => 9, _ => 6 });
        }
        let mut fan = None;
        rules.append(&mut fan);
        let bytes = fan.unwrap();
        assert_eq!(CityRules::read(&bytes), rules);
        assert_eq!(CityRules::read(&bytes[..bytes.len() - 1]), aligned);
        assert_eq!(rules.with_hood_mix(3, 255), aligned);
    }

    #[test]
    fn saved_balance_overrides_legacy_switches_even_when_off() {
        for g1 in [false, true] {
            for ga16 in [false, true] {
                let rules = CityRules { g1, ga16, ..CityRules::STANDARD };
                assert_eq!(CityRules::read_rules(&[], Witnesses::Standard, g1, ga16), rules);
                let mut fan = None;
                rules.append_rules(&mut fan, false, true);
                let bytes = fan.unwrap();
                assert_eq!(CityRules::read_rules(&bytes, Witnesses::Standard, !g1, !ga16), rules);
                assert_eq!(CityRules::read_saved_rules(&bytes, Witnesses::Standard, !g1, !ga16), (rules, true));
                assert_eq!(CityRules::read_saved_rules(&bytes[..bytes.len() - 1], Witnesses::Standard, g1, ga16), (rules, false));
                assert_eq!(CityRules::read(&bytes[..bytes.len() - 1]), CityRules::STANDARD);
            }
        }
    }

    #[test]
    fn rival_donations_are_opt_in_and_independent_of_civic_sites() {
        for preset in [CityRules::STANDARD, CityRules::CLASSIC, CityRules::EASIER, CityRules::HARDER] {
            assert!(!preset.rival_donations);
            for civic_donations in [false, true] {
                let old = CityRules { civic_donations, ..preset };
                let mut bytes = None;
                old.append(&mut bytes);
                let bytes = bytes.unwrap_or_default();
                assert_eq!(CityRules::read(&bytes), old);
                let on = CityRules { rival_donations: true, ..old };
                let mut saved = None;
                on.append(&mut saved);
                let saved = saved.unwrap();
                assert_eq!(saved.len(), bytes.len() + 6);
                assert_eq!(CityRules::read(&saved), on);
            }
        }
    }

    #[test]
    fn rival_ai_rules_are_opt_in_and_round_trip() {
        for preset in [CityRules::STANDARD, CityRules::CLASSIC, CityRules::EASIER, CityRules::HARDER] {
            assert!(!preset.rival_bribes && !preset.rival_cars);
            let mut old = None;
            preset.append(&mut old);
            let old = old.unwrap_or_default();
            for (rival_bribes, rival_cars) in [(true, false), (false, true), (true, true)] {
                let on = CityRules { rival_bribes, rival_cars, rival_donations: true, ..preset };
                let mut saved = None;
                on.append(&mut saved);
                let saved = saved.unwrap();
                assert_eq!(saved.len(), old.len() + 12, "one record for both");
                assert_eq!(CityRules::read(&saved), on);
            }
        }
        // unknown bits are ignored; a truncated record is off
        let r = CityRules::read(&[0x34, 1, 0, 0, 0, 0xFC]);
        assert!(!r.rival_bribes && !r.rival_cars);
        assert!(!CityRules::read(&[0x34, 1, 0, 0, 0]).rival_bribes);
        assert!(CityRules::read(&[0x34, 1, 0, 0, 0, 0xFF]).rival_bribes);
    }

    #[test]
    fn no_tips_is_opt_in_and_round_trips() {
        for preset in [CityRules::STANDARD, CityRules::CLASSIC, CityRules::EASIER, CityRules::HARDER] {
            assert!(!preset.no_tips);
            let mut old = None;
            preset.append(&mut old);
            let old = old.unwrap_or_default();
            assert_eq!(CityRules::read(&old), preset);
            for rival_bribes in [false, true] {
                let on = CityRules { no_tips: true, rival_bribes, rival_donations: true, ..preset };
                let mut saved = None;
                on.append(&mut saved);
                let saved = saved.unwrap();
                // the rival donations record and one byte of the shared bit record
                assert_eq!(saved.len(), old.len() + 12);
                assert_eq!(CityRules::read(&saved), on);
            }
        }
        // only bit 4 of the shared record: GTIP alone
        assert_eq!(CityRules::read(&[CityRules::TAG_RIVAL_AI, 1, 0, 0, 0, 4]), CityRules { no_tips: true, ..CityRules::STANDARD });
        assert_eq!(CityRules::read(&[CityRules::TAG_RIVAL_AI, 1, 0, 0, 0]), CityRules::STANDARD);
    }

    #[test]
    fn civic_donations_add_only_two_subtypes_and_no_bytes_when_off() {
        for rules in [CityRules::STANDARD, CityRules::CLASSIC, CityRules::EASIER, CityRules::HARDER] {
            assert!(!rules.civic_donations);
            let mut old = None;
            rules.append(&mut old);
            let old = old.unwrap_or_default();
            assert_eq!(CityRules::read(&old), rules);
            let on = CityRules { civic_donations: true, ..rules };
            let mut saved = None;
            on.append(&mut saved);
            let saved = saved.unwrap();
            assert_eq!(CityRules::read(&saved), on);
            assert_eq!(saved.len(), old.len() + 6);
            for sub in 0..=u8::MAX {
                assert!(!rules.accepts_civic_donation(8, sub));
                assert!(!on.accepts_civic_donation(7, sub));
                assert_eq!(on.accepts_civic_donation(8, sub), matches!(sub, 5 | 11));
            }
        }
        assert_eq!(CityRules::read(&[CityRules::TAG_DONATIONS, 1, 0, 0, 0]), CityRules::STANDARD);
    }

    #[test]
    fn collection_is_opt_in_and_preserves_old_rules() {
        for r in [CityRules::default(), CityRules::CLASSIC, CityRules::HARDER] {
            assert_eq!(r.collection, Collection::Block);
        }
        assert_eq!(CityRules::EASIER.collection, Collection::Sides);
        for (code, count) in [(0, 1), (1, 5), (2, 9), (3, 1)] {
            let r = CityRules::STANDARD.with_collection(code);
            let mut fan = None;
            r.append(&mut fan);
            let bytes = fan.unwrap_or_default();
            assert_eq!(CityRules::read(&bytes), r);
            assert_eq!(CityRules::read(&bytes[..bytes.len().saturating_sub(1)]), CityRules::STANDARD);
            let area = crate::tick::order_business::hit_blocks(2, 2, 2, 5, 5);
            assert_eq!(area.iter().filter(|&&(x, y)| r.collection.covers(x - 2, y - 2)).count(), count);
        }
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
        assert_eq!(CityRules::read(&[0x25, 2, 0, 0, 0, 2, 2]), CityRules { detectives: Detectives::Many, expansion: Expansion::Fast, ..CityRules::STANDARD });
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
