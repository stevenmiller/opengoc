// SPDX-License-Identifier: GPL-3.0-or-later
//! The encrypted, authenticated channel under the game frames, and the invitations that open it. OpenGOC's own
//! protocol (design: docs/multiplayer-design.md, "Phase (c)"); nothing here concerns the original game.
//!
//! - **Channel.** Noise `NX` with X25519, ChaCha20-Poly1305 and SHA-256 (the `snow` crate, pure Rust). The host
//!   proves it holds the private half of its key; the joining player checks that key against the pin from the
//!   invitation before sending anything secret. Each record is a 2-byte big-endian length and one Noise message
//!   (at most 16 KiB of data and a 16-byte tag). Noise numbers the messages itself, so a replayed, reordered,
//!   changed or forged record fails to decrypt and ends the connection.
//! - **Admission.** The first record inside the channel is the player's join record (an invitation's credential,
//!   or a seat's reconnect token); the host answers with one verdict record. Game frames start only after an
//!   admitted verdict. The session number is in both, as a label: it is never a credential.
//! - **Invitations.** A host key is made fresh for each hosting, so an invitation names one hosting. Each
//!   invitation holds a single-use secret bound to the session and seat, valid for [`INVITE_LIFE`]. Its long form
//!   (for internet play, pasted) carries the address, the whole key fingerprint and a 16-byte secret; its short
//!   form (the LAN code shown on the host's screen) carries a 5-byte fingerprint prefix and a 4-byte secret, and
//!   the address comes from the LAN list or the address box.
//!
//! No sockets here: the channel runs over any ordered byte stream (transport.rs supplies TCP).
use std::io::{self, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

pub const NOISE: &str = "Noise_NX_25519_ChaChaPoly_SHA256";
/// Mixed into the handshake: a different program or protocol version fails the handshake instead of misreading.
const PROLOGUE: &[u8] = b"OpenGOC multiplayer channel 1";
/// Data bytes per encrypted record.
pub const RECORD: usize = 16 * 1024;
const TAG: usize = 16;
/// Encrypted bytes waiting for the socket before writes push back.
const BACKLOG: usize = 128 * 1024;
/// A connection that takes no written bytes for this long has a peer that is not reading.
pub const STALL: Duration = Duration::from_secs(30);
/// Time allowed for a connection to finish the handshake and its join record.
pub const HANDSHAKE: Duration = Duration::from_secs(10);
/// How long an invitation can be used.
pub const INVITE_LIFE: Duration = Duration::from_secs(15 * 60);
/// Wrong short codes accepted before the host withdraws the current invitation.
pub const MAX_WRONG: u32 = 20;

pub type Key = [u8; 32];

/// Random bytes from the operating system.
pub fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    platform::os_random::fill(&mut b)?;
    Ok(b)
}
/// A random nonzero session number. Not secret.
pub fn session() -> Result<u64, String> {
    Ok(u64::from_le_bytes(random()?).max(1))
}

struct OsRandom;
impl snow::types::Random for OsRandom {
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), snow::Error> {
        platform::os_random::fill(dest).map_err(|_| snow::Error::Rng)
    }
}
/// snow's own primitives, with the operating system's random source.
struct Resolver;
use snow::resolvers::CryptoResolver;
impl CryptoResolver for Resolver {
    fn resolve_rng(&self) -> Option<Box<dyn snow::types::Random>> {
        Some(Box::new(OsRandom))
    }
    fn resolve_dh(&self, c: &snow::params::DHChoice) -> Option<Box<dyn snow::types::Dh>> {
        snow::resolvers::DefaultResolver.resolve_dh(c)
    }
    fn resolve_hash(&self, c: &snow::params::HashChoice) -> Option<Box<dyn snow::types::Hash>> {
        snow::resolvers::DefaultResolver.resolve_hash(c)
    }
    fn resolve_cipher(&self, c: &snow::params::CipherChoice) -> Option<Box<dyn snow::types::Cipher>> {
        snow::resolvers::DefaultResolver.resolve_cipher(c)
    }
}
fn builder<'a>() -> snow::Builder<'a> {
    snow::Builder::with_resolver(NOISE.parse().expect("Noise pattern"), Box::new(Resolver))
}
fn noise_error(e: snow::Error) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, format!("Damaged or forged data on the encrypted connection ({e})"))
}

/// The host's key pair for one hosting. The private half never leaves this value and is cleared on drop.
pub struct HostKey {
    private: Vec<u8>,
    public: Key,
}
impl HostKey {
    pub fn new() -> Result<Self, String> {
        let k = builder().generate_keypair().map_err(|e| format!("Cannot make a host key: {e}"))?;
        let public = k.public.as_slice().try_into().map_err(|_| "Bad host key")?;
        Ok(Self { private: k.private, public })
    }
    pub fn fingerprint(&self) -> Key {
        fingerprint(&self.public)
    }
}
impl Drop for HostKey {
    fn drop(&mut self) {
        self.private.iter_mut().for_each(|b| *b = 0);
    }
}
impl std::fmt::Debug for HostKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostKey(..)")
    }
}
/// What an invitation pins: SHA-256 over a label and the host's public key.
pub fn fingerprint(public: &[u8]) -> Key {
    let mut b = b"OpenGOC host key\0".to_vec();
    b.extend(public);
    canonical::hash(&b)
}

/// The host identity a joining player expects.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pin {
    Full(Key),
    /// The first bytes of the fingerprint (a LAN code).
    Prefix([u8; 5]),
}
impl Pin {
    pub fn matches(&self, fp: &Key) -> bool {
        match self {
            Pin::Full(k) => same(k, fp),
            Pin::Prefix(p) => same(p, &fp[..5]),
        }
    }
}
impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin(..)")
    }
}
/// Equal-length comparison whose time does not depend on where the bytes differ.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

enum Noise {
    Handshake(Box<snow::HandshakeState>),
    Transport(Box<snow::TransportState>),
    /// Between the two, only while switching.
    Gone,
}

/// An encrypted connection over `S`. Before [`Secure::handshake`] returns true only handshake records pass; after
/// it, [`Read`] and [`Write`] carry the plain bytes. Nonblocking: a `WouldBlock` from the socket is passed on.
pub struct Secure<S> {
    socket: S,
    noise: Noise,
    rx: Vec<u8>,
    plain: Vec<u8>,
    at: usize,
    tx: Vec<u8>,
    sent: usize,
    stalled: Option<Instant>,
    /// How long the socket may refuse written bytes before the connection counts as stuck.
    pub stall: Duration,
    remote: Option<Key>,
    eof: bool,
}
impl<S: Read + Write> Secure<S> {
    fn new(socket: S, hs: snow::HandshakeState) -> Self {
        Self {
            socket,
            noise: Noise::Handshake(Box::new(hs)),
            rx: vec![],
            plain: vec![],
            at: 0,
            tx: vec![],
            sent: 0,
            stalled: None,
            stall: STALL,
            remote: None,
            eof: false,
        }
    }
    /// The joining side: sends the first handshake message.
    pub fn client(socket: S) -> Result<Self, String> {
        let hs = builder()
            .prologue(PROLOGUE)
            .and_then(|b| b.build_initiator())
            .map_err(|e| format!("Cannot start the encrypted connection: {e}"))?;
        let mut s = Self::new(socket, hs);
        let mut buf = [0u8; 256];
        let Noise::Handshake(hs) = &mut s.noise else { unreachable!() };
        let n = hs.write_message(&[], &mut buf).map_err(|e| e.to_string())?;
        s.queue(&buf[..n]);
        Ok(s)
    }
    /// The host side with its key; waits for the first handshake message.
    pub fn host(socket: S, key: &HostKey) -> Result<Self, String> {
        let hs = builder()
            .prologue(PROLOGUE)
            .and_then(|b| b.local_private_key(&key.private))
            .and_then(|b| b.build_responder())
            .map_err(|e| format!("Cannot start the encrypted connection: {e}"))?;
        Ok(Self::new(socket, hs))
    }
    /// The host's public key, as proved in the handshake (joining side only).
    pub fn remote(&self) -> Option<Key> {
        self.remote
    }
    pub fn get_ref(&self) -> &S {
        &self.socket
    }
    /// Advances the handshake. True once the channel is ready.
    pub fn handshake(&mut self) -> io::Result<bool> {
        self.push()?;
        if matches!(self.noise, Noise::Transport(_)) {
            return Ok(true);
        }
        let Some(m) = self.record()? else { return Ok(false) };
        let Noise::Handshake(hs) = &mut self.noise else { unreachable!() };
        let mut payload = [0u8; 256];
        hs.read_message(&m, &mut payload).map_err(noise_error)?;
        if hs.is_my_turn() && !hs.is_handshake_finished() {
            let mut buf = [0u8; 256];
            let n = hs.write_message(&[], &mut buf).map_err(noise_error)?;
            self.queue(&buf[..n]);
        }
        let Noise::Handshake(hs) = &mut self.noise else { unreachable!() };
        if !hs.is_handshake_finished() {
            return Err(io::Error::new(ErrorKind::InvalidData, "Unexpected handshake"));
        }
        if hs.is_initiator() {
            let k: Key = hs
                .get_remote_static()
                .and_then(|k| k.try_into().ok())
                .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "The host sent no identity"))?;
            self.remote = Some(k);
        }
        let Noise::Handshake(hs) = std::mem::replace(&mut self.noise, Noise::Gone) else { unreachable!() };
        self.noise = Noise::Transport(Box::new(hs.into_transport_mode().map_err(noise_error)?));
        self.push()?;
        Ok(true)
    }
    fn queue(&mut self, record: &[u8]) {
        if self.sent > BACKLOG {
            self.tx.drain(..self.sent);
            self.sent = 0;
        }
        self.tx.extend((record.len() as u16).to_be_bytes());
        self.tx.extend(record);
    }
    /// Writes queued bytes to the socket. True when none are left.
    pub fn push(&mut self) -> io::Result<bool> {
        while self.sent < self.tx.len() {
            match self.socket.write(&self.tx[self.sent..]) {
                Ok(0) => return Err(io::Error::new(ErrorKind::WriteZero, "Peer disconnected")),
                Ok(n) => {
                    self.sent += n;
                    self.stalled = None;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    let since = *self.stalled.get_or_insert_with(Instant::now);
                    if since.elapsed() > self.stall {
                        return Err(io::Error::new(ErrorKind::TimedOut, "Peer not reading"));
                    }
                    return Ok(false);
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        self.tx.clear();
        self.sent = 0;
        Ok(true)
    }
    /// One whole record from the socket, if it has arrived.
    fn record(&mut self) -> io::Result<Option<Vec<u8>>> {
        let handshake = matches!(self.noise, Noise::Handshake(_));
        loop {
            let need = if self.rx.len() < 2 {
                2
            } else {
                let n = usize::from(u16::from_be_bytes([self.rx[0], self.rx[1]]));
                let ok = if handshake { (32..=256).contains(&n) } else { (TAG + 1..=RECORD + TAG).contains(&n) };
                if !ok {
                    return Err(io::Error::new(ErrorKind::InvalidData, "Invalid encrypted record"));
                }
                2 + n
            };
            if self.rx.len() == need && need > 2 {
                let m = self.rx[2..].to_vec();
                self.rx.clear();
                return Ok(Some(m));
            }
            let mut buf = [0u8; 4096];
            let want = (need - self.rx.len()).min(buf.len());
            match self.socket.read(&mut buf[..want]) {
                Ok(0) if self.rx.is_empty() => {
                    self.eof = true;
                    return Err(io::Error::new(ErrorKind::UnexpectedEof, "Peer disconnected"));
                }
                Ok(0) => return Err(io::Error::new(ErrorKind::UnexpectedEof, "Connection lost: cut off mid-record")),
                Ok(n) => self.rx.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => return Ok(None),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
    /// Sends `data` as one encrypted record.
    pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
        let Noise::Transport(t) = &mut self.noise else {
            return Err(io::Error::new(ErrorKind::NotConnected, "Handshake not finished"));
        };
        if data.is_empty() || data.len() > RECORD {
            return Err(io::Error::new(ErrorKind::InvalidInput, "Invalid record size"));
        }
        let mut out = vec![0u8; data.len() + TAG];
        let n = t.write_message(data, &mut out).map_err(noise_error)?;
        self.queue(&out[..n]);
        self.push().map(|_| ())
    }
    /// One decrypted record, if it has arrived (for the join record and verdict, before the game's frames).
    pub fn message(&mut self) -> io::Result<Option<Vec<u8>>> {
        if !matches!(self.noise, Noise::Transport(_)) || self.at < self.plain.len() {
            return Err(io::Error::new(ErrorKind::InvalidData, "Unexpected record"));
        }
        let Some(m) = self.record()? else { return Ok(None) };
        let Noise::Transport(t) = &mut self.noise else { unreachable!() };
        let mut out = vec![0u8; m.len()];
        let n = t.read_message(&m, &mut out).map_err(noise_error)?;
        out.truncate(n);
        Ok(Some(out))
    }
}
impl<S> std::fmt::Debug for Secure<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secure(..)")
    }
}
impl<S: Read + Write> Read for Secure<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.at == self.plain.len() {
            if self.eof {
                return Ok(0);
            }
            let m = match self.message() {
                Ok(Some(m)) => m,
                Ok(None) => return Err(ErrorKind::WouldBlock.into()),
                Err(_) if self.eof => return Ok(0),
                Err(e) => return Err(e),
            };
            self.plain = m;
            self.at = 0;
        }
        let n = buf.len().min(self.plain.len() - self.at);
        buf[..n].copy_from_slice(&self.plain[self.at..self.at + n]);
        self.at += n;
        if self.at == self.plain.len() {
            self.plain.clear();
            self.at = 0;
        }
        Ok(n)
    }
}
impl<S: Read + Write> Write for Secure<S> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.push()?;
        // A checkpoint frame spans several records. Accept all of them in
        // this pump if the socket drains; never wait a UI frame per record.
        let mut written = 0;
        for part in buf.chunks(RECORD) {
            if self.tx.len() - self.sent + part.len() + TAG + 2 > BACKLOG {
                break;
            }
            self.send(part)?;
            written += part.len();
        }
        if written == 0 {
            return Err(ErrorKind::WouldBlock.into());
        }
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.push()? {
            self.socket.flush()
        } else {
            Err(ErrorKind::WouldBlock.into())
        }
    }
}

/// What a joining player presents inside the channel.
#[derive(Clone, PartialEq, Eq)]
pub struct JoinRecord {
    /// A reconnect with the seat's token rather than a first join with an invitation.
    pub rejoin: bool,
    pub seat: u8,
    /// The session the player expects; 0 when it does not know it (a LAN code).
    pub session: u64,
    pub secret: Vec<u8>,
}
impl std::fmt::Debug for JoinRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JoinRecord {{ rejoin: {}, seat: {}, session: {}, .. }}", self.rejoin, self.seat, self.session)
    }
}
const JOIN_MAGIC: &[u8; 8] = b"OGOCJN01";
const VERDICT_MAGIC: &[u8; 8] = b"OGOCVD01";
impl JoinRecord {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = JOIN_MAGIC.to_vec();
        b.extend([u8::from(self.rejoin) + 1, self.seat, self.secret.len() as u8, 0]);
        b.extend(self.session.to_le_bytes());
        b.extend(&self.secret);
        b
    }
    pub fn decode(b: &[u8]) -> Option<Self> {
        if b.len() < 20 || &b[..8] != JOIN_MAGIC || b[11] != 0 || !matches!(b[8], 1 | 2) {
            return None;
        }
        let len = usize::from(b[10]);
        if !(4..=32).contains(&len) || b.len() != 20 + len {
            return None;
        }
        Some(Self {
            rejoin: b[8] == 2,
            seat: b[9],
            session: u64::from_le_bytes(b[12..20].try_into().ok()?),
            secret: b[20..].to_vec(),
        })
    }
}

/// The host's answer to a join record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Admitted = 0,
    Unknown = 1,
    Expired = 2,
    Used = 3,
    WrongSeat = 4,
    EarlierGame = 5,
    Full = 6,
    Malformed = 7,
    Replaced = 8,
    RejoinRefused = 9,
    Withdrawn = 10,
    LanOnly = 11,
}
impl Verdict {
    const ALL: [Verdict; 12] = [
        Verdict::Admitted,
        Verdict::Unknown,
        Verdict::Expired,
        Verdict::Used,
        Verdict::WrongSeat,
        Verdict::EarlierGame,
        Verdict::Full,
        Verdict::Malformed,
        Verdict::Replaced,
        Verdict::RejoinRefused,
        Verdict::Withdrawn,
        Verdict::LanOnly,
    ];
    /// What the joining player reads.
    pub fn message(self) -> &'static str {
        match self {
            Verdict::Admitted => "Joined.",
            Verdict::Unknown => "The host did not recognise this invitation. Check it, or ask the host for a new one.",
            Verdict::Expired => "This invitation has expired. Ask the host for a new one.",
            Verdict::Used => "This invitation has already been used. Ask the host for a new one.",
            Verdict::WrongSeat => "This invitation is for another seat.",
            Verdict::EarlierGame => "This invitation is from an earlier game on this host. Ask the host for a new one.",
            Verdict::Full => "The host's game has no free seat.",
            Verdict::Malformed => "The host could not read the join request (different OpenGOC versions?).",
            Verdict::Replaced => "The host made a newer invitation. Ask for the new one.",
            Verdict::RejoinRefused => "The host did not take the reconnect: the seat may have been given to the computer.",
            Verdict::Withdrawn => "The host withdrew this invitation after too many wrong codes. Ask for a new one.",
            Verdict::LanOnly => "Join codes are for private networks. Ask the host for the full invitation.",
        }
    }
    pub fn encode(self, session: u64) -> Vec<u8> {
        let mut b = VERDICT_MAGIC.to_vec();
        b.extend([self as u8, 0, 0, 0, 0, 0, 0, 0]);
        b.extend(session.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Option<(Self, u64)> {
        if b.len() != 24 || &b[..8] != VERDICT_MAGIC || b[9..16] != [0; 7] {
            return None;
        }
        let v = *Self::ALL.get(usize::from(b[8]))?;
        Some((v, u64::from_le_bytes(b[16..24].try_into().ok()?)))
    }
}

pub const WRONG_HOST: &str = "The host's identity does not match the invitation, so nothing was sent. Check the address, \
     or ask the host for a new invitation. If it happens again, someone may be in between: do not join.";

/// The joining side, blocking until `deadline`: handshake, check the host's key against `pin`, present `join`,
/// read the verdict. Returns the channel, the session the host named, and the host's whole fingerprint (for
/// reconnecting later). The socket should be nonblocking or have short read timeouts.
pub fn join<S: Read + Write>(socket: S, pin: Pin, join: &JoinRecord, deadline: Instant) -> Result<(Secure<S>, u64, Key), String> {
    let lost = |e: io::Error| -> String {
        if e.kind() == ErrorKind::UnexpectedEof || e.kind() == ErrorKind::ConnectionReset {
            "The host closed the connection (is it an OpenGOC host of the same version?)".to_string()
        } else {
            format!("Connection lost: {e}")
        }
    };
    let mut s = Secure::client(socket)?;
    let wait = |s: &mut Secure<S>, step: &mut dyn FnMut(&mut Secure<S>) -> io::Result<bool>| -> Result<(), String> {
        loop {
            if step(s).map_err(lost)? {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err("The host did not answer in time.".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait(&mut s, &mut |s| s.handshake())?;
    let fp = fingerprint(&s.remote().ok_or("The host sent no identity")?);
    if !pin.matches(&fp) {
        return Err(WRONG_HOST.into());
    }
    s.send(&join.encode()).map_err(lost)?;
    wait(&mut s, &mut |s| s.push())?;
    let mut answer = None;
    wait(&mut s, &mut |s| {
        answer = s.message()?;
        Ok(answer.is_some())
    })?;
    let (verdict, session) = answer.as_deref().and_then(Verdict::decode).ok_or("The host sent an unreadable answer")?;
    if verdict != Verdict::Admitted {
        return Err(verdict.message().into());
    }
    if session == 0 || (join.session != 0 && session != join.session) {
        return Err("The host answered for a different game.".into());
    }
    Ok((s, session, fp))
}

/// The host's side of one arriving connection: the handshake, then its join record, within [`HANDSHAKE`].
pub struct Admitting<S> {
    pub secure: Secure<S>,
    since: Instant,
    /// How long the connection may take to present its join record.
    pub limit: Duration,
}
pub enum Admit {
    Waiting,
    Record(JoinRecord),
    Failed(String),
}
impl<S: Read + Write> Admitting<S> {
    pub fn new(socket: S, key: &HostKey) -> Result<Self, String> {
        Ok(Self { secure: Secure::host(socket, key)?, since: Instant::now(), limit: HANDSHAKE })
    }
    pub fn poll(&mut self) -> Admit {
        if self.since.elapsed() > self.limit {
            return Admit::Failed("no join request in time".into());
        }
        match self.secure.handshake() {
            Ok(true) => {}
            Ok(false) => return Admit::Waiting,
            Err(e) => return Admit::Failed(e.to_string()),
        }
        match self.secure.message() {
            Ok(None) => Admit::Waiting,
            Ok(Some(m)) => JoinRecord::decode(&m).map_or(Admit::Failed("unreadable join request".into()), Admit::Record),
            Err(e) => Admit::Failed(e.to_string()),
        }
    }
    /// Sends the verdict. After a refusal, keep pushing for a moment so the player reads why, then drop it.
    pub fn answer(&mut self, v: Verdict, session: u64) -> io::Result<()> {
        self.secure.send(&v.encode(session))
    }
}

struct Issued {
    long: [u8; 16],
    short: [u8; 4],
    seat: u8,
    expires: Instant,
    used: bool,
    replaced: bool,
    withdrawn: bool,
}
/// The host's invitations for one hosting (one session).
pub struct Invites {
    pub session: u64,
    issued: Vec<Issued>,
    wrong: u32,
}
/// What the host gives out for one seat.
pub struct Invitation {
    pub seat: u8,
    pub session: u64,
    pub fingerprint: Key,
    long: [u8; 16],
    short: [u8; 4],
    pub expires: Instant,
}
impl std::fmt::Debug for Invitation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invitation {{ seat: {}, session: {}, .. }}", self.seat, self.session)
    }
}
impl Invites {
    pub fn new(session: u64) -> Self {
        Self { session, issued: vec![], wrong: 0 }
    }
    /// A new invitation for `seat`, valid for `life`. Earlier unused invitations for that seat stop working.
    pub fn issue(&mut self, key: &HostKey, seat: u8, life: Duration) -> Result<Invitation, String> {
        for i in self.issued.iter_mut().filter(|i| i.seat == seat) {
            i.replaced = true;
        }
        self.wrong = 0;
        let (long, short) = (random::<16>()?, random::<4>()?);
        let expires = Instant::now() + life;
        self.issued.push(Issued { long, short, seat, expires, used: false, replaced: false, withdrawn: false });
        // keep the record small: the oldest replaced entries go, but recently replaced ones still say so
        if self.issued.len() > 32 {
            self.issued.remove(0);
        }
        Ok(Invitation { seat, session: self.session, fingerprint: key.fingerprint(), long, short, expires })
    }
    /// Checks a first join. An admitted invitation is used up.
    pub fn check(&mut self, j: &JoinRecord, now: Instant) -> Verdict {
        if j.rejoin {
            return Verdict::Malformed;
        }
        let short = j.secret.len() == 4;
        if j.session != self.session && !(short && j.session == 0) {
            return Verdict::EarlierGame;
        }
        let found = self.issued.iter_mut().fold(None, |hit, i| {
            let m = if short { same(&i.short, &j.secret) } else { same(&i.long, &j.secret) };
            if m { Some(i) } else { hit }
        });
        let Some(i) = found else {
            if short {
                self.wrong += 1;
                if self.wrong >= MAX_WRONG {
                    for i in self.issued.iter_mut().filter(|i| !i.used) {
                        i.withdrawn = true;
                    }
                }
            }
            return Verdict::Unknown;
        };
        if i.used {
            Verdict::Used
        } else if i.withdrawn {
            Verdict::Withdrawn
        } else if i.replaced {
            Verdict::Replaced
        } else if now > i.expires {
            Verdict::Expired
        } else if i.seat != j.seat {
            Verdict::WrongSeat
        } else {
            i.used = true;
            Verdict::Admitted
        }
    }
    /// The current invitation was withdrawn after too many wrong codes.
    pub fn withdrawn(&self) -> bool {
        self.issued.last().is_some_and(|i| i.withdrawn)
    }
}

// Text forms. Crockford's base 32: no I, L, O or U; reading forgives case, I/L for 1 and O for 0.
const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut acc, mut bits) = (0u32, 0);
    for &b in bytes {
        acc = (acc << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(DIGITS[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(DIGITS[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}
fn unbase32(text: &str, len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.chars().filter(|c| !matches!(c, '-' | ' ')) {
        let c = match c.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            c => c,
        };
        let v = DIGITS.iter().position(|&d| d as char == c)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (out.len() == len && acc == 0).then_some(out)
}
const INVITE_PREFIX: &str = "ogoc1:";
/// Seat, session, fingerprint and secret in a long invitation (a 2-byte check follows).
const LONG: usize = 1 + 8 + 32 + 16;

/// A parsed invitation or code, as the joining player holds it.
#[derive(Clone, PartialEq, Eq)]
pub struct Ticket {
    /// The host's address and port (long form only).
    pub address: Option<String>,
    pub pin: Pin,
    pub seat: u8,
    pub session: u64,
    pub secret: Vec<u8>,
}
impl std::fmt::Debug for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ticket {{ address: {:?}, seat: {}, session: {}, .. }}", self.address, self.seat, self.session)
    }
}
impl Ticket {
    pub fn record(&self) -> JoinRecord {
        JoinRecord { rejoin: false, seat: self.seat, session: self.session, secret: self.secret.clone() }
    }
}
impl Invitation {
    /// The long form for internet play: `ogoc1:<address>:<port>/<code>`. `address` is what the other player
    /// dials (the host's public address when a router forwards the port).
    pub fn text(&self, address: &str) -> String {
        let mut payload = vec![self.seat];
        payload.extend(self.session.to_le_bytes());
        payload.extend(self.fingerprint);
        payload.extend(self.long);
        let check = invite_check(address, &payload);
        payload.extend(check);
        format!("{INVITE_PREFIX}{address}/{}", base32(&payload))
    }
    /// The short LAN code, `XXXX-XXXX-XXXX-XXXX`: fingerprint prefix, secret and a check byte.
    pub fn code(&self) -> String {
        let mut b = self.fingerprint[..5].to_vec();
        b.extend(self.short);
        let check = canonical::hash(&b)[0];
        b.push(check);
        let s = base32(&b);
        format!("{}-{}-{}-{}", &s[..4], &s[4..8], &s[8..12], &s[12..16])
    }
}
fn invite_check(address: &str, payload: &[u8]) -> [u8; 2] {
    let mut b = address.as_bytes().to_vec();
    b.push(0);
    b.extend(payload);
    let h = canonical::hash(&b);
    [h[0], h[1]]
}
/// Reads a long invitation (`ogoc1:...`) or a short LAN code. The address in a long invitation is returned as
/// text; transport.rs parses it.
pub fn ticket(text: &str) -> Result<Ticket, String> {
    let t = text.trim();
    if t.len() > 256 {
        return Err("That is too long to be an invitation.".into());
    }
    if t.get(..INVITE_PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(INVITE_PREFIX)) {
        let rest = &t[INVITE_PREFIX.len()..];
        let (address, code) = rest.rsplit_once('/').ok_or("This invitation is incomplete: copy the whole line.")?;
        let p = unbase32(code, LONG + 2).ok_or("This invitation is incomplete or mistyped: copy the whole line.")?;
        if invite_check(address, &p[..LONG]) != p[LONG..] {
            return Err("This invitation is incomplete or mistyped: copy the whole line.".into());
        }
        return Ok(Ticket {
            address: Some(address.to_string()),
            pin: Pin::Full(p[9..41].try_into().unwrap()),
            seat: p[0],
            session: u64::from_le_bytes(p[1..9].try_into().unwrap()),
            secret: p[41..57].to_vec(),
        });
    }
    let b = unbase32(t, 10).ok_or("Enter the host's code (four groups of four letters and digits) or paste an invitation.")?;
    if canonical::hash(&b[..9])[0] != b[9] {
        return Err("This code is mistyped: check it against the host's screen.".into());
    }
    Ok(Ticket { address: None, pin: Pin::Prefix(b[..5].try_into().unwrap()), seat: 1, session: 0, secret: b[5..9].to_vec() })
}

#[cfg(test)]
mod tests;
