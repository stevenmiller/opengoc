// SPDX-License-Identifier: GPL-3.0-or-later
//! The lobby's choice of game and the agreed replacements of a running game (Load, Restart, New City), with two
//! peers over the in-memory link. Each runs on the generated pack (Independent mode), so no install is needed.
use super::super::super::lobby::{self, Ask, Catalogue, Choice, Game, Missing, Proposal};
use super::*;
use sim::city_rules::CityRules;

struct Pack {
    g: formats::GameDir,
    dirs: Vec<std::path::PathBuf>,
}
impl Drop for Pack {
    fn drop(&mut self) {
        for d in &self.dirs {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
fn pack(label: &str) -> Option<Pack> {
    let dir = crate::pack_table_tests::generated_pack(label)?;
    let g = formats::GameDir::new(&dir).with_pack(&dir, false).with_independent(vec![]);
    let stores = [0, 1].map(|i| std::env::temp_dir().join(format!("opengoc-{label}-store-{i}-{}", std::process::id())));
    for s in &stores {
        let _ = std::fs::remove_dir_all(s);
    }
    let mut dirs = vec![dir];
    dirs.extend(stores);
    Some(Pack { g, dirs })
}
impl Pack {
    fn store(&self, seat: usize) -> std::path::PathBuf {
        self.dirs[1 + seat].clone()
    }
}

/// The host's Game Rules in these tests: not a preset, so that adopting them shows.
fn rules() -> CityRules {
    CityRules { civic_donations: true, rival_cars: true, ..CityRules::STANDARD }
}

/// Host and joining peers as the lobby makes them (catalogue, game builder, stores); `join_cat` replaces the
/// joining PC's scenario list.
fn peers(p: &Pack, join_cat: Option<Catalogue>, join_store: std::path::PathBuf) -> (Peer, Peer) {
    peers_in(&p.g, p.store(0), join_cat, join_store)
}
fn peers_in(g: &formats::GameDir, host_store: std::path::PathBuf, join_cat: Option<Catalogue>, join_store: std::path::PathBuf) -> (Peer, Peer) {
    let (one, two): (Queue, Queue) = Default::default();
    let link = |inbox: &Queue, outbox: &Queue| -> Box<dyn Link> {
        Box::new(Memory { pending: VecDeque::new(), inbox: inbox.clone(), outbox: outbox.clone(), stall: Rc::default() })
    };
    // Peer::new starts the handshake clock. Build both local cities before either
    // peer starts waiting for the other on this single test thread.
    let prepare = || {
        let city = Session::shared_city(g).unwrap();
        let compat = Compatibility::new(&city).unwrap().for_dir(g);
        (city, compat)
    };
    let (a, b) = (prepare(), prepare());
    let make = |seat: u8, (city, compat), cat: Catalogue, store: std::path::PathBuf, link| {
        let g = g.clone();
        Peer::new(Connection { seat, link }, city, compat)
            .unwrap()
            .with_store(store)
            .with_catalogue(cat)
            .with_games(std::rc::Rc::new(move |game: &Game| lobby::city(&g, game)))
    };
    let cat = Catalogue::load(g);
    let host = make(0, a, cat.clone(), host_store, link(&one, &two)).with_game(Game::new(Choice::default(), rules())).unwrap();
    let join = make(1, b, join_cat.unwrap_or(cat), join_store, link(&two, &one));
    (host, join)
}

#[track_caller]
fn pump(host: &mut Peer, join: &mut Peer, until: impl Fn(&Peer, &Peer) -> bool) {
    // A pump can build a whole city. Check what both peers reached before
    // treating the elapsed time as a stall, even after a slow final pump.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    while !until(host, join) {
        assert!(std::time::Instant::now() < deadline, "not reached: host {} / join {}", host.notice, join.notice);
        host.pump(WINDOW).unwrap();
        join.pump(WINDOW).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
fn idle(p: &Peer) -> bool {
    p.connected && !p.pending
}
fn planning(p: &Peer) -> bool {
    !p.recovering() && p.driver.as_ref().is_some_and(|d| d.phase == Phase::Planning)
}
fn same(host: &Peer, join: &Peer) {
    let (a, b) = (host.driver.as_ref().unwrap(), join.driver.as_ref().unwrap());
    assert_eq!(canonical::differences(&a.digest(), &b.digest()), Vec::<&str>::new());
    assert_eq!((a.prefix(), a.phase, a.roster), (b.prefix(), b.phase, b.roster));
}

/// Both ready, then the host starts and both reach planning.
fn start(host: &mut Peer, join: &mut Peer) {
    pump(host, join, |h, j| idle(h) && idle(j) && h.revision == j.revision);
    host.input(Request::LobbyReady(host.revision)).unwrap();
    join.input(Request::LobbyReady(join.revision)).unwrap();
    pump(host, join, |h, j| h.prepared == [true; 2] && j.prepared == [true; 2] && idle(j));
    host.start().unwrap();
    pump(host, join, |h, j| planning(h) && planning(j));
    same(host, join);
}

/// A host's wage change for the first lieutenant (a committed change to undo).
fn edit(host: &mut Peer, join: &mut Peer) -> u32 {
    let d = host.driver.as_ref().unwrap();
    let lt = overlays::lieutenants(&d.s.world, d.roster.gangs[0] as usize)[0];
    let cmd = d.command(0, vec![commands::Org::Wage { who: lt.0, wage: 71 }]);
    host.input(Request::Edit(cmd)).unwrap();
    let prefix = host.driver.as_ref().unwrap().prefix();
    pump(host, join, |_, j| j.driver.as_ref().unwrap().prefix() == prefix);
    prefix
}

/// The host chooses a generated city in the lobby: the joining PC sees it, both ready marks go, and both PCs
/// start the same city with the host's Game Rules.
#[test]
fn the_host_chooses_the_game_and_both_pcs_play_it_with_its_rules() {
    let Some(p) = pack("mp-lobby-choice") else { return };
    let (mut host, mut join) = peers(&p, None, p.store(1));
    pump(&mut host, &mut join, |h, j| idle(h) && idle(j));
    assert_eq!(join.offer, host.offer, "the joining PC has the host's first choice");
    host.input(Request::LobbyReady(host.revision)).unwrap();
    join.input(Request::LobbyReady(join.revision)).unwrap();
    pump(&mut host, &mut join, |h, j| h.prepared == [true; 2] && j.prepared == [true; 2] && idle(j));
    // a generated city whose seed passes the checks here
    let game = (0..12)
        .map(|n| Game { choice: Choice::City { seed: lobby::random_seed(n), huge: false }, rules: Some(lobby::rules_record(rules())) })
        .find(|g| lobby::city(&p.g, g).is_ok())
        .expect("a generated city");
    host.input(Request::Game { game: game.clone(), revision: host.revision }).unwrap();
    pump(&mut host, &mut join, |h, j| j.offer == h.offer);
    assert_eq!(join.offer.game, game);
    assert_eq!((host.prepared, join.prepared), ([false; 2], [false; 2]), "changing the game clears both ready marks");
    assert_eq!(join.lacks, None);
    // a stale revision changes nothing
    host.input(Request::Game { game: Game::default(), revision: host.revision - 1 }).unwrap();
    assert_eq!(host.offer.game, game);
    start(&mut host, &mut join);
    for peer in [&host, &join] {
        let d = peer.driver.as_ref().unwrap();
        let Choice::City { seed, .. } = game.choice else { unreachable!() };
        assert_eq!(d.s.world.game.city.g_86d4, seed, "the generated city of the chosen seed");
        assert_eq!(d.s.world.city_rules, rules(), "the host's Game Rules on both PCs");
        assert_eq!(d.game, game);
    }
    assert!(host.saved.is_some(), "the opening checkpoint of the chosen game was written");
    let c = store::load(host.saved.as_ref().unwrap()).unwrap();
    assert_eq!(c.header.game, game, "the checkpoint records the game, to rebuild its city");
}

/// A joining PC whose list lacks the chosen scenario says so, cannot get ready, and the host cannot start.
#[test]
fn a_pc_without_the_chosen_scenario_is_told_and_cannot_start() {
    let Some(p) = pack("mp-lobby-missing") else { return };
    let (mut host, mut join) = peers(&p, Some(Catalogue::default()), p.store(1));
    pump(&mut host, &mut join, |h, j| idle(h) && idle(j) && h.lacks.is_some());
    assert_eq!(join.lacks, Some(Missing::Scenario));
    assert_eq!(host.lacks, Some(Missing::Scenario), "the host is told");
    assert!(lobby::missing_text(Missing::Scenario, false).contains("does not have the scenario"));
    let refused = join.input(Request::LobbyReady(join.revision)).unwrap_err();
    assert!(refused.contains("does not have the scenario"), "{refused}");
    host.input(Request::LobbyReady(host.revision)).unwrap();
    assert!(host.start().is_err(), "no start while the other PC lacks the game");
    // a generated city needs no scenario file: the lack goes with the change
    let game = Game { choice: Choice::City { seed: 1, huge: false }, rules: host.offer.game.rules.clone() };
    host.input(Request::Game { game, revision: host.revision }).unwrap();
    pump(&mut host, &mut join, |h, j| j.offer == h.offer);
    assert_eq!((host.lacks, join.lacks), (None, None));
    join.input(Request::LobbyReady(join.revision)).unwrap();
}

/// Restart and New City need the other player's yes; a no changes nothing; afterwards both PCs play the new game
/// with the same seats, and its checkpoints are written.
#[test]
fn restart_and_new_city_need_the_other_players_agreement() {
    let Some(p) = pack("mp-lobby-restart") else { return };
    let (mut host, mut join) = peers(&p, None, p.store(1));
    start(&mut host, &mut join);
    let roster = host.roster;
    let fresh = host.driver.as_ref().unwrap().s.world.clone();
    assert!(join.propose(Ask::Restart).is_err(), "only the host asks");
    edit(&mut host, &mut join);

    // no
    assert!(host.propose(Ask::Restart).unwrap().contains("Asking"));
    assert!(host.propose(Ask::Restart).is_err(), "one question at a time");
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    assert_eq!(join.proposal.as_ref().unwrap().1, Proposal::Restart);
    join.answer(false).unwrap();
    pump(&mut host, &mut join, |h, _| h.proposal.is_none());
    assert!(host.notice.contains("said no"), "{}", host.notice);
    assert_eq!((host.generation, join.generation), (0, 0));
    assert_eq!(host.driver.as_ref().unwrap().prefix(), 1, "the game goes on unchanged");
    same(&host, &join);

    // yes: the game from its start again
    host.propose(Ask::Restart).unwrap();
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    join.answer(true).unwrap();
    assert!(join.input(Request::Ready(0)).is_err(), "nothing else is sent while waiting for the host");
    pump(&mut host, &mut join, |h, j| h.generation == 1 && j.generation == 1 && planning(h) && planning(j));
    same(&host, &join);
    let d = host.driver.as_ref().unwrap();
    assert_eq!((d.prefix(), d.roster, d.weeks), (0, roster, 0));
    assert_eq!(d.s.world.objects, fresh.objects, "the restarted city is the one the game started with");
    assert!(host.save_now().is_ok(), "the restarted game has an agreed checkpoint");

    // New City: another generated city with the same rules and seats
    host.propose(Ask::NewCity).unwrap();
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    assert!(matches!(join.proposal.as_ref().unwrap().1, Proposal::NewCity { .. }));
    join.answer(true).unwrap();
    pump(&mut host, &mut join, |h, j| h.generation == 2 && j.generation == 2 && planning(h) && planning(j));
    same(&host, &join);
    let d = host.driver.as_ref().unwrap();
    assert!(matches!(d.game.choice, Choice::City { huge: false, .. }));
    assert_eq!((d.roster, d.s.world.city_rules), (roster, rules()));
    let saved = host.saved.clone().expect("the new city's opening checkpoint");
    assert_eq!(store::load(&saved).unwrap().header.game, d.game);
    // and play goes on: both ready, the week processing and the first windows
    for (peer, seat) in [(&mut host, 0u8), (&mut join, 1)] {
        let last = peer.driver.as_ref().unwrap().last(seat);
        peer.input(Request::Ready(last)).unwrap();
    }
    pump(&mut host, &mut join, |h, j| [h, j].iter().all(|p| p.driver.as_ref().unwrap().done >= 2));
}

/// The host loads one of its checkpoints once the other player agrees; a PC that did not play that game refuses
/// by itself; a load leaves checkpoints and resuming working.
#[test]
fn load_needs_the_other_player_and_their_seat_in_that_game() {
    let Some(p) = pack("mp-lobby-load") else { return };
    let (mut host, mut join) = peers(&p, None, p.store(1));
    start(&mut host, &mut join);
    let opening = host.saved.clone().expect("the week's opening checkpoint");
    let start_digest = host.driver.as_ref().unwrap().digest();
    edit(&mut host, &mut join);
    assert!(join.propose(Ask::Load(opening.clone())).is_err(), "only the host loads");

    // the other player says no
    host.propose(Ask::Load(opening.clone())).unwrap();
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    assert!(join.notice.contains("week"), "{}", join.notice);
    join.answer(false).unwrap();
    pump(&mut host, &mut join, |h, _| h.proposal.is_none());
    assert_eq!(host.driver.as_ref().unwrap().prefix(), 1);

    // yes: both PCs continue from the checkpoint
    host.propose(Ask::Load(opening.clone())).unwrap();
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    join.answer(true).unwrap();
    pump(&mut host, &mut join, |h, j| h.generation == 1 && j.generation == 1 && planning(h) && planning(j));
    same(&host, &join);
    assert_eq!(host.driver.as_ref().unwrap().prefix(), 0, "back to the checkpoint's point");
    assert_eq!(host.driver.as_ref().unwrap().digest(), start_digest, "the game as it was at the checkpoint");
    assert!(join.notice.contains("loaded"), "{}", join.notice);
    // play and checkpoints go on from there
    edit(&mut host, &mut join);
    same(&host, &join);
    assert!(host.save_now().is_ok());

    // a PC that did not play the other gang in that game refuses at once (its own store has no seat ticket)
    let other = p.store(1).with_extension("other");
    let (mut host2, mut join2) = peers(&p, None, other.clone());
    // (another game: the in-memory link has a fixed session number, so change the lobby)
    pump(&mut host2, &mut join2, |h, j| idle(h) && idle(j));
    host2.input(Request::Rule { rule: SpeedRule::Host, revision: host2.revision }).unwrap();
    start(&mut host2, &mut join2);
    host2.propose(Ask::Load(opening)).unwrap();
    pump(&mut host2, &mut join2, |h, _| h.proposal.is_none());
    assert!(host2.notice.contains("did not play"), "{}", host2.notice);
    assert!(join2.notice.contains("did not play"), "{}", join2.notice);
    assert_eq!(host2.generation, 0);
    let _ = std::fs::remove_dir_all(other);
}

/// A yes that comes after the week has moved on is withdrawn on both PCs; nothing is replaced.
#[test]
fn a_late_answer_is_withdrawn() {
    let Some(p) = pack("mp-lobby-late") else { return };
    let (mut host, mut join) = peers(&p, None, p.store(1));
    start(&mut host, &mut join);
    host.propose(Ask::Restart).unwrap();
    pump(&mut host, &mut join, |_, j| j.proposal.is_some());
    // both press the streets button before the answer
    for (peer, seat) in [(&mut host, 0u8), (&mut join, 1)] {
        let last = peer.driver.as_ref().unwrap().last(seat);
        peer.input(Request::Ready(last)).unwrap();
    }
    pump(&mut host, &mut join, |h, j| [h, j].iter().all(|p| p.driver.as_ref().unwrap().phase == Phase::Running));
    join.answer(true).unwrap();
    pump(&mut host, &mut join, |h, j| h.proposal.is_none() && j.notice.contains("no longer applies"));
    assert!(host.notice.contains("Too late"), "{}", host.notice);
    assert_eq!((host.generation, join.generation), (0, 0));
    pump(&mut host, &mut join, |h, j| [h, j].iter().all(|p| p.driver.as_ref().unwrap().done >= 2));
}

/// The game window of the joining player: the host's question on its banner, Y agrees, and after the restart the
/// window shows the new game with its organiser open.
#[test]
fn the_other_players_window_asks_and_y_agrees() {
    use super::super::super::{game, window};
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skip: needs a game install");
        return;
    };
    let art = crate::Art::load(&g).expect("art of the install");
    let stores = [0, 1].map(|i| std::env::temp_dir().join(format!("opengoc-mp-lobby-window-{i}-{}", std::process::id())));
    let (mut host, mut join) = peers_in(&g, stores[0].clone(), None, stores[1].clone());
    start(&mut host, &mut join);
    game::stash(join);
    let mut s = game::view().unwrap();
    let mut ui = crate::shell_tests::ui(&g, &art, &s, 1);
    // main.rs: every game starts in the organiser
    ui.organiser = Some(crate::organiser::Organiser::open());
    window::begin();
    let frame = |s: &mut Session, ui: &mut crate::Ui, host: &mut Peer| {
        window::frame_start(s, ui, true);
        window::frame_end(s, ui);
        host.pump(WINDOW).unwrap();
    };
    let until = |s: &mut Session, ui: &mut crate::Ui, host: &mut Peer, done: &dyn Fn(&crate::Ui, &Peer) -> bool| {
        let t = std::time::Instant::now();
        while !done(ui, host) && t.elapsed() < std::time::Duration::from_secs(120) {
            frame(s, ui, host);
        }
        assert!(done(ui, host), "{:?} / {}", window::status(), host.notice);
    };
    host.propose(Ask::Restart).unwrap();
    until(&mut s, &mut ui, &mut host, &|_, _| window::status().is_some_and(|t| t.contains("restart") && t.contains("Y: agree")));
    assert!(window::key(&mut ui, 0x59), "Y answers the host");
    // the restart closes the organiser of the old game; the new game's planning opens it again
    ui.organiser = None;
    let joined = || game::with(|n| (n.peer.generation, n.driver().map(|d| d.phase))).unwrap();
    until(&mut s, &mut ui, &mut host, &|ui, h| {
        h.generation == 1 && joined() == (1, Some(Phase::Planning)) && planning(h) && ui.organiser.is_some()
    });
    // the window shows the new game: the view is a copy of the committed one, which equals the host's
    let committed = game::with(|n| n.driver().unwrap().digest()).unwrap();
    assert_eq!(committed, host.driver.as_ref().unwrap().digest());
    let shown = game::with(|n| n.driver().unwrap().s.world.objects.clone()).unwrap();
    assert_eq!(s.world.objects, shown);
    assert!(window::status().is_none_or(|t| !t.contains("Y: agree")), "{:?}", window::status());
    window::end();
    for d in stores {
        let _ = std::fs::remove_dir_all(d);
    }
}
