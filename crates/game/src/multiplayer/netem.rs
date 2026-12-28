// SPDX-License-Identifier: GPL-3.0-or-later
//! Test only: a TCP proxy on 127.0.0.1 between the two players, as a slow internet path would be. Each piece of
//! data is held for a base delay plus or minus a random jitter, in order (TCP never reorders), and the bytes per
//! second each way can be limited (a slow reader). Used by the smoke test (`SMOKE_NETEM`) and, through `#[path]`,
//! by the two-process test (crates/game/tests/lan.rs).
#![allow(dead_code)]
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub delay: Duration,
    pub jitter: Duration,
    /// Bytes per second each way; none for no limit.
    pub rate: Option<u64>,
}
impl Shape {
    /// The promised release time, independent of when the writer thread next runs.
    fn release(self, now: Instant, last: Instant, sample: u64) -> Instant {
        let span = self.jitter.as_micros() as u64 * 2 + 1;
        let hold = (self.delay + Duration::from_micros(sample % span)).saturating_sub(self.jitter);
        (now + hold).max(last)
    }

    /// `"150,50"` (delay and jitter in milliseconds), optionally `"150,50,65536"` (bytes per second).
    pub fn parse(text: &str) -> Option<Self> {
        let v: Vec<u64> = text.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
        match v[..] {
            [d, j] => Some(Self { delay: Duration::from_millis(d), jitter: Duration::from_millis(j.min(d)), rate: None }),
            [d, j, r] => Some(Self { delay: Duration::from_millis(d), jitter: Duration::from_millis(j.min(d)), rate: Some(r.max(1)) }),
            _ => None,
        }
    }
}

/// What a proxy measured.
#[derive(Default, Debug)]
pub struct Counts {
    pub connections: u32,
    pub bytes: u64,
    /// The largest hold of one piece, and the sum of all holds (for the mean).
    pub longest: Duration,
    pub held: Duration,
    pub pieces: u64,
}

pub struct Proxy {
    pub addr: SocketAddr,
    target: Arc<Mutex<Option<SocketAddr>>>,
    stop: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<TcpStream>>>,
    pub counts: Arc<Mutex<Counts>>,
}
impl Proxy {
    pub fn start(shape: Shape) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let target = Arc::new(Mutex::new(None::<SocketAddr>));
        let stop = Arc::new(AtomicBool::new(false));
        let open = Arc::new(Mutex::new(Vec::new()));
        let counts = Arc::new(Mutex::new(Counts::default()));
        let (t, st, op, c) = (target.clone(), stop.clone(), open.clone(), counts.clone());
        std::thread::spawn(move || {
            let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ u64::from(addr.port());
            while !st.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((a, _)) => {
                        let Some(to) = *t.lock().unwrap() else { continue };
                        let Ok(b) = TcpStream::connect(to) else { continue };
                        let _ = (a.set_nonblocking(false), a.set_nodelay(true), b.set_nodelay(true));
                        c.lock().unwrap().connections += 1;
                        for s in [&a, &b] {
                            if let Ok(s) = s.try_clone() {
                                op.lock().unwrap().push(s);
                            }
                        }
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        pipe(&a, &b, shape, seed, c.clone());
                        pipe(&b, &a, shape, seed ^ 0xABCD, c.clone());
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(2)),
                }
            }
        });
        Ok(Self { addr, target, stop, open, counts })
    }
    /// Where arriving connections go.
    pub fn target(&self, to: SocketAddr) {
        *self.target.lock().unwrap() = Some(to);
    }
    /// From an environment variable holding a [`Shape`]; none when it is not set.
    pub fn from_env(name: &str) -> Option<Self> {
        let shape = Shape::parse(&std::env::var(name).ok()?)?;
        Self::start(shape).ok()
    }
}
impl Drop for Proxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

/// One direction: a reader thread stamps each piece with its release time; a writer thread sends it then.
fn pipe(from: &TcpStream, to: &TcpStream, shape: Shape, seed: u64, counts: Arc<Mutex<Counts>>) {
    let (Ok(mut from), Ok(mut to)) = (from.try_clone(), to.try_clone()) else { return };
    let (send, recv) = mpsc::channel::<Option<(Instant, Vec<u8>)>>();
    std::thread::spawn(move || {
        let mut rng = seed | 1;
        let mut last = Instant::now();
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = send.send(None);
                    return;
                }
                Ok(n) => {
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    let at = shape.release(Instant::now(), last, rng);
                    last = at;
                    if send.send(Some((at, buf[..n].to_vec()))).is_err() {
                        return;
                    }
                }
            }
        }
    });
    std::thread::spawn(move || {
        while let Ok(Some((at, bytes))) = recv.recv() {
            let now = Instant::now();
            if at > now {
                std::thread::sleep(at - now);
            }
            {
                let mut c = counts.lock().unwrap();
                let waited = Instant::now().saturating_duration_since(now) + (now.saturating_duration_since(at));
                c.longest = c.longest.max(waited);
                c.held += waited;
                c.pieces += 1;
                c.bytes += bytes.len() as u64;
            }
            match shape.rate {
                None => {
                    if to.write_all(&bytes).is_err() {
                        break;
                    }
                }
                Some(rate) => {
                    // in pieces of a tenth of a second's worth
                    let step = (rate / 10).max(1) as usize;
                    for part in bytes.chunks(step) {
                        if to.write_all(part).is_err() {
                            return;
                        }
                        std::thread::sleep(Duration::from_secs_f64(part.len() as f64 / rate as f64));
                    }
                }
            }
        }
        let _ = to.shutdown(Shutdown::Both);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holds_data_in_order_for_about_the_delay() {
        let shape = Shape::parse("60,20").unwrap();
        assert_eq!(shape, Shape { delay: Duration::from_millis(60), jitter: Duration::from_millis(20), rate: None });
        assert_eq!(Shape::parse("10,50,100").unwrap().jitter, Duration::from_millis(10));
        assert!(Shape::parse("x").is_none() && Shape::parse("1").is_none());
        // Check both jitter limits and ordering on the scheduled times. A busy
        // machine can wake the writer arbitrarily late, but never send early.
        let now = Instant::now();
        let latest = now + Duration::from_millis(80);
        assert_eq!(shape.release(now, now, 0), now + Duration::from_millis(40));
        assert_eq!(shape.release(now, now, 40_000), latest);
        assert_eq!(shape.release(now, latest, 0), latest);
        let echo = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = echo.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = echo.accept().unwrap();
            let mut buf = [0u8; 4096];
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 || s.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        });
        let p = Proxy::start(shape).unwrap();
        p.target(at);
        let mut c = TcpStream::connect(p.addr).unwrap();
        let start = Instant::now();
        let mut got = Vec::new();
        for i in 0..20u8 {
            c.write_all(&[i; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(3));
        }
        c.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        while got.len() < 2000 {
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap();
            assert!(n > 0);
            got.extend_from_slice(&buf[..n]);
        }
        // a round trip through the proxy is two holds of 40..80 ms
        assert!(start.elapsed() >= Duration::from_millis(80), "{:?}", start.elapsed());
        let want: Vec<u8> = (0..20u8).flat_map(|i| [i; 100]).collect();
        assert_eq!(got, want, "in order");
        let counts = p.counts.lock().unwrap();
        assert_eq!(counts.connections, 1);
        assert_eq!(counts.bytes, 2 * want.len() as u64, "{counts:?}");
    }
}
