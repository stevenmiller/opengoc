// SPDX-License-Identifier: GPL-3.0-or-later
//! Two peers over an in-memory link, so a test can hold back one side's writes.
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

type Queue = Rc<RefCell<VecDeque<Vec<u8>>>>;
/// Sends wait in `pending` until a flush; a stalled link keeps them there.
struct Memory {
    pending: VecDeque<Vec<u8>>,
    inbox: Queue,
    outbox: Queue,
    stall: Rc<Cell<bool>>,
}
impl Link for Memory {
    fn epoch(&self) -> u64 {
        5
    }
    fn send(&mut self, message: M) -> Result<(), String> {
        // a transfer chunk is a binary frame (it has no JSON form): marked by a byte JSON never starts with
        let bytes = match message {
            M::Chunk(b) => [vec![0xFF], b].concat(),
            m => serde_json::to_vec(&m).unwrap(),
        };
        self.pending.push_back(bytes);
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<M>, String> {
        let next = self.inbox.borrow_mut().pop_front();
        Ok(next.map(|b| match b.split_first() {
            Some((0xFF, chunk)) => M::Chunk(chunk.to_vec()),
            _ => serde_json::from_slice(&b).unwrap(),
        }))
    }
    fn flush(&mut self) -> Result<bool, String> {
        if !self.stall.get() {
            self.outbox.borrow_mut().extend(self.pending.drain(..));
        }
        Ok(self.pending.is_empty())
    }
}

fn city(label: &str) -> Option<Session> {
    let dir = crate::pack_table_tests::generated_pack(label)?;
    let g = formats::GameDir::new(&dir)
        .with_pack(&dir, false)
        .with_independent(vec![]);
    let s = Session::shared_city(&g).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    Some(s)
}

#[test]
fn handshake_checks_save_mode_and_data_even_for_identical_worlds() {
    let Some(mut s) = city("peer-save-mode") else { return };
    let host = Compatibility::new(&s).unwrap();
    assert!(host.independent);
    s.save_mode.independent = false;
    let other = Compatibility::new(&s).unwrap();
    assert!(host.check(&other).unwrap_err().contains("Independent mode"));
    s.save_mode.independent = true;
    s.save_mode.data[0] ^= 1;
    let other = Compatibility::new(&s).unwrap();
    assert!(host.check(&other).unwrap_err().contains("packs differ"));
}

#[test]
fn a_stored_boundary_is_settled_before_the_next_phase_is_read() {
    let (Some(a), Some(b)) = (city("peer-race-a"), city("peer-race-b")) else {
        return;
    };
    let compat = Compatibility::new(&a).unwrap();
    let (one, two): (Queue, Queue) = Default::default();
    let stall = Rc::new(Cell::new(false));
    let link = |inbox: &Queue, outbox: &Queue, stall: &Rc<Cell<bool>>| -> Box<dyn Link> {
        Box::new(Memory {
            pending: VecDeque::new(),
            inbox: inbox.clone(),
            outbox: outbox.clone(),
            stall: stall.clone(),
        })
    };
    let connect = |seat, link| Connection { seat, link };
    let mut host = Peer::new(
        connect(0, link(&one, &two, &Rc::default())),
        a,
        compat.clone(),
    )
    .unwrap();
    let mut join = Peer::new(connect(1, link(&two, &one, &stall)), b, compat).unwrap();
    let both = |host: &mut Peer, join: &mut Peer, n| {
        for _ in 0..n {
            host.pump(WINDOW).unwrap();
            join.pump(WINDOW).unwrap();
        }
    };
    both(&mut host, &mut join, 4);
    assert!(host.connected && join.connected);
    host.input(Request::LobbyReady(0)).unwrap();
    join.input(Request::LobbyReady(0)).unwrap();
    both(&mut host, &mut join, 4);
    assert_eq!((host.prepared, join.prepared), ([true; 2], [true; 2]));

    // The host starts; the joining side launches and stores the host's opening boundary while its own
    // boundary is still held back, so it cannot settle yet.
    stall.set(true);
    host.start().unwrap();
    host.pump(WINDOW).unwrap();
    join.pump(WINDOW).unwrap();
    assert!(join.driver.is_some());
    assert_eq!(join.driver.as_ref().unwrap().phase, Phase::Opening);
    // Its boundary goes out, then another frame is held back, while the host compares, enters
    // planning and commits an order straight away.
    stall.set(false);
    join.link.flush().unwrap();
    join.link.send(M::Ping).unwrap();
    stall.set(true);
    host.pump(WINDOW).unwrap();
    assert_eq!(host.driver.as_ref().unwrap().phase, Phase::Planning);
    let d = host.driver.as_ref().unwrap();
    let lt = overlays::lieutenants(&d.s.world, d.roster.gangs[0] as usize)[0];
    let cmd = d.command(0, vec![commands::Org::Wage { who: lt.0, wage: 71 }]);
    host.input(Request::Edit(cmd)).unwrap();
    host.pump(WINDOW).unwrap();
    // The host's order waits behind the stored boundary. Reading the order before settling the
    // boundary would refuse it as out of phase and end play.
    for _ in 0..4 {
        join.pump(WINDOW).unwrap();
    }
    assert_eq!(join.driver.as_ref().unwrap().phase, Phase::Opening);
    stall.set(false);
    for _ in 0..4 {
        join.pump(WINDOW).unwrap();
    }
    let d = join.driver.as_ref().unwrap();
    assert_eq!((d.phase, d.prefix()), (Phase::Planning, 1));
    assert_eq!(d.digest(), host.driver.as_ref().unwrap().digest());
}

/// The game window's glue (multiplayer/window.rs) on the host, with a joining peer pumped beside it and a real
/// window state: an organiser command from the view reaches both games, a change to the view without a command
/// is taken back, the streets button makes the player ready, and a street order on the view runs in a window on
/// both games.
#[test]
fn the_window_sends_commands_and_takes_back_the_rest() {
    use super::super::{commands::Org, game, window};
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skip: needs a game install");
        return;
    };
    let art = crate::Art::load(&g).expect("art of the install");
    let (a, b) = (Session::shared_city(&g).unwrap(), Session::shared_city(&g).unwrap());
    let compat = Compatibility::new(&a).unwrap();
    let (one, two): (Queue, Queue) = Default::default();
    let link = |inbox: &Queue, outbox: &Queue| -> Box<dyn Link> {
        Box::new(Memory { pending: VecDeque::new(), inbox: inbox.clone(), outbox: outbox.clone(), stall: Rc::default() })
    };
    let mut host = Peer::new(Connection { seat: 0, link: link(&one, &two) }, a, compat.clone()).unwrap();
    let mut join = Peer::new(Connection { seat: 1, link: link(&two, &one) }, b, compat).unwrap();
    for _ in 0..4 {
        host.pump(0).unwrap();
        join.pump(0).unwrap();
    }
    host.input(Request::LobbyReady(0)).unwrap();
    join.input(Request::LobbyReady(0)).unwrap();
    for _ in 0..4 {
        host.pump(0).unwrap();
        join.pump(0).unwrap();
    }
    host.start().unwrap();
    for _ in 0..8 {
        host.pump(0).unwrap();
        join.pump(0).unwrap();
    }
    assert_eq!(host.driver.as_ref().unwrap().phase, Phase::Planning);
    game::stash(host);
    let mut s = game::view().unwrap();
    let mut ui = crate::shell_tests::ui(&g, &art, &s, 1);
    window::begin();
    let host_driver = |f: &dyn Fn(&Driver)| game::with(|n| f(n.driver().unwrap())).unwrap();
    let mut frame = |s: &mut Session, ui: &mut crate::Ui, join: &mut Peer, act: &mut dyn FnMut(&mut Session)| {
        window::frame_start(s, ui, true);
        act(s);
        window::frame_end(s, ui);
        join.pump(WINDOW).unwrap();
    };
    let me = s.player();
    let lt = overlays::lieutenants(&s.world, me)[0];

    // an organiser change: the command, and the change on the view as the organiser makes it
    frame(&mut s, &mut ui, &mut join, &mut |s| {
        crate::organiser::net(Org::Wage { who: lt.0, wage: 77 });
        sim::actions::set_wage(&mut s.world, lt, 77);
    });
    for _ in 0..4 {
        frame(&mut s, &mut ui, &mut join, &mut |_| {});
    }
    let wage = |s: &Session| sim::hoods::wage_state(&s.world, lt).map(|w| w.paid);
    assert_eq!(wage(&s), Some(77), "the view shows the committed change");
    host_driver(&|d| assert_eq!((d.prefix(), wage(&d.s)), (1, Some(77))));
    assert_eq!((join.driver.as_ref().unwrap().prefix(), wage(&join.driver.as_ref().unwrap().s)), (1, Some(77)));

    // a change without a command is taken back
    let cash = sim::week::gang_data(&s.world, me).cash;
    frame(&mut s, &mut ui, &mut join, &mut |s| sim::week::gang_data_mut(&mut s.world, me).cash += 1000);
    assert_eq!(sim::week::gang_data(&s.world, me).cash, cash);
    assert!(window::status().is_some_and(|t| t.contains(super::super::commands::NOT_IN_MP)), "{:?}", window::status());

    // the streets button, then the other player
    ui.organiser = None;
    window::ready();
    for _ in 0..4 {
        frame(&mut s, &mut ui, &mut join, &mut |_| {});
    }
    assert!(window::status().is_some_and(|t| t.contains("Waiting for the other player")), "{:?}", window::status());
    let last = join.driver.as_ref().unwrap().last(1);
    join.input(Request::Ready(last)).unwrap();
    let start = std::time::Instant::now();
    while host_driver_phase() != Phase::Running && start.elapsed() < std::time::Duration::from_secs(120) {
        frame(&mut s, &mut ui, &mut join, &mut |_| {});
    }
    assert_eq!(join.driver.as_ref().unwrap().phase, Phase::Running);

    // a street order on the view: one live command, given on both games at the start of a window
    let Some(super::super::commands::Live::Street { mode, sel, place, .. }) = super::super::headless::street(join.driver.as_ref().unwrap(), 0) else {
        panic!("no own hood to order");
    };
    let people: Vec<sim::world::ObjId> = sel.iter().map(|&i| sim::world::ObjId(i)).collect();
    let pos = place.map(|(xy, sub)| formats::save::objects::Pos { x: xy[0], y: xy[1], f_4: sub[0], f_5: sub[1] });
    let m = crate::street_orders::Mode::from_index(mode).unwrap();
    frame(&mut s, &mut ui, &mut join, &mut |s| {
        let mut list = people.clone();
        crate::street_orders::give(&mut s.world, &mut s.tick, &mut list, m, None, pos.clone());
    });
    let street = |d: &Driver| d.played.iter().flat_map(|b| &b.orders).any(|o| matches!(o.live, super::super::commands::Live::Street { .. }));
    let start = std::time::Instant::now();
    while !street(join.driver.as_ref().unwrap()) && start.elapsed() < std::time::Duration::from_secs(120) {
        frame(&mut s, &mut ui, &mut join, &mut |_| {});
    }
    assert!(street(join.driver.as_ref().unwrap()), "the order reached the other game in a window");
    host_driver(&|d| assert!(street(d)));
    window::end();
    eprintln!("window glue checked through a street order");
}

fn host_driver_phase() -> Phase {
    super::super::game::with(|n| n.driver().map(|d| d.phase)).flatten().unwrap_or(Phase::Over)
}

/// The host has more chunks to send and just drained a batch. A large transfer
/// may take longer than the idle timeout without ever actually stalling.
#[test]
fn draining_a_checkpoint_batch_keeps_the_host_alive() {
    let Some(city) = city("peer-transfer-progress") else { return };
    let compat = Compatibility::new(&city).unwrap();
    let link = Box::new(Closed(5)); // a sink: every flush succeeds
    let mut host = Peer::new(Connection { seat: 0, link }, city, compat).unwrap();
    host.connected = true;
    host.recovery = Some(Recovery { purpose: Purpose::Rejoin, rebuilt: None, own: None, other: None });
    host.outgoing.push_back(vec![1]);
    host.progress = Instant::now() - Duration::from_secs(121);
    host.batch = Instant::now() - BATCH_GAP;
    host.pump(0).unwrap();
    assert!(host.outgoing.is_empty());
    assert_eq!(host.progress, host.batch);
}

/// An opening checkpoint still records last week's window count. Once the new
/// week starts, none of that progress may count against the new grant limit.
#[test]
fn resumed_week_waits_for_fresh_acknowledgements() {
    let Some(city) = city("peer-resumed-lead") else { return };
    let compat = Compatibility::new(&city).unwrap();
    let link = Box::new(Memory {
        pending: VecDeque::new(),
        inbox: Queue::default(),
        outbox: Queue::default(),
        stall: Rc::default(),
    });
    let mut host = Peer::new(Connection { seat: 0, link }, city, compat).unwrap();
    host.connected = true;
    host.launch().unwrap();
    let d = host.driver.as_mut().unwrap();
    d.done = 4 * CHECK_EVERY;
    d.granted = d.done;
    host.resynced(Recovery { purpose: Purpose::Resume, rebuilt: None, own: None, other: None }).unwrap();
    host.agree().unwrap();
    for seat in 0..2 {
        host.order(seat, Request::Ready(0)).unwrap();
    }
    host.agree().unwrap();
    // The other seat has not read any grants yet.
    for _ in 0..=AHEAD {
        host.pump(WINDOW).unwrap();
    }
    assert_eq!(host.driver.as_ref().unwrap().done, AHEAD);
    host.accept(M::Reached(1)).unwrap();
    host.pump(WINDOW).unwrap();
    assert_eq!(host.driver.as_ref().unwrap().done, AHEAD + 1);
}

/// The host probes the round trip once a second, however fast the two loops run, and sizes the lead from the
/// round trip and its own window pace.
#[test]
fn probes_are_paced_and_the_lead_covers_the_round_trip() {
    let (Some(a), Some(b)) = (city("peer-probe-a"), city("peer-probe-b")) else {
        return;
    };
    let compat = Compatibility::new(&a).unwrap();
    let (one, two): (Queue, Queue) = Default::default();
    let link = |inbox: &Queue, outbox: &Queue| -> Box<dyn Link> {
        Box::new(Memory { pending: VecDeque::new(), inbox: inbox.clone(), outbox: outbox.clone(), stall: Rc::default() })
    };
    let mut host = Peer::new(Connection { seat: 0, link: link(&one, &two) }, a, compat.clone()).unwrap();
    let mut join = Peer::new(Connection { seat: 1, link: link(&two, &one) }, b, compat).unwrap();
    let start = Instant::now();
    let mut pumps = 0;
    while start.elapsed() < Duration::from_millis(1500) {
        host.pump(0).unwrap();
        join.pump(0).unwrap();
        pumps += 1;
    }
    assert!(pumps > 1000, "{pumps}");
    assert!((1..=3).contains(&host.probes), "{} probes in 1.5 s", host.probes);
    assert!(host.round_trip().is_some() && join.round_trip().is_none());
    // the lead: AHEAD until both are measured, then enough windows for the round trip plus four variations
    host.pace = None;
    assert_eq!(host.lead(), AHEAD);
    host.rtt = Some((Duration::from_millis(100), Duration::from_millis(10)));
    host.pace = Some(Duration::from_millis(20));
    assert_eq!(host.lead(), AHEAD + 7);
    host.pace = Some(Duration::from_millis(600));
    assert_eq!(host.lead(), AHEAD + 1, "slow speeds: a window covers the round trip");
    host.rtt = Some((Duration::from_secs(2), Duration::from_millis(500)));
    host.pace = Some(Duration::from_millis(5));
    assert_eq!(host.lead(), MAX_LEAD);
    // RFC 6298 smoothing: the first sample sets the variation to half of it
    host.rtt = None;
    host.sample(Duration::from_millis(80));
    assert_eq!(host.rtt, Some((Duration::from_millis(80), Duration::from_millis(40))));
    host.sample(Duration::from_millis(160));
    assert_eq!(host.rtt, Some((Duration::from_millis(90), Duration::from_millis(50))));
}
mod lobby;
