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
    let bytes = file_bytes(s)?;
    let path = std::path::Path::new(out);
    write_atomic(path, &bytes)?;
    s.save_book(path, &bytes);
    Ok(())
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
    // Never truncate a pre-existing part file (or follow a link) in a folder the player chose.
    let result = if crate::session::custom_saves() {
        use std::io::Write;
        let mut file = std::fs::File::create_new(&tmp).map_err(|e| format!("{}: {e}", out.display()))?;
        file.write_all(bytes)
    } else {
        std::fs::write(&tmp, bytes)
    };
    if let Err(e) = result {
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
    file_bytes_of(&mut s.world, s.raw.clone(), &mut s.tick, s.saved_balance_rules, s.save_mode)
}

/// [`file_bytes`] of a copy of the session's world and tick state: the same bytes the organiser's Save would write at
/// this moment, while the live session is not touched at all (the saver repairs and normalises the world it is
/// given: `Week_fix_references`, lane counters, retired slots). The in-game feedback report (feedback.rs) saves this
/// way, so taking a report cannot change the game being played.
pub fn file_bytes_copy(s: &Session) -> Result<Vec<u8>, String> {
    let (mut world, mut tick) = (s.world.clone(), s.tick.clone());
    file_bytes_of(&mut world, s.raw.clone(), &mut tick, s.saved_balance_rules, s.save_mode)
}

fn file_bytes_of(world: &mut sim::world::World, raw: Vec<formats::chunks::Chunk>, tick: &mut sim::tick::TickState, saved_balance_rules: bool, mode: formats::save::mode::SaveMode) -> Result<Vec<u8>, String> {
    let save = world.game_save_with(raw, Some(tick));
    // Fan difficulty per gang (docs/fan_gang_difficulty.md "Save"): its record last (none while every gang follows
    // the game)
    let fan = sim::gang_difficulty::fan_records(world);
    // Fan up to 8 gangs (run 82 z, docs/fan_eight_gangs.md): the packed per-gang bits of gangs 4..7 (none in a game
    // of up to four gangs)
    let fan = match (fan, sim::gang_bits::fan_records(world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan "Hold the city" (run 82 z, `sim::hold_city`): the options and runs (none with both options off)
    let fan = match (fan, sim::hold_city::fan_records(world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan up to 8 gangs (run 82 am): the message log filters of colour slots 4..7 (none while all are off)
    let fan = match (fan, sim::message_log::fan_records(world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Fan "Gang merger" (run 82 ah, `sim::gang_merger`): the option and a waiting offer (none with the option off)
    let mut fan = match (fan, sim::gang_merger::fan_records(world)) {
        (Some(mut a), Some(b)) => {
            a.extend_from_slice(&b);
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // under original behaviour a save without the witness record loads as Classic, so a Standard game writes it
    let switches = crate::fixes::rule_switches();
    world.city_rules.append_rules(&mut fan, crate::fixes::original_mode(), saved_balance_rules || switches.legacy_g1 || switches.legacy_ga16);
    if world.city_rules.evaluate_block {
        world.surveys.append(&mut fan);
    }
    mode.append(fan.get_or_insert_with(Vec::new));
    pack_save(world, save, fan.as_deref(), crate::fixes::global().has("GW16"))
}

fn pack_save(world: &sim::world::World, mut save: formats::save::Save, fan: Option<&[u8]>, keep_block_fields: bool) -> Result<Vec<u8>, String> {
    // GW16. The original writer (0x54F460) rotates three block bytes relative to the reader
    // (0x54EE90). Keep the live fields in reader order in this file only. Old files are ambiguous.
    if keep_block_fields {
        for (out, live) in save.game.city.blocks.iter_mut().zip(&world.game.city.blocks) {
            (out.b_69, out.b_6e, out.b_6f) = (live.b_69, live.b_6e, live.b_6f);
        }
    }
    // a Fan large city: the Fan V2 layout with its format record (run 82 b, docs/fan_large_city_step4.md); every
    // original-size city as before. Run 82 k (gate P9): each stage freed once the next one is built
    formats::save::write::save_file_owned(save, fan).map_err(|e| format!("write: {e}"))
}

#[cfg(test)]
mod tests {
    use super::{rotate_backup, write, write_atomic};
    use crate::session::Session;
    use std::path::PathBuf;

    /// GW16, #294. Three distinct markers show the old three-save cycle and the corrected order.
    #[test]
    fn block_fields_follow_the_selected_writer_across_three_reloads() {
        let Some(g) = formats::test_game_dir() else { return };
        let dir = tmp_dir("block_fields");
        let fields = |s: &Session| {
            s.world.game.city.blocks.iter().map(|b| (b.b_68, b.b_69, b.b_6e, b.b_6f)).collect::<Vec<_>>()
        };
        for keep in [false, true] {
            let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
            let b = &mut s.world.game.city.blocks[0];
            (b.b_69, b.b_6e, b.b_6f) = (1, 3, 5);
            for turn in 1..=3 {
                let mut expected = fields(&s);
                let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
                let file = super::pack_save(&s.world, save, None, keep).unwrap();
                assert!(fields(&s) == expected, "the live block fields changed during save");
                if !keep {
                    for (_, v, count, min) in &mut expected {
                        (*v, *count, *min) = (*min, *v, *count);
                    }
                }
                let path = dir.join(format!("block-{keep}-{turn}.01"));
                std::fs::write(&path, file).unwrap();
                s = Session::load(&g, &path.to_string_lossy()).unwrap();
                assert!(fields(&s) == expected, "block fields after reload {turn}, GW16 {keep}");
                std::fs::remove_file(path).unwrap();
            }
        }
        std::fs::remove_dir(dir).unwrap();
    }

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

    /// The Game Rules witnesses (BUGS.md GL9) of a saved game: a save keeps its own rule, a save without one (older
    /// builds, the 1998 game's own saves) loads with the mode's default (Standard here, in normal mode; Classic under
    /// original behaviour, `fixes::missing_witnesses`, `CityRules::read_or` tested in sim), and the bar in force follows the rule with the fixes on
    /// and under `--original-bugs`, while an explicit `--keep-bug GL9` forces the original 64.
    #[test]
    fn witness_rule_round_trip_and_gl9() {
        use sim::city_rules::{CityRules, Witnesses};
        use sim::tick::crime_commit::{witness_min, WITNESS_MIN};
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let fixes = |a: &[&str]| crate::fixes::FixSet::for_game(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None).tick_options().people;
        let dir = tmp_dir("witness_rule");
        for (wit, bar) in [(Witnesses::Rare, 64), (Witnesses::Standard, 16), (Witnesses::Common, 0)] {
            let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
            s.world.city_rules = CityRules { witnesses: wit, ..CityRules::STANDARD };
            let path = dir.join("rules.01");
            std::fs::write(&path, super::file_bytes(&mut s).unwrap()).unwrap();
            let back = Session::load(&g, &path.to_string_lossy()).unwrap();
            assert_eq!(back.world.city_rules.witnesses, wit);
            assert_eq!(witness_min(&back.world, &fixes(&["x"])), bar);
            assert_eq!(witness_min(&back.world, &fixes(&["x", "--original-bugs"])), bar, "a save keeps its rule under original behaviour");
            assert_eq!(witness_min(&back.world, &fixes(&["x", "--keep-bug", "GL9"])), WITNESS_MIN);
            assert_eq!(witness_min(&back.world, &fixes(&["x", "--original-bugs", "--keep-bug", "GL9"])), WITNESS_MIN);
            // the regression tools' options (no fix set): the original bar whatever the save says
            assert_eq!(witness_min(&back.world, &Default::default()), WITNESS_MIN);
        }
        // a save with no rules record: Standard
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        s.world.city_rules = CityRules::STANDARD;
        let bytes = super::file_bytes(&mut s).unwrap();
        assert_only_mode(&bytes, s.save_mode);
        let path = dir.join("plain.01");
        std::fs::write(&path, bytes).unwrap();
        let back = Session::load(&g, &path.to_string_lossy()).unwrap();
        assert_eq!(back.world.city_rules, CityRules::STANDARD);
        assert_eq!(witness_min(&back.world, &fixes(&["x"])), sim::tick::crime_commit::GL9_WITNESS_MIN);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A launcher without legacy defaults must distinguish two off choices from no choices at all.
    #[test]
    fn saving_again_keeps_explicit_skill_and_raid_choices() {
        use sim::city_rules::{CityRules, Witnesses};
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        let chunks = formats::chunks::load_packed(&super::file_bytes(&mut s).unwrap()).unwrap();
        let dir = tmp_dir("saved_choices");
        for recorded in [false, true] {
            let mut fan = None;
            CityRules::STANDARD.append_rules(&mut fan, false, recorded);
            let path = dir.join(format!("choice-{recorded}.01"));
            std::fs::write(&path, formats::save::write::write_packed_fan(&chunks, fan.as_deref()).unwrap()).unwrap();
            let mut loaded = Session::load(&g, &path.to_string_lossy()).unwrap();
            assert_eq!(loaded.world.city_rules, CityRules::STANDARD);
            let copy = super::file_bytes_copy(&loaded).unwrap();
            let saved = super::file_bytes(&mut loaded).unwrap();
            assert!(copy == saved);
            let (_, back) = formats::chunks::load_packed_fan(&saved).unwrap();
            // Return to a launcher which supplies both rules for older saves.
            let legacy = CityRules::read_rules(back.as_deref().unwrap_or_default(), Witnesses::Standard, true, true);
            assert_eq!(legacy, CityRules { g1: !recorded, ga16: !recorded, ..CityRules::STANDARD });
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }

    /// Synthetic backlog: the same 82 low-priority events on an otherwise
    /// unplayed scenario. Check the actual police and event lists after load.
    #[test]
    fn city_rules_and_detectives_round_trip() {
        use formats::save::objects::person::CrimeEvent;
        use sim::world::{Class, Link, ObjData, Ref};
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        for (d, e, wit, top, business, expected) in [
            (0, 0, 0, 0, 0, 40), (1, 1, 1, 2, 1, 60), (2, 2, 2, 0, 0, 80),
            (0, 0, 1, 0, 0, 40), (0, 0, 0, 1, 2, 40),
        ] {
            let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
            let w = &mut s.world;
            let mut rules = sim::city_rules::CityRules::from_all_codes(d, e, wit).with_hood_mix(top, business).with_collection(e);
            rules.g1 = top != 0;
            rules.ga16 = e != 0;
            rules.civic_donations = e == 1;
            rules.rival_donations = top != 0;
            rules.rival_bribes = e == 2;
            rules.rival_cars = wit == 1;
            rules.no_tips = top == 0 && e == 2;
            w.city_rules = rules;
            let police = w.lists.t21.unwrap();
            let suspect = w.gangs[0].boss;
            for _ in 0..82 {
                let event = CrimeEvent {
                    pos: w.obj(suspect).data.entity().unwrap().pos.clone(),
                    crime_type: 18, event_id: w.event_counter, bits_14a: sim::crime_events::state::PENDING,
                    bits_14b: 2, bits_14c: 0, evidence: 0, weeks_left: 3, owner: 0, f_07: 0, room: 0,
                };
                w.event_counter += 1;
                let id = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(event)), Some((police, "events")));
                w.obj_mut(id).links.push(Link { field: "+0x10", at: [0; 3], target: Ref::To(suspect) });
            }
            sim::police_week::assign_detectives(w).unwrap();
            assert_eq!(w.obj(police).child_list("type12.2").len(), expected);
            let bytes = super::file_bytes(&mut s).unwrap();
            if rules == sim::city_rules::CityRules::STANDARD {
                assert_only_mode(&bytes, s.save_mode);
            }
            let dir = tmp_dir("city_rules");
            let path = dir.join("city.01");
            std::fs::write(&path, bytes).unwrap();
            let back = Session::load(&g, &path.to_string_lossy()).unwrap();
            let w = &back.world;
            assert_eq!(w.city_rules, rules);
            let p = w.obj(w.lists.t21.unwrap());
            assert_eq!(p.child_list("type12.2").len(), expected);
            let assigned = p.child_list("events").iter().filter(|&&id| w.obj(id).link("+0x2C").and_then(Ref::obj).is_some()).count();
            assert_eq!(assigned, expected);
            std::fs::remove_file(path).unwrap();
            std::fs::remove_dir(dir).unwrap();
        }
    }

    #[test]
    fn every_independent_start_checks_the_saved_mode_before_loading_install_tables() {
        use formats::save::mode::{SaveMode, NEED_INDEPENDENT, NEED_NORMAL};
        let Some(dir) = crate::pack_table_tests::generated_pack("save-mode") else { return };
        let normal = formats::GameDir::without_executable(dir.join("absent"));
        let g = normal.clone().with_pack(&dir, true).with_independent(vec![]);
        let entries = formats::tables::Tables::load(&g).unwrap().scenarios;
        assert_eq!(entries.len(), 7);
        for (i, e) in entries.iter().enumerate() {
            let mut s = Session::new_game(&g, &e.title).unwrap();
            let bytes = super::file_bytes(&mut s).unwrap();
            let path = dir.join(format!("start{i}.01"));
            std::fs::write(&path, &bytes).unwrap();
            let name = path.to_str().unwrap();
            assert_eq!(Session::load(&normal, name).err().as_deref(), Some(NEED_INDEPENDENT));
            let back = Session::load(&g, name).unwrap();
            assert_eq!(back.save_mode, s.save_mode);
            assert!(!back.data_changed);
            if i != 0 { continue; }

            // Same counted chunks, different provenance. No install is needed.
            let chunks = formats::chunks::load_packed(&bytes).unwrap();
            let write = |name: &str, marker: Option<SaveMode>| {
                let records = marker.map(|m| { let mut b = Vec::new(); m.append(&mut b); b });
                let path = dir.join(name);
                std::fs::write(&path, formats::save::write::write_packed_fan(&chunks, records.as_deref()).unwrap()).unwrap();
                Session::load(&g, path.to_str().unwrap())
            };
            assert!(!write("older.02", None).unwrap().data_changed);
            s.save_mode.independent = false;
            assert_eq!(write("normal.03", Some(s.save_mode)).err().as_deref(), Some(NEED_NORMAL));
            s.save_mode.independent = true;
            s.save_mode.data[0] ^= 1;
            let changed = write("changed.04", Some(s.save_mode)).unwrap();
            assert!(changed.data_changed);
            assert_eq!(changed.save_mode, back.save_mode);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn assert_only_mode(bytes: &[u8], mode: formats::save::mode::SaveMode) {
        let mut expected = Vec::new();
        mode.append(&mut expected);
        assert_eq!(formats::chunks::load_packed_fan(bytes).unwrap().1, Some(expected));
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
