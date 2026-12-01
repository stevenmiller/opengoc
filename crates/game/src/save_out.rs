// SPDX-License-Identifier: GPL-3.0-or-later
//! `--save-out <path>`: write the session's live world to a save file (`sim::World::game_save`: `Week_fix_references`
//! first, as `Game_save` 0x65D320).
//! The chunk order and container flags come from the originally loaded file; chunk 12 (references) is rebuilt
//! from the world (docs/formats/save_write.md, "Saving the live world").

use crate::session::Session;

/// Run 65 d: the chunk order comes from the session's own loaded file (`Session::raw`); it was read again from
/// `--save`, which is `Week 25.011` (the default) for a game started with `--new`.
pub fn write(s: &mut Session, out: &str) -> Result<(), String> {
    // the bytes first (a failing `Game_save` must not touch the old file), then a temp file and a rename
    write_atomic(std::path::Path::new(out), &file_bytes(s)?)
}

/// Writes `bytes` to `out` through a temporary file next to it and a rename, so an existing save is never
/// destroyed by a failed write: the temp is removed on any error and the destination keeps its old bytes. `rename`
/// replaces the destination (std uses `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` on Windows), so the swap is the last
/// single operation. The error names the destination (the organiser's Save box and the autosave message show it).
pub fn write_atomic(out: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let dir = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    let name = out.file_name().ok_or_else(|| format!("{}: not a file name", out.display()))?;
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(".opengoc-part");
    let tmp = dir.join(tmp_name);
    if let Err(e) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", out.display()));
    }
    #[cfg(feature = "mods")]
    if let Err(e) = backup_before_write(out) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: backup failed: {e}", out.display()));
    }
    if let Err(e) = std::fs::rename(&tmp, out) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", out.display()));
    }
    Ok(())
}

/// Back up an existing save before a slot cleanup removes it. This is a no-op in the vanilla build.
pub(crate) fn backup_before_removal(path: &std::path::Path) -> Result<(), String> {
    #[cfg(feature = "mods")]
    { return backup_existing(path); }
    #[cfg(not(feature = "mods"))]
    { let _ = path; Ok(()) }
}

#[cfg(feature = "mods")]
fn backup_before_write(path: &std::path::Path) -> Result<(), String> { backup_existing(path) }

#[cfg(feature = "mods")]
fn backup_existing(path: &std::path::Path) -> Result<(), String> {
    for request in crate::mods_glue::before_save() {
        if let mods::Request::BackupPreviousSave { generations } = request {
            rotate_backup(path, generations, crate::org_art::game_dir().map(|g| g.root().to_path_buf()).as_deref())?;
        }
    }
    Ok(())
}

#[cfg(any(feature = "mods", test))]
fn rotate_backup(path: &std::path::Path, generations: u8, install: Option<&std::path::Path>) -> Result<(), String> {
    if !(1..=10).contains(&generations) { return Err("backup generation count is out of range".into()); }
    let Ok(source) = path.canonicalize() else { return Ok(()) };
    if let Some(root) = install.and_then(|p| p.canonicalize().ok()) {
        if source.starts_with(root) { return Ok(()); }
    }
    if !source.is_file() { return Ok(()); }
    let parent = source.parent().ok_or("save has no parent directory")?;
    let file_name = source.file_name().ok_or("save has no file name")?;
    let backup = |n: u8| {
        let mut name = file_name.to_os_string();
        name.push(format!(".bak{n}"));
        parent.join(name)
    };
    let temp = parent.join(format!(".opengoc-backup-{}-{}.part", std::process::id(), generations));
    std::fs::copy(&source, &temp).map_err(|e| e.to_string())?;
    for n in generations.saturating_add(1)..=10 { let _ = std::fs::remove_file(backup(n)); }
    for n in (1..generations).rev() {
        let old = backup(n);
        if old.exists() {
            let next = backup(n + 1);
            let _ = std::fs::remove_file(&next);
            if let Err(e) = std::fs::rename(&old, &next) {
                let _ = std::fs::remove_file(&temp);
                return Err(e.to_string());
            }
        }
    }
    let first = backup(1);
    let _ = std::fs::remove_file(&first);
    std::fs::rename(&temp, &first).map_err(|e| { let _ = std::fs::remove_file(&temp); e.to_string() })
}

/// The save file of the live world (`--save-out`, the organiser's Save, the autosave): the chunks and any supported
/// optional records following them.
pub fn file_bytes(s: &mut Session) -> Result<Vec<u8>, String> {
    let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
    // Fan difficulty per gang (docs/fan_gang_difficulty.md "Save"): its record last (none while every gang follows
    // the game)
    let fan = sim::gang_difficulty::fan_records(&s.world);
    // Fan up to 8 gangs (run 82 z, docs/fan_eight_gangs.md): the packed per-gang bits of gangs 4..7 (none in a game
    // of up to four gangs)
    let fan = match (fan, sim::gang_bits::fan_records(&s.world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan "Hold the city" (run 82 z, `sim::hold_city`): the options and runs (none with both options off)
    let fan = match (fan, sim::hold_city::fan_records(&s.world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan up to 8 gangs (run 82 am): the message log filters of colour slots 4..7 (none while all are off)
    let fan = match (fan, sim::message_log::fan_records(&s.world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan "Gang merger" (run 82 ah, `sim::gang_merger`): the option and a waiting offer (none with the option off)
    let fan = match (fan, sim::gang_merger::fan_records(&s.world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // a Fan large city: the Fan V2 layout with its format record (run 82 b, docs/fan_large_city_step4.md); every
    // original-size city as before. Run 82 k (gate P9): each stage freed once the next one is built
    formats::save::write::save_file_owned(save, fan.as_deref()).map_err(|e| format!("write: {e}"))
}

#[cfg(test)]
mod tests {
    use super::{rotate_backup, write, write_atomic};
    use crate::session::Session;
    use std::path::PathBuf;

    fn play(s: &mut Session, weeks: u32) {
        for _ in 0..weeks {
            s.end_week();
            s.close_week_box();
            s.hit_the_streets();
        }
    }

    /// Run 65 d (found by run 65 c): a scenario file loaded as a game (`game --save Scene1.dat`, no `start_scenario`:
    /// the World kept the scenario layout) and saved after a played week wrote a file that did not load ("save chunk
    /// 6: need 151003611 bytes": new actors carry the saved form's 13 bit bytes, the scenario's 12). `Game_save` has
    /// only the saved-game writer, so the save takes the saved layout. Both starts (as a loaded file and as a new
    /// game), three scenarios: scenario -> 2 weeks -> save -> load -> another week -> save -> load.
    #[test]
    fn scenario_games_save_and_load_after_weeks() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("gx_r65d_scen_save_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // the loaded start is the one that failed; one new game as the control (each case plays 3 weeks)
        for (scen, new) in [("Scene1.dat", false), ("Scene7.dat", false), ("Scene4.dat", true)] {
            {
                let mut s = if new { Session::new_game(&g, scen) } else { Session::load(&g, scen) }.unwrap();
                play(&mut s, 2);
                let out = dir.join(format!("{scen}.{new}.01"));
                let p = out.to_string_lossy().to_string();
                write(&mut s, &p).unwrap();
                let file = formats::save::parse(&std::fs::read(&out).unwrap()).unwrap_or_else(|e| panic!("{scen} new={new}: {e}"));
                assert_eq!(file.game.layout, formats::save::header::Layout::Saved, "{scen} new={new}");
                let mut back = Session::load(&g, &p).unwrap_or_else(|e| panic!("{scen} new={new}: {e}"));
                assert_eq!(back.world.week(), s.world.week(), "{scen} new={new}");
                play(&mut back, 1);
                write(&mut back, &p).unwrap();
                Session::load(&g, &p).unwrap_or_else(|e| panic!("{scen} new={new}, second save: {e}"));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gx_save_out_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("temp dir");
        d
    }

    /// Part file of `out` as [`write_atomic`] names it.
    fn part_of(out: &std::path::Path) -> PathBuf {
        let name = out.file_name().unwrap();
        let mut tmp = std::ffi::OsString::from(".");
        tmp.push(name);
        tmp.push(".opengoc-part");
        out.parent().unwrap().join(tmp)
    }

    #[test]
    fn backups_rotate_in_the_save_folder_and_never_touch_the_install() {
        let d = tmp_dir("backup");
        let save = d.join("Campaign.011");
        let install = d.join("install");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(&save, b"save one").unwrap();
        for version in 2..=5 {
            rotate_backup(&save, 3, Some(&install)).unwrap();
            std::fs::write(&save, format!("save {version}")).unwrap();
        }
        assert_eq!(std::fs::read(save.with_file_name("Campaign.011.bak1")).unwrap(), b"save 4");
        assert_eq!(std::fs::read(save.with_file_name("Campaign.011.bak2")).unwrap(), b"save 3");
        assert_eq!(std::fs::read(save.with_file_name("Campaign.011.bak3")).unwrap(), b"save 2");
        assert!(!save.with_file_name("Campaign.011.bak4").exists(), "the configured ceiling is three");
        let protected = install.join("Original.011");
        std::fs::write(&protected, b"install save").unwrap();
        rotate_backup(&protected, 3, Some(&install)).unwrap();
        assert!(!install.join("Original.011.bak1").exists());
        assert_eq!(std::fs::read(&protected).unwrap(), b"install save");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writes_a_new_file_without_leaving_a_part_file() {
        let d = tmp_dir("new");
        let out = d.join("Game.01");
        write_atomic(&out, b"hello").expect("write");
        assert_eq!(std::fs::read(&out).unwrap(), b"hello");
        assert!(!part_of(&out).exists(), "the temp file is renamed away");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn replaces_an_existing_save() {
        let d = tmp_dir("replace");
        let out = d.join("Game.01");
        std::fs::write(&out, b"old save").unwrap();
        write_atomic(&out, b"new save").expect("replace");
        assert_eq!(std::fs::read(&out).unwrap(), b"new save");
        assert!(!part_of(&out).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The property the task asks for: a write that cannot finish leaves the existing save untouched. Provoked by a
    /// directory squatting on the temp file's name, so `std::fs::write` of the temp fails.
    #[test]
    fn a_failed_write_keeps_the_existing_save() {
        let d = tmp_dir("failed");
        let out = d.join("Game.01");
        std::fs::write(&out, b"the save that must survive").unwrap();
        std::fs::create_dir_all(part_of(&out)).expect("squat the temp name with a directory");
        let e = write_atomic(&out, b"new save").expect_err("the temp write must fail");
        assert!(e.contains("Game.01"), "the error names the destination: {e}");
        assert_eq!(std::fs::read(&out).unwrap(), b"the save that must survive");
        let _ = std::fs::remove_dir_all(&d);
    }
}
