// SPDX-License-Identifier: GPL-3.0-or-later
use super::{live::HOUR, *};
use crate::{gfx::{Art, Frame}, names, save_out, shell_tests};
use sim::incidents::{Cause, Incident, Kind, Person};
use std::{fs, path::Path};

fn scene() -> (formats::GameDir, Art, Session) {
    let game = formats::test_game_dir().expect("set the asset folder");
    crate::org_art::init(&game);
    names::init(&game);
    crate::portrait::init(&game);
    crate::rooftop::init(&game);
    let art = Art::load(&game).unwrap();
    let mut s = Session::new_game(&game, "Scene1.dat").unwrap();
    s.journal = Some(Box::default());
    (game, art, s)
}

/// Our boss, and the boss of another gang who nobody here has met.
fn people(s: &Session) -> (usize, Person, Person) {
    let (w, me) = (&s.world, s.player());
    let boss = |slot: usize| Person::from_world(w, w.gangs[slot].boss).unwrap();
    let mut stranger = boss((me + 1) % w.gang_count());
    stranger.known = 0;
    (me, boss(me), stranger)
}

fn event(tick: u32, at: Place, kind: Kind) -> Incident {
    Incident { week: 0, tick, x: at.0 as i16, y: at.1 as i16, kind, actor: None, victim: None, target_gang: None }
}

#[test]
#[ignore = "requires local assets"]
fn attribution_is_scoped_and_identification_is_frozen_at_the_time() {
    let (_, _, s) = scene();
    let (me, ours, stranger) = people(&s);
    let note = |e: &Incident| {
        let mut book = Journal::default();
        book.note(&s.world, me, 1, 0, e);
        book.entries.pop()
    };
    let name = stranger.name(names::all()).unwrap();
    let mut death = Incident { actor: Some(stranger.clone()), victim: Some(ours), ..event(0, (1, 1), Kind::Death(Cause::Gunfire)) };
    let redacted = note(&death).unwrap();
    assert_eq!((redacted.hidden, redacted.level, &redacted.places[..]), (false, Level::Urgent, &[(1, 1)][..]));
    assert!(!redacted.title.contains(&name) && !redacted.detail.contains(&name) && redacted.rival.is_none());
    assert!(redacted.text(true).contains(&name));
    // The same event without a culprit reads the same, so the missing name gives nothing away.
    death.actor = None;
    let unknown = note(&death).unwrap();
    assert_eq!((&unknown.title, &unknown.detail), (&redacted.title, &redacted.detail));
    assert!(unknown.extended.is_none());
    death.actor = Some(stranger.clone());
    death.actor.as_mut().unwrap().known |= 1 << me;
    let confirmed = note(&death).unwrap();
    assert_eq!(redacted.extended, Some(confirmed.detail));
    assert!(confirmed.extended.is_none() && confirmed.rival.is_some());
    // An affair between two other gangs is no business of ours.
    death.actor = None;
    death.victim = Some(stranger);
    assert!(note(&death).is_none());
}

#[test]
#[ignore = "requires local assets"]
fn one_incident_is_one_entry() {
    let (_, _, s) = scene();
    let (me, ours, stranger) = people(&s);
    let mut bystander = stranger.clone();
    bystander.gang = None;
    let mut book = Journal::default();
    let note = |book: &mut Journal, e: Incident| book.note(&s.world, me, 1, 0, &e);
    let us = Some(me as u8);
    let (shop, next) = ((10, 10), (12, 13));
    let fire = |tick, at| Incident { actor: Some(stranger.clone()), target_gang: us, ..event(tick, at, Kind::Attack(Cause::Fire)) };
    note(&mut book, fire(0, shop));
    let arson = book.entries[0].title.clone();
    assert!(arson.starts_with("Arson - ") && !arson.contains("Unknown"), "{arson}");
    note(&mut book, Incident { victim: Some(bystander.clone()), ..event(HOUR / 2, shop, Kind::Death(Cause::Fire)) });
    note(&mut book, Incident { victim: Some(ours.clone()), ..event(HOUR, (12, 9), Kind::Death(Cause::Fire)) });
    assert_eq!(book.entries.len(), 1);
    assert_eq!(book.entries[0].title, format!("{arson}, 1 lost, 1 dead"));
    assert_eq!(book.entries[0].level, Level::Urgent);
    // Somebody dead in the next street is not ours to report. The cheat may see it.
    let public = book.entries[0].detail.clone();
    note(&mut book, Incident { victim: Some(bystander.clone()), actor: Some(stranger.clone()), ..event(HOUR + 1, (13, 9), Kind::Death(Cause::Gunfire)) });
    assert_eq!((book.entries.len(), &book.entries[0].detail), (1, &public));
    assert!(book.entries[0].text(true).lines().count() > public.lines().count());
    // Another building has a line and a pin of its own, and its dead stay with it.
    note(&mut book, fire(HOUR + 2, next));
    note(&mut book, Incident { victim: Some(bystander.clone()), ..event(HOUR + 3, next, Kind::Death(Cause::Fire)) });
    assert_eq!((book.entries.len(), &book.entries[0].detail, &book.entries[1].places[..]), (2, &public, &[next][..]));
    assert!(book.entries[1].title.ends_with(", 1 dead"));
    book.entries.pop();
    book.scenes.pop();
    // They are still ours to report if the player has read about the attack by then.
    let mut late = Journal::default();
    note(&mut late, fire(0, shop));
    late.read = 1;
    let dead = |tick, at| Incident { victim: Some(bystander.clone()), ..event(tick, at, Kind::Death(Cause::Fire)) };
    note(&mut late, dead(HOUR, next));
    assert_eq!(late.entries.len(), 1);
    note(&mut late, dead(HOUR, shop));
    assert!(matches!(&late.entries[..], [_, e] if e.level == Level::Urgent && e.title.starts_with("Dead - ") && e.places == [shop]));
    // Too late, too far, or after the player has read the page.
    let arrest = |tick, at| Incident { victim: Some(ours.clone()), ..event(tick, at, Kind::Arrest) };
    note(&mut book, arrest(2 * HOUR + 1, shop));
    note(&mut book, arrest(2 * HOUR + 2, (30, 10)));
    assert_eq!(book.entries.len(), 3);
    note(&mut book, arrest(3 * HOUR, shop));
    assert_eq!(book.entries.len(), 3);
    assert_eq!(book.entries[1].title, "Arrested - 2 of our crew");
    book.read = 3;
    note(&mut book, arrest(3 * HOUR + 1, shop));
    assert_eq!(book.entries.len(), 4);
    // Our own work is for the record. Everybody in the building reports the same raid once.
    note(&mut book, Incident { actor: Some(ours.clone()), ..event(6 * HOUR, shop, Kind::Attack(Cause::Explosion)) });
    assert_eq!(book.entries[4].level, Level::Routine);
    assert!(book.entries[4].title.starts_with("Bombed - "));
    for k in 0..3 { note(&mut book, Incident { victim: Some(ours.clone()), target_gang: us, ..event(8 * HOUR + k, shop, Kind::Raid) }); }
    assert_eq!(book.entries.len(), 6);
    assert_eq!(book.entries[5].detail.lines().filter(|l| l.starts_with("Raid on")).count(), 1);
    // One death goes by name. More of them make a fight.
    note(&mut book, Incident { victim: Some(ours.clone()), ..event(10 * HOUR, shop, Kind::Death(Cause::Gunfire)) });
    assert!(book.entries[6].title.starts_with("Lost - "));
    note(&mut book, Incident { victim: Some(stranger), actor: Some(ours), ..event(11 * HOUR, shop, Kind::Death(Cause::Gunfire)) });
    assert_eq!((book.entries.len(), &book.entries[6].title[..]), (7, "Fight - 1 lost, 1 killed"));
}

#[test]
#[ignore = "requires local assets and single-threaded UI"]
fn read_and_locate_do_not_change_the_game_or_issue_an_order() {
    let (game, art, mut s) = scene();
    let mut ui = shell_tests::ui(&game, &art, &s, 1);
    let mut frame = Frame::new(800,600);
    let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
    let pos = (i32::from(p.x), i32::from(p.y));
    let entry = Entry::new(Level::Urgent, Category::Crew, "A warning").line("Check these addresses.").at([(-1, 9999), pos, (pos.0 + 1, pos.1)]);
    s.journal.as_mut().unwrap().append(1, [entry]);
    let state = |s: &Session| (canonical::hash(&save_out::file_bytes_copy(s).unwrap()), s.tick.clock.time,
        s.world.rng.seed, s.world.crt, crate::crt::main_of(&s.world), s.world.order_serial);
    let before = state(&s);
    let mut draw = |s: &Session, ui: &mut _| {
        Panel::draw(&mut frame, &art, s, ui);
        frame.px.clone()
    };
    draw(&s, &mut ui);
    assert!(!Panel::key(&mut s, &mut ui, platform::KEY_CTRL | 0x4e));
    assert!(Panel::key(&mut s, &mut ui, 0x4e));
    assert!(ui.notes.is_open());
    assert_eq!(s.journal.as_ref().unwrap().read, 1);
    let open = draw(&s, &mut ui);
    // The map steps through the addresses on it. One that is off the map is left out.
    assert!(Panel::key(&mut s, &mut ui, 0x0D));
    let first = draw(&s, &mut ui);
    assert!(Panel::key(&mut s, &mut ui, 0x27));
    let second = draw(&s, &mut ui);
    assert!(Panel::key(&mut s, &mut ui, 0x27));
    assert!(open != first && first != second && second == draw(&s, &mut ui));
    // The mouse picks a pin as well. The map stays open until a click beside it.
    assert!(ui.notes.pick_pin(0).is_some_and(|(x, y)| Panel::click(&mut s, &mut ui, x, y)));
    assert!(first == draw(&s, &mut ui));
    assert!(Panel::click(&mut s, &mut ui, 400, 100) && first == draw(&s, &mut ui));
    assert!(Panel::click(&mut s, &mut ui, 1, 1) && open == draw(&s, &mut ui));
    assert!(Panel::key(&mut s, &mut ui, 0x0D));
    assert!(Panel::key(&mut s, &mut ui, 0x1B));
    assert!(ui.notes.is_open());
    assert!(Panel::key(&mut s, &mut ui, 0x1B));
    assert!(!ui.notes.is_open());
    assert_eq!(state(&s), before);
    s.share(0, [0,1]).unwrap();
    assert!(s.journal.is_none());
    assert!(!Panel::key(&mut s, &mut ui, 0x4e));
}

#[test]
#[ignore = "requires local assets and single-threaded UI"]
fn a_text_box_keeps_its_letters_and_the_tab_stays() {
    let (game, art, mut s) = scene();
    let mut ui = shell_tests::ui(&game, &art, &s, 1);
    let mut frame = Frame::new(800, 600);
    let mut o = crate::organiser::Organiser::new();
    o.draw(&mut frame, &art, &s);
    // The crew's name at the top of the first lieutenant's card. A press elsewhere leaves it active.
    for at in [(150, 61), (200, 300)] { o.click(&mut s, at.0, at.1); }
    assert!(o.edit_focus());
    ui.organiser = Some(o);
    Panel::draw(&mut frame, &art, &s, &mut ui);
    assert!(!Panel::key(&mut s, &mut ui, 0x4E) && !ui.notes.is_open());
    assert!(Panel::hit(&s, &ui, 12, 580));
    assert!(Panel::click(&mut s, &mut ui, 12, 580) && ui.notes.is_open());
    // N closes the open book. The name is still being edited.
    assert!(Panel::key(&mut s, &mut ui, 0x4E) && !ui.notes.is_open());
    ui.organiser.as_mut().unwrap().wins_key(&mut s, 0x0D);
    assert!(Panel::key(&mut s, &mut ui, 0x4E) && ui.notes.is_open());
}

#[test]
#[ignore = "requires local assets"]
fn a_paper_discovery_is_private_and_expires_from_the_watch_only() {
    use formats::save::report::{Entry as Item, EntryData};
    let (_, _, mut s) = scene();
    let me = s.player();
    let hq = sim::week::gang_data(&s.world, me).pos_2d0.clone();
    let pos = (i32::from(hq.x), i32::from(hq.y));
    let (b,k) = sim::building_window::tile_index(&s.world, hq.x, hq.y).unwrap();
    let forget = |w: &mut World| {
        let formats::save::city::TileBody::Kind2 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body else { panic!() };
        building.bits_28 &= 0xf0 | (1 << me);
    };
    forget(&mut s.world);
    let article = Item { kind: 14, v0: 0, data: EntryData::Plain { d: hq.x as u16, e: hq.y as u16 } };
    s.world.game.report.entries = vec![article.clone(), article];
    s.open_organiser();
    let book = s.journal.as_mut().unwrap();
    assert!(!book.sources.is_empty() && book.entries.is_empty());
    for source in &book.sources {
        assert_eq!((source.pos, &source.time[..], &source.who[..]), (pos, "The weekly paper", "The papers"));
    }
    // The close of the week files it for the cheat, and the watch drops it once the gang forgets.
    let week = book.sources[0].week;
    book.close_week(&s.world, me, week);
    let filed: Vec<_> = book.entries.iter().filter(|e| e.text(true).contains("The papers")).collect();
    assert!(matches!(filed[..], [e] if e.hidden && !e.visible(false) && e.visible(true) && e.places.contains(&pos)));
    let prior = book.entries.clone();
    forget(&mut s.world);
    let book = s.journal.as_mut().unwrap();
    book.survey(&s.world, me);
    assert!(book.sources.is_empty());
    assert_eq!(book.entries, prior);
}

/// A save folder of its own, cleared away afterwards.
fn folder(run: impl FnOnce(&Path)) {
    let path = std::env::temp_dir().join(format!("incident-save-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&path).unwrap();
    run(&path);
    for name in ["Incident Books/replay.01.json", "replay.01"] { fs::remove_file(path.join(name)).unwrap(); }
    for dir in [path.join("Incident Books"), path] { fs::remove_dir(dir).unwrap(); }
}

#[test]
#[ignore = "requires local assets"]
fn history_is_bound_to_save_bytes_with_a_bounded_read_cursor() {
    let (_, _, mut s) = scene();
    let me = s.player();
    let home = sim::week::gang_data(&s.world, me).pos_2d0.clone();
    let pos = (i32::from(home.x), i32::from(home.y));
    let (bi, k) = sim::building_window::tile_index(&s.world, home.x, home.y).unwrap();
    let rival = intel::snapshot(&s.world, me).remove(0);
    let formats::save::city::TileBody::Kind2 { building, .. } = &mut s.world.game.city.blocks[bi].tiles[k].body else { panic!() };
    building.bits_28 |= 1 << rival.slot;
    let source = |boss| Discovery {
        slot: rival.slot, boss, pos, week: 1, time: "Opening".into(), who: "Scout".into(), how: "A visit".into(),
    };
    let old = s.journal.as_mut().unwrap();
    // The boss of the second one is gone, so a save leaves him out.
    old.sources = vec![source(rival.boss), source(None)];
    old.append(1, (0..storage::LIMIT).map(|_| Entry::new(Level::Routine, Category::Intel, "Note")));
    old.read = storage::LIMIT;
    old.append(1, [Entry::new(Level::Urgent, Category::Crew, "Late news").line("One\tTwo").line("Three").at([pos, (1, 2)])]);
    assert_eq!(old.entries.len(), old.read + 1);
    assert!(old.entries.len() <= storage::LIMIT);
    folder(|path| {
        let file = path.join("replay.01");
        let bytes = save_out::file_bytes_copy(&s).unwrap();
        fs::write(&file, &bytes).unwrap();
        s.save_book(&file, &bytes);
        assert!(fs::read(&file).unwrap() == bytes);
        let saved = s.journal.as_ref().unwrap();
        let mut copy = Journal::default();
        assert!(!copy.restore(&file, b"different game", &s.world, me));
        assert!(copy.entries.is_empty());
        assert!(copy.restore(&file, &bytes, &s.world, me));
        assert_eq!((&copy.entries, copy.read, &copy.sources), (&saved.entries, saved.read, &saved.sources));
        assert_eq!(copy.sources, [source(rival.boss)]);
        // A damaged book leaves the notes in memory alone.
        fs::write(path.join("Incident Books/replay.01.json"), b"{").unwrap();
        assert!(!copy.restore(&file, &bytes, &s.world, me));
        assert_eq!(copy.entries, saved.entries);
    });
}

#[test]
#[ignore = "requires local assets"]
fn the_first_edition_still_opens_and_its_leaks_stay_shut() {
    let (_, _, s) = scene();
    let me = s.player();
    let bytes = save_out::file_bytes_copy(&s).unwrap();
    let row = |category: &str, title: &str, detail: &str, pos: serde_json::Value| serde_json::json!({
        "week": 1, "time": null, "level": "Important", "category": category, "title": title, "detail": detail,
        "pos": pos, "extended": null, "hidden": false, "context": { "fact": "Stance", "gang": 2 },
    });
    let mut book = serde_json::json!({ "version": 1, "save": canonical::hash(&bytes), "read": 2, "pending": [], "entries": [
        row("Politics", "New mayor", "The votes are in.", serde_json::json!([3, 4])),
        row("Intel", "War", "Their stance towards us changed.", serde_json::Value::Null),
        row("Intel", "Front found", "They know the shop.", serde_json::json!([5, 6])),
    ]});
    folder(|path| {
        let file = path.join("replay.01");
        fs::write(&file, &bytes).unwrap();
        fs::create_dir(path.join("Incident Books")).unwrap();
        let open = |book: &serde_json::Value| {
            fs::write(path.join("Incident Books/replay.01.json"), serde_json::to_vec(book).unwrap()).unwrap();
            let mut copy = Journal::default();
            copy.restore(&file, &bytes, &s.world, me).then_some(copy)
        };
        let copy = open(&book).unwrap();
        assert_eq!(copy.read, 2);
        assert_eq!(copy.entries[0].category, Category::Business);
        assert_eq!(copy.entries.iter().map(|e| (&e.places[..], e.hidden)).collect::<Vec<_>>(),
            [(&[(3, 4)][..], false), (&[][..], false), (&[(5, 6)][..], true)]);
        // Only a tab and a new line may come in with the text.
        book["entries"][0]["detail"] = "The votes\u{1b} are in.".into();
        assert!(open(&book).is_none());
        book["entries"][0]["detail"] = "The votes\tare\nin.".into();
        assert!(open(&book).is_some());
        book["version"] = 3.into();
        assert!(open(&book).is_none());
    });
}
