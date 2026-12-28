// SPDX-License-Identifier: GPL-3.0-or-later
//! The original's user-visible strings, read from the installed `selected executable` by virtual address.
//!
//! The simulation names things the player sees (the building window's lines, for now) but must not carry the
//! original's text in this repository: the strings are read from the player's install at load time instead. A
//! missing or other-version exe leaves every field at its generic fallback (a plain wording written here, never the
//! original's), so the simulation still runs; the caller sees a gap, not a crash. Nothing in this file is a copy of
//! the original's text — only addresses and lengths.

use crate::{Error, GameDir};
use std::collections::HashMap;

pub const PACK_ENCOUNTERS: &str = "world/encounters.bin";

fn encounter_classes(dir: &GameDir) -> crate::Result<[u8; 64]> {
    let data = dir.pack_file(PACK_ENCOUNTERS)?.ok_or_else(|| Error::Invalid(format!("missing {PACK_ENCOUNTERS}")))?;
    data.try_into().ok().filter(|a: &[u8; 64]| a.iter().all(|&c| c <= 2))
        .ok_or_else(|| Error::Invalid(format!("{PACK_ENCOUNTERS}: expected 64 classes from 0 to 2")))
}

pub const PACK_WORDS: &str = "world/words.json";

/// Keys are numeric reader IDs, not offsets into a binary image.
pub(super) fn pack_words(dir: &GameDir) -> crate::Result<HashMap<u32, String>> {
    let bytes = dir.pack_file(PACK_WORDS)?.ok_or_else(|| Error::Invalid(format!("missing {PACK_WORDS}")))?;
    let words: HashMap<u32, String> = serde_json::from_slice(&bytes)
        .map_err(|e| Error::Invalid(format!("{PACK_WORDS}: {e}")))?;
    for (&id, s) in &words {
        if s.is_empty() || s.len() >= 200 || !s.bytes().all(|c| matches!(c, b' '..=b'~' | b'\n')) {
            return Err(Error::Invalid(format!("{PACK_WORDS}: invalid text {id:X}")));
        }
    }
    for id in (0..57).chain([0x7B4174, 0x7A3E5C, 0x7B5B58, 0x79D738]) {
        if !words.contains_key(&id) {
            return Err(Error::Invalid(format!("{PACK_WORDS}: missing text {id:X}")));
        }
    }
    for &(id, fallback) in NEWS_TABLE {
        if words.get(&id).is_some_and(|s| directives(s) != directives(fallback)) {
            return Err(Error::Invalid(format!("{PACK_WORDS}: wrong arguments at {id:X}")));
        }
    }
    Ok(words)
}
use super::exe_news::{directives, format_with, News, NEWS_TABLE};

/// The exe strings the simulation shows, one per distinct original string it needs. `Default` is the fallback set
/// (plain wording) used when the install has no readable exe.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct ExeTexts {
    /// `0x7BC94C`: nothing runs the business yet.
    pub no_controller: String,
    /// `0x7BC97C`: the running business's controller is unknown.
    pub unknown_controller: String,
    /// `0x7BBDCC`: an empty (unstarted) business.
    pub empty_appears: String,
    /// `0x7BBDEC`: a bankrupt business (status line).
    pub bankrupt_appears: String,
    /// `0x7BBE30`: the church special building.
    pub church: String,
    /// `0x7BBE4C`: the orphanage special building.
    pub orphanage: String,
    /// `0x7BBC34`: a tile outside the city.
    pub outside_city: String,
    /// `0x7BBC54`: a municipal building.
    pub municipal: String,
    /// `0x7BBC88`: an alley.
    pub alley: String,
    /// `0x7BBD34`: a bankrupt business (info line).
    pub bankrupt_is: String,
    /// `0x7BBDA8`: an empty warehouse.
    pub warehouse: String,
    /// `0x7BBE10`: the soup kitchen special building.
    pub soup_kitchen: String,
    /// `0x7BBCC4`: the shut-down confirmation.
    pub confirm_shut_down: String,
    /// `0x7A2804`: the crime named in an arrest item when no specific one applies.
    pub crime_generic: String,
    /// `0x7A2884`: a tax-evasion charge.
    pub crime_tax: String,
    /// `0x7A2860`: a corruption charge.
    pub crime_corruption: String,
    /// `0x7A28A4`: an unlawful-business charge.
    pub crime_illegal: String,
    /// `0x7A1268`, `0x7A12A0`, `0x7A12D8`: the gang leader's default first name, surname and nickname (what the
    /// original writes into the registry on the first run).
    pub leader_first: String,
    pub leader_second: String,
    pub leader_nick: String,
    /// `0x79D538`, 64 bytes: the order-fight table (32 entries by order type) and the 32 bytes after it, which the
    /// readers index for order types 32..63 (`sim::tick::gang_fight::order_fight`).
    /// Independent mode instead requires a deliberate class for every index.
    pub order_fight: [u8; 64],
    /// The log names of the AI goal node types 0..=56 (`goal_name`).
    goals: Vec<String>,
    /// The newspaper's strings, one per [`News`] id ([`ExeTexts::news`] / [`ExeTexts::fmt`]).
    news: Vec<String>,
}

impl Default for ExeTexts {
    fn default() -> Self {
        ExeTexts {
            no_controller: "Nobody is running this place yet.".into(),
            unknown_controller: "The controller is unknown.".into(),
            empty_appears: "The business is empty.".into(),
            bankrupt_appears: "The business is bankrupt.".into(),
            church: "This is a church.".into(),
            orphanage: "This is an orphanage.".into(),
            outside_city: "This place is outside the city.".into(),
            municipal: "This is a municipal building.".into(),
            alley: "This is an alley.".into(),
            bankrupt_is: "The business is bankrupt.".into(),
            warehouse: "This is a warehouse.".into(),
            soup_kitchen: "This is a soup kitchen.".into(),
            confirm_shut_down: "Shut this business down?".into(),
            crime_generic: "an offence against the community".into(),
            crime_tax: "an alleged tax offence".into(),
            crime_corruption: "suspected graft".into(),
            crime_illegal: "unlawful business".into(),
            leader_first: "Player".into(),
            leader_second: "One".into(),
            leader_nick: "Boss".into(),
            order_fight: [0; 64],
            goals: (0..GOAL_NAME_VA.len()).map(|i| format!("Goal {i}")).collect(),
            news: NEWS_TABLE.iter().map(|&(_, fallback)| fallback.to_string()).collect(),
        }
    }
}

/// Addresses of the AI goal node types' log names (types 0..=56). The exe stores each as `"<name> | "`, the form
/// its AI log prints; [`ExeTexts::load`] drops the separator.
const GOAL_NAME_VA: [u32; 57] = [
    0x7B_A1AC, 0x7B_A1B8, 0x7B_A1C8, 0x7B_A1D8, 0x7B_A1E8, 0x7B_A1F8, 0x7B_A20C, 0x7B_A220, 0x7B_A238, 0x7B_A250, 0x7B_A260, 0x7B_A270,
    0x7B_A280, 0x7B_A290, 0x7B_A2A4, 0x7B_A2B8, 0x7B_A2C4, 0x7B_A2D8, 0x7B_A2EC, 0x7B_A2FC, 0x7B_A30C, 0x7B_A31C, 0x7B_A330, 0x7B_A344,
    0x7B_A358, 0x7B_A374, 0x7B_A390, 0x7B_A3A0, 0x7B_A3B4, 0x7B_A3C8, 0x7B_A3D8, 0x7B_A3E4, 0x7B_A3F4, 0x7B_A3FC, 0x7B_A408, 0x7B_A418,
    0x7B_A424, 0x7B_A430, 0x7B_A43C, 0x7B_A44C, 0x7B_A460, 0x7B_A46C, 0x7B_A478, 0x7B_A484, 0x7B_A490, 0x7B_A4A4, 0x7B_A4B4, 0x7B_A4C4,
    0x7B_A4D8, 0x7B_A4F0, 0x7B_A4FC, 0x7B_A50C, 0x7B_A51C, 0x7B_A52C, 0x7B_A544, 0x7B_A558, 0x7B_A56C,
];

/// `len` bytes of the PE image at virtual address `va` (inside one section's raw data).
pub fn bytes_at(exe: &[u8], va: u32, len: usize) -> Option<Vec<u8>> {
    let u16at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32at = |o: usize| exe.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let pe = u32at(0x3C)? as usize;
    let (ns, opt) = (u16at(pe + 6)? as usize, u16at(pe + 20)? as usize);
    let base = u32at(pe + 52)?;
    for i in 0..ns {
        let o = pe + 24 + opt + 40 * i;
        let (sva, rs, ro) = (u32at(o + 12)?.wrapping_add(base), u32at(o + 16)?, u32at(o + 20)?);
        if va >= sva && (va - sva) as usize + len <= rs as usize {
            let start = (ro + va - sva) as usize;
            return exe.get(start..start + len).map(<[u8]>::to_vec);
        }
    }
    None
}

/// One string of the PE image: printable ASCII (plus the bitmap text's control bytes 1 (spacer) and 2 (the byte the
/// Objectives window's rows start with) and newline), NUL-terminated, at most `max` bytes, at virtual address `va`.
pub fn text_at(exe: &[u8], va: u32, max: usize) -> Option<String> {
    let u16at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32at = |o: usize| exe.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let pe = u32at(0x3C)? as usize;
    let (ns, opt) = (u16at(pe + 6)? as usize, u16at(pe + 20)? as usize);
    let base = u32at(pe + 52)?;
    for i in 0..ns {
        let o = pe + 24 + opt + 40 * i;
        let (sva, rs, ro) = (u32at(o + 12)?.wrapping_add(base), u32at(o + 16)?, u32at(o + 20)?);
        if va < sva || va - sva >= rs {
            continue;
        }
        let start = (ro + va - sva) as usize;
        let mut s = Vec::new();
        for k in 0..max {
            let b = *exe.get(start + k)?;
            if b == 0 {
                return if s.is_empty() { None } else { String::from_utf8(s).ok() };
            }
            if !(0x20..=0x7e).contains(&b) && !matches!(b, 0x01 | 0x02 | 0x0A) {
                return None;
            }
            s.push(b);
        }
        return None; // no terminator inside `max`: not the string we think it is
    }
    None
}

/// An AI goal node type's log name at `va`: the exe's `"<name> | "` without the separator.
fn goal_name_at(exe: &[u8], va: u32) -> Option<String> {
    text_at(exe, va, 48).and_then(|s| s.strip_suffix(" | ").map(str::to_string))
}

/// A newspaper string at `va`, taken only when its directives match the fallback's: another version that moved it
/// cannot hand the builders a format with other arguments.
fn news_at(exe: &[u8], va: u32, fallback: &str) -> Option<String> {
    text_at(exe, va, 128).filter(|s| directives(s) == directives(fallback))
}

/// Whether [`ExeTexts::load`] finds all of its AI goal names and newspaper strings in `exe`, in the forms it accepts.
/// Used to tell the game apart from other 32-bit programs in the same folder (installer helpers, launchers).
pub(crate) fn exe_texts_readable(exe: &[u8]) -> bool {
    GOAL_NAME_VA.iter().all(|&va| goal_name_at(exe, va).is_some())
        && NEWS_TABLE.iter().all(|&(va, fallback)| news_at(exe, va, fallback).is_some())
}

/// A fabricated 32-bit PE image (no game bytes) that [`exe_texts_readable`] accepts: one section over the addresses
/// read, holding `"G<i> | "` at each goal name and, at each newspaper string, `N` and the fallback's directives.
#[cfg(test)]
pub(crate) fn fake_readable_exe() -> Vec<u8> {
    let (base, rva, raw) = (0x40_0000u32, 0x30_0000u32, 0x1000usize);
    let size = 0x10_0000usize;
    let mut exe = fake_pe32_header(raw + size);
    let sec = 0x80 + 24 + 0xE0;
    exe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    exe[0x94..0x96].copy_from_slice(&0xE0u16.to_le_bytes());
    exe[0x80 + 52..0x80 + 56].copy_from_slice(&base.to_le_bytes());
    exe[sec + 12..sec + 16].copy_from_slice(&rva.to_le_bytes());
    exe[sec + 16..sec + 20].copy_from_slice(&(size as u32).to_le_bytes());
    exe[sec + 20..sec + 24].copy_from_slice(&(raw as u32).to_le_bytes());
    let mut put = |va: u32, text: &str| {
        let at = raw + (va - base - rva) as usize;
        exe[at..at + text.len()].copy_from_slice(text.as_bytes());
        exe[at + text.len()] = 0;
    };
    for (i, &va) in GOAL_NAME_VA.iter().enumerate() {
        put(va, &format!("G{i} | "));
    }
    for &(va, fallback) in NEWS_TABLE {
        put(va, &format!("N{}", directives(fallback).iter().map(|d| format!("%{d}")).collect::<String>()));
    }
    exe
}

/// `len` zero bytes with the MZ / PE32 (i386) header fields the folder scan checks.
#[cfg(test)]
pub(crate) fn fake_pe32_header(len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    bytes[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
    bytes[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
    bytes
}

/// The folder of the first readable install of this process (set by [`ExeTexts::load`]).
static INSTALL_DIR: std::sync::OnceLock<GameDir> = std::sync::OnceLock::new();

/// Names the install this process reads its original text from (the game calls it with `--game-dir`'s folder before
/// the first screen is drawn); the first call wins.
pub fn register_install(dir: &GameDir) {
    let _ = INSTALL_DIR.set(dir.clone());
}

/// The install this process reads its original text from: the first one [`ExeTexts::load`] read, else the located one
/// (`OPENGOC_GAME_DIR`, `opengoc.toml`, the default folder).
pub fn install_dir() -> Option<GameDir> {
    INSTALL_DIR.get().cloned().or_else(|| GameDir::locate(&[]).ok())
}

/// The install's strings of this process: set by the first [`ExeTexts::load`] of a readable exe, else on first use
/// from the located install.
static INSTALL: std::sync::OnceLock<ExeTexts> = std::sync::OnceLock::new();

impl ExeTexts {
    /// Reads the strings from `selected executable`; a missing/other-version exe leaves the fallbacks. The first install
    /// read in a process is also what [`ExeTexts::install`] hands to callers without a [`GameDir`] (the game loads its
    /// tables, and so reads this, before it builds a paper or a window, whatever folder `--game-dir` named).
    pub fn load(dir: &GameDir) -> ExeTexts {
        Self::try_load(dir).unwrap_or_default()
    }

    pub(super) fn try_load(dir: &GameDir) -> crate::Result<ExeTexts> {
        let t = Self::read(dir)?;
        if t != ExeTexts::default() {
            let _ = INSTALL.set(t.clone());
            let _ = INSTALL_DIR.set(dir.clone());
        }
        Ok(t)
    }

    fn read(dir: &GameDir) -> crate::Result<ExeTexts> {
        let words = dir.is_independent().then(|| pack_words(dir)).transpose()?;
        let exe = if words.is_some() { Vec::new() } else { dir.read_executable().unwrap_or_default() };
        let mut t = ExeTexts::default();
        let lookup = |va, max| match &words {
            Some(w) => w.get(&va).cloned(),
            None => text_at(&exe, va, max),
        };
        let f = |va: u32, max: usize, slot: &mut String| {
            if let Some(s) = lookup(va, max) {
                *slot = s;
            }
        };
        f(0x7B_C94C, 96, &mut t.no_controller);
        f(0x7B_C97C, 96, &mut t.unknown_controller);
        f(0x7B_BDCC, 96, &mut t.empty_appears);
        f(0x7B_BDEC, 96, &mut t.bankrupt_appears);
        f(0x7B_BE30, 96, &mut t.church);
        f(0x7B_BE4C, 96, &mut t.orphanage);
        f(0x7B_BC34, 96, &mut t.outside_city);
        f(0x7B_BC54, 96, &mut t.municipal);
        f(0x7B_BC88, 96, &mut t.alley);
        f(0x7B_BD34, 96, &mut t.bankrupt_is);
        f(0x7B_BDA8, 96, &mut t.warehouse);
        f(0x7B_BE10, 96, &mut t.soup_kitchen);
        f(0x7B_BCC4, 96, &mut t.confirm_shut_down);
        f(0x7A_2804, 96, &mut t.crime_generic);
        f(0x7A_2884, 96, &mut t.crime_tax);
        f(0x7A_2860, 96, &mut t.crime_corruption);
        f(0x7A_28A4, 96, &mut t.crime_illegal);
        f(0x7A_1268, 32, &mut t.leader_first);
        f(0x7A_12A0, 32, &mut t.leader_second);
        f(0x7A_12D8, 32, &mut t.leader_nick);
        if words.is_some() {
            t.order_fight = encounter_classes(dir)?;
        } else if let Some(b) = bytes_at(&exe, 0x79_D538, 64) {
            t.order_fight.copy_from_slice(&b);
        }
        for (i, (slot, &va)) in t.goals.iter_mut().zip(&GOAL_NAME_VA).enumerate() {
            if let Some(w) = &words {
                slot.clone_from(&w[&(i as u32)]);
            } else if let Some(name) = goal_name_at(&exe, va) {
                *slot = name;
            }
        }
        for (slot, &(va, fallback)) in t.news.iter_mut().zip(NEWS_TABLE) {
            let found = match &words {
                Some(w) => w.get(&va).cloned().filter(|s| directives(s) == directives(fallback)),
                None => news_at(&exe, va, fallback),
            };
            if let Some(s) = found {
                *slot = s;
            }
        }
        Ok(t)
    }

    /// The log name of AI goal node type `t` (0..=56; the install's, or a plain "Goal t").
    pub fn goal_name(&self, t: usize) -> Option<&str> {
        self.goals.get(t).map(String::as_str)
    }

    /// The newspaper string `id` (the install's, or the plain fallback).
    pub fn news(&self, id: News) -> &str {
        &self.news[id as usize]
    }

    /// The newspaper format `id` with its `%s` / `%i` arguments filled in.
    pub fn fmt(&self, id: News, args: &[&str]) -> String {
        format_with(self.news(id), args)
    }

    /// The install's strings, read once per process (callers without a [`GameDir`] at hand, such as the text
    /// builders the tests call directly). Falls back to the plain wording when there is no install.
    pub fn install() -> &'static ExeTexts {
        INSTALL.get_or_init(|| install_dir().and_then(|g| Self::read(&g).ok()).unwrap_or_default())
    }
}

#[cfg(test)]
mod text_at_tests {
    use super::text_at;

    /// A made-up image with one section: `data` at virtual address 0x401000.
    fn image(data: &[u8]) -> Vec<u8> {
        let (pe, opt) = (0x40usize, 0xE0usize);
        let mut x = vec![0u8; 0x200];
        let mut put = |at: usize, v: &[u8]| x[at..at + v.len()].copy_from_slice(v);
        put(0x3C, &(pe as u32).to_le_bytes());
        put(pe + 6, &1u16.to_le_bytes());
        put(pe + 20, &(opt as u16).to_le_bytes());
        put(pe + 52, &0x40_0000u32.to_le_bytes());
        let section = pe + 24 + opt;
        put(section + 12, &0x1000u32.to_le_bytes());
        put(section + 16, &(data.len() as u32).to_le_bytes());
        put(section + 20, &0x200u32.to_le_bytes());
        x.extend_from_slice(data);
        x
    }

    /// The bitmap text's control bytes are part of a string; other control bytes mean it is not one.
    #[test]
    fn control_bytes_of_the_bitmap_text() {
        let read = |d: &[u8]| text_at(&image(d), 0x40_1000, 64);
        assert_eq!(read(&[2, b'a', 1, b'b', b'\n', 0]), Some(String::from_utf8(vec![2, b'a', 1, b'b', b'\n']).unwrap()));
        assert_eq!(read(&[b'a', 3, 0]), None);
    }
}
