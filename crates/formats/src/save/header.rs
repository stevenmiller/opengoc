// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunks 24 (version string) and 25 (40 bytes of game settings + scenario texts), and the choice between
//! the two save layouts.
//!
//! The exe has two loaders for the same container: `Game_load_saved` `0x657D90` (saved games and tutorials)
//! and the older `Game_load` `0x450F80` (the shipped scenarios). Their chunk layouts differ in a few places
//! (chunks 1, 2 and 18, see docs/formats/save_state.md). The game picks the loader with the flag at game
//! `+0x2EC2` (caller `0x7047D0`); in the shipped files the version string in chunk 24 tells them apart.

use crate::cur::Cur;
use crate::Result;

/// Which loader's layout a file uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum Layout {
    /// `Game_load` `0x450F80`: the shipped scenarios (`Scenarios\`, `Multiplayer Scenarios\`), version
    /// `V1.0b1r161098-01(E)`.
    Scenario,
    /// `Game_load_saved` `0x657D90`: saved games and tutorials, version `V1.0b2r291098-01(E)`.
    Saved,
}

impl Layout {
    /// Picks the layout from the chunk 24 version string. Only the two versions of the shipped files are
    /// known; anything that is not `V1.0b1…` is treated as [`Layout::Saved`]. The game never looks at the
    /// version: `Game_load_dispatch` 0x7047D0 picks the loader by how the file was chosen (the front end's
    /// scenario launch → `Game_load` unless game `+0x2EC2` is set; a tutorial (`+0x2EC2` = 1, set by
    /// `App_start_game` 0x72C00D) or a saved game → `Game_load_saved`). The version string gives the same answer
    /// for every shipped file.
    pub fn from_version(version: &str) -> Layout {
        if version.starts_with("V1.0b1") {
            Layout::Scenario
        } else {
            Layout::Saved
        }
    }
}

/// Chunk 24: `u32 len; char[len]` — the exe version that wrote the file (with its NUL). The loader reads it
/// into a temporary buffer and frees it without looking at it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Version {
    /// Without the trailing NUL, e.g. `V1.0b2r291098-01(E)`.
    pub text: String,
    /// The stored bytes as they are (normally `text` + NUL).
    pub raw: Vec<u8>,
}

pub fn parse_version(data: &[u8]) -> Result<Version> {
    let mut c = Cur::new(data, "save chunk 24");
    let n = c.count32()?;
    let raw = c.take(n)?.to_vec();
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let text = String::from_utf8_lossy(&raw[..end]).into_owned();
    super::finish(&c, 24)?;
    Ok(Version { text, raw })
}

/// Chunk 25.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Settings {
    /// 40 bytes read as one block into game `+0x25A8`: the new-game set-up (`game::setup::Setup::to_g25a8`):
    /// `+0x25A8` objective (0 free, 1 blocks, 2 money, 3 best score: `sim::game_end::Objective`), `+0x25AC`
    /// territory target (blocks), `+0x25B0` wealth target ($), `+0x25B4` power target (week), `+0x25B8` screen
    /// width, `+0x25BC` economy (byte 0) / opponents (byte 1), `+0x25C0` starting money (`Gang_init`), `+0x25C4`
    /// starting hoods, `+0x25C8` businesses (`Gang_place_hqs`), `+0x25CC` 0. Saves hold e.g. 0, 100, 100000, 20,
    /// 1024, 2, 10000, 10, 1, 0; the shipped scenarios and tutorials are all zero except `+0x25C4` = 3 (dword 7; the
    /// old note said `+0x25B4`).
    pub g_25a8: [u32; 10],
    /// Optional `u32 len; char[len]` → new buffer at game `+0x86D8`: the scenario's objective text in the
    /// tutorials ("With an election in progress, …"); absent (flag byte 0) elsewhere.
    pub objective: Option<Vec<u8>>,
    /// Optional `u32 len; char[len]` → game `+0x86DC`: file of the scenario to load next in the tutorials
    /// (`Scenarios\Scene2.dat`).
    pub next_scenario: Option<Vec<u8>>,
}

fn optional_blob(c: &mut Cur) -> Result<Option<Vec<u8>>> {
    // The flag is read as one byte into a zeroed u32 and tested for != 0.
    if c.u8()? == 0 {
        return Ok(None);
    }
    let n = c.count32()?;
    Ok(Some(c.take(n)?.to_vec()))
}

pub fn parse_settings(data: &[u8]) -> Result<Settings> {
    let mut c = Cur::new(data, "save chunk 25");
    let mut g_25a8 = [0u32; 10];
    for v in &mut g_25a8 {
        *v = c.u32()?;
    }
    let objective = optional_blob(&mut c)?;
    let next_scenario = optional_blob(&mut c)?;
    super::finish(&c, 25)?;
    Ok(Settings { g_25a8, objective, next_scenario })
}
