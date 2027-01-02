// SPDX-License-Identifier: GPL-3.0-or-later
//! The multiplayer lobby: host, find or join, then gangs, colours, the speed rule and the host's choice of game (a
//! scenario or a generated city) with the host's Game Rules. When the host starts, the game leaves the menu for
//! the ordinary organiser and street view on the shared session (multiplayer/game.rs).
//!
//! Every connection is encrypted (multiplayer/secure.rs). The host's page shows a short join code for the LAN and
//! offers the whole invitation (address, host key and a single-use secret) to copy for internet play. The joining
//! player pastes the invitation, or types the host's address and the code. The host keeps listening until a
//! player with a valid invitation passes the compatibility check.
use super::{Act, Menu, Page, BIG};
use crate::multiplayer::secure::{self, Invitation, Key};
use crate::multiplayer::lobby::{self, Catalogue, Choice, Game};
use crate::multiplayer::{checkpoint::Checkpoint, peer::Peer, store, transport::*, Seat, SpeedRule};
use crate::session::Session;
use std::net::{SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Back,
    Interface,
    Destination,
    Code,
    Paste,
    Host,
    Join,
    Search,
    Found(usize),
    Copy,
    Renew,
    Public,
    Gang,
    Colour,
    Prepared,
    Start,
    Rule,
    Details,
    Resume,
    /// Host: the next scenario, or a generated city after the last one.
    Game,
    /// Host: the typed seed, or a random one, for the generated city.
    Seed,
}

/// The text box being typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    /// This PC's address to host on.
    Bind,
    /// The host's address, or a whole invitation.
    Destination,
    /// The host's short join code.
    Code,
    /// The address the invitation gives out (the router's public address behind a forwarded port).
    Public,
}

pub(super) struct Panel {
    bind: String,
    destination: String,
    code: String,
    public: String,
    field: Field,
    gate: Option<Gate>,
    invitation: Option<Invitation>,
    joining: Option<Dial>,
    discovery: Option<Discovery>,
    until: Option<Instant>,
    found: Vec<SocketAddrV4>,
    waiting: Option<Prepared>,
    peer: Option<Peer>,
    endpoint: String,
    note: String,
    stopped: bool,
    /// The scenario, for rebuilding checkpoints (recovery, reconnects, resuming).
    dir: Option<formats::GameDir>,
    /// The host this PC joined and the key it proved, for a reconnect from the game.
    remote: Option<(SocketAddr, Key)>,
    /// Host: the saved game to resume when the other player joins, and a copy to start over with.
    resume: Option<Checkpoint>,
    resume_copy: Option<Checkpoint>,
    /// Host: the Game Rules of the menu (its Game Rules page), the game's rules on both PCs.
    rules: sim::city_rules::CityRules,
    /// Host: a seed typed in the lobby for the generated city.
    seed: String,
    /// Local, read-only details. Looking at them never sends a lobby request.
    details: bool,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1".into(),
            destination: "127.0.0.1".into(),
            code: String::new(),
            public: String::new(),
            field: Field::Bind,
            gate: None,
            invitation: None,
            joining: None,
            discovery: None,
            until: None,
            found: vec![],
            waiting: None,
            peer: None,
            endpoint: String::new(),
            note: String::new(),
            stopped: false,
            dir: None,
            remote: None,
            resume: None,
            resume_copy: None,
            rules: Default::default(),
            seed: String::new(),
            details: false,
        }
    }
}
/// Finish disk reads before admitting a connection. Loading the catalogue between
/// admission and the first Hello would spend the peer's read timeout on local work.
struct Prepared {
    city: Session,
    compat: Compatibility,
    catalogue: Catalogue,
}

fn prepare(g: &formats::GameDir) -> Result<Prepared, String> {
    // Ordinary launches resolve the fix list after leaving the menu. This preview stays in it.
    let args: Vec<_> = std::env::args().collect();
    crate::fixes::init(&args, crate::edition::Edition::Legacy);
    let city = Session::shared_city(g)?;
    let compat = Compatibility::new(&city)?;
    Ok(Prepared { city, compat, catalogue: Catalogue::load(g) })
}
/// What a field accepts, and its length.
fn allowed(f: Field, c: char) -> bool {
    match f {
        Field::Bind | Field::Public => c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '[' | ']'),
        Field::Destination => c.is_ascii_graphic(),
        Field::Code => c.is_ascii_alphanumeric() || c == '-',
    }
}
fn longest(f: Field) -> usize {
    match f {
        Field::Bind | Field::Public => 47,
        Field::Destination => 200,
        Field::Code => 24,
    }
}
/// Long text cut to fit a line, with its end kept (where the typing is).
fn tail(text: &str, room: usize) -> String {
    let n = text.chars().count();
    if n <= room {
        text.to_string()
    } else {
        format!("...{}", text.chars().skip(n + 3 - room).collect::<String>())
    }
}
/// Ctrl+V as the menu receives it (`WM_CHAR` 0x16).
const PASTE: char = '\u{16}';

/// The lobby's lines about the game: what will be played, the Game Rules in force (the host's) and their on / off
/// rules. Both players see the same.
pub(super) fn game_lines(p: &Peer) -> [String; 3] {
    let game = &p.offer.game;
    let what = format!("Game: {}", lobby::describe(p.catalogue.as_ref(), game.choice));
    let Ok(Some(r)) = game.city_rules() else {
        return [what, "Game Rules: as the scenario file sets them.".into(), String::new()];
    };
    let preset = super::RulesPreset::of(r).map_or("Custom", super::RulesPreset::label);
    let on = |b: bool| if b { "on" } else { "off" };
    [
        what,
        format!("Game Rules: {preset} (the host's, for this game only)"),
        format!(
            "Donations {}, rival donations {}, bribes {}, cars {}, no tips {}",
            on(r.civic_donations),
            on(r.rival_donations),
            on(r.rival_bribes),
            on(r.rival_cars),
            on(r.no_tips)
        ),
    ]
}

/// The fix settings (they must be the same on both PCs; the handshake refused any difference).
fn fixes_line(c: &Compatibility) -> String {
    if c.original {
        "Fixes: original behavior, same on both".into()
    } else {
        format!("Fixes: {} on, same on both", c.fixes.len())
    }
}

/// List whichever group is shorter, including exceptions to original behaviour. Both PCs have the same registry.
fn fix_details(enabled: &[String]) -> String {
    let all: Vec<_> = shared_switches().collect();
    if enabled.is_empty() {
        "All fixes off".into()
    } else if enabled.len() == all.len() {
        "All fixes on".into()
    } else if enabled.len() <= all.len() / 2 {
        format!("On (all others off): {}", enabled.join(" "))
    } else {
        let off: Vec<_> = all.iter().copied().filter(|id| !enabled.iter().any(|s| s.as_str() == *id)).collect();
        format!("Off (all others on): {}", off.join(" "))
    }
}

fn rule_details(r: sim::city_rules::CityRules) -> String {
    let on = |b: bool| if b { "on" } else { "off" };
    format!(
        "Detectives: {}   Witnesses: {:?}   AI expansion: {:?}\n\
         Skills by label (G1): {}   More raid targets (GA16): {}\n\
         All-rounders: {:?}   Businessmen: {:?}\n\
         Collections: {:?}   Evaluate block: {}\n\
         School and hospital donations: {}   No squealer tips: {}\n\
         Rivals: donate {}   Bribe more {}   Spread cars {}",
        r.detectives.limit(), r.witnesses, r.expansion, on(r.g1), on(r.ga16), r.top_hoods, r.businessmen,
        r.collection, on(r.evaluate_block), on(r.civic_donations), on(r.no_tips), on(r.rival_donations),
        on(r.rival_bribes), on(r.rival_cars),
    )
}

impl Panel {
    fn idle(&self) -> bool {
        self.gate.is_none() && self.joining.is_none() && self.peer.is_none() && !self.stopped
    }
    /// Hosting and still waiting for a player (the invitation address may still change).
    fn hosting(&self) -> bool {
        self.gate.is_some() && self.peer.is_none() && !self.stopped
    }
    fn field(&mut self) -> &mut String {
        match self.field {
            Field::Bind => &mut self.bind,
            Field::Destination => &mut self.destination,
            Field::Code => &mut self.code,
            Field::Public => &mut self.public,
        }
    }
    fn editable(&self) -> bool {
        self.idle() || (self.hosting() && self.field == Field::Public)
    }
    pub(super) fn type_char(&mut self, c: char) {
        if !self.editable() {
            if self.seeding() && c.is_ascii_digit() && self.seed.len() < 10 {
                self.seed.push(c);
            }
            return;
        }
        if c == PASTE {
            match platform::clipboard::get() {
                Ok(text) => self.paste(&text),
                Err(e) => self.note = e,
            }
            return;
        }
        let f = self.field;
        if allowed(f, c) && self.field().len() < longest(f) {
            self.field().push(c);
        }
    }
    /// Pasted text replaces the field; an invitation always goes to the host address field.
    fn paste(&mut self, text: &str) {
        let t = text.trim();
        if self.idle() && t.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("ogoc1:")) {
            self.field = Field::Destination;
        }
        let f = self.field;
        let clean: String = t.chars().filter(|&c| allowed(f, c)).take(longest(f)).collect();
        *self.field() = clean;
    }
    pub(super) fn backspace(&mut self) {
        if self.editable() {
            self.field().pop();
        } else if self.seeding() {
            self.seed.pop();
        }
    }
    /// The host is in the lobby with a generated city chosen: digits type a seed.
    fn seeding(&self) -> bool {
        !self.details
            && self.peer.as_ref().is_some_and(|p| {
                p.local == 0 && p.connected && p.driver.is_none() && matches!(p.offer.game.choice, Choice::City { .. })
            })
    }
    /// A peer that can rebuild checkpoints (when the scenario folder is known) and keeps its files in the
    /// user-data folder.
    fn connect(&self, connection: Connection, local: Prepared) -> Result<Peer, String> {
        let host = connection.seat == 0;
        let peer = Peer::new(connection, local.city, local.compat)?.with_store(store::folder());
        let Some(dir) = self.dir.clone() else { return Ok(peer) };
        let mut peer = peer.with_catalogue(local.catalogue);
        peer = peer.with_games(std::rc::Rc::new(move |game: &Game| lobby::city(&dir, game)));
        if host {
            peer = peer.with_game(Game::new(Choice::default(), self.rules))?;
        }
        Ok(peer)
    }

    /// Host: the generated city of `seed` (random when none), checked to build on this PC; in Independent mode a
    /// random seed is drawn again until a city passes the checks, a typed one is refused if it fails.
    fn generated(&self, g: &formats::GameDir, seed: Option<u32>, rules: Option<Vec<u8>>) -> Result<Game, String> {
        let game = |seed| Game { choice: Choice::City { seed, huge: false }, rules: rules.clone() };
        if !g.is_independent() {
            return Ok(game(seed.unwrap_or_else(|| lobby::random_seed(0))));
        }
        if let Some(n) = seed {
            return lobby::city(g, &game(n)).map(|_| game(n));
        }
        let mut last = String::new();
        for n in 0..12 {
            let candidate = game(lobby::random_seed(n));
            match lobby::city(g, &candidate) {
                Ok(_) => return Ok(candidate),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
    fn fail(&mut self, why: String) {
        self.stopped = true;
        self.details = false;
        self.note = why;
        self.discovery = None;
        self.gate = None;
        self.joining = None;
        self.peer = None;
        self.waiting = None;
    }
    /// The address the invitation gives out: the one typed for it, or the hosting address. Without a port, the
    /// port this PC listens on (a router usually forwards the same port).
    fn invite_address(&self) -> Result<String, String> {
        let text = if self.public.trim().is_empty() { self.bind.trim() } else { self.public.trim() };
        let mut a = endpoint(text)?;
        if text.parse::<std::net::Ipv4Addr>().is_ok() || text.ends_with(']') {
            if let Some(l) = self.gate.as_ref().and_then(|g| g.local().ok()) {
                a.set_port(l.port());
            }
        }
        if a.ip().is_unspecified() {
            return Err("Type the address the other player should use (Edit invitation address).".into());
        }
        Ok(show(a))
    }
    /// A host's connected player failed before the game was agreed (different build, data or rules): the
    /// seat opens again with a new invitation, and the host keeps listening.
    fn reopen(&mut self, why: String) -> Result<(), String> {
        let dir = self.dir.clone().ok_or("Missing scenario")?;
        self.peer = None;
        self.waiting = Some(prepare(&dir)?);
        self.resume = self.resume_copy.clone();
        let g = self.gate.as_mut().ok_or("Not hosting")?;
        g.open = Some(1);
        self.invitation = Some(g.invite(secure::INVITE_LIFE)?);
        self.note = format!("{why}. A new invitation was made; the old one no longer works.");
        Ok(())
    }
    fn poll(&mut self) -> Result<(), String> {
        if self.stopped {
            return Ok(());
        }
        if self.until.is_some_and(|t| Instant::now() >= t) {
            self.until = None;
            self.discovery = None;
            self.found.clear();
            self.note.clear();
        }
        if let Some(d) = self.discovery.as_mut() {
            let port = self.gate.as_ref().and_then(|g| g.local().ok()).map_or(PORT, |a| a.port());
            if let Some(addr) = d.poll(port) {
                if self.found.len() < 3 && !self.found.contains(&addr) {
                    self.found.push(addr);
                }
            }
        }
        if let Some(g) = self.gate.as_mut() {
            let arrived = g.poll(|_, _| false);
            if let Some(n) = g.note.take() {
                self.note = n;
            }
            if g.open.is_some() && g.withdrawn() && arrived.is_none() {
                self.invitation = Some(g.invite(secure::INVITE_LIFE)?);
                self.note = "Too many wrong codes were tried: a new invitation was made.".into();
            }
            if let Some(Arrival::Join(c)) = arrived {
                let local = self.waiting.take().ok_or("Missing local city")?;
                let mut peer = self.connect(c, local)?;
                if let Some(c) = self.resume.take() {
                    peer.resume(c)?;
                }
                self.peer = Some(peer);
                // Discovery stays up until compatibility is confirmed. The gate
                // continues answering other arrivals while this seat is occupied.
            }
        }
        if let Some(j) = self.joining.as_mut() {
            let remote = j.remote;
            match j.poll() {
                None => {}
                Some(Ok((c, key))) => {
                    self.joining = None;
                    let local = self.waiting.take().ok_or("Missing local city")?;
                    self.endpoint = format!("Joined the host at {remote}");
                    self.peer = Some(self.connect(c, local)?);
                    self.remote = Some((remote, key));
                }
                // A failed join is not a stopped game: go back to the address page.
                Some(Err(e)) => {
                    self.joining = None;
                    self.waiting = None;
                    self.note = format!("Cannot join {remote}: {e}");
                }
            }
        }
        if let Some(p) = &mut self.peer {
            if let Err(e) = p.pump(0) {
                // A host whose player failed the compatibility check keeps hosting.
                if p.local == 0 && (!p.connected || p.resuming()) && self.gate.is_some() {
                    return self.reopen(format!("The other player could not join: {e}"));
                }
                return Err(e);
            }
            if p.connected && !p.resuming() {
                self.discovery = None;
            }
        }
        Ok(())
    }
    /// The started game leaves the menu with its peer.
    pub(super) fn started(&mut self) -> Option<Peer> {
        if self.peer.as_ref().is_some_and(|p| p.driver.is_some() && !p.resuming() && !p.recovering()) {
            self.peer.take()
        } else {
            None
        }
    }
    /// What the game keeps for bringing a lost player back: the host's gate, or the host's address and key.
    pub(super) fn handoff(&mut self) -> Option<Rejoin> {
        self.gate.take().map(Rejoin::host).or_else(|| self.remote.map(|(a, k)| Rejoin::client(a, k)))
    }
    fn start_hosting(&mut self, g: &formats::GameDir) -> Result<(), String> {
        let local = endpoint(&self.bind)?;
        self.until = None;
        self.discovery = None;
        self.dir = Some(g.clone());
        self.waiting = Some(prepare(g)?);
        let mut gate = Gate::bind(local)?;
        self.invitation = Some(gate.invite(secure::INVITE_LIFE)?);
        let at = gate.local()?;
        self.endpoint = format!("Hosting at {}", show(at));
        self.gate = Some(gate);
        self.discovery = match at {
            SocketAddr::V4(v4) if private(*v4.ip()) => Discovery::open(*v4.ip(), true).ok(),
            _ => None,
        };
        if self.discovery.is_none() {
            self.note = "Find LAN games cannot see this host: give the other player the address and code, or the invitation.".into();
        }
        Ok(())
    }
    fn start_joining(&mut self, a: Action, g: &formats::GameDir) -> Result<(), String> {
        let invite = self.destination.trim().get(..6).is_some_and(|p| p.eq_ignore_ascii_case("ogoc1:"));
        let (remote, ticket) = if invite {
            let t = secure::ticket(&self.destination)?;
            (endpoint(t.address.as_deref().unwrap_or_default())?, t)
        } else {
            let remote = if let Action::Found(i) = a {
                SocketAddr::V4(*self.found.get(i).ok_or("Host expired")?)
            } else {
                endpoint(&self.destination)?
            };
            if self.code.trim().is_empty() {
                self.field = Field::Code;
                return Err("Type the join code shown on the host's screen (Edit join code), or paste an invitation.".into());
            }
            (remote, secure::ticket(&self.code)?)
        };
        if remote.port() == 0 || remote.ip().is_unspecified() {
            return Err("That address cannot be joined".into());
        }
        self.dir = Some(g.clone());
        self.waiting = Some(prepare(g)?);
        self.endpoint = format!("Joining {}", show(remote));
        self.joining = Some(Dial::join(remote, &ticket, usize::MAX));
        self.discovery = None;
        self.until = None;
        Ok(())
    }
    fn act(&mut self, a: Action, g: &formats::GameDir, rules: sim::city_rules::CityRules) -> Result<(), String> {
        use Action::*;
        self.note.clear();
        if self.hosting() {
            match a {
                Public => {
                    self.field = Field::Public;
                    self.public.clear();
                }
                Copy => {
                    let text = self.invitation.as_ref().ok_or("No invitation")?.text(&self.invite_address()?);
                    platform::clipboard::set(&text)?;
                    self.note = "Invitation copied. Send it to the other player (it works once).".into();
                }
                Renew => {
                    let g = self.gate.as_mut().ok_or("Not hosting")?;
                    self.invitation = Some(g.invite(secure::INVITE_LIFE)?);
                    self.note = "New invitation made. The old one no longer works.".into();
                }
                _ => {}
            }
            return Ok(());
        }
        if self.idle() {
            match a {
                Interface | Destination | Code => {
                    self.field = match a {
                        Interface => Field::Bind,
                        Destination => Field::Destination,
                        _ => Field::Code,
                    };
                    self.field().clear();
                }
                Paste => {
                    let text = platform::clipboard::get()?;
                    self.field = Field::Destination;
                    self.paste(&text);
                }
                Search => {
                    let local = address(&self.bind)?;
                    self.discovery = Some(Discovery::open(*local.ip(), false)?);
                    self.found.clear();
                    self.until = Some(Instant::now() + Duration::from_secs(12));
                    self.note = "Looking for hosts on this interface...".into();
                }
                Resume => {
                    let saved = store::list(&store::folder());
                    let newest = saved.first().ok_or("No saved multiplayer game on this PC")?;
                    let c = store::load(&newest.path)?;
                    self.dir = Some(g.clone());
                    if c.header.seats[1] == Seat::Away {
                        // The other gang is the computer's: no one to wait for.
                        let mut peer = self.connect(Connection::alone(), prepare(g)?)?;
                        peer.resume(c)?;
                        self.endpoint = "Resuming alone".into();
                        self.peer = Some(peer);
                        return Ok(());
                    }
                    self.resume_copy = Some(c.clone());
                    self.resume = Some(c);
                    self.rules = rules;
                    return self.start_hosting(g);
                }
                Host => {
                    self.resume = None;
                    self.resume_copy = None;
                    self.rules = rules;
                    return self.start_hosting(g);
                }
                Join | Found(_) => return self.start_joining(a, g),
                _ => {}
            }
            return Ok(());
        }
        let Some(p) = self.peer.as_mut() else {
            return Ok(());
        };
        if p.pending || !p.connected {
            return Ok(());
        }
        let seat = p.local;
        let i = seat as usize;
        match a {
            Gang | Colour => {
                let next = |values: [u8; 2]| {
                    let n = (values[i] + 1) % 4;
                    if n == values[1 - i] {
                        (n + 1) % 4
                    } else {
                        n
                    }
                };
                let gang = if a == Gang {
                    next(p.roster.gangs)
                } else {
                    p.roster.gangs[i]
                };
                let colour = if a == Colour {
                    next(p.roster.colours)
                } else {
                    p.roster.colours[i]
                };
                p.input(Request::Choose {
                    gang,
                    colour,
                    revision: p.revision,
                })
            }
            Prepared => p.input(Request::LobbyReady(p.revision)),
            Rule if seat == 0 => p.input(Request::Rule {
                rule: if p.rule == SpeedRule::Anyone { SpeedRule::Host } else { SpeedRule::Anyone },
                revision: p.revision,
            }),
            Start => p.start(),
            Game | Seed if seat == 0 => {
                let rules = p.offer.game.rules.clone();
                let titles = p.catalogue.as_ref().map_or(1, |c| c.titles.len().max(1));
                let now = p.offer.game.choice;
                let next = match (a, now) {
                    (Game, Choice::Scenario(n)) if usize::from(n) + 1 < titles => Ok(lobby::Game { choice: Choice::Scenario(n + 1), rules }),
                    (Game, Choice::Scenario(_)) => self.generated(g, None, rules),
                    (Game, Choice::City { .. }) => Ok(lobby::Game { choice: Choice::Scenario(0), rules }),
                    (Seed, Choice::City { .. }) => {
                        let typed = std::mem::take(&mut self.seed);
                        let seed = match typed.is_empty() {
                            true => None,
                            false => Some(typed.parse::<u32>().map_err(|_| "Use a seed from 0 to 4294967295.")?),
                        };
                        self.generated(g, seed, rules).map_err(|_| crate::independent_city::BAD_SEED.to_string())
                    }
                    _ => return Ok(()),
                };
                // a choice that cannot be built here is a note, not the end of the lobby
                let next = match next {
                    Ok(n) => n,
                    Err(e) => {
                        self.note = e;
                        return Ok(());
                    }
                };
                let Some(p) = self.peer.as_mut() else { return Ok(()) };
                p.input(Request::Game { game: next, revision: p.revision })
            }
            _ => Ok(()),
        }
    }
}

impl Menu {
    pub(super) fn open_lan(&mut self) {
        self.open(Page::Main);
        if self.g.pack_has(Self::NETWORK_ART) {
            self.background_path(Self::NETWORK_ART);
        }
        self.lan = Some(Box::default());
        self.refresh_lan();
    }
    pub(super) fn lan_action(&mut self, a: Action) {
        if let Some(p) = &mut self.lan {
            if a == Action::Details || (p.details && a == Action::Back) {
                p.details = !p.details;
                self.refresh_lan();
                return;
            }
        }
        if a == Action::Back {
            self.lan = None;
            self.open(Page::Main);
            return;
        }
        if let Some(p) = &mut self.lan {
            if let Err(e) = p.act(a, &self.g, self.setup.rules) {
                if p.peer.is_some() {
                    p.fail(e);
                } else {
                    p.note = e;
                    // A clipboard error while hosting must not discard the waiting city.
                    if !p.hosting() {
                        p.waiting = None;
                    }
                }
            }
        }
        self.refresh_lan();
    }
    pub(super) fn pump_lan(&mut self) {
        if let Some(p) = &mut self.lan {
            if let Err(e) = p.poll() {
                p.fail(e);
            }
            self.refresh_lan();
        }
    }
    pub(super) fn refresh_lan(&mut self) {
        let Some(p) = self.lan.take() else { return };
        let old = self
            .pressed
            .and_then(|i| self.buttons.get(i))
            .map(|b| b.act);
        self.buttons.clear();
        self.labels.clear();
        self.btn_focus = None;
        p.layout(self);
        if old
            != self
                .pressed
                .and_then(|i| self.buttons.get(i))
                .map(|b| b.act)
        {
            self.pressed = None;
        }
        self.lan = Some(p);
    }
}
fn button(m: &mut Menu, col: i32, row: i32, text: &'static str, a: Action, enabled: bool) {
    m.button(
        112 + 224 * col,
        174 + row * 33,
        192,
        24,
        text,
        BIG,
        Act::Lan(a),
    );
    m.enable(Act::Lan(a), enabled);
}
fn line(m: &mut Menu, row: i32, text: &str) {
    m.label(72, 66 + row * 22, 496, text);
}

impl Panel {
    fn layout(&self, m: &mut Menu) {
        use Action::*;
        if let Some(p) = self.peer.as_ref().filter(|_| self.details) {
            let c = p.compatibility();
            m.label_ink(70, 38, 500, "GAME RULES", 0xF6D380);
            if let Ok(Some(r)) = p.offer.game.city_rules() {
                m.label(72, 70, 496, &rule_details(r));
            } else {
                line(m, 0, "As the scenario file sets them.");
            }
            m.label_ink(70, 190, 500, "FIXES", 0xF6D380);
            line(m, 7, if c.original { "Use original behavior: on" } else { "Use original behavior: off" });
            m.label(72, 240, 496, &fix_details(&c.fixes));
            m.button(224, 414, 192, 24, "Back to lobby", BIG, Act::Lan(Back));
            return;
        }
        m.label_ink(70, 38, 500, "MULTIPLAYER", 0xF6D380);
        m.button(224, 414, 192, 24, "Back to menu", BIG, Act::Lan(Back));
        // (in the lobby the rows below the buttons hold the game and its rules)
        let lobby = self.peer.as_ref().is_some_and(|p| p.connected && p.driver.is_none() && !p.resuming());
        if self.stopped {
            line(m, 1, "Play stopped. No save was made.");
            // A mismatch can list many fix IDs. Use the empty space above Back to menu.
            line(m, 3, &self.note);
            return;
        }
        m.label(76, if lobby { 392 } else { 380 }, 488, &self.note);
        let cursor = |f: Field| if self.field == f && self.editable() { "_" } else { "" };
        if self.idle() {
            line(m, 0, "Encrypted. Both players need the same build, game data and fix settings.");
            line(m, 1, &format!("This PC (to host): {}{}    /    port {PORT}", self.bind, cursor(Field::Bind)));
            line(m, 2, &format!("Host address or invitation: {}{}", tail(&self.destination, 50), cursor(Field::Destination)));
            line(m, 3, &format!("Join code: {}{}    (Ctrl+V pastes)", self.code, cursor(Field::Code)));
            button(m, 0, 0, "Edit this PC address", Interface, true);
            button(m, 1, 0, "Edit host address", Destination, true);
            button(m, 0, 1, "Host", Host, true);
            button(m, 1, 1, "Join", Join, true);
            button(m, 0, 2, "Find LAN games", Search, self.discovery.is_none());
            button(m, 1, 2, "Resume saved game", Resume, true);
            button(m, 0, 3, "Edit join code", Code, true);
            button(m, 1, 3, "Paste invitation", Paste, true);
            for (i, addr) in self.found.iter().enumerate() {
                m.label(94, 312 + 22 * i as i32, 216, &format!("{}  (1/2)", addr));
                m.button(336, 307 + 22 * i as i32, 128, 20, "Join LAN game", (9, 12), Act::Lan(Found(i)));
            }
            return;
        }
        line(m, 0, &self.endpoint);
        let Some(p) = self.peer.as_ref() else {
            if self.joining.is_some() {
                line(m, 2, "Connecting to the host and checking its identity...");
                return;
            }
            if let Some(inv) = &self.invitation {
                let left = inv.expires.saturating_duration_since(Instant::now()).as_secs();
                line(m, 1, &format!("Join code: {}    (works once, for {} more min)", inv.code(), left.div_ceil(60)));
                line(m, 2, "On the LAN: the other player types this PC's address (or finds it) and the code.");
                match self.invite_address() {
                    Ok(a) => {
                        line(m, 3, &format!("Over the internet: copy the invitation and send it. It gives {a}."));
                        let text = inv.text(&a);
                        let half = text.len().div_ceil(2);
                        m.label(72, 250, 496, &text[..half]);
                        m.label(72, 270, 496, &text[half..]);
                    }
                    Err(e) => line(m, 3, &e),
                }
                line(m, 4, &format!("Invitation address: {}{}", if self.public.is_empty() { "(this PC's)" } else { &self.public }, cursor(Field::Public)));
            }
            button(m, 0, 0, "Copy invitation", Copy, self.invite_address().is_ok());
            button(m, 1, 0, "New invitation", Renew, true);
            button(m, 0, 1, "Edit invitation address", Public, true);
            let text = if self.resume.is_some() {
                "Waiting for the player of the saved game's other gang. Send them the code or the invitation."
            } else {
                "Waiting for a second player. Send them the code or the invitation."
            };
            m.label(72, 300, 496, text);
            return;
        };
        if !p.connected {
            line(m, 2, "Checking the game build, scenario and rules...");
            return;
        }
        let i = p.local as usize;
        if p.resuming() {
            line(m, 2, "Waiting for the player who played the other gang in the saved game...");
            return;
        }
        if p.recovering() {
            line(m, 2, "Loading the saved game on both PCs and checking that they match...");
            return;
        }
        if p.driver.is_some() {
            line(m, 2, "Starting...");
            return;
        }
        line(
            m,
            1,
            "Pick a gang leader and colour. Any change clears both ready marks.",
        );
        for seat in 0..2 {
            let colour = ["Red", "Green", "Blue", "Gold"][p.roster.colours[seat] as usize];
            line(
                m,
                2 + seat as i32,
                &format!(
                    "{}   /   Gang {}   /   {colour}   /   {}",
                    if i == seat { "You" } else { "Other player" },
                    p.roster.gangs[seat] + 1,
                    if p.prepared[seat] {
                        "Ready"
                    } else {
                        "Choosing"
                    }
                ),
            );
        }
        line(
            m,
            4,
            &format!(
                "Two computer gangs  /  Speed: {}  /  {}",
                if p.rule == SpeedRule::Host { "host only" } else { "anyone" },
                fixes_line(p.compatibility()),
            ),
        );
        m.button(60, 414, 152, 24, "Rules and fixes", BIG, Act::Lan(Details));
        // Don't race a client roster request against the host's Start.
        let choosing = !p.pending && (i == 0 || !p.prepared[i]);
        button(m, 0, 0, "Next gang", Gang, choosing);
        button(m, 1, 0, "Next colour", Colour, choosing);
        button(
            m,
            0,
            1,
            "Ready to start",
            Prepared,
            !p.prepared[i] && !p.pending && p.lacks.is_none(),
        );
        // The joining player has no Start, speed or game buttons: the menu draws an unavailable button like a live
        // one (mp-smoke), so the page says who acts next instead.
        let city = matches!(p.offer.game.choice, Choice::City { .. });
        if i == 0 {
            button(m, 1, 1, "Start", Start, p.prepared == [true; 2] && p.lacks.is_none());
            button(m, 0, 2, "Change speed rule", Rule, !p.pending);
            button(m, 1, 2, "Change game", Game, !p.pending);
            if city {
                button(m, 0, 3, if self.seed.is_empty() { "New seed" } else { "Use typed seed" }, Seed, !p.pending);
            }
        }
        // below the buttons (the text rows end above them)
        let next = match p.lacks {
            Some(what) => lobby::missing_text(what, i == 0),
            None => lobby_next(i, p.prepared),
        };
        m.label(72, 304, 496, next);
        let [game, rules, switches] = game_lines(p);
        let game = if i == 0 && city {
            format!("{game}{}", if self.seed.is_empty() { String::new() } else { format!("  (typed: {})", self.seed) })
        } else {
            game
        };
        m.label(72, 326, 496, &game);
        m.label(72, 348, 496, &rules);
        m.label(72, 370, 496, &switches);
    }
}

/// The lobby's line saying what happens next, for seat `me` with both seats' ready marks.
fn lobby_next(me: usize, prepared: [bool; 2]) -> &'static str {
    match (me, prepared[me], prepared[1 - me]) {
        (0, true, true) => "Both players are ready. Press Start.",
        (_, true, true) => "Both players are ready. Waiting for the host to press Start.",
        (_, true, false) => "Waiting for the other player to press Ready to start.",
        (0, false, _) => "Press Ready to start, then Start when the other player is ready.",
        _ => "Press Ready to start. The host then starts the game.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_show_the_exceptions_and_custom_rules() {
        let all: Vec<_> = shared_switches().map(str::to_owned).collect();
        assert!(!all.iter().any(|id| id == "GU50" || id == "GU51"));
        assert_eq!(fix_details(&[]), "All fixes off");
        assert_eq!(fix_details(&all), "All fixes on");
        assert_eq!(fix_details(&all[..1]), format!("On (all others off): {}", all[0]));
        assert_eq!(fix_details(&all[1..]), format!("Off (all others on): {}", all[0]));
        let half = fix_details(&all[..all.len() / 2]);
        assert!(super::super::wrap(&half, 496).len() * 16 <= 414 - 240);
        let custom = sim::city_rules::CityRules { rival_cars: true, no_tips: true, ..sim::city_rules::CityRules::HARDER };
        let text = rule_details(custom);
        assert!(text.contains("Spread cars on") && text.contains("No squealer tips: on") && text.contains("AI expansion: Fast"));
        assert!(super::super::wrap(&text, 496).len() * 16 <= 190 - 70);
    }

    #[test]
    fn browsing_does_not_open_a_socket() {
        let g = formats::GameDir::without_executable(std::env::temp_dir());
        let mut menu = Menu::new(&g);
        menu.act(Act::Multiplayer);
        menu.lan_action(Action::Destination);
        for c in "127.0.0.1:39980".chars() {
            menu.char(c as u32);
        }
        menu.pump_lan();
        let p = menu.lan.as_ref().unwrap();
        assert_eq!(p.destination, "127.0.0.1:39980");
        assert!(p.idle() && p.discovery.is_none());
        menu.key(27);
        assert!(menu.lan.is_none());
    }

    fn fixture(label: &str) -> Option<(std::path::PathBuf, formats::GameDir)> {
        let dir = crate::pack_table_tests::generated_pack(label)?;
        let g = formats::GameDir::new(&dir).with_pack(&dir, false).with_independent(vec![]);
        Some((dir, g))
    }

    // Lobby preparation installs process-wide simulation switches. It must not change the
    // rules halfway through another test's week, including between an inspector trial and play.
    fn run_in_fresh_process(name: &str) -> bool {
        const CHILD: &str = "OPENGOC_LAN_TEST_CHILD";
        if let Some(active) = std::env::var_os(CHILD) {
            assert_eq!(active, name);
            return false;
        }
        let test = format!("mainmenu::lan::tests::{name}");
        let out = crate::editor_build_tests::hidden_command(std::env::current_exe().unwrap())
            .args([&test, "--exact", "--test-threads", "1", "--nocapture"])
            .env(CHILD, name)
            .output().expect("start the lobby test");
        let text = String::from_utf8_lossy(&out.stdout);
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success() && text.contains("1 passed"), "{test}\n{text}\n{errors}");
        eprint!("{errors}");
        true
    }

    #[test]
    fn joining_connects_off_the_ui_thread() {
        if run_in_fresh_process("joining_connects_off_the_ui_thread") { return; }
        let Some((dir, g)) = fixture("lan-join") else {
            return;
        };
        let mut gate = Gate::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let open = gate.local().unwrap();
        let invite = gate.invite(secure::INVITE_LIFE).unwrap();
        // A port with nothing listening: the attempt fails, and the page returns to idle.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        for (remote, joins) in [(open, true), (closed, false)] {
            let ticket = secure::ticket(&invite.text(&show(remote))).unwrap();
            let mut p = Panel {
                waiting: Some(prepare(&g).unwrap()),
                joining: Some(Dial::join(remote, &ticket, usize::MAX)),
                ..Panel::default()
            };
            assert!(!p.idle() && p.peer.is_none());
            let deadline = Instant::now() + Duration::from_secs(30);
            let mut admitted = None;
            while p.joining.is_some() && Instant::now() < deadline {
                p.poll().unwrap();
                if let Some(Arrival::Join(c)) = gate.poll(|_, _| false) {
                    admitted = Some(c);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(p.peer.is_some(), joins, "{}", p.note);
            assert_eq!(admitted.is_some(), joins);
            assert!(!p.stopped);
            assert_eq!(p.idle(), !joins);
            if joins {
                assert_eq!(p.remote.map(|r| r.1), Some(invite.fingerprint));
            } else {
                assert!(p.note.starts_with("Cannot join") && p.note.contains("refused") && p.waiting.is_none(), "{}", p.note);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The host keeps listening: a connection that sends nothing, a wrong code and a player whose game does not
    /// match neither take the seat nor end hosting; the next player with the new invitation joins.
    #[test]
    fn hosting_survives_silent_wrong_and_mismatched_players() {
        if run_in_fresh_process("hosting_survives_silent_wrong_and_mismatched_players") { return; }
        let Some((dir, g)) = fixture("lan-keep") else {
            return;
        };
        // A host poll can rebuild the local city when it reopens the seat. Give each
        // condition its own budget, without changing the connection's real timeouts.
        fn wait(host: &mut Panel, stage: &str, mut done: impl FnMut(&Panel) -> bool) {
            let start = Instant::now();
            loop {
                host.poll().unwrap();
                if done(host) {
                    eprintln!("LAN admission: {stage} in {:?}", start.elapsed());
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(300), "waiting for {stage}: {}", host.note);
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let mut host = Panel { bind: "127.0.0.1:0".into(), ..Panel::default() };
        host.start_hosting(&g).unwrap();
        let at = host.gate.as_ref().unwrap().local().unwrap();
        let silent = std::net::TcpStream::connect(at).unwrap();
        let first = host.invitation.as_ref().unwrap().code();
        // a wrong code (right identity, wrong secret: the check byte is recomputed so it reads as a code)
        let mut t = secure::ticket(&first).unwrap();
        t.secret[0] ^= 1;
        let wrong = std::thread::spawn(move || join_raw(at, &t).map(|_| ()));
        wait(&mut host, "wrong code refusal", |_| wrong.is_finished());
        assert_eq!(wrong.join().unwrap().unwrap_err(), secure::Verdict::Unknown.message());
        assert!(host.note.contains("Refused a connection"), "{}", host.note);
        assert!(host.hosting());
        // a player with a different game: admitted, then refused at the compatibility check
        // Prepare before dialing, like the real menu. Building another city after
        // admission would block both peers on this single test thread.
        let mut other = Panel { code: first.clone(), destination: show(at), ..Panel::default() };
        other.start_joining(Action::Join, &g).unwrap();
        other.waiting.as_mut().unwrap().compat.data[0] ^= 1;
        let mut refused = false;
        wait(&mut host, "compatibility refusal", |host| {
            // The first poll to finish the dial can also receive the host's hello.
            if !refused {
                if let Err(e) = other.poll() {
                    assert!(e.contains("Incompatible scenario or data"), "{e}");
                    refused = true;
                }
                assert!(!other.idle(), "{}", other.note);
            }
            refused && host.note.contains("could not join")
        });
        assert!(refused && host.note.contains("Incompatible scenario or data"), "{} // {}", host.note, other.note);
        drop(other);
        assert!(host.hosting() && !host.stopped);
        let second = host.invitation.as_ref().unwrap().code();
        assert_ne!(first, second, "a new invitation");
        // the first code is used up; the new one works
        let used = std::thread::spawn(move || join_raw(at, &secure::ticket(&first).unwrap()).map(|_| ()));
        wait(&mut host, "used code refusal", |_| used.is_finished());
        let e = used.join().unwrap().unwrap_err();
        assert!(e == secure::Verdict::Used.message() || e == secure::Verdict::Replaced.message(), "{e}");
        let mut join = Panel { code: second, destination: show(at), ..Panel::default() };
        join.start_joining(Action::Join, &g).unwrap();
        // Hide the generated tables: neither side should need them during the handshake.
        std::fs::rename(dir.join("tables"), dir.join("hidden")).unwrap();
        let lobby = |p: &Panel| p.peer.as_ref().is_some_and(|p| p.connected);
        wait(&mut host, "both players in lobby", |host| {
            join.poll().unwrap();
            assert!(!join.idle(), "{} // {}", host.note, join.note);
            lobby(host) && lobby(&join)
        });
        for panel in [&host, &join] {
            assert!(panel.peer.as_ref().unwrap().catalogue.as_ref().unwrap().title(0).is_some());
        }
        drop(silent);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fields_take_pasted_invitations_and_addresses() {
        let mut p = Panel::default();
        p.act(Action::Code, &formats::GameDir::without_executable(std::env::temp_dir()), Default::default()).unwrap();
        for c in "abcd-EFGH!@ 12".chars() {
            p.type_char(c);
        }
        assert_eq!(p.code, "abcd-EFGH12");
        p.paste("abcde🙂");
        assert_eq!(p.code, "abcde");
        p.field = Field::Bind;
        p.paste("  ogoc1:[2001:db8::1]:38421/ABC  ");
        assert_eq!((p.field, p.destination.as_str()), (Field::Destination, "ogoc1:[2001:db8::1]:38421/ABC"));
        p.field = Field::Bind;
        p.bind.clear();
        for c in "[2001:db8::1]:5000xyz".chars() {
            p.type_char(c);
        }
        assert_eq!(p.bind, "[2001:db8::1]:5000");
        assert_eq!(tail("abcdefghij", 6), "...hij");
        assert_eq!(tail("abc", 6), "abc");
    }

    /// Runs its closure when dropped (also when the test fails).
    struct Cleanup(Box<dyn Fn()>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            (self.0)();
        }
    }

    /// The page as a first-time player reads it: every label, then every button with whether it can be pressed.
    fn page_text(m: &Menu) -> String {
        let mut out: Vec<String> = m.labels.iter().filter(|l| !l.text.is_empty()).map(|l| l.text.clone()).collect();
        out.extend(m.buttons.iter().map(|b| format!("[{}{}]", b.text, if b.enabled { "" } else { " (off)" })));
        out.join(" | ")
    }

    /// Two menus on one PC, host and joining player, walked from the Multiplayer page to the started game over
    /// 127.0.0.1. Each page's text is checked, and with `SMOKE_MENU_OUT` set each page is also drawn to a PNG there.
    #[test]
    fn two_menus_walk_from_host_and_join_to_the_game() {
        if run_in_fresh_process("two_menus_walk_from_host_and_join_to_the_game") { return; }
        let Some(g) = formats::test_game_dir() else {
            eprintln!("skip: needs a game install");
            return;
        };
        let art = crate::Art::load(&g).expect("art");
        let out = std::env::var_os("SMOKE_MENU_OUT").map(std::path::PathBuf::from);
        let mut shot = |m: &Menu, name: &str| {
            let text = page_text(m);
            if name != "2-host-waiting" {
                eprintln!("{name}: {text}");
            }
            if let Some(dir) = &out {
                let mut f = crate::gfx::Frame::new(640, 480);
                m.render(&mut f, &art);
                std::fs::create_dir_all(dir).unwrap();
                std::fs::write(dir.join(format!("{name}.png")), crate::snapshot_png(&[], &f, None)).unwrap();
            }
            text
        };
        // the started game writes checkpoints and seat tickets into the user folder: remove the new ones after
        let folder = store::folder();
        let list = |d: &std::path::Path| -> Vec<std::path::PathBuf> { std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default() };
        let before = list(&folder);
        let existed = folder.is_dir();
        let _cleanup = Cleanup(Box::new(move || {
            for p in list(&folder).into_iter().filter(|p| !before.contains(p)) {
                let _ = std::fs::remove_file(p);
            }
            if !existed {
                let _ = std::fs::remove_dir(&folder);
            }
        }));
        let (mut host, mut join) = (Menu::new(&g), Menu::new(&g));
        host.act(Act::Multiplayer);
        join.act(Act::Multiplayer);
        let idle = shot(&host, "1-idle");
        for b in ["Edit this PC address", "Host", "Join", "Paste invitation", "Find LAN games", "Resume saved game", "Back to menu"] {
            assert!(idle.contains(&format!("[{b}]")), "{b}: {idle}");
        }
        host.lan_action(Action::Host);
        if host.lan.as_ref().is_some_and(|p| p.gate.is_none()) {
            eprintln!("skip: the LAN port is in use on this PC: {}", page_text(&host));
            return;
        }
        let waiting = shot(&host, "2-host-waiting");
        assert!(waiting.contains("Waiting for a second player"), "{waiting}");
        assert!(waiting.contains("Join code: ") && waiting.contains("[Copy invitation]"), "{waiting}");
        // the LAN way: the host's address (already 127.0.0.1) and the code from the host's screen
        let code = host.lan.as_ref().unwrap().invitation.as_ref().unwrap().code();
        join.lan_action(Action::Code);
        for c in code.chars() {
            join.char(c as u32);
        }
        join.lan_action(Action::Join);
        let pump = |host: &mut Menu, join: &mut Menu, until: &dyn Fn(&Menu, &Menu) -> bool| {
            let t = Instant::now();
            while !until(host, join) && t.elapsed() < Duration::from_secs(60) {
                host.pump_lan();
                join.pump_lan();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(until(host, join), "{} // {}", page_text(host), page_text(join));
        };
        let lobby = |m: &Menu| m.lan.as_ref().and_then(|p| p.peer.as_ref()).is_some_and(|p| p.connected && !p.pending);
        pump(&mut host, &mut join, &|h, j| lobby(h) && lobby(j));
        let (h, j) = (shot(&host, "3-host-lobby"), shot(&join, "3-join-lobby"));
        for t in [&h, &j] {
            assert!(t.contains("You") && t.contains("[Ready to start]"), "{t}");
        }
        assert!(h.contains("[Start (off)]"), "Start waits for both: {h}");
        assert!(!j.contains("[Start") && !j.contains("speed rule"), "only the host starts and sets the rule: {j}");
        assert!(j.contains("The host then starts the game") && j.contains("Other player"), "{j}");
        // the game and its rules, on both pages; only the host can change the game
        for t in [&h, &j] {
            assert!(t.contains("Game: Scenario 1") && t.contains("Game Rules: ") && t.contains("Fixes: "), "{t}");
        }
        assert!(h.contains("[Change game]") && !j.contains("Change game"), "{h} // {j}");
        let offer = |m: &Menu| m.lan.as_ref().and_then(|p| p.peer.as_ref()).map(|p| p.offer.clone());
        host.lan_action(Action::Game);
        pump(&mut host, &mut join, &|h, j| lobby(h) && lobby(j) && offer(h) == offer(j) && offer(h).is_some_and(|o| o.game.choice != Choice::default()));
        let (h, j) = (shot(&host, "3b-host-game"), shot(&join, "3b-join-game"));
        let shown = |t: &str| t.split(" | ").find(|l| l.starts_with("Game: ")).map(str::to_owned);
        assert_eq!(shown(&h), shown(&j), "the joining player sees the host's choice");
        assert!(!shown(&h).unwrap().contains("Scenario 1:"), "{h}");
        host.lan_action(Action::Prepared);
        join.lan_action(Action::Prepared);
        let both = |m: &Menu| m.lan.as_ref().and_then(|p| p.peer.as_ref()).is_some_and(|p| p.prepared == [true; 2] && !p.pending);
        pump(&mut host, &mut join, &|h, j| both(h) && both(j));
        let (h, j) = (shot(&host, "4-host-ready"), shot(&join, "4-join-ready"));
        for menu in [&mut host, &mut join] {
            assert!(page_text(menu).contains("[Rules and fixes]"));
            menu.lan_action(Action::Details);
            let text = page_text(menu);
            assert!(text.contains("Detectives:") && text.contains("Use original behavior:") && text.contains("[Back to lobby]"), "{text}");
            menu.key(27);
        }
        assert!(both(&host) && both(&join), "viewing settings cannot revoke readiness");
        assert!(h.contains("[Start]"), "the host can start: {h}");
        assert!(h.contains("Press Start."), "{h}");
        assert!(j.contains("Waiting for the host to press Start"), "the joining player is told who starts: {j}");
        host.lan_action(Action::Start);
        let launched = |m: &Menu| m.lan.as_ref().and_then(|p| p.peer.as_ref()).is_some_and(|p| p.driver.is_some() && !p.recovering());
        pump(&mut host, &mut join, &|h, j| launched(h) && launched(j));
        assert!(host.lan.as_mut().unwrap().started().is_some() && join.lan.as_mut().unwrap().started().is_some());
        // the peers end (and stop writing) before the cleanup runs
        drop((host, join));
    }

}
