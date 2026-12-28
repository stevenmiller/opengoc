// SPDX-License-Identifier: GPL-3.0-or-later
//! The game-object chunks of a save in one struct: 0, 1, 2, 3, 11, 13, 16, 18, 19, 20, 21, 23, 24, 25
//! (docs/formats/save_state.md).

use super::header::Layout;
use super::{city, economy, header, misc, report};
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct GameState {
    /// Which loader's layout the file uses (from the chunk 24 version).
    pub layout: Layout,
    /// Chunk 24.
    pub version: header::Version,
    /// Chunk 25.
    pub settings: header::Settings,
    /// Chunk 0.
    pub chunk0: misc::Chunk0,
    /// Chunk 11.
    pub chunk11: misc::Chunk11,
    /// Chunk 1.
    pub economy: economy::Economy,
    /// Chunk 2.
    pub city: city::City,
    /// Chunk 23.
    pub chunk23: misc::Chunk23,
    /// Chunk 21.
    pub chunk21: Vec<misc::Chunk21Entry>,
    /// Chunk 18.
    pub report: report::LastWeekReport,
    /// Chunk 20.
    pub chunk20: misc::Chunk20,
    /// Chunk 3.
    pub block_maps: misc::BlockMaps,
    /// Chunk 19.
    pub chunk19: misc::Chunk19,
    /// Chunk 16.
    pub chunk16: Vec<misc::Chunk16Entry>,
    /// Chunk 13.
    pub street_names: misc::StreetNames,
}

impl GameState {
    /// `chunk(id)` returns the data of a chunk. Parsed in the loader's read order.
    pub fn parse<'a>(chunk: impl Fn(u8) -> Result<&'a [u8]>) -> Result<GameState> {
        let version = header::parse_version(chunk(24)?)?;
        let layout = Layout::from_version(&version.text);
        let settings = header::parse_settings(chunk(25)?)?;
        let chunk0 = misc::parse_chunk0(chunk(0)?)?;
        let chunk11 = misc::parse_chunk11(chunk(11)?)?;
        let economy = economy::parse(chunk(1)?, layout)?;
        let city = city::parse(chunk(2)?, layout)?;
        let chunk23 = misc::parse_chunk23(chunk(23)?)?;
        let chunk21 = misc::parse_chunk21(chunk(21)?)?;
        let report = report::parse(chunk(18)?, layout)?;
        let chunk20 = misc::parse_chunk20(chunk(20)?)?;
        let blocks = city.blocks_w as usize * city.blocks_h as usize;
        let block_maps = misc::parse_block_maps(chunk(3)?, blocks)?;
        let chunk19 = misc::parse_chunk19(chunk(19)?)?;
        let chunk16 = misc::parse_chunk16(chunk(16)?)?;
        let street_names = misc::parse_street_names(chunk(13)?, city.blocks_w, city.blocks_h)?;
        Ok(GameState {
            layout,
            version,
            settings,
            chunk0,
            chunk11,
            economy,
            city,
            chunk23,
            chunk21,
            report,
            chunk20,
            block_maps,
            chunk19,
            chunk16,
            street_names,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::header::Layout;

    /// Spot checks on one saved game and one scenario (values read from the files with these parsers and
    /// cross-checked against the emulated load of `Week 25.011`, re/extract/emu_week25.tsv).
    #[test]
    fn known_values() {
        let Some(g) = crate::test_game_dir() else { return };
        let Ok(bytes) = std::fs::read(g.path("Saved Games/Week 25.011")) else {
            eprintln!("skipped: the install has no Saved Games/Week 25.011");
            return;
        };
        let save = super::super::parse(&bytes).unwrap().game;
        assert_eq!(save.layout, Layout::Saved);
        assert_eq!(save.version.text, "V1.0b2r291098-01(E)");
        assert_eq!((save.city.blocks_w, save.city.blocks_h), (40, 32));
        assert_eq!(save.city.blocks.len(), 1280);
        assert_eq!(save.city.cart.len(), 16);
        assert_eq!(save.city.slots.iter().flatten().count(), 1062);
        assert_eq!(save.economy.total, 171);
        assert_eq!(save.economy.businesses.len(), 171);
        assert_eq!(save.economy.illegal.len(), 15);
        assert_eq!((save.economy.profit_rows, save.economy.profit_cols), (27, 5));
        let phrases = save.report.phrases.as_ref().unwrap();
        assert!(!phrases.is_empty() && !phrases[0].is_empty());
        assert_eq!(save.report.entries.len(), 217);
        assert_eq!(save.street_names.vertical.len(), 41);
        assert_eq!(save.street_names.horizontal.len(), 33);
        assert!(!save.street_names.vertical[0].is_empty());

        let scene = super::super::parse(&std::fs::read(g.path("Scenarios/Scene1.dat")).unwrap()).unwrap().game;
        assert_eq!(scene.layout, Layout::Scenario);
        assert!(scene.economy.businesses.iter().all(|b| b.name.is_none() && b.phrases.is_none()));
        assert!(scene.report.phrases.is_none());

        let tut = super::super::parse(&std::fs::read(g.path("Tutorials/Tutorial3.dat")).unwrap()).unwrap().game;
        assert_eq!(tut.layout, Layout::Saved);
        assert_eq!(tut.settings.next_scenario.as_deref(), Some(&b"Scenarios\\Scene2.dat\0"[..]));
    }
}
