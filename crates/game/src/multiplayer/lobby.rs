// SPDX-License-Identifier: GPL-3.0-or-later
//! What the host picks in the lobby (a scenario or a generated city, and the Game Rules), and the requests that
//! replace the running game on both PCs (Load, Restart, New City on the organiser's options page). OpenGOC
//! choices, not the original's lobby (docs/systems/multiplayer.md describes that one).
//!
//! Nothing here sends a file name, title or path: a scenario is a number in each PC's own list, and each PC checks
//! that its entry is the same file as the host's ([`Catalogue`]).
use super::*;
use serde::{Deserialize, Serialize};
use sim::city_rules::CityRules;

/// The city of a shared game.
#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// Entry `n` of the local scenario list (`Data\Scenario.txt`, or the independent pack's list).
    Scenario(u16),
    /// A generated city from this seed. `huge` (80 x 64 blocks) only in Independent mode.
    City { seed: u32, huge: bool },
}
impl Default for Choice {
    fn default() -> Self {
        Choice::Scenario(0)
    }
}

/// Largest Game Rules record accepted from the host.
const MAX_RULES: usize = 128;

/// The game the host chose: the city and the Game Rules in force.
#[derive(Clone, Debug, Default, Encode, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub choice: Choice,
    /// The host's Game Rules as the save record writes them ([`rules_record`]); none: as the scenario file loads
    /// them on each PC (the scripted tests).
    pub rules: Option<Vec<u8>>,
}

/// The Game Rules as one record, every rule written (`CityRules::append_rules` with all records).
pub fn rules_record(r: CityRules) -> Vec<u8> {
    let mut out = None;
    r.append_rules(&mut out, true, true);
    out.unwrap_or_default()
}

/// The rules of a record from the host: only a record this build writes the same way back.
pub fn read_rules(b: &[u8]) -> Option<CityRules> {
    if b.len() > MAX_RULES {
        return None;
    }
    let r = CityRules::read_rules(b, sim::city_rules::Witnesses::Standard, false, false);
    (rules_record(r) == b).then_some(r)
}

impl Game {
    pub fn new(choice: Choice, rules: CityRules) -> Self {
        Game { choice, rules: Some(rules_record(rules)) }
    }
    /// The Game Rules this game sets (`None`: those of the scenario file).
    pub fn city_rules(&self) -> Result<Option<CityRules>, String> {
        match &self.rules {
            None => Ok(None),
            Some(b) => read_rules(b).map(Some).ok_or_else(|| "Invalid Game Rules".into()),
        }
    }
    /// Whether this PC can play this kind of game at all (a huge city needs Independent mode).
    pub fn valid(&self, independent: bool) -> bool {
        self.city_rules().is_ok() && !matches!(self.choice, Choice::City { huge: true, .. } if !independent)
    }
    pub fn huge(&self) -> bool {
        matches!(self.choice, Choice::City { huge: true, .. })
    }
}

/// The host's choice with the check of the chosen scenario's file ([`Catalogue::check`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub game: Game,
    pub check: Hash,
}

/// Why a PC cannot play the host's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Missing {
    /// This PC's list has no scenario with that number (or its file cannot be read).
    Scenario,
    /// This PC's scenario with that number is another file, title or version.
    Different,
}

/// This PC's scenario list: titles for the lobby and a check of each entry (title, file name and contents).
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub titles: Vec<String>,
    checks: Vec<Option<Hash>>,
}

impl Catalogue {
    /// The scenario list of `g` (the independent pack's in Independent mode). Reads each scenario file once.
    pub fn load(g: &formats::GameDir) -> Self {
        let Ok(tables) = formats::tables::Tables::load(g) else { return Self::default() };
        let mut out = Self::default();
        for e in tables.scenarios.iter().take(usize::from(u16::MAX)) {
            let rel = format!("Scenarios/{}", e.file);
            let bytes = if g.is_independent() {
                g.pack_file(&rel).ok().flatten()
            } else {
                std::fs::read(g.path(&rel)).ok()
            };
            out.titles.push(e.title.clone());
            out.checks.push(bytes.map(|b| {
                let mut all = Vec::with_capacity(b.len() + e.title.len() + e.file.len() + 2);
                all.extend(e.title.as_bytes());
                all.push(0);
                all.extend(e.file.to_ascii_lowercase().as_bytes());
                all.push(0);
                all.extend(b);
                canonical::hash(&all)
            }));
        }
        out
    }

    /// The scenario's title on this PC.
    pub fn title(&self, n: u16) -> Option<&str> {
        self.titles.get(usize::from(n)).map(String::as_str)
    }
}

/// The check of a choice on this PC. Without a catalogue (scripted tests) only the first scenario is known.
pub fn check(cat: Option<&Catalogue>, c: Choice) -> Result<Hash, Missing> {
    match c {
        Choice::City { seed, huge } => {
            let mut b = b"city".to_vec();
            b.extend(seed.to_le_bytes());
            b.push(u8::from(huge));
            Ok(canonical::hash(&b))
        }
        Choice::Scenario(n) => match cat {
            None if n == 0 => Ok([0; 32]),
            None => Err(Missing::Scenario),
            Some(cat) => cat.checks.get(usize::from(n)).copied().flatten().ok_or(Missing::Scenario),
        },
    }
}

/// Whether this PC has the host's choice.
pub fn has(cat: Option<&Catalogue>, offer: &Offer) -> Result<(), Missing> {
    match check(cat, offer.game.choice)? {
        h if h == offer.check => Ok(()),
        _ => Err(Missing::Different),
    }
}

/// What the lobby says about a choice (`cat`: this PC's list, for the scenario's title).
pub fn describe(cat: Option<&Catalogue>, c: Choice) -> String {
    match c {
        Choice::Scenario(n) => match cat.and_then(|c| c.title(n)) {
            Some(t) => format!("Scenario {}: {t}", n + 1),
            None => format!("Scenario {}", n + 1),
        },
        Choice::City { seed, huge } => {
            format!("Generated city, seed {seed}, {}", if huge { "huge (80 x 64 blocks)" } else { "standard size (40 x 32 blocks)" })
        }
    }
}

/// The line for a PC that cannot play the host's choice.
pub fn missing_text(m: Missing, host: bool) -> &'static str {
    match (m, host) {
        (_, true) => "The other PC does not have this scenario. Choose another game.",
        (Missing::Scenario, false) => "This PC does not have the scenario the host chose. Ask the host to choose another game.",
        (Missing::Different, false) => {
            "This PC's scenario with that number is not the same as the host's. Use the same game data, or ask the host to choose another game."
        }
    }
}

/// Builds the city of `game` on this PC, the same way on every PC: no clock, the default leaders, the shared
/// generators. A generated city in Independent mode must pass the playability checks; a seed that fails is
/// refused, never replaced by another.
pub fn city(g: &formats::GameDir, game: &Game) -> Result<crate::session::Session, String> {
    use crate::session::Session;
    use crate::setup::{Leader, Setup};
    let rules = game.city_rules()?;
    let mut s = match game.choice {
        Choice::Scenario(n) => Session::shared_city_at(g, usize::from(n))?,
        Choice::City { seed, huge } => {
            let setup = Setup { rules: rules.unwrap_or(Setup::default().rules), ..Setup::default() };
            let leader = Leader::default();
            let s = if g.is_independent() {
                crate::independent_city::start(g, &setup, &leader, huge, Some(seed), None)?
            } else if huge {
                return Err("A huge city needs Independent mode".into());
            } else {
                Session::build_city(g, &setup, &leader, seed, &[], sim::map_size::MapSize::ORIGINAL, sim::gang_slots::ORIGINAL_GANGS, None, None, None)?
            };
            Session::shared_finish(s, sim::rng::CrtRng::default())?
        }
    };
    if let Some(r) = rules {
        s.world.city_rules = r;
    }
    Ok(s)
}

/// A seed for a new generated city (from the operating system's hasher keys, like the single-player random seed
/// of Independent mode).
pub fn random_seed(n: u64) -> u32 {
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new().hash_one(n) as u32
}

/// What the host asks the other player to agree to. The game is replaced on both PCs with the same seats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Proposal {
    /// The same game again from its start.
    Restart,
    /// A new generated city with the same Game Rules.
    NewCity { offer: Offer },
    /// One of the host's checkpoints (a game this PC must have played, with this seat's gang and colour).
    Load { manifest: Hash, week: u32, roster: Roster, offer: Offer },
}

impl Proposal {
    /// The question the other player answers.
    pub fn question(&self, cat: Option<&Catalogue>) -> String {
        match self {
            Proposal::Restart => "The host asks to restart this game from its start.".into(),
            Proposal::NewCity { offer } => format!("The host asks to start a new city ({}).", describe(cat, offer.game.choice)),
            Proposal::Load { week, .. } => format!("The host asks to load the checkpoint of week {week}."),
        }
    }
}

/// Why the other player said no.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// They answered No.
    No,
    /// That PC did not play the other gang in the checkpoint's game.
    NotTheirGame,
    /// That PC lacks the scenario.
    Missing,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::No => "The other player said no.",
            Refusal::NotTheirGame => "The other PC did not play the other gang in that checkpoint's game.",
            Refusal::Missing => "The other PC does not have that game's scenario.",
        }
    }
    /// The same, as the refusing PC's player reads it.
    pub fn own_text(self) -> &'static str {
        match self {
            Refusal::No => "You said no.",
            Refusal::NotTheirGame => "Refused: this PC did not play the other gang in that checkpoint's game.",
            Refusal::Missing => "Refused: this PC does not have that game's scenario.",
        }
    }
}

/// What the host's organiser asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Restart,
    NewCity,
    Load(std::path::PathBuf),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_records_round_trip_and_refuse_others() {
        use sim::city_rules::*;
        let presets = [CityRules::CLASSIC, CityRules::STANDARD, CityRules::EASIER, CityRules::HARDER];
        let mut custom = CityRules::STANDARD;
        custom.civic_donations = true;
        custom.rival_donations = true;
        custom.rival_bribes = true;
        custom.rival_cars = true;
        custom.no_tips = true;
        custom.g1 = true;
        custom.ga16 = true;
        custom.collection = Collection::Surrounding;
        custom.top_hoods = Frequency::More;
        for r in presets.into_iter().chain([custom]) {
            let b = rules_record(r);
            assert_eq!(read_rules(&b), Some(r), "{r:?}");
            assert_eq!(Game::new(Choice::default(), r).city_rules(), Ok(Some(r)));
        }
        // a record this build would not write
        let mut b = rules_record(CityRules::STANDARD);
        b.extend([0x2E, 1, 0, 0, 0, 0]);
        assert_eq!(read_rules(&b), None);
        assert!(read_rules(&vec![0; MAX_RULES + 1]).is_none());
        assert!(!Game { choice: Choice::default(), rules: Some(vec![1, 2, 3]) }.valid(true));
    }

    /// The handshake names what differs: Independent mode, then each fix switch that is on only on one PC.
    #[test]
    fn the_handshake_says_which_mode_or_fixes_differ() {
        use super::super::transport::Compatibility;
        let base = Compatibility { schema: 1, build: [1; 32], data: [2; 32], rules: [0; 32], independent: false, original: false, fixes: vec![] };
        // the digest of a fix list, as `Compatibility::new` makes it (checked by the other side)
        let with = |fixes: &[&str], original: bool| {
            let mut c = base.clone();
            c.fixes = fixes.iter().map(|s| s.to_string()).collect();
            c.original = original;
            let mut ids = crate::fixes::SWITCHES.to_vec();
            ids.sort_unstable();
            let mut bytes = vec![u8::from(original)];
            for id in ids {
                bytes.extend(id.as_bytes());
                bytes.extend([0, u8::from(fixes.contains(&id))]);
            }
            c.rules = canonical::hash(&bytes);
            c
        };
        let (a, b) = (with(&["GA1", "GN1"], false), with(&["GL1", "GN1"], false));
        assert_eq!(a.check(&a.clone()), Ok(()));
        let e = a.check(&b).unwrap_err();
        assert!(e.contains("On only on this PC: GA1.") && e.contains("On only on the other PC: GL1."), "{e}");
        let e = a.check(&with(&["GA1", "GN1"], true)).unwrap_err();
        assert!(e.contains("The other PC uses original behavior"), "{e}");
        let mut indep = a.clone();
        indep.independent = true;
        assert!(a.check(&indep).unwrap_err().contains("The other PC runs in Independent mode"));
        assert!(indep.check(&a).unwrap_err().contains("This PC runs in Independent mode"));
        // a list that does not match its digest, or names an unknown switch, is not a handshake
        let mut forged = a.clone();
        forged.fixes = vec!["GN1".into()];
        assert!(a.check(&forged).unwrap_err().contains("Invalid"));
        let mut unknown = with(&["GA1", "GN1"], false);
        unknown.fixes.push("ZZ9".into());
        assert!(a.check(&unknown).unwrap_err().contains("Invalid"));
        let mut data = a.clone();
        data.data = [9; 32];
        assert!(a.check(&data).unwrap_err().contains("same game data"));
    }

    #[test]
    fn checks_name_what_is_missing() {
        let cat = Catalogue { titles: vec!["A".into(), "B".into()], checks: vec![Some([1; 32]), None] };
        let offer = |choice, check| Offer { game: Game { choice, rules: None }, check };
        assert_eq!(has(Some(&cat), &offer(Choice::Scenario(0), [1; 32])), Ok(()));
        assert_eq!(has(Some(&cat), &offer(Choice::Scenario(0), [2; 32])), Err(Missing::Different));
        assert_eq!(has(Some(&cat), &offer(Choice::Scenario(1), [1; 32])), Err(Missing::Scenario));
        assert_eq!(has(Some(&cat), &offer(Choice::Scenario(7), [1; 32])), Err(Missing::Scenario));
        let city = Choice::City { seed: 9, huge: false };
        assert_eq!(has(None, &offer(city, check(None, city).unwrap())), Ok(()));
        assert_eq!(has(None, &offer(city, [0; 32])), Err(Missing::Different));
        assert!(!Game { choice: Choice::City { seed: 1, huge: true }, rules: None }.valid(false));
        assert!(Game { choice: Choice::City { seed: 1, huge: true }, rules: None }.valid(true));
        assert!(describe(Some(&cat), Choice::Scenario(1)).ends_with(": B"));
    }
}
