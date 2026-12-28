// SPDX-License-Identifier: GPL-3.0-or-later
//! Loopback-only process-test harness. Uses the actual city loader, host order, grants and batches.
//!
//! Both seats play [`WEEKS`] weeks. Each planning phase sends organiser changes from both seats (pay, an
//! exploration order and its cancellation, a stale second cancellation, a diplomacy offer, an informer purchase
//! that only one seat can win); each week sends street orders, a speed change and a pause and resume from both
//! seats. Every phase boundary and every [`CHECK_EVERY`]th window is compared between the processes.
//!
//! Interruption cases: `drift` (one changed field, then recovery), `damaged` (the recovery transfer is
//! corrupted), `reconnect` (the client drops and rejoins at five points), `resume1` / `resume2` (play into week
//! 2, quit, resume the host's checkpoint in new processes) and `exit` (the client leaves; the host hands its gang
//! to the computer and plays on alone).
//!
//! The connection is the real encrypted one: the host prints `LISTEN <address> <invitation>` and the client is
//! given the invitation in place of an address. `OPENGOC_LAN_CHECK_PUBLIC` names the address the invitation
//! gives out (a test proxy between the two, as a router would be).
use super::{commands::*, peer::Peer, secure, transport::*, *};
use std::io::Write;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

pub const WEEKS: u32 = 3;

fn tick(k: usize) -> [bool; sim::informer::SLOTS] {
    let mut t = [false; sim::informer::SLOTS];
    t[k] = true;
    t
}

fn first_lt(d: &Driver, seat: u8) -> Result<sim::world::ObjId, String> {
    let g = usize::from(d.roster.gangs[usize::from(seat)]);
    overlays::lieutenants(&d.s.world, g)
        .first()
        .copied()
        .ok_or_else(|| "No scripted lieutenant".into())
}

/// The scripted organiser requests of one planning phase, drafted from this machine's current state.
pub(super) fn planning(d: &Driver, seat: u8, step: u32, case: &str) -> Result<Option<Vec<Org>>, String> {
    let lt = first_lt(d, seat)?;
    let g = usize::from(d.roster.gangs[usize::from(seat)]);
    let w = &d.s.world;
    let boss = w.gangs[g].boss;
    let week = d.weeks;
    Ok(Some(match step {
        0 => vec![Org::Wage { who: lt.0, wage: 120 + u16::from(seat) + week as u16 }],
        1 => {
            let Some(oi_target) = sim::order_issue::candidates(w, boss, 12, 4).into_iter().nth(usize::from(seat)) else {
                return Ok(None);
            };
            let card = sim::order_issue::card_in(w.rule_size(), 12, Some(oi_target), 0, 0, 1, 0);
            vec![Org::Issue { lt: lt.0, card: Card::of(&card) }]
        }
        // The newest exploration plan, cancelled twice: the second was drafted against the same plan.
        2 | 3 => {
            let Some(plan) = sim::order_issue::plan_lines(w, lt).iter().rev().find(|p| p.kind == 12).map(|p| p.id) else {
                return Ok(None);
            };
            vec![Org::Cancel { lt: lt.0, plan, bomb: None }]
        }
        4 => {
            let other = d.roster.gangs[usize::from(1 - seat)];
            vec![Org::Offer { target: other, stance: (week % 5) as u8 }]
        }
        // Both seats ask the same informer; buying marks the listed informers sold, so one request loses.
        5 => vec![Org::Informer { index: 0, ticks: tick(0) }],
        6 if case == "unauthorised" && seat == 1 => vec![Org::Wage { who: first_lt(d, 0)?.0, wage: 1 }],
        _ => return Ok(None),
    }))
}

pub(super) fn street(d: &Driver, seat: u8) -> Option<Live> {
    let g = d.roster.gangs[usize::from(seat)];
    let w = &d.s.world;
    let sel: Vec<u32> = (0..w.objects.len() as u32)
        .map(sim::world::ObjId)
        .filter(|&id| !w.is_removed(id) && matches!(crate::street_orders::kind(w, id), 0x1C | 0x1D | 0x1F))
        .filter(|&id| crate::street_orders::is_own_hood(w, id, g))
        .take(2)
        .map(|id| id.0)
        .collect();
    let first = *sel.first()?;
    let p = w.obj(sim::world::ObjId(first)).data.entity()?.pos.clone();
    let (mw, mh) = (w.game.city.blocks_w as i16 * 5, w.game.city.blocks_h as i16 * 5);
    let x = (p.x + 2).clamp(0, mw - 1);
    let y = p.y.clamp(0, mh - 1);
    Some(Live::Street { mode: 3, sel, target: None, place: Some(([x, y], [0x30, 0x30])) })
}

fn replay(dir: &formats::GameDir, d: &Driver, trace: &[(Phase, u32, Sections)]) -> Result<(), String> {
    let mut r = Driver::with_rule(Session::shared_city(dir)?, 0, d.roster, d.manifest, d.rule)?;
    let mut log = d.log.iter().peekable();
    let mut played = d.played.iter();
    for &(phase, n, ref state) in trace {
        if phase != r.phase {
            return Err(format!("Wrong replay phase {:?} at {phase:?}", r.phase));
        }
        r.compare(n, state)?;
        match r.phase {
            Phase::Planning => {
                while let Some(cmd) = log.next_if(|c| c.week == r.s.shown_week()) {
                    r.apply(cmd.seat, cmd)?;
                }
                for seat in 0..SEATS as u8 {
                    if r.playing(usize::from(seat)) {
                        let last = r.last(seat);
                        r.ready(seat, last)?;
                    }
                }
            }
            Phase::Running => {
                let week = r.s.shown_week();
                while r.phase == Phase::Running {
                    let b = played.next().ok_or("Replay ran out of windows")?;
                    if b.week != week {
                        return Err("Replay window from another week".into());
                    }
                    r.grant(b.clone())?;
                    r.advance(u64::MAX, |_| Ok(true))?;
                }
            }
            Phase::Results => {
                for seat in 0..SEATS as u8 {
                    if r.playing(usize::from(seat)) && r.weeks < WEEKS {
                        let last = r.last(seat);
                        r.next_week(seat, last)?;
                    }
                }
            }
            Phase::Over => {}
            p => return Err(format!("Unexpected replay barrier {p:?}")),
        }
    }
    if r.weeks != d.weeks || r.prefix() != d.prefix() || r.digest() != d.digest() {
        return Err("Socket-free replay differed".into());
    }
    Ok(())
}

/// A resumed game, replayed without sockets from the first week through its whole history.
fn replay_history(dir: &formats::GameDir, d: &Driver) -> Result<(), String> {
    let mut r = Driver::with_rule(Session::shared_city(dir)?, 0, d.roster, d.manifest, d.rule)?;
    r.replay(&d.tail(0, 0)?)?;
    if r.digest() != d.digest() {
        return Err("Socket-free replay of the resumed game differed".into());
    }
    Ok(())
}

/// Keep pumping until both processes passed their last comparison. Neither closing
/// the socket nor starting the host's offline replay should race the other seat.
/// The test gives each pair a temporary directory; repeated cases have new sessions.
fn finish_pair(p: &mut Peer, deadline: Instant) -> Result<(), String> {
    let Some(dir) = std::env::var_os("OPENGOC_LAN_CHECK_BARRIER") else { return Ok(()) };
    let session = p.session();
    let marker = |seat: u8| std::path::Path::new(&dir).join(format!("done-{session}-{seat}"));
    let other = marker(1 - p.local);
    std::fs::File::create_new(marker(p.local)).map_err(|e| e.to_string())?;
    while !other.exists() {
        if Instant::now() >= deadline {
            return Err("Waiting for the other seat's final comparison".into());
        }
        let result = p.pump(0);
        // The other process may have marked completion and closed during this pump.
        if !other.exists() {
            result?;
            if p.away.is_some() {
                return Err(p.notice.clone());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let [_, _, case, role, at, fixture] = args else {
        return Err("Expected LAN test case, role, loopback address or invitation, and fixture".into());
    };
    let seat = u8::from(role == "client");
    let ticket = if seat == 1 { Some(secure::ticket(at)?) } else { None };
    let addr: SocketAddr = match &ticket {
        Some(t) => t.address.as_deref().ok_or("Test invitations carry the address")?.parse().map_err(|_| "Bad test endpoint")?,
        None => at.parse().map_err(|_| "Bad test endpoint")?,
    };
    if !addr.ip().is_loopback() {
        return Err("Tests require loopback".into());
    }
    let mut options = Vec::new();
    if seat == 1 && case == "rules" {
        options.push("--original-bugs".to_string());
    }
    crate::fixes::init(&options, crate::edition::Edition::Legacy);
    crate::fixes::init_rules(&options, None);
    let dir = if fixture == "install" {
        formats::GameDir::locate(&[]).map_err(|e| e.to_string())?
    } else {
        formats::GameDir::without_executable(fixture)
            .with_pack(fixture, false)
            .with_independent(vec![])
    };
    let city = Session::shared_city(&dir)?;
    let mut compat = Compatibility::new(&city)?;
    let deadline =
        Instant::now() + Duration::from_secs(if cfg!(debug_assertions) { 1800 } else { 540 });
    let fragment = if case == "fragment" { 17 } else { usize::MAX };
    // The host's gate stays open for a reconnecting player; the client keeps the host's address and key.
    let mut rejoin;
    let link = if seat == 0 {
        let mut gate = Gate::bind(addr)?;
        gate.fragment = fragment;
        let local = gate.local()?;
        let public = std::env::var("OPENGOC_LAN_CHECK_PUBLIC").unwrap_or_else(|_| show(local));
        let invitation = gate.invite(secure::INVITE_LIFE)?;
        println!("LISTEN {local} {}", invitation.text(&public));
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let c = loop {
            match gate.poll(|_, _| false) {
                Some(Arrival::Join(c)) => break c,
                _ if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
                _ => return Err(format!("No player joined: {:?}", gate.note)),
            }
        };
        rejoin = Rejoin::host(gate);
        c
    } else {
        let t = ticket.as_ref().unwrap();
        if case == "oversize" {
            // an admitted player whose first frame claims too many bytes
            let mut s = join_raw(addr, t)?;
            s.write_all(&(MAX as u32 + 1).to_le_bytes()).map_err(|e| e.to_string())?;
            let until = Instant::now() + Duration::from_secs(5);
            while Instant::now() < until {
                let _ = s.flush();
                match std::io::Read::read(&mut s, &mut [0u8; 4096]) {
                    Ok(0) => break,
                    Err(e) if e.kind() != std::io::ErrorKind::WouldBlock => break,
                    _ => std::thread::sleep(Duration::from_millis(5)),
                }
            }
            return Ok(());
        }
        if case == "data" {
            compat.data[0] ^= 1;
        }
        let mut dial = Dial::join(addr, t, fragment);
        let (c, key) = loop {
            match dial.poll() {
                Some(r) => break r?,
                None if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
                None => return Err("Join deadline".into()),
            }
        };
        rejoin = Rejoin::client(addr, key);
        c
    };
    let source = dir.clone();
    let mut p = Peer::new(link, city, compat)?
        .with_city_source(Box::new(move || Session::shared_city(&source)))
        .with_store(store::folder());
    if case == "resume2" && seat == 0 {
        let saved = store::list(&store::folder());
        let newest = saved.first().ok_or("No saved multiplayer game")?;
        p.resume(store::load(&newest.path)?)?;
    }
    if case == "damaged" && seat == 0 {
        p.damage_next = true;
    }
    // Four drops from the client, then one from the host at the next opening.
    let mut drops: Vec<&str> =
        if case == "reconnect" && seat == 1 { vec!["planning", "running", "end", "results"] } else { vec![] };
    let mut retry = Instant::now();
    let mut away_since: Option<Instant> = None;
    let mut drifted = false;
    let mut delayed = 0;
    let mut flipped = false;
    let mut step = 0u32;
    let mut refused = 0u32;
    let mut week_seen = 0;
    let mut live_step = 0u32;
    let mut sent_speed = false;
    let mut held = 0u32;
    let mut pauses = 0u32;
    let mut pumps = 0u32;
    while Instant::now() < deadline {
        pumps = pumps.wrapping_add(1);
        // Stop inside a granted window even when the client keeps up with every
        // grant. A budget of 97 can consume whole 20-tick windows all week.
        let budget = if seat == 0 { 400 } else if drops.first() == Some(&"running") { 1 } else { 97 };
        p.pump(budget)?;
        if case == "resume1" && p.driver.as_ref().is_some_and(|d| d.weeks == 1 && d.phase == Phase::Planning) {
            // Both quit at the start of week 2; the host wrote this week's checkpoint at its opening.
            if p.saved.is_none() && seat == 0 {
                return Err("No checkpoint written".into());
            }
            finish_pair(&mut p, deadline)?;
            println!("SAVED");
            return Ok(());
        }
        if p.away.is_some() {
            // Only the deliberate reconnects and handover should lose a link.
            // In particular, never let a timeout and reconnect hide a stalled resume.
            if !matches!(case.as_str(), "reconnect" | "exit" | "damaged") {
                return Err(format!("Unexpected disconnect during {case}: {}", p.notice));
            }
            if seat == 0 {
                let since = *away_since.get_or_insert_with(Instant::now);
                if case == "damaged" {
                    return Err("The other player left during recovery".into());
                }
                if case == "exit" && since.elapsed() > Duration::from_secs(2) {
                    p.hand_over()?;
                    away_since = None;
                    continue;
                }
                if let Some(conn) = rejoin.accept(|seat, secret| p.admits(seat, secret)) {
                    p.rejoin(conn)?;
                    away_since = None;
                }
            } else {
                match rejoin.dialed() {
                    Some(Ok(conn)) => p.reconnect(conn)?,
                    Some(Err(e)) => eprintln!("reconnect: {e}"),
                    None if retry.elapsed() > Duration::from_millis(300) => {
                        retry = Instant::now();
                        let token = p.token().ok_or("No reconnect token")?;
                        rejoin.dial(1, p.session(), &token);
                    }
                    None => {}
                }
            }
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        if !p.connected || p.pending || p.recovering() {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        let Some(d) = &mut p.driver else {
            if case == "resume2" {
                continue;
            }
            if case == "reverse" {
                // Use a vacant third slot while swapping the two controllers.
                if p.roster.gangs == [0, 1] && seat == 0 && !flipped {
                    p.input(Request::Choose { gang: 2, colour: 0, revision: p.revision })?;
                    flipped = true;
                } else if p.roster.gangs == [2, 1] && seat == 1 {
                    p.input(Request::Choose { gang: 0, colour: 1, revision: p.revision })?;
                } else if p.roster.gangs == [2, 0] && seat == 0 {
                    p.input(Request::Choose { gang: 1, colour: 0, revision: p.revision })?;
                }
                if p.roster.gangs != [1, 0] {
                    continue;
                }
            }
            if case == "hostspeed" && seat == 0 && p.rule == SpeedRule::Anyone {
                p.input(Request::Rule { rule: SpeedRule::Host, revision: p.revision })?;
                continue;
            }
            if !p.prepared[usize::from(seat)] {
                p.input(Request::LobbyReady(p.revision))?;
            } else if seat == 0 && p.prepared == [true; 2] {
                p.start()?;
            }
            continue;
        };
        if d.weeks != week_seen {
            week_seen = d.weeks;
            step = 0;
            live_step = 0;
            sent_speed = false;
            held = 0;
        }
        let mut drop_now = |what: &str| drops.first() == Some(&what) && { drops.remove(0); true };
        match d.phase {
            Phase::End if seat == 1 && drop_now("end") => p.drop_link(),
            Phase::Planning if seat == 1 && step == 3 && drop_now("planning") => p.drop_link(),
            Phase::Running if seat == 1 && d.week_tick > 300 && d.week_tick % WINDOW != 0 && drop_now("running") => p.drop_link(),
            Phase::Results if seat == 1 && drop_now("results") => p.drop_link(),
            Phase::Planning if !d.ready[usize::from(seat)] => {
                // Seat 1 opens its organiser on another page: navigation is not a simulation step.
                if seat == 1 {
                    d.s.open_organiser();
                }
                if let Some(answer) = p.answer.take() {
                    refused += answer.iter().filter(|a| !**a).count() as u32;
                }
                if step < 8 {
                    let edits = planning(d, seat, step, case)?;
                    step += 1;
                    if let Some(edits) = edits {
                        let cmd = d.command(seat, edits);
                        if case == "duplicate" && seat == 1 && step == 2 {
                            let mut dup = cmd.clone();
                            dup.seq = 1;
                            p.input(Request::Edit(dup))?;
                        } else {
                            p.input(Request::Edit(cmd))?;
                        }
                    }
                } else if seat == 1 && case == "delayed" && (!d.ready[0] || delayed < 64) {
                    delayed += 1;
                } else {
                    let last = d.last(seat);
                    p.input(Request::Ready(last))?;
                }
            }
            Phase::Running => {
                let t = d.week_tick;
                if seat == 1 && t > 0 && case == "exit" {
                    return Ok(());
                }
                if seat == 1 && t > 0 && (case == "drift" || case == "damaged") && !drifted {
                    d.s.tick.clock.tick_counter ^= 1;
                    drifted = true;
                }
                let speed_seat = if case == "hostspeed" { 0 } else { u8::from(d.weeks % 2 == 1) };
                let mut send = None;
                match live_step {
                    0 if d.s.tick.clock.speed == 10 => live_step = 1,
                    0 if seat == speed_seat && !sent_speed => send = Some(Live::Speed(10)),
                    // Refused on every machine under the host's rule.
                    0 if case == "hostspeed" && seat == 1 && !sent_speed => send = Some(Live::Speed(4)),
                    1 if t >= 40 => {
                        send = street(d, seat);
                        live_step = 2;
                    }
                    2 if seat == 0 => live_step = 9,
                    2 if t >= 200 => {
                        send = Some(Live::Pause(true));
                        live_step = 3;
                    }
                    3 if d.paused[1] => {
                        held += 1;
                        if held > 20 {
                            send = Some(Live::Pause(false));
                            live_step = 9;
                            pauses += 1;
                        }
                    }
                    _ => {}
                }
                if let Some(live) = send {
                    if !p.can_live() {
                        // Try again on the next pump.
                        if matches!(live, Live::Pause(false)) { live_step = 3; }
                    } else {
                        if matches!(live, Live::Speed(_)) {
                            sent_speed = true;
                        }
                        p.live(live)?;
                    }
                }
            }
            // The client may read Continue and the opening comparison in one pump.
            // Have the host continue last and cut the link right at that transition.
            Phase::Results if case == "reconnect" && seat == 0 && d.weeks == 1 => {
                if d.ready[1] {
                    let last = d.last(seat);
                    p.input(Request::Next(last))?;
                    p.drop_link();
                }
            }
            Phase::Results if d.weeks < WEEKS && !d.ready[usize::from(seat)] => {
                let last = d.last(seat);
                p.input(Request::Next(last))?;
            }
            Phase::Results | Phase::Over if d.weeks >= WEEKS || d.phase == Phase::Over => {
                if case != "exit" {
                    finish_pair(&mut p, deadline)?;
                }
                let d = p.driver.as_ref().ok_or("No final game")?;
                if seat == 0 && case == "resume2" {
                    replay_history(&dir, d)?;
                } else if seat == 0 && case != "exit" {
                    replay(&dir, d, &p.trace)?;
                }
                let trace: Vec<_> = p
                    .trace
                    .iter()
                    .map(|(phase, n, state)| serde_json::json!([format!("{phase:?}"), n, state]))
                    .collect();
                let cash: Vec<i64> = d.roster.gangs.iter().map(|&g| sim::week::gang_data(&d.s.world, usize::from(g)).cash as i64).collect();
                println!(
                    "RESULT {}",
                    serde_json::json!({
                        "trace": trace, "weeks": d.weeks, "ai": d.ai, "windows": d.played.len(),
                        "prefix": d.prefix(), "gangs": d.roster.gangs, "cash": cash,
                        "speed": d.s.tick.clock.speed, "rule": format!("{:?}", d.rule),
                        "seats": format!("{:?}", d.seats), "recoveries": p.recoveries,

                    })
                );
                eprintln!(
                    "SEAT {}",
                    serde_json::json!({"refused": refused, "checks": p.window_checks, "pauses": pauses, "rebuilt": p.rebuilt,
                        "notices": d.notices.iter().cloned().collect::<Vec<_>>(),
                        "rtt_ms": p.round_trip().map(|t| t.as_secs_f64() * 1e3), "lead": p.lead(),
                        "window_ms": p.window_time().map(|t| t.as_secs_f64() * 1e3)})
                );
                return Ok(());
            }
            _ => {}
        }
        std::thread::yield_now();
    }
    Err(format!("Test deadline after {pumps} pumps"))
}
