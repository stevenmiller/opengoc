// SPDX-License-Identifier: GPL-3.0-or-later
//! Versioned lossless multiplayer checkpoints. Not an ordinary save: `save_out` repairs and normalises live state
//! and a legacy reload reseeds the generator from a peek (docs/systems/rng.md), so a save cannot continue a shared
//! game exactly. A checkpoint is the same field walk as the boundary digest ([`canonical`]), written out instead of
//! hashed, without the static data: the reader supplies its own installation's tables and must then reproduce the
//! recorded digest, data section included.
//!
//! A checkpoint from a file or a peer is untrusted. It is size-checked before allocation, its body hash checked
//! before decoding, read by a bounded decoder, rebuilt in a fresh session apart from the running one, and accepted
//! only when the rebuilt session's digest equals the recorded one.
use super::transport::Compatibility;
use super::*;
use canonical::{Decode, Decoder, Encoder};

/// Bump for any change to the layout below or to the encoded types.
pub const FORMAT: u32 = 3;
const MAGIC: [u8; 8] = *b"OGOC-MPC";
/// Largest checkpoint accepted from a file or a peer (64 MiB, the design's cap pending measurement).
pub const MAX_BYTES: usize = 64 << 20;
/// Largest header (it is small and fixed in practice).
const MAX_HEADER: usize = 4096;

/// What a checkpoint says about itself. Read and checked before the body is decoded.
#[derive(Clone, Debug, PartialEq, Eq, Encode)]
pub struct Header {
    pub format: u32,
    pub schema: u32,
    pub build: Hash,
    pub data: Hash,
    pub rules: Hash,
    /// The game's identity (the launch manifest).
    pub manifest: Hash,
    /// The lobby's choice: which city to load as the template that supplies the static data.
    pub game: super::lobby::Game,
    pub week: u32,
    /// Weeks played in this game.
    pub weeks: u32,
    pub phase: Phase,
    pub prefix: u32,
    /// Ticks run in the week.
    pub ticks: u64,
    pub roster: Roster,
    pub seats: [Seat; SEATS],
    pub digest: Sections,
    pub length: u64,
    pub body: Hash,
}

/// The driver's part of a checkpoint: everything but its local notices.
#[derive(Clone, Debug, Encode)]
struct Plan {
    roster: Roster,
    rule: SpeedRule,
    phase: Phase,
    seats: [Seat; SEATS],
    ready: [bool; SEATS],
    ai: u8,
    log: Vec<Command>,
    played: Vec<Batch>,
    paused: [bool; SEATS],
    week_tick: u64,
    granted: u32,
    done: u32,
    left: u64,
    pending: Vec<Batch>,
    weeks: u32,
    chain: Hash,
    count: u32,
    seq: [u32; SEATS],
    lseq: [u32; SEATS],
}

/// The session's runtime state outside the world and tick state that the next steps read.
#[derive(Clone, Debug, Encode)]
struct Extra {
    main: sim::rng::CrtRng,
    ai_turns: u8,
    week_box: Option<String>,
    endings: Option<(Vec<(u8, u8)>, Option<u8>)>,
    processing_due: bool,
    proc_step: Option<u32>,
    paper: Option<sim::news::Newspaper>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub header: Header,
    pub body: Vec<u8>,
}

fn header_bytes(h: &Header) -> Vec<u8> {
    let mut out = Encoder::capturing(false);
    h.encode(&mut out);
    out.finish_with_bytes().1
}

impl Checkpoint {
    /// The state at a quiescent boundary (no turn step, tick or popup under way).
    pub fn take(d: &Driver, compat: &Compatibility) -> Result<Self, String> {
        let s = &d.s;
        if s.game_over.is_some() || s.proc_marks.is_some() || s.world.drive_kit.is_some() {
            return Err("Not at a checkpoint boundary".into());
        }
        let local = s.local.ok_or("Not a shared game")?;
        if !matches!(d.phase, Phase::Opening | Phase::Sealed | Phase::End) {
            return Err("Not at a checkpoint boundary".into());
        }
        let plan = Plan {
            roster: d.roster,
            rule: d.rule,
            phase: d.phase,
            seats: d.seats,
            ready: d.ready,
            ai: d.ai,
            log: d.log.clone(),
            played: d.played.clone(),
            paused: d.paused,
            week_tick: d.week_tick,
            granted: d.granted,
            done: d.done,
            left: d.left,
            pending: d.pending.iter().cloned().collect(),
            weeks: d.weeks,
            chain: d.chain,
            count: d.count,
            seq: d.seq,
            lseq: d.lseq,
        };
        let extra = Extra {
            main: local.main,
            ai_turns: local.ai_turns,
            week_box: s.week_box.clone(),
            endings: s.last_report.as_ref().map(|r| (r.human_endings.clone(), r.ending)),
            processing_due: s.processing_due,
            proc_step: s.proc_step,
            paper: s.paper.clone(),
        };
        let mut out = Encoder::capturing(true);
        (&plan, &extra, &s.world, &s.tick).encode(&mut out);
        let (_, body) = out.finish_with_bytes();
        if body.len() > MAX_BYTES {
            return Err("Checkpoint larger than the limit".into());
        }
        Ok(Self {
            header: Header {
                format: FORMAT,
                schema: compat.schema,
                build: compat.build,
                data: compat.data,
                rules: compat.rules,
                manifest: d.manifest,
                game: d.game.clone(),
                week: s.shown_week(),
                weeks: d.weeks,
                phase: d.phase,
                prefix: d.prefix(),
                ticks: d.week_tick,
                roster: d.roster,
                seats: d.seats,
                digest: d.digest(),
                length: body.len() as u64,
                body: canonical::hash(&body),
            },
            body,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let header = header_bytes(&self.header);
        let mut out = Vec::with_capacity(12 + header.len() + self.body.len());
        out.extend(MAGIC);
        out.extend((header.len() as u32).to_le_bytes());
        out.extend(header);
        out.extend(&self.body);
        out
    }

    /// Reads only the header: for listing saved games without loading them.
    pub fn peek(bytes: &[u8]) -> Result<Header, String> {
        if bytes.len() < 12 || bytes[..8] != MAGIC {
            return Err("Not a multiplayer checkpoint".into());
        }
        let n = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if n > MAX_HEADER || n > bytes.len() - 12 {
            return Err("Damaged checkpoint header".into());
        }
        let header: Header =
            canonical::decode_all(&bytes[12..12 + n]).map_err(|e| format!("Damaged checkpoint header: {e}"))?;
        if header.format != FORMAT {
            return Err("Checkpoint from a different OpenGOC version".into());
        }
        Ok(header)
    }

    /// Checks the size, version and body hash. Nothing in the body is decoded yet.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES + MAX_HEADER + 12 {
            return Err("Checkpoint larger than the limit".into());
        }
        let header = Self::peek(bytes)?;
        let start = 12 + u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let body = &bytes[start..];
        if header.length != body.len() as u64 || canonical::hash(body) != header.body {
            return Err("Damaged checkpoint".into());
        }
        Ok(Self { header, body: body.to_vec() })
    }

    /// Rebuilds the game in `template`, a freshly loaded copy of the same scenario that supplies the static data.
    /// The running game is not touched; a panic while reading a hostile body is caught and reported.
    pub fn restore(&self, template: Session, seat: u8, compat: &Compatibility) -> Result<Driver, String> {
        let h = &self.header;
        if h.format != FORMAT || h.schema != compat.schema {
            return Err("Checkpoint from a different OpenGOC version".into());
        }
        if h.build != compat.build {
            return Err("Checkpoint from a different game build".into());
        }
        if h.rules != compat.rules {
            return Err("Checkpoint made with different fix settings".into());
        }
        if h.data != compat.data {
            return Err("Checkpoint made with different scenario or data".into());
        }
        if seat > 1 || !h.roster.valid() {
            return Err("Invalid checkpoint seat".into());
        }
        if !h.game.valid(compat.independent) {
            return Err("Checkpoint of a game this PC cannot play".into());
        }
        let body = &self.body;
        let manifest = h.manifest;
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            decode(template, body, seat, manifest)
        }));
        let mut d = match read {
            Ok(r) => r?,
            Err(_) => return Err("Damaged checkpoint".into()),
        };
        d.game = h.game.clone();
        let digest = d.digest();
        if digest != h.digest {
            let differ = canonical::differences(&digest, &h.digest);
            return Err(if differ == ["data"] {
                "Checkpoint made with different scenario or data".into()
            } else {
                format!("Checkpoint does not rebuild the same game: {}", differ.join(", "))
            });
        }
        if d.phase != h.phase
            || d.prefix() != h.prefix
            || d.roster != h.roster
            || d.week_tick != h.ticks
            || d.weeks != h.weeks
            || d.seats != h.seats
        {
            return Err("Damaged checkpoint".into());
        }
        Ok(d)
    }
}

fn decode(mut t: Session, body: &[u8], seat: u8, manifest: Hash) -> Result<Driver, String> {
    // In field order of the data section: the world's tables and assets, then the tick state's tables.
    let supply: Vec<Box<dyn std::any::Any>> = vec![
        Box::new(t.world.tables.clone()),
        Box::new(t.world.assets.take()),
        Box::new(t.tick.anims.clone()),
        Box::new(t.tick.vehicle_anims.clone()),
        Box::new(t.tick.maneuvers.clone()),
        Box::new(t.tick.tan),
        Box::new(t.tick.actions.clone()),
        Box::new(t.tick.sin.clone()),
    ];
    let mut r = Decoder::with_supply(body, supply);
    let (plan, extra, world, tick) =
        <(Plan, Extra, sim::world::World, sim::tick::TickState)>::decode(&mut r).map_err(|e| e.to_string())?;
    r.finish().map_err(|e| e.to_string())?;
    if !plan.roster.valid()
        || !matches!(plan.phase, Phase::Opening | Phase::Sealed | Phase::End)
        || plan.pending.len() > LIMIT as usize
    {
        return Err("Damaged checkpoint".into());
    }
    if !world.shared || world.gangs.len() != 4 {
        return Err("Damaged checkpoint".into());
    }
    t.world = world;
    t.tick = tick;
    // The control mask and message mutes come from the checkpoint (a vacated seat is the computer's); only this
    // machine's seat and view are local.
    t.local = Some(crate::session::Local {
        seat,
        viewer: plan.roster.gangs[seat as usize],
        main: extra.main,
        ai_turns: extra.ai_turns,
    });
    t.clock = None;
    t.opts.clock = None;
    t.week_box = extra.week_box;
    t.last_report = extra.endings.map(|(human_endings, ending)| sim::week::WeekReport {
        human_endings,
        ending,
        ..Default::default()
    });
    t.processing_due = extra.processing_due;
    t.proc_step = extra.proc_step;
    t.proc_marks = None;
    t.paper = extra.paper;
    Ok(Driver {
        s: t,
        game: Default::default(),
        roster: plan.roster,
        rule: plan.rule,
        phase: plan.phase,
        seats: plan.seats,
        ready: plan.ready,
        ai: plan.ai,
        log: plan.log,
        played: plan.played,
        paused: plan.paused,
        week_tick: plan.week_tick,
        granted: plan.granted,
        done: plan.done,
        left: plan.left,
        pending: plan.pending.into(),
        notices: Default::default(),
        weeks: plan.weeks,
        chain: plan.chain,
        count: plan.count,
        manifest,
        seq: plan.seq,
        lseq: plan.lseq,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) struct Fixture {
        pub dir: formats::GameDir,
        path: std::path::PathBuf,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
    pub(crate) fn fixture(label: &str) -> Option<Fixture> {
        let path = crate::pack_table_tests::generated_pack(label)?;
        let dir = formats::GameDir::new(&path).with_pack(&path, false).with_independent(vec![]);
        Some(Fixture { dir, path })
    }
    pub(crate) fn compat() -> Compatibility {
        Compatibility { schema: canonical::SCHEMA, build: [1; 32], data: [2; 32], rules: [3; 32], independent: false, original: false, fixes: vec![] }
    }

    /// Where a scripted game is within its planning phase.
    #[derive(Default)]
    pub(crate) struct Script {
        step: [u32; 2],
    }

    /// One deterministic step of a scripted game played by both seats in one driver: one organiser request,
    /// a Ready, a comparison, or 13 ticks (so steps end inside windows). Returns false after the last week.
    pub(crate) fn step(d: &mut Driver, weeks: u32, script: &mut Script) -> Result<bool, String> {
        match d.phase {
            Phase::Opening | Phase::Sealed | Phase::End => {
                if d.phase == Phase::Opening {
                    *script = Script::default();
                }
                let own = d.digest();
                d.compare(d.prefix(), &own)?;
            }
            Phase::Planning => {
                let seat = usize::from(d.ready[0] || (!d.ready[1] && script.step[1] < script.step[0]));
                if script.step[seat] < 8 {
                    let edits = super::super::headless::planning(d, seat as u8, script.step[seat], "normal")?;
                    script.step[seat] += 1;
                    if let Some(edits) = edits {
                        let cmd = d.command(seat as u8, edits);
                        d.apply(seat as u8, &cmd)?;
                    }
                } else {
                    d.ready(seat as u8, d.last(seat as u8))?;
                }
            }
            Phase::Running => {
                if d.can_grant(d.done, AHEAD) {
                    let live = match d.granted {
                        3 => Some((0, Live::Speed(10))),
                        5 => super::super::headless::street(d, 0).map(|l| (0, l)),
                        7 => Some((1, Live::Pause(true))),
                        9 => Some((1, Live::Pause(false))),
                        _ => None,
                    };
                    let orders = live.map(|(seat, l)| d.order(seat, d.last_live(seat) + 1, l)).into_iter().collect();
                    let b = d.batch(orders);
                    d.grant(b)?;
                }
                d.advance(13, |_| Ok(true))?;
            }
            Phase::Results => {
                if d.weeks >= weeks {
                    return Ok(false);
                }
                for seat in 0..2u8 {
                    d.next_week(seat, d.last(seat))?;
                }
            }
            Phase::Over => return Ok(false),
        }
        Ok(true)
    }

    fn boundary(d: &Driver) -> bool {
        matches!(d.phase, Phase::Opening | Phase::Sealed | Phase::End)
    }

    #[test]
    fn restored_checkpoints_continue_exactly_over_several_weeks() {
        let Some(f) = fixture("mp-checkpoint") else { return };
        let template = || Session::shared_city(&f.dir).unwrap();
        let mut d = Driver::new(template(), 0, Roster::default(), [7; 32]).unwrap();
        let weeks = 3;
        let mut script = Script::default();
        let mut points = vec![];
        let mut digests = vec![];
        // (digest, the latest checkpoint, the tail from it) at points inside phases: what a rejoin sends.
        let mut inside = vec![];
        let mut calls = 0u32;
        loop {
            if boundary(&d) {
                let at = std::time::Instant::now();
                let c = Checkpoint::take(&d, &compat()).unwrap();
                eprintln!("checkpoint week {} {:?}: {} bytes in {:?}", d.s.shown_week(), d.phase, c.body.len(), at.elapsed());
                digests.push(d.digest());
                points.push((c.to_bytes(), d.log.len(), d.played.len()));
            } else if calls % 61 == 0 || (d.phase == Phase::Results && inside.last().is_none_or(|i: &(Sections, usize, Tail)| i.2.phase != Phase::Results)) {
                let (_, log, played) = points.last().unwrap();
                inside.push((d.digest(), points.len() - 1, d.tail(*log, *played).unwrap()));
            }
            calls += 1;
            if !step(&mut d, weeks, &mut script).unwrap() {
                break;
            }
        }
        let end = d.digest();
        assert_eq!(d.weeks, weeks);
        assert_eq!(points.len(), 3 * weeks as usize);
        assert!(d.played.iter().any(|b| b.ticks == 0), "a paused window");
        assert!(d.played.iter().any(|b| !b.orders.is_empty()), "live orders");
        for (i, (bytes, ..)) in points.iter().enumerate() {
            let c = Checkpoint::parse(bytes).unwrap();
            let mut r = c.restore(template(), (i % 2) as u8, &compat()).unwrap();
            assert_eq!(r.digest(), digests[i], "restored digest at point {i}");
            // Every point rebuilds; continuing from all of them takes minutes, so continue from a few boundaries
            // of each kind (street time of week 1, end of week 2, opening of week 3).
            if ![1, 5, 6].contains(&i) {
                continue;
            }
            let mut seen = i;
            let mut script = Script::default();
            script.step = [8, 8];
            loop {
                if boundary(&r) && seen < digests.len() {
                    let differ = canonical::differences(&r.digest(), &digests[seen]);
                    assert!(differ.is_empty(), "point {i} continued to {seen}: {differ:?}");
                    seen += 1;
                }
                if !step(&mut r, weeks, &mut script).unwrap() {
                    break;
                }
            }
            assert_eq!(seen, digests.len());
            assert_eq!(r.digest(), end, "continued from point {i}");
        }
        // A rejoining machine: the latest checkpoint and the tail since reach the same state, in planning, between
        // windows, inside a window and at the results.
        let phases: Vec<_> = inside.iter().map(|i| (i.2.phase, i.2.weeks, i.2.week_tick % WINDOW)).collect();
        eprintln!("rejoin points: {phases:?}");
        assert!(phases.iter().any(|p| p.0 == Phase::Planning) && phases.iter().any(|p| p.0 == Phase::Results));
        assert!(phases.iter().any(|p| p.0 == Phase::Running && p.2 != 0));
        for (n, (digest, point, tail)) in inside.iter().enumerate() {
            let c = Checkpoint::parse(&points[*point].0).unwrap();
            let mut r = c.restore(template(), 1, &compat()).unwrap();
            r.replay(tail).unwrap_or_else(|e| panic!("rejoin {n}: {e}"));
            let differ = canonical::differences(&r.digest(), digest);
            assert!(differ.is_empty(), "rejoin {n} at {:?}: {differ:?}", tail.phase);
        }
    }

    #[test]
    fn damaged_or_foreign_checkpoints_are_rejected() {
        let Some(f) = fixture("mp-damaged") else { return };
        let template = || Session::shared_city(&f.dir).unwrap();
        let d = Driver::new(template(), 0, Roster::default(), [9; 32]).unwrap();
        let good = Checkpoint::take(&d, &compat()).unwrap();
        let bytes = good.to_bytes();
        assert_eq!(Checkpoint::parse(&bytes).unwrap(), good);
        // Truncated anywhere, extended, or one flipped bit: the size and body hash fail before decoding.
        for n in [0, 7, 12, 100, bytes.len() / 2, bytes.len() - 1] {
            assert!(Checkpoint::parse(&bytes[..n]).is_err(), "truncated at {n}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Checkpoint::parse(&longer).is_err());
        let mut flipped = bytes.clone();
        let at = bytes.len() - 1000;
        flipped[at] ^= 4;
        assert_eq!(Checkpoint::parse(&flipped).unwrap_err(), "Damaged checkpoint");
        let mut header = bytes.clone();
        header[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Checkpoint::parse(&header).is_err());
        // A body that matches its own hash but not its digest (a hostile or buggy sender), at several places:
        // decoding fails or the rebuilt game differs; either way an error, never a panic or a running game.
        for at in [0, 40, good.body.len() / 3, good.body.len() / 2, good.body.len() - 9] {
            let mut forged = good.clone();
            forged.body[at] ^= 0x40;
            forged.header.body = canonical::hash(&forged.body);
            let again = Checkpoint::parse(&forged.to_bytes()).unwrap();
            assert!(again.restore(template(), 1, &compat()).is_err(), "forged byte {at}");
        }
        // Another build, rule set or scenario.
        for change in 0..3 {
            let mut other = compat();
            match change {
                0 => other.build[0] ^= 1,
                1 => other.rules[0] ^= 1,
                _ => other.data[0] ^= 1,
            }
            assert!(good.restore(template(), 0, &other).is_err());
        }
        // The header's own claims must match the rebuilt game.
        let mut wrong = good.clone();
        wrong.header.prefix = 3;
        assert!(wrong.restore(template(), 0, &compat()).is_err());
        assert!(good.restore(template(), 2, &compat()).is_err());
        assert!(good.restore(template(), 1, &compat()).is_ok());
    }
}
