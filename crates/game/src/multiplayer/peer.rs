// SPDX-License-Identifier: GPL-3.0-or-later
//! The same host order and barriers for the game window and scripted processes.
//!
//! Interruptions (OpenGOC choices; the original's own recovery is described in docs/systems/multiplayer.md):
//! - A difference at a boundary or a window check stops play. The host sends the checkpoint of the last agreed
//!   boundary and the commands and windows since; every machine rebuilds it in a fresh session, checks it
//!   against the digest it agreed there, replays to the host's point and reports the result. Only a unanimous
//!   result replaces the running games; otherwise play ends and the saved checkpoints stay as they were.
//! - A lost connection stops play at once: no window is granted without everyone. The host keeps the seat for
//!   a reconnect with that seat's token; the player catches up from the last agreed checkpoint and the
//!   commands since. If they do not return, the host hands the gang to the computer, recorded in the game.
//! - A lost host ends play. The host can resume the last week-start checkpoint later as a new session.
use super::checkpoint::Checkpoint;
use super::lobby::{self, Ask, Catalogue, Choice, Game, Missing, Offer, Proposal, Refusal};
use super::transport::{Closed, Compatibility, Connection, Link, Message as M, Purpose, Request, Token, MAX_TRANSFER};
use super::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long a seat stays reserved for its player after the connection is lost.
pub const RESERVE: Duration = Duration::from_secs(300);
/// Recoveries allowed in one session before play ends.
const RECOVERIES: u32 = 3;
/// Transfer chunks sent per batch, and the time between batches (below the receiver's frame rate limit).
const BATCH: usize = 8;
const BATCH_GAP: Duration = Duration::from_millis(50);
/// The client's error when its game differs from a host window check.
const WINDOW_DESYNC: &str = "Desync at Running window";
/// The host measures the round trip this often.
const PROBE_EVERY: Duration = Duration::from_secs(1);

struct Incoming {
    purpose: Purpose,
    length: u64,
    hash: Hash,
    bytes: Vec<u8>,
}

/// A rebuild under way: from a difference, a reconnect or a resumed save.
struct Recovery {
    purpose: Purpose,
    own: Option<Sections>,
    other: Option<Sections>,
    rebuilt: Option<Driver>,
}

/// Loads a fresh copy of the scenario, for rebuilding a checkpoint apart from the running game.
pub type CitySource = Box<dyn Fn() -> Result<Session, String>>;
/// Builds the city of a lobby choice ([`lobby::city`]): for starting, restarting and rebuilding any game.
pub type GameSource = std::rc::Rc<dyn Fn(&Game) -> Result<Session, String>>;

pub struct Peer {
    link: Box<dyn Link>,
    compat: Compatibility,
    city: Option<Session>,
    pub local: u8,
    pub connected: bool,
    pub roster: Roster,
    pub rule: SpeedRule,
    pub revision: u32,
    pub prepared: [bool; 2],
    pub driver: Option<Driver>,
    /// Waiting for the host's answer to a lobby, organiser, Ready or Continue request.
    pub pending: bool,
    submitted: Option<Command>,
    /// The answer to the last organiser request: one result per edit.
    pub answer: Option<Vec<bool>>,
    pub notice: String,
    /// Live requests: the next number this week and how many are not yet in a window.
    lnext: u32,
    lweek: u32,
    pub outstanding: usize,
    /// Host: live requests waiting for the next window, and the last admitted number per seat.
    queue: Vec<Order>,
    admitted: [u32; SEATS],
    admitted_week: u32,
    /// Host: windows the client has run this week. Client: the last count it reported.
    acked: u32,
    reported: u32,
    sent_check: u32,
    check: Option<(Phase, u32, Sections)>,
    window_check: Option<(u32, Sections)>,
    ping: Instant,
    progress: Instant,
    pub trace: Vec<(Phase, u32, Sections)>,
    /// Window checks compared on this machine.
    pub window_checks: u32,
    /// Without it any interruption ends play.
    make: Option<CitySource>,
    /// Where the host writes week-start checkpoints and a client its seat ticket; none: nothing is written.
    pub store: Option<PathBuf>,
    /// The last checkpoint written to disk.
    pub saved: Option<PathBuf>,
    /// Host: the checkpoint of the last boundary everyone agreed, with the commands and windows it held.
    agreed: Option<(Checkpoint, usize, usize)>,
    recovery: Option<Recovery>,
    pub recoveries: u32,
    /// Counts the times the running game was replaced by a rebuilt one.
    pub rebuilt: u32,
    outgoing: std::collections::VecDeque<Vec<u8>>,
    batch: Instant,
    incoming: Option<Incoming>,
    /// The other player's connection (host) or ours (client) was lost at this time.
    pub away: Option<Instant>,
    /// Host: the reserved seat's current token; client: our own.
    token: Option<Token>,
    /// Host: a saved game to resume instead of a new launch.
    resume: Option<Checkpoint>,
    /// Test hook: corrupt the next transfer sent.
    pub damage_next: bool,
    /// Host: the recovery transfer to rebuild locally once it has been sent.
    own_rebuild: Option<Vec<u8>>,
    /// Host: the round trip to the other player (smoothed, and its variation), from a probe each second.
    rtt: Option<(Duration, Duration)>,
    /// The last probe sent: its number, when, and whether its echo came back.
    probe: Option<(u64, Instant, bool)>,
    probes: u64,
    /// Host: the time one of its own windows takes when nothing holds it back, and when it last granted one.
    pace: Option<Duration>,
    last_grant: Option<Instant>,
    held: bool,
    /// The game the host chose in the lobby (and, once started, the game being played).
    pub offer: Offer,
    /// This PC's scenario list; none: only the first scenario (the scripted tests).
    pub catalogue: Option<Catalogue>,
    games: Option<GameSource>,
    /// The game the prebuilt `city` is of.
    city_game: Game,
    /// Host: the other PC cannot play the current offer. Client: this PC cannot.
    pub lacks: Option<Missing>,
    lacks_told: Option<u32>,
    /// The client has had the host's first lobby state.
    seen: bool,
    /// Host: a proposal waiting for the other player's answer. Client: one asked, not answered yet.
    pub proposal: Option<(u32, Proposal)>,
    /// Client: the proposal agreed to, until the host carries it out.
    accepted: Option<Proposal>,
    proposals: u32,
    /// Host: the checkpoint of a Load proposal, already rebuilt, and the city of a New City proposal.
    loading: Option<(Checkpoint, Driver)>,
    next_city: Option<(Game, Session)>,
    /// The game being replaced came from a checkpoint the players agreed to load.
    loaded: bool,
    /// Counts the games started in this session (a Restart, New City or Load starts another).
    pub generation: u32,
    /// News for the game window's banner (a proposal's answer, a new game), taken once.
    pub said: Option<String>,
}
impl Peer {
    pub fn new(
        connection: Connection,
        city: Session,
        compat: Compatibility,
    ) -> Result<Self, String> {
        let Connection {
            mut link,
            seat: local,
        } = connection;
        if local == 0 {
            link.send(M::Hello(compat.clone()))?;
        }
        Ok(Self {
            link,
            compat,
            city: Some(city),
            local,
            connected: false,
            roster: Roster::default(),
            rule: SpeedRule::default(),
            revision: 0,
            prepared: [false; 2],
            driver: None,
            submitted: None,
            answer: None,
            pending: false,
            notice: String::new(),
            lnext: 0,
            lweek: 0,
            outstanding: 0,
            queue: vec![],
            admitted: [0; SEATS],
            admitted_week: 0,
            acked: 0,
            reported: 0,
            sent_check: 0,
            check: None,
            window_check: None,
            ping: Instant::now(),
            progress: Instant::now(),
            trace: vec![],
            window_checks: 0,
            make: None,
            store: None,
            saved: None,
            agreed: None,
            recovery: None,
            recoveries: 0,
            rebuilt: 0,
            outgoing: Default::default(),
            batch: Instant::now(),
            incoming: None,
            away: None,
            token: None,
            resume: None,
            damage_next: false,
            own_rebuild: None,
            rtt: None,
            probe: None,
            probes: 0,
            pace: None,
            last_grant: None,
            held: false,
            offer: Offer::default(),
            catalogue: None,
            games: None,
            city_game: Game::default(),
            lacks: None,
            lacks_told: None,
            seen: false,
            proposal: None,
            accepted: None,
            proposals: 0,
            loading: None,
            next_city: None,
            loaded: false,
            generation: 0,
            said: None,
        })
    }
    /// Host: how many windows the other seat may run behind: enough to cover a round trip (plus four times its
    /// variation) at this machine's own pace, from [`AHEAD`] to [`MAX_LEAD`]. [`AHEAD`] until both are measured.
    pub fn lead(&self) -> u32 {
        let (Some((srtt, var)), Some(pace)) = (self.rtt, self.pace) else { return AHEAD };
        let pace = pace.as_micros().max(100);
        let extra = (srtt + 4 * var).as_micros().div_ceil(pace);
        (u128::from(AHEAD) + extra).min(u128::from(MAX_LEAD)) as u32
    }
    /// Host: the measured round trip, once there is one.
    pub fn round_trip(&self) -> Option<Duration> {
        self.rtt.map(|r| r.0)
    }
    /// Host: the time one window takes here, once measured.
    pub fn window_time(&self) -> Option<Duration> {
        self.pace
    }
    /// One round-trip sample (the smoothing of RFC 6298).
    fn sample(&mut self, r: Duration) {
        self.rtt = Some(match self.rtt {
            None => (r, r / 2),
            Some((s, v)) => {
                let diff = if s > r { s - r } else { r - s };
                (s * 7 / 8 + r / 8, v * 3 / 4 + diff / 4)
            }
        });
    }

    /// Enables recovery, reconnects and resuming: `make` loads the same scenario afresh.
    pub fn with_city_source(mut self, make: CitySource) -> Self {
        self.make = Some(make);
        self
    }
    pub fn with_store(mut self, dir: PathBuf) -> Self {
        self.store = Some(dir);
        self
    }
    /// Enables the lobby's game choice: `games` builds the city of any choice (and recovery, as
    /// [`Self::with_city_source`] for the first scenario).
    pub fn with_games(mut self, games: GameSource) -> Self {
        let first = games.clone();
        self.make = Some(Box::new(move || first(&Game::default())));
        self.games = Some(games);
        self
    }
    /// This PC's scenario list, for checking the host's choice and showing titles.
    pub fn with_catalogue(mut self, cat: Catalogue) -> Self {
        self.catalogue = Some(cat);
        self
    }
    /// Host: the game the lobby starts with (the prebuilt city stays for the default game only).
    pub fn with_game(mut self, game: Game) -> Result<Self, String> {
        let check = lobby::check(self.catalogue.as_ref(), game.choice).map_err(|m| lobby::missing_text(m, false).to_string())?;
        self.offer = Offer { game, check };
        Ok(self)
    }

    /// A fresh city of `game`, for a start or for rebuilding a checkpoint of it.
    fn template(&self, game: &Game) -> Result<Session, String> {
        if let Some(make) = &self.games {
            return make(game);
        }
        match &self.make {
            Some(make) if *game == Game::default() => make(),
            _ => Err("Rebuilding needs the scenario".into()),
        }
    }

    /// The host resumes a saved game: the checkpoint is checked and rebuilt now, before anyone joins. A seat
    /// handed to the computer needs no player, so such a game starts at once.
    pub fn resume(&mut self, c: Checkpoint) -> Result<(), String> {
        if self.local != 0 || self.driver.is_some() {
            return Err("Only the host resumes a game".into());
        }
        if self.make.is_none() {
            return Err("Resuming needs the scenario".into());
        }
        let d = c.restore(self.template(&c.header.game)?, 0, &self.compat)?;
        self.roster = d.roster;
        self.rule = d.rule;
        self.offer.game = d.game.clone();
        self.city = None;
        let solo = !d.playing(1) && d.seats[1] == Seat::Away;
        self.agreed = Some((c.clone(), d.log.len(), d.played.len()));
        self.driver = Some(d);
        self.resume = Some(c);
        if solo {
            self.link = Box::new(Closed(self.link.epoch()));
            self.connected = true;
            self.resume = None;
            self.boundary()?;
        }
        Ok(())
    }
    /// The host waits for the player of a resumed game.
    pub fn resuming(&self) -> bool {
        self.resume.is_some()
    }
    /// A checkpoint is being sent, rebuilt or compared; orders wait until it is done.
    pub fn recovering(&self) -> bool {
        self.recovery.is_some()
    }
    /// The other seat was handed to the computer: this machine plays on alone.
    pub fn solo(&self) -> bool {
        self.driver.as_ref().is_some_and(|d| d.seats[1 - usize::from(self.local)] == Seat::Away)
    }
    /// Host: how long the lost player's seat is still reserved.
    pub fn waiting_for(&self) -> Option<Duration> {
        let since = self.away?;
        (self.local == 0 && self.token.is_some()).then(|| RESERVE.saturating_sub(since.elapsed()))
    }
    /// This PC's build, data and fix settings, as the handshake compared them.
    pub fn compatibility(&self) -> &Compatibility {
        &self.compat
    }
    pub fn session(&self) -> u64 {
        self.link.epoch()
    }
    /// The client's own reconnect token (never shown).
    pub fn token(&self) -> Option<Token> {
        self.token.filter(|_| self.local == 1)
    }
    /// Host: whether `secret` is the current, unexpired token of `seat`.
    pub fn admits(&self, seat: u8, secret: &[u8; 32]) -> bool {
        seat == 1
            && self.local == 0
            && self.away.is_some_and(|t| t.elapsed() < RESERVE)
            && self.token.is_some_and(|t| t.matches(secret))
    }
    /// Host: writes the last agreed checkpoint as a new file (the game's Save). Returns its path.
    pub fn save_now(&mut self) -> Result<PathBuf, String> {
        if self.local != 0 {
            return Err("Only the host saves a multiplayer game".into());
        }
        let dir = self.store.as_ref().ok_or("This game keeps no checkpoints")?;
        let (c, ..) = self.agreed.as_ref().ok_or("No agreed point to save yet")?;
        let path = super::store::save(dir, c)?;
        self.saved = Some(path.clone());
        Ok(path)
    }

    /// A lobby, organiser, Ready or Continue request. The next waits for the host's answer.
    pub fn input(&mut self, r: Request) -> Result<(), String> {
        if !self.connected || self.pending || self.recovery.is_some() || (self.away.is_some() && self.local == 1) || self.accepted.is_some() {
            return Err("Waiting for the host".into());
        }
        if let (Request::LobbyReady(_), Some(m)) = (&r, self.lacks.filter(|_| self.local == 1)) {
            return Err(lobby::missing_text(m, false).into());
        }
        if matches!(r, Request::Live(_)) {
            return Err("Use live() for street orders".into());
        }
        if let Request::Edit(cmd) = &r {
            self.submitted = Some(cmd.clone());
            self.answer = None;
        }
        if self.local == 0 {
            let r = self.order(0, r);
            self.submitted = None;
            r
        } else {
            self.link.send(M::Request(r))?;
            self.pending = true;
            self.progress = Instant::now();
            Ok(())
        }
    }

    /// Whether another live request may be sent now.
    pub fn can_live(&self) -> bool {
        self.connected
            && self.recovery.is_none()
            && self.away.is_none()
            && self.outstanding < QUEUE
            && self.driver.as_ref().is_some_and(|d| d.phase == Phase::Running && d.playing(usize::from(self.local)))
    }

    /// A street order, speed change or pause vote for the next window.
    pub fn live(&mut self, live: Live) -> Result<(), String> {
        if !self.can_live() {
            return Err("Not now".into());
        }
        let d = self.driver.as_ref().unwrap();
        let week = d.s.shown_week();
        if self.lweek != week {
            self.lweek = week;
            self.lnext = 0;
        }
        self.lnext += 1;
        let o = d.order(self.local, self.lnext, live);
        self.outstanding += 1;
        if self.local == 0 {
            self.queue_live(0, o)
        } else {
            self.link.send(M::Request(Request::Live(o)))
        }
    }

    fn queue_live(&mut self, seat: u8, o: Order) -> Result<(), String> {
        let d = self.driver.as_ref().ok_or("Live order before start")?;
        let week = d.s.shown_week();
        if self.admitted_week != week {
            self.admitted_week = week;
            self.admitted = [0; SEATS];
        }
        if o.week != week {
            // From an earlier week: never applied.
            return self.dropped(seat, o.seq);
        }
        let last = self.admitted[usize::from(seat)];
        if !d.admit(seat, &o, last)? {
            self.admitted[usize::from(seat)] = o.seq;
            return self.dropped(seat, o.seq);
        }
        if self.queue.iter().filter(|q| q.seat == seat).count() >= QUEUE {
            return Err("Too many live requests".into());
        }
        self.admitted[usize::from(seat)] = o.seq;
        self.queue.push(o);
        Ok(())
    }
    fn dropped(&mut self, seat: u8, seq: u32) -> Result<(), String> {
        if seat == self.local {
            self.outstanding = self.outstanding.saturating_sub(1);
            self.notice = "Too late for this week".into();
            Ok(())
        } else {
            self.link.send(M::Dropped { seq })
        }
    }

    fn order(&mut self, seat: u8, r: Request) -> Result<(), String> {
        let i = usize::from(seat);
        match r {
            Request::Choose {
                gang,
                colour,
                revision,
            } if self.driver.is_none() => {
                let mut next = self.roster;
                next.gangs[i] = gang;
                next.colours[i] = colour;
                if next.valid() && revision == self.revision {
                    self.roster = next;
                    self.bump()?;
                }
            }
            Request::Rule { rule, revision } if self.driver.is_none() && seat == 0 => {
                if revision == self.revision {
                    self.rule = rule;
                    self.bump()?;
                }
            }
            Request::LobbyReady(rev) if self.driver.is_none() => {
                if rev == self.revision {
                    self.prepared[i] = true;
                }
            }
            Request::Game { game, revision } if self.driver.is_none() && seat == 0 => {
                // (the lobby checks the choice before asking; anything else is ignored)
                let check = lobby::check(self.catalogue.as_ref(), game.choice);
                if let (Ok(check), true) = (check, revision == self.revision && game.valid(self.compat.independent)) {
                    self.offer = Offer { game, check };
                    self.lacks = None;
                    self.bump()?;
                }
            }
            Request::Lacks { revision, what } if self.driver.is_none() && seat == 1 => {
                if revision == self.revision {
                    self.lacks = Some(what);
                }
                return Ok(());
            }
            Request::Answer { id, yes, why } if seat == 1 && self.driver.is_some() => return self.answered(id, yes, why),
            Request::Edit(cmd) => {
                let d = self.driver.as_mut().ok_or("Edit before start")?;
                let result = d.apply(seat, &cmd)?;
                let accepted: Vec<bool> = result.iter().map(Result::is_ok).collect();
                if seat == self.local {
                    self.answer = Some(accepted.clone());
                    self.notice = result.iter().find_map(|r| r.err()).unwrap_or("Change applied").into();
                }
                return self.link.send(M::Decision {
                    cmd,
                    accepted,
                    prefix: d.prefix(),
                });
            }
            Request::Ready(last) => {
                self.driver
                    .as_mut()
                    .ok_or("Ready before launch")?
                    .ready(seat, last)?;
                self.link.send(M::PlanningReady { seat, last })?;
                return self.seal();
            }
            Request::Next(last) => {
                self.driver
                    .as_mut()
                    .ok_or("Continue before launch")?
                    .next_week(seat, last)?;
                self.link.send(M::Continue { seat, last })?;
                return self.reopen();
            }
            Request::Live(o) => return self.queue_live(seat, o),
            Request::Claim { manifest, gang, colour } if seat == 1 && self.resume.is_some() => {
                let c = self.resume.take().ok_or("No saved game")?;
                let h = &c.header;
                if manifest != h.manifest || gang != h.roster.gangs[1] || colour != h.roster.colours[1] || h.seats[1] == Seat::Away {
                    return Err("That player did not play this seat in the saved game".into());
                }
                return self.catch_up(Purpose::Resume);
            }
            _ => return Err("Wrong lobby phase".into()),
        }
        self.roster_to(seat == 1)
    }
    fn roster_to(&mut self, answer: bool) -> Result<(), String> {
        self.link.send(M::Roster {
            roster: self.roster,
            rule: self.rule,
            ready: self.prepared,
            revision: self.revision,
            answer,
            offer: self.offer.clone(),
        })
    }
    fn bump(&mut self) -> Result<(), String> {
        self.prepared = [false; 2];
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Too many roster edits")?;
        Ok(())
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.local != 0 || !self.connected || self.driver.is_some() || self.prepared != [true; 2] || self.lacks.is_some()
        {
            return Err("Both players must be ready".into());
        }
        self.link.send(M::Start(self.revision))?;
        self.launch()
    }
    fn launch(&mut self) -> Result<(), String> {
        self.launch_as(false)
    }
    /// Starts the offered game: its city built on this PC, the seats of the roster (`solo`: the other seat is the
    /// computer's, as it was in the game a Restart or New City replaces).
    fn launch_as(&mut self, solo: bool) -> Result<(), String> {
        if self.driver.is_some() {
            return Err("Already launched".into());
        }
        let mut encoder = canonical::Encoder::new();
        (
            (self.link.epoch(), self.revision),
            (self.roster, self.rule, START_SPEED),
            (self.compat.data, self.compat.rules),
            self.offer.game.clone(),
        )
            .encode(&mut encoder);
        let manifest = canonical::hash(encoder.finish().as_flattened());
        let city = match self.city.take() {
            Some(c) if self.city_game == self.offer.game => c,
            _ => self.template(&self.offer.game)?,
        };
        let mut d = Driver::with_rule(city, self.local, self.roster, manifest, self.rule)?;
        d.game = self.offer.game.clone();
        if solo {
            d.vacate(1)?;
        }
        self.driver = Some(d);
        if self.local == 0 {
            if !solo {
                let token = Token::new()?;
                self.token = Some(token);
                self.link.send(M::Seat(token))?;
            }
        } else {
            self.ticket(manifest)?;
        }
        self.boundary()
    }
    /// A joining PC remembers the game it played, for a later resume.
    fn ticket(&self, manifest: Hash) -> Result<(), String> {
        let Some(dir) = &self.store else { return Ok(()) };
        let i = usize::from(self.local);
        let t = super::store::Ticket { manifest, seat: self.local, gang: self.roster.gangs[i], colour: self.roster.colours[i] };
        super::store::save_ticket(dir, &t)
    }

    fn seal(&mut self) -> Result<(), String> {
        if self
            .driver
            .as_ref()
            .is_some_and(|d| d.phase == Phase::Sealed)
        {
            self.boundary()?;
        }
        Ok(())
    }
    fn reopen(&mut self) -> Result<(), String> {
        if self
            .driver
            .as_ref()
            .is_some_and(|d| d.phase == Phase::Opening)
        {
            self.queue.clear();
            self.boundary()?;
        }
        Ok(())
    }
    /// Publishes this machine's digest at a boundary (once per boundary in the trace; a repeat after a
    /// reconnect only resends it). Alone, the game agrees with itself.
    fn boundary(&mut self) -> Result<(), String> {
        let d = self.driver.as_ref().ok_or("No running game")?;
        let state = d.digest();
        let entry = (d.phase, d.prefix(), state);
        if self.trace.last() != Some(&entry) {
            self.trace.push(entry.clone());
        }
        self.progress = Instant::now();
        if self.solo() {
            self.check = Some(entry);
            return Ok(());
        }
        self.link.send(M::Boundary {
            phase: entry.0,
            prefix: entry.1,
            state,
        })
    }

    /// Everyone agreed at this boundary: the host keeps its checkpoint (and writes it at a week's start), then
    /// everyone takes the next step.
    fn agree(&mut self) -> Result<(), String> {
        let d = self.driver.as_mut().ok_or("No running game")?;
        if self.local == 0 && self.make.is_some() {
            let c = Checkpoint::take(d, &self.compat)?;
            if d.phase == Phase::Opening {
                if let Some(dir) = &self.store {
                    self.saved = Some(super::store::save(dir, &c)?);
                }
            }
            self.agreed = Some((c, d.log.len(), d.played.len()));
        }
        d.pass()?;
        if d.phase == Phase::Running {
            // Reset with Driver::done, not on opening. Resuming or reconnecting during
            // planning restores the previous week's count even after a normal opening.
            self.acked = 0;
            self.reported = 0;
            self.sent_check = 0;
            self.window_check = None;
        }
        self.progress = Instant::now();
        Ok(())
    }

    /// The games differ. Without a common checkpoint, a source for a fresh session or recoveries left, play
    /// ends with the difference.
    fn desync(&mut self, why: String) -> Result<(), String> {
        if self.make.is_none() || self.recoveries >= RECOVERIES || self.solo() || self.away.is_some() {
            return Err(why);
        }
        if self.recovery.is_some() {
            return Ok(());
        }
        self.recoveries += 1;
        self.drop_proposal();
        self.notice = "The games differ. Rebuilding both from the last agreed point...".into();
        self.recovery = Some(Recovery { purpose: Purpose::Recover, own: None, other: None, rebuilt: None });
        self.progress = Instant::now();
        if self.local == 0 {
            let blob = self.blob().map_err(|e| format!("{why}; {e}"))?;
            self.send_transfer(Purpose::Recover, &blob)?;
            // Rebuilt here once the transfer is out, so both machines rebuild at the same time.
            self.own_rebuild = Some(blob);
            Ok(())
        } else {
            self.link.send(M::Differs)
        }
    }

    /// The last agreed checkpoint and what happened since.
    fn blob(&self) -> Result<Vec<u8>, String> {
        let (c, log, played) = self.agreed.as_ref().ok_or("no common checkpoint")?;
        let d = self.driver.as_ref().ok_or("No running game")?;
        let tail = d.tail(*log, *played)?;
        let mut out = canonical::Encoder::capturing(false);
        (c.to_bytes(), tail).encode(&mut out);
        Ok(out.finish_with_bytes().1)
    }

    fn send_transfer(&mut self, purpose: Purpose, blob: &[u8]) -> Result<(), String> {
        let hash = canonical::hash(blob);
        self.link.send(M::Transfer { purpose, length: blob.len() as u64, hash })?;
        let mut chunks: std::collections::VecDeque<Vec<u8>> =
            blob.chunks(super::transport::CHUNK).map(<[u8]>::to_vec).collect();
        if std::mem::take(&mut self.damage_next) {
            if let Some(c) = chunks.back_mut() {
                let n = c.len() - 1;
                c[n] ^= 1;
            }
        }
        self.outgoing = chunks;
        Ok(())
    }

    /// Rebuilds the sent game in a fresh session, apart from the running one, and replays to the same point.
    fn rebuild(&mut self, purpose: Purpose, blob: &[u8]) -> Result<(), String> {
        let (bytes, tail) = canonical::decode_all::<(Vec<u8>, Tail)>(blob).map_err(|_| "Damaged checkpoint")?;
        let c = Checkpoint::parse(&bytes)?;
        // A recovery or reconnect may only go back to a state this machine computed itself at a boundary.
        if purpose != Purpose::Resume && !self.trace.iter().any(|t| t.2 == c.header.digest) {
            return Err("The checkpoint is not one this game agreed".into());
        }
        let loading = match &self.accepted {
            Some(Proposal::Load { manifest, .. }) => Some(*manifest),
            _ => None,
        };
        if purpose == Purpose::Resume
            && ((self.driver.is_some() && loading.is_none())
                || loading.is_some_and(|m| m != c.header.manifest)
                || c.header.roster != self.roster
                || c.header.seats[usize::from(self.local)] == Seat::Away)
        {
            return Err("The saved game does not match this player".into());
        }
        if self.local == 0 && purpose != Purpose::Recover {
            return Err("Unexpected rebuild".into());
        }
        if self.make.is_none() {
            return Err("Rebuilding needs the scenario".into());
        }
        let mut d = c.restore(self.template(&c.header.game)?, self.local, &self.compat)?;
        let replayed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.replay(&tail).map(|()| d)));
        let d = match replayed {
            Ok(r) => r?,
            Err(_) => return Err("Damaged checkpoint".into()),
        };
        let digest = d.digest();
        let r = self.recovery.as_mut().ok_or("No recovery under way")?;
        r.own = Some(digest);
        r.rebuilt = Some(d);
        if self.local == 1 {
            if purpose == Purpose::Resume {
                self.ticket(c.header.manifest)?;
            }
            self.link.send(M::Replayed(digest))?;
        }
        self.progress = Instant::now();
        self.verdict()
    }

    /// The host has both results: agree or end. The client acts on the host's verdict.
    fn verdict(&mut self) -> Result<(), String> {
        if self.local != 0 {
            return Ok(());
        }
        let Some(r) = &self.recovery else { return Ok(()) };
        let (Some(own), Some(other)) = (r.own, r.other) else { return Ok(()) };
        if own != other {
            return Err(format!(
                "The games still differ after rebuilding ({}). Play stopped; the saved checkpoints are unchanged.",
                canonical::differences(&own, &other).join(", ")
            ));
        }
        let r = self.recovery.take().unwrap();
        self.link.send(M::Resynced)?;
        self.resynced(r)
    }

    /// Continue from the agreed game: the rebuilt one after a difference, the host's own after a reconnect.
    fn resynced(&mut self, r: Recovery) -> Result<(), String> {
        self.check = None;
        self.window_check = None;
        self.pending = false;
        self.submitted = None;
        self.progress = Instant::now();
        let recover = r.purpose == Purpose::Recover;
        if recover || self.local == 1 {
            let d = r.rebuilt.ok_or("No rebuilt game")?;
            if recover {
                // The trace keeps the agreed state of this boundary, not the differing one.
                if let Some(last) = self.trace.last_mut().filter(|t| t.0 == d.phase && t.1 == d.prefix()) {
                    *last = (d.phase, d.prefix(), d.digest());
                }
            }
            self.offer.game = d.game.clone();
            self.driver = Some(d);
            self.city = None;
            self.rebuilt += 1;
        }
        let loaded = std::mem::take(&mut self.loaded);
        if loaded && self.local == 1 {
            self.generation += 1;
        }
        self.accepted = None;
        let d = self.driver.as_ref().ok_or("No running game")?;
        let (week, done, phase) = (d.s.shown_week(), d.done, d.phase);
        let other = 1 - self.local;
        let issued = d.live_issued(other);
        let mine = d.live_issued(self.local);
        // Live requests are numbered per week from the week's street time; before it, the next request starts
        // a new count on both sides (week 0 never matches).
        let running = phase == Phase::Running;
        if self.local == 0 {
            // Every machine now stands at the host's window count.
            self.acked = done;
            if !recover {
                // Live requests lost with the old connection are not counted; numbering restarts after the
                // last one in a granted window.
                self.queue.retain(|o| o.seat != other);
                self.admitted[usize::from(other)] = issued;
                self.admitted_week = if running { week } else { 0 };
            }
        } else {
            self.reported = done;
            if !recover || self.lweek != week || !running {
                self.lweek = if running { week } else { 0 };
                self.lnext = mine;
            }
            self.outstanding = if running { self.lnext.saturating_sub(mine) as usize } else { 0 };
        }
        self.notice = match r.purpose {
            Purpose::Recover => "Recovered: both games match again.",
            Purpose::Resume if loaded => "Checkpoint loaded on both PCs.",
            Purpose::Resume => "Saved game resumed.",
            Purpose::Rejoin => "Reconnected.",
        }
        .into();
        if loaded {
            self.said = Some(self.notice.clone());
        }
        if matches!(phase, Phase::Opening | Phase::Sealed | Phase::End) {
            if recover {
                // Both rebuilt games agreed here.
                if let Some(entry) = self.trace.last().cloned() {
                    if entry.0 != phase || entry.1 != self.driver.as_ref().unwrap().prefix() {
                        let d = self.driver.as_ref().unwrap();
                        self.trace.push((d.phase, d.prefix(), d.digest()));
                    }
                }
                return self.agree();
            }
            self.boundary()?;
        }
        Ok(())
    }

    /// Host: a reconnect or a resume. The seat's token is replaced, then the player catches up from the last
    /// agreed checkpoint and the commands since.
    fn catch_up(&mut self, purpose: Purpose) -> Result<(), String> {
        let token = Token::new()?;
        self.token = Some(token);
        self.link.send(M::Seat(token))?;
        let blob = self.blob()?;
        let live = self.driver.as_ref().ok_or("No running game")?.digest();
        self.recovery = Some(Recovery { purpose, own: Some(live), other: None, rebuilt: None });
        self.progress = Instant::now();
        self.send_transfer(purpose, &blob)
    }

    /// Host: the reconnecting player's connection, already admitted with the seat's token.
    pub fn rejoin(&mut self, connection: Connection) -> Result<(), String> {
        if self.local != 0 || self.away.is_none() || connection.seat != 1 || self.driver.is_none() {
            return Err("No seat is waiting".into());
        }
        self.link = connection.link;
        self.link.send(M::Hello(self.compat.clone()))?;
        self.connected = false;
        self.away = None;
        self.check = None;
        self.incoming = None;
        self.outgoing.clear();
        self.recovery = Some(Recovery { purpose: Purpose::Rejoin, own: None, other: None, rebuilt: None });
        self.progress = Instant::now();
        Ok(())
    }

    /// Client: a new connection to the same host and session, presenting our token.
    pub fn reconnect(&mut self, connection: Connection) -> Result<(), String> {
        if self.local != 1 || self.away.is_none() || self.driver.is_none() {
            return Err("Nothing to reconnect".into());
        }
        self.link = connection.link;
        self.connected = false;
        self.away = None;
        self.pending = false;
        self.submitted = None;
        self.check = None;
        self.window_check = None;
        self.incoming = None;
        self.recovery = Some(Recovery { purpose: Purpose::Rejoin, own: None, other: None, rebuilt: None });
        self.progress = Instant::now();
        Ok(())
    }

    /// Host, with the lost player gone: the computer plays their gang from now on, and the seat can no longer
    /// be reclaimed. The host plays on alone.
    pub fn hand_over(&mut self) -> Result<(), String> {
        if self.local != 0 || self.away.is_none() {
            return Err("No seat is waiting".into());
        }
        let d = self.driver.as_mut().ok_or("No running game")?;
        let before = d.phase;
        d.vacate(1)?;
        let after = d.phase;
        self.token = None;
        self.away = None;
        self.recovery = None;
        self.outgoing.clear();
        self.check = None;
        self.queue.retain(|o| o.seat != 1);
        self.notice = "The computer now plays the other gang.".into();
        if before == Phase::Results && after == Phase::Opening {
            return self.reopen();
        }
        if matches!(after, Phase::Opening | Phase::Sealed | Phase::End) {
            self.boundary()?;
        }
        Ok(())
    }

    /// Test hook: the connection breaks here, as a lost cable would.
    pub fn drop_link(&mut self) {
        if let Err(e) = self.lost("Connection lost: test".into()) {
            self.notice = e;
        }
    }

    /// The connection failed. Before launch, after the game, or without recovery, play ends; otherwise the game
    /// waits for the player to come back.
    fn lost(&mut self, why: String) -> Result<(), String> {
        let launched = self.driver.as_ref().is_some_and(|d| d.phase != Phase::Over) && self.resume.is_none();
        if !launched || self.make.is_none() || self.solo() || (self.local == 1 && self.token.is_none()) {
            return Err(why);
        }
        if self.local == 1 && self.recovery.as_ref().is_some_and(|r| r.purpose == Purpose::Recover) {
            return Err(why);
        }
        self.link = Box::new(Closed(self.link.epoch()));
        self.away = Some(Instant::now());
        self.drop_proposal();
        self.recovery = None;
        self.own_rebuild = None;
        self.outgoing.clear();
        self.incoming = None;
        self.pending = false;
        self.submitted = None;
        self.notice = if self.local == 0 {
            "The other player's connection was lost. Their seat is kept for them.".into()
        } else {
            format!("Connection to the host lost ({why}). Reconnect to continue.")
        };
        Ok(())
    }

    /// Host: asks the other player to agree to replacing the game (the organiser's Load, Restart or New City).
    /// Returns the line for the organiser. Alone (the computer plays the other gang) it happens at once.
    pub fn propose(&mut self, ask: Ask) -> Result<String, String> {
        if self.local != 0 {
            return Err("Only the host can do this in a multiplayer game. Ask the host.".into());
        }
        let solo = self.solo();
        let d = self.driver.as_ref().ok_or("No running game")?;
        if d.phase != Phase::Planning || self.recovery.is_some() || self.away.is_some() || !self.connected {
            return Err("Wait for the planning phase.".into());
        }
        if self.proposal.is_some() {
            return Err("Still waiting for the other player's answer.".into());
        }
        let what = match ask {
            Ask::Restart => Proposal::Restart,
            Ask::NewCity => {
                // a seed that builds a city here (in Independent mode one that passes the city checks)
                let huge = self.offer.game.huge();
                let mut last = String::new();
                let mut found = None;
                for n in 0..12 {
                    let game = Game { choice: Choice::City { seed: lobby::random_seed(n), huge }, rules: self.offer.game.rules.clone() };
                    match self.template(&game) {
                        Ok(city) => {
                            found = Some((game, city));
                            break;
                        }
                        Err(e) => last = e,
                    }
                }
                let (game, city) = found.ok_or(last)?;
                let check = lobby::check(self.catalogue.as_ref(), game.choice).map_err(|m| lobby::missing_text(m, false).to_string())?;
                self.next_city = Some((game.clone(), city));
                Proposal::NewCity { offer: Offer { game, check } }
            }
            Ask::Load(path) => {
                let c = super::store::load(&path)?;
                let h = &c.header;
                if h.seats[1] == Seat::Away && !solo {
                    return Err("In that checkpoint the computer plays the other gang. Resume it from the Multiplayer menu.".into());
                }
                if h.seats[1] != Seat::Away && solo {
                    return Err("That checkpoint needs the other player. Resume it from the Multiplayer menu.".into());
                }
                let d = c.restore(self.template(&h.game)?, 0, &self.compat)?;
                let check = lobby::check(self.catalogue.as_ref(), h.game.choice).map_err(|_| "This PC no longer has that checkpoint's scenario")?;
                let what = Proposal::Load { manifest: h.manifest, week: h.week, roster: h.roster, offer: Offer { game: h.game.clone(), check } };
                self.loading = Some((c, d));
                what
            }
        };
        if solo {
            self.carry_out(what)?;
            return Ok(self.notice.clone());
        }
        self.proposals += 1;
        let id = self.proposals;
        self.link.send(M::Propose { id, what: what.clone() })?;
        self.proposal = Some((id, what));
        Ok("Asking the other player to agree...".into())
    }

    /// Client: the host's proposal arrived. One this PC cannot carry out is refused at once, saying why.
    fn asked(&mut self, id: u32, what: Proposal) -> Result<(), String> {
        let cat = self.catalogue.as_ref();
        let independent = self.compat.independent;
        let refuse = match &what {
            Proposal::Restart => None,
            Proposal::NewCity { offer } => {
                if !offer.game.valid(independent) || !matches!(offer.game.choice, Choice::City { .. }) {
                    return Err("Invalid proposal".into());
                }
                lobby::has(cat, offer).err().map(|_| Refusal::Missing)
            }
            Proposal::Load { manifest, roster, offer, .. } => {
                if !roster.valid() || !offer.game.valid(independent) {
                    return Err("Invalid proposal".into());
                }
                let mine = self.store.as_ref().and_then(|dir| super::store::find_ticket(dir, manifest)).filter(|t| {
                    t.seat == 1 && t.gang == roster.gangs[1] && t.colour == roster.colours[1]
                });
                if mine.is_none() {
                    Some(Refusal::NotTheirGame)
                } else {
                    lobby::has(cat, offer).err().map(|_| Refusal::Missing)
                }
            }
        };
        let question = what.question(cat);
        if let Some(why) = refuse {
            self.link.send(M::Request(Request::Answer { id, yes: false, why }))?;
            self.say(format!("{question} {}", why.own_text()));
            return Ok(());
        }
        self.say(format!("{question} Y: agree. N: refuse."));
        self.proposal = Some((id, what));
        Ok(())
    }

    /// Client: the player's answer to the host's proposal.
    pub fn answer(&mut self, yes: bool) -> Result<(), String> {
        if self.local != 1 || !self.connected || self.recovery.is_some() {
            return Err("Nothing to answer".into());
        }
        let (id, what) = self.proposal.take().ok_or("Nothing to answer")?;
        self.link.send(M::Request(Request::Answer { id, yes, why: Refusal::No }))?;
        if yes {
            self.accepted = Some(what);
            self.say("Agreed. Waiting for the host...");
        } else {
            self.say("You said no. The game goes on.");
        }
        Ok(())
    }

    /// Host: the other player's answer.
    fn answered(&mut self, id: u32, yes: bool, why: Refusal) -> Result<(), String> {
        let Some((_, what)) = self.proposal.take_if(|p| p.0 == id) else {
            // an answer to a proposal that was dropped (a recovery or a lost connection in between)
            return Ok(());
        };
        if !yes {
            self.loading = None;
            self.next_city = None;
            self.say(why.text());
            return Ok(());
        }
        let planning = self.driver.as_ref().is_some_and(|d| d.phase == Phase::Planning);
        if !planning || self.recovery.is_some() || self.away.is_some() {
            self.loading = None;
            self.next_city = None;
            self.say("Too late: the week had already started.");
            return self.link.send(M::Withdrawn { id });
        }
        self.carry_out(what)
    }

    /// Host: both agreed (or the host plays alone): the game is replaced.
    fn carry_out(&mut self, what: Proposal) -> Result<(), String> {
        match what {
            Proposal::Restart => {
                let game = self.offer.game.clone();
                self.link.send(M::Relaunch { game: game.clone(), revision: self.revision.saturating_add(1) })?;
                self.relaunch(game, None)?;
                self.say("The game restarted on both PCs.");
            }
            Proposal::NewCity { offer } => {
                let city = self.next_city.take().filter(|(g, _)| *g == offer.game).map(|(_, c)| c);
                self.link.send(M::Relaunch { game: offer.game.clone(), revision: self.revision.saturating_add(1) })?;
                self.relaunch(offer.game, city)?;
                self.say("A new city started on both PCs.");
            }
            Proposal::Load { .. } => {
                let (c, d) = self.loading.take().ok_or("No checkpoint to load")?;
                let solo = self.solo();
                self.reset_game();
                self.roster = d.roster;
                self.rule = d.rule;
                self.offer.game = d.game.clone();
                self.agreed = Some((c, d.log.len(), d.played.len()));
                self.driver = Some(d);
                self.city = None;
                self.generation += 1;
                self.say("Checkpoint loaded.");
                if solo {
                    return self.boundary();
                }
                self.loaded = true;
                return self.catch_up(Purpose::Resume);
            }
        }
        Ok(())
    }

    /// A fresh start of `game` in this session with the same seats (Restart and New City).
    fn relaunch(&mut self, game: Game, city: Option<Session>) -> Result<(), String> {
        let solo = self.solo();
        self.reset_game();
        self.revision = self.revision.checked_add(1).ok_or("Too many games in one session")?;
        self.city = None;
        if let Some(c) = city {
            self.city = Some(c);
            self.city_game = game.clone();
        }
        self.offer = Offer { check: lobby::check(self.catalogue.as_ref(), game.choice).unwrap_or(self.offer.check), game };
        self.driver = None;
        self.generation += 1;
        self.launch_as(solo)
    }

    /// Everything that belongs to the game being replaced.
    fn reset_game(&mut self) {
        self.check = None;
        self.window_check = None;
        self.trace.clear();
        self.agreed = None;
        self.acked = 0;
        self.reported = 0;
        self.sent_check = 0;
        self.last_grant = None;
        self.queue.clear();
        self.admitted = [0; SEATS];
        self.admitted_week = 0;
        self.lnext = 0;
        self.lweek = 0;
        self.outstanding = 0;
        self.submitted = None;
        self.pending = false;
        self.answer = None;
        self.incoming = None;
        self.outgoing.clear();
        self.recovery = None;
        self.own_rebuild = None;
        self.recoveries = 0;
        self.drop_proposal();
    }
    /// A notice the game window also shows on its banner.
    fn say(&mut self, text: impl Into<String>) {
        self.notice = text.into();
        self.said = Some(self.notice.clone());
    }

    /// An open proposal ends (the game it was about is being replaced or rebuilt, or the link is gone).
    fn drop_proposal(&mut self) {
        self.proposal = None;
        self.accepted = None;
        self.loaded = false;
        self.loading = None;
        self.next_city = None;
    }

    fn accept(&mut self, m: M) -> Result<(), String> {
        if !self.connected {
            let M::Hello(other) = m else {
                return Err("Expected compatibility handshake".into());
            };
            if self.local == 1 {
                self.link.send(M::Hello(self.compat.clone()))?;
                self.link.flush()?;
            }
            self.compat.check(&other)?;
            self.connected = true;
            self.progress = Instant::now();
            if self.local == 0 {
                if self.recovery.as_ref().is_some_and(|r| r.purpose == Purpose::Rejoin) {
                    self.recovery = None;
                    self.catch_up(Purpose::Rejoin)?;
                } else if let Some(c) = &self.resume {
                    let h = &c.header;
                    let vacated = [h.seats[0] == Seat::Away, h.seats[1] == Seat::Away];
                    self.link.send(M::Resume { manifest: h.manifest, roster: h.roster, vacated })?;
                } else if self.driver.is_none() {
                    // the lobby as it stands, the host's choice of game included
                    self.roster_to(false)?;
                }
            }
            return Ok(());
        }
        let recovering = self.recovery.is_some();
        match m {
            M::Ping => Ok(()),
            M::Probe(n) => self.link.send(M::Echo(n)),
            M::Echo(n) if self.local == 0 => {
                if let Some((_, at, answered)) = self.probe.as_mut().filter(|p| p.0 == n && !p.2) {
                    *answered = true;
                    let r = at.elapsed();
                    self.sample(r);
                }
                Ok(())
            }
            // Live requests still queue during a recovery: the queue is not part of either game.
            M::Request(Request::Live(o)) if self.local == 0 => self.queue_live(1, o),
            // Anything else sent before a recovery started is superseded by the rebuilt game.
            M::Request(_) | M::Reached(_) | M::Differs if self.local == 0 && recovering => Ok(()),
            M::Grant(_) | M::Check { .. } | M::Decision { .. } | M::PlanningReady { .. } | M::Continue { .. } | M::Dropped { .. }
            | M::Propose { .. } | M::Withdrawn { .. }
                if self.local == 1 && recovering =>
            {
                Ok(())
            }
            M::Boundary { .. } if recovering => Ok(()),
            M::Differs if self.local == 0 => self.desync("The other game differs from a window check".into()),
            M::Request(r) if self.local == 0 => self.order(1, r),
            M::Roster {
                roster,
                rule,
                ready,
                revision,
                answer,
                offer,
            } if self.local == 1 && self.driver.is_none() => {
                let first = !self.seen && !answer;
                if !roster.valid()
                    || !offer.game.valid(self.compat.independent)
                    || (!first && revision < self.revision)
                    || (!first && revision > self.revision.saturating_add(1))
                    || (!first && revision == self.revision && (roster != self.roster || rule != self.rule || offer != self.offer))
                    || (!first && revision != self.revision && ready != [false; 2])
                    || (answer && !self.pending)
                {
                    return Err("Invalid lobby update".into());
                }
                self.seen = true;
                self.roster = roster;
                self.rule = rule;
                self.prepared = ready;
                self.revision = revision;
                self.offer = offer;
                self.lacks = lobby::has(self.catalogue.as_ref(), &self.offer).err();
                if answer {
                    self.pending = false;
                }
                // the host shows that this PC lacks its choice (once per revision)
                if let Some(what) = self.lacks.filter(|_| self.lacks_told != Some(revision)) {
                    self.lacks_told = Some(revision);
                    self.link.send(M::Request(Request::Lacks { revision, what }))?;
                }
                Ok(())
            }
            M::Propose { id, what } if self.local == 1 && self.driver.is_some() && self.proposal.is_none() && self.accepted.is_none() => {
                self.asked(id, what)
            }
            M::Withdrawn { id } if self.local == 1 => {
                if self.proposal.as_ref().is_some_and(|p| p.0 == id) || self.accepted.is_some() {
                    self.proposal = None;
                    self.accepted = None;
                    self.say("The host's request no longer applies: the week had started.");
                }
                Ok(())
            }
            M::Relaunch { game, revision } if self.local == 1 && self.driver.is_some() && revision == self.revision.saturating_add(1) => {
                let agreed = match &self.accepted {
                    Some(Proposal::Restart) => game == self.offer.game,
                    Some(Proposal::NewCity { offer }) => game == offer.game,
                    _ => false,
                };
                if !agreed {
                    return Err("Unrequested new game".into());
                }
                let restart = matches!(self.accepted, Some(Proposal::Restart));
                self.relaunch(game, None)?;
                self.say(if restart { "The game restarted on both PCs." } else { "A new city started on both PCs." });
                Ok(())
            }
            M::Start(rev)
                if self.local == 1
                    && rev == self.revision
                    && self.prepared == [true; 2]
                    && !self.pending =>
            {
                self.launch()
            }
            M::Decision {
                cmd,
                accepted,
                prefix,
            } if self.local == 1 => {
                let d = self.driver.as_mut().ok_or("Order before start")?;
                if cmd.seat == 1 && self.submitted.as_ref() != Some(&cmd) {
                    return Err("Unrequested order".into());
                }
                let result = d.apply(cmd.seat, &cmd)?;
                let mine: Vec<bool> = result.iter().map(Result::is_ok).collect();
                if accepted != mine || prefix != d.prefix() {
                    return Err("Different planning decisions".into());
                }
                if cmd.seat == 1 {
                    self.pending = false;
                    self.submitted = None;
                    self.answer = Some(mine);
                    self.notice = result.iter().find_map(|r| r.err()).unwrap_or("Change applied").into();
                }
                Ok(())
            }
            M::PlanningReady { seat, last } if self.local == 1 => {
                if seat == 1 && (!self.pending || self.submitted.is_some()) {
                    return Err("Unrequested Ready".into());
                }
                self.driver
                    .as_mut()
                    .ok_or("Ready before start")?
                    .ready(seat, last)?;
                if seat == 1 {
                    self.pending = false;
                }
                self.seal()
            }
            M::Continue { seat, last } if self.local == 1 => {
                if seat == 1 && (!self.pending || self.submitted.is_some()) {
                    return Err("Unrequested Continue".into());
                }
                self.driver
                    .as_mut()
                    .ok_or("Continue before start")?
                    .next_week(seat, last)?;
                if seat == 1 {
                    self.pending = false;
                }
                self.reopen()
            }
            M::Boundary {
                phase,
                prefix,
                state,
            } if self.check.is_none() => {
                let d = self.driver.as_ref().ok_or("Boundary before start")?;
                let ahead = (d.phase == Phase::Running && phase == Phase::End)
                    || (d.phase == Phase::Results && phase == Phase::Opening)
                    || (d.phase == Phase::Planning && phase == Phase::Sealed);
                if phase != d.phase && !ahead {
                    return Err("Unexpected comparison".into());
                }
                if !matches!(phase, Phase::Opening | Phase::Sealed | Phase::End) {
                    return Err("Invalid boundary".into());
                }
                self.check = Some((phase, prefix, state));
                Ok(())
            }
            M::Dropped { seq } if self.local == 1 && seq <= self.lnext => {
                self.outstanding = self.outstanding.saturating_sub(1);
                self.notice = "Too late for this week".into();
                Ok(())
            }
            M::Grant(b) if self.local == 1 => {
                let mine = b.orders.iter().filter(|o| o.seat == self.local).count();
                self.driver
                    .as_mut()
                    .ok_or("Grant before start")?
                    .grant(b)?;
                self.outstanding = self.outstanding.saturating_sub(mine);
                self.progress = Instant::now();
                Ok(())
            }
            M::Check { window, state } if self.local == 1 && self.window_check.is_none() => {
                let d = self.driver.as_ref().ok_or("Check before start")?;
                if d.phase != Phase::Running || window < d.done || window > d.granted {
                    return Err("Unexpected window check".into());
                }
                self.window_check = Some((window, state));
                Ok(())
            }
            M::Reached(n) if self.local == 0 => {
                let d = self.driver.as_ref().ok_or("Progress before start")?;
                if !matches!(d.phase, Phase::Running | Phase::End) || n > d.granted || n <= self.acked {
                    return Err("Unexpected tick acknowledgement".into());
                }
                self.acked = n;
                self.progress = Instant::now();
                Ok(())
            }
            M::Resume { manifest, roster, vacated } if self.local == 1 && self.driver.is_none() && !recovering => {
                if !roster.valid() || vacated[1] {
                    return Err("Invalid saved game".into());
                }
                let dir = self.store.as_ref().ok_or("This PC keeps no multiplayer games")?;
                let t = super::store::find_ticket(dir, &manifest)
                    .filter(|t| t.seat == 1 && t.gang == roster.gangs[1] && t.colour == roster.colours[1])
                    .ok_or("This PC did not play that seat in the saved game")?;
                self.roster = roster;
                self.recovery = Some(Recovery { purpose: Purpose::Resume, own: None, other: None, rebuilt: None });
                self.link.send(M::Request(Request::Claim { manifest, gang: t.gang, colour: t.colour }))
            }
            M::Seat(token) if self.local == 1 => {
                self.token = Some(token);
                Ok(())
            }
            M::Transfer { purpose, length, hash } if self.local == 1 && self.incoming.is_none() => {
                let expected = self.recovery.as_ref().map(|r| r.purpose);
                // An agreed Load arrives as a resumed game.
                let load = match (&self.accepted, purpose, expected) {
                    (Some(Proposal::Load { roster, .. }), Purpose::Resume, None) => Some(*roster),
                    _ => None,
                };
                // A recovery may start from either side's difference; the host can start one while we still wait.
                let allowed = match purpose {
                    Purpose::Recover => self.driver.is_some() && matches!(expected, None | Some(Purpose::Recover)),
                    p => expected == Some(p) || load.is_some(),
                };
                if !allowed || length == 0 || length > MAX_TRANSFER {
                    return Err("Unexpected checkpoint transfer".into());
                }
                if let Some(roster) = load {
                    self.roster = roster;
                    self.loaded = true;
                    self.trace.clear();
                    self.check = None;
                    self.window_check = None;
                    self.recovery = Some(Recovery { purpose, own: None, other: None, rebuilt: None });
                } else if expected.is_none() {
                    if self.recoveries >= RECOVERIES || self.make.is_none() {
                        return Err("Too many recoveries".into());
                    }
                    self.recoveries += 1;
                    self.recovery = Some(Recovery { purpose, own: None, other: None, rebuilt: None });
                }
                // Grown as chunks arrive; the length was bounded above.
                self.incoming = Some(Incoming { purpose, length, hash, bytes: Vec::new() });
                self.progress = Instant::now();
                Ok(())
            }
            M::Chunk(bytes) if self.incoming.is_some() => {
                let inc = self.incoming.as_mut().unwrap();
                if bytes.is_empty() || inc.bytes.len() as u64 + bytes.len() as u64 > inc.length {
                    return Err("Damaged checkpoint transfer".into());
                }
                inc.bytes.extend_from_slice(&bytes);
                self.progress = Instant::now();
                if inc.bytes.len() as u64 == inc.length {
                    let inc = self.incoming.take().unwrap();
                    if canonical::hash(&inc.bytes) != inc.hash {
                        return Err("Damaged checkpoint transfer".into());
                    }
                    self.rebuild(inc.purpose, &inc.bytes)?;
                }
                Ok(())
            }
            M::Replayed(state) if self.local == 0 && self.recovery.as_ref().is_some_and(|r| r.other.is_none()) => {
                self.recovery.as_mut().unwrap().other = Some(state);
                self.verdict()
            }
            M::Resynced if self.local == 1 && self.recovery.as_ref().is_some_and(|r| r.own.is_some()) => {
                let r = self.recovery.take().unwrap();
                self.resynced(r)
            }
            _ => Err("Unexpected network message".into()),
        }
    }

    fn settle(&mut self, drained: bool) -> Result<(), String> {
        if self.recovery.is_some() {
            return Ok(());
        }
        let solo = self.solo();
        if let (Some(d), Some((phase, prefix, state))) = (self.driver.as_ref(), self.check.clone()) {
            if phase == d.phase && (drained || solo) {
                self.check = None;
                return match d.check(prefix, &state) {
                    Ok(()) => self.agree(),
                    Err(e) => self.desync(e),
                };
            }
        }
        Ok(())
    }

    /// A network pump never grants speculative ticks. Poll even when the window loses focus. `budget` is the
    /// number of ticks this machine may run now (its own pacing). A lost connection leaves the game waiting
    /// ([`Self::away`]); a difference starts a recovery.
    pub fn pump(&mut self, budget: u64) -> Result<(), String> {
        match self.pump_once(budget) {
            Err(e) if super::transport::link_failed(&e) => self.lost(e),
            Err(e) if e.starts_with(WINDOW_DESYNC) && self.local == 1 => self.desync(e),
            r => r,
        }
    }
    fn pump_once(&mut self, budget: u64) -> Result<(), String> {
        let drained = self.link.flush()?;
        if drained && !self.outgoing.is_empty() && self.batch.elapsed() >= BATCH_GAP {
            for _ in 0..BATCH {
                let Some(c) = self.outgoing.pop_front() else { break };
                self.link.send(M::Chunk(c))?;
            }
            self.batch = Instant::now();
            // The previous batch drained. This is progress for the sender
            // just as receiving chunks is for the other side.
            self.progress = self.batch;
        }
        if self.connected && self.ping.elapsed() >= Duration::from_secs(4) {
            self.link.send(M::Ping)?;
            self.ping = Instant::now();
        }
        // one probe a second, answered or not (never one per echo: that would race at the loops' speed)
        if self.local == 0 && self.connected && !self.solo() && self.probe.is_none_or(|(_, at, _)| at.elapsed() >= PROBE_EVERY) {
            self.probes += 1;
            self.link.send(M::Probe(self.probes))?;
            self.probe = Some((self.probes, Instant::now(), false));
        }
        // Settle a stored comparison before reading on: the peer's next message may already
        // belong to the next phase. While it waits, leave further messages unread.
        self.settle(drained)?;
        for _ in 0..64 {
            if self.check.is_some() && self.recovery.is_none() {
                break;
            }
            match self.link.receive()? {
                Some(m) => self.accept(m)?,
                None => break,
            }
            // (a message may have sent this machine's own boundary: compare only once that is out)
            let drained = self.link.flush()?;
            self.settle(drained)?;
        }
        if self.recovery.is_some() {
            if self.outgoing.is_empty() && self.link.flush()? {
                if let Some(blob) = self.own_rebuild.take() {
                    self.rebuild(Purpose::Recover, &blob)?;
                }
            }
            if self.progress.elapsed() > Duration::from_secs(120) {
                return Err("Peer stopped responding".into());
            }
            return Ok(());
        }
        if self.away.is_some() {
            // Nothing runs until the player is back or the computer takes the gang.
            return Ok(());
        }
        if self.solo() {
            self.acked = self.driver.as_ref().map_or(0, |d| d.done);
        }
        let mut ended = false;
        let lead = self.lead();
        if let Some(d) = self.driver.as_mut() {
            if d.phase != Phase::Running {
                self.last_grant = None;
            }
            if d.phase == Phase::Running {
                let paused = d.paused.iter().any(|&p| p);
                if self.local == 0 && d.can_grant(self.acked, lead) && (!paused || !self.queue.is_empty()) {
                    // this machine's own pace: the time from one grant to the next when nothing held it back
                    let now = Instant::now();
                    if let (Some(last), false, false) = (self.last_grant, self.held, paused) {
                        let t = now - last;
                        self.pace = Some(self.pace.map_or(t, |p| p * 7 / 8 + t / 8));
                    }
                    self.last_grant = Some(now);
                    self.held = false;
                    let take = self.queue.len().min(QUEUE * SEATS);
                    let orders: Vec<Order> = self.queue.drain(..take).collect();
                    let mine = orders.iter().filter(|o| o.seat == 0).count();
                    let b = d.batch(orders);
                    d.grant(b.clone())?;
                    self.outstanding = self.outstanding.saturating_sub(mine);
                    self.link.send(M::Grant(b))?;
                } else if self.local == 0 && d.done == d.granted {
                    // waiting for the other seat or a paused clock: not this machine's pace
                    self.held = true;
                }
                let host = self.local == 0;
                let (sent, check, checks) = (&mut self.sent_check, &mut self.window_check, &mut self.window_checks);
                let mut out = None;
                d.advance(budget, |d| {
                    if host {
                        if d.done > 0 && d.done % CHECK_EVERY == 0 && *sent != d.done {
                            *sent = d.done;
                            out = Some((d.done, d.digest()));
                        }
                    } else if let Some((w, state)) = check {
                        if *w == d.done {
                            let diff = canonical::differences(&d.digest(), state);
                            if !diff.is_empty() {
                                return Err(format!("Desync at Running window {}: {}", d.done, diff.join(", ")));
                            }
                            *checks += 1;
                            *check = None;
                        } else if *w > d.done {
                            return Ok(true);
                        }
                    }
                    Ok(true)
                })?;
                if let Some((window, state)) = out {
                    self.window_checks += 1;
                    self.link.send(M::Check { window, state })?;
                }
                if self.local == 1 && d.done > self.reported {
                    self.reported = d.done;
                    self.link.send(M::Reached(d.done))?;
                }
                // Only this advance can cross from Running to End. A resume before
                // Running must not suppress publication of the new week's boundary.
                ended = d.phase == Phase::End;
            }
        }
        if ended {
            self.queue.clear();
            self.outstanding = 0;
            self.boundary()?;
        }
        let waiting = self.driver.as_ref().is_some_and(|d| matches!(d.phase, Phase::Opening | Phase::Sealed | Phase::End));
        if !self.solo() && (!self.connected || (self.pending && self.local == 1) || waiting) && self.progress.elapsed() > Duration::from_secs(60) {
            return Err("Peer stopped responding".into());
        }
        self.link.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
