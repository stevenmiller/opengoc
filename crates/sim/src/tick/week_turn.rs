// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly turn as the game session runs it between two `Game_tick`s (run 30 M): [`end_week`] wraps
//! [`crate::week::run_week`] with the parts of the turn that touch the tick state's unsaved objects (the markers of
//! game list `+0x2A8`, the gangsters' message stacks `+0x158`, [`super::arrest_marker::Markers`]), and
//! [`start_ai_gangs`] the computer gangs' week start for a world that skipped the week processing (the processing
//! starts them itself inside `Gang_ai_plan` 0x6D4690, run 34 C).

use super::TickState;
use crate::week::{run_week_with_ending, WeekOptions, WeekReport};
use crate::world::World;

/// `Week_end` 0x65FA00 and the week-processing box on the World, with the tick state's unsaved parts:
/// - `Week_fix_references` 0x6635D0 also drops dead senders from the gangsters' message stacks `+0x158`
///   (0x4DB5E0 -> `PtrList_drop_dead` 0x514B80); `Lieutenant_week` 0x48E140 / `Gangster_week` 0x4C3AA0 then free
///   those stacks (`PtrList_free`, ECX = `+0x158`);
/// - the people retired in the turn leave their markers, their copies keep them
///   ([`super::arrest_marker::Markers::week_after`]);
/// - `World_cleanup_week` 0x663A00 (step 25) deletes the markers of list `+0x2A8` and clears the people's `+0x68`
///   ([`super::arrest_marker::Markers::week_cleanup`]). Nothing in the rest of the turn reads the markers, so this
///   runs after [`run_week`].
pub fn end_week(w: &mut World, st: &mut TickState, opts: &WeekOptions) -> WeekReport {
    end_week_with_ending(w, st, opts, &mut |_, _| {})
}

/// [`end_week`] with the front end's callback for recording the final counters before human succession.
pub fn end_week_with_ending(
    w: &mut World,
    st: &mut TickState,
    opts: &WeekOptions,
    at_ending: &mut dyn FnMut(&mut World, Option<u8>),
) -> WeekReport {
    let pair_trace = std::env::var_os("WF_TRACE_PAIRS").is_some();
    let pair_state = |w: &World| -> Vec<(usize, Option<u32>, u32, usize)> {
        w.objects.iter().enumerate().filter_map(|(i, o)| match &o.data {
            crate::world::ObjData::T1B(p) => Some((i, o.game_id, p.f_124, p.pairs.len())),
            _ => None,
        }).collect()
    };
    let mut prior = pair_state(w);
    let mut check = |label: &str, w: &World| {
        let current = pair_state(w);
        for &(i, id, serial, len) in &prior {
            if let Some((_, _, after_serial, after_len)) = current.iter().find(|(j, _, _, _)| *j == i) {
                if (serial, len) != (*after_serial, *after_len) {
                    eprintln!("PAIR_WRAPPER stage={label} id={} serial={serial}->{after_serial} len={len}->{after_len}", id.unwrap_or(i as u32));
                }
            }
        }
        prior = current;
    };
    // `Week_end` 0x65FA00 step 1: the week counter `+0x2594` += 1 and the slow-phase flag `+0x86F8` = 0
    // (docs/systems/weekly_turn_C.md). The flag is not saved and a ticked week leaves it set (an odd number of ran
    // ticks), so the next week's ticks would take the slow half on the other ticks without this (the ticked loop's
    // week-2 divergence: the port held `true`, the original 0 after Week_end, and every odd / even tick differed).
    st.clock.week_end();
    // run 50 b3: the ticks' `+0x2C` marks into the World's tiles (the original's one map), so the turn sees them
    crate::world::sync_tick_map(w, st);
    if pair_trace { check("sync_tick_map", w); }
    let _ = crate::fix_refs_people::gangster_msgs_week_fix(w, &mut st.markers.gangster_msgs);
    if pair_trace { check("gangster_msgs_week_fix", w); }
    let marks = st.markers.week_before(w);
    if pair_trace { check("week_before", w); }
    let report = run_week_with_ending(w, opts, at_ending);
    if pair_trace { check("run_week", w); }
    // the owners were collected at each gang's Gang_week_update step
    let msg_owners = std::mem::take(&mut w.week_msg_owners);
    crate::fix_refs_people::gangster_msgs_week_free(&msg_owners, &mut st.markers.gangster_msgs);
    st.markers.week_after(w, marks);
    if pair_trace { check("week_after", w); }
    st.markers.week_cleanup();
    if pair_trace { check("week_cleanup", w); }
    // `Week_end` leaves the week's tile changes on the one map the original has: the placements' stops (`+0x2C |= 0x80`,
    // e.g. the police cars at the station) and the vehicles retired in the turn (`0x618CD0` frees their stop's bits,
    // `crate::vehicle_retire`) reach the World's street tiles here, and the tick state's map, which the ticks and the
    // next week's placement searches read. Without it they stayed in `World::tile_marks` / `World::vehicle_leaves`
    // until a save wrote them, so a *live* second week's searches ran on a map without the first week's marks and its
    // cleared stops: the 16 detectives' station cars landed on other kerbs than the original's (185 leaves in 14
    // fields, `docs/newgame-compare.md` 8), while a reload of the week's save was exact.
    flush_week_marks(w, st);
    if pair_trace { check("flush_week_marks", w); }
    report
}

/// The weekly turn's last step ([`end_week`], [`week_processing`]; the save path runs the same two calls):
/// [`crate::world::apply_week_marks`] puts the turn's pending tile changes (the placements' stops `+0x2C |= 0x80` and
/// the vehicles retired in it, `0x618CD0` clearing their old stop's bits) on the World's street tiles and empties the
/// two lists, and [`crate::world::world_flags_into_map`] copies them into the tick state's map. The original has one
/// map and applies every change at once, so its `Week_end`, its next week's placement searches and its ticks all see
/// the same tiles.
pub(crate) fn flush_week_marks(w: &mut World, st: &mut TickState) {
    crate::world::apply_week_marks(w);
    crate::world::world_flags_into_map(w, st);
}

/// The week-processing box alone (`WeekProcess_update` 0x7669D0: `Gang_human_turn` / `Gang_ai_turn`,
/// [`crate::week::run_week_processing`]) with the markers, as [`start_ai_gangs`]: the game session runs it when the
/// organiser closes (the streets button, `Organiser_close` 0x5FDDB0 opens the box), after [`end_week`] with
/// `ai_turn` off and after a game is loaded or started (every game starts in the organiser, ui.md).
pub fn week_processing(w: &mut World, st: &mut TickState, opts: &WeekOptions) -> WeekReport {
    let marks = st.markers.week_before(w);
    let report = crate::week::run_week_processing(w, opts);
    st.markers.week_after(w, marks);
    // as [`end_week`]: the box's placements (the gangs' bought cars, `crate::vehicle_week`) leave their stop marks on
    // the one map the original has
    flush_week_marks(w, st);
    report
}

/// One step of [`week_processing`] (`WeekProcess_update` 0x7669D0 runs one per UI frame; game/weekproc.rs): the
/// markers are taken before step 0 into `marks` and handed over after the last step (or a hook stop). Nothing else
/// changes the world between the steps (the box is modal and the clock waits), so the steps 0..7 in turn equal
/// [`week_processing`].
pub fn week_processing_step(w: &mut World, st: &mut TickState, opts: &WeekOptions, step: u32, marks: &mut Option<super::arrest_marker::WeekMarks>) -> (WeekReport, bool) {
    if step == 0 {
        *marks = Some(st.markers.week_before(w));
    }
    let (report, go) = crate::week::run_week_processing_step(w, opts, step);
    if !go || step + 1 == crate::week::week_processing_steps(w) {
        if let Some(m) = marks.take() {
            st.markers.week_after(w, m);
        }
    }
    (report, go)
}

/// `crate::order_run::start_ai_gangs` with the markers: a plain hood made a squad's gangster (0x495C00 ->
/// `Hood_copy_from` 0x4D9C20, then the hood's vt `+8`) hands his marker `+0x68` to the copy
/// ([`super::arrest_marker::Markers::week_after`]). Returns the number of plans started. Only for a world whose
/// computer gangs did not run the week processing ([`week_processing`] / [`end_week`] with `ai_turn` start them).
pub fn start_ai_gangs(w: &mut World, st: &mut TickState) -> usize {
    let marks = st.markers.week_before(w);
    let n = crate::order_run::start_ai_gangs(w);
    st.markers.week_after(w, marks);
    n
}

/// `crate::order_run::start_week` (`Lieutenant_start_week` 0x48FF60 on one lieutenant, the organiser's Give /
/// Change Order) with the markers, as [`start_ai_gangs`]: a plain hood made a squad's gangster by 0x495C00 hands
/// his marker `+0x68` to the copy (run 31 A; between weeks only the unlisted markers of a meeting are left).
pub fn start_week(w: &mut World, st: &mut TickState, lt: crate::world::ObjId) -> crate::order_run::Started {
    let marks = st.markers.week_before(w);
    let r = crate::order_run::start_week(w, lt);
    st.markers.week_after(w, marks);
    r
}

#[cfg(test)]
mod week_marks_tests {
    use super::flush_week_marks;
    use crate::tick::TickState;
    use crate::world::World;

    /// [`flush_week_marks`] is the weekly turn's last step: the pending marks reach the World's street tiles and the
    /// tick state's map, and the two pending lists are empty (the original has one map, so its `Week_end` and its next
    /// week's placements see the week's stop marks at once). A shipped save is needed for the World; skips without the
    /// install.
    #[test]
    fn the_weekly_turn_leaves_its_marks_on_the_world_and_the_tick_map() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(bytes) = std::fs::read(g.path("Saved Games/city1.01")) else { return };
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables).after_game_load();
        let mut st = TickState::new(&w);
        // a street tile of the World with no stop bit yet, and its pending mark
        let bw = w.game.city.blocks_w as i32;
        let (mut at, mut before) = (None, 0u32);
        'find: for y in 5..w.game.city.blocks_h as i32 * 5 - 5 {
            for x in 5..bw * 5 - 5 {
                if let Some(v) = crate::map::Map::from_world(&w).tile(x, y).map(|t| t.flags2c) {
                    if v & 0x80 == 0 && crate::map::Map::from_world(&w).tile(x, y).is_some_and(|t| t.kind == crate::map::kind::STREET) {
                        at = Some((x as i16, y as i16));
                        before = v;
                        break 'find;
                    }
                }
            }
        }
        let (x, y) = at.expect("a street tile");
        w.tile_marks.push(crate::police_car::TileMark { x, y, clear: 0, set: 0x80 });
        assert_eq!(w.vehicle_leaves.len(), 0);
        flush_week_marks(&mut w, &mut st);
        let world = crate::map::Map::from_world(&w).tile(i32::from(x), i32::from(y)).unwrap().flags2c;
        assert_eq!(world & 0xFF_FFFF, (before & !0x80) | 0x80, "the mark is on the World's tile");
        let live = st.map.tile(i32::from(x), i32::from(y)).unwrap().flags2c;
        assert_eq!(live & 0xFF_FFFF, world & 0xFF_FFFF, "and on the tick state's map");
        assert!(w.tile_marks.is_empty() && w.vehicle_leaves.is_empty(), "the pending lists are empty");
    }

    /// A block the week rebuilt (a lot built, the block type rolled again: `crate::block_lots`) has its new type in
    /// the tick state's map after the turn, so the next week's ticks read it (the residents' idle acts,
    /// `Civilian_maybe_act` 0x5DDDC0, test the type of the block they stand on).
    #[test]
    fn a_block_the_week_rebuilt_has_its_new_type_in_the_tick_map() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let mut st = TickState::new(&w);
        let bi = w.game.city.blocks.len() / 2;
        let ty = w.game.city.blocks[bi].v_64 ^ 0x23;
        w.game.city.blocks[bi].v_64 = ty;
        assert_ne!(st.map.blocks[bi].kind, ty);
        flush_week_marks(&mut w, &mut st);
        assert_eq!(st.map.blocks[bi].kind, ty);
        assert_eq!(st.map.blocks, crate::map::Map::from_world(&w).blocks, "the other blocks are untouched");
    }
}
