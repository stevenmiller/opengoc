// SPDX-License-Identifier: GPL-3.0-or-later
//! A running game: the loaded `sim::World`, the game clock and the weekly turn.
//!
//! Loading follows the original's order of files (docs/systems/world.md): the save (`formats::save::parse`), the
//! rules tables, and the runtime tables built from the data files (`World::with_assets`). The clock is
//! `sim::tick::Clock` (one `Game_tick` per 30 ms of real time, docs/systems/main_loop.md); when its end-of-week flag
//! comes up, the weekly turn `sim::week::run_week` runs and the week-ended box (type 0x12,
//! docs/systems/ui.md) waits for Enter. Each tick is `sim::tick::run_tick` (clock, vehicles, people; docs/systems/tick.md).

use formats::GameDir;
use sim::tick::{run_tick, TickState};
use sim::week::{self, WeekOptions, WeekReport};
use sim::world::{GameAssets, World};
use std::path::{Path, PathBuf};

/// Per-user writable data. Unix builds follow XDG; Windows keeps the existing working-directory behavior.
pub(crate) fn user_data_path(rel: &str) -> PathBuf {
    #[cfg(unix)]
    let mut root = std::env::var_os("XDG_DATA_HOME")
        .filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from).map(|p| p.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    #[cfg(unix)]
    root.push("opengoc");
    #[cfg(not(unix))]
    let mut root = PathBuf::new();
    for part in rel.split(['/', '\\']) { root.push(part); }
    root
}

/// Week length game `+0x86E4` (not saved; set by the game set-up, docs/systems/tick.md).
pub const WEEK_LENGTH: u32 = 720_000;

pub struct Session {
    pub world: World,
    /// The tick's runtime state (`sim::tick::TickState`: clock, map, animation tables).
    pub tick: TickState,
    pub opts: WeekOptions,
    /// The week-ended box is open (the clock waits).
    pub week_box: Option<String>,
    /// The last weekly turn's report (shown in the box).
    pub last_report: Option<WeekReport>,
    /// Where the world came from.
    pub source: PathBuf,
    /// A scenario start's territory edge planes (chunk 3) are the file's: the original's `App_start_game` never runs
    /// `Plan_territory_edges` 0x5C3C80 for a fresh game (measured: 0 calls in an emulated scenario start, and no
    /// `Organiser_open` 0x5FD8A0 either), so the first [`Session::open_organiser`] keeps them and the later ones
    /// rebuild them as a running game's organiser does. Cleared by that first open.
    pub file_planes: bool,
    /// A scenario start's gangs keep the file's newspaper milestone bits `+0x4EC` through the first
    /// [`Session::open_organiser`]: the emulated scenario start runs no `Organiser_open`, so its first save holds the
    /// file's bits, while the organiser's `News_build` ORs the week's milestones in (`sim::news::headlines`). Set by a
    /// scenario start only (a generated city's emulated start does open the organiser); cleared by that first open.
    pub file_milestones: bool,
    /// The chunk list of that file as it was loaded (chunk order and flags; run 82 k: without the chunk data): the
    /// organiser's Save and the autosave write with it. Kept in memory, not read again from `source`: a Save into the
    /// slot the game was loaded from deletes that file first (run 35 A: the save then failed and the slot was lost).
    pub raw: Vec<formats::chunks::Chunk>,
    /// Set by a weekly turn that ended the game (gameover.rs; program state 11).
    pub game_over: Option<crate::gameover::GameOver>,
    /// Runtime Hall of Fame rank (`+0x16D4`), initially absent for a new game object.
    pub(crate) hof_rank: Option<usize>,
    /// The live uptime for a gang built during a turn (`Gang_ctor` `+0x824`); absent in deterministic runs.
    pub(crate) clock: Option<fn() -> u32>,
    /// The week processing (`Gang_human_turn` / `Gang_ai_turn`, the box `Organiser_close` 0x5FDDB0 opens) waits for
    /// The streets button ([`Session::hit_the_streets`]): set when a game is loaded or started (every game starts in
    /// the organiser, ui.md "Starting the game"; the saves are written before the processing) and by the weekly turn.
    pub processing_due: bool,
    /// The week processing under way step by step ([`Session::week_step`]): the next step to run (`None`: not under
    /// way) and the markers taken before its step 0 (`sim::tick::week_turn::week_processing_step`).
    pub proc_step: Option<u32>,
    pub proc_marks: Option<sim::tick::arrest_marker::WeekMarks>,
    /// The newspaper `News_build` 0x596640 made when the organiser last opened ([`Session::open_organiser`]); the
    /// organiser's newspaper page shows it.
    pub paper: Option<sim::news::Newspaper>,
    /// The leader record of a tutorial launch (launch `+0x34`), applied again by the organiser's Restart
    /// (`Game_load_dispatch` 0x7047D0 -> `Launch_apply_leaders` 0x669190).
    pub launch_leader: Option<sim::new_game::LeaderDetails>,
    /// The launch block as the loaders left it (session_launch.rs): the organiser's Restart / New City and the
    /// Load panel's corrupt-save fallback start again from it.
    pub launch: crate::session_launch::LaunchBlock,
}

/// The save file for `--save <name>`: a path to a file, else a file of that name in `Saved Games`, `Scenarios`,
/// `Tutorials` or `Multiplayer Scenarios` of the install; a name in the port's own `Saved Games` (current folder,
/// where the organiser saves) comes before the install's.
pub fn find_save(g: &GameDir, name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    let own = crate::session::user_data_path("Saved Games").join(name);
    if own.is_file() {
        return Some(own);
    }
    ["Saved Games", "Scenarios", "Tutorials", "Multiplayer Scenarios"]
        .iter()
        .map(|d| g.path(&format!("{d}/{name}")))
        .find(|p| p.is_file())
}

/// Pack name pools must be at least as large as the name pool the loaded save or scenario records (chunk 4): a
/// smaller list would leave generated people without a name. Nothing to check when the names are the install's.
fn check_name_pool(g: &GameDir, used: &formats::save::names_used::NamesUsed) -> Result<(), String> {
    if !g.pack_has(formats::names::PACK_FILE) {
        return Ok(());
    }
    let (names, _) = formats::names::load(g).map_err(|e| e.to_string())?;
    let pool: Vec<(u32, u32, u32)> = used.groups.iter().map(|[m, f]| (m.firsts, f.firsts, m.lasts)).collect();
    formats::names::check_covers(&names, &pool).map_err(|e| format!("pack names ({}): {e}", formats::names::PACK_FILE))
}

/// Loads the data-file tables of `World::with_assets` (as crates/sim/tests/world_assets.rs does).
pub(crate) fn load_assets(g: &GameDir) -> Result<(GameAssets, formats::people::PeopleSprites), String> {
    let read = |p: &str| g.read(p).map_err(|e| format!("{p}: {e}"));
    let loc = formats::locations::parse_locations(&read("Graphics/Map Graphics/locations.dat")?).map_err(|e| e.to_string())?;
    let heads = formats::heads::parse(&read("Graphics/Interface/640/Heads.dat")?).map_err(|e| e.to_string())?;
    let description = g.pack_actor_description().map_err(|e| e.to_string())?;
    let people = match &description {
        Some(d) => d.people_sprites(Vec::new()),
        None => formats::people::parse(&read("Graphics/PeopleSprites.dat")?).map_err(|e| e.to_string())?,
    };
    // the pack's name pools (world/names.json) when it has them, else the install's Names.dat
    let (names, _) = formats::names::load(g).map_err(|e| e.to_string())?;
    let mut assets = GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people);
    // the map markers' scripts (game +0x7E8 / +0x7F0; sim::map_markers): without the file the markers end at once
    if let Ok(d) = read("Graphics/Damage.dat").and_then(|b| formats::locations::parse_damage(&b).map_err(|e| e.to_string())) {
        assets = assets.with_damage(&d);
    }
    // the vehicle part counts (the cars made while playing, sim::police_car)
    if let Some(d) = &description {
        assets = assets.with_vehicle_part_description(&d.vehicles);
    } else if let Ok(v) = read("Graphics/VehicleAndStreetFurnitureSprites.dat").and_then(|b| formats::vehicles::parse(&b).map_err(|e| e.to_string())) {
        assets = assets.with_vehicle_parts(&v);
    }
    Ok((assets, people))
}

impl Session {
    pub fn load(g: &GameDir, save: &str) -> Result<Session, String> {
        let path = find_save(g, save).ok_or_else(|| format!("save {save:?} not found (Saved Games, Scenarios, Tutorials)"))?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (parsed, fan) = formats::save::parse_fan(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        // run 82 b (Fan large city step 4): a Fan V2 save (a large city) is refused by the Legacy edition
        if legacy_refuses(crate::edition::running_fan(), fan.as_deref()) {
            return Err(format!("{}: {LEGACY_REFUSES_V2}", path.display()));
        }
        // run 82 k (gate P9): only the chunk order and the container flags are kept (the writer serialises every
        // chunk from the World, `write_chunks::chunks`; a Huge city's chunk data is about 13 MB)
        let raw = parsed.raw.iter().map(|c| formats::chunks::Chunk { id: c.id, flags: c.flags, data: Vec::new() }).collect();
        let tables = formats::tables::Tables::load(g).map_err(|e| format!("tables: {e}"))?;
        if !tables.pack_families.is_empty() || tables.names_from_pack {
            // a mixed start: the pack's invented rules for these families, the install for the rest (not exact)
            let mut from = tables.pack_families.join(", ");
            if tables.names_from_pack {
                from += if from.is_empty() { "NAMES" } else { ", NAMES" };
            }
            eprintln!("note: families from the asset pack, not the install: {from} (non-exact, mixed)");
        }
        let (assets, people) = load_assets(g)?;
        check_name_pool(g, &parsed.names_used)?;
        let mut world = World::from_save(parsed, tables).after_game_load().with_assets(assets);
        if let Some(b) = &fan {
            sim::gang_difficulty::load_fan_records(&mut world, b);
            sim::gang_bits::load_fan_records(&mut world, b);
            sim::hold_city::load_fan_records(&mut world, b);
            sim::message_log::load_fan_records(&mut world, b);
            sim::gang_merger::load_fan_records(&mut world, b);
        }
        // run 60 b: a saved game (`.0<slot>`) of an older port build may hold lane counts no vehicle holds (walkers
        // stuck at a kerb, owner report R3); the original's saves have none, so this changes nothing for them
        if path.extension().is_some_and(|e| e.to_string_lossy().starts_with('0')) {
            let n = sim::tick::vehicle_leave::clear_orphan_lanes(&mut world);
            if n > 0 {
                eprintln!("{}: lane counters of {n} tiles without a vehicle cleared", path.display());
            }
            // run 61 a: and counts above what the vehicles' counted slots on a tile explain (a tram held the tile at
            // the load, so the count turned orphan only when it moved on)
            let n = sim::tick::vehicle_leave::trim_lane_counts(&mut world);
            if n > 0 {
                eprintln!("{}: lane counters of {n} tiles lowered to their vehicles' slots", path.display());
            }
        }
        let mut tick = TickState::new(&world).with_people_sprites(&people);
        // run 76 b: the arrest markers of a mid-week save (chunk 20; none in a week-end save)
        tick.markers = sim::tick::arrest_marker::Markers::from_saved(&world.game.chunk20);
        if let Some(d) = g.pack_actor_description().map_err(|e| e.to_string())? {
            tick = tick.with_actor_description(&d);
        } else {
            // The vehicle frame counts are optional (the tick falls back to its defaults without them).
            if let Ok(v) = g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").map_err(|e| e.to_string()).and_then(|b| formats::vehicles::parse(&b).map_err(|e| e.to_string())) {
                tick = tick.with_vehicle_sprites(&v);
            }
            if let Ok(v) = g.read("Graphics/VehicleScript.vs").map_err(|e| e.to_string()).and_then(|b| formats::vehscript::parse(&b).map_err(|e| e.to_string())) {
                tick = tick.with_vehicle_scripts(&v);
            }
        }
        let fixes = crate::fixes::global();
        tick.opts = fixes.tick_options();
        let mut s = Session { world, tick, opts: fixes.week_options(), week_box: None, last_report: None, source: path, file_planes: false, file_milestones: false, raw, game_over: None, hof_rank: None, clock: None, processing_due: true, proc_step: None, proc_marks: None, paper: None, launch_leader: None, launch: Default::default() };
        s.launch = crate::session_launch::LaunchBlock::after_saved_load(&s, Default::default());
        Ok(s)
    }

    /// A new game from a scenario (`App_start_game` 0x72BA90 launch mode 4, single player; docs/systems/new_game.md):
    /// `name` is a file (as for [`find_save`]) or a title of `Data\Scenario.txt` (any case). The scenario is loaded,
    /// then `sim::new_game::start_scenario` draws the informer levels and puts the default leader (the install's default
    /// leader) at the head of gang 0 (the local slot `+0x505` is 0 in all shipped scenarios). The informer draws take
    /// the main thread's C runtime generator (`crate::crt::with_main`: the last portrait the front end built
    /// reseeded it); the ticks' own (`World::crt`, the new sim thread's) starts at 1.
    pub fn new_game(g: &GameDir, name: &str) -> Result<Session, String> {
        Session::new_game_with(g, name, &crate::setup::Leader::default())
    }

    /// A new game from a tutorial (`App_start_game` 0x72BA90 launch mode 6; docs/systems/new_game.md): `name` is a
    /// file (as for [`find_save`], e.g. `Tutorials/Tutorial1.dat`). The saved-layout file is loaded with the
    /// saved-game loader, then `sim::new_game::start_tutorial` puts the default leader at the head of gang 0 and sets
    /// game `+0x2EC2` (`World::tutorial`: no autosave, the game stops after week 1 / 2). The front end's Tutorials
    /// page (0x639D00, mainmenu.rs) starts one with the menu's leader ([`Session::new_tutorial_with`]).
    #[cfg(test)]
    pub fn new_tutorial(g: &GameDir, name: &str) -> Result<Session, String> {
        Session::new_tutorial_with(g, name, sim::new_game::LeaderDetails::default())
    }

    /// [`Session::new_tutorial`] with the leader record of the launch (`+0x34`, the front end's `+0x9FC`, which
    /// `App_start_game` keeps across `Game_load_saved` and `Launch_apply_leaders` 0x669190 then applies).
    pub fn new_tutorial_with(g: &GameDir, name: &str, leader: sim::new_game::LeaderDetails) -> Result<Session, String> {
        let mut s = Session::load(g, name)?;
        if s.world.layout == formats::save::header::Layout::Scenario {
            return Err(format!("{}: a scenario file, not a tutorial", s.source.display()));
        }
        // `Game_load_saved` 0x657D90 rewrites the launch block's four player records from the four gangs
        // (`Launch_record_from_gang` 0x65D200) and `App_start_game` 0x72BA90 mode 6 keeps record 0 (the menu's
        // leader); `Launch_apply_leaders` 0x669190 then applies all four. The records 1..3 carry the gangs' own names
        // with face bits 0, and `Gang_apply_leader` 0x669210 zeroes the face / face part / nickname index before it
        // copies them, so the three computer gangs' bosses lose their faces - measured on Tutorial 3 / 4 (nine leaves
        // each: gangs 1..3's face / face_part / nickname 0 in the original, the file's values in the port).
        let p0 = crate::setup::Leader { first: leader.first_name.clone(), last: leader.second_name.clone(), nick: leader.nick_name.clone(), female: leader.sex != 0, name_group: leader.name_group, face_bits: leader.face, ..crate::setup::Leader::default() };
        let mut players: Vec<Option<sim::new_game::LeaderDetails>> = (0..s.world.gangs.len())
            .map(|g| Some(crate::session_launch::leader_from_gang(&s.world, g, &p0).details()))
            .collect();
        if let Some(p) = players.first_mut() {
            *p = Some(leader.clone());
        }
        sim::new_game::start_tutorial(&mut s.world, &players);
        s.launch_leader = Some(leader);
        Ok(s)
    }

    /// The local player's gang slot (chunk 6 game `+0x505`). The local player (run 49 f6): 0x46AB20 marks every gang
    /// but `+0x505` as computer-controlled in single player, 0x6B4D60 says the player controls it and 0x5FD8A0
    /// takes the organiser's colour from it.
    pub fn player(&self) -> usize {
        usize::from(self.world.values.g_505).min(self.world.gangs.len().saturating_sub(1))
    }

    /// One `Game_tick` (`sim::tick::run_tick`). Returns whether the week ended (and the weekly turn ran) on this
    /// tick.
    pub fn tick(&mut self) -> bool {
        self.tick_with(|_| {})
    }

    /// [`Session::tick`] with the front end's part of `Week_end` 0x65FA00 that comes before the weekly turn:
    /// `at_week_end` runs on the world first when the week ends (the window loop closes the person popups there,
    /// `Popups_close_all` 0x753150, which untags their hoods; run 66 c, owner play-test 3 P14).
    pub fn tick_with(&mut self, at_week_end: impl FnOnce(&mut World)) -> bool {
        if self.game_over.is_some() || self.week_box.is_some() {
            return false;
        }
        // `Game_tick` runs on the sim thread (run 50 f5): `World::crt` is its C runtime generator, also when the tick
        // is asked for from main-thread code (crate::crt::on_sim); the week's end below is the main thread's
        let tick = &mut self.tick;
        let r = crate::crt::on_sim(&mut self.world, |w| run_tick(w, tick));
        if r.end_of_week {
            at_week_end(&mut self.world);
            self.end_week();
            return true;
        }
        false
    }

    /// Moves the clock to just before the end-of-week threshold, so the next tick ends the week the normal way
    /// (a front-end shortcut; the original has no such key).
    pub fn skip_to_week_end(&mut self) {
        if self.game_over.is_none() && self.week_box.is_none() {
            self.tick.clock.time = self.tick.clock.week_start.wrapping_add(WEEK_LENGTH - 60);
        }
    }

    /// Runs `f` with the order serial global 0x79D59C as its counter, for a front-end order made outside
    /// `Game_tick` (the organiser's job, audit and lawyer cards, Retry Order, a cancel's re-check). Outside the
    /// tick the global is [`World::order_serial`]: `run_tick` copies it into `TickState::next_order_id` at its start
    /// and back at its end, and the weekly turn and `sim::actions` take serials on the World directly. The tick's
    /// copy is left equal to it.
    ///
    /// Run 77 c: the organiser took its serials on `TickState::next_order_id`, which is stale after a week's end
    /// (the weekly turn moved the World's) and is overwritten from the World by the next tick, so the plans of the
    /// planning phase got ids the weekly turn had given already and the serials they took were lost (the original
    /// takes them from the one global, e.g. `Org_jobcard_confirm` 0x5B9C00's card order and `Lieutenant_add_plan`).
    pub fn with_serial<R>(&mut self, f: impl FnOnce(&mut World, &mut i16) -> R) -> R {
        let before = self.world.order_serial;
        let mut next = before;
        let r = f(&mut self.world, &mut next);
        // serials taken on the World directly inside `f` (none known) come on top
        let direct = self.world.order_serial.wrapping_sub(before);
        debug_assert_eq!(direct, 0, "with_serial: serials taken on the World directly");
        self.world.order_serial = next.wrapping_add(direct);
        self.tick.next_order_id = self.world.order_serial;
        r
    }

    /// The weekly turn (`Week_end` 0x65FA00 and the week-processing box), then the week-end box.
    pub fn end_week(&mut self) {
        if self.game_over.is_some() {
            return;
        }
        // The box shows +0x2594 after Week_end increments it: the week number (WeekEndDialog_open 0x43DDB0, the
        // message box's open virtual 0x77E348) with the raw counter; Week_end adds 1 first (0x65FA35) and opens the
        // box later (Window_open, Week_end.c line 125), so it is the old counter + 1, as shown_week here.
        let ended = self.shown_week();
        // run_week with the tick state's unsaved parts: the gangsters' message stacks +0x158 (fixed by
        // Week_fix_references 0x6635D0, freed by the weeklies) and the markers of list +0x2A8 (the retired leave
        // them, World_cleanup_week 0x663A00 deletes them and clears the people's +0x68): sim::tick::week_turn.
        // the week processing comes when the organiser closes (hit_the_streets), as in the original
        // News_build comes when the organiser opens (close_week_box -> open_organiser)
        let opts = WeekOptions { ai_turn: false, news_build: false, clock: self.clock, ..self.opts };
        // `Week_end` runs on the main thread (the clock panel's update 0x74DF20 -> 0x5C3BC0 in `App_draw_frame`,
        // run 50 f6): its C runtime draws (the ending video 10 / 11, sounds) take that thread's generator
        let (tick, game_over, rank) = (&mut self.tick, &mut self.game_over, &mut self.hof_rank);
        let report = crate::crt::on_main(&mut self.world, |w| {
            sim::tick::week_turn::end_week_with_ending(w, tick, &opts, &mut |w, ending| {
                *game_over = crate::gameover::week_end(w, ending, rank);
            })
        });
        // Fan "Gang merger" (run 82 ah): `--merger-answer` answers an offer to the player at once (merger_ui.rs)
        sim::gang_merger::auto_answer(&mut self.world);
        // The app leaves state 10 when +0x16D0 is set (0x729B22); no week-end box can re-arm this game.
        self.processing_due = self.game_over.is_none();
        self.week_box = self.processing_due.then(|| {
            let stubs = report.stubs().count();
            format!("Week {ended} has ended. ({} steps, {stubs} not reproduced yet)", report.steps.len())
        });
        self.last_report = Some(report);
    }

    /// OK / Enter on the week-end box (`WeekEndDialog_update` 0x43DE20): the new week starts at the current game
    /// time (`+0x944`); the organiser opens (main.rs; `UI_enter_organiser` 0x738AA0 -> `Organiser_open` 0x5FD740,
    /// whose `News_build` runs here: [`Self::open_organiser`]), and the streets button runs the week processing
    /// ([`Self::hit_the_streets`]) before the clock runs again.
    pub fn close_week_box(&mut self) {
        if self.week_box.take().is_some() && self.game_over.is_none() {
            // Fan "Gang merger" (run 82 ah): an offer still unanswered when the box closes (no dialog: a headless run)
            // is declined, before the organiser's newspaper
            sim::gang_merger::resolve(&mut self.world, false);
            self.tick.clock.week_start = self.tick.clock.time;
            self.tick.clock.end_of_week = false;
            self.tick.clock.speed = self.world.game.city.g_16d8.max(1);
            self.world.game.city.g_944 = self.tick.clock.time;
            self.open_organiser();
        }
    }

    /// The organiser opens: 0x5FD8A0 (from `Organiser_open` 0x5FD740 at each week's end and when a game starts in the
    /// organiser, `App_start_game`) runs `News_build` 0x596640 once (`sim::news::news_build`: the tip records age,
    /// the milestone bits, the gangs learn the week's take-overs and constructions, one CRT draw for a default
    /// headline) and the newspaper page shows that paper ([`Self::paper`]). Before it, `Plan_territory_edges`
    /// 0x5C3C80 rewrites the Territory edge planes and the local gang's rival-claims grid `+0x53C`
    /// (`sim::plan_overlay::territory_edges`; saved state, no random numbers).
    pub fn open_organiser(&mut self) {
        if self.game_over.is_some() {
            return;
        }
        self.world.refresh_index();
        let first_after_start = std::mem::take(&mut self.file_planes);
        if !first_after_start {
            sim::plan_overlay::territory_edges(&mut self.world);
        }
        // A scenario start's first opening keeps the gangs' milestone bits `+0x4EC` (the emulated start runs no
        // `Organiser_open`, so its first save holds the file's; docs/newgame-compare.md 7c). Consumed like the planes.
        let keep_milestones = std::mem::take(&mut self.file_milestones);
        let milestones = keep_milestones.then(|| milestone_bits(&self.world));
        // main thread (the organiser's opening): the default headline's draw is that thread's (crate::crt)
        let fix_ge1 = self.opts.fix_ge1;
        self.paper = Some(crate::crt::on_main(&mut self.world, |w| sim::news::news_build(w, crate::names::all(), fix_ge1)));
        if let (true, Some(bits)) = (keep_milestones, milestones) {
            restore_milestone_bits(&mut self.world, &bits);
        }
    }

    /// The streets button (`Organiser_close` 0x5FDDB0 -> the week-processing box `WeekProcess_update` 0x7669D0):
    /// when due, the week processing (`sim::tick::week_turn::week_processing`: `Gang_human_turn` 0x6D6860 starts the
    /// player's lieutenants with their orders, `Lieutenant_start_week` 0x48FF60; `Gang_ai_turn` 0x6D6070 plans the
    /// computer gangs), then the computer gangs' lieutenants set off (`sim::order_run`). Returns whether it ran.
    ///
    /// `Organiser_close` first calls `Map_clear_hot_spots` 0x602E80: every tile's hot-spot flag and block trouble
    /// counter cleared and the last-week report's entries emptied (0x437D70), so the next newspaper and lieutenant
    /// reports hold only the coming week (run 33 G: a skipped week showed the week before's hate-victims banner).
    pub fn hit_the_streets(&mut self) -> bool {
        if self.game_over.is_some() || !self.processing_due {
            return false;
        }
        for step in 0..sim::week::week_processing_steps(&self.world) {
            self.week_step(step);
        }
        true
    }

    /// One step of the week processing as the box runs it (`WeekProcess_update` 0x7669D0, one per UI frame;
    /// weekproc.rs): step 0 takes [`Self::processing_due`] (nothing runs when it is not set) and clears the hot spots
    /// (above), then each of the steps 0..7 runs `sim::tick::week_turn::week_processing_step` (0 the set-up and the
    /// human gang 0, 1..3 the human gangs, 4..7 the computer gangs). Returns whether the step ran.
    pub fn week_step(&mut self, step: u32) -> bool {
        if self.game_over.is_some() {
            return false;
        }
        if step == 0 {
            if !std::mem::take(&mut self.processing_due) {
                return false;
            }
            self.world.clear_hot_spots();
            sim::last_week_report::clear_entries(&mut self.world);
            self.proc_step = Some(0);
        }
        if self.proc_step != Some(step) {
            return false;
        }
        let opts = self.opts;
        // the computer gangs' lieutenants set off inside Gang_ai_plan 0x6D4690 (Lieutenant_start_week 0x48FF60)
        // the box's update runs on the main thread: its C runtime draws (speech, sounds) take that thread's generator
        let (tick, marks) = (&mut self.tick, &mut self.proc_marks);
        let (_, go) = crate::crt::on_main(&mut self.world, |w| sim::tick::week_turn::week_processing_step(w, tick, &opts, step, marks));
        self.proc_step = (go && step + 1 < sim::week::week_processing_steps(&self.world)).then_some(step + 1);
        true
    }

    /// The week number shown to the player: game `+0x2594` + 1 (the autosave of the coming week is named
    /// `Week <+0x2594 + 1>`, docs/systems/ui.md; the Begin box's title "Week %i" is `+0x2594` + 1 too). Run 49 f6: the
    /// clock panel (0x74DF20) shows no week number, and the week-end box prints the counter after `Week_end`'s
    /// increment, which is this value of the week that ended ([`Session::end_week`]).
    pub fn shown_week(&self) -> u32 {
        self.world.week() + 1
    }

    pub fn set_speed(&mut self, s: u8) {
        self.tick.clock.speed = s.clamp(1, 10);
        self.world.game.city.g_16d8 = self.tick.clock.speed;
    }

    /// The player gang's cash (`+0x514`).
    pub fn cash(&self) -> i32 {
        week::gang_data(&self.world, self.player()).cash as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player's lieutenants with an order running (`+0x54`, as the lieutenant keys test it) or a crew
    /// (`+0x1C0`) out with them.
    fn lieutenants_out(s: &Session) -> usize {
        let w = &s.world;
        let out = |lt| w.obj(lt).data.civilian().is_some_and(|c| c.base.route.is_some()) || !w.obj(lt).child_list("type1c").is_empty();
        w.gang(s.player()).child_list("t1f_a").iter().filter(|&&lt| out(lt)).count()
    }

    /// Run 33 D play-test: a loaded game was saved at the streets button, before the week processing (the original
    /// starts every game in the organiser and runs `Gang_human_turn` / `Gang_ai_turn` when it closes). The loaded
    /// week used to run without it: no lieutenant of any gang left headquarters all week. Now the streets button
    /// runs it once, and the weekly turn leaves it for the next one.
    #[test]
    fn loaded_week_processing_at_hit_the_streets() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let (Some(mut idle), Some(mut s)) = (crate::testdata::session(&g, "Week 25.011"), crate::testdata::session(&g, "Week 25.011")) else { return };
        assert!(s.processing_due);
        assert!(s.hit_the_streets());
        assert!(!s.hit_the_streets(), "the processing runs once");
        for _ in 0..1500 {
            idle.tick();
            s.tick();
        }
        let (a, b) = (lieutenants_out(&idle), lieutenants_out(&s));
        eprintln!("lieutenants out after 1500 ticks: without the processing {a}, with it {b}");
        assert_eq!(a, 0);
        assert!(b > 0);
        // the weekly turn runs Week_end only; the processing waits for the organiser to close
        s.skip_to_week_end();
        while !s.tick() {}
        assert!(s.processing_due);
        let r = s.last_report.as_ref().unwrap();
        assert!(!r.steps.iter().any(|st| st.addr == 0x6D6860), "no Gang_human_turn in the weekly turn");
        s.close_week_box();
        assert!(s.processing_due && s.hit_the_streets());
    }

    /// Run 33 G play-test: after a skipped week, Week 25.011's next front page showed the same eight "VICTIMS OF
    /// HATE!" portraits. `Organiser_close` 0x5FDDB0 -> `Map_clear_hot_spots` 0x602E80 -> 0x437D70 empties the
    /// report's entries at the streets button, so the next paper holds only the deaths of the coming week.
    #[test]
    fn report_entries_cleared_at_hit_the_streets() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        let dead = |s: &Session| s.world.game.report.entries.iter().filter(|e| e.kind == 6).count();
        let before = sim::news::build(&s.world, None, 0);
        assert!(dead(&s) > 7, "the saved report holds last week's deaths");
        // run 34 H: the save is in week 6 of a mayoral election, whose result (0x599780, emulator-checked) takes the
        // front page before the hate-victims banner; the deaths are in their section
        assert_eq!(before.headline.as_deref(), Some(formats::tables::ui_text::exe(0x7A2E74)));
        assert!(before.button(4).len() > 8);
        assert!(s.hit_the_streets());
        assert!(s.world.game.report.entries.is_empty());
        assert!(!s.world.game_links.iter().any(|l| l.field.starts_with("report.")));
        // a skipped week: nobody dies, so no victims on the next front page
        s.skip_to_week_end();
        while !s.tick() {}
        assert_eq!(dead(&s), 0);
        let after = sim::news::build(&s.world, None, 0);
        assert!(after.victims.is_empty() && after.button(4).is_empty());
    }

    /// Run 34 H: each opening of the organiser builds the paper once (`open_organiser`, `News_build` 0x596640 from
    /// 0x5FD8A0) and the newspaper page shows that paper. A milestone reached since the last paper takes the front
    /// page (before, the weekly turn set the milestone bits before the front end built its paper, so none ever
    /// showed); the next opening finds the bit set. The appeals for funds are in every paper of the saves.
    #[test]
    fn organiser_opening_builds_the_paper() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let Ok(mut s) = Session::load(&g, "sds.02") else { return };
        assert!(s.paper.is_none());
        let boss = s.world.gangs[0].boss;
        if let sim::world::ObjData::Gang(d) = &mut s.world.obj_mut(boss).data {
            d.f_4ec &= !0x3F800; // the weekly income levels
            d.legal_income = 2_000_000;
        }
        s.open_organiser();
        let p = s.paper.clone().expect("the organiser's paper");
        assert_eq!(p.headline.as_deref(), Some(formats::tables::ui_text::exe(0x7A35BC)));
        assert_eq!(p.button(3).len(), 2, "{:?}", p.button(3));
        // the exe's own appeal text (0x7A2F70) fills both names; check its fixed part
        let tpl = formats::tables::ui_text::exe(0x7A2F70);
        let fixed = tpl.split("%s").nth(1).unwrap_or("");
        let fixed = fixed.rsplit_once("%s").map_or(fixed, |(f, _)| f);
        assert!(p.button(3).iter().all(|t| t.contains(fixed)), "{:?}", p.button(3));
        // the week-end box's OK opens the organiser again: same report, the milestone already reached
        s.week_box = Some(String::new());
        s.close_week_box();
        let p = s.paper.clone().unwrap();
        assert_eq!(p.headline.as_deref(), Some(formats::tables::ui_text::exe(0x7A36A8)));
        assert_eq!(p.victims.len(), 8);
    }

    /// Headless playable path from a generated city: issue a decoded Go to plan, run two weeks through the Session
    /// streets / week-end / organiser boundary, save and reload, then run one more turn after the load. The screen
    /// interaction itself is covered by the playscript runner; this pins the Session API hand-off without a window.
    #[test]
    fn generated_city_two_week_session_save_reload_path() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        if !g.has_executable() {
            return;
        }
        let mut s = Session::new_city(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), 1).expect("new city");
        let player = s.world.gangs[s.player()].boss;
        let lt = *s.world.obj(player).child_list("t1f_a").first().expect("new city lieutenant");
        let target = sim::order_issue::candidates(&s.world, player, 0, 1).into_iter().next().expect("Go to target");
        let card = sim::order_issue::card_in(s.world.rule_size(), 0, Some(target), 0, 0, 1, 0);
        let given = s.with_serial(|w, serial| sim::order_issue::issue(w, player, lt, &card, serial));
        assert!(matches!(given, sim::plans::world::Given::Added { .. }), "Go to order: {given:?}");

        assert!(s.hit_the_streets(), "begin week 1 processing");
        for week in 0..2 {
            for _ in 0..12 {
                s.tick();
            }
            s.skip_to_week_end();
            assert!(s.tick(), "week {} should end", week + 1);
            assert_eq!(s.last_report.as_ref().unwrap().stubs().count(), 0, "generated-city weekly report has no counted stubs");
            assert!(s.week_box.is_some());
            s.close_week_box();
            assert!(s.paper.is_some(), "the organiser opens the week's newspaper");
            if week == 0 {
                assert!(s.hit_the_streets(), "begin week 2 processing");
            }
        }

        let path = std::env::temp_dir().join(format!("gx_session_path_{}.01", std::process::id()));
        let bytes = crate::save_out::file_bytes(&mut s).expect("save live session");
        std::fs::write(&path, bytes).expect("write temporary save");
        let mut back = Session::load(&g, &path.to_string_lossy()).expect("reload temporary save");
        assert_eq!(back.world.week(), s.world.week());
        assert!(back.processing_due, "a loaded game returns to the organiser before Begin Week");
        assert!(back.hit_the_streets(), "begin the loaded game's next week");
        for _ in 0..12 {
            back.tick();
        }
        back.skip_to_week_end();
        assert!(back.tick(), "loaded game completes another week");
        assert!(back.week_box.is_some());
        let _ = std::fs::remove_file(path);
    }

    /// Run 33 H: the play-test's "quiet second week" (sadasd.01: week 1 report kinds {0: 8, 1: 2, 2: 42, 6: 6, 7: 98,
    /// 9: 1, 21: 14}, week 2 {0: 3, 2: 2, 7: 76}) is not the session's week loop. The session (Week_end at the week's
    /// end, the processing at the streets button) gives the same second week as the soak's loop (run10_chunk12
    /// `play_week`: processing inside `run_week`, report never cleared): same new entries by kind, the processing runs
    /// once per week and the AI gangs plan and send their lieutenants out in week 2. The quiet comes from the sim:
    /// the attack node of `Attack Enemy` is 56 after a load (record constructor) and 55 after every `Week_end`
    /// (`GangIntel_income_type` 0x6DF4C0), and the player's one-week orders were not given again (re/notes/
    /// run33_week2_handover.md). Two weeks twice: run with `--release -- --ignored`.
    #[test]
    #[ignore]
    fn second_week_as_soak() {
        use std::collections::BTreeMap;
        let Ok(g) = GameDir::locate(&[]) else { return };
        let (Ok(mut s), Ok(mut k)) = (Session::load(&g, "sadasd.01"), Session::load(&g, "sadasd.01")) else { return };
        let hist = |s: &Session| {
            let mut m = BTreeMap::new();
            for e in &s.world.game.report.entries {
                *m.entry(e.kind).or_insert(0i32) += 1;
            }
            m
        };
        let ai_out = |s: &Session| {
            let w = &s.world;
            (1..w.gang_count()).filter(|&i| week::gang_is_ai(w, i)).map(|i| {
                w.obj(w.gangs[i].boss).child_list("t1f_a").iter()
                    .filter(|&&lt| w.obj(lt).data.civilian().is_some_and(|c| c.base.route.is_some()) || !w.obj(lt).child_list("type1c").is_empty())
                    .count()
            }).sum::<usize>()
        };
        // the session: two weeks
        let mut weeks = Vec::new();
        for _ in 0..2 {
            assert!(s.hit_the_streets());
            assert!(!s.hit_the_streets(), "the processing runs once a week");
            assert!(s.world.game.report.entries.is_empty());
            assert!(ai_out(&s) > 10, "the AI gangs' lieutenants set off");
            while !s.tick() {}
            assert!(s.processing_due);
            weeks.push(hist(&s));
            s.close_week_box();
        }
        // the soak's loop: processing inside run_week, the player's lieutenants and the AI gangs started after the box
        assert!(k.hit_the_streets());
        let mut first = BTreeMap::new();
        for wk in 0..2 {
            while !run_tick(&mut k.world, &mut k.tick).end_of_week {}
            let opts = k.opts;
            sim::tick::week_turn::end_week(&mut k.world, &mut k.tick, &opts);
            if wk == 0 {
                first = hist(&k);
                assert_eq!(first, weeks[0], "week 1 as the session");
                k.week_box = Some(String::new());
                k.close_week_box();
                let gg = sim::actions::gang_of_player(&k.world, usize::from(k.world.values.g_505));
                for lt in k.world.obj(gg).child_list("t1f_a").to_vec() {
                    sim::order_run::start_week(&mut k.world, lt);
                }
                // the week processing ran inside run_week (end_week with ai_turn): the AI gangs are started
                assert!(ai_out(&k) > 10);
            }
        }
        // the soak never empties the report: its second week is what was added (kind-0 / 7 results of an order id
        // already listed merge into the old entry and Week_end drops kind-9 entries of a gone crime event, so only the
        // kinds that are always new are compared)
        let added = |kind: u32| hist(&k).get(&kind).copied().unwrap_or(0) - first.get(&kind).copied().unwrap_or(0);
        for kind in [1u32, 2, 6, 8, 0x15] {
            assert_eq!(added(kind), weeks[1].get(&kind).copied().unwrap_or(0), "week 2 kind {kind} as the soak");
        }
        eprintln!("session week 1 {:?}, week 2 {:?}", weeks[0], weeks[1]);
        assert!(weeks[1].get(&7).copied().unwrap_or(0) > 50, "the computer gangs' orders run and report in week 2");
    }
}

/// The Legacy edition's answer to a Fan V2 save (a Fan large city, docs/fan_large_city_step4.md; later also more
/// than 4 gangs, docs/fan_eight_gangs.md).
pub const LEGACY_REFUSES_V2: &str = "This game was saved by the Fan Edition with a larger city or more gangs; load it in the Fan Edition.";

/// Whether the running edition refuses a save with this Fan block: the Legacy edition and a Fan V2 file (a large
/// city).
pub fn legacy_refuses(fan_edition: bool, fan_block: Option<&[u8]>) -> bool {
    !fan_edition && fan_block.and_then(formats::save::FanFormat::find).is_some_and(|f| f.is_wide())
}

/// The four gangs' newspaper milestone bits `+0x4EC` (`sim::news::headlines` ORs them in at `News_build`).
fn milestone_bits(w: &sim::world::World) -> Vec<u32> {
    (0..w.gangs.len()).map(|i| sim::week::gang_data(w, i).f_4ec).collect()
}

/// Puts back the bits [`milestone_bits`] read (a scenario start's first organiser opening keeps the file's).
fn restore_milestone_bits(w: &mut sim::world::World, bits: &[u32]) {
    for (i, &b) in bits.iter().enumerate().take(w.gangs.len()) {
        sim::week::gang_data_mut(w, i).f_4ec = b;
    }
}

#[cfg(test)]
mod v2_refusal_tests {
    /// Run 82 b: the Legacy edition refuses a Fan V2 file (format record version 2), the Fan edition loads it; a file
    /// without a format record (every original-size save, with or without other Fan records) loads in both.
    #[test]
    fn legacy_refuses_only_v2() {
        let v2 = formats::save::FanFormat::record(80, 64);
        let mut other = vec![0x10u8];
        other.extend_from_slice(&0u32.to_le_bytes());
        assert!(super::legacy_refuses(false, Some(&v2)));
        assert!(!super::legacy_refuses(true, Some(&v2)));
        assert!(!super::legacy_refuses(false, Some(&other)));
        assert!(!super::legacy_refuses(false, None));
        let mut both = other.clone();
        both.extend_from_slice(&v2);
        assert!(super::legacy_refuses(false, Some(&both)));
    }
}
