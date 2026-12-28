// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded property tests for the frame decoder, every message body and the discovery packets.
//! A fixed-seed generator keeps each run identical and fast enough for ordinary CI.
use super::super::commands::{Live, Org, Res};
use super::super::{lobby, Batch, Command, Edit, Order, Phase, Roster, SpeedRule};
use super::*;
use std::io::Cursor;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
    /// Small, boundary and random values in about equal measure.
    fn number(&mut self) -> u64 {
        match self.below(3) {
            0 => self.below(8) as u64,
            1 => [u64::MAX, u32::MAX as u64, u16::MAX as u64, 255, 256][self.below(5)],
            _ => self.next(),
        }
    }
}

fn phase(r: &mut Rng) -> Phase {
    [
        Phase::Opening,
        Phase::Planning,
        Phase::Sealed,
        Phase::Running,
        Phase::End,
        Phase::Results,
        Phase::Over,
    ][r.below(7)]
}
fn hash(r: &mut Rng) -> Hash {
    std::array::from_fn(|_| r.next() as u8)
}
fn org(r: &mut Rng) -> Org {
    match r.below(6) {
        0 => Org::Wage { who: r.number() as u32, wage: r.number() as u16 },
        1 => Org::Cancel { lt: r.number() as u32, plan: r.number() as i32, bomb: [None, Some(true), Some(false)][r.below(3)] },
        2 => Org::Weapon { holder: r.number() as u32, row: r.number() as u8, op: [Res::Give, Res::Take, Res::Buy, Res::Sell][r.below(4)] },
        3 => Org::TeamName { lt: r.number() as u32, name: (0..r.below(24)).map(|_| r.number() as u8).collect() },
        4 => Org::Informer { index: r.number() as u8, ticks: std::array::from_fn(|_| r.chance(2)) },
        _ => Org::Offer { target: r.number() as u8, stance: r.number() as u8 },
    }
}
fn command(r: &mut Rng) -> Command {
    Command {
        seat: r.number() as u8,
        seq: r.number() as u32,
        week: r.number() as u32,
        phase: phase(r),
        edit: Edit::Org((0..r.below(4)).map(|_| org(r)).collect()),
    }
}
fn live(r: &mut Rng) -> Live {
    match r.below(4) {
        0 => Live::Street {
            mode: r.number() as u8,
            sel: (0..r.below(5)).map(|_| r.number() as u32).collect(),
            target: r.chance(2).then(|| r.number() as u32),
            place: r.chance(2).then(|| ([r.number() as i16, r.number() as i16], [r.number() as u8, r.number() as u8])),
        },
        1 => Live::Speed(r.number() as u8),
        2 => Live::Pause(r.chance(2)),
        _ => Live::Org(org(r)),
    }
}
fn order(r: &mut Rng) -> Order {
    Order { seat: r.number() as u8, seq: r.number() as u32, week: r.number() as u32, live: live(r) }
}
fn lobby_game(r: &mut Rng) -> lobby::Game {
    lobby::Game {
        choice: if r.chance(2) { lobby::Choice::Scenario(r.number() as u16) } else { lobby::Choice::City { seed: r.number() as u32, huge: r.chance(2) } },
        rules: r.chance(2).then(|| (0..r.below(12)).map(|_| r.number() as u8).collect()),
    }
}
fn offer(r: &mut Rng) -> lobby::Offer {
    lobby::Offer { game: lobby_game(r), check: hash(r) }
}
fn proposal(r: &mut Rng) -> lobby::Proposal {
    match r.below(3) {
        0 => lobby::Proposal::Restart,
        1 => lobby::Proposal::NewCity { offer: offer(r) },
        _ => lobby::Proposal::Load {
            manifest: hash(r),
            week: r.number() as u32,
            roster: Roster { gangs: [r.number() as u8, r.number() as u8], colours: [r.number() as u8, r.number() as u8] },
            offer: offer(r),
        },
    }
}
/// One of every message kind, with random fields.
fn message(r: &mut Rng) -> Message {
    let rule = |r: &mut Rng| if r.chance(2) { SpeedRule::Anyone } else { SpeedRule::Host };
    match r.below(18) {
        0 => Message::Hello(Compatibility {
            schema: r.number() as u32,
            build: hash(r),
            data: hash(r),
            rules: hash(r),
            independent: r.chance(2),
            original: r.chance(2),
            fixes: (0..r.below(3)).map(|_| ["GA1", "GN1", "X?"][r.below(3)].to_string()).collect(),
        }),
        1 => Message::Request(match r.below(10) {
            0 => Request::Choose {
                gang: r.number() as u8,
                colour: r.number() as u8,
                revision: r.number() as u32,
            },
            1 => Request::LobbyReady(r.number() as u32),
            2 => Request::Edit(command(r)),
            3 => Request::Rule { rule: rule(r), revision: r.number() as u32 },
            4 => Request::Next(r.number() as u32),
            5 => Request::Live(order(r)),
            6 => Request::Game { game: lobby_game(r), revision: r.number() as u32 },
            7 => Request::Lacks { revision: r.number() as u32, what: if r.chance(2) { lobby::Missing::Scenario } else { lobby::Missing::Different } },
            8 => Request::Answer {
                id: r.number() as u32,
                yes: r.chance(2),
                why: [lobby::Refusal::No, lobby::Refusal::NotTheirGame, lobby::Refusal::Missing][r.below(3)],
            },
            _ => Request::Ready(r.number() as u32),
        }),
        2 => Message::Roster {
            roster: Roster {
                gangs: [r.number() as u8, r.number() as u8],
                colours: [r.number() as u8, r.number() as u8],
            },
            rule: rule(r),
            ready: [r.chance(2), r.chance(2)],
            revision: r.number() as u32,
            answer: r.chance(2),
            offer: offer(r),
        },
        3 => Message::Start(r.number() as u32),
        4 => Message::Decision {
            cmd: command(r),
            accepted: (0..r.below(4)).map(|_| r.chance(2)).collect(),
            prefix: r.number() as u32,
        },
        5 => Message::PlanningReady {
            seat: r.number() as u8,
            last: r.number() as u32,
        },
        6 => Message::Boundary {
            phase: phase(r),
            prefix: r.number() as u32,
            state: std::array::from_fn(|_| hash(r)),
        },
        7 => Message::Grant(Batch {
            week: r.number() as u32,
            window: r.number() as u32,
            orders: (0..r.below(3)).map(|_| order(r)).collect(),
            ticks: r.number(),
        }),
        8 => Message::Reached(r.number() as u32),
        9 => Message::Continue { seat: r.number() as u8, last: r.number() as u32 },
        10 => Message::Dropped { seq: r.number() as u32 },
        11 => Message::Check { window: r.number() as u32, state: std::array::from_fn(|_| hash(r)) },
        12 => Message::Propose { id: r.number() as u32, what: proposal(r) },
        13 => Message::Withdrawn { id: r.number() as u32 },
        14 => Message::Relaunch { game: lobby_game(r), revision: r.number() as u32 },
        15 => Message::Probe(r.number()),
        16 => Message::Echo(r.number()),
        _ => Message::Ping,
    }
}
/// A message body as the sender writes it: binary chunks raw after a zero marker, the rest as JSON.
fn body_of(m: &Message) -> Vec<u8> {
    match m {
        Message::Chunk(bytes) => [&[0u8][..], bytes].concat(),
        m => serde_json::to_vec(m).unwrap(),
    }
}
fn same(a: &Message, b: &Message) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

/// A stream that delivers what it holds in random pieces, with random stalls, and accepts
/// writes in random pieces. It never reports end of file, so a decoder must wait for the rest.
struct Choppy {
    data: Vec<u8>,
    at: usize,
    out: Vec<u8>,
    r: Rng,
}
impl Read for Choppy {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.at == self.data.len() || self.r.chance(4) {
            return Err(ErrorKind::WouldBlock.into());
        }
        let n = (1 + self.r.below(64))
            .min(buf.len())
            .min(self.data.len() - self.at);
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}
impl Write for Choppy {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.r.chance(4) {
            return Err(ErrorKind::WouldBlock.into());
        }
        let n = (1 + self.r.below(97)).min(buf.len());
        self.out.extend_from_slice(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn choppy(data: Vec<u8>, seed: u64) -> Choppy {
    Choppy {
        data,
        at: 0,
        out: vec![],
        r: Rng(seed | 1),
    }
}

/// Send through partial writes and return the wire bytes.
fn wire(epoch: u64, messages: &[Message], seed: u64) -> Vec<u8> {
    let mut f = Framed::new(choppy(vec![], seed), epoch);
    for m in messages {
        f.send(clone(m)).unwrap();
    }
    for _ in 0..100_000 {
        if f.flush().unwrap() {
            return f.socket.out;
        }
    }
    panic!("flush never drained");
}
fn clone(m: &Message) -> Message {
    serde_json::from_slice(&serde_json::to_vec(m).unwrap()).unwrap()
}

/// Read until the stream stalls with nothing left, an error, or a message cap.
fn drain(f: &mut Framed<Choppy>, cap: usize) -> (Vec<Message>, Option<String>) {
    let mut got = vec![];
    for _ in 0..100_000 {
        assert!(f.input.len() <= MAX + 4, "buffered past the frame cap");
        match f.receive() {
            Ok(Some(m)) => {
                got.push(m);
                if got.len() >= cap {
                    break;
                }
            }
            Ok(None) if f.socket.at == f.socket.data.len() => break,
            Ok(None) => {}
            Err(e) => return (got, Some(e)),
        }
    }
    (got, None)
}

#[test]
fn messages_survive_any_split_and_join_of_the_stream() {
    let mut r = Rng(0x0DD5_EED5);
    for case in 0..300 {
        let epoch = r.next().max(1);
        let sent: Vec<_> = (0..1 + r.below(12)).map(|_| message(&mut r)).collect();
        let bytes = wire(epoch, &sent, r.next());
        // A joining side learns the epoch from the first frame; a host already knows it.
        let mine = if r.chance(2) { 0 } else { epoch };
        let mut f = Framed::new(choppy(bytes, r.next()), mine);
        let (got, error) = drain(&mut f, usize::MAX);
        assert_eq!(error, None, "case {case}");
        assert_eq!(got.len(), sent.len(), "case {case}");
        assert!(
            got.iter().zip(&sent).all(|(a, b)| same(a, b)),
            "case {case}"
        );
        assert_eq!(f.epoch(), epoch);
    }
}

#[test]
fn damaged_streams_never_panic_or_over_buffer() {
    let mut r = Rng(0xBAD_F00D);
    for _ in 0..1500 {
        let epoch = r.next().max(1);
        let sent: Vec<_> = (0..1 + r.below(6)).map(|_| message(&mut r)).collect();
        let mut bytes = wire(epoch, &sent, r.next());
        for _ in 0..1 + r.below(4) {
            let at = r.below(bytes.len());
            match r.below(7) {
                0 => bytes[at] ^= 1 << r.below(8),
                1 => bytes[at] = r.next() as u8,
                2 => bytes.truncate(at),
                3 => {
                    let junk: Vec<u8> = (0..r.below(40)).map(|_| r.next() as u8).collect();
                    bytes.splice(at..at, junk);
                }
                4 => {
                    // A random length prefix, often a huge one.
                    let n = if r.chance(2) {
                        r.next() as u32
                    } else {
                        r.number() as u32
                    };
                    let end = (at + 4).min(bytes.len());
                    bytes.splice(at..end, n.to_le_bytes());
                }
                5 => {
                    let copy = bytes[at..].to_vec();
                    bytes.extend(copy);
                }
                _ => bytes
                    .drain(at..(at + r.below(30)).min(bytes.len()))
                    .for_each(drop),
            }
            if bytes.is_empty() {
                break;
            }
        }
        let mine = if r.chance(2) { 0 } else { epoch };
        let mut f = Framed::new(choppy(bytes, r.next()), mine);
        drain(&mut f, 300);
    }
}

#[test]
fn replayed_reordered_and_foreign_frames_are_refused() {
    let mut r = Rng(7);
    let sent: Vec<_> = (0..3).map(|_| message(&mut r)).collect();
    let all = wire(41, &sent, r.next());
    // Split one sender's stream into its numbered frames.
    let mut frames: Vec<Vec<u8>> = vec![];
    let mut at = 0;
    while at < all.len() {
        let n = size(&all[at..at + 4]).unwrap();
        frames.push(all[at..at + n].to_vec());
        at += n;
    }
    assert_eq!(frames.len(), 3);
    for (bytes, good) in [
        ([&frames[0][..], &frames[0]].concat(), 1),
        ([&frames[1][..], &frames[0]].concat(), 0),
        ([&frames[0][..], &frames[2]].concat(), 1),
        (wire(42, &[Message::Ping], 1), 0),
    ] {
        let mut f = Framed::new(choppy(bytes, 3), 41);
        let (got, error) = drain(&mut f, usize::MAX);
        assert_eq!(got.len(), good);
        assert_eq!(error.as_deref(), Some("Stale session or frame sequence"));
    }
    let mut f = Framed::new(choppy(all, 5), 41);
    assert_eq!(drain(&mut f, usize::MAX).0.len(), 3);
}

/// A frame header around arbitrary body bytes.
fn framed_body(json: &[u8], epoch: u64) -> Vec<u8> {
    let mut b = VERSION.to_le_bytes().to_vec();
    b.extend(epoch.to_le_bytes());
    b.extend(0u64.to_le_bytes());
    b.extend(json);
    b
}

#[test]
fn every_message_body_decodes_to_itself_or_is_refused() {
    let mut r = Rng(0xC0FFEE);
    const TOKENS: &[&str] = &[
        "{",
        "}",
        "[",
        "]",
        ":",
        ",",
        "\"",
        "null",
        "true",
        "false",
        "-",
        "0",
        "1",
        "255",
        "256",
        "4294967296",
        "18446744073709551616",
        "1e400",
        "-1",
        "0.5",
        " ",
        "\"Ping\"",
        "\"Hello\"",
        "\"Request\"",
        "\"Roster\"",
        "\"Start\"",
        "\"Decision\"",
        "\"PlanningReady\"",
        "\"Boundary\"",
        "\"Grant\"",
        "\"Reached\"",
        "\"Edit\"",
        "\"Choose\"",
        "\"seat\"",
        "\"cmd\"",
        "\"phase\"",
        "\"state\"",
        "\"Explore\"",
        "\"Opening\"",
        "\"extra\"",
        "\\",
        "\u{e9}",
        "\0",
    ];
    for _ in 0..6000 {
        let m = message(&mut r);
        let mut json = serde_json::to_vec(&m).unwrap();
        // The exact body always decodes to the same message.
        let (_, back) = decode(&framed_body(&json, 9), 9, 0).unwrap();
        assert!(same(&back, &m));
        match r.below(5) {
            // Replace, insert or delete tokens inside a valid body.
            0..=2 => {
                for _ in 0..1 + r.below(3) {
                    let at = r.below(json.len() + 1);
                    let token = TOKENS[r.below(TOKENS.len())].as_bytes();
                    let cut = if r.chance(2) {
                        (at + r.below(8)).min(json.len())
                    } else {
                        at
                    };
                    json.splice(at..cut, token.iter().copied());
                }
            }
            // Deep nesting and very long text.
            3 => {
                let depth = 1 + r.below(4000);
                json = [
                    "[".repeat(depth).into_bytes(),
                    json,
                    "]".repeat(depth).into_bytes(),
                ]
                .concat();
            }
            _ => {
                let long = "a".repeat(r.below(3000));
                json = format!("{{\"Start\":\"{long}\"}}").into_bytes();
            }
        }
        json.truncate(MAX - HEADER);
        if let Ok((_, m)) = decode(&framed_body(&json, 9), 9, 0) {
            // Anything accepted is a well-formed message that encodes and decodes the same.
            let again = body_of(&m);
            let (_, back) = decode(&framed_body(&again, 9), 9, 0).unwrap();
            assert!(same(&back, &m));
        }
    }
    // Random bytes and every short body.
    for _ in 0..4000 {
        let body: Vec<u8> = (0..r.below(200)).map(|_| r.next() as u8).collect();
        let _ = decode(&body, r.next(), r.next());
        let _ = decode(&framed_body(&body, 9), 9, 0);
    }
}

#[test]
fn frame_lengths_are_checked_before_any_buffering() {
    let mut r = Rng(11);
    for n in (0..64u32)
        .chain([HEADER as u32, MAX as u32, MAX as u32 + 1, u32::MAX])
        .chain((0..2000).map(|_| r.next() as u32))
    {
        let ok = (HEADER as u32 + 1..=MAX as u32).contains(&n);
        assert_eq!(size(&n.to_le_bytes()).is_ok(), ok, "{n}");
        if !ok {
            // The decoder refuses the header alone, before reading or keeping any body bytes.
            let mut bytes = n.to_le_bytes().to_vec();
            bytes.extend([0u8; 64]);
            let mut f = Framed::new(Cursor::new(bytes), 1);
            assert_eq!(f.receive().err().as_deref(), Some("Invalid frame length"));
            assert!(f.input.len() <= 4);
        }
    }
}

#[test]
fn discovery_answers_only_exact_queries_with_the_same_size() {
    let mut r = Rng(0xD15C);
    let query = record(77, 0);
    assert_eq!(answer(&query, PORT), Some(record(77, PORT)));
    assert_eq!(answer(&record(0, 0), PORT), None);
    assert_eq!(
        answer(&record(77, PORT), PORT),
        None,
        "a reply is not a query"
    );
    assert_eq!(reply(&record(77, PORT), 77), Some(PORT));
    assert_eq!(reply(&record(78, PORT), 77), None, "another search's reply");
    assert_eq!(reply(&query, 77), None);
    for _ in 0..20_000 {
        let mut b: Vec<u8> = if r.chance(2) {
            record(r.number(), r.number() as u16).to_vec()
        } else {
            (0..r.below(600)).map(|_| r.next() as u8).collect()
        };
        if !b.is_empty() && r.chance(2) {
            let at = r.below(b.len());
            b[at] ^= 1 << r.below(8);
        }
        if r.chance(4) {
            b.truncate(r.below(30));
        }
        if let Some(out) = answer(&b, PORT) {
            assert_eq!(b.len(), out.len());
            assert_eq!(&b[..14], &out[..14]);
        }
        if let Some(port) = reply(&b, 5) {
            assert!(port != 0 && b == record(5, port));
        }
    }
}
