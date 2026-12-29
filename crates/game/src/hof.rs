// SPDX-License-Identifier: GPL-3.0-or-later
//! The Hall of Fame table (`Data\Hall Of Fame.dat`, 11 entries of 0x68 bytes, docs/systems/game_end.md) and
//! `HallOfFame_add` 0x667DA0 on a World (scores: `sim::game_end::hof_score` / `hof_insert`).
//!
//! The install folder is read-only for this project, so the table is written to `Saved Games\Hall Of Fame.dat`
//! (relative to the working directory, next to the organiser's own saves) and read from there first, then from the
//! install's `Data\Hall Of Fame.dat`, then rebuilt from `Data\DefaultHST.txt` (`HallOfFame_write_default`
//! 0x646FA0, also the Clear button of the Hall of Fame pages).
//!
//! Entry: `+0x00` score, `+0x04` blocks controlled (0x6DEAE0), `+0x08` gang size (0x6D8B80), `+0x0C` net worth
//! (0x6DD2A0), `+0x10` gang `+0x4D0`, `+0x14` / `+0x22` / `+0x30` first / last / nick name (14 bytes), `+0x40`
//! face record read by `Person_from_record` 0x5A30A0 (byte 0 sex | 0x80, 1 name group, 2..5 gang `+0x3C`, `+0x3D`,
//! 0, `+0x70`; `+0x48` type byte, `+0x4C` face bits, `+0x50` id), `+0x60` gang id (`+0x824`), `+0x64` 1 for the
//! default entries (all 11 default = Clear disabled, front end `+0x9E8`).

use formats::GameDir;
use sim::game_end::{hof_insert_with, HofEntry, HofInputs};
#[cfg(test)]
use sim::game_end::hof_score;
use sim::world::{ObjData, World};
use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const ENTRY: usize = 0x68;
pub const COUNT: usize = 11;
const INSTALLED_TABLE: &str = "Data/Hall Of Fame.dat";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub raw: [u8; ENTRY],
}

fn rd(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn wr(b: &mut [u8], o: usize, v: i32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn cstr(b: &[u8]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..n].iter().map(|&c| char::from(c)).collect()
}

fn put_str(b: &mut [u8], s: &str) {
    // TextReader maps one file byte to one char; encoding it as UTF-8 would change the stored name.
    let max = b.len() - 1;
    for (slot, c) in b.iter_mut().take(max).zip(s.chars()) {
        *slot = u8::try_from(u32::from(c)).unwrap_or(b'?');
    }
}

/// Copy a name as bytes, up to and including its terminator. The rest of the destination is not written.
fn put_name(dst: &mut [u8], src: &[u8]) {
    let len = src.iter().position(|&c| c == 0).unwrap_or(src.len()).min(dst.len());
    dst[..len].copy_from_slice(&src[..len]);
    if len < dst.len() {
        dst[len] = 0;
    }
}

impl Entry {
    pub fn score(&self) -> i32 {
        rd(&self.raw, 0)
    }
    pub fn blocks(&self) -> i32 {
        rd(&self.raw, 4)
    }
    pub fn people(&self) -> i32 {
        rd(&self.raw, 8)
    }
    pub fn worth(&self) -> i32 {
        rd(&self.raw, 0xC)
    }
    pub fn first(&self) -> String {
        cstr(&self.raw[0x14..0x22])
    }
    pub fn last(&self) -> String {
        cstr(&self.raw[0x22..0x30])
    }
    pub fn nick(&self) -> String {
        cstr(&self.raw[0x30..0x40])
    }
    /// The person type byte (`+0x48`), face bits (`+0x4C`) and id (`+0x50`) of the portrait.
    pub fn face(&self) -> (u8, u32, u32) {
        (self.raw[0x48], rd(&self.raw, 0x4C) as u32 & 0x7FFF, rd(&self.raw, 0x50) as u32)
    }
    pub fn gang_id(&self) -> i32 {
        rd(&self.raw, 0x60)
    }
    pub fn is_default(&self) -> bool {
        self.raw[0x64] != 0
    }
    /// Fan (run 82 j, owner answer Q3 of docs/fan_large_city.md): the city size in blocks of a game on a Fan large
    /// city (bytes `+0x5E` / `+0x5F`, which the original's entries leave 0); `None` for the original's size. The
    /// numbers stay the raw ones (blocks controlled, net worth, gang size): the entry shows the size beside them.
    pub fn city(&self) -> Option<(u8, u8)> {
        let (w, h) = (self.raw[0x5E], self.raw[0x5F]);
        (w != 0 && h != 0).then_some((w, h))
    }
    /// The city size as the Hall of Fame pages show it ("Huge" for the 80 x 64 city, else "W x H").
    pub fn city_name(&self) -> Option<String> {
        self.city().map(|(w, h)| if (w, h) == (80, 64) { "Huge".to_string() } else { format!("{w}x{h}") })
    }
}

pub struct Table {
    pub entries: Vec<Entry>,
}

/// The install folder while recording is on (process-wide in the game).
#[cfg(not(test))]
static RECORD: OnceLock<GameDir> = OnceLock::new();

// In unit tests the switch is per thread (each test runs on its own thread), so a test that starts a game from the
// front end does not turn recording on for the tests that run after it (`gameover::tests` expect it off).
#[cfg(test)]
thread_local! {
    static RECORD: OnceLock<GameDir> = const { OnceLock::new() };
}

/// `HallOfFame_add` writes the table only in games started from the front end (not in `--save` / `--png` /
/// test runs, so they leave the player's table alone).
pub fn enable_recording(g: &GameDir) {
    // Keep independent defaults attached to their pack. Other modes
    // historically reconstructed a plain directory for the weekly update.
    let source = if g.is_independent() { g.clone() } else { GameDir::new(g.root.clone()) };
    #[cfg(not(test))]
    let _ = RECORD.set(source);
    #[cfg(test)]
    RECORD.with(|r| {
        let _ = r.set(source);
    });
}

// A trial week can reach an ending. Never touch the score file from that copy.
thread_local! {
    static PREVIEW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn without_recording<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) { PREVIEW.set(self.0); }
    }
    let _restore = Restore(PREVIEW.replace(true));
    f()
}

/// The score source when recording is on.
fn recording() -> Option<GameDir> {
    if PREVIEW.get() { return None; }
    #[cfg(not(test))]
    return RECORD.get().cloned();
    #[cfg(test)]
    return RECORD.with(|r| r.get().cloned());
}

/// The table the game writes.
pub fn own_path() -> PathBuf {
    crate::session::save_dir().join("Hall Of Fame.dat")
}

impl Table {
    pub fn parse(d: &[u8]) -> Option<Table> {
        if d.len() < ENTRY * COUNT {
            return None;
        }
        Some(Table { entries: d.chunks_exact(ENTRY).take(COUNT).map(|c| Entry { raw: c.try_into().unwrap() }).collect() })
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.entries.iter().flat_map(|e| e.raw).collect()
    }

    /// `MainMenu_init` 0x634B20: the own copy, else the install's file, else the defaults.
    pub fn load(g: &GameDir) -> Table {
        std::fs::read(own_path())
            .ok()
            .and_then(|d| Table::parse(&d))
            .or_else(|| {
                if crate::session::custom_saves() { return None; }
                g.optional_resource(INSTALLED_TABLE).and_then(|d| Table::parse(&d))
            })
            .unwrap_or_else(|| Table::defaults(g))
    }

    /// `HallOfFame_write_default` 0x646FA0: `Data\DefaultHST.txt` = count, then per entry first / last / nick name,
    /// score, blocks, people, net worth, `+0x10`, sex, name group and the five face parts; `+0x40 |= 0x80`,
    /// `+0x48` = 0x1E, `+0x4C |= 0x8000`, `+0x50` = the index, `+0x60` = 0, `+0x64` = 1.
    pub fn defaults(g: &GameDir) -> Table {
        let mut entries = vec![Entry { raw: [0; ENTRY] }; COUNT];
        // the pack's `DEFAULT_HST` when it has one (required in independent mode), else the install's table
        let table = formats::tables::family_text(g, formats::tables::pack_families::DEFAULT_HST, "Data\\DefaultHST.txt");
        if let Ok((data, _)) = table {
            let mut r = formats::xtx::TextReader::new(&data);
            let n = r.int().unwrap_or(0).clamp(0, COUNT as i32) as usize;
            for (i, e) in entries.iter_mut().enumerate().take(n) {
                let b = &mut e.raw;
                let (Ok(first), Ok(last), Ok(nick)) = (r.string(), r.string(), r.string()) else { break };
                put_str(&mut b[0x14..0x22], &first);
                put_str(&mut b[0x22..0x30], &last);
                put_str(&mut b[0x30..0x40], &nick);
                for k in 0..5 {
                    wr(b, 4 * k, r.int().unwrap_or(0));
                }
                let v: Vec<u32> = (0..7).map(|_| r.int().unwrap_or(0) as u32).collect();
                b[0x40] = (v[0] & 0x7F) as u8 | 0x80;
                b[0x41] = v[1] as u8;
                let face = (v[2] & 0x3F) | (v[3] << 6 & 0xC0) | (v[4] << 8 & 0x700) | (v[5] << 11 & 0x800) | (v[6] << 12 & 0x7000);
                wr(b, 0x48, 0x1E);
                wr(b, 0x4C, (face | 0x8000) as i32);
                wr(b, 0x50, i as i32);
                wr(b, 0x60, 0);
                wr(b, 0x64, 1);
            }
        }
        Table { entries }
    }

    /// Clear disabled: all entries are defaults (`+0x9E8` = AND of the `+0x64` bytes).
    pub fn all_default(&self) -> bool {
        self.entries.iter().all(Entry::is_default)
    }

    pub fn save(&self) -> Result<(), String> {
        let p = own_path();
        if crate::session::custom_saves() {
            // A link or hard link in a selected folder must not redirect writes into the install.
            let temp = p.with_extension("dat.opengoc-part");
            let mut file = std::fs::File::create_new(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;
            let result = std::io::Write::write_all(&mut file, &self.bytes());
            drop(file);
            if let Err(e) = result.and_then(|_| std::fs::rename(&temp, &p)) {
                let _ = std::fs::remove_file(temp);
                return Err(format!("{}: {e}", p.display()));
            }
            return Ok(());
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, self.bytes()).map_err(|e| format!("{}: {e}", p.display()))
    }
}

/// The ending bonus gang `+0x4E4` that `GameEnd_check` gives the player's gang (codes 2, 5, 6, 7: 20; 3: 10; 4: 1).
pub fn ending_bonus(code: u8) -> i32 {
    match code {
        // run 82 z: the Fan "Hold the city" win as the original's wins
        2 | 5 | 6 | 7 | sim::hold_city::ENDING_WIN => 20,
        3 => 10,
        4 => 1,
        _ => 0,
    }
}

/// The new entry and score inputs of gang `i` (`HallOfFame_add` 0x667DA0 up to the insertion).
#[cfg(test)]
pub fn entry_of(w: &mut World, i: usize, ending: u8) -> Option<(HofEntry<Entry>, HofInputs)> {
    entry_of_with(w, i, ending, false)
}

pub fn entry_of_with(w: &mut World, i: usize, ending: u8, fix_g5: bool) -> Option<(HofEntry<Entry>, HofInputs)> {
    let boss = w.gangs.get(i)?.boss;
    // 0x6DEAE0: blocks whose presence byte `+0x6A + gang` is set
    let blocks = w.game.city.blocks.iter().filter(|b| b.v_6a[i] != 0).count() as i32;
    let people = sim::hoods::gang_size(w, boss);
    let worth = sim::week::net_worth(w, i).total();
    let me = usize::from(w.values.g_505);
    let free_game = w.game.settings.g_25a8[0] & 0xFF == 0;
    let (sex_i, group_i) = sim::new_game::sex_group_index(w.layout);
    let o = w.obj(boss);
    let ObjData::Gang(g) = &o.data else { return None };
    let a = &g.base.base.base.base;
    let bits = &a.bits_24.0;
    let byte = |k: usize| bits.get(k).copied().unwrap_or(0);
    let face = u32::from(byte(0) & 0x3F) | u32::from(byte(1) & 3) << 6 | u32::from(byte(2) & 7) << 8 | u32::from(byte(3) & 1) << 11 | u32::from(byte(4) & 7) << 12;
    let inp = HofInputs {
        blocks: blocks.wrapping_add(g.record_blocks as i32),
        people: people.wrapping_add(g.record_size as i32),
        worth: worth.wrapping_add(g.record_net_worth as i32),
        crime: (g.illegal_income as i32).wrapping_add(g.legal_income as i32).wrapping_add(g.record_income as i32),
        ending,
        bonus: if i == me { ending_bonus(ending) } else { 0 },
        free_game,
    };
    let score = sim::game_end::hof_score_with(&inp, fix_g5);
    // 0x667DA0 stores the plain counters in the entry (`local_4b4[i*0x1a + 1..3] = local_24 / local_20 / local_1c`
    // = 0x6DEAE0 / 0x6D8B80 / 0x6DD2A0 alone); only the score uses the sums with the gang's records `+0x4D4..`
    // `+0x4DC` (emulator check on `city1.01`: the written row holds 8 blocks / 11 people / 20105, the base counts,
    // while the score 10 came from 16 / 22 / 41915)
    let mut raw = [0u8; ENTRY];
    wr(&mut raw, 0, score);
    wr(&mut raw, 4, blocks);
    wr(&mut raw, 8, people);
    wr(&mut raw, 0xC, worth);
    wr(&mut raw, 0x10, g.f_4d0 as i32);
    put_name(&mut raw[0x14..0x22], &g.first_name);
    put_name(&mut raw[0x22..0x30], &g.second_name);
    put_name(&mut raw[0x30..0x40], &g.nick_name);
    raw[0x40] = byte(sex_i) & 1 | 0x80;
    raw[0x41] = byte(group_i) & 0xF;
    raw[0x42] = a.face;
    raw[0x43] = a.face_part;
    raw[0x45] = g.base.nickname;
    wr(&mut raw, 0x48, 0x1E);
    wr(&mut raw, 0x4C, (face | 0x8000) as i32);
    wr(&mut raw, 0x50, a.game_id as i32);
    wr(&mut raw, 0x60, g.f_824 as i32);
    // run 82 j: a Fan large city's size (Entry::city); the original's size leaves the bytes 0, as before
    let size = w.map_size();
    if size.is_large() {
        raw[0x5E] = size.blocks_w.min(255) as u8;
        raw[0x5F] = size.blocks_h.min(255) as u8;
    }
    let gang_id = g.f_824 as i32;
    Some((HofEntry { score, gang_id, data: Entry { raw } }, inp))
}

/// Inserts an entry as 0x667DA0 does; returns the rank (`None` when the table is unchanged).
pub fn insert(t: &mut Table, e: HofEntry<Entry>) -> Option<usize> {
    let mut arr: [HofEntry<Entry>; COUNT] =
        std::array::from_fn(|k| HofEntry { score: t.entries[k].score(), gang_id: t.entries[k].gang_id(), data: t.entries[k].clone() });
    let r = hof_insert_with(&mut arr, e, |slot, mut entry| {
        // 0x667DA0 writes into the selected row after shifting it down. Unwritten padding and
        // the high half of the face word remain from that row (after any old entry was removed).
        let data = &entry.data.raw;
        let mut raw = slot.data.raw;
        for span in [0..0x14, 0x40..0x46, 0x48..0x4E, 0x50..0x54, 0x60..ENTRY] {
            raw[span.clone()].copy_from_slice(&data[span]);
        }
        for span in [0x14..0x22, 0x22..0x30, 0x30..0x40] {
            put_name(&mut raw[span.clone()], &data[span]);
        }
        if entry.data.city().is_some() {
            raw[0x5E..0x60].copy_from_slice(&data[0x5E..0x60]);
        }
        entry.data.raw = raw;
        entry
    })?;
    t.entries = arr.into_iter().map(|h| h.data).collect();
    Some(r)
}

/// A missing table can be created, but a file that opened and could not supply eleven rows is left alone.
fn table_for_update(
    own: io::Result<Vec<u8>>,
    installed: impl FnOnce() -> io::Result<Vec<u8>>,
) -> io::Result<Option<Table>> {
    let bytes = match own {
        Err(e) if e.kind() == io::ErrorKind::NotFound => installed(),
        own => own,
    };
    match bytes {
        Ok(bytes) => Table::parse(&bytes).map(Some).ok_or_else(|| io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// `Week_end` step 29: `HallOfFame_add` for every human gang. Returns the player's new rank if inserted; callers
/// keep the existing rank when no entry qualifies. The table is only read and written when recording is on.
pub fn week_end(w: &mut World, ending: u8) -> Option<usize> {
    let me = usize::from(w.values.g_505);
    let g = recording()?;
    // The install copy only stands in for the first game, when the game's own file does not exist yet; the original
    // opens one path and a failed open writes the defaults instead of an entry.
    let installed = || {
        if crate::session::custom_saves() {
            return Ok(Table::defaults(&g).bytes());
        }
        g.optional_resource(INSTALLED_TABLE).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    };
    let table = table_for_update(std::fs::read(own_path()), installed).ok()?;
    let mut missing = table.is_none();
    let mut t = table.unwrap_or_else(|| Table::defaults(&g));
    let mut rank = None;
    let mut changed = false;
    for i in 0..w.gang_count() {
        if w.values.per_player[i] != 0 {
            continue;
        }
        if missing {
            // 0x667DA0 calls the default writer if open failed, then returns without inserting this entry.
            if let Err(e) = t.save() {
                eprintln!("Hall of Fame: {e}");
                return None;
            }
            missing = false;
            continue;
        }
        let Some((e, _)) = entry_of_with(w, i, ending, crate::fixes::global().has("G5")) else { continue };
        if let Some(r) = insert(&mut t, e) {
            changed = true;
            if i == me {
                rank = Some(r);
            }
        }
    }
    if changed {
        if let Err(e) = t.save() {
            eprintln!("Hall of Fame: {e}");
        }
    }
    rank
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(score: i32, gang: i32) -> HofEntry<Entry> {
        let mut raw = [0u8; ENTRY];
        wr(&mut raw, 0, score);
        wr(&mut raw, 0x60, gang);
        HofEntry { score, gang_id: gang, data: Entry { raw } }
    }

    #[test]
    fn trial_weeks_cannot_record_a_score() {
        enable_recording(&GameDir::new(std::path::PathBuf::new()));
        assert!(recording().is_some());
        without_recording(|| {
            assert!(recording().is_none());
            without_recording(|| assert!(recording().is_none()));
            assert!(recording().is_none());
        });
        assert!(recording().is_some());
    }

    #[test]
    fn a_truncated_table_is_not_treated_as_missing() {
        let absent = || Err(io::ErrorKind::NotFound.into());
        assert!(table_for_update(absent(), absent).unwrap().is_none());
        assert_eq!(table_for_update(Ok(vec![0; ENTRY]), || panic!("must not fall back"))
            .err().unwrap().kind(), io::ErrorKind::InvalidData);
        assert!(table_for_update(absent(), || Ok(vec![0; ENTRY * COUNT])).unwrap().is_some());
    }

    #[test]
    fn insertion_preserves_unwritten_bytes_of_the_displaced_row() {
        let mut entries: Vec<_> = (0..COUNT).map(|k| entry(30 - k as i32, k as i32 + 1).data).collect();
        // Remove the old entry first; the insertion slot will now hold the following row.
        entries[4].raw[0x16] = 0xA5;
        entries[4].raw[0x4E] = 0x5A;
        entries[4].raw[0x54] = 0xB6;
        let displaced = entries[4].clone();
        let mut table = Table { entries };
        let mut new = entry(26, 2);
        put_name(&mut new.data.raw[0x14..0x22], &[0xE9, 0, 0xFF]);
        wr(&mut new.data.raw, 0x4C, 0x8001);
        assert_eq!(insert(&mut table, new), Some(3));
        assert_eq!(&table.entries[3].raw[0x14..0x17], &[0xE9, 0, 0xA5]);
        assert_eq!(&table.entries[3].raw[0x4C..0x4F], &[1, 0x80, 0x5A]);
        assert_eq!(table.entries[3].raw[0x54], 0xB6);
        assert_eq!(table.entries[4], displaced);
        assert_eq!(table.entries.iter().filter(|e| e.gang_id() == 2).count(), 1);
    }

    /// The table round-trips, the defaults come from `DefaultHST.xtx` (11 entries, all default, scores falling),
    /// an insertion goes before the first lower-or-equal score.
    #[test]
    fn table_defaults_and_insert() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let t = Table::defaults(&g);
        if t.entries[0].score() == 0 {
            return;
        }
        assert!(t.all_default());
        assert_eq!(Table::parse(&t.bytes()).unwrap().entries, t.entries);
        assert!(t.entries.windows(2).all(|p| p[0].score() >= p[1].score()));
        assert_eq!(t.entries[0].face().0, 0x1E);
        let mut t2 = Table { entries: t.entries.clone() };
        let s = t.entries[3].score();
        assert_eq!(insert(&mut t2, entry(s, 42)), Some(3));
        assert_eq!(t2.entries[3].gang_id(), 42);
        assert_eq!(t2.entries[4], t.entries[3]);
        assert!(!t2.all_default());
        // the shipped table reads
        let shipped = g.read("Data/Hall Of Fame.dat").ok().and_then(|d| Table::parse(&d));
        if let Some(s) = shipped {
            assert_eq!(s.entries.len(), COUNT);
        }
    }

    /// `entry_of` on a saved game: a score in 0..=100 and the boss's names.
    #[test]
    fn entry_from_save() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let mut w = s.world;
        let me = usize::from(w.values.g_505);
        let (e, inp) = entry_of(&mut w, me, 0).unwrap();
        assert!((0..=100).contains(&e.score));
        assert_eq!(e.score, hof_score(&inp));
        assert!(!e.data.first().is_empty());
        assert_eq!(e.data.face().0, 0x1E);
        // the original's size: no city size in the entry (bytes as before)
        assert_eq!((e.data.city(), e.data.raw[0x5E], e.data.raw[0x5F]), (None, 0, 0));
    }

    /// `HallOfFame_add` 0x667DA0 stores the **plain** counters in the entry — blocks `0x6DEAE0`, people 0x6D8B80 and
    /// net worth 0x6DD2A0 alone (`local_4b4[i·0x1a + 1..3] = local_24 / local_20 / local_1c`) — while only the score
    /// adds the gang's records `+0x4D4` / `+0x4D8` / `+0x4DC`. Emulator check (city1.01, gang 1): the written row
    /// holds 8 blocks / 11 people / 20105, the base counts, and the score 10 came from 16 / 22 / 41915. Sets the
    /// records to known values and checks that the row keeps the base counters and the score keeps the sums.
    #[test]
    fn entry_stores_the_plain_counters_not_the_record_sums() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Ok(s) = crate::session::Session::load(&g, "Week 10.012") else { return };
        let mut w = s.world;
        let me = usize::from(w.values.g_505);
        let boss = w.gangs[me].boss;
        for (k, id) in [("record_blocks", 10i32), ("record_size", 10), ("record_net_worth", 1000)] {
            let ObjData::Gang(gd) = &mut w.obj_mut(boss).data else { return };
            match k {
                "record_blocks" => gd.record_blocks = id as u32,
                "record_size" => gd.record_size = id as u32,
                _ => gd.record_net_worth = id as u32,
            }
        }
        // the base counters the original keeps (the same reads `entry_of` makes, without the records)
        let blocks = w.game.city.blocks.iter().filter(|b| b.v_6a[me] != 0).count() as i32;
        let people = sim::hoods::gang_size(&w, boss);
        let worth = sim::week::net_worth(&mut w.clone(), me).total();
        let (e, inp) = entry_of(&mut w, me, 0).unwrap();
        assert_eq!((inp.blocks, inp.people, inp.worth), (blocks + 10, people + 10, worth + 1000), "the score's sums");
        assert_eq!(e.score, hof_score(&inp));
        assert_eq!((e.data.blocks(), e.data.people(), e.data.worth()), (blocks, people, worth), "the entry's base counters");
        assert_ne!(e.data.blocks(), inp.blocks, "the row does not carry the sum");
    }

    /// Run 82 j (owner answer Q3): an entry of a Fan Huge game keeps the raw numbers and its city size (80 x 64,
    /// "Huge"); another size reads "W x H".
    #[test]
    #[cfg(feature = "fan-edition")]
    fn entry_of_huge_city_has_its_size() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let huge = sim::map_size::MapSize::HUGE;
        let Ok(s) = crate::session::Session::new_city_sized(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), 1, &[], huge) else { return };
        let mut w = s.world;
        let me = usize::from(w.values.g_505);
        let (e, inp) = entry_of(&mut w, me, 0).unwrap();
        assert_eq!(e.score, hof_score(&inp));
        assert_eq!((e.data.city(), e.data.city_name().as_deref()), (Some((80, 64)), Some("Huge")));
        let mut raw = e.data.raw;
        raw[0x5E] = 60;
        raw[0x5F] = 48;
        assert_eq!(Entry { raw }.city_name().as_deref(), Some("60x48"));
    }
}
