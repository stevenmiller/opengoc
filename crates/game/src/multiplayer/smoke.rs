// SPDX-License-Identifier: GPL-3.0-or-later
//! Two-player smoke test: a host and a client, each a whole game window state (session, window state, organiser,
//! street view) on its own thread, joined over TCP on 127.0.0.1. Each thread has its own copy of the per-thread
//! multiplayer state (`game::NET`, `window::STATE`, the command capture), as two game processes would.
//!
//! Each frame runs as the window loop does: `window::frame_start`, the scripted input, the organiser's update,
//! `window::frame_end`. The input goes through the real organiser buttons (found by name in the drawn frame, then
//! clicked), the street orders' `give`, the pause and speed keys' changes, the streets button and the week-end OK.
//! Both games' digests are compared at the end of every week.
//!
//! Needs a game install (the art, for the organiser's buttons); skips without one.
use super::transport::{endpoint, show, Arrival, Dial, Gate, Rejoin, Request};
use super::transport::Compatibility;
use super::{netem, secure};
use super::{game, peer::Peer, store, window, Driver, Phase, Session};
use crate::gfx::{Art, Frame};
use crate::Ui;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// What one week's end looked like on one machine.
#[derive(Debug, Clone, PartialEq)]
struct WeekEnd {
    week: u32,
    prefix: u32,
    windows: usize,
    digest: String,
}

/// What a thread reports when it is done.
#[derive(Debug, Default)]
struct Report {
    weeks: Vec<WeekEnd>,
    /// Organiser presses that found their button, by name.
    pressed: Vec<String>,
    /// Street orders given on the view.
    street: u32,
    pauses: u32,
    speeds: u32,
    recoveries: u32,
    handed: bool,
    saved: bool,
    notices: Vec<String>,
}

pub(super) struct Frontend {
    pub art: Art,
    pub s: Session,
    pub ui: Ui,
    pub f: Frame,
    pub marks: Vec<crate::plan::Marker>,
}

impl Frontend {
    /// The window's first frame of a started game (main.rs: the view, `window::begin`).
    pub fn start(g: &formats::GameDir, art: Art) -> Result<Self, String> {
        // main.rs sets these up before the first frame
        crate::org_art::init(g);
        crate::portrait::init(g);
        crate::names::init(g);
        crate::tagged::init(g);
        crate::rooftop::init(g);
        let s = game::view()?;
        let mut ui = crate::shell_tests::ui(g, &art, &s, 1);
        let marks = crate::plan::markers(&s.world);
        // main.rs: every game starts in the organiser, with its diplomacy box
        let mut o = crate::organiser::Organiser::open();
        o.diplomacy_box(&s);
        ui.organiser = Some(o);
        window::begin();
        Ok(Self { art, s, ui, f: Frame::new(800, 600), marks })
    }

    /// One frame of the window loop with `input` as the frame's input.
    pub fn frame(&mut self, input: impl FnOnce(&mut Self)) {
        self.run_frame(true, input);
    }

    // Like an idle window: do not take two copies of the input guard's digest when there is no input.
    fn idle(&mut self) {
        self.run_frame(false, |_| {});
    }

    fn run_frame(&mut self, has_input: bool, input: impl FnOnce(&mut Self)) {
        if window::frame_start(&mut self.s, &mut self.ui, has_input) {
            self.marks = crate::plan::markers(&self.s.world);
        }
        crate::crt::enter(&mut self.s.world);
        input(self);
        if crate::org_frame(&mut self.s, &mut self.ui) {
            self.marks = crate::plan::markers(&self.s.world);
        }
        // main.rs: with the organiser closed some other way than the streets button, the week processing runs
        if self.ui.organiser.is_none() && self.ui.picking.is_none() && self.s.week_box.is_none() {
            crate::open_week_proc(&self.s, &mut self.ui);
        }
        crate::crt::leave(&mut self.s.world);
        if window::frame_end(&mut self.s, &mut self.ui) {
            self.marks = crate::plan::markers(&self.s.world);
        }
    }

    pub fn render(&mut self) {
        crate::render_live(&mut self.f, &self.art, &mut self.s, &mut self.ui, &self.marks);
    }

    pub fn buttons(&mut self) -> Vec<String> {
        self.render();
        self.ui.organiser.as_ref().map(|o| o.button_list()).unwrap_or_default()
    }

    /// A left click on the centre of the organiser's first button whose name contains `name` (playscript `press`).
    pub fn press(&mut self, name: &str) -> bool {
        let hit = self.buttons().into_iter().find(|b| b.contains(name));
        self.click_button(hit)
    }

    /// The last button whose name ends with `name` (the top box's buttons are drawn last).
    pub fn press_last(&mut self, name: &str) -> bool {
        let hit = self.buttons().into_iter().filter(|b| b.ends_with(name)).last();
        self.click_button(hit)
    }

    fn click_button(&mut self, hit: Option<String>) -> bool {
        let Some((x, y)) = hit.and_then(|b| b.split(' ').next().and_then(crate::pair)).map(crate::uiscale::to_physical) else {
            return false;
        };
        crate::street_balloons::advance(self.ui.orders.dbl.time + 1);
        self.ui.left_held = true;
        crate::click(&mut self.s, &mut self.ui, &self.art, &self.marks, x, y);
        self.ui.left_held = false;
        crate::release(&mut self.s, &mut self.ui, &self.art, x, y);
        true
    }

    /// A left-button drag in frame pixels as the window loop gives it: the press, the held mouse in small steps with
    /// a frame drawn before each (the organiser takes the held mouse in UI points), the release. Returns the
    /// organiser's drag item seen on the way.
    pub fn drag(&mut self, a: (i32, i32), b: (i32, i32)) -> Option<u8> {
        crate::street_balloons::advance(self.ui.orders.dbl.time + 1);
        self.render();
        self.ui.left_held = true;
        crate::click(&mut self.s, &mut self.ui, &self.art, &self.marks, a.0, a.1);
        let mut item = None;
        for i in 1..=32 {
            let p = (a.0 + (b.0 - a.0) * i / 32, a.1 + (b.1 - a.1) * i / 32);
            self.render();
            if let Some(o) = &mut self.ui.organiser {
                let (mx, my) = crate::uiscale::to_logical(p);
                o.held(mx, my);
                o.wins_held(&self.art, mx, my);
                item = item.or(o.dragging().map(|d| d.0));
            }
        }
        self.ui.left_held = false;
        crate::release(&mut self.s, &mut self.ui, &self.art, b.0, b.1);
        item
    }

    /// The Lieutenants page's pool card dragged onto the shown lieutenant's card (`Org_give_pool_hood` 0x67ED30's
    /// drop, organiser/ltdrag.rs): the Pool item first, then the drag. The hood and the lieutenant when it was made.
    pub fn drag_pool_hood(&mut self) -> Option<(u32, u32)> {
        self.page(crate::organiser::Page::Lieutenants);
        if !self.buttons().iter().any(|b| b.ends_with(" Mode(0)")) || !self.press_last(" Mode(0)") {
            return None;
        }
        self.render();
        let o = self.ui.organiser.as_ref()?;
        let (from, hood) = o.drag_source(1)?;
        let ((lx, ly), lt) = o.drag_source(2)?;
        // the card's middle below the portrait: the left page, not a tab
        let item = self.drag(from, (lx + 60, ly + 60));
        // back to the lieutenant's squad (a second press on the pressed Pool item)
        self.press_last(" Mode(0)");
        (item == Some(1)).then_some((hood.0, lt.0))
    }

    /// An order through the job card: the Orders tab of the shown lieutenant, a category, a verb, the map pick of the
    /// tile nearest him (playscript `pick near`), Give. The lieutenant when Give was pressed.
    pub fn order_by_map_pick(&mut self, cat: u8, verb: u8) -> Option<u32> {
        self.page(crate::organiser::Page::Lieutenants);
        self.render();
        let lt = self.ui.organiser.as_ref()?.shown_lieutenant(&self.s)?;
        for b in ["Rep(Orders)".to_string(), format!("Rep(Cat({cat}))"), format!("Rep(Verb({verb}))")] {
            if !self.press(&b) {
                return None;
            }
        }
        self.render();
        let n = self.ui.organiser.as_ref()?.card_pick_near(&self.s)?;
        let (a, b) = self.ui.organiser.as_mut()?.card_pick_points(n)?;
        self.render();
        crate::street_balloons::advance(self.ui.orders.dbl.time + 1);
        self.ui.left_held = true;
        crate::click(&mut self.s, &mut self.ui, &self.art, &self.marks, a.0, a.1);
        if let Some(o) = &mut self.ui.organiser {
            o.held(b.0, b.1);
            o.wins_held(&self.art, b.0, b.1);
        }
        self.ui.left_held = false;
        crate::release(&mut self.s, &mut self.ui, &self.art, b.0, b.1);
        self.press("Ord(Give)").then_some(lt.0)
    }

    pub fn page(&mut self, p: crate::organiser::Page) {
        if let Some(o) = &mut self.ui.organiser {
            o.page = p;
        }
    }
}

fn driver<R>(f: impl FnOnce(&Driver) -> R) -> Option<R> {
    game::with(|n| n.driver().map(f)).flatten()
}

/// The game's sections after the schedule. (The schedule holds the ready marks, which each side reads at a
/// slightly different moment of the results phase; the peers compare it themselves at every boundary.)
fn hex(d: &canonical::Sections) -> String {
    d.iter().skip(1).flat_map(|s| s.iter()).map(|b| format!("{b:02x}")).collect()
}

/// The organiser steps of one planning phase, in order. Each step is a list of presses on the organiser's buttons
/// (by name), page changes (`Page(...)`) and the two changes made by mouse gestures (`ui:pool`: a pool card dragged
/// onto the lieutenant's card; `ui:order`: an order through the job card and its map pick). A press whose button is
/// not there is skipped.
fn planning_steps(seat: u8, week: u32) -> Vec<Vec<&'static str>> {
    let mut v: Vec<Vec<&'static str>> = vec![
        // pay: the first lieutenant card's pay up one (week by week up and down)
        vec!["Page(Lieutenants)", "LtPay", if week % 2 == 0 { "PayStep(1)" } else { "PayStep(-1)" }, "LtPay"],
        // move a pool hood to a lieutenant (the portrait drag); a lieutenant's order (the job card's map pick)
        vec!["ui:pool"],
        vec!["ui:order"],
        // diplomacy: an offer to the gang after ours
        vec!["Page(Gangs)", if seat == 0 { "GangTab(1)" } else { "GangTab(2)" }, if seat == 0 { "Offer(1, 1)" } else { "Offer(2, 1)" }],
    ];
    // hire: every recruit candidate there is
    if week % 2 == 1 {
        v.push(vec!["Page(Recruit)", "Act(HireAll)"]);
    }
    v.push(vec!["Page(Lieutenants)"]);
    v
}

/// One seat's whole run. `case`: `normal`; `drift` (the client's game changes one field in week 1, then recovery);
/// `reconnect` (the client's link breaks in week 1, then R); `exit` (the client leaves in week 1, the host presses C);
/// `resume1` (both stop at the start of week 2) and `resume2` (the host resumes its checkpoint, the client joins).
#[allow(clippy::too_many_arguments)]
/// The host makes an invitation and sends it to the client thread, which joins with it (the encrypted channel).
/// With `SMOKE_NETEM` set (`"150,50"`: delay and jitter in ms) both go through a delaying proxy.
fn play(seat: u8, case: &'static str, g: formats::GameDir, weeks: u32, addr: mpsc::Sender<String>, host: mpsc::Receiver<String>, store_dir: std::path::PathBuf, out: mpsc::Sender<WeekEnd>, at_save: Arc<AtomicU8>) -> Result<Report, String> {
    let art = Art::load(&g).map_err(|e| format!("art: {e}"))?;
    let city = Session::shared_city(&g)?;
    let compat = Compatibility::new(&city)?;
    let mut _proxy = None;
    let (link, rejoin) = if seat == 0 {
        let mut gate = Gate::bind("127.0.0.1:0".parse().unwrap())?;
        let local = gate.local()?;
        let mut public = local;
        if let Some(p) = netem::Proxy::from_env("SMOKE_NETEM") {
            p.target(local);
            public = p.addr;
            _proxy = Some(p);
        }
        addr.send(gate.invite(secure::INVITE_LIFE)?.text(&show(public))).map_err(|e| e.to_string())?;
        let until = Instant::now() + Duration::from_secs(60);
        let c = loop {
            match gate.poll(|_, _| false) {
                Some(Arrival::Join(c)) => break c,
                _ if Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
                _ => return Err(format!("no player joined: {:?}", gate.note)),
            }
        };
        (c, Rejoin::host(gate))
    } else {
        let text = host.recv_timeout(Duration::from_secs(60)).map_err(|e| e.to_string())?;
        let t = secure::ticket(&text)?;
        let at = endpoint(t.address.as_deref().ok_or("no address")?)?;
        let mut d = Dial::join(at, &t, usize::MAX);
        let until = Instant::now() + Duration::from_secs(60);
        let (c, key) = loop {
            match d.poll() {
                Some(r) => break r?,
                None if Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
                None => return Err("join deadline".into()),
            }
        };
        (c, Rejoin::client(at, key))
    };
    let source = g.clone();
    let mut p = Peer::new(link, city, compat)?.with_city_source(Box::new(move || Session::shared_city(&source))).with_store(store_dir.clone());
    if case == "resume2" && seat == 0 {
        let saved = store::list(&store_dir);
        let newest = saved.first().ok_or("No saved multiplayer game")?;
        p.resume(store::load(&newest.path)?)?;
    }
    // the lobby: both ready, the host starts (a resumed game starts by itself); the menu hands the game to the
    // window once it is not resuming or recovering (mainmenu/lan.rs `started`)
    let deadline = Instant::now() + Duration::from_secs(120);
    while p.driver.is_none() || p.resuming() || p.recovering() {
        if Instant::now() > deadline {
            return Err("lobby deadline".into());
        }
        p.pump(0)?;
        if p.connected && !p.pending && p.driver.is_none() && case != "resume2" {
            if !p.prepared[usize::from(seat)] {
                p.input(Request::LobbyReady(p.revision))?;
            } else if seat == 0 && p.prepared == [true; 2] {
                p.start()?;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    game::stash(p);
    game::with(|n| n.rejoin = Some(rejoin));
    let mut fe = Frontend::start(&g, art)?;
    let mut r = Report::default();
    let mut week_seen = u32::MAX;
    let mut steps: Vec<Vec<&'static str>> = Vec::new();
    let mut live_step = 0u32;
    let mut reported = driver(|d| d.weeks).unwrap_or(0);
    let mut broke = false;
    let mut away_since: Option<Instant> = None;
    let mut dialed = Instant::now();
    let limit = std::env::var("SMOKE_DEADLINE").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let deadline = Instant::now() + Duration::from_secs(limit);
    loop {
        if Instant::now() > deadline {
            let state = driver(|d| {
                let c = &d.s.tick.clock;
                (d.weeks, d.phase, d.week_tick, d.ready, d.seats, d.s.week_box.is_some(), d.s.game_over.is_some(), c.time.wrapping_sub(c.week_start), c.end_of_week, c.speed, d.paused)
            });
            let view = (fe.ui.organiser.is_some(), fe.s.week_box.is_some(), game::with(|n| (n.peer.pending, n.peer.connected, n.peer.away.is_some())));
            return Err(format!("deadline: {state:?} view {view:?}: {:?}", r.notices));
        }
        if let Some(e) = game::with(|n| n.stopped.clone()).flatten() {
            return Err(format!("stopped: {e}; {:?}", r.notices));
        }
        if let Some(t) = window::status() {
            if r.notices.last() != Some(&t) {
                r.notices.push(t);
            }
        }
        // Stop together for the resume test. If the first seat closed immediately, the other could already be
        // in week 2 but see a lost connection before checking its stop condition, then wait forever for a rejoin.
        // Keep serving frames until both seats have seen planning, even if the peer is now marked away.
        if case == "resume1" && driver(|d| (d.weeks, d.phase)) == Some((1, Phase::Planning)) {
            at_save.fetch_or(1 << seat, Ordering::Relaxed);
            if at_save.load(Ordering::Relaxed) == 3 {
                if seat == 0 {
                    r.saved = game::with(|n| n.peer.saved.is_some()).unwrap_or(false);
                }
                window::end();
                return Ok(r);
            }
            fe.idle();
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        // a lost player: the client presses R now and then, the host waits (or presses C in the exit case)
        if game::with(|n| n.peer.away.is_some()).unwrap_or(false) {
            if seat == 1 && dialed.elapsed() > Duration::from_millis(400) {
                dialed = Instant::now();
                fe.frame(|fe| {
                    window::key(&mut fe.ui, 0x52);
                });
            } else if seat == 0 && case == "exit" && away_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(2) {
                fe.frame(|fe| {
                    window::key(&mut fe.ui, 0x43);
                });
                r.handed = true;
            } else {
                fe.idle();
            }
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let Some((phase, weeks_done, tick, ready, paused)) = driver(|d| (d.phase, d.weeks, d.week_tick, d.ready[usize::from(seat)], d.paused)) else {
            return Err("no driver".into());
        };
        r.recoveries = game::with(|n| n.peer.recoveries).unwrap_or(0);
        if weeks_done != week_seen {
            week_seen = weeks_done;
            steps = planning_steps(seat, weeks_done);
            steps.reverse();
            live_step = 0;
        }
        match phase {
            Phase::Planning if !ready && fe.ui.organiser.is_some() => {
                // a box the organiser opened by itself (diplomacy news): its first button
                fe.frame(|fe| {
                    fe.press("BoxBtn(");
                });
                if let Some(step) = steps.pop() {
                    // a gesture's change, checked on the committed game a few frames later (the host commits it)
                    #[allow(clippy::type_complexity)]
                    let mut gesture: Option<(&'static str, Box<dyn Fn(&sim::world::World) -> bool>)> = None;
                    for b in step {
                        fe.frame(|fe| {
                            if let Some(p) = b.strip_prefix("Page(") {
                                fe.page(crate::organiser::Page::from_name(&p.trim_end_matches(')').to_lowercase()));
                            } else if b == "ui:pool" {
                                if let Some((hood, lt)) = fe.drag_pool_hood() {
                                    gesture = Some((b, Box::new(move |w: &sim::world::World| w.obj(sim::world::ObjId(lt)).child_list("hoods_a").contains(&sim::world::ObjId(hood)))));
                                }
                            } else if b == "ui:order" {
                                let before = |lt: u32| driver(|d| sim::order_issue::plan_lines(&d.s.world, sim::world::ObjId(lt)).len()).unwrap_or(0);
                                if let Some(lt) = fe.order_by_map_pick(1, 4) {
                                    let n = before(lt);
                                    gesture = Some((b, Box::new(move |w: &sim::world::World| sim::order_issue::plan_lines(w, sim::world::ObjId(lt)).len() > n)));
                                }
                            } else if fe.press(b) {
                                r.pressed.push(b.into());
                            }
                        });
                    }
                    if let Some((name, done)) = gesture {
                        let until = Instant::now() + Duration::from_secs(10);
                        while Instant::now() < until {
                            if driver(|d| done(&d.s.world)).unwrap_or(false) {
                                r.pressed.push(name.into());
                                break;
                            }
                            fe.idle();
                            std::thread::sleep(Duration::from_millis(2));
                        }
                    }
                } else {
                    // the host plans a little longer: the client waits a while in the organiser-closed window loop
                    // with its ready mark set (the week-2 organiser that did not open, mp-smoke.md)
                    if seat == 0 {
                        for _ in 0..60 {
                            fe.idle();
                            std::thread::sleep(Duration::from_millis(5));
                        }
                    }
                    fe.frame(|fe| {
                        let week = format!("HitStreets w{weeks_done}");
                        if fe.press("HitStreets") && !r.pressed.contains(&week) {
                            r.pressed.push(week);
                        }
                    });
                    // a confirmation box: its first button (Yes)
                    for _ in 0..4 {
                        fe.frame(|fe| {
                            fe.press("BoxBtn(");
                        });
                    }
                }
            }
            Phase::Running => {
                let me = usize::from(seat);
                let solo = game::with(|n| n.peer.solo()).unwrap_or(false);
                if seat == 1 && weeks_done == 0 && tick > 300 && !broke {
                    match case {
                        "drift" => {
                            game::with(|n| n.peer.driver.as_mut().unwrap().s.tick.clock.tick_counter ^= 1);
                            broke = true;
                        }
                        "reconnect" => {
                            game::with(|n| n.peer.drop_link());
                            broke = true;
                            continue;
                        }
                        "exit" => {
                            window::end();
                            return Ok(r);
                        }
                        _ => {}
                    }
                }
                // After the street order only the client still has input (pause, resume).
                if (seat == 0 && live_step == 2) || live_step == 5 {
                    fe.idle();
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                fe.frame(|fe| match live_step {
                    // the players take turns with the speed (the host alone after a handover)
                    0 if tick > 20 && (seat == u8::from(weeks_done % 2 == 1) || solo) => {
                        fe.s.set_speed(10);
                        r.speeds += 1;
                        live_step = 1;
                    }
                    0 if tick > 20 => live_step = 1,
                    1 if tick >= 60 => {
                        if let Some(super::commands::Live::Street { mode, sel, place, .. }) = driver(|d| super::headless::street(d, seat)).flatten() {
                            let mut people: Vec<sim::world::ObjId> = sel.iter().map(|&i| sim::world::ObjId(i)).collect();
                            let pos = place.map(|(xy, sub)| formats::save::objects::Pos { x: xy[0], y: xy[1], f_4: sub[0], f_5: sub[1] });
                            let m = crate::street_orders::Mode::from_index(mode).unwrap();
                            crate::street_orders::give(&mut fe.s.world, &mut fe.s.tick, &mut people, m, None, pos);
                            r.street += 1;
                        }
                        live_step = 2;
                    }
                    2 if tick >= 400 && seat == 1 => {
                        fe.ui.paused = !fe.ui.paused;
                        live_step = 3;
                    }
                    3 if paused[me] => live_step = 4,
                    4 => {
                        fe.ui.paused = !fe.ui.paused;
                        r.pauses += 1;
                        live_step = 5;
                    }
                    _ => {}
                });
            }
            Phase::Results | Phase::Over => {
                if weeks_done > reported || phase == Phase::Over {
                    if weeks_done > reported {
                        let w = driver(|d| WeekEnd { week: d.weeks, prefix: d.prefix(), windows: d.played.len(), digest: hex(&d.digest()) }).unwrap();
                        reported = weeks_done;
                        eprintln!("seat {seat} {case}: week {} done, {} organiser commands, {} windows", w.week, w.prefix, w.windows);
                        out.send(w.clone()).map_err(|e| e.to_string())?;
                        r.weeks.push(w);
                    }
                    if weeks_done >= weeks || phase == Phase::Over {
                        // stay a moment: the other side may still be finishing its comparison
                        let until = Instant::now() + Duration::from_secs(3);
                        while Instant::now() < until {
                            fe.idle();
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        window::end();
                        return Ok(r);
                    }
                }
                if !ready {
                    fe.frame(|fe| crate::close_box(&mut fe.s, &mut fe.ui));
                } else {
                    fe.idle();
                }
            }
            _ => fe.idle(),
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Runs both seats of `case` for `weeks` weeks in `root` (each seat keeps its files in its own folder there).
fn pair_run(case: &'static str, weeks: u32, root: &std::path::Path) -> Option<(Result<Report, String>, Result<Report, String>, Vec<WeekEnd>, Vec<WeekEnd>)> {
    let g = formats::test_game_dir()?;
    let (atx, arx) = mpsc::channel();
    let (_keep, none) = mpsc::channel();
    let (otx, orx) = mpsc::channel();
    let (otx1, orx1) = mpsc::channel();
    let big = |f: Box<dyn FnOnce() -> Result<Report, String> + Send>| std::thread::Builder::new().stack_size(64 << 20).spawn(f).unwrap();
    let (g0, g1, r0, r1) = (g.clone(), g, root.join("host"), root.join("client"));
    let atx0 = atx.clone();
    let at_save = Arc::new(AtomicU8::new(0));
    let host_at_save = at_save.clone();
    let host = big(Box::new(move || play(0, case, g0, weeks, atx0, none, r0, otx, host_at_save)));
    let client = big(Box::new(move || play(1, case, g1, weeks, atx, arx, r1, otx1, at_save)));
    let b = client.join().unwrap();
    let a = host.join().unwrap();
    Some((a, b, orx.try_iter().collect(), orx1.try_iter().collect()))
}

fn root(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("mp-smoke-{label}-{}", std::process::id()))
}

/// Both seats finished and both games were equal at every week's end.
fn both(case: &'static str, weeks: u32) -> Option<(Report, Report)> {
    let Some(_) = formats::test_game_dir() else {
        eprintln!("skip: needs a game install");
        return None;
    };
    let dir = root(&format!("{case}-{weeks}"));
    let (a, b, ha, hb) = pair_run(case, weeks, &dir)?;
    let _ = std::fs::remove_dir_all(&dir);
    if a.is_err() || b.is_err() {
        panic!("{case}: host {:?}, client {:?}", a.err(), b.err());
    }
    let (a, b) = (a.unwrap(), b.unwrap());
    eprintln!("{case} host {a:?}\n{case} client {b:?}");
    assert_eq!(ha, hb, "{case}: both games equal at the end of every week");
    // each player planned every week and left the organiser by its streets button (a ready mark carried over from
    // the week before skipped the client's whole planning of week 2, organiser and all)
    for (seat, r) in [("host", &a), ("client", &b)] {
        let streets = r.pressed.iter().filter(|p| p.starts_with("HitStreets w")).count();
        assert_eq!(streets, r.weeks.len(), "{case} {seat}: the streets button pressed every week: {:?}", r.pressed);
    }
    Some((a, b))
}

#[test]
#[ignore = "dumps the organiser's buttons (development aid)"]
fn dump_buttons() {
    let Some(g) = formats::test_game_dir() else { return };
    let art = Art::load(&g).unwrap();
    let s = Session::shared_city(&g).unwrap();
    let ui = crate::shell_tests::ui(&g, &art, &s, 1);
    let mut fe = Frontend { art, s, ui, f: Frame::new(800, 600), marks: vec![] };
    fe.ui.organiser = Some(crate::organiser::Organiser::open());
    let script = std::env::var("SMOKE_DUMP").unwrap_or_default();
    for step in script.split(';').filter(|s| !s.is_empty()) {
        if let Some(p) = step.strip_prefix("page:") {
            fe.page(crate::organiser::Page::from_name(p));
        } else if let Some(n) = step.strip_prefix("last:") {
            eprintln!("press_last {n}: {}", fe.press_last(n));
        } else {
            eprintln!("press {step}: {}", fe.press(step));
        }
        let _ = crate::org_frame(&mut fe.s, &mut fe.ui);
        let b: Vec<String> = fe.buttons().into_iter().filter(|b| !b.contains("Page(") && !b.contains("Person(")).map(|b| b.split(' ').nth(2).unwrap_or("").to_string()).collect();
        eprintln!("== {step}: {b:?}");
    }
}

/// Six weeks through the real organiser and street paths, both games equal at every week's end.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_play_six_weeks() {
    let Some((a, b)) = both("normal", 6) else { return };
    assert_eq!(a.weeks.len(), 6);
    assert!(a.street > 0 && b.street > 0, "street orders from both");
    assert!(b.pauses > 0, "a pause from the client");
    assert!(a.speeds > 0 && b.speeds > 0, "speed changes from both");
    for name in ["PayStep(1)", "PayStep(-1)", "Offer(", "ui:pool", "ui:order"] {
        assert!(a.pressed.iter().chain(&b.pressed).any(|p| p.contains(name)), "{name} pressed: {:?} {:?}", a.pressed, b.pressed);
    }
}

/// One week: both players move a pool hood to a lieutenant by dragging its card and give an order through the job
/// card's map pick; both changes reach the committed game, and both games are equal at the week's end.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_drag_a_hood_and_pick_an_order_on_the_map() {
    let Some((a, b)) = both("normal", 1) else { return };
    for r in [&a, &b] {
        for name in ["ui:pool", "ui:order"] {
            assert!(r.pressed.iter().any(|p| p == name), "{name}: {:?}", r.pressed);
        }
    }
}

/// A difference forced into the client's game in week 1 is repaired from the host's, and play goes on.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_recover_from_a_forced_difference() {
    let Some((a, b)) = both("drift", 2) else { return };
    assert_eq!(a.weeks.len(), 2);
    assert!(a.recoveries + b.recoveries >= 1, "a recovery ran");
}

/// The client's connection breaks in week 1; R brings it back and both play on equal.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_reconnect_with_r() {
    let Some((a, b)) = both("reconnect", 2) else { return };
    assert_eq!((a.weeks.len(), b.weeks.len()), (2, 2));
    assert!(b.notices.iter().any(|n| n.contains("R: reconnect")), "{:?}", b.notices);
}

/// The client leaves in week 1; the host presses C and plays on with the computer running that gang.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_host_hands_the_gang_to_the_computer() {
    let Some(_) = formats::test_game_dir() else { return };
    let dir = root("exit");
    let (a, b, ha, _) = pair_run("exit", 2, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (a, _b) = (a.unwrap_or_else(|e| panic!("exit host: {e}")), b.unwrap_or_else(|e| panic!("exit client: {e}")));
    eprintln!("exit host {a:?}");
    assert!(a.handed, "the host pressed C");
    assert_eq!(ha.len(), 2, "the host finished both weeks alone");
    assert!(a.notices.iter().any(|n| n.contains("C: the computer plays")), "{:?}", a.notices);
}

/// Both stop at the start of week 2; the host resumes its checkpoint, the client joins again, both play on.
#[test]
#[ignore = "long two-window run (minutes): run with --ignored multiplayer::smoke"]
fn two_windows_resume_a_saved_game() {
    let Some(_) = formats::test_game_dir() else { return };
    let dir = root("resume");
    let (a, b, ..) = pair_run("resume1", 3, &dir).unwrap();
    let a = a.unwrap_or_else(|e| panic!("resume1 host: {e}"));
    b.unwrap_or_else(|e| panic!("resume1 client: {e}"));
    assert!(a.saved, "a checkpoint was written");
    let (a, b, ha, hb) = pair_run("resume2", 3, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (a, b) = (a.unwrap_or_else(|e| panic!("resume2 host: {e}")), b.unwrap_or_else(|e| panic!("resume2 client: {e}")));
    eprintln!("resume host {a:?}\nresume client {b:?}");
    assert_eq!(ha, hb);
    assert_eq!(ha.first().map(|w| w.week), Some(2), "the resumed game went on from week 2");
}
