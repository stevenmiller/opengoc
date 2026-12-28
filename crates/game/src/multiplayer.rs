// SPDX-License-Identifier: GPL-3.0-or-later
//! A two-seat schedule over several weeks. Nothing here knows which endpoint delivered a command.
//!
//! Week cycle: Opening (compare) -> Planning (organiser commands, one at a time in host order) -> Sealed (compare,
//! then the week processing, humans before the computer) -> Running (tick windows; each window starts with a
//! host-sealed batch of live commands) -> End (compare) -> Results (each seat continues) -> the next Opening.
//! The model follows the original's two command paths (docs/systems/multiplayer.md); the windows, phases and
//! messages are OpenGOC's.
pub mod checkpoint;
#[cfg(test)]
mod driver_fuzz;
#[cfg(test)]
mod smoke;
pub mod commands;
pub mod game;
pub mod headless;
pub mod lobby;
pub mod peer;
pub mod secure;
#[cfg(test)]
pub(crate) mod netem;
pub mod store;
pub mod transport;
pub mod window;
use crate::{overlays, session::Session};
use canonical::{Encode, Hash, Sections};
use commands::{Live, Org};
use sim::week;
use std::collections::VecDeque;

impl Session {
    /// Called at quiescent boundaries only; no borrowed tick kit, in-progress turn or local presentation.
    pub(crate) fn fingerprint(&self, schedule: impl canonical::Encode) -> canonical::Sections {
        use canonical::{Encode, Encoder, Section};
        let mut out = Encoder::new();
        schedule.encode(&mut out);
        self.processing_due.encode(&mut out);
        self.proc_step.encode(&mut out);
        self.week_box.is_some().encode(&mut out);
        self.last_report
            .as_ref()
            .map(|r| &r.human_endings)
            .encode(&mut out);
        out.section(Section::World, |o| self.world.encode(o));
        out.section(Section::Random, |o| self.local.map(|l| l.main).encode(o));
        out.section(Section::Ticks, |o| self.tick.encode(o));
        out.section(Section::Data, |o| self.opts.encode(o));
        out.finish()
    }
}

pub const SEATS: usize = 2;
/// Ticks granted per window: the original's live rounds are 20 gate permissions (0x672EF0).
pub const WINDOW: u64 = 20;
/// A seat may run at least this many granted windows behind the host (the lead on a fast link).
pub const AHEAD: u32 = 2;
/// The most windows a seat may run behind the host, on a slow link (peer.rs `lead`). Below [`CHECK_EVERY`], so a
/// seat never has two window checks waiting.
pub const MAX_LEAD: u32 = CHECK_EVERY - 1;
/// Compare the whole game every this many windows of a week, as well as at every phase boundary.
pub const CHECK_EVERY: u32 = 25;
pub const LIMIT: u32 = 1 << 20;
/// Live commands per seat waiting for a window.
pub const QUEUE: usize = 16;
pub const MAX_EDITS: usize = 8;
/// Speeds of the clock panel (clock.rs).
pub const SPEEDS: [u8; 5] = [1, 2, 4, 8, 10];
/// The first week's shared speed.
pub const START_SPEED: u8 = 1;

#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roster {
    pub gangs: [u8; 2],
    pub colours: [u8; 2],
}
impl Default for Roster {
    fn default() -> Self {
        Self {
            gangs: [0, 1],
            colours: [0, 1],
        }
    }
}
impl Roster {
    pub fn valid(self) -> bool {
        [self.gangs, self.colours]
            .into_iter()
            .all(|[a, b]| a < 4 && b < 4 && a != b)
    }
}

/// Who may change the shared speed. Pause and resume are every seat's: the game runs while no seat pauses
/// (the original combines one pause bit per player, 0x46B2F0).
#[derive(Clone, Copy, Debug, Default, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpeedRule {
    #[default]
    Anyone,
    Host,
}

#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Phase {
    Opening,
    Planning,
    Sealed,
    Running,
    End,
    Results,
    Over,
}

/// A seat's standing. A defeated gang is a game result; a disconnected controller is a transport event.
#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Seat {
    Playing,
    /// Game-end code 2..7 (game_end.rs).
    Won(u8),
    /// Game-end code 8..15, 4 when the gang went straight (that player's game ends, [`Driver::go_straight`]), or 0
    /// when the gang is out without a code.
    Lost(u8),
    /// The player left and the computer now plays this gang (handed over by the remaining players).
    Away,
}

#[derive(Clone, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Edit {
    /// Organiser changes from one input (planning only).
    Org(Vec<Org>),
}

/// An organiser request, echoed one at a time in host order.
#[derive(Clone, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub seat: u8,
    pub seq: u32,
    pub week: u32,
    pub phase: Phase,
    pub edit: Edit,
}

/// A live request, applied at the start of a window.
#[derive(Clone, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub seat: u8,
    pub seq: u32,
    pub week: u32,
    pub live: Live,
}

/// One granted window: its number in the week, the live commands to apply first and the ticks to run.
#[derive(Clone, Debug, Encode, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub week: u32,
    pub window: u32,
    pub orders: Vec<Order>,
    pub ticks: u64,
}

/// The commands and windows after a checkpoint, and the point the sender had reached.
#[derive(Clone, Debug, Encode)]
pub struct Tail {
    pub weeks: u32,
    pub phase: Phase,
    pub prefix: u32,
    pub week_tick: u64,
    pub played_total: u32,
    pub log: Vec<Command>,
    pub played: Vec<Batch>,
    pub pending: Vec<Batch>,
    pub ready: [bool; SEATS],
}

pub struct Driver {
    pub s: Session,
    /// The game the lobby chose (its identity is in the manifest; checkpoints record it to rebuild the city).
    pub game: lobby::Game,
    pub roster: Roster,
    pub rule: SpeedRule,
    pub phase: Phase,
    pub seats: [Seat; SEATS],
    pub ready: [bool; SEATS],
    /// Computer turns run in the current week's processing.
    pub ai: u8,
    /// Every committed organiser command and every applied window, for a socket-free replay.
    pub log: Vec<Command>,
    pub played: Vec<Batch>,
    pub paused: [bool; SEATS],
    /// Ticks run this week.
    pub week_tick: u64,
    /// Windows granted, and fully run, this week.
    pub granted: u32,
    pub done: u32,
    /// Ticks still to run in the current window.
    left: u64,
    pending: VecDeque<Batch>,
    /// Results of this machine's own commands, for its notices.
    pub notices: VecDeque<String>,
    /// Weeks completed in this session.
    pub weeks: u32,
    chain: Hash,
    count: u32,
    manifest: Hash,
    seq: [u32; SEATS],
    lseq: [u32; SEATS],
}

fn chain(prev: Hash, item: &impl Encode) -> Hash {
    let mut e = canonical::Encoder::new();
    (prev, item).encode(&mut e);
    canonical::hash(e.finish().as_flattened())
}

/// The seat result for a game-end code (game_end.rs: 2..7 the player wins, 8..15 he loses).
pub fn standing(code: u8) -> Seat {
    match code {
        0 => Seat::Playing,
        2..=7 => Seat::Won(code),
        _ => Seat::Lost(code),
    }
}

impl Driver {
    pub fn new(s: Session, seat: u8, roster: Roster, manifest: Hash) -> Result<Self, String> {
        Self::with_rule(s, seat, roster, manifest, SpeedRule::Anyone)
    }
    pub fn with_rule(mut s: Session, seat: u8, roster: Roster, manifest: Hash, rule: SpeedRule) -> Result<Self, String> {
        if !roster.valid() {
            return Err("Invalid roster".into());
        }
        let main = s.local.map(|l| l.main).unwrap_or_default();
        s.share(seat, roster.gangs)?;
        s.local.as_mut().unwrap().main = main;
        s.set_speed(START_SPEED);
        let mut unused = (0..4u8).filter(|c| !roster.colours.contains(c));
        for g in 0..4 {
            s.world.values.g_214[g] = match roster.gangs.iter().position(|&n| n == g as u8) {
                Some(i) => roster.colours[i],
                None => unused.next().ok_or("No remaining colour")?,
            };
            if !week::gang_alive(&s.world, g) || overlays::lieutenants(&s.world, g).is_empty() {
                return Err(format!(
                    "Gang {} needs a living leader and lieutenant",
                    g + 1
                ));
            }
        }
        s.schedule_open();
        Ok(Self {
            s,
            game: lobby::Game::default(),
            roster,
            rule,
            phase: Phase::Opening,
            seats: [Seat::Playing; SEATS],
            ready: [false; SEATS],
            ai: 0,
            log: vec![],
            played: vec![],
            paused: [false; SEATS],
            week_tick: 0,
            granted: 0,
            done: 0,
            left: 0,
            pending: VecDeque::new(),
            notices: VecDeque::new(),
            weeks: 0,
            chain: [0; 32],
            count: 0,
            manifest,
            seq: [0; SEATS],
            lseq: [0; SEATS],
        })
    }

    pub fn local(&self) -> u8 {
        self.s.local.map_or(0, |l| l.seat)
    }
    pub fn prefix(&self) -> u32 {
        self.count
    }
    /// Seats still giving orders.
    pub fn playing(&self, seat: usize) -> bool {
        self.seats[seat] == Seat::Playing
    }
    pub fn digest(&self) -> Sections {
        self.s.fingerprint((
            (self.manifest, self.roster, self.rule, self.phase, self.s.shown_week()),
            (self.seq, self.lseq, self.ready, self.count, self.chain, self.ai),
            // (not `granted`: the host grants windows ahead of the others; each game's digest is taken after the
            // same number of windows run)
            (self.seats, self.paused, self.week_tick, self.done, self.left),
        ))
    }

    /// Both games agree at a phase boundary; then the next phase starts.
    pub fn compare(&mut self, prefix: u32, other: &Sections) -> Result<(), String> {
        self.check(prefix, other)?;
        self.pass()
    }

    /// Whether the other game's boundary state equals this one's. Changes nothing.
    pub fn check(&self, prefix: u32, other: &Sections) -> Result<(), String> {
        if prefix != self.prefix() {
            return Err("Different command prefix".into());
        }
        let differences = canonical::differences(&self.digest(), other);
        if !differences.is_empty() {
            return Err(format!(
                "Desync at {:?} #{}: {}",
                self.phase,
                prefix,
                differences.join(", ")
            ));
        }
        Ok(())
    }

    /// Leaves an agreed boundary for the next phase.
    pub fn pass(&mut self) -> Result<(), String> {
        self.phase = match self.phase {
            Phase::Opening => {
                self.ready = [false; SEATS];
                for i in 0..SEATS {
                    self.ready[i] = !self.playing(i);
                }
                Phase::Planning
            }
            Phase::Sealed => {
                for step in 0..week::week_processing_steps(&self.s.world) {
                    if !self.s.week_step(step) {
                        return Err("Weekly processing stopped".into());
                    }
                }
                self.ai = self.s.local.ok_or("Missing roster")?.ai_turns;
                self.week_tick = 0;
                self.granted = 0;
                self.done = 0;
                self.left = 0;
                self.pending.clear();
                self.lseq = [0; SEATS];
                Phase::Running
            }
            Phase::End => self.finish_week(),
            _ => return Err("Unexpected boundary".into()),
        };
        Ok(())
    }

    /// The week's results for every seat, from the same state on every machine.
    fn finish_week(&mut self) -> Phase {
        self.weeks += 1;
        let endings = self.s.last_report.as_ref().map(|r| r.human_endings.clone()).unwrap_or_default();
        for i in 0..SEATS {
            if !self.playing(i) {
                continue;
            }
            let g = self.roster.gangs[i];
            let code = endings.iter().find(|e| e.0 == g).map_or(0, |e| e.1);
            self.seats[i] = match standing(code) {
                Seat::Playing if !week::gang_alive(&self.s.world, usize::from(g)) => Seat::Lost(0),
                s => s,
            };
        }
        self.ready = [false; SEATS];
        for i in 0..SEATS {
            self.ready[i] = !self.playing(i);
        }
        if self.seats.iter().any(|s| matches!(s, Seat::Won(_))) || !(0..SEATS).any(|i| self.playing(i)) {
            Phase::Over
        } else {
            Phase::Results
        }
    }

    /// Every seat still playing has seen the results: the next week opens. A defeated gang that is still in the
    /// city passes to the computer here (an OpenGOC choice; no replacement player joins).
    pub fn next_week(&mut self, seat: u8, last: u32) -> Result<(), String> {
        let i = usize::from(seat);
        if i >= SEATS || self.phase != Phase::Results || self.ready[i] || last != self.seq[i] {
            return Err("Continue did not follow the final request".into());
        }
        self.ready[i] = true;
        self.open_if_all()
    }
    fn open_if_all(&mut self) -> Result<(), String> {
        if self.phase == Phase::Results && self.ready.iter().all(|&r| r) {
            for (k, st) in self.seats.iter().enumerate() {
                if matches!(st, Seat::Lost(_)) {
                    let g = usize::from(self.roster.gangs[k]);
                    self.s.world.values.per_player[g] = 1;
                    self.s.world.message_log.logs[g].muted = true;
                }
            }
            if !self.s.shared_next_week() {
                return Err("The week did not close".into());
            }
            self.phase = Phase::Opening;
        }
        Ok(())
    }

    /// The seat's player is gone for good: the computer plays the gang from now on (its control flag and muted
    /// messages, as for a defeated gang), and the seat no longer holds up planning or the results.
    pub fn vacate(&mut self, seat: u8) -> Result<(), String> {
        let i = usize::from(seat);
        if i >= SEATS || !self.playing(i) {
            return Err("That seat is not playing".into());
        }
        self.seats[i] = Seat::Away;
        let g = usize::from(self.roster.gangs[i]);
        self.s.world.values.per_player[g] = 1;
        self.s.world.message_log.logs[g].muted = true;
        match self.phase {
            Phase::Planning if !self.ready[i] => {
                self.ready[i] = true;
                if self.ready.iter().all(|&r| r) {
                    self.phase = Phase::Sealed;
                }
            }
            Phase::Results => {
                self.ready[i] = true;
                self.open_if_all()?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Go straight (the lawyer's order that ends a single-player game) ends this seat's game only: the seat is
    /// out with ending code 4, like a knockout, and the computer plays the gang from the next week
    /// ([`Self::open_if_all`]); the other player plays on. An OpenGOC choice (docs/systems/multiplayer.md). A seat
    /// that goes straight while planning still sends Ready (window.rs does it for the player).
    fn go_straight(&mut self, i: usize) {
        self.seats[i] = Seat::Lost(4);
    }

    /// Where this game stands, for a machine that rebuilds it from an earlier checkpoint: the commands and
    /// windows since that checkpoint (which held `log` commands and `played` windows), and the windows granted
    /// but not started.
    pub fn tail(&self, log: usize, played: usize) -> Result<Tail, String> {
        Ok(Tail {
            weeks: self.weeks,
            phase: self.phase,
            prefix: self.prefix(),
            week_tick: self.week_tick,
            played_total: self.played.len() as u32,
            log: self.log.get(log..).ok_or("The checkpoint is newer than this game")?.to_vec(),
            played: self.played.get(played..).ok_or("The checkpoint is newer than this game")?.to_vec(),
            pending: self.pending.iter().cloned().collect(),
            ready: self.ready,
        })
    }

    /// Replays a [`Tail`] on a game rebuilt from the checkpoint it was cut from, without comparisons (the
    /// rebuilt digest is compared afterwards), to the same command, window and tick as the sender.
    pub fn replay(&mut self, t: &Tail) -> Result<(), String> {
        let mut log = t.log.iter().peekable();
        let mut played = t.played.iter().peekable();
        for _ in 0..4096 {
            let here = self.weeks == t.weeks && self.phase == t.phase;
            match self.phase {
                Phase::Opening | Phase::Sealed | Phase::End if here && self.prefix() == t.prefix => break,
                Phase::Opening | Phase::Sealed | Phase::End => self.pass()?,
                Phase::Planning => {
                    let week = self.s.shown_week();
                    while let Some(cmd) = log.next_if(|c| c.week == week && c.phase == Phase::Planning) {
                        self.apply(cmd.seat, cmd)?;
                    }
                    for i in 0..SEATS {
                        if !self.ready[i] && (!here || t.ready[i]) {
                            self.ready(i as u8, self.seq[i])?;
                        }
                    }
                    if here {
                        break;
                    }
                }
                Phase::Running => {
                    let week = self.s.shown_week();
                    while let Some(b) = played.next_if(|b| b.week == week) {
                        self.grant(b.clone())?;
                    }
                    if here {
                        let budget = t.week_tick.checked_sub(self.week_tick).ok_or("Replay passed the sender")?;
                        self.advance(budget, |_| Ok(true))?;
                        for b in &t.pending {
                            self.grant(b.clone())?;
                        }
                        break;
                    }
                    self.advance(u64::MAX, |_| Ok(true))?;
                    if self.phase == Phase::Running {
                        return Err("Replay ran out of windows".into());
                    }
                }
                Phase::Results => {
                    for i in 0..SEATS {
                        if self.phase == Phase::Results && !self.ready[i] && (!here || t.ready[i]) {
                            self.next_week(i as u8, self.seq[i])?;
                        }
                    }
                    if here {
                        break;
                    }
                }
                Phase::Over => break,
            }
        }
        self.notices.clear();
        if self.weeks != t.weeks
            || self.phase != t.phase
            || self.prefix() != t.prefix
            || self.week_tick != t.week_tick
            || self.played.len() != t.played_total as usize
            || log.next().is_some()
            || played.next().is_some()
        {
            return Err("The replay did not reach the same point".into());
        }
        Ok(())
    }

    pub fn command(&self, seat: u8, edits: Vec<Org>) -> Command {
        Command {
            seat,
            seq: self.seq.get(usize::from(seat)).copied().unwrap_or_default() + 1,
            week: self.s.shown_week(),
            phase: self.phase,
            edit: Edit::Org(edits),
        }
    }

    /// A malformed envelope ends play. A legal request refused by the current state consumes the request number
    /// but not a place in the log. Every machine re-evaluates refusals as well as commits. Returns one result per
    /// edit.
    pub fn apply(&mut self, from: u8, cmd: &Command) -> Result<Vec<Result<(), &'static str>>, String> {
        let i = usize::from(from);
        let Edit::Org(edits) = &cmd.edit;
        if i >= SEATS
            || cmd.seat != from
            || self.phase != Phase::Planning
            || cmd.phase != self.phase
            || self.ready[i]
            || !self.playing(i)
            || cmd.week != self.s.shown_week()
            || self.seq[i] + 1 != cmd.seq
            || cmd.seq > LIMIT
            || edits.is_empty()
            || edits.len() > MAX_EDITS
        {
            return Err("Invalid seat, sequence or planning phase".into());
        }
        let g = usize::from(self.roster.gangs[i]);
        if !self.s.world.human_actor(g as u8) || !week::gang_alive(&self.s.world, g) {
            return Err("Unauthorised gang".into());
        }
        self.seq[i] = cmd.seq;
        let mut straight = false;
        let results: Vec<_> = edits
            .iter()
            .map(|e| {
                if straight {
                    // the rest of a request after Go straight: that player's game has ended
                    return Err("Your gang has gone straight");
                }
                let r = self.s.on_shared_main(|s| commands::apply_org_out(s, g, e));
                straight |= r.is_ok_and(|d| d.straight);
                r.map(|_| ())
            })
            .collect();
        if straight {
            self.go_straight(i);
        }
        // Refusals are logged too: they consumed a request number, and a replay re-checks them.
        self.chain = chain(self.chain, &(cmd, results.iter().map(Result::is_ok).collect::<Vec<_>>()));
        self.count += 1;
        self.log.push(cmd.clone());
        Ok(results)
    }

    pub fn ready(&mut self, seat: u8, last: u32) -> Result<(), String> {
        let i = usize::from(seat);
        if i >= SEATS || self.phase != Phase::Planning || self.ready[i] || last != self.seq[i] {
            return Err("Ready did not seal the final request".into());
        }
        self.ready[i] = true;
        if self.ready.iter().all(|&r| r) {
            self.phase = Phase::Sealed;
        }
        Ok(())
    }
    pub fn last(&self, seat: u8) -> u32 {
        self.seq[usize::from(seat)]
    }
    pub fn last_live(&self, seat: u8) -> u32 {
        self.lseq[usize::from(seat)]
    }

    /// The last live request number of `seat` this week that is in a granted window.
    pub fn live_issued(&self, seat: u8) -> u32 {
        let started = self.lseq.get(usize::from(seat)).copied().unwrap_or_default();
        self.pending.iter().flat_map(|b| &b.orders).filter(|o| o.seat == seat).map(|o| o.seq).fold(started, u32::max)
    }

    pub fn order(&self, seat: u8, seq: u32, live: Live) -> Order {
        Order { seat, seq, week: self.s.shown_week(), live }
    }

    /// The host checks a live request's envelope before queueing it (the request number is per seat and week).
    pub fn admit(&self, from: u8, o: &Order, last: u32) -> Result<bool, String> {
        if usize::from(from) >= SEATS || o.seat != from || o.seq != last + 1 || o.seq > LIMIT {
            return Err("Invalid live request".into());
        }
        // A request racing the week's end is dropped, not an error.
        Ok(self.phase == Phase::Running && o.week == self.s.shown_week() && self.playing(usize::from(from)))
    }

    /// Whether the game would be paused after `orders` (every seat's own vote).
    pub fn paused_after(&self, orders: &[Order]) -> bool {
        let mut p = self.paused;
        for o in orders {
            if let Live::Pause(v) = o.live {
                p[usize::from(o.seat)] = v;
            }
        }
        p.iter().any(|&x| x)
    }

    /// The host may grant the next window: its own previous windows are run and no seat is more than `lead`
    /// windows behind ([`AHEAD`] to [`MAX_LEAD`]).
    pub fn can_grant(&self, acked: u32, lead: u32) -> bool {
        self.phase == Phase::Running && self.done == self.granted && self.granted < acked + lead.clamp(AHEAD, MAX_LEAD)
    }

    pub fn batch(&self, orders: Vec<Order>) -> Batch {
        let ticks = if self.paused_after(&orders) { 0 } else { WINDOW };
        Batch { week: self.s.shown_week(), window: self.granted, orders, ticks }
    }

    /// A granted window joins the queue. The host's own grants take the same path.
    pub fn grant(&mut self, b: Batch) -> Result<(), String> {
        if self.phase != Phase::Running
            || b.week != self.s.shown_week()
            || b.window != self.granted
            || !(b.ticks == 0 || b.ticks == WINDOW)
            || b.orders.len() > QUEUE * SEATS
        {
            return Err("Invalid tick grant".into());
        }
        self.granted += 1;
        self.pending.push_back(b);
        Ok(())
    }

    /// Starts the next granted window: its live commands in order, then its ticks.
    fn start(&mut self, b: Batch) -> Result<(), String> {
        for o in &b.orders {
            let i = usize::from(o.seat);
            if i >= SEATS || o.seq != self.lseq[i] + 1 || o.week != b.week {
                return Err("Invalid live batch".into());
            }
            self.lseq[i] = o.seq;
            let g = usize::from(self.roster.gangs[i]);
            let r = match &o.live {
                _ if !self.playing(i) => Err("Your gang is out"),
                Live::Pause(v) => {
                    self.paused[i] = *v;
                    Ok(())
                }
                Live::Speed(v) if !SPEEDS.contains(v) => Err("Invalid speed"),
                Live::Speed(_) if self.rule == SpeedRule::Host && i != 0 => Err("Only the host sets the speed"),
                Live::Speed(v) => {
                    self.s.set_speed(*v);
                    Ok(())
                }
                live => match self.s.on_shared_main(|s| commands::apply_live(s, g, live)) {
                    Ok(d) => {
                        if d.straight {
                            self.go_straight(i);
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
            };
            if o.seat == self.local() {
                if let Err(e) = r {
                    self.notices.push_back(e.into());
                }
            }
        }
        if (b.ticks == 0) != self.paused.iter().any(|&p| p) {
            return Err("Different pause state".into());
        }
        self.left = b.ticks;
        self.played.push(b);
        Ok(())
    }

    /// Runs up to `budget` granted ticks, starting granted windows as it goes. `before` runs at each window
    /// boundary before the next window starts and may stop it (a pending comparison).
    pub fn advance(&mut self, budget: u64, mut before: impl FnMut(&Driver) -> Result<bool, String>) -> Result<(), String> {
        if self.phase != Phase::Running {
            return Err("Not running".into());
        }
        let mut budget = budget;
        loop {
            if self.left == 0 {
                if !before(self)? {
                    return Ok(());
                }
                let Some(b) = self.pending.pop_front() else { return Ok(()) };
                self.start(b)?;
                if self.left == 0 {
                    self.done += 1;
                    continue;
                }
            }
            if budget == 0 {
                return Ok(());
            }
            budget -= 1;
            let ended = self.s.tick();
            self.week_tick += 1;
            self.left -= 1;
            if self.left == 0 {
                self.done += 1;
            }
            if ended {
                self.left = 0;
                self.pending.clear();
                self.phase = Phase::End;
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
