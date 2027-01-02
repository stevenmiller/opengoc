// SPDX-License-Identifier: GPL-3.0-or-later
//! Game frames over TCP, inside the encrypted, authenticated channel of secure.rs, for LAN and internet play by
//! address. The host's [`Gate`] keeps listening and admits a connection only once it has finished the handshake
//! and shown an invitation (or a seat's reconnect token); the joining side's [`Dial`] checks the host's key
//! first. LAN discovery stays on private networks. The stream under the frames is replaceable: a future relay
//! can hand over an admitted channel the same way.
use super::secure::{self, Admit, Admitting, HostKey, Invitation, Invites, JoinRecord, Key, Pin, Secure, Verdict};
use super::{Batch, Command, Order, Phase, Roster, SpeedRule};
use canonical::{Hash, Sections};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

/// 3: the frames travel only inside the encrypted channel.
pub const VERSION: u16 = 3;
pub const PORT: u16 = 38421;
pub const MAX: usize = 64 * 1024;
const HEADER: usize = 18;
const QUEUE: usize = 256;
const TIMEOUT: Duration = Duration::from_secs(30);
/// Received frames: a steady rate per second, and a burst on top for frames held up by the network and then
/// delivered together (a stalled internet link catching up). Normal play is far below it (a week is about 120
/// tick windows; a checkpoint transfer is 160 chunks a second).
const RATE: u32 = QUEUE as u32;
const BURST_FRAMES: u32 = 4 * QUEUE as u32;
/// Time allowed to open a TCP connection to a host.
pub const CONNECT: Duration = Duration::from_secs(8);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Compatibility {
    pub schema: u32,
    pub build: Hash,
    pub data: Hash,
    pub rules: Hash,
    /// Independent mode (the independent pack) on this PC.
    pub independent: bool,
    /// The launcher's "Use original behavior", and the bug-fix switches that are on (sorted ids of
    /// `fix_registry`). They must be the same on both PCs: `rules` is their digest.
    pub original: bool,
    pub fixes: Vec<String>,
}

/// Single-player displays have no effect on the shared rules.
pub(crate) fn shared_switches() -> impl Iterator<Item = &'static str> {
    crate::fixes::SWITCHES.iter().copied().filter(|&id| {
        !matches!(id, fix_registry::INCIDENT_BOOK | fix_registry::FULL_INTELLIGENCE | "GU55" | "GU56" | "GU57")
    })
}

pub(super) fn shared_settings(original: bool, on: impl Fn(&str) -> bool) -> (Vec<String>, Hash) {
    let mut enabled: Vec<_> = shared_switches().filter(|id| on(id)).map(str::to_owned).collect();
    enabled.sort_unstable();
    (enabled, rules_digest(original, on))
}

/// Original behaviour followed by the shared switch settings.
fn rules_digest(original: bool, on: impl Fn(&str) -> bool) -> Hash {
    let mut ids: Vec<_> = shared_switches().collect();
    ids.sort_unstable();
    let mut bytes = vec![u8::from(original)];
    for id in ids {
        bytes.extend(id.as_bytes());
        bytes.extend([0, u8::from(on(id))]);
    }
    canonical::hash(&bytes)
}
impl Compatibility {
    pub fn new(s: &crate::session::Session) -> Result<Self, String> {
        if cfg!(feature = "mods") {
            return Err("Use a build without mods for LAN play".into());
        }
        // The running program does not change, so hash it once rather than on every Host or Join.
        static BUILD: std::sync::OnceLock<Result<Hash, String>> = std::sync::OnceLock::new();
        let build = BUILD
            .get_or_init(|| {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                Ok(canonical::hash(
                    &std::fs::read(exe).map_err(|e| e.to_string())?,
                ))
            })
            .clone()?;
        // Bind the same provenance as a disk save to the handshake and checkpoint.
        let mut inputs = s.fingerprint(canonical::SCHEMA).as_flattened().to_vec();
        s.save_mode.append(&mut inputs);
        let data = canonical::hash(&inputs);
        let original = crate::fixes::original_mode();
        let fixes = crate::fixes::global();
        let (on, rules) = shared_settings(original, |id| fixes.has(id));
        Ok(Self {
            schema: canonical::SCHEMA,
            build,
            data,
            rules,
            independent: s.save_mode.independent,
            original,
            fixes: on,
        })
    }
    /// Whether the other PC (`b`) can play with this one. The reason names what differs, as this PC's player
    /// reads it.
    pub fn check(&self, b: &Self) -> Result<(), String> {
        let known = |list: &[String]| {
            list.len() <= crate::fixes::SWITCHES.len()
                && list.windows(2).all(|w| w[0] < w[1])
                && list.iter().all(|id| shared_switches().any(|s| s == id))
        };
        if self.schema != b.schema {
            Err("Incompatible state schema".into())
        } else if self.build != b.build {
            Err("Incompatible game builds: use the same OpenGOC build on both PCs".into())
        } else if self.independent != b.independent {
            Err(if self.independent {
                "This PC runs in Independent mode (the independent pack) and the other PC does not. Start both the same way."
            } else {
                "The other PC runs in Independent mode (the independent pack) and this PC does not. Start this PC in Independent mode with the same pack, or the other PC without it."
            }
            .into())
        } else if !known(&b.fixes) || b.rules != rules_digest(b.original, |id| b.fixes.iter().any(|f| f == id)) {
            Err("Invalid compatibility handshake".into())
        } else if self.rules != b.rules {
            Err(fix_differences(self, b))
        } else if self.data != b.data {
            Err(if self.independent {
                "Incompatible scenario or data: the independent packs differ. Use the same pack on both PCs."
            } else {
                "Incompatible scenario or data: use the same game data on both PCs."
            }
            .into())
        } else {
            Ok(())
        }
    }
}

/// Which fix settings differ between this PC (`a`) and the other (`b`).
fn fix_differences(a: &Compatibility, b: &Compatibility) -> String {
    fn only<'a>(x: &'a Compatibility, y: &Compatibility) -> Vec<&'a str> {
        x.fixes.iter().filter(|id| !y.fixes.contains(id)).map(String::as_str).collect()
    }
    let mut out = String::from("Incompatible rules: the fix settings differ.");
    if a.original != b.original {
        out += if a.original {
            " This PC uses original behavior and the other does not."
        } else {
            " The other PC uses original behavior and this PC does not."
        };
    }
    for (list, whose) in [(only(a, b), "this PC"), (only(b, a), "the other PC")] {
        if !list.is_empty() {
            out += &format!(" On only on {whose}: {}.", list.join(", "));
        }
    }
    out + " Choose the same fixes in the launcher on both PCs."
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Request {
    Choose { gang: u8, colour: u8, revision: u32 },
    /// Host only: who may change the shared speed. Clears both ready marks.
    Rule { rule: SpeedRule, revision: u32 },
    LobbyReady(u32),
    Edit(Command),
    Ready(u32),
    /// Results seen: on to the next week.
    Next(u32),
    Live(Order),
    /// Resuming a saved game: this PC played the seat with this gang and colour in that game.
    Claim { manifest: Hash, gang: u8, colour: u8 },
    /// Host only: the game to play (lobby). Clears both ready marks.
    Game { game: super::lobby::Game, revision: u32 },
    /// The joining PC cannot play the host's choice of this lobby revision (no answer is sent).
    Lacks { revision: u32, what: super::lobby::Missing },
    /// The other player's answer to the host's proposal `id` (no answer is sent).
    Answer { id: u32, yes: bool, why: super::lobby::Refusal },
}

/// A seat's reconnect secret, bound by the host to the session and seat and replaced on every use. Never printed,
/// logged, saved or digested. It travels only inside the encrypted channel (the `Seat` message, and a reconnect's
/// join record).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token(pub [u8; 32]);
impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}
impl Token {
    /// 32 bytes from the operating system's random source.
    pub fn new() -> Result<Self, String> {
        Ok(Self(secure::random()?))
    }
    /// Comparison time does not depend on where the tokens differ.
    pub fn matches(&self, other: &[u8; 32]) -> bool {
        secure::same(&self.0, other)
    }
}

/// Why a checkpoint is being sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Purpose {
    /// After a mismatch: everyone rebuilds from the last agreed boundary.
    Recover,
    /// A reconnecting player catches up.
    Rejoin,
    /// A saved game resumes.
    Resume,
}
/// Largest transfer (a checkpoint plus its replay tail).
pub const MAX_TRANSFER: u64 = (super::checkpoint::MAX_BYTES as u64) + (1 << 20);
/// Bytes of one binary chunk frame.
pub const CHUNK: usize = MAX - HEADER - 1;

/// Whether an error from a link means the connection itself failed (lost, timed out, closed by the other side),
/// as opposed to a protocol fault that ends play.
pub fn link_failed(e: &str) -> bool {
    ["Connection lost", "Connection timed out", "Peer disconnected", "Peer not reading", "Peer stopped responding"].iter().any(|p| e.starts_with(p))
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Message {
    Hello(Compatibility),
    Request(Request),
    Roster {
        roster: Roster,
        rule: SpeedRule,
        ready: [bool; 2],
        revision: u32,
        answer: bool,
        /// The game the host chose.
        offer: super::lobby::Offer,
    },
    Start(u32),
    Decision {
        cmd: Command,
        accepted: Vec<bool>,
        prefix: u32,
    },
    PlanningReady {
        seat: u8,
        last: u32,
    },
    Continue {
        seat: u8,
        last: u32,
    },
    Boundary {
        phase: Phase,
        prefix: u32,
        state: Sections,
    },
    /// A live request the host did not queue (it raced the week's end).
    Dropped {
        seq: u32,
    },
    Grant(Batch),
    /// Windows of this week the client has run.
    Reached(u32),
    /// The host's state after window `window` of the week.
    Check {
        window: u32,
        state: Sections,
    },
    Ping,
    /// Host: a round-trip probe; the other side answers at once with the same number.
    Probe(u64),
    Echo(u64),
    /// The host's reconnect token for the receiving seat.
    Seat(Token),
    /// A checkpoint and replay tail follow in binary chunks.
    Transfer {
        purpose: Purpose,
        length: u64,
        hash: Hash,
    },
    /// Raw bytes of a transfer: a binary frame, never JSON (a text frame cannot claim to be one).
    #[serde(skip)]
    Chunk(Vec<u8>),
    /// The digest after rebuilding and replaying.
    Replayed(Sections),
    /// Recovery or rejoin agreed: continue from the rebuilt game.
    Resynced,
    /// The host resumes a saved game: the identity of the game and the seats it expects.
    Resume {
        manifest: Hash,
        roster: Roster,
        vacated: [bool; 2],
    },
    /// Client: its game differs from the host's window check; the host starts a recovery.
    Differs,
    /// The host asks the other player to agree to replacing the game (Load, Restart, New City).
    Propose { id: u32, what: super::lobby::Proposal },
    /// The host's proposal `id` no longer applies (the week moved on before the answer came).
    Withdrawn { id: u32 },
    /// Both agreed to Restart or New City: a fresh start of this game with the same seats.
    Relaunch { game: super::lobby::Game, revision: u32 },
}
pub trait Link {
    fn epoch(&self) -> u64;
    fn send(&mut self, message: Message) -> Result<(), String>;
    fn receive(&mut self) -> Result<Option<Message>, String>;
    fn flush(&mut self) -> Result<bool, String>;
}

fn error(e: std::io::Error) -> String {
    format!("Connection lost: {e}")
}
pub fn private(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}
/// Only private endpoints may use the short LAN code. Check both ends: a
/// forwarded port must not offer the weaker code to a public peer.
fn lan_code(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => private(v4),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}
/// An address a player typed: IPv4 (`192.168.1.5`, `203.0.113.7:40000`) or IPv6 in square brackets (`[2001:db8::5]`,
/// `[2001:db8::5]:40000`). Without a port, [`PORT`]. No names: the game never looks addresses up.
pub fn endpoint(text: &str) -> Result<SocketAddr, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Enter an address".into());
    }
    if let Ok(ip) = t.parse::<Ipv4Addr>() {
        return Ok(SocketAddr::new(ip.into(), PORT));
    }
    if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        let ip = inner.parse::<Ipv6Addr>().map_err(|_| "That IPv6 address is not valid")?;
        return Ok(SocketAddr::new(ip.into(), PORT));
    }
    if t.parse::<Ipv6Addr>().is_ok() {
        return Err(format!("Put an IPv6 address in square brackets, like [{t}]:{PORT}"));
    }
    t.parse::<SocketAddr>().map_err(|_| {
        if t.contains(|c: char| c.is_ascii_alphabetic()) && !t.contains('[') && !t.contains("::") {
            "Enter the host's IP address (numbers), not a name".to_string()
        } else {
            "Enter an IPv4 address like 192.168.1.5, or IPv6 in square brackets like [2001:db8::5], then :port if not 38421".to_string()
        }
    })
}
/// The address as players write it (IPv6 in brackets), with its port.
pub fn show(a: SocketAddr) -> String {
    a.to_string()
}
/// The LAN interface for discovery: a private or loopback IPv4 address, optionally with a port.
pub fn address(text: &str) -> Result<SocketAddrV4, String> {
    let addr = if let Ok(ip) = text.parse::<Ipv4Addr>() {
        SocketAddrV4::new(ip, PORT)
    } else {
        text.parse::<SocketAddrV4>()
            .map_err(|_| "Enter a private IPv4 address and optional port")?
    };
    if !private(*addr.ip()) {
        return Err("Only a private LAN or loopback address is allowed".into());
    }
    Ok(addr)
}
/// The only input to the game handshake is an admitted connection. The connector (secure.rs, via [`Gate`] and
/// [`Dial`], or a future relay) authenticates the borrowed credential against the session and seat over its own
/// secure channel *before* handing back a nonblocking stream. Do not derive Debug or Serialize for invitations or
/// put them in game messages.
pub struct Admission<'a> {
    pub seat: u8,
    pub session: u64,
    pub credential: Option<&'a [u8]>,
}
impl Admission<'_> {
    pub fn connect<S: Read + Write + 'static>(
        self,
        open: impl FnOnce(&Self) -> Result<S, String>,
    ) -> Result<Connection, String> {
        if self.seat > 1
            || (self.session == 0 && (self.seat == 0 || self.credential.is_some()))
            || self.credential.is_some_and(<[u8]>::is_empty)
        {
            return Err("Invalid session invitation".into());
        }
        let stream = open(&self)?;
        Ok(Connection {
            seat: self.seat,
            link: Box::new(Framed::new(stream, self.session)),
        })
    }
}

pub struct Connection {
    pub seat: u8,
    pub link: Box<dyn Link>,
}

/// A link that is gone, or a host playing on alone: sends are dropped and nothing arrives.
pub struct Closed(pub u64);
impl Link for Closed {
    fn epoch(&self) -> u64 {
        self.0
    }
    fn send(&mut self, _: Message) -> Result<(), String> {
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<Message>, String> {
        Ok(None)
    }
    fn flush(&mut self) -> Result<bool, String> {
        Ok(true)
    }
}

impl Connection {
    /// The host of a resumed game whose other seat the computer plays: no network at all.
    pub fn alone() -> Self {
        Connection { seat: 0, link: Box::new(Closed(nonce())) }
    }
    /// An admitted encrypted connection: `seat` is this side's seat for a first join (the host's is 0), or the
    /// returning player's seat for a reconnect the host admitted.
    fn admitted(secure: Secure<NetStream>, seat: u8, session: u64, credential: Option<&[u8]>) -> Result<Self, String> {
        Admission { seat, session, credential }.connect(|_| Ok(secure))
    }
}

/// What the game window keeps to bring a lost player back: the host's gate, or the host's address and key.
/// Sockets stay in this file.
pub struct Rejoin {
    gate: Option<Gate>,
    remote: Option<(SocketAddr, Key)>,
    dialing: Option<Dial>,
}
impl Rejoin {
    pub fn host(gate: Gate) -> Self {
        Self { gate: Some(gate), remote: None, dialing: None }
    }
    /// The joining side: the host's address and the whole fingerprint of the key it proved when we joined.
    pub fn client(remote: SocketAddr, host: Key) -> Self {
        Self { gate: None, remote: Some((remote, host)), dialing: None }
    }
    /// Host: a connection that presents a seat's current token inside the channel, if one has arrived.
    pub fn accept(&mut self, token: impl Fn(u8, &[u8; 32]) -> bool) -> Option<Connection> {
        let g = self.gate.as_mut()?;
        g.open = None;
        match g.poll(token)? {
            Arrival::Rejoin(c) => Some(c),
            Arrival::Join(_) => None,
        }
    }
    /// Client: starts dialing the host again on its own thread (once at a time), presenting `token` for `seat`.
    pub fn dial(&mut self, seat: u8, session: u64, token: &Token) -> bool {
        let Some((remote, key)) = self.remote else { return false };
        if self.dialing.is_some() {
            return false;
        }
        let record = JoinRecord { rejoin: true, seat, session, secret: token.0.to_vec() };
        self.dialing = Some(Dial::start(remote, Pin::Full(key), record, usize::MAX));
        true
    }
    /// Client: the finished dial as a reconnect, or why it failed.
    pub fn dialed(&mut self) -> Option<Result<Connection, String>> {
        let r = self.dialing.as_mut()?.poll()?;
        self.dialing = None;
        Some(r.map(|(c, _)| c))
    }
}

/// The TCP stream under the encrypted channel. `fragment` limits each write (tests of split records).
pub struct NetStream {
    stream: TcpStream,
    fragment: usize,
}
impl Read for NetStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stream.read(buf)
    }
}
impl Write for NetStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.stream.write(&buf[..buf.len().min(self.fragment)])
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}
fn net(socket: TcpStream, fragment: usize) -> Result<NetStream, String> {
    socket.set_nonblocking(true).map_err(error)?;
    socket.set_nodelay(true).map_err(error)?;
    Ok(NetStream { stream: socket, fragment: fragment.max(1) })
}

/// Connections the host vets at once; more are closed on arrival.
pub const ARRIVING: usize = 8;
/// What the host's gate let in.
pub enum Arrival {
    /// A first join with a valid invitation: the host's own connection (seat 0).
    Join(Connection),
    /// A reconnect with a seat's token: that seat's connection.
    Rejoin(Connection),
}
/// The host's listening socket. Every arriving connection runs the handshake and presents its join record on
/// its own, within a time limit, so a silent or wrong connection never takes the seat or ends hosting.
pub struct Gate {
    listener: TcpListener,
    key: HostKey,
    invites: Invites,
    arriving: Vec<(Admitting<NetStream>, SocketAddr)>,
    leaving: Vec<(Secure<NetStream>, Instant)>,
    /// The seat a first join may take; none once the game has its players.
    pub open: Option<u8>,
    /// The latest refused or dropped connection, for the host's page.
    pub note: Option<String>,
    /// Test hooks: each write's size limit, and the time an arriving connection may take.
    pub fragment: usize,
    pub limit: Duration,
}
impl Gate {
    pub fn bind(at: SocketAddr) -> Result<Self, String> {
        let listener = TcpListener::bind(at).map_err(|e| format!("Cannot host on {at}: {e}"))?;
        listener.set_nonblocking(true).map_err(error)?;
        Ok(Self {
            listener,
            key: HostKey::new()?,
            invites: Invites::new(secure::session()?),
            arriving: vec![],
            leaving: vec![],
            open: Some(1),
            note: None,
            fragment: usize::MAX,
            limit: secure::HANDSHAKE,
        })
    }
    pub fn local(&self) -> Result<SocketAddr, String> {
        self.listener.local_addr().map_err(error)
    }
    /// The hosting's session number (a label, not a secret).
    pub fn session(&self) -> u64 {
        self.invites.session
    }
    /// A new invitation for the open seat; any earlier one stops working.
    pub fn invite(&mut self, life: Duration) -> Result<Invitation, String> {
        self.invites.issue(&self.key, self.open.unwrap_or(1), life)
    }
    /// The current invitation was withdrawn after too many wrong codes.
    pub fn withdrawn(&self) -> bool {
        self.invites.withdrawn()
    }
    /// Admits at most one connection per call. `token` answers whether a reconnect's secret is a seat's current
    /// token.
    pub fn poll(&mut self, token: impl Fn(u8, &[u8; 32]) -> bool) -> Option<Arrival> {
        // a refused connection gets a moment to read why
        self.leaving.retain_mut(|(s, since)| since.elapsed() < Duration::from_secs(2) && matches!(s.push(), Ok(false)));
        for _ in 0..ARRIVING {
            let Ok((s, from)) = self.listener.accept() else { break };
            if self.arriving.len() >= ARRIVING {
                continue;
            }
            match net(s, self.fragment).and_then(|n| Admitting::new(n, &self.key)) {
                Ok(mut a) => {
                    a.limit = self.limit;
                    self.arriving.push((a, from));
                }
                Err(e) => self.note = Some(e),
            }
        }
        let mut i = 0;
        while i < self.arriving.len() {
            match self.arriving[i].0.poll() {
                Admit::Waiting => i += 1,
                Admit::Failed(e) => {
                    let (_, from) = self.arriving.swap_remove(i);
                    self.note = Some(format!("Closed a connection from {from}: {e}"));
                }
                Admit::Record(j) => {
                    let (mut a, from) = self.arriving.swap_remove(i);
                    let verdict = self.judge(from.ip(), &j, &token);
                    if a.answer(verdict, self.session()).is_err() {
                        continue;
                    }
                    if verdict != Verdict::Admitted {
                        self.note = Some(format!("Refused a connection from {from}: {}", verdict.message()));
                        self.leaving.push((a.secure, Instant::now()));
                        continue;
                    }
                    let session = self.session();
                    let c = if j.rejoin {
                        Connection::admitted(a.secure, j.seat, session, Some(&j.secret)).map(Arrival::Rejoin)
                    } else {
                        self.open = None;
                        Connection::admitted(a.secure, 0, session, None).map(Arrival::Join)
                    };
                    match c {
                        Ok(c) => return Some(c),
                        Err(e) => self.note = Some(e),
                    }
                }
            }
        }
        None
    }
    fn judge(&mut self, from: IpAddr, j: &JoinRecord, token: &impl Fn(u8, &[u8; 32]) -> bool) -> Verdict {
        if j.rejoin {
            let ok = j.session == self.session() && <&[u8; 32]>::try_from(&j.secret[..]).is_ok_and(|t| token(j.seat, t));
            return if ok { Verdict::Admitted } else { Verdict::RejoinRefused };
        }
        if self.open.is_none() {
            return Verdict::Full;
        }
        if j.secret.len() == 4 && !lan_code(from) {
            return Verdict::LanOnly;
        }
        self.invites.check(j, Instant::now())
    }
}

/// A join or reconnect in progress: the connection, the handshake and the join record run on their own thread,
/// so the window keeps drawing.
pub struct Dial {
    pub remote: SocketAddr,
    seat: u8,
    secret: Vec<u8>,
    result: std::sync::mpsc::Receiver<Result<(Secure<NetStream>, u64, Key), String>>,
    done: bool,
}
fn reach(remote: SocketAddr, e: std::io::Error) -> String {
    match e.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => format!(
            "No answer from {remote} within {} s. Check the address and port, and that the host's router forwards the port to the host.",
            CONNECT.as_secs()
        ),
        ErrorKind::ConnectionRefused => format!("{remote} refused the connection: nothing is hosting on that port."),
        _ => format!("Cannot reach {remote}: {e}"),
    }
}
impl Dial {
    pub fn start(remote: SocketAddr, pin: Pin, record: JoinRecord, fragment: usize) -> Self {
        let (send, result) = std::sync::mpsc::channel();
        let (seat, secret) = (record.seat, record.secret.clone());
        std::thread::spawn(move || {
            if matches!(pin, Pin::Prefix(_)) && !lan_code(remote.ip()) {
                let _ = send.send(Err(Verdict::LanOnly.message().into()));
                return;
            }
            let r = TcpStream::connect_timeout(&remote, CONNECT)
                .map_err(|e| reach(remote, e))
                .and_then(|s| net(s, fragment))
                .and_then(|n| secure::join(n, pin, &record, Instant::now() + secure::HANDSHAKE));
            let _ = send.send(r);
        });
        Self { remote, seat, secret, result, done: false }
    }
    /// A first join with an invitation or LAN code. The ticket's own address wins over `remote`.
    pub fn join(remote: SocketAddr, ticket: &secure::Ticket, fragment: usize) -> Self {
        Self::start(remote, ticket.pin, ticket.record(), fragment)
    }
    /// The admitted connection and the host's whole key fingerprint, or why it failed; once, then nothing.
    pub fn poll(&mut self) -> Option<Result<(Connection, Key), String>> {
        if self.done {
            return None;
        }
        let r = self.result.try_recv();
        self.done = !matches!(r, Err(std::sync::mpsc::TryRecvError::Empty));
        match r {
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Ok(Ok((s, session, key))) => Some(Connection::admitted(s, self.seat, session, Some(&self.secret)).map(|c| (c, key))),
            Ok(Err(e)) => Some(Err(e)),
            Err(_) => Some(Err("Cannot reach the host".into())),
        }
    }
}

/// Test mode only (`--lan-check`): an admitted channel without the game frames, for sending frames by hand.
pub fn join_raw(remote: SocketAddr, t: &secure::Ticket) -> Result<Secure<NetStream>, String> {
    let s = TcpStream::connect_timeout(&remote, CONNECT).map_err(|e| reach(remote, e))?;
    secure::join(net(s, usize::MAX)?, t.pin, &t.record(), Instant::now() + secure::HANDSHAKE).map(|r| r.0)
}

struct Framed<S> {
    socket: S,
    epoch: u64,
    rx: u64,
    tx: u64,
    input: Vec<u8>,
    queue: VecDeque<Vec<u8>>,
    offset: usize,
    last_write: Instant,
    last_read: Instant,
    rate: (Instant, u32),
}
impl<S> Framed<S> {
    fn new(socket: S, epoch: u64) -> Self {
        let now = Instant::now();
        Self {
            socket,
            epoch,
            rx: 0,
            tx: 0,
            input: vec![],
            queue: VecDeque::new(),
            offset: 0,
            last_write: now,
            last_read: now,
            rate: (now, 0),
        }
    }
}

fn size(header: &[u8]) -> Result<usize, String> {
    let n = u32::from_le_bytes(header.try_into().map_err(|_| "Truncated length")?) as usize;
    if !(HEADER + 1..=MAX).contains(&n) {
        return Err("Invalid frame length".into());
    }
    Ok(n + 4)
}
fn decode(body: &[u8], epoch: u64, seq: u64) -> Result<(u64, Message), String> {
    if body.len() <= HEADER || body.len() > MAX {
        return Err("Malformed frame".into());
    }
    let version = u16::from_le_bytes(body[..2].try_into().unwrap());
    let session = u64::from_le_bytes(body[2..10].try_into().unwrap());
    let number = u64::from_le_bytes(body[10..18].try_into().unwrap());
    if version != VERSION {
        return Err("Incompatible protocol".into());
    }
    if session == 0 || (epoch != 0 && session != epoch) || number != seq {
        return Err("Stale session or frame sequence".into());
    }
    // A binary chunk: marker byte 0, then raw bytes. JSON never starts with 0.
    if body[HEADER] == 0 {
        if body.len() == HEADER + 1 {
            return Err("Invalid transfer chunk".into());
        }
        return Ok((session, Message::Chunk(body[HEADER + 1..].to_vec())));
    }
    // This version admits only ASCII tags, no escaped or user-provided strings.
    if body[HEADER..].contains(&b'\\')
        || body[HEADER..]
            .split(|&c| c == b'"')
            .skip(1)
            .step_by(2)
            .any(|s| s.len() > 1024)
    {
        return Err("Invalid text in frame".into());
    }
    let mut d = serde_json::Deserializer::from_slice(&body[HEADER..]);
    let msg = Message::deserialize(&mut d).map_err(|_| "Malformed message")?;
    d.end().map_err(|_| "Trailing frame data")?;
    Ok((session, msg))
}
impl<S: Read + Write> Link for Framed<S> {
    fn epoch(&self) -> u64 {
        self.epoch
    }
    fn send(&mut self, message: Message) -> Result<(), String> {
        if self.queue.len() >= QUEUE || self.epoch == 0 {
            return Err("Send queue full or no session".into());
        }
        let mut out = vec![0u8; 4];
        out.extend(VERSION.to_le_bytes());
        out.extend(self.epoch.to_le_bytes());
        out.extend(self.tx.to_le_bytes());
        if let Message::Chunk(bytes) = &message {
            if bytes.is_empty() || bytes.len() > CHUNK {
                return Err("Invalid transfer chunk".into());
            }
            out.push(0);
            out.extend(bytes);
        } else {
            serde_json::to_writer(&mut out, &message).map_err(|e| e.to_string())?;
        }
        let n = out.len() - 4;
        if n > MAX {
            return Err("Message too large".into());
        }
        out[..4].copy_from_slice(&(n as u32).to_le_bytes());
        self.tx = self.tx.checked_add(1).ok_or("Frame sequence exhausted")?;
        if self.queue.is_empty() {
            self.last_write = Instant::now();
        }
        self.queue.push_back(out);
        Ok(())
    }
    fn flush(&mut self) -> Result<bool, String> {
        while let Some(front) = self.queue.front() {
            if self.last_write.elapsed() > TIMEOUT {
                return Err("Peer not reading".into());
            }
            match self.socket.write(&front[self.offset..]) {
                Ok(0) => return Err("Peer disconnected".into()),
                Ok(n) => self.offset += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(error(e)),
            }
            if self.offset == front.len() {
                self.queue.pop_front();
                self.offset = 0;
                self.last_write = Instant::now();
            } else {
                break;
            }
        }
        match self.socket.flush() {
            Ok(()) => Ok(self.queue.is_empty()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(false),
            Err(e) => Err(error(e)),
        }
    }
    fn receive(&mut self) -> Result<Option<Message>, String> {
        if self.last_read.elapsed() > TIMEOUT {
            return Err("Connection timed out".into());
        }
        let mut buf = [0u8; 8192];
        loop {
            let total = if self.input.len() < 4 {
                4
            } else {
                size(&self.input[..4])?
            };
            if self.input.len() == total {
                // a bucket of BURST_FRAMES that refills at RATE a second
                let refill = (self.rate.0.elapsed().as_secs_f64() * f64::from(RATE)) as u32;
                if refill > 0 {
                    self.rate = (Instant::now(), self.rate.1.saturating_sub(refill));
                }
                self.rate.1 += 1;
                if self.rate.1 > BURST_FRAMES {
                    return Err("Message rate exceeded".into());
                }
                let (epoch, msg) = decode(&self.input[4..], self.epoch, self.rx)?;
                self.epoch = epoch;
                self.rx = self.rx.checked_add(1).ok_or("Frame sequence exhausted")?;
                self.input.clear();
                self.last_read = Instant::now();
                return Ok(Some(msg));
            }
            let n = buf.len().min(total - self.input.len());
            match self.socket.read(&mut buf[..n]) {
                Ok(0) => return Err("Peer disconnected".into()),
                Ok(n) => self.input.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(error(e)),
            }
        }
    }
}

pub fn nonce() -> u64 {
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new()
        .hash_one(0u8)
        .max(1)
}

// Fixed-size query and reply (no amplification). No user-supplied text: display the sender's address.
const MAGIC: &[u8; 4] = b"OGOC";
fn record(nonce: u64, port: u16) -> [u8; 24] {
    let mut b = [0u8; 24];
    b[..4].copy_from_slice(MAGIC);
    b[4..6].copy_from_slice(&VERSION.to_le_bytes());
    b[6..14].copy_from_slice(&nonce.to_le_bytes());
    b[14..16].copy_from_slice(&port.to_le_bytes());
    if port != 0 {
        b[16..].copy_from_slice(&[1, 2, 1, b'L', b'A', b'N', 0, 0]);
    }
    b
}
/// A host's answer to one datagram: only an exact, nonzero query gets a reply of the same size.
fn answer(packet: &[u8], port: u16) -> Option<[u8; 24]> {
    let id = u64::from_le_bytes(packet.get(6..14)?.try_into().ok()?);
    (id != 0 && packet == record(id, 0)).then(|| record(id, port))
}
/// The join port in a host's reply to our own query.
fn reply(packet: &[u8], query: u64) -> Option<u16> {
    let join = u16::from_le_bytes(packet.get(14..16)?.try_into().ok()?);
    (join != 0 && packet == record(query, join)).then_some(join)
}
/// Datagrams read per poll, so junk on the port cannot hide a reply for long.
const BURST: usize = 16;
/// A lost broadcast is not answered, so a search repeats its query a few times.
const QUERIES: u32 = 4;
const REPEAT: Duration = Duration::from_secs(3);
pub struct Discovery {
    socket: UdpSocket,
    last: Instant,
    query: u64,
    destination: Ipv4Addr,
    sent: u32,
}
impl Discovery {
    pub fn open(ip: Ipv4Addr, host: bool) -> Result<Self, String> {
        if !private(ip) {
            return Err("Select a private interface".into());
        }
        let socket = UdpSocket::bind((ip, if host { PORT } else { 0 })).map_err(error)?;
        socket.set_nonblocking(true).map_err(error)?;
        let query = if host { 0 } else { nonce() };
        let destination = if ip.is_loopback() {
            Ipv4Addr::LOCALHOST
        } else {
            Ipv4Addr::BROADCAST
        };
        if !host && !ip.is_loopback() {
            socket.set_broadcast(true).map_err(error)?;
            socket.set_ttl(1).map_err(error)?;
        }
        let mut d = Self {
            socket,
            last: Instant::now() - Duration::from_secs(1),
            query,
            destination,
            sent: 0,
        };
        if !host {
            d.ask().map_err(error)?;
        }
        Ok(d)
    }
    fn ask(&mut self) -> std::io::Result<()> {
        self.sent += 1;
        self.last = Instant::now();
        self.socket
            .send_to(&record(self.query, 0), (self.destination, PORT))
            .map(|_| ())
    }
    pub fn poll(&mut self, port: u16) -> Option<SocketAddrV4> {
        if self.query != 0 && self.sent < QUERIES && self.last.elapsed() >= REPEAT {
            let _ = self.ask();
        }
        let mut b = [0u8; 513];
        for _ in 0..BURST {
            let (n, std::net::SocketAddr::V4(source)) = self.socket.recv_from(&mut b).ok()? else {
                continue;
            };
            if !private(*source.ip()) {
                continue;
            }
            let packet = &b[..n];
            if self.query == 0 {
                if let Some(out) = answer(packet, port) {
                    if self.last.elapsed() >= Duration::from_millis(250) {
                        self.last = Instant::now();
                        let _ = self.socket.send_to(&out, source);
                    }
                }
            } else if let Some(join) = reply(packet, self.query) {
                return Some(SocketAddrV4::new(*source.ip(), join));
            }
        }
        None
    }
}

#[cfg(test)]
mod fuzz;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn admission_binds_the_first_frame_without_sending_a_credential() {
        use std::io::Cursor;
        let invite = |session| Admission {
            seat: 1,
            session,
            credential: Some(b"test-only"),
        };
        assert!(invite(0)
            .connect::<Cursor<Vec<u8>>>(|_| unreachable!())
            .is_err());
        let mut frame = Framed::new(Cursor::new(Vec::new()), 25);
        frame.send(Message::Ping).unwrap();
        assert!(frame.flush().unwrap());
        let bytes = frame.socket.into_inner();
        assert_eq!(&bytes[4 + HEADER..], br#""Ping""#);
        for session in [25, 26] {
            let mut connection = invite(session)
                .connect(|invitation| {
                    assert_eq!(invitation.credential.unwrap(), b"test-only");
                    Ok(Cursor::new(bytes.clone()))
                })
                .unwrap();
            assert_eq!(connection.link.epoch(), session);
            assert_eq!(
                matches!(connection.link.receive(), Ok(Some(Message::Ping))),
                session == 25
            );
        }
    }

    #[test]
    fn internet_requires_the_full_invitation() {
        let mut gate = Gate::bind(endpoint("127.0.0.1:0").unwrap()).unwrap();
        let invite = gate.invite(secure::INVITE_LIFE).unwrap();
        let short = secure::ticket(&invite.code()).unwrap().record();
        for host in ["203.0.113.7:40000", "[2001:db8::5]:40000", "[::ffff:203.0.113.7]:40000"] {
            let addr = endpoint(host).unwrap();
            assert_eq!(addr.port(), 40000);
            assert_eq!(gate.judge(addr.ip(), &short, &|_, _| false), Verdict::LanOnly);
        }
        assert!(endpoint("2001:db8::5").is_err());
        assert!(endpoint("host.example:40000").is_err());
        assert!(lan_code(endpoint("[::1]").unwrap().ip()));
        let public = "203.0.113.7:40000";
        let long = secure::ticket(&invite.text(public)).unwrap().record();
        assert_eq!(gate.judge(endpoint(public).unwrap().ip(), &long, &|_, _| false), Verdict::Admitted);
    }

    #[test]
    fn rejects_bad_frames_and_addresses() {
        assert!(address("127.0.0.1:0").is_ok());
        assert!(address("0.0.0.0").is_err());
        for n in [0, 1, HEADER as u32, MAX as u32 + 1, u32::MAX] {
            assert!(size(&n.to_le_bytes()).is_err());
        }
        let mut b = VERSION.to_le_bytes().to_vec();
        b.extend(1u64.to_le_bytes());
        b.extend(0u64.to_le_bytes());
        b.extend(br#""Ping""#);
        assert!(decode(&b, 1, 0).is_ok());
        for i in 0..b.len() {
            assert!(decode(&b[..i], 1, 0).is_err());
        }
        assert!(decode(&b, 2, 0).is_err());
        assert!(decode(&b, 1, 1).is_err());
        b.push(0);
        assert!(decode(&b, 1, 0).is_err());
    }
}
