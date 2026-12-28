// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// One end of an in-memory nonblocking byte pipe. `cap` bounds the bytes in flight each way (a slow or stopped
/// reader makes writes push back); `piece` bounds each write (fragmented streams).
struct End {
    inbox: Arc<Mutex<VecDeque<u8>>>,
    outbox: Arc<Mutex<VecDeque<u8>>>,
    cap: usize,
    piece: usize,
    log: Option<Arc<Mutex<Vec<u8>>>>,
}
fn pipe(cap: usize, piece: usize) -> (End, End) {
    let (a, b) = (Arc::new(Mutex::new(VecDeque::new())), Arc::new(Mutex::new(VecDeque::new())));
    (End { inbox: a.clone(), outbox: b.clone(), cap, piece, log: None }, End { inbox: b, outbox: a, cap, piece, log: None })
}
impl Read for End {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut q = self.inbox.lock().unwrap();
        if q.is_empty() {
            return if Arc::strong_count(&self.inbox) == 1 { Ok(0) } else { Err(ErrorKind::WouldBlock.into()) };
        }
        let n = buf.len().min(q.len());
        for b in buf.iter_mut().take(n) {
            *b = q.pop_front().unwrap();
        }
        Ok(n)
    }
}
impl Write for End {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut q = self.outbox.lock().unwrap();
        let room = self.cap.saturating_sub(q.len()).min(self.piece).min(buf.len());
        if room == 0 {
            return Err(ErrorKind::WouldBlock.into());
        }
        q.extend(&buf[..room]);
        if let Some(log) = &self.log {
            log.lock().unwrap().extend_from_slice(&buf[..room]);
        }
        Ok(room)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Runs the host side until the connection presents its record; answers it with `decide`.
fn host_side(socket: End, key: &HostKey, decide: impl FnOnce(&JoinRecord) -> Verdict, session: u64) -> Result<(Secure<End>, JoinRecord), String> {
    let mut a = Admitting::new(socket, key)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let record = loop {
        match a.poll() {
            Admit::Waiting if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
            Admit::Waiting => return Err("host deadline".into()),
            Admit::Record(r) => break r,
            Admit::Failed(e) => return Err(e),
        }
    };
    a.answer(decide(&record), session).map_err(|e| e.to_string())?;
    while !a.secure.push().map_err(|e| e.to_string())? {
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok((a.secure, record))
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

#[test]
fn a_pinned_join_carries_data_both_ways_in_small_pieces() {
    let key = HostKey::new().unwrap();
    let mut invites = Invites::new(77);
    let inv = invites.issue(&key, 1, INVITE_LIFE).unwrap();
    let t = ticket(&inv.text("127.0.0.1:38421")).unwrap();
    assert_eq!(t.address.as_deref(), Some("127.0.0.1:38421"));
    let (a, b) = pipe(1 << 20, 7);
    let client = std::thread::spawn(move || join(b, t.pin, &t.record(), soon()));
    let (mut host, record) = host_side(a, &key, |r| invites.check(r, Instant::now()), 77).unwrap();
    assert_eq!((record.seat, record.session, record.rejoin), (1, 77, false));
    let (mut player, session, fp) = client.join().unwrap().unwrap();
    assert_eq!(session, 77);
    assert_eq!(fp, key.fingerprint());
    // 100 KB each way: several records, written and read in pieces of 7 bytes
    let data: Vec<u8> = (0..100_000u32).map(|i| (i * 31 % 251) as u8).collect();
    let mut got = vec![];
    // One checkpoint-size write must not be split across five game frames
    // solely because the channel has smaller records than a game frame.
    let frame = 64 * 1024 + 4;
    let mut at = host.write(&data[..frame]).unwrap();
    assert_eq!(at, frame);
    let deadline = soon();
    while got.len() < data.len() {
        assert!(Instant::now() < deadline);
        if at < data.len() {
            match host.write(&data[at..]) {
                Ok(n) => at += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => panic!("{e}"),
            }
        }
        let _ = host.flush();
        let mut buf = [0u8; 999];
        match player.read(&mut buf) {
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => panic!("{e}"),
        }
    }
    assert_eq!(got, data);
    player.write_all(b"back").unwrap();
    player.flush().unwrap();
    let mut buf = [0u8; 4];
    let deadline = soon();
    let mut n = 0;
    while n < 4 && Instant::now() < deadline {
        n += host.read(&mut buf[n..]).unwrap_or(0);
    }
    assert_eq!(&buf, b"back");
    // the plain bytes never appear on the wire: record everything both sides write
    let (mut a, mut b) = pipe(1 << 20, usize::MAX);
    let wire = Arc::new(Mutex::new(Vec::new()));
    a.log = Some(wire.clone());
    b.log = Some(wire.clone());
    let key2 = HostKey::new().unwrap();
    let pin = Pin::Full(key2.fingerprint());
    let rec = JoinRecord { rejoin: true, seat: 1, session: 5, secret: vec![0xAB; 32] };
    let rec2 = rec.clone();
    let client = std::thread::spawn(move || join(b, pin, &rec2, soon()));
    let (_, got) = host_side(a, &key2, |_| Verdict::Admitted, 5).unwrap();
    assert_eq!(got, rec);
    client.join().unwrap().unwrap();
    let wire = wire.lock().unwrap().clone();
    assert!(wire.len() > 100);
    assert!(!wire.windows(8).any(|w| w == [0xAB; 8]), "the token crossed in plain text");
    assert!(!wire.windows(8).any(|w| w == JOIN_MAGIC || w == VERDICT_MAGIC), "a record crossed in plain text");
}

#[test]
fn a_wrong_host_identity_is_refused_before_anything_secret_is_sent() {
    let (real, other) = (HostKey::new().unwrap(), HostKey::new().unwrap());
    let mut invites = Invites::new(9);
    let inv = invites.issue(&real, 1, INVITE_LIFE).unwrap();
    for text in [inv.text("10.0.0.1:38421"), inv.code()] {
        let t = ticket(&text).unwrap();
        let (a, b) = pipe(1 << 20, usize::MAX);
        let client = std::thread::spawn(move || join(b, t.pin, &t.record(), soon()));
        // an impostor with its own key answers the handshake
        let mut fake = Admitting::new(a, &other).unwrap();
        let deadline = soon();
        let mut got = None;
        while !client.is_finished() && Instant::now() < deadline {
            if let Admit::Record(r) = fake.poll() {
                got = Some(r);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let err = client.join().unwrap().unwrap_err();
        assert_eq!(err, WRONG_HOST);
        assert!(got.is_none(), "the credential reached the impostor");
        assert!(matches!(fake.poll(), Admit::Failed(_) | Admit::Waiting));
    }
}

#[test]
fn invitations_are_single_use_expire_and_name_their_seat_and_game() {
    let key = HostKey::new().unwrap();
    let mut inv = Invites::new(41);
    let now = Instant::now();
    let first = inv.issue(&key, 1, Duration::from_secs(60)).unwrap();
    let long = ticket(&first.text("[2001:db8::7]:5000")).unwrap();
    let short = ticket(&first.code()).unwrap();
    assert_eq!(long.address.as_deref(), Some("[2001:db8::7]:5000"));
    assert_eq!((short.address.clone(), short.session, short.seat), (None, 0, 1));
    // wrong seat, earlier game, then the right one; a second use is refused (either form: one invitation)
    let mut wrong_seat = long.record();
    wrong_seat.seat = 0;
    assert_eq!(inv.check(&wrong_seat, now), Verdict::WrongSeat);
    let mut earlier = long.record();
    earlier.session = 40;
    assert_eq!(inv.check(&earlier, now), Verdict::EarlierGame);
    earlier.session = 0;
    assert_eq!(inv.check(&earlier, now), Verdict::EarlierGame);
    assert_eq!(inv.check(&long.record(), now), Verdict::Admitted);
    assert_eq!(inv.check(&long.record(), now), Verdict::Used);
    assert_eq!(inv.check(&short.record(), now), Verdict::Used, "the code and the long form are one invitation");
    // expiry: the same invitation, checked after its time
    let second = inv.issue(&key, 1, Duration::from_secs(60)).unwrap();
    let t = ticket(&second.code()).unwrap();
    assert_eq!(inv.check(&t.record(), now + Duration::from_secs(61)), Verdict::Expired);
    assert_eq!(inv.check(&t.record(), now), Verdict::Admitted);
    // a newer invitation replaces the older one
    let third = inv.issue(&key, 1, INVITE_LIFE).unwrap();
    let _fourth = inv.issue(&key, 1, INVITE_LIFE).unwrap();
    assert_eq!(inv.check(&ticket(&third.code()).unwrap().record(), now), Verdict::Replaced);
    // a reconnect record is not an invitation; the session number alone admits nothing
    let mut rejoin = long.record();
    rejoin.rejoin = true;
    assert_eq!(inv.check(&rejoin, now), Verdict::Malformed);
    let guess = JoinRecord { rejoin: false, seat: 1, session: 41, secret: vec![0; 16] };
    assert_eq!(inv.check(&guess, now), Verdict::Unknown);
    // too many wrong short codes withdraw the current invitation
    let fifth = inv.issue(&key, 1, INVITE_LIFE).unwrap();
    for i in 0..MAX_WRONG {
        let g = JoinRecord { rejoin: false, seat: 1, session: 0, secret: i.to_le_bytes().to_vec() };
        assert_eq!(inv.check(&g, now), Verdict::Unknown);
    }
    assert!(inv.withdrawn());
    assert_eq!(inv.check(&ticket(&fifth.code()).unwrap().record(), now), Verdict::Withdrawn);
}

#[test]
fn refusals_reach_the_player_with_their_reason() {
    let key = HostKey::new().unwrap();
    let mut invites = Invites::new(3);
    let inv = invites.issue(&key, 1, Duration::ZERO).unwrap();
    std::thread::sleep(Duration::from_millis(5));
    let t = ticket(&inv.text("127.0.0.1:1")).unwrap();
    let (a, b) = pipe(1 << 20, usize::MAX);
    let client = std::thread::spawn(move || join(b, t.pin, &t.record(), soon()));
    host_side(a, &key, |r| invites.check(r, Instant::now()), 3).unwrap();
    assert_eq!(client.join().unwrap().unwrap_err(), Verdict::Expired.message());
    for v in Verdict::ALL {
        assert_eq!(Verdict::decode(&v.encode(3)), Some((v, 3)));
        assert!(!v.message().is_empty());
    }
}

#[test]
fn texts_survive_case_and_dashes_and_catch_mistakes() {
    let key = HostKey::new().unwrap();
    let mut invites = Invites::new(u64::MAX);
    let inv = invites.issue(&key, 1, INVITE_LIFE).unwrap();
    let code = inv.code();
    assert_eq!(code.len(), 19);
    let plain = code.replace('-', "").to_lowercase().replace('1', "l").replace('0', "o");
    assert_eq!(ticket(&plain).unwrap(), ticket(&code).unwrap());
    let text = inv.text("203.0.113.9:38421");
    assert!(text.len() < 140, "{text}");
    assert_eq!(ticket(&format!("  {}\r\n", text.to_uppercase().replacen("OGOC1:", "ogoc1:", 1))).map(|t| t.session), Ok(u64::MAX));
    // one changed character anywhere is caught (address, code or check)
    let mut caught = 0;
    for i in INVITE_PREFIX.len()..text.len() {
        let mut b = text.clone().into_bytes();
        b[i] = if b[i] == b'7' { b'8' } else { b'7' };
        let t = String::from_utf8(b).unwrap();
        if t != text && ticket(&t).is_err() {
            caught += 1;
        }
    }
    assert!(caught >= text.len() - INVITE_PREFIX.len() - 2, "{caught}");
    assert!(ticket(&text[..text.len() - 3]).is_err());
    assert!(ticket("ABCD-EFGH").is_err());
    let mut wrong = code.into_bytes();
    wrong[0] = if wrong[0] == b'Z' { b'Y' } else { b'Z' };
    assert!(ticket(std::str::from_utf8(&wrong).unwrap()).is_err());
    assert!(ticket(&"A".repeat(300)).is_err());
    // records
    let r = JoinRecord { rejoin: true, seat: 1, session: 8, secret: vec![1; 32] };
    assert_eq!(JoinRecord::decode(&r.encode()), Some(r.clone()));
    let e = r.encode();
    for i in 0..e.len() {
        assert!(JoinRecord::decode(&e[..i]).is_none());
    }
    assert!(format!("{r:?} {:?} {inv:?}", ticket(&text).unwrap()).chars().all(|c| c != '\u{0}'));
    assert!(!format!("{r:?}").contains("1, 1, 1"), "debug output hides secrets");
}

#[test]
fn damaged_records_end_the_connection() {
    let key = HostKey::new().unwrap();
    let (a, b) = pipe(1 << 20, usize::MAX);
    let pin = Pin::Full(key.fingerprint());
    let rec = JoinRecord { rejoin: false, seat: 1, session: 0, secret: vec![2; 16] };
    let client = std::thread::spawn(move || join(b, pin, &rec, soon()));
    let (mut host, _) = host_side(a, &key, |_| Verdict::Admitted, 12).unwrap();
    let (mut player, _, _) = client.join().unwrap().unwrap();
    host.write_all(b"hello").unwrap();
    // flip one byte of the record on its way
    {
        let mut q = player.get_ref().inbox.lock().unwrap();
        let last = q.len() - 1;
        q[last] ^= 1;
    }
    let mut buf = [0u8; 8];
    let e = player.read(&mut buf).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidData, "{e}");
    // an oversized length is refused before reading the body
    host.socket.outbox.lock().unwrap().extend([0xFF, 0xFF, 0]);
    let e = player.message().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidData);
}

#[test]
fn a_slow_reader_pushes_back_and_a_stopped_one_times_out() {
    let key = HostKey::new().unwrap();
    // only 3000 bytes in flight each way
    let (a, b) = pipe(3000, usize::MAX);
    let pin = Pin::Full(key.fingerprint());
    let rec = JoinRecord { rejoin: false, seat: 1, session: 0, secret: vec![2; 16] };
    let client = std::thread::spawn(move || join(b, pin, &rec, soon()));
    let (mut host, _) = host_side(a, &key, |_| Verdict::Admitted, 12).unwrap();
    let (mut player, _, _) = client.join().unwrap().unwrap();
    let data: Vec<u8> = (0..400_000u32).map(|i| i as u8).collect();
    let (mut at, mut got, mut pushed_back) = (0, Vec::new(), 0);
    let deadline = soon();
    while got.len() < data.len() {
        assert!(Instant::now() < deadline);
        match host.write(&data[at..]) {
            Ok(n) => at += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => pushed_back += 1,
            Err(e) => panic!("{e}"),
        }
        let _ = host.flush();
        // the reader takes 500 bytes a turn
        let mut buf = [0u8; 500];
        if let Ok(n) = player.read(&mut buf) {
            got.extend_from_slice(&buf[..n]);
        }
    }
    assert_eq!(got, data);
    assert!(pushed_back > 0);
    // a reader that stops: writes back up, then the connection counts as stuck
    host.stall = Duration::from_millis(50);
    let start = Instant::now();
    let e = loop {
        match host.write(&data) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => break e,
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(e.kind(), ErrorKind::TimedOut);
    assert!(e.to_string().contains("Peer not reading"));
}
