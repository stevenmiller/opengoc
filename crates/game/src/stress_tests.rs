// SPDX-License-Identifier: GPL-3.0-or-later
//! Ignored headless stress harness: plays many weeks from every installed scenario, multiplayer scenario,
//! tutorial, saved game and from generated cities, with random valid player actions, random mouse / keyboard input
//! through the window loop's own handlers (`main::click` / `release` / `render` / `org_frame`) and save / load in
//! between. It looks for panics, hangs and saves that do not load again (`docs/status/stability.md`).
//!
//! `cargo test --release -p game --bin game stress_play -- --ignored --nocapture`
//!
//! | Variable | Meaning (default) |
//! |---|---|
//! | `STRESS_ONLY` | comma-separated source name prefixes: `scen`, `mp`, `tut`, `save`, `city`, `fan` (all) |
//! | `STRESS_SEEDS` | one seed or `a-b` (1) |
//! | `STRESS_WEEKS` | weeks per game (10) |
//! | `STRESS_SHARD` | `i/n`: only every n-th game, starting at i (0/1) |
//! | `STRESS_UI` | input events per planning phase (150) |
//! | `STRESS_ACTIONS` | most player actions per planning phase (25; 0 for long games the computer gangs play) |
//! | `STRESS_FULL` | one week in this many is ticked to its end; the others are cut short (4) |
//! | `STRESS_SURVIVE` | keep the player in the game ([`protect`]), for late weeks (off) |
//! | `STRESS_ARGS` | the game's own arguments, separated by spaces: `--fix-bugs`, `--original-bugs`, `--keep-bug ID` (none) |
//! | `STRESS_TRACE` | print every action |
//!
//! `stress_menu` does the same to the front end: random input on every menu page and on the pages after each game
//! ending, starting what the menu launches (`STRESS_SEEDS`, `STRESS_UI` events per seed, default 20 000).
//!
//! A game that ends well also prints what came of it, [`Tally`]: orders by their answer and their result, arrests,
//! trials, elections and mergers. Counting changes nothing in the game or its trace.
//!
//! A failing game prints its source, seed, week, the panic with its place and the last actions; the same source and
//! seed repeat it: each game has a process of its own, a new, empty temp folder and a clock that only the harness
//! moves, so neither an earlier game's settings and saves nor a busy computer changes what the player does. The `trace` in a game's result line is a hash
//! of its actions and saves; two runs of one game print the same one. The folder is the current directory while the
//! game runs (the port's `Saved Games` is relative to it); it is deleted after a clean game and kept, with its path
//! printed, after a failure. The install is only read.

use crate::gfx::{Art, Frame};
use crate::plan::Marker;
use crate::session::Session;
use crate::setup::{Leader, Setup};
use crate::{organiser, street_balloons, street_orders, Ui, View};
use formats::save::report::EntryData;
use formats::GameDir;
use sim::court_week::CourtCase;
use sim::crime_events::flag84::ARRESTED;
use sim::order_issue as oi;
use sim::plans::world::Given;
use sim::world::{ObjId, Ref, World};
use sim::{actions, resources};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[path = "stress_protection.rs"]
mod protection;

const SCREEN: (i32, i32) = (800, 600);

static BEAT: AtomicU64 = AtomicU64::new(0);
static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static PANIC: Mutex<String> = Mutex::new(String::new());
/// The running game's trace so far ([`trace`]).
static TRACE: AtomicU64 = AtomicU64::new(0);

/// Folds `bytes` into the running game's trace (FNV-1a).
fn trace(bytes: &[u8]) {
    let h = bytes.iter().fold(TRACE.load(Ordering::Relaxed), |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3));
    TRACE.store(h, Ordering::Relaxed);
}

fn note(text: String) {
    BEAT.fetch_add(1, Ordering::Relaxed);
    trace(text.as_bytes());
    if std::env::var_os("STRESS_TRACE").is_some() {
        eprintln!("    {text}");
    }
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    l.push_back(text);
    while l.len() > 40 {
        l.pop_front();
    }
}

fn log_tail() -> String {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")
}

/// splitmix64: any seed, including 0, gives a full-period stream.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1).max(1) as usize) as i32
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, v: &[T]) -> Option<T> {
        (!v.is_empty()).then(|| v[self.below(v.len())])
    }
}

#[derive(Clone, Debug)]
enum Source {
    Scenario(PathBuf, String),
    Multiplayer(PathBuf),
    Tutorial(PathBuf),
    Save(PathBuf),
    City(u32),
    /// A Fan edition new city: Huge or original size, 4..=8 gangs, a difficulty per rival.
    #[cfg(feature = "fan-edition")]
    Fan(u32),
}

impl Source {
    fn name(&self) -> String {
        let file = |p: &PathBuf| p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match self {
            Source::Scenario(p, _) => format!("scen:{}", file(p)),
            Source::Multiplayer(p) => format!("mp:{}", file(p)),
            Source::Tutorial(p) => format!("tut:{}", file(p)),
            Source::Save(p) => format!("save:{}", file(p)),
            Source::City(n) => format!("city:{n}"),
            #[cfg(feature = "fan-edition")]
            Source::Fan(n) => format!("fan:{n}"),
        }
    }

    fn start(&self, g: &GameDir, rng: &mut Rng, args: &[String]) -> Result<Session, String> {
        let leader = Leader { female: rng.chance(30), colour: rng.below(4) as u8, ..Leader::default() };
        let mut session = match self {
            // the title of Data\Scenario.txt, as Load Scenario hands it over (so Restart / New City know it)
            Source::Scenario(p, title) => Session::new_game_with(g, if title.is_empty() { p.to_str().unwrap_or_default() } else { title }, &leader),
            Source::Multiplayer(p) => Session::new_game_with(g, &p.to_string_lossy(), &leader),
            Source::Tutorial(p) => Session::start_tutorial(g, &p.to_string_lossy(), &leader),
            // A save already has its own rules. Session::load handles overrides and older saves.
            Source::Save(p) => return Session::load(g, &p.to_string_lossy()),
            Source::City(n) => {
                let setup = random_setup(rng, args)?;
                note(format!("new city seed {n}: {setup:?}"));
                return Session::new_city(g, &setup, &leader, *n);
            }
            #[cfg(feature = "fan-edition")]
            Source::Fan(n) => {
                let setup = random_setup(rng, args)?;
                let size = if rng.chance(50) { sim::map_size::MapSize::HUGE } else { sim::map_size::MapSize::ORIGINAL };
                let gangs = rng.range(4, 8) as usize;
                let difficulty: Vec<u8> = (0..gangs).map(|_| if rng.chance(50) { sim::gang_difficulty::FOLLOW } else { rng.below(3) as u8 }).collect();
                note(format!("new Fan city seed {n}: {size:?} {gangs} gangs difficulty {difficulty:?} {setup:?}"));
                return Session::new_city_gangs(g, &setup, &leader, *n, &difficulty, size, gangs);
            }
        }?;
        // Scenarios and tutorials start from a file, like a new game in the menu.
        session.world.city_rules = crate::new_game_rules(args)?;
        Ok(session)
    }
}

/// Any choice the New Game / Game Options pages offer.
fn random_setup(rng: &mut Rng, args: &[String]) -> Result<Setup, String> {
    Ok(Setup {
        objective: rng.below(4) as u8,
        territory: rng.range(100, 500),
        wealth: rng.range(1000, 5000) * 100,
        power: rng.range(20, 100),
        res: [640, 800, 1024][rng.below(3)],
        economy: rng.below(3) as u8,
        opponents: rng.below(4) as u8,
        money: rng.range(30, 100) * 100,
        hoods: rng.range(6, 10),
        businesses: rng.range(1, 10),
        rules: crate::new_game_rules(args)?,
    })
}

#[test]
fn new_city_uses_the_requested_rules_before_creating_hoods() {
    use sim::city_rules::{Detectives, Expansion, Witnesses};
    let args = ["--detectives", "80", "--ai-expansion", "slow", "--witnesses", "common"].map(String::from);
    let setup = random_setup(&mut Rng(1), &args).unwrap();
    assert_eq!(setup.rules.detectives, Detectives::Many);
    assert_eq!(setup.rules.expansion, Expansion::Slow);
    assert_eq!(setup.rules.witnesses, Witnesses::Common);
    assert!(random_setup(&mut Rng(1), &["--witnesses".into(), "invalid".into()]).is_err());
}

fn files(g: &GameDir, dir: &str, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(g.path(dir)) else { return Vec::new() };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| keep(&n.to_string_lossy().to_ascii_lowercase())))
        .collect();
    v.sort();
    v
}

fn sources(g: &GameDir, seeds: &[u32]) -> Vec<(Source, u32)> {
    let titles = formats::tables::Tables::load(g).map(|t| t.scenarios).unwrap_or_default();
    let mut all = Vec::new();
    for &seed in seeds {
        for p in files(g, "Scenarios", |n| n.ends_with(".dat")) {
            let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let title = titles.iter().find(|e| e.file.eq_ignore_ascii_case(&file)).map_or_else(String::new, |e| e.title.clone());
            all.push((Source::Scenario(p, title), seed));
        }
        for p in files(g, "Multiplayer Scenarios", |n| n.ends_with(".dat")) {
            all.push((Source::Multiplayer(p), seed));
        }
        for p in files(g, "Tutorials", |n| n.ends_with(".dat")) {
            all.push((Source::Tutorial(p), seed));
        }
        for p in files(g, "Saved Games", |n| n.rsplit('.').next().is_some_and(|x| x.starts_with('0') && x.parse::<u32>().is_ok())) {
            all.push((Source::Save(p), seed));
        }
        for k in 0..10 {
            all.push((Source::City(seed.wrapping_mul(1009).wrapping_add(k)), seed));
        }
        #[cfg(feature = "fan-edition")]
        for k in 0..4 {
            all.push((Source::Fan(seed.wrapping_mul(2003).wrapping_add(k)), seed));
        }
    }
    all
}

/// The window loop's state as `main` builds it for a headless run.
pub(crate) fn new_ui(g: &GameDir, art: &Art) -> Ui {
    let (w, h) = SCREEN;
    let (vx, vy, vw, vh) = crate::toolbar::Layout::new(art, crate::toolbar::Kind::Plan, w, h).client();
    Ui {
        view: View { x: vx, y: vy, w: vw, h: vh, sx: 0, sy: 0 },
        debug_info: false,
        rival: None,
        rival_ask: None,
        history: Default::default(),
        sel: None,
        people: false,
        people_aid: true,
        overlay: crate::plan::Overlays::NONE,
        paused: false,
        plan_pick: None,
        roof: None,
        message: String::new(),
        notice: (String::new(), 0),
        pause_seen: (false, 0),
        organiser: None,
        left_held: false,
        ctrl: false,
        street_hold: None,
        picking: None,
        buildings: Vec::new(),
        clock: crate::clock::ClockPanel::new(g, w, h),
        #[cfg(feature = "mods")]
        hud_clock_saved: None,
        #[cfg(feature = "mods")]
        hud_follow: None,
        #[cfg(feature = "mods")]
        hud_portrait: None,
        quit: None,
        merger: None,
        book: crate::black_book::State::default(),
        notes: Default::default(),
        week_proc: None,
        layer_switch: None,
        leave: None,
        tb_pressed: None,
        tips: Some(crate::tooltip::Tooltips::load(g)),
        blink: false,
        ms: 0,
        legend: None,
        legend_pick: None,
        lt_list: None,
        lt_list_front: true,
        street: None,
        in_street: false,
        log: crate::msglog::LogUi::default(),
        area_drag: None,
        plan_drag: None,
        plan_label: None,
        box_pressed: false,
        orders: street_orders::Orders::new(art),
        persons: Default::default(),
        tagged: None,
        autosave: true,
        headless: true,
        cursor: crate::cursor::ARROW,
        help: false,
        help_win: None,
        win_drag: None,
        week_at: None,
    }
}

/// What came of the player's actions and which rare events the game met. The harness only reads the world for it, so
/// the player's choices and the trace stay the same.
#[derive(Default)]
struct Tally {
    /// Job cards by [`Given`]: taken, taken though the lieutenant has the same plan already, too large an area, refused.
    given: [u32; 4],
    /// The player's reported orders by their result in the last week's report ([`Tally::week_end`]).
    results: [u32; 4],
    /// People arrested, of the player's gang and of the others.
    arrests: [u32; 2],
    /// Prisoners at the last week's end, by game id.
    jailed: HashSet<u32>,
    trials: u32,
    /// Cases closed: acquitted, convicted, without a verdict.
    verdicts: [u32; 3],
    /// Elections started / decided.
    elections: [u32; 2],
    mergers: u32,
    /// Times [`protect`] brought the player's boss back, got him out of custody, paid, kept his headquarters, or kept
    /// the last rival.
    rescues: [u32; 5],
}

/// What [`Tally`] compares over a weekly turn: the court cases, the race's week and the mergers so far.
struct BeforeWeekEnd {
    cases: Vec<CourtCase>,
    race: u8,
    mergers: u32,
}

impl Tally {
    fn give(&mut self, r: &Given) {
        let k = match r {
            Given::Added { .. } => 0,
            Given::Duplicate { .. } => 1,
            Given::Smaller { .. } => 2,
            Given::Refused(_) => 3,
        };
        self.given[k] += 1;
    }

    /// Before the weekly turn, which lets most prisoners go.
    fn before_week_end(&mut self, w: &World) -> BeforeWeekEnd {
        let mut now = HashSet::new();
        for (i, o) in w.objects.iter().enumerate() {
            let (Some(h), Some(id)) = (o.data.hood_base(), o.data.game_id()) else { continue };
            if h.flags & ARRESTED == 0 || w.is_removed(ObjId(i as u32)) || o.data.life_state() != Some(0) {
                continue;
            }
            now.insert(id);
            if !self.jailed.contains(&id) {
                self.arrests[usize::from(h.flags & 0x1F != u32::from(w.values.g_505))] += 1;
            }
        }
        self.jailed = now;
        BeforeWeekEnd {
            cases: sim::court_week::court_cases(w).iter().map(|c| c.0).collect(),
            race: w.game.chunk23.g_2555,
            mergers: w.gang_merger.count,
        }
    }

    /// After the weekly turn, before the streets button clears the report.
    fn week_end(&mut self, w: &World, b: &BeforeWeekEnd) {
        for e in &w.game.report.entries {
            // kind 7: another gang's
            if let (0, EntryData::WithList { v4, .. }) = (e.kind, &e.data) {
                self.results[order_result(*v4)] += 1;
            }
        }
        for (c, _) in sim::court_week::court_cases(w) {
            let was = b.cases.iter().find(|o| (o.police, o.event) == (c.police, c.event)).map_or(0, |o| o.state);
            self.trials += u32::from(c.state == 1 && was != 1);
            if c.state == 3 && was != 3 {
                if let Some(n) = self.verdicts.get_mut(usize::from(c.verdict).wrapping_sub(1)) {
                    *n += 1;
                }
            }
        }
        let race = w.game.chunk23.g_2555;
        self.elections[0] += u32::from(b.race == 0 && race == 1);
        self.elections[1] += u32::from(b.race == 5 && race == 6);
        self.mergers += w.gang_merger.count.saturating_sub(b.mergers);
    }
}

/// The index in [`Tally::results`] of a report entry's result (`sim::tick::order_report`): 1 is done; 2 is what an
/// order left at the week's end gets, or a round with people not visited; 5 and 0xB name somebody who refused; the rest
/// failed (0), or their man died (4) or was arrested (7).
fn order_result(v: u32) -> usize {
    match v {
        1 => 0,
        2 => 1,
        5 | 0xB => 2,
        _ => 3,
    }
}

impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join("/");
        write!(
            f,
            "cards taken/again/too large/refused {}, results done/unfinished/refused/failed {}, arrests own/other {}, trials {}, verdicts acquitted/convicted/dropped {}, \
             elections started/decided {}, mergers {}, rescues boss/custody/cash/headquarters/rival {}",
            list(&self.given), list(&self.results), list(&self.arrests), self.trials, list(&self.verdicts), list(&self.elections), self.mergers, list(&self.rescues)
        )
    }
}

/// `STRESS_SURVIVE`: what would end the game at this week's end is put right just before the weekly turn, so that it
/// goes on into the late weeks. A dead boss lives again (the turn puts him back in his headquarters), an arrested one is
/// let go, a gang short of money gets the typed cheat's 50 000, and headquarters the player shut down or put up
/// for sale stay (a gang without any loses its boss). The last rival is kept the same way, and at war, or the player
/// would have won. The week itself, other people's deaths and arrests, and an ending the turn makes itself are left as
/// they are.
fn protect(w: &mut World, player: usize, t: &mut Tally) {
    use sim::week::{gang_alive, gang_data, gang_data_mut};
    let saved = keep_gang(w, player);
    for (n, s) in t.rescues.iter_mut().zip(saved) {
        *n += u32::from(s);
    }
    let (x, y) = headquarters(w, player);
    use sim::buildings::{CLOSED, FOR_SALE, OPEN, SHUT_DOWN};
    if sim::buildings::flags_at(w, x, y).is_some_and(|f| f & (SHUT_DOWN | FOR_SALE) != 0) {
        sim::buildings::set_flags(w, x, y, |f| (f & !(SHUT_DOWN | FOR_SALE | CLOSED)) | OPEN);
        t.rescues[3] += 1;
    }
    let rivals: Vec<usize> = (0..w.gang_bytes()).filter(|&g| g != player && gang_alive(w, g)).collect();
    // `sim::game_end`'s test: either of the two gangs is at war with the other
    let at_war = |w: &World, g: usize| gang_data(w, g).stance.bytes()[player] != 0 || gang_data(w, player).stance.bytes()[g] != 0;
    let enemies: Vec<usize> = rivals.iter().copied().filter(|&g| at_war(w, g)).collect();
    if let ([], [g, ..]) | ([g], _) = (enemies.as_slice(), rivals.as_slice()) {
        let kept = keep_gang(w, *g).contains(&true);
        if enemies.is_empty() {
            gang_data_mut(w, player).stance[*g] = 1;
        }
        t.rescues[4] += u32::from(kept || enemies.is_empty());
    }
}

/// Puts right what makes gang `g` leave the game at the week's end: its boss is dead or arrested, or it cannot pay.
fn keep_gang(w: &mut World, g: usize) -> [bool; 3] {
    let boss = w.gangs[g].boss;
    let dead = !matches!(w.obj(boss).data.life_state(), Some(0));
    if let Some(a) = w.obj_mut(boss).data.actor_mut() {
        a.bits_24b = 0;
    }
    let flags = sim::court_week::hood_flags_mut(&mut w.obj_mut(boss).data).filter(|f| **f & ARRESTED != 0);
    let arrested = flags.map(|f| *f &= !ARRESTED).is_some();
    let poor = (sim::week::gang_data(w, g).cash as i32) < 20_000;
    if poor {
        for &c in crate::cheats::HANSON {
            crate::cheats::hanson(w, g, u32::from(c));
        }
    }
    [dead, arrested, poor]
}

fn headquarters(w: &World, player: usize) -> (i16, i16) {
    let p = &sim::week::gang_data(w, player).pos_2d0;
    (p.x as i16, p.y as i16)
}

struct Run<'a> {
    g: &'a GameDir,
    art: &'a Art,
    s: Session,
    ui: Ui,
    f: Frame,
    marks: Vec<Marker>,
    rng: Rng,
    mouse: (i32, i32),
    dir: PathBuf,
    saves: u32,
    /// `STRESS_ACTIONS`.
    actions: i32,
    /// `STRESS_SURVIVE`.
    survive: bool,
    tally: Tally,
}

impl Run<'_> {
    /// One pass of the window loop's per-frame work; it takes 40 ms of the held clock.
    fn frame(&mut self) {
        let (w, h) = SCREEN;
        let (mx, my) = self.mouse;
        crate::crt::enter(&mut self.s.world);
        self.ui.log.update(&mut self.s, self.art);
        if crate::org_frame(&mut self.s, &mut self.ui) {
            note("(the organiser replaced the world)".into());
            self.marks = crate::plan::markers(&self.s.world);
        }
        crate::crt::leave(&mut self.s.world);
        self.ui.layer_switch = None;
        self.ui.ms += 40;
        street_balloons::advance(40);
        self.ui.blink = self.ui.ms / 1000 % 2 == 0;
        if self.ui.organiser.is_none() && self.ui.picking.is_none() && self.s.week_box.is_none() {
            crate::open_week_proc(&self.s, &mut self.ui);
        }
        if let Some(o) = &mut self.ui.organiser {
            o.hover_window(mx, my, w, h);
            if self.ui.left_held {
                o.held(mx, my);
                o.wins_held(self.art, mx, my);
            }
        }
        if let (Some(st), true) = (&mut self.ui.street, self.ui.in_street) {
            st.auto_step();
        }
        if self.ui.street_hold.is_some() {
            crate::street_hold_frame(&mut self.s, &mut self.ui, self.art, Some(self.mouse));
        }
        let ms = self.ui.ms;
        crate::tips_at(&self.s, &mut self.ui, self.art, w, h, mx, my, ms);
        crate::pick_hover(&self.s, &mut self.ui, self.art, mx, my);
        self.ui.view.clamp(&self.s.world);
        self.s.world.sound_events.clear();
        self.s.world.speech_events.clear();
        self.s.world.message_log.beep = false;
        crate::render(&mut self.f, self.art, &self.s, &mut self.ui, &self.marks);
        if let Some(st) = self.ui.street.as_mut().filter(|_| self.ui.in_street) {
            st.take_counters(&mut self.s.world);
        }
        self.check_mixed("a frame (input or week processing)");
        let id = crate::cursor_at(&self.s, &mut self.ui, self.art, w, h, mx, my);
        crate::cursor::draw(&mut self.f, self.art, id, mx, my);
        // the organiser's Quit / New City end a headless game; this one goes on (a weekly ending is seen in `week`)
        if self.s.game_over.is_some_and(|o| o.code <= 1 && o.rank.is_none()) {
            note(format!("(left for the front end: {:?}; carrying on)", self.s.game_over));
            self.s.game_over = None;
        }
        BEAT.fetch_add(1, Ordering::Relaxed);
    }

    fn point(&mut self) -> (i32, i32) {
        let (w, h) = SCREEN;
        if let Some(o) = &self.ui.organiser {
            let buttons = o.button_list();
            if !buttons.is_empty() && self.rng.chance(85) {
                let b = &buttons[self.rng.below(buttons.len())];
                let mut p = b.split_whitespace().next().unwrap_or("0,0").split(',').map(|v| v.parse::<i32>().unwrap_or(0));
                return (p.next().unwrap_or(0).clamp(0, w - 1), p.next().unwrap_or(0).clamp(0, h - 1));
            }
        } else {
            // the open windows, then the strips at the edges
            let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
            for b in &self.ui.buildings {
                let p = b.place();
                rects.push((p.x, p.y, p.w + 8, p.h + 25));
            }
            for p in &self.ui.persons.list {
                rects.push((p.place.x, p.place.y, p.place.w + 8, p.place.h + 25));
            }
            if let Some((x, y, rw, rh)) = (!rects.is_empty() && self.rng.chance(40)).then(|| rects[self.rng.below(rects.len())]) {
                return (self.rng.range(x, x + rw).clamp(0, w - 1), self.rng.range(y, y + rh).clamp(0, h - 1));
            }
            match self.rng.below(10) {
                0 => return (self.rng.range(0, w - 1), self.rng.range(0, 40)),
                1 => return (self.rng.range(0, w - 1), self.rng.range(h - 60, h - 1)),
                2 => return (self.rng.range(0, 60), self.rng.range(0, h - 1)),
                3 => return (self.rng.range(w - 90, w - 1), self.rng.range(0, h - 1)),
                _ => {}
            }
        }
        (self.rng.range(0, w - 1), self.rng.range(0, h - 1))
    }

    /// A press, sometimes a drag, and the release.
    fn click(&mut self) {
        let (x, y) = self.point();
        let drag = self.rng.chance(8);
        let to = if drag { (self.rng.range(0, SCREEN.0 - 1), self.rng.range(0, SCREEN.1 - 1)) } else { (x, y) };
        let double = self.rng.chance(8);
        let ctrl = self.rng.chance(8);
        let under = self.ui.organiser.as_ref().map_or_else(String::new, |o| {
            o.button_list().into_iter().find(|b| b.starts_with(&format!("{x},{y} "))).unwrap_or_default()
        });
        note(format!(
            "click {x},{y} -> {},{} double {double} ctrl {ctrl} [{:?} street {} roof {} {under}]",
            to.0,
            to.1,
            self.ui.organiser.as_ref().map(|o| o.page),
            self.ui.in_street,
            self.ui.roof.is_some()
        ));
        self.mouse = (x, y);
        street_balloons::advance(if double { 1 } else { self.ui.orders.dbl.time + 1 });
        self.frame();
        self.ui.ctrl = ctrl;
        if double {
            self.press_release((x, y), (x, y));
        }
        self.press_release((x, y), to);
        self.ui.ctrl = false;
        self.frame();
    }

    fn press_release(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.mouse = from;
        self.ui.left_held = true;
        crate::crt::enter(&mut self.s.world);
        crate::click(&mut self.s, &mut self.ui, self.art, &self.marks, from.0, from.1);
        crate::crt::leave(&mut self.s.world);
        // the quit box's Yes ends the process
        self.ui.quit = None;
        if from != to {
            for k in 1..=4 {
                let m = (from.0 + (to.0 - from.0) * k / 4, from.1 + (to.1 - from.1) * k / 4);
                self.mouse = m;
                if self.ui.win_drag.is_some() {
                    crate::win_drag_step(&self.s, &mut self.ui, self.art, m.0, m.1, true);
                }
                if let Some(t) = &mut self.ui.tagged {
                    t.drag(self.art, m.0, m.1);
                }
                if let Some(l) = &mut self.ui.legend {
                    l.held(self.art, m.0, m.1);
                }
                if let Some(l) = &mut self.ui.lt_list {
                    l.held(self.art, m.1);
                }
                crate::drag_to(&self.s, &mut self.ui, m.0, m.1);
                self.ui.clock.drag_to(m.0, m.1);
                self.frame();
            }
        } else if self.rng.chance(10) {
            for _ in 0..self.rng.range(1, 12) {
                self.frame();
            }
        }
        self.ui.left_held = false;
        crate::crt::enter(&mut self.s.world);
        crate::release(&mut self.s, &mut self.ui, self.art, to.0, to.1);
        crate::crt::leave(&mut self.s.world);
    }

    fn right_click(&mut self) {
        let (x, y) = self.point();
        note(format!("right click {x},{y} [{:?} street {}]", self.ui.organiser.as_ref().map(|o| o.page), self.ui.in_street));
        self.mouse = (x, y);
        self.frame();
        crate::crt::enter(&mut self.s.world);
        let (s, ui, art) = (&mut self.s, &mut self.ui, self.art);
        if ui.organiser.as_mut().is_some_and(|o| o.right_click(x, y)) {
        } else if ui.organiser.is_none() && (ui.in_street || ui.roof.is_some()) && ui.persons.right_click(art, s, x, y) {
        } else if ui.organiser.is_none() && crate::right_log_button(s, ui, art, x, y) {
        } else {
            crate::end_pick(s, ui, None);
            ui.sel = None;
        }
        crate::crt::leave(&mut self.s.world);
        self.frame();
    }

    fn right_drag(&mut self) {
        let (a, b) = (self.point(), self.point());
        note(format!("right drag {a:?} -> {b:?}"));
        if let Some(o) = &mut self.ui.organiser {
            o.begin_map_pan(self.art, a.0, a.1);
        }
        for (held, p) in [(true, a), (true, b), (false, b)] {
            self.mouse = p;
            let (s, ui) = (&mut self.s, &mut self.ui);
            if let Some(o) = &mut ui.organiser {
                o.move_map_pan(&s.world, held, p.0, p.1);
            } else if let Some(r) = ui.roof.as_mut().filter(|_| !ui.in_street) {
                r.right_drag(held, p.0, p.1);
            } else if let Some(st) = ui.street.as_mut().filter(|_| ui.in_street) {
                st.right_drag(held, p.0, p.1, s);
            }
            self.frame();
        }
    }

    /// A key as the window loop dispatches it (main.rs), without the keys that write the player's settings.
    fn key(&mut self) {
        // Backspace, Tab, Enter, Esc, the cursor block, digits, letters, + and -, F1..F8 and the punctuation keys
        let keys: Vec<u32> = [
            0x08..=0x09, 0x0D..=0x0D, 0x1B..=0x1B, 0x20..=0x28, 0x2D..=0x2E, 0x31..=0x38, 0x41..=0x46, 0x48..=0x4A,
            0x4C..=0x4C, 0x4F..=0x54, 0x56..=0x57, 0x59..=0x59, 0x6B..=0x6B, 0x6D..=0x6D, 0x70..=0x77, 0xBA..=0xBF,
            0xDB..=0xDB, 0xDD..=0xDE,
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut k = keys[self.rng.below(keys.len())];
        // `E` (skip to the week's end) is the harness's own step
        if k == 0x45 && self.ui.organiser.is_none() {
            k = 0x2D;
        }
        let ctrl = self.rng.chance(8);
        note(format!("key {k:#x} ctrl {ctrl} [{:?} street {} roof {}]", self.ui.organiser.as_ref().map(|o| o.page), self.ui.in_street, self.ui.roof.is_some()));
        self.frame();
        if self.ui.week_proc.is_some() {
            return;
        }
        crate::crt::enter(&mut self.s.world);
        self.dispatch_key(k, ctrl);
        crate::crt::leave(&mut self.s.world);
        self.frame();
    }

    fn dispatch_key(&mut self, k: u32, ctrl: bool) {
        let (w, h) = SCREEN;
        let art = self.art;
        let mouse = self.mouse;
        let (s, ui) = (&mut self.s, &mut self.ui);
        if ui.merger.is_some() {
            let a = ui.merger.as_ref().map_or(crate::merger_ui::Answer::None, |m| m.key(k));
            crate::merger_ui::answer(s, &mut ui.merger, a);
            return;
        }
        if ui.organiser.as_ref().is_some_and(|o| !o.edit_focus() && o.hot_key_of(k, ctrl).is_some()) {
            let covered = ui.organiser.as_ref().is_some_and(|o| o.keys_covered(art, mouse.0, mouse.1));
            if let Some(c) = ui.organiser.as_mut().and_then(|o| o.hot_key(s, k, ctrl, covered)) {
                crate::org_result(s, ui, c);
            }
            return;
        }
        let esc_or_enter = matches!(k, 0x1B | 0x0D);
        if !esc_or_enter && ui.organiser.as_ref().is_some_and(|o| o.keys_box_open() && !o.wins_focus()) {
            if let Some(o) = &mut ui.organiser {
                o.clip_key(s, k);
            }
            return;
        }
        let focus = match &ui.organiser {
            Some(o) => o.wins_focus(),
            None => ui.legend.as_ref().is_some_and(|l| l.has_focus()),
        };
        if !esc_or_enter && focus {
            let code = match k {
                0x24 => Some(0x80),
                0x25 => Some(0x83),
                0x27 => Some(0x84),
                0x23 => Some(0x85),
                0x2E => Some(0x89),
                _ => None,
            };
            match (code, &mut ui.organiser, &mut ui.legend) {
                (Some(c), Some(o), _) => o.wins_key(s, c),
                (Some(c), None, Some(lg)) => lg.key(&s.world, c, street_balloons::now_ms()),
                _ => {}
            }
            return;
        }
        let views = ui.organiser.is_none();
        // As in the window loop, the organiser has already had its hot keys and edits.
        // A remaining city key (including E) must not reach the streets behind it.
        if !views && !crate::organiser_takes_key(k) {
            return;
        }
        let legend_focus = ui.legend.as_ref().is_some_and(|l| l.has_focus());
        match k {
            0x1B => crate::esc(s, ui),
            0x74..=0x77 if ctrl => {
                if let Some((x, y)) = crate::msglog::newest_place(s, k as usize - 0x74) {
                    crate::centre_main(s, ui, x, y);
                }
            }
            0x74..=0x77 => ui.log.open(s, art, k as usize - 0x74, (w, h)),
            0xBF => ui.help = true,
            k2 if ui.in_street && views && crate::view_keys::order_zone(k2).is_some() && !legend_focus => {
                let z = crate::view_keys::order_zone(k2).unwrap_or(street_orders::ZONE_KILL);
                let _ = street_orders::press_column(&mut ui.orders, s, z);
            }
            0x20 if ui.in_street && views && !legend_focus => crate::open_rooftop_from_street(s, ui, art),
            0x20 if !views => {
                if let Some(o) = &mut ui.organiser {
                    o.space();
                }
            }
            k2 if ui.roof.is_some() && views && crate::rooftop_key(s, ui, k2) => {}
            0x24 | 0x21 if !ui.in_street && views => ui.plan_pick = Some(crate::plan::Pick::key(k == 0x24, &ui.view)),
            0x24 if ui.in_street && views => crate::open_rooftop_from_street(s, ui, art),
            0x4F => crate::o_key(s, ui),
            0x2D => crate::switch_view(s, ui),
            0x31..=0x38 if ui.in_street => {
                if let Some(st) = &mut ui.street {
                    street_balloons::lt_key(&mut ui.orders, s, st, art, k as usize - 0x31, street_balloons::now_ms());
                }
            }
            0x25..=0x28 if ui.in_street => {
                if let Some(st) = &mut ui.street {
                    let (dx, dy) = [(-96, 0), (0, -48), (96, 0), (0, 48)][k as usize - 0x25];
                    st.scroll(dx * self.rng.range(1, 40), dy * self.rng.range(1, 40), s);
                }
            }
            0x46 if ui.in_street => {
                if let Some(st) = &mut ui.street {
                    st.toggle_flip(s);
                }
            }
            0x42 if ui.in_street => {
                if let Some(st) = &mut ui.street {
                    st.cut = !st.cut;
                }
            }
            0x48 if ui.in_street => {
                if let Some(st) = &mut ui.street {
                    st.centre_on_hq(s);
                }
            }
            0x25 => ui.view.sx -= crate::plan::BLOCK,
            0x27 => ui.view.sx += crate::plan::BLOCK,
            0x26 => ui.view.sy -= crate::plan::BLOCK,
            0x28 => ui.view.sy += crate::plan::BLOCK,
            0x0D => crate::enter_key(s, ui),
            0x48 => crate::hq_centre(s, ui),
            0x50 => ui.paused = !ui.paused,
            0x44 => crate::people_key(ui),
            0x54 => ui.overlay.toggle(crate::plan::Overlay::Territory),
            0x4C => ui.overlay.toggle(crate::plan::Overlay::LandValue),
            0x53 => ui.overlay.toggle(crate::plan::Overlay::Security),
            0x56 => ui.overlay.toggle(crate::plan::Overlay::Hostility),
            0x43 => ui.overlay.toggle(crate::plan::Overlay::Crime),
            0x4A => crate::lt_area_toggle(s, ui, art, (w, h)),
            0x42 => ui.overlay.toggle(crate::plan::Overlay::ControlledBusinesses),
            0x59 => ui.overlay.toggle(crate::plan::Overlay::BuildingTypes),
            0x52 => ui.overlay.toggle(crate::plan::Overlay::RecentEvents),
            0xBA => crate::overlays::set_mode(crate::overlays::mode() + 1),
            0xDE => crate::overlays::step_lieutenant(&s.world, 1),
            0x45 => s.skip_to_week_end(),
            0x6B | 0xBB | 0xDD | 0xBE => ui.clock.step(s, 1),
            0x6D | 0xBD | 0xDB | 0xBC => ui.clock.step(s, -1),
            _ => {}
        }
    }

    fn typed(&mut self) {
        const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789.'-\x08\x08\x08\\/:*?\"<>|\t\xe9";
        let n = self.rng.range(1, 20);
        let text: Vec<u8> = (0..n).map(|_| CHARS[self.rng.below(CHARS.len())]).collect();
        note(format!("type {:?}", String::from_utf8_lossy(&text)));
        crate::crt::enter(&mut self.s.world);
        for &b in &text {
            let c = char::from(b);
            let (s, ui) = (&mut self.s, &mut self.ui);
            if let Some(o) = ui.organiser.as_mut().filter(|o| o.wins_focus()) {
                o.wins_key(s, c as u32);
            } else if let Some(o) = &mut ui.organiser {
                if !o.biz_char(s, c) {
                    o.clip_char(c);
                }
            } else if let Some(lg) = ui.legend.as_mut().filter(|l| l.has_focus()) {
                lg.key(&s.world, c as u32, street_balloons::now_ms());
            }
        }
        crate::crt::leave(&mut self.s.world);
        self.frame();
    }

    fn input(&mut self) {
        match self.rng.below(100) {
            0..=73 => self.click(),
            74..=79 => self.right_click(),
            80..=83 => self.right_drag(),
            84..=95 => self.key(),
            _ => self.typed(),
        }
    }

    // ---- player actions through the same calls the organiser and the street view make ----

    fn player_gang(&self) -> ObjId {
        self.s.world.gangs[self.s.player()].boss
    }

    fn list(&self, owner: ObjId, field: &str) -> Vec<ObjId> {
        self.s.world.obj(owner).child_list(field).to_vec()
    }

    /// Every hood of the player's gang: the pool and the squads.
    fn hoods(&self) -> Vec<ObjId> {
        let g = self.player_gang();
        let mut v = self.list(g, "hoods_a");
        for lt in self.list(g, "t1f_a") {
            v.extend(self.list(lt, "hoods_a"));
        }
        v
    }

    fn order(&mut self) {
        let gang = self.player_gang();
        let lts = self.list(gang, "t1f_a");
        let Some(lt) = self.rng.pick(&lts) else { return };
        let (kind, _) = oi::CARD_KINDS[self.rng.below(oi::CARD_KINDS.len())];
        let targets = oi::candidates(&self.s.world, gang, kind, 4096);
        let Some(target) = self.rng.pick(&targets) else { return };
        let men = self.rng.below(9) as u8;
        let money = self.rng.range(0, 40) * oi::MONEY_STEP;
        let radius = self.rng.range(0, 8) as u8;
        let flags = if self.rng.chance(30) { self.rng.next() as u16 & (sim::plans::flag::PRIORITY | sim::plans::flag::WAIT | sim::plans::flag::PRIVATE) } else { 0 };
        note(format!("order kind {kind} lt {lt:?} target {target:?} men {men} money {money} radius {radius} flags {flags:#x}"));
        let card = oi::card(kind, Some(target), radius, money, men, flags);
        let r = self.s.with_serial(|w, n| oi::issue(w, gang, lt, &card, n));
        self.tally.give(&r);
    }

    fn cancel_order(&mut self) {
        let gang = self.player_gang();
        let lts = self.list(gang, "t1f_a");
        let Some(lt) = self.rng.pick(&lts) else { return };
        let plans = oi::plan_lines(&self.s.world, lt);
        if plans.is_empty() {
            return;
        }
        let id = plans[self.rng.below(plans.len())].id;
        note(format!("cancel order {id} of {lt:?}"));
        self.s.with_serial(|w, n| oi::cancel(w, gang, lt, id, n));
    }

    fn audit(&mut self) {
        let pick = self.rng.below(100_000);
        let mut o = organiser::Organiser::new();
        let who = o.stress_audit(&mut self.s, pick);
        note(format!("audit {who:?}"));
    }

    fn lawyer(&mut self) {
        // 0x1B (go straight) ends the game
        let class = [0x19u8, 0x19, 0x19, 0x1A, 0x1C, 0x1D, 0x1E][self.rng.below(7)];
        let pick = self.rng.below(100_000);
        note(format!("lawyer card class {class:#x} pick {pick}"));
        let mut o = organiser::Organiser::new();
        let msg = o.stress_lawyer(&mut self.s, class, pick);
        note(format!("  -> {msg:?}"));
    }

    fn hire(&mut self) {
        let gang = self.player_gang();
        let candidates = self.list(gang, "any");
        let Some(c) = self.rng.pick(&candidates) else { return };
        let lts = self.list(gang, "t1f_a");
        let to = match self.rng.below(3) {
            0 => actions::Hire::Pool,
            1 => actions::Hire::Lieutenant,
            _ => match self.rng.pick(&lts) {
                Some(lt) => actions::Hire::Team(lt),
                None => actions::Hire::Pool,
            },
        };
        // the squad lists hold eight lieutenants
        if matches!(to, actions::Hire::Lieutenant) && lts.len() >= 8 {
            return;
        }
        if let actions::Hire::Team(lt) = to {
            if self.list(lt, "hoods_a").len() >= 8 {
                return;
            }
        }
        note(format!("hire {c:?} to {to:?}"));
        let _ = actions::hire(&mut self.s.world, gang, c, to);
    }

    fn roster(&mut self) {
        let gang = self.player_gang();
        let hoods = self.hoods();
        let lts = self.list(gang, "t1f_a");
        match self.rng.below(7) {
            0 => {
                let mut all = hoods;
                if self.rng.chance(15) {
                    all.extend(lts);
                }
                if let Some(id) = self.rng.pick(&all) {
                    note(format!("sack {id:?}"));
                    actions::sack(&mut self.s.world, gang, id);
                }
            }
            1 => {
                if let (Some(id), Some(lt)) = (self.rng.pick(&hoods), self.rng.pick(&lts)) {
                    if self.list(lt, "hoods_a").len() < 8 {
                        note(format!("assign {id:?} to {lt:?}"));
                        let _ = actions::assign(&mut self.s.world, gang, id, lt);
                    }
                }
            }
            2 => {
                if let Some(id) = self.rng.pick(&hoods) {
                    note(format!("send {id:?} to pool"));
                    let _ = actions::send_to_pool(&mut self.s.world, gang, id);
                }
            }
            3 => {
                if lts.len() < 8 {
                    if let Some(id) = self.rng.pick(&hoods) {
                        note(format!("promote {id:?}"));
                        let _ = actions::promote(&mut self.s.world, gang, id);
                    }
                }
            }
            4 => {
                if let Some(id) = self.rng.pick(&lts) {
                    if self.rng.chance(40) {
                        note(format!("demote {id:?}"));
                        let _ = actions::demote(&mut self.s.world, gang, id);
                    }
                }
            }
            _ => {
                let mut all = hoods;
                all.extend(lts);
                if let Some(id) = self.rng.pick(&all) {
                    let mut wage = actions::demand_now(&self.s.world, id);
                    for _ in 0..self.rng.below(6) {
                        wage = actions::pay_step(wage, if self.rng.chance(50) { 1 } else { -1 });
                    }
                    note(format!("wage {id:?} = {wage}"));
                    actions::set_wage(&mut self.s.world, id, wage);
                }
            }
        }
    }

    fn trade(&mut self) {
        let gang = self.player_gang();
        let lts = self.list(gang, "t1f_a");
        let Some(lt) = self.rng.pick(&lts) else { return };
        let k = self.rng.below(resources::WEAPON_PRICES.len());
        let m = self.rng.below(3);
        let what = self.rng.below(7);
        note(format!("resources action {what} lt {lt:?} weapon {k} vehicle {m}"));
        let w = &mut self.s.world;
        match what {
            0 => drop(resources::buy_weapon(w, gang, lt, k)),
            1 => drop(resources::sell_weapon(w, gang, lt, k)),
            2 => drop(resources::give_weapon(w, gang, lt, k)),
            3 => drop(resources::take_weapon(w, gang, lt, k)),
            4 => drop(resources::buy_vehicle(w, gang, lt, m)),
            5 => drop(resources::buy_vehicle(w, gang, gang, m)),
            _ => drop(resources::sell_vehicle(w, gang, lt, m)),
        }
    }

    fn diplomacy(&mut self) {
        let gang = self.player_gang();
        let n = self.s.world.gangs.len();
        if n < 2 {
            return;
        }
        let other = (self.s.player() + 1 + self.rng.below(n - 1)) % n;
        let stance = self.rng.below(5) as u8;
        note(format!("offer gang {other} stance {stance}"));
        actions::set_offer(&mut self.s.world, gang, other as u8, stance);
        if let Some(acc) = self.list(gang, "t1a").first().copied() {
            let on = self.rng.chance(50);
            actions::set_evade_tax(&mut self.s.world, acc, on);
        }
        if let Some(law) = self.list(gang, "t1b").first().copied() {
            let bribes = resources::bribes(&self.s.world, law).len();
            if bribes > 0 && self.rng.chance(20) {
                note("cancel a bribe".into());
                resources::cancel_bribe(&mut self.s.world, law, self.rng.below(bribes));
            }
        }
    }

    fn own_tiles(&self) -> Vec<(usize, usize)> {
        let player = self.s.player() as u8;
        let mut owned = Vec::new();
        for (bi, b) in self.s.world.game.city.blocks.iter().enumerate() {
            for ti in 0..b.tiles.len() {
                if sim::tile_sale::controlled_by_gang(&self.s.world, bi, ti, player) {
                    owned.push((bi, ti));
                }
            }
        }
        owned
    }

    fn property(&mut self) {
        let owned = self.own_tiles();
        let Some((bi, ti)) = self.rng.pick(&owned) else { return };
        let gang = self.player_gang();
        let (x, y) = sim::tick::building_attack::map_pos(&self.s.world, bi, ti);
        let what = self.rng.below(7);
        note(format!("building action {what} at {x},{y}"));
        if self.survive && what == 0 && headquarters(&self.s.world, self.s.player()) == (i32::from(x) as i16, i32::from(y) as i16) {
            return;
        }
        let w = &mut self.s.world;
        let (x, y) = (i32::from(x) as i16, i32::from(y) as i16);
        match what {
            0 => drop(sim::tile_sale::gang_sell_property(w, gang, bi, ti)),
            1 => drop(sim::buildings::set_open(w, x, y, true)),
            2 => drop(sim::buildings::set_open(w, x, y, false)),
            3 => drop(sim::buildings::set_works(w, x, y, true)),
            4 => drop(sim::buildings::set_works(w, x, y, false)),
            5 => drop(sim::buildings::shut_down(w, x, y)),
            _ => drop(sim::buildings::sell(w, x, y)),
        }
    }

    fn action(&mut self) {
        match self.rng.below(20) {
            0..=7 => self.order(),
            8 => self.cancel_order(),
            9 => self.audit(),
            10 | 11 => self.lawyer(),
            12 | 13 => self.hire(),
            14 | 15 => self.roster(),
            16 | 17 => self.trade(),
            18 => self.diplomacy(),
            _ => self.property(),
        }
        self.check_mixed("a player action");
        BEAT.fetch_add(1, Ordering::Relaxed);
    }

    /// Select some of the player's hoods in the street view and give them a street order.
    fn street_order(&mut self) {
        let player = self.s.player() as u8;
        let mine: Vec<ObjId> = (0..self.s.world.objects.len() as u32).map(ObjId).filter(|&id| street_orders::is_own_hood(&self.s.world, id, player)).collect();
        if mine.is_empty() {
            return;
        }
        self.ui.orders.clear(&mut self.s.world);
        for _ in 0..self.rng.range(1, 3) {
            let id = mine[self.rng.below(mine.len())];
            if !self.ui.orders.sel.contains(&id) {
                self.ui.orders.toggle(&mut self.s.world, id);
            }
        }
        if self.ui.orders.sel.is_empty() {
            return;
        }
        use street_orders::Mode;
        let mode = [Mode::Kill, Mode::Assault, Mode::Tail, Mode::Flee, Mode::GoTo][self.rng.below(5)];
        let mut target = None;
        let mut place = None;
        if mode.wants_person() {
            let people: Vec<ObjId> = (0..self.s.world.objects.len() as u32)
                .map(ObjId)
                .filter(|&id| street_balloons::target_ok(&self.s.world, id, player))
                .collect();
            target = self.rng.pick(&people);
            if target.is_none() {
                return;
            }
        } else if matches!(mode, Mode::GoTo) {
            let who: Vec<ObjId> = mine.clone();
            place = self.rng.pick(&who).and_then(|id| self.s.world.obj(id).data.entity().map(|e| e.pos.clone())).filter(|p| p.x >= 0);
            if place.is_none() {
                return;
            }
        }
        note(format!("street order {mode:?} sel {:?} target {target:?}", self.ui.orders.sel));
        street_orders::give(&mut self.s.world, &mut self.s.tick, &mut self.ui.orders.sel, mode, target, place);
        self.ui.orders.col.close();
    }

    // ---- invariants, saving ----

    /// Chunk 5's mixed lists are read back as accountants, lawyers and hoods only: anything else in them is a save
    /// that does not load. Checked after every step, so the report names the step that put it there.
    fn check_mixed(&self, after: &str) {
        use sim::world::Class;
        let l = &self.s.world.lists;
        for (name, list) in [("mixed_a", &l.mixed_a), ("mixed_b", &l.mixed_b)] {
            for &id in list.iter().filter(|&&id| !self.s.world.is_removed(id)) {
                let o = self.s.world.obj(id);
                assert!(matches!(o.class, Class::T1A | Class::T1B | Class::Hood), "UNSAVABLE after {after}: {name} holds {id:?} of class {:?}", o.class);
            }
        }
    }

    fn check_links(&self) {
        let w: &World = &self.s.world;
        let n = w.objects.len() as u32;
        for (i, o) in w.objects.iter().enumerate() {
            if let Some((owner, _)) = o.owner {
                assert!(owner.0 < n, "object {i}: dangling owner {owner:?}");
            }
            for c in &o.children {
                assert!(c.ids.iter().all(|id| id.0 < n), "object {i}: dangling child in {}", c.field);
            }
            for l in &o.links {
                if let Ref::To(id) = l.target {
                    assert!(id.0 < n, "object {i}: dangling link {}", l.field);
                }
            }
        }
    }

    /// Save, load the file again, save and load that; with `keep` the game goes on from the loaded file.
    fn save_load(&mut self, keep: bool) {
        self.saves += 1;
        let path = self.dir.join("stress.01");
        note(format!("save / load (keep {keep})"));
        let bytes = crate::save_out::file_bytes(&mut self.s).unwrap_or_else(|e| panic!("BROKEN SAVE: save failed: {e}"));
        trace(&bytes);
        crate::save_out::write_atomic(&path, &bytes).unwrap_or_else(|e| panic!("BROKEN SAVE: write failed: {e}"));
        let mut loaded = Session::load(self.g, &path.to_string_lossy()).unwrap_or_else(|e| panic!("BROKEN SAVE: the saved game does not load: {e}"));
        crate::playscript::reload(self.g, &self.s).unwrap_or_else(|e| panic!("BROKEN SAVE: reload check: {e}"));
        BEAT.fetch_add(1, Ordering::Relaxed);
        let again = crate::save_out::file_bytes(&mut loaded).unwrap_or_else(|e| panic!("BROKEN SAVE: second save failed: {e}"));
        crate::save_out::write_atomic(&path, &again).unwrap_or_else(|e| panic!("BROKEN SAVE: write failed: {e}"));
        let twice = Session::load(self.g, &path.to_string_lossy()).unwrap_or_else(|e| panic!("BROKEN SAVE: the second save does not load: {e}"));
        if keep {
            self.s = if self.rng.chance(50) { loaded } else { twice };
            self.new_world();
        }
        BEAT.fetch_add(1, Ordering::Relaxed);
    }

    /// The organiser's own Save and Load buttons; the game goes on from the loaded slot.
    fn organiser_save_load(&mut self) {
        if self.ui.organiser.is_none() || self.ui.picking.is_some() {
            return;
        }
        self.saves += 1;
        let slot = self.rng.below(10);
        let name: String = (0..self.rng.range(1, 12)).map(|_| char::from(b"abcXYZ 0189"[self.rng.below(11)])).collect();
        let name = name.trim_end();
        let name = if name.is_empty() { "a" } else { name };
        note(format!("organiser save / load slot {slot} name {name:?}"));
        if let Some(o) = &mut self.ui.organiser {
            o.stress_save_and_load(&mut self.s, slot, name);
        }
        self.frame();
    }

    fn new_world(&mut self) {
        crate::new_world_ui(&self.s, &mut self.ui);
        self.ui.week_proc = None;
        self.ui.organiser = None;
        self.ui.log = Default::default();
        self.ui.log.load_flags(&self.s.world);
        self.s.open_organiser();
        self.ui.organiser = Some(organiser::Organiser::open());
        self.marks = crate::plan::markers(&self.s.world);
    }

    // ---- the week ----

    /// The planning phase: the organiser is open and the player does things.
    fn planning(&mut self, events: usize) {
        if self.ui.organiser.is_none() && self.s.processing_due && self.s.week_box.is_none() {
            self.ui.week_proc = None;
            self.ui.organiser = Some(organiser::Organiser::open());
        }
        let n = if self.actions == 0 { 0 } else { self.rng.range(self.actions.min(2), self.actions) };
        for _ in 0..n {
            if self.s.game_over.is_none() {
                self.action();
            }
        }
        self.frame();
        for i in 0..events {
            if self.s.game_over.is_some() {
                return;
            }
            // the organiser was closed (the streets button, O) or parked by a target pick
            if self.ui.organiser.is_none() && self.ui.picking.is_none() {
                if !self.s.processing_due || self.ui.week_proc.is_some() || self.rng.chance(50) {
                    break;
                }
                // wander through the views before the week starts
                self.ui.organiser = Some(organiser::Organiser::new());
            }
            if let Some(o) = &mut self.ui.organiser {
                if i % 12 == 0 && !o.box_open() && !o.busy() {
                    use organiser::Page;
                    o.page = [Page::Lieutenants, Page::Recruit, Page::Accountant, Page::Gangs, Page::Lawyer, Page::Resources, Page::News, Page::Graphs, Page::Maps, Page::Options]
                        [self.rng.below(10)];
                    note(format!("page {:?}", o.page));
                }
            }
            if self.rng.chance(8) && self.actions > 0 {
                self.action();
            }
            self.input();
        }
    }

    /// The streets button and the week-processing box.
    fn hit_the_streets(&mut self) {
        if self.ui.picking.is_some() {
            crate::end_pick(&self.s, &mut self.ui, None);
        }
        note("(streets)".into());
        self.ui.merger = None;
        self.ui.quit = None;
        self.ui.help = false;
        self.ui.organiser = None;
        crate::open_week_proc(&self.s, &mut self.ui);
        for _ in 0..64 {
            if self.ui.week_proc.is_none() && !self.s.processing_due {
                return;
            }
            self.ui.organiser = None;
            self.frame();
        }
        assert!(!self.s.processing_due && self.ui.week_proc.is_none(), "HANG: the week processing did not finish in 64 frames");
    }

    /// The week on the streets until the week-end box.
    fn streets(&mut self, full: bool) {
        let limit = if full { 60_000 } else { self.rng.range(100, 2500) };
        let mut ticks = 0;
        self.ui.paused = false;
        if self.rng.chance(60) && self.ui.street.is_some() {
            self.ui.in_street = true;
            self.ui.roof = None;
        }
        while self.s.week_box.is_none() && self.s.game_over.is_none() {
            if ticks == limit {
                assert!(!full, "HANG: the week did not end in {limit} ticks");
                note("skip to the week's end".into());
                self.s.skip_to_week_end();
            }
            assert!(ticks < limit + 5_000, "HANG: the week did not end after the skip");
            if ticks % 250 == 0 {
                note(format!("tick {ticks}"));
                self.marks = crate::plan::markers(&self.s.world);
                // a few frames of the player watching and clicking
                for _ in 0..self.rng.range(0, 3) {
                    if self.s.week_box.is_none() {
                        self.input();
                    }
                }
                if self.rng.chance(15) && self.actions > 0 {
                    self.street_order();
                }
                if self.rng.chance(20) && self.ui.street.is_some() {
                    // follow somebody
                    let people: Vec<ObjId> = self.hoods();
                    if let Some(p) = self.rng.pick(&people).and_then(|id| self.s.world.obj(id).data.entity().map(|e| (e.pos.x, e.pos.y))) {
                        if p.0 >= 0 {
                            if let Some(st) = &mut self.ui.street {
                                st.centre_on_tile(&self.s, i32::from(p.0), i32::from(p.1));
                            }
                        }
                    }
                }
                // whatever stops the clock goes away again
                self.ui.paused = false;
                self.ui.quit = None;
                self.ui.merger = None;
                if self.ui.picking.is_some() {
                    crate::end_pick(&self.s, &mut self.ui, None);
                }
                self.ui.organiser = None;
                if self.s.processing_due && self.s.week_box.is_none() {
                    self.hit_the_streets();
                }
                self.frame();
            }
            if self.s.week_box.is_some() {
                break;
            }
            let ui = &mut self.ui;
            let (tally, survive, player) = (&mut self.tally, self.survive, self.s.player());
            let mut before = None;
            let ended = self.s.tick_with(|w| {
                ui.persons.close_all(w);
                before = Some(tally.before_week_end(w));
                if survive {
                    protect(w, player, tally);
                }
            });
            if let Some(b) = before {
                self.tally.week_end(&self.s.world, &b);
            }
            self.check_mixed(if ended { "the week's end" } else { "a tick" });
            if ended {
                self.ui.orders.clear(&mut self.s.world);
                self.ui.orders.col.close();
            }
            BEAT.fetch_add(1, Ordering::Relaxed);
            ticks += 1;
        }
    }

    fn week(&mut self, week: usize, events: usize, full: bool) {
        note(format!("week {week} (game week {}), planning", self.s.world.week()));
        // random spending ends most games as bankrupt within weeks: the game's own D+A+R+T cheat keeps them going
        if self.s.cash() < 5_000 && self.rng.chance(90) {
            note("D+A+R+T".into());
            let p = self.s.player();
            for _ in 0..self.rng.range(10, 60) {
                crate::cheats::dart(&mut self.s.world, p, [true; 4]);
                crate::cheats::dart(&mut self.s.world, p, [false; 4]);
            }
        }
        self.planning(events);
        if self.s.game_over.is_some() {
            return;
        }
        if self.rng.chance(15) && self.s.processing_due && self.s.proc_step.is_none() && self.s.week_box.is_none() && self.ui.week_proc.is_none() {
            self.organiser_save_load();
        }
        if self.rng.chance(50) && self.s.processing_due && self.s.proc_step.is_none() && self.s.week_box.is_none() && self.ui.week_proc.is_none() {
            let keep = self.rng.chance(60);
            self.save_load(keep);
            if keep {
                for _ in 0..self.rng.range(0, 3) {
                    self.action();
                }
            }
        }
        if self.s.processing_due || self.ui.week_proc.is_some() {
            self.hit_the_streets();
        }
        self.ui.organiser = None;
        self.streets(full);
        self.check_links();
        if self.s.game_over.is_some() {
            return;
        }
        for _ in 0..self.rng.range(0, 3) {
            self.input();
        }
        if self.s.week_box.is_some() {
            note("week box OK".into());
            self.ui.merger = None;
            crate::close_box(&mut self.s, &mut self.ui);
        }
        self.frame();
    }
}

fn play(g: &GameDir, art: &Art, source: &Source, seed: u32, weeks: usize, dir: PathBuf) -> String {
    let hash = source.name().bytes().fold(u64::from(seed), |h, b| h.wrapping_mul(131).wrapping_add(u64::from(b)));
    let mut rng = Rng(hash);
    note(format!("start {} seed {seed}", source.name()));
    #[cfg(not(feature = "fan-edition"))]
    let edition = crate::edition::Edition::Legacy;
    #[cfg(feature = "fan-edition")]
    let edition = if matches!(source, Source::Fan(_)) { crate::edition::Edition::Fan } else { crate::edition::Edition::Legacy };
    let args: Vec<String> = std::env::var("STRESS_ARGS").unwrap_or_default().split_whitespace().map(str::to_string).collect();
    crate::fixes::init_rules(&args, None);
    crate::apply_edition(&args, edition, None, true);
    let mut s = source.start(g, &mut rng, &args).unwrap_or_else(|e| panic!("START: {e}"));
    // every game starts in the organiser
    s.open_organiser();
    let mut ui = new_ui(g, art);
    ui.street = crate::street_view(g, art, &s, SCREEN.0, SCREEN.1);
    ui.log.load_flags(&s.world);
    crate::hq_centre(&s, &mut ui);
    ui.organiser = Some(organiser::Organiser::open());
    let marks = crate::plan::markers(&s.world);
    let number = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let actions = number("STRESS_ACTIONS", 25) as i32;
    let survive = number("STRESS_SURVIVE", 0) != 0;
    if survive {
        // a free game: no target or week that ends it
        s.world.game.settings.g_25a8[0] = 0;
        // no new game turns the Fan edition's merger option on by itself, only a save does
        s.world.gang_merger.on = edition.is_fan();
    }
    let mut run = Run { g, art, s, ui, f: Frame::new(SCREEN.0, SCREEN.1), marks, rng, mouse: (0, 0), dir, saves: 0, actions, survive, tally: Tally::default() };
    let events = number("STRESS_UI", 150);
    let full = number("STRESS_FULL", 4).max(1);
    let mut played = 0;
    for week in 1..=weeks {
        let full_week = run.rng.below(full) == 0;
        run.week(week, events, full_week);
        played = week;
        if run.s.game_over.is_some() {
            break;
        }
    }
    // the last state must also survive a save
    if run.s.game_over.is_none() && run.s.processing_due && run.s.week_box.is_none() {
        run.save_load(false);
    }
    format!("{played} weeks, {} save checks, ending {:?}\n  {}", run.saves, run.s.game_over.map(|o| o.code), run.tally)
}

/// A new, empty folder of this process below the temp folder. Windows gives process numbers out again, so a folder that
/// is already there belongs to an earlier run and is left alone.
fn new_folder() -> PathBuf {
    let temp = std::env::temp_dir();
    for n in 0u32.. {
        let p = temp.join(format!("opengoc-stress-{}-{n}", std::process::id()));
        match std::fs::create_dir(&p) {
            Ok(()) => return p,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("temp folder {}: {e}", p.display()),
        }
    }
    unreachable!("a free folder name")
}

/// The UI's tables, the held clock and the panic recorder.
fn setup() -> GameDir {
    let g = GameDir::locate(&[]).expect("set OPENGOC_GAME_DIR to the installed game folder");
    street_balloons::hold_still(true);
    crate::org_art::init(&g);
    crate::msglog::init(&g);
    crate::tagged::init(&g);
    crate::rooftop::init(&g);
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        // the frames of this workspace, innermost first
        let ours: Vec<&str> = trace.lines().filter(|l| l.contains("crates")).take(14).collect();
        *PANIC.lock().unwrap_or_else(|e| e.into_inner()) = format!("{info}\n{}", ours.join("\n"));
    }));
    g
}

/// Undoes [`setup`]'s process-wide parts.
fn finish() {
    street_balloons::hold_still(false);
    let _ = std::panic::take_hook();
}

/// Runs `work` on its own thread in a folder of its own ([`new_folder`]), which is the current directory meanwhile; a
/// panic is its report, two minutes without a heartbeat end the process.
fn guarded(name: &str, g: &GameDir, work: impl FnOnce(&GameDir, &Art, PathBuf) -> String + Send + 'static) -> Option<String> {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
    TRACE.store(0xCBF2_9CE4_8422_2325, Ordering::Relaxed);
    let before = std::env::current_dir().expect("current folder");
    let folder = new_folder();
    std::env::set_current_dir(&folder).expect("temp folder");
    let dir = folder.clone();
    let t0 = Instant::now();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let g = g.clone();
    std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(16 << 20)
        .spawn(move || {
            let art = Art::load(&g).expect("load UI art");
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&g, &art, dir)));
            let _ = tx.send(r.map_err(|_| PANIC.lock().unwrap_or_else(|e| e.into_inner()).clone()));
        })
        .expect("spawn");
    let (mut beat, mut since) = (0, Instant::now());
    let outcome = loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(r) => break r,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                let now = BEAT.load(Ordering::Relaxed);
                if now != beat {
                    (beat, since) = (now, Instant::now());
                } else if since.elapsed() > Duration::from_secs(120) {
                    println!("STRESS HANG {name}: no progress for 120 s; its files are in {}\n{}", folder.display(), log_tail());
                    std::process::exit(3);
                }
            }
            Err(e) => break Err(format!("the game thread ended: {e}")),
        }
    };
    std::env::set_current_dir(before).expect("current folder");
    match outcome {
        Ok(summary) => {
            // what follows the first line goes below the result line
            let (summary, more) = summary.split_once('\n').map_or((summary.as_str(), String::new()), |(a, b)| (a, format!("\n{b}")));
            println!("STRESS ok   {name}: {summary}, trace {:016x} in {:.0} s{more}", TRACE.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
            if let Err(e) = std::fs::remove_dir_all(&folder) {
                println!("(could not delete {}: {e})", folder.display());
            }
            None
        }
        Err(why) => {
            println!("STRESS FAIL {name} after {:.0} s: {why}\n  its files are in {}\n  last actions:\n{}", t0.elapsed().as_secs_f64(), folder.display(), log_tail());
            Some(format!("{name}: {}", why.lines().take(2).collect::<Vec<_>>().join(" ")))
        }
    }
}

/// Plays one game of `test` in a process of its own, picked by `vars` (the settings a game changes, such as the street
/// zoom, live as long as the process); its report goes on to this one's output.
fn in_own_process(test: &str, name: &str, vars: &[(&str, String)]) -> Option<String> {
    let out = std::process::Command::new(std::env::current_exe().expect("this test program"))
        .args([&format!("stress_tests::{test}"), "--exact", "--ignored", "--nocapture"])
        .envs(vars.iter().map(|(n, v)| (n, v)))
        .stderr(std::process::Stdio::inherit())
        .output()
        .expect("start a game");
    let text = String::from_utf8_lossy(&out.stdout);
    let report = text.find("STRESS ").map_or("", |i| &text[i..]);
    // without the test program's own lines
    for l in report.lines().take_while(|l| !l.starts_with("test ") && !l.starts_with("failures:")) {
        println!("{l}");
    }
    (!out.status.success() || !report.starts_with("STRESS ok")).then(|| format!("{name}: {}", report.lines().next().unwrap_or("no report")))
}

fn seeds() -> Vec<u32> {
    let v = std::env::var("STRESS_SEEDS").unwrap_or_else(|_| "1".into());
    let (a, b) = v.split_once('-').unwrap_or((&v, &v));
    (a.parse().expect("STRESS_SEEDS")..=b.parse().expect("STRESS_SEEDS")).collect()
}

#[test]
#[ignore = "long headless stress run; needs the game install (see the module notes)"]
fn stress_play() {
    let g = GameDir::locate(&[]).expect("set OPENGOC_GAME_DIR to the installed game folder");
    let env = |n: &str| std::env::var(n).ok();
    let weeks: usize = env("STRESS_WEEKS").and_then(|v| v.parse().ok()).unwrap_or(10);
    let only: Vec<String> = env("STRESS_ONLY").map(|v| v.split(',').map(str::to_ascii_lowercase).collect()).unwrap_or_default();
    let (shard, shards) = env("STRESS_SHARD")
        .and_then(|v| v.split_once('/').map(|(a, b)| (a.parse::<usize>().expect("STRESS_SHARD"), b.parse::<usize>().expect("STRESS_SHARD"))))
        .unwrap_or((0, 1));
    let list: Vec<(Source, u32)> = sources(&g, &seeds())
        .into_iter()
        .filter(|(s, _)| only.is_empty() || only.iter().any(|p| s.name().to_ascii_lowercase().starts_with(p.as_str())))
        .collect();
    let all = list.len();
    let list: Vec<(usize, (Source, u32))> = list.into_iter().enumerate().filter(|(i, _)| i % shards == shard).collect();
    assert!(!list.is_empty(), "no game matches STRESS_ONLY");
    let mut failures = Vec::new();
    if list.len() > 1 {
        for (i, (source, seed)) in &list {
            // the shard that holds this game only
            failures.extend(in_own_process("stress_play", &format!("{} seed {seed}", source.name()), &[("STRESS_SHARD", format!("{i}/{all}"))]));
        }
        assert!(failures.is_empty(), "{} failing game(s):\n{}", failures.len(), failures.join("\n"));
        return;
    }
    let g = setup();
    for (_, (source, seed)) in list {
        let name = format!("{} seed {seed}", source.name());
        failures.extend(guarded(&name, &g, move |g, art, dir| play(g, art, &source, seed, weeks, dir)));
    }
    finish();
    assert!(failures.is_empty(), "{} failing game(s):\n{}", failures.len(), failures.join("\n"));
}

/// Random input on the front end's pages; what it launches is started (and dropped again).
fn menu(g: &GameDir, art: &Art, seed: u32, events: usize) -> String {
    use crate::mainmenu::{Launch, Menu};
    let mut rng = Rng(u64::from(seed).wrapping_mul(0x5851_F42D_4C95_7F2D));
    #[cfg(not(feature = "fan-edition"))]
    crate::apply_edition(&[], crate::edition::Edition::Legacy, None, true);
    #[cfg(feature = "fan-edition")]
    crate::apply_edition(&[], if seed % 2 == 0 { crate::edition::Edition::Fan } else { crate::edition::Edition::Legacy }, None, true);
    let mut m = Menu::new(g);
    let mut f = Frame::new(640, 480);
    let mut pages = std::collections::BTreeSet::new();
    let mut started = 0;
    for i in 0..events {
        if i % 1500 == 1499 {
            // the page after a finished game
            let code = rng.below(18) as u8;
            let page = rng.below(8) as u8;
            let rank = rng.chance(50).then(|| rng.below(10));
            note(format!("after game: code {code} page {page} rank {rank:?}"));
            m = Menu::after_game(g, code, page, rank);
        }
        let (x, y) = (rng.range(0, 639), rng.range(0, 479));
        let launch = match rng.below(20) {
            0..=11 => {
                let (x2, y2) = if rng.chance(15) { (rng.range(-20, 660), rng.range(-20, 500)) } else { (x, y) };
                note(format!("menu click {x},{y} -> {x2},{y2} on {:?}", m.page));
                m.press(x, y).or_else(|| {
                    m.motion(x2, y2);
                    m.release(x2, y2)
                })
            }
            12 | 13 => {
                m.motion(x, y);
                None
            }
            14..=16 => {
                let keys: Vec<u32> = [0x08..=0x09, 0x0D..=0x0D, 0x1B..=0x1B, 0x20..=0x28, 0x2E..=0x2E, 0x41..=0x41, 0x59..=0x59].into_iter().flatten().collect();
                let k = keys[rng.below(keys.len())];
                note(format!("menu key {k:#x} on {:?}", m.page));
                m.key(k)
            }
            17 | 18 => {
                let c = if rng.chance(80) { u32::from(b'a') + rng.below(26) as u32 } else { rng.below(0x120) as u32 };
                m.char(c);
                None
            }
            _ => {
                m.take_wav();
                m.narration_done();
                None
            }
        };
        pages.insert(format!("{:?}", m.page));
        m.render(&mut f, art);
        BEAT.fetch_add(1, Ordering::Relaxed);
        if let Some(l) = launch {
            note(format!("menu launch {l:?}"));
            if !matches!(l, Launch::Quit) && rng.chance(if matches!(l, Launch::NewCity { .. }) { 30 } else { 60 }) {
                started += 1;
                // a damaged or foreign file is a clean error; a panic is not
                match crate::mainmenu::start(g, l, Some(rng.next() as u32), None) {
                    Ok(Some(mut s)) => {
                        s.open_organiser();
                        s.hit_the_streets();
                        for _ in 0..50 {
                            s.tick();
                        }
                    }
                    Ok(None) => {}
                    Err(e) => panic!("START: the menu's launch failed: {e}"),
                }
            }
            m = Menu::new(g);
        }
    }
    format!("{events} events, {} pages, {started} launches", pages.len())
}

#[test]
#[ignore = "long headless front-end stress run; needs the game install (see the module notes)"]
fn stress_menu() {
    let list = seeds();
    if list.len() > 1 {
        let failures: Vec<String> =
            list.iter().filter_map(|s| in_own_process("stress_menu", &format!("menu seed {s}"), &[("STRESS_SEEDS", s.to_string())])).collect();
        assert!(failures.is_empty(), "{} failing run(s):\n{}", failures.len(), failures.join("\n"));
        return;
    }
    let g = setup();
    let events: usize = std::env::var("STRESS_UI").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let mut failures = Vec::new();
    for seed in list {
        failures.extend(guarded(&format!("menu seed {seed}"), &g, move |g, art, _| menu(g, art, seed, events)));
    }
    finish();
    assert!(failures.is_empty(), "{} failing run(s):\n{}", failures.len(), failures.join("\n"));
}

/// A game never starts among another one's saves: the Options page's Load button would be there in one run and not in the
/// next, and the random player would go another way.
#[test]
fn each_game_gets_an_empty_folder() {
    let a = new_folder();
    std::fs::write(a.join("stress.01"), b"x").unwrap();
    let b = new_folder();
    assert_ne!(a, b);
    assert_eq!(std::fs::read_dir(&b).unwrap().count(), 0);
    for p in [a, b] {
        std::fs::remove_dir_all(p).unwrap();
    }
}

#[test]
fn organiser_keys_leave_the_street_clock_alone() {
    let Some(g) = formats::test_game_dir() else { return };
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_city(&g, &Setup::default(), &Leader::default(), 1).unwrap();
    s.open_organiser();
    let mut ui = new_ui(&g, &art);
    let mut organiser = organiser::Organiser::open();
    organiser.page = organiser::Page::Accountant;
    ui.organiser = Some(organiser);
    let mut run = Run {
        g: &g, art: &art, s, ui, f: Frame::new(SCREEN.0, SCREEN.1), marks: Vec::new(), rng: Rng(1),
        mouse: (0, 0), dir: PathBuf::new(), saves: 0, actions: 0, survive: false, tally: Tally::default(),
    };
    let time = run.s.tick.clock.time;
    run.dispatch_key(0x45, false); // E
    assert_eq!(run.s.tick.clock.time, time);
    run.dispatch_key(0x50, false); // P
    assert!(!run.ui.paused);
    run.ui.organiser = None;
    run.dispatch_key(0x45, false);
    assert_ne!(run.s.tick.clock.time, time);
}

/// Everything [`protect`] is for at once: without it the weekly turn ends the game, with it the game goes on.
#[test]
fn survival_mode_keeps_the_player_in_the_game() {
    let Some(g) = formats::test_game_dir() else { return };
    crate::names::init(&g);
    let play = |survive: bool| {
        let mut s = Session::new_city(&g, &Setup::default(), &Leader::default(), 1).expect("a new city");
        s.world.game.settings.g_25a8[0] = 0;
        let player = s.player();
        let boss = s.world.gangs[player].boss;
        s.world.obj_mut(boss).data.actor_mut().unwrap().bits_24b = 2;
        *sim::court_week::hood_flags_mut(&mut s.world.obj_mut(boss).data).unwrap() |= ARRESTED;
        sim::week::gang_data_mut(&mut s.world, player).cash = 0;
        let (x, y) = headquarters(&s.world, player);
        assert!(sim::buildings::shut_down(&mut s.world, x, y));
        let mut tally = Tally::default();
        if survive {
            protect(&mut s.world, player, &mut tally);
        }
        s.end_week();
        (s.game_over.map(|o| o.code), tally.rescues)
    };
    assert_eq!(play(false), (Some(8), [0; 5]));
    assert_eq!(play(true), (None, [1, 1, 1, 1, 0]));
}
