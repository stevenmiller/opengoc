// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared game in the ordinary game window (main.rs calls in here only while [`active`]).
//!
//! Each frame: [`frame_start`] sends what the last frames asked for, runs the peer (its ticks go to the committed
//! session inside the driver), brings the window's view up to date and starts capturing the frame's input;
//! [`frame_end`] turns what the input asked for into commands. The view is a copy: a change the frame made to it
//! without a command (an action that is not a multiplayer command yet) is taken back, with a notice.
use super::commands::{self, Live, Org};
use super::game as net;
use super::transport::Request;
use super::{Phase, Seat, MAX_EDITS};
use crate::session::Session;
use crate::Ui;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The view follows the running clock at most this often: a whole copy of the game costs some milliseconds.
const REFRESH: Duration = Duration::from_millis(60);
/// One tick per this long below full speed, as the single-player window loop.
const TICK: Duration = Duration::from_millis(30);
/// Time spent on ticks per frame at full speed.
const BURST: Duration = Duration::from_millis(100);
/// How long a notice stays on the banner.
const NOTICE: Duration = Duration::from_secs(5);

#[derive(Default)]
struct State {
    /// Organiser changes waiting for the host's answer to the last request.
    org: Vec<Org>,
    /// Street, clock and in-week changes waiting for room in the live queue.
    live: VecDeque<Live>,
    /// The week whose organiser this window has opened.
    opened: Option<u32>,
    /// The streets button was pressed before the planning phase began.
    wants_ready: bool,
    shown: Option<Shown>,
    next_tick: Option<Instant>,
    refreshed: Option<Instant>,
    notice: Option<(String, Instant)>,
    /// The frame's state before its input: the view's digest (input frames), pause and speed.
    before: Option<[u8; 32]>,
    paused: bool,
    speed: u8,
    /// The standings already announced.
    told: [Option<Seat>; super::SEATS],
    /// The game is over and the connection has ended: nothing more to run.
    closed: bool,
}

/// What the view was last copied from.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shown {
    phase: Phase,
    prefix: u32,
    weeks: u32,
    week_tick: u64,
    windows: usize,
    rebuilt: u32,
    /// The game of this session (a Restart, New City or Load starts another).
    generation: u32,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// A multiplayer game runs in this window.
pub(crate) fn active() -> bool {
    net::active()
}

/// The window starts the shared game: its first view was made and its organiser opened.
pub(crate) fn begin() {
    commands::start();
    crate::street_orders::set_net_order(Some(commands::street_hook));
    with(|st| {
        *st = State::default();
        st.opened = Some(0);
    });
}

/// The game window closed or went back to the menu: the connection ends.
pub(crate) fn end() {
    crate::street_orders::set_net_order(None);
    let _ = commands::stop();
    with(|st| *st = State::default());
    net::leave();
}

fn notice(text: impl Into<String>) {
    let text = text.into();
    with(|st| st.notice = Some((text, Instant::now())));
}

/// The objects, gangs and city of a view, without the street selection marks (local presentation): what an
/// input may change only through a command.
fn guarded(s: &mut Session) -> [u8; 32] {
    use canonical::{Encode, Encoder, Section};
    let marked = crate::street_orders::take_marks(&mut s.world);
    let w = &s.world;
    let mut out = Encoder::new();
    out.section(Section::Objects, |o| {
        w.objects.encode(o);
        w.lists.encode(o);
        w.game_links.encode(o);
        w.tile_links.encode(o);
        w.removed.encode(o);
        w.tile_people.encode(o);
    });
    out.section(Section::Gangs, |o| {
        w.gangs.encode(o);
        w.values.encode(o);
    });
    out.section(Section::City, |o| w.game.encode(o));
    let d = out.finish();
    crate::street_orders::put_marks(&mut s.world, &marked);
    let mut h = [0u8; 32];
    for part in [d[Section::Objects as usize], d[Section::Gangs as usize], d[Section::City as usize]] {
        for (a, b) in h.iter_mut().zip(part) {
            *a ^= b;
        }
        h.rotate_left(7);
    }
    h
}

/// A fresh view of the committed session; the street selection carried over.
fn refresh(s: &mut Session, ui: &mut Ui) {
    let Some(v) = net::with(|n| n.driver().map(|d| net::present(&d.s))).flatten() else { return };
    *s = v;
    let me = s.player() as u8;
    ui.orders.sel.retain(|&id| !s.world.is_removed(id) && crate::street_orders::is_own_hood(&s.world, id, me));
    crate::street_orders::mark(&mut s.world, &ui.orders.sel);
    with(|st| st.refreshed = Some(Instant::now()));
}

/// Once a frame before the input. Returns whether the view was replaced (the window's map markers are made again).
pub(crate) fn frame_start(s: &mut Session, ui: &mut Ui, input: bool) -> bool {
    let _ = commands::stop();
    let stopped = net::with(|n| n.stopped.is_some()).unwrap_or(true);
    if !stopped && !with(|st| st.closed) {
        if let Err(e) = run(ui) {
            // (once the game is over, the other player leaving is no news)
            let over = net::with(|n| n.driver().is_some_and(|d| d.phase == Phase::Over)).unwrap_or(false);
            net::with(|n| n.stopped = Some(e.clone()).filter(|_| !over));
            with(|st| st.closed = over);
            eprintln!("multiplayer: {e}");
        }
    }
    let replaced = follow(s, ui);
    let (paused, phase) = net::with(|n| n.driver().map(|d| (d.paused.iter().any(|&p| p), d.phase))).flatten().unwrap_or((true, Phase::Over));
    ui.paused = paused || stopped;
    let guard = input && !stopped && matches!(phase, Phase::Planning | Phase::Running);
    let before = guard.then(|| guarded(s));
    with(|st| {
        st.before = before;
        st.paused = ui.paused;
        st.speed = s.tick.clock.speed;
    });
    commands::start();
    replaced
}

/// Sends the waiting changes, then runs the peer with the clock's ticks for this frame.
fn run(_ui: &mut Ui) -> Result<(), String> {
    let (mut org, mut live) = with(|st| (std::mem::take(&mut st.org), std::mem::take(&mut st.live)));
    let wants_ready = with(|st| st.wants_ready);
    let r = net::with(|n| -> Result<u64, String> {
        let p = &mut n.peer;
        if p.away.is_some() {
            bring_back(p, n.rejoin.as_mut())?;
        }
        if p.away.is_some() || p.recovering() {
            return Ok(0);
        }
        let Some(d) = p.driver.as_ref() else { return Ok(0) };
        let seat = d.local();
        let me = usize::from(seat);
        let (phase, ready, playing) = (d.phase, d.ready[me], d.playing(me));
        // a streets press is for this week's planning only: once this seat is ready, or the planning is over, it is
        // spent (it used to carry over and mark the player ready at the start of the next week, before the
        // organiser opened)
        if ready || !matches!(phase, Phase::Planning | Phase::Opening) {
            with(|st| st.wants_ready = false);
        }
        if !playing {
            org.clear();
            live.clear();
        }
        if phase == Phase::Planning && !ready && !p.pending {
            if !org.is_empty() {
                let edits: Vec<Org> = org.drain(..org.len().min(MAX_EDITS)).collect();
                let cmd = d.command(seat, edits);
                p.input(Request::Edit(cmd))?;
            } else if wants_ready {
                let last = d.last(seat);
                p.input(Request::Ready(last))?;
                with(|st| st.wants_ready = false);
            }
        } else if phase != Phase::Planning && phase != Phase::Opening {
            // a change drafted for a planning phase that is over
            org.clear();
        }
        while p.can_live() {
            let Some(l) = live.pop_front() else { break };
            p.live(l)?;
        }
        if phase != Phase::Running {
            live.clear();
        }
        // the clock's ticks for this frame
        let d = p.driver.as_ref().unwrap();
        let speed = d.s.tick.clock.speed;
        Ok(if phase == Phase::Running { u64::from(speed) } else { 0 })
    });
    with(|st| {
        org.append(&mut st.org);
        st.org = org;
        live.append(&mut st.live);
        st.live = live;
    });
    let speed = r.unwrap_or(Ok(0))?;
    let now = Instant::now();
    let budget = if speed == 0 {
        with(|st| st.next_tick = None);
        0
    } else if speed >= 10 {
        u64::MAX
    } else {
        with(|st| {
            let next = st.next_tick.get_or_insert(now);
            let mut n = 0;
            while *next <= now && n < 10 {
                *next += TICK;
                n += 1;
            }
            if *next < now {
                *next = now + TICK;
            }
            n
        })
    };
    let start = Instant::now();
    net::with(|n| -> Result<(), String> {
        if budget == u64::MAX {
            // full speed: ticks back to back for a while, a few at a time so the connection is read between
            loop {
                let before = n.driver().map_or(0, |d| d.week_tick);
                n.peer.pump(8)?;
                let after = n.driver().map_or(0, |d| d.week_tick);
                if after == before || start.elapsed() >= BURST {
                    return Ok(());
                }
            }
        }
        n.peer.pump(budget)
    })
    .unwrap_or(Ok(()))?;
    // what the host said about this player's own changes
    let said = net::with(|n| {
        let mut out: Vec<String> = Vec::new();
        if n.peer.answer.as_ref().is_some_and(|a| a.contains(&false)) {
            out.push(n.peer.notice.clone());
        }
        n.peer.answer = None;
        out.extend(n.peer.said.take());
        if let Some(d) = n.peer.driver.as_mut() {
            out.extend(d.notices.drain(..));
        }
        out
    })
    .unwrap_or_default();
    if let Some(last) = said.into_iter().last() {
        notice(last);
    }
    Ok(())
}

/// While a player is away: the host admits them back with their seat's token; the client finishes its dial.
fn bring_back(p: &mut super::peer::Peer, rejoin: Option<&mut super::transport::Rejoin>) -> Result<(), String> {
    let Some(r) = rejoin else { return Ok(()) };
    if p.local == 0 {
        if let Some(conn) = r.accept(|seat, secret| p.admits(seat, secret)) {
            p.rejoin(conn)?;
        }
    } else {
        match r.dialed() {
            Some(Ok(conn)) => p.reconnect(conn)?,
            Some(Err(e)) => notice(e),
            None => {}
        }
    }
    Ok(())
}

/// Brings the view up to date with the committed session and announces the phase changes.
fn follow(s: &mut Session, ui: &mut Ui) -> bool {
    let Some((now, seats, local, weeks)) = net::with(|n| {
        let (rebuilt, generation) = (n.peer.rebuilt, n.peer.generation);
        n.driver().map(|d| {
            let m = Shown { phase: d.phase, prefix: d.prefix(), weeks: d.weeks, week_tick: d.week_tick, windows: d.played.len(), rebuilt, generation };
            (m, d.seats, d.local(), d.weeks)
        })
    })
    .flatten() else {
        return false;
    };
    let (was, recent) = with(|st| (st.shown, st.refreshed.is_some_and(|t| t.elapsed() < REFRESH)));
    let moved = was != Some(now);
    let big = was.is_none_or(|w| w.phase != now.phase || w.prefix != now.prefix || w.weeks != now.weeks || w.rebuilt != now.rebuilt || w.generation != now.generation);
    if !moved || (!big && recent) {
        return false;
    }
    refresh(s, ui);
    with(|st| st.shown = Some(now));
    // another game replaced this one (Restart, New City, Load): the window starts afresh, as after a load in
    // single player, and the organiser opens on the new game's planning
    let renewed = was.is_some_and(|w| w.generation != now.generation);
    if renewed {
        ui.organiser = None;
        ui.week_proc = None;
        ui.log.week_clear();
        crate::new_world_ui(s, ui);
        with(|st| {
            st.org.clear();
            st.live.clear();
            st.opened = None;
            st.wants_ready = false;
            st.told = Default::default();
        });
    }
    let before = if renewed { None } else { was.map(|w| w.phase) };
    if before != Some(now.phase) {
        match now.phase {
            Phase::Planning => {
                let (opened, wants) = with(|st| (st.opened, st.wants_ready));
                if opened != Some(weeks) && !wants {
                    open_organiser(s, ui);
                    with(|st| st.opened = Some(weeks));
                }
            }
            Phase::Sealed | Phase::Running => {
                ui.organiser = None;
                ui.week_proc = None;
            }
            Phase::Results | Phase::Over | Phase::End => {
                if before == Some(Phase::Running) || before == Some(Phase::End) {
                    ui.log.week_clear();
                    ui.orders.clear(&mut s.world);
                    ui.orders.col.close();
                    ui.persons.close_all(&mut s.world);
                }
            }
            Phase::Opening => {}
        }
    }
    // a standing that changed: told once
    for (i, &seat) in seats.iter().enumerate() {
        let told = with(|st| std::mem::replace(&mut st.told[i], Some(seat)));
        if told == Some(seat) || seat == Seat::Playing {
            continue;
        }
        let mine = i == usize::from(local);
        if mine && matches!(seat, Seat::Lost(_)) && now.phase == Phase::Planning {
            // out during planning (Go straight): the seat no longer holds up the week
            with(|st| st.wants_ready = true);
        }
        notice(match (seat, mine) {
            (Seat::Won(_), true) => "Your gang has won the game.",
            (Seat::Won(_), false) => "The other gang has won the game.",
            (Seat::Lost(4), true) => "Your gang has gone straight. You can watch the city.",
            (Seat::Lost(4), false) => "The other gang has gone straight: the computer plays it from next week.",
            (Seat::Lost(_), true) => "Your gang is out of the game. You can watch the city.",
            (Seat::Lost(_), false) => "The other gang is out of the game: the computer plays it from next week.",
            (Seat::Away, _) => "The other player left: the computer now plays their gang.",
            (Seat::Playing, _) => continue,
        });
    }
    true
}

fn open_organiser(s: &mut Session, ui: &mut Ui) {
    if ui.organiser.is_some() {
        return;
    }
    ui.message.clear();
    ui.log.win = None;
    ui.help_win = None;
    ui.layer_switch = Some(true);
    let mut o = crate::organiser::Organiser::open();
    o.diplomacy_box(s);
    ui.organiser = Some(o);
    for b in &mut ui.buildings {
        b.refresh(s);
    }
}

/// Once a frame after the input and the organiser's update. Returns whether the view was replaced.
pub(crate) fn frame_end(s: &mut Session, ui: &mut Ui) -> bool {
    let got = commands::stop();
    let (before, paused0, speed0) = with(|st| (st.before.take(), st.paused, st.speed));
    let Some((phase, ready, playing, vote)) = net::with(|n| {
        n.driver().map(|d| {
            let me = usize::from(d.local());
            (d.phase, d.ready[me], d.playing(me), d.paused[me])
        })
    })
    .flatten() else {
        return false;
    };
    let stopped = net::with(|n| n.stopped.is_some()).unwrap_or(true);
    let mut live: Vec<Live> = Vec::new();
    let mut revert = false;
    // pause and speed: votes for the shared clock, the view keeps the committed one until they come back
    if ui.paused != paused0 {
        ui.paused = paused0;
        if phase == Phase::Running && playing {
            live.push(Live::Pause(!vote));
        }
    }
    let speed = s.tick.clock.speed;
    if speed != speed0 {
        revert = true;
        if phase == Phase::Running && playing {
            let v = *super::SPEEDS.iter().find(|&&v| v >= speed).unwrap_or(&10);
            live.push(Live::Speed(v));
        }
    }
    let mut refused = None;
    let mut org = Vec::new();
    for c in got {
        match (phase, c) {
            _ if stopped => refused = Some("The game has stopped."),
            _ if !playing => refused = Some("Your gang is out of the game."),
            (Phase::Planning, Live::Org(o)) if !ready => org.push(o),
            (Phase::Opening, Live::Org(o)) => org.push(o),
            (Phase::Running, c @ (Live::Org(_) | Live::Street { .. })) => live.push(c),
            (_, Live::Street { .. }) => refused = Some("Street orders are given while the clock runs."),
            (_, _) => refused = Some("Wait for the next planning phase."),
        }
    }
    if let Some(r) = refused {
        notice(r);
        revert = true;
    }
    let commands = !org.is_empty() || live.iter().any(|l| matches!(l, Live::Org(_) | Live::Street { .. }));
    with(|st| {
        st.org.extend(org);
        st.live.extend(live);
    });
    if let (Some(b), false, false) = (before, commands, revert) {
        if guarded(s) != b {
            notice(commands::NOT_IN_MP);
            revert = true;
        }
    }
    if revert {
        refresh(s, ui);
        ui.clock.sync(s);
    }
    revert
}

/// The streets button (or the organiser closed some other way) in a shared game: this player is ready.
pub(crate) fn ready() {
    // (the window loop calls this every frame while the organiser is closed: a seat already ready asks nothing)
    let (phase, weeks, done) = net::with(|n| n.driver().map(|d| (d.phase, d.weeks, d.ready[usize::from(d.local())]))).flatten().unwrap_or((Phase::Over, 0, true));
    let opened = with(|st| st.opened);
    if matches!(phase, Phase::Opening | Phase::Planning) && opened == Some(weeks) && !done {
        with(|st| st.wants_ready = true);
    }
}

/// OK on the week-end box: this player has read the results. Returns whether the window leaves the game.
pub(crate) fn next(s: &mut Session) -> bool {
    let stopped = net::with(|n| n.stopped.is_some()).unwrap_or(true);
    let r = net::with(|n| -> Result<bool, String> {
        let p = &mut n.peer;
        let Some(d) = p.driver.as_ref() else { return Ok(true) };
        let seat = d.local();
        match d.phase {
            Phase::Over => Ok(true),
            Phase::Results if !d.ready[usize::from(seat)] && !p.pending => {
                let last = d.last(seat);
                p.input(Request::Next(last))?;
                Ok(false)
            }
            _ => Ok(false),
        }
    });
    match r {
        Some(Ok(true)) | None => true,
        Some(Ok(false)) => {
            s.week_box = None;
            stopped
        }
        Some(Err(e)) => {
            net::with(|n| n.stopped = Some(e));
            false
        }
    }
}

/// A key in a shared game. Returns whether it was used here: Esc leaves a game that has stopped; while a
/// player is away, R reconnects (the other player) and C gives their gang to the computer (the host); while the
/// host asks to replace the game, Y agrees and N refuses (the other player).
pub(crate) fn key(ui: &mut Ui, vk: u32) -> bool {
    let stopped = net::with(|n| n.stopped.is_some()).unwrap_or(false);
    let away = net::with(|n| n.peer.away.is_some().then_some(n.peer.local)).flatten();
    let asked = net::with(|n| n.peer.local == 1 && n.peer.proposal.is_some()).unwrap_or(false);
    if asked && matches!(vk & 0xFF, 0x59 | 0x4E) && !stopped {
        let yes = vk & 0xFF == 0x59;
        if let Some(Err(e)) = net::with(|n| n.peer.answer(yes)) {
            notice(e);
        }
        return true;
    }
    match (vk & 0xFF, away) {
        (0x1B, _) if stopped || away.is_some() => {
            ui.leave = Some(None);
            true
        }
        (0x52, Some(1)) => {
            let started = net::with(|n| {
                let (session, token) = (n.peer.session(), n.peer.token());
                token.is_some_and(|t| n.rejoin.as_mut().is_some_and(|r| r.dial(1, session, &t)))
            })
            .unwrap_or(false);
            notice(if started { "Connecting to the host..." } else { "Already connecting." });
            true
        }
        (0x43, Some(0)) => {
            if let Some(Err(e)) = net::with(|n| n.peer.hand_over()) {
                notice(e);
            }
            true
        }
        _ => false,
    }
}

/// Save on the organiser's options page in a shared game. The host writes the last point both games agreed on
/// into the multiplayer checkpoints folder (never over a save slot); returns the line to show.
pub(crate) fn save() -> String {
    match net::with(|n| n.peer.save_now()) {
        Some(Ok(_)) => "Saved to Multiplayer Checkpoints. Resume it from the Multiplayer menu.".into(),
        Some(Err(e)) => e,
        None => commands::NOT_IN_MP.into(),
    }
}

/// Load, Restart or New City on the organiser's options page in a shared game: the host asks the other player
/// (who answers with Y or N); returns the line to show.
pub(crate) fn propose(ask: super::lobby::Ask) -> String {
    match net::with(|n| n.peer.propose(ask)) {
        Some(Ok(line)) => line,
        Some(Err(e)) => e,
        None => commands::NOT_IN_MP.into(),
    }
}

/// The host's multiplayer checkpoints, newest first, as the Load panel's slots in a shared game (the other PC
/// keeps none).
pub(crate) fn slot_files(slot: usize) -> Vec<std::path::PathBuf> {
    let host = net::with(|n| n.peer.local == 0 && n.peer.store.is_some()).unwrap_or(false);
    let Some(dir) = net::with(|n| n.peer.store.clone()).flatten().filter(|_| host) else { return vec![] };
    super::store::list(&dir).into_iter().nth(slot.wrapping_sub(1)).map(|s| s.path).into_iter().collect()
}

/// The Load panel's Load of slot `k` in a shared game: the host asks to load that checkpoint.
pub(crate) fn load(k: usize) -> String {
    match slot_files(k + 1).into_iter().next() {
        Some(path) => propose(super::lobby::Ask::Load(path)),
        None if net::with(|n| n.peer.local != 0).unwrap_or(false) => "Only the host loads a multiplayer game.".into(),
        None => "No checkpoint in that slot.".into(),
    }
}

/// The status line over the window (waiting, paused, standings, a stopped game, the last notice).
pub(crate) fn status() -> Option<String> {
    let line = net::with(|n| {
        if let Some(e) = &n.stopped {
            return Some(format!("Multiplayer stopped: {e}. Press Esc to leave."));
        }
        let p = &n.peer;
        if p.away.is_some() {
            return Some(if p.local == 0 {
                let left = p.waiting_for().map_or(0, |t| t.as_secs());
                format!("The other player's connection was lost. Their seat is kept for {left} s. C: the computer plays their gang.")
            } else {
                "Connection to the host lost. R: reconnect. Esc: leave.".into()
            });
        }
        if p.recovering() {
            return Some("Checking the game with the other player...".into());
        }
        if let Some((_, what)) = &p.proposal {
            return Some(if p.local == 0 {
                "Waiting for the other player to agree...".into()
            } else {
                format!("{} Y: agree. N: refuse.", what.question(p.catalogue.as_ref()))
            });
        }
        let d = n.driver()?;
        let me = usize::from(d.local());
        let other = 1 - me;
        Some(match d.phase {
            _ if d.seats[me] != Seat::Playing && d.phase != Phase::Over => match d.seats[me] {
                Seat::Lost(_) => "Your gang is out of the game: you are watching.".to_string(),
                _ => return None,
            },
            Phase::Opening => "Starting the week...".into(),
            Phase::Planning if d.ready[me] && !d.ready[other] => "Waiting for the other player to hit the streets.".into(),
            Phase::Planning | Phase::Sealed if d.ready[me] => "The week is being processed.".into(),
            Phase::Running if d.paused[other] => "Paused by the other player.".into(),
            Phase::Running if d.paused[me] => "Paused.".into(),
            Phase::Results if d.ready[me] => "Waiting for the other player to read the results.".into(),
            Phase::Over => match d.seats[me] {
                Seat::Won(_) => "Game over: your gang has won. OK to leave.".into(),
                _ if matches!(d.seats[other], Seat::Won(_)) => "Game over: the other gang has won. OK to leave.".into(),
                _ => "Game over. OK to leave.".into(),
            },
            _ => return None,
        })
    })
    .flatten();
    let fresh = with(|st| st.notice.as_ref().filter(|(_, t)| t.elapsed() < NOTICE).map(|(m, _)| m.clone()));
    match (line, fresh) {
        (Some(l), Some(f)) => Some(format!("{l}  {f}")),
        (l, f) => l.or(f),
    }
}

/// The status line drawn over the frame's top edge.
pub(crate) fn draw(f: &mut crate::Frame, art: &crate::Art) {
    let Some(text) = status() else { return };
    let tw = crate::Frame::text_width(art, &text);
    let (w, h) = (tw + 16, 18);
    let x = (f.w - w) / 2;
    let y = 2;
    f.fill(x, y, w, h, crate::PANEL);
    f.rect(x, y, w, h, crate::EDGE_C);
    f.text(art, x + 8, y + 3, &text);
}
