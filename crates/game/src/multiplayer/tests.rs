// SPDX-License-Identifier: GPL-3.0-or-later
use super::commands::*;
use super::*;

fn tick(k: usize) -> [bool; sim::informer::SLOTS] {
    let mut t = [false; sim::informer::SLOTS];
    t[k] = true;
    t
}
use sim::resources;

#[test]
fn fingerprints_ignore_view_and_name_drift_by_section() {
    let Ok(dir) = formats::GameDir::locate(&[]) else {
        return;
    };
    let Some(mut s) = crate::testdata::session(&dir, "Scene1.dat") else {
        return;
    };
    s.share(1, [0, 1]).unwrap();
    let a = s.fingerprint(1u32);
    s.local.as_mut().unwrap().viewer = 0;
    assert_eq!(a, s.fingerprint(1u32));
    s.world.rng.next();
    assert_eq!(canonical::differences(&a, &s.fingerprint(1u32)), ["random"]);
}

pub(crate) fn pair(label: &str) -> (Driver, Driver) {
    let dir = crate::pack_table_tests::generated_pack(label).expect("Python generator");
    let g = formats::GameDir::new(&dir)
        .with_pack(&dir, false)
        .with_independent(vec![]);
    let new = |seat| {
        Driver::new(
            Session::shared_city(&g).unwrap(),
            seat,
            Roster::default(),
            [0; 32],
        )
        .unwrap()
    };
    let pair = (new(0), new(1));
    std::fs::remove_dir_all(dir).unwrap();
    pair
}

fn open(a: &mut Driver, b: &mut Driver) {
    let (da, db) = (a.digest(), b.digest());
    a.compare(b.prefix(), &db).unwrap();
    b.compare(a.prefix(), &da).unwrap();
}

#[test]
fn transfer_is_rechecked_against_committed_stock() {
    let (mut a, mut b) = pair("lan-stock");
    open(&mut a, &mut b);
    let holder = overlays::lieutenants(&a.s.world, 1)[0];
    for d in [&mut a, &mut b] {
        let boss = d.s.world.gangs[1].boss;
        // Arrange exactly one spare weapon without assuming any fixture count.
        if let sim::world::ObjData::Gang(g) = &mut d.s.world.obj_mut(boss).data {
            g.stock_weapon10 = 1;
        }
        let give = Org::Weapon { holder: holder.0, row: 0, op: Res::Give };
        let first = d.command(1, vec![give]);
        let second = Command { seq: first.seq + 1, ..first.clone() };
        assert!(d.apply(1, &first).unwrap()[0].is_ok());
        assert!(d.apply(1, &second).unwrap()[0].is_err());
        assert_eq!(resources::stock(&d.s.world, boss, 0), 0);
        assert_eq!(d.prefix(), 2);
    }
    assert_eq!(a.digest(), b.digest());
}

/// Two drivers fed the same organiser commands and windows in host order stay equal through several weeks,
/// including conflicting and refused edits from both seats, live street orders, speed and a pause.
#[test]
fn two_seats_and_ordered_replay_over_weeks() {
    let (mut a, mut b) = pair("lan-driver");
    open(&mut a, &mut b);
    let lt = |d: &Driver, g| overlays::lieutenants(&d.s.world, g)[0];
    // Another gang's lieutenant: refused, but the request number is used.
    let x = a.command(0, vec![Org::Wage { who: lt(&a, 1).0, wage: 5 }]);
    assert!(a.apply(0, &x).unwrap()[0].is_err());
    assert!(a.apply(1, &x).is_err(), "seat 1 cannot send seat 0's envelope");
    let y = a.command(1, vec![Org::Wage { who: lt(&a, 1).0, wage: 72 }]);
    let z = a.command(0, vec![Org::Wage { who: lt(&a, 0).0, wage: 71 }, Org::Offer { target: 1, stance: 1 }]);
    for c in [&y, &z] {
        assert!(a.apply(c.seat, c).unwrap().iter().all(Result::is_ok));
    }
    assert!(a.apply(0, &z).is_err(), "a repeated number is a protocol error");
    let gang = a.s.world.gangs[0].boss;
    let target = sim::order_issue::candidates(&a.s.world, gang, 12, 1)[0];
    let card = sim::order_issue::card_in(a.s.world.rule_size(), 12, Some(target), 0, 0, 1, 0);
    let give = a.command(0, vec![Org::Issue { lt: lt(&a, 0).0, card: Card::of(&card) }]);
    assert!(a.apply(0, &give).unwrap()[0].is_ok());
    let plan = sim::order_issue::plan_lines(&a.s.world, lt(&a, 0)).iter().rev().find(|p| p.kind == 12).unwrap().id;
    let cancel = a.command(0, vec![Org::Cancel { lt: lt(&a, 0).0, plan, bomb: None }]);
    assert!(a.apply(0, &cancel).unwrap()[0].is_ok());
    // A second cancellation drafted against the same plan loses, without taking a serial.
    let stale = a.command(0, vec![Org::Cancel { lt: lt(&a, 0).0, plan, bomb: None }]);
    let serial = a.s.world.order_serial;
    assert!(a.apply(0, &stale).unwrap()[0].is_err());
    assert_eq!(serial, a.s.world.order_serial);
    // Both seats buy from the same informer: the second finds none left.
    for d in [&mut a] {
        for seat in [1u8, 0] {
            let g = usize::from(seat);
            sim::week::gang_data_mut(&mut d.s.world, g).cash = 1_000_000;
        }
    }
    sim::week::gang_data_mut(&mut b.s.world, 0).cash = 1_000_000;
    sim::week::gang_data_mut(&mut b.s.world, 1).cash = 1_000_000;
    let informers = sim::informer::available(&a.s.world).len();
    let i1 = a.command(1, vec![Org::Informer { index: 0, ticks: tick(0) }]);
    let i0 = a.command(0, vec![Org::Informer { index: 0, ticks: tick(1) }]);
    let r1 = a.apply(1, &i1).unwrap()[0].is_ok();
    let r0 = a.apply(0, &i0).unwrap()[0].is_ok();
    if informers > 0 {
        assert!(r1 && !r0, "one informer sale per week");
    }
    let log = a.log.clone();
    for cmd in &log {
        b.apply(cmd.seat, cmd).unwrap();
    }
    assert_eq!(a.digest(), b.digest());
    for week in 0..3u32 {
        if week > 0 {
            for d in [&mut a, &mut b] {
                d.next_week(0, d.last(0)).unwrap();
                d.next_week(1, d.last(1)).unwrap();
            }
            open(&mut a, &mut b);
        }
        for d in [&mut a, &mut b] {
            assert!(d.ready(0, d.last(0) + 1).is_err());
            d.ready(0, d.last(0)).unwrap();
            d.ready(1, d.last(1)).unwrap();
        }
        assert!(a.compare(a.prefix() + 1, &b.digest()).is_err());
        open(&mut a, &mut b);
        assert_eq!(a.phase, Phase::Running);
        // Live windows: the host builds each batch; both apply it before its ticks.
        let mut n = 0u32;
        while a.phase == Phase::Running {
            let mut orders = vec![];
            if n == 0 {
                orders.push(a.order(1, a.last_live(1) + 1, Live::Speed(10)));
            }
            if n == 2 {
                let g = a.roster.gangs[0];
                let w = &a.s.world;
                let sel: Vec<u32> = (0..w.objects.len() as u32)
                    .map(sim::world::ObjId)
                    .filter(|&id| !w.is_removed(id) && crate::street_orders::is_own_hood(w, id, g))
                    .filter(|&id| matches!(crate::street_orders::kind(w, id), 0x1C | 0x1D | 0x1F))
                    .take(2)
                    .map(|i| i.0)
                    .collect();
                if let Some(&f) = sel.first() {
                    let p = w.obj(sim::world::ObjId(f)).data.entity().unwrap().pos.clone();
                    orders.push(a.order(0, a.last_live(0) + 1, Live::Street { mode: 3, sel, target: None, place: Some(([p.x, p.y], [0x30, 0x30])) }));
                }
            }
            if n == 4 {
                orders.push(a.order(1, a.last_live(1) + 1, Live::Pause(true)));
            }
            if n == 6 {
                orders.push(a.order(1, a.last_live(1) + 1, Live::Pause(false)));
            }
            assert!(a.can_grant(a.done, AHEAD));
            let batch = a.batch(orders);
            assert_eq!(batch.ticks == 0, n == 4 || n == 5);
            if n == 5 {
                // Nothing to deliver while paused: the host would not grant; the test grants an empty window.
                assert!(a.paused.iter().any(|&p| p));
            }
            for d in [&mut a, &mut b] {
                d.grant(batch.clone()).unwrap();
                d.advance(u64::MAX, |_| Ok(true)).unwrap();
            }
            n += 1;
            if n % 25 == 0 {
                assert_eq!(a.digest(), b.digest(), "window {n}");
            }
        }
        assert_eq!(a.s.tick.clock.speed, 10);
        assert_eq!(b.phase, Phase::End);
        open(&mut a, &mut b);
        assert!(matches!(a.phase, Phase::Results | Phase::Over));
    }
    assert_eq!(a.weeks, 3);
    assert_eq!(a.digest(), b.digest());
}

/// Rough cost of the multiplayer view's copy and of one comparison (not a pass condition).
#[test]
#[ignore = "timing report"]
fn view_copy_cost() {
    let Ok(dir) = formats::GameDir::locate(&[]) else { return };
    let Some(s) = crate::testdata::session(&dir, "Scene1.dat") else { return };
    let t = std::time::Instant::now();
    for _ in 0..20 {
        std::hint::black_box((s.world.clone(), s.tick.clone()));
    }
    eprintln!("copy {:?}", t.elapsed() / 20);
    macro_rules! part {
        ($($f:ident),*) => {$(
            let t = std::time::Instant::now();
            for _ in 0..20 {
                std::hint::black_box(s.world.$f.clone());
            }
            eprintln!("  {} {:?}", stringify!($f), t.elapsed() / 20);
        )*};
    }
    part!(surveys, layout, objects, lists, gangs, game, names_used, game_links, tile_links, tables, assets, removed, tile_people, drive_kit, person_pool, live, map_cache, tile_marks, map_markers, message_log, week_news, block_trouble, wide_bits, hold_city);
    let t = std::time::Instant::now();
    for _ in 0..20 {
        std::hint::black_box(s.tick.clone());
    }
    eprintln!("  tick {:?}", t.elapsed() / 20);
    let t = std::time::Instant::now();
    for _ in 0..5 {
        std::hint::black_box(s.fingerprint(0u32));
    }
    eprintln!("digest {:?}", t.elapsed() / 5);
}

/// A street order on a capturing view becomes one live command and leaves the view's world as it was; applied to
/// the committed session it gives the same orders as the single-player street view on a copy.
#[test]
fn a_street_order_on_the_view_is_a_live_command() {
    let (mut a, mut b) = pair("lan-view");
    open(&mut a, &mut b);
    let Some(Live::Street { mode, sel, target, place }) = super::headless::street(&a, 0) else {
        panic!("no own hood in the fixture city");
    };
    let g = usize::from(a.roster.gangs[0]);
    let people: Vec<sim::world::ObjId> = sel.iter().map(|&i| sim::world::ObjId(i)).collect();
    let pos = place.map(|(xy, sub)| formats::save::objects::Pos { x: xy[0], y: xy[1], f_4: sub[0], f_5: sub[1] });
    let m = crate::street_orders::Mode::from_index(mode).unwrap();
    let mut view = game::present(&a.s);
    let before = view.fingerprint(0u32);
    crate::street_orders::set_net_order(Some(street_hook));
    let (given, got) = capture(|| {
        let mut list = people.clone();
        crate::street_orders::give(&mut view.world, &mut view.tick, &mut list, m, target.map(sim::world::ObjId), pos.clone())
    });
    crate::street_orders::set_net_order(None);
    assert_eq!(given.leaders, people, "the view reports the order as sent");
    assert_eq!(got, vec![Live::Street { mode, sel: sel.clone(), target, place }]);
    assert_eq!(canonical::differences(&before, &view.fingerprint(0u32)), Vec::<&str>::new(), "the view gave nothing");
    // the command on the committed session, and the single-player street view's give on a copy
    let mut shared = a.s.clone();
    shared.on_shared_main(|s| apply_live(s, g, &got[0])).unwrap();
    let mut single = a.s.clone();
    single.on_shared_main(|s| {
        let was = s.world.values.g_505;
        s.world.values.g_505 = g as u8;
        crate::street_orders::mark(&mut s.world, &people);
        let mut list = people.clone();
        crate::street_orders::give(&mut s.world, &mut s.tick, &mut list, m, target.map(sim::world::ObjId), pos);
        s.world.values.g_505 = was;
    });
    assert_eq!(shared.fingerprint(0u32), single.fingerprint(0u32));
    assert_ne!(shared.fingerprint(0u32), a.s.fingerprint(0u32), "the order changed the game");
}

/// Organiser actions on a capturing view are recorded as commands; outside a capture nothing is recorded.
#[test]
fn organiser_changes_are_recorded_only_while_capturing() {
    let ((), got) = capture(|| {
        crate::organiser::net(Org::Offer { target: 1, stance: 2 });
        uncaptured(|| crate::organiser::net(Org::HireAll));
    });
    assert_eq!(got, vec![Live::Org(Org::Offer { target: 1, stance: 2 })]);
    crate::organiser::net(Org::HireAll);
    assert!(!capturing());
}

/// Last week's report entry of an order of `kind` on `target` that may be given again (result 4, flag bit 0),
/// appended to the report; returns its index. The same on every driver it is made on.
pub(crate) fn retry_entry(d: &mut Driver, kind: u8, target: sim::world::ObjId) -> usize {
    use formats::save::names_used::PairBitmap;
    use formats::save::report::{Entry, EntryData, Rec6, ReportObject};
    let empty = || PairBitmap { firsts: 0, lasts: 0, bytes: vec![] };
    let object = ReportObject {
        flags: sim::tick::people::order_flags_to_saved(1),
        w_0: 0,
        w_2: 0,
        global_79d59c: 0,
        w_4: 0,
        b_c: kind,
        b_d: 1,
        v_1c: 0,
        b_20: 0,
        b_45: 0,
        b_44: 0,
        b_e: 0,
        bitmaps: [empty(), empty()],
        rec_10: Rec6::default(),
        rec_46: Rec6::default(),
    };
    let w = &mut d.s.world;
    let k = w.game.report.entries.len();
    w.game.report.entries.push(Entry { kind: 0, v0: 0, data: EntryData::WithList { object, v4: 4, items: vec![], d: 0, e: 0 } });
    w.game_links.push(sim::world::Link { field: "report.object", at: [k as u32, 0, 0], target: sim::world::Ref::To(target) });
    k
}

/// Gives gang `g` an accountant (`T1A`) or lawyer (`T1B`) by a Hire command, offering the city's first free one
/// first (the fixture's gangs start without candidates). The driver must be planning.
pub(crate) fn hire_staff(d: &mut Driver, g: usize, class: sim::world::Class) -> sim::world::ObjId {
    let boss = d.s.world.gangs[g].boss;
    let w = &d.s.world;
    let who = (0..w.objects.len() as u32)
        .map(sim::world::ObjId)
        .find(|&p| !w.is_removed(p) && w.obj(p).class == class && w.obj(p).owner.is_none())
        .expect("a free candidate in the city");
    let o = d.s.world.obj_mut(boss);
    match o.children.iter_mut().find(|l| l.field == "any") {
        Some(l) => l.ids.push(who),
        None => o.children.push(sim::world::ChildList { field: "any", ids: vec![who] }),
    }
    let seat = d.roster.gangs.iter().position(|&x| usize::from(x) == g).unwrap() as u8;
    let r = d.command(seat, vec![Org::Hire { who: who.0, to: HireTo::Pool }]);
    assert!(d.apply(seat, &r).unwrap()[0].is_ok());
    who
}

fn lawyer_jobs(d: &Driver, law: sim::world::ObjId) -> Vec<sim::order_issue::LawyerJob> {
    sim::order_issue::lawyer_jobs(&d.s.world, law)
}

/// Retry Order for the accountant and the lawyer, the lawyer card's repeat box (the add, then Yes) and Go straight
/// are host commands: the client applying the host's log and a socket-free replay of it (what a rebuilt game after
/// a desync or a rejoin runs) end equal to the host. Go straight ends only that seat's game: the rest of its
/// request is refused, the week still runs, and the computer has the gang from the next week.
#[test]
fn staff_retry_and_go_straight_are_host_commands() {
    let (mut a, mut b) = pair("lan-staff");
    open(&mut a, &mut b);
    let (mut c, _) = pair("lan-staff-replay");
    let g = usize::from(a.roster.gangs[0]);
    let boss = a.s.world.gangs[g].boss;
    let lt = overlays::lieutenants(&a.s.world, g)[0];
    let mut entries = vec![];
    for d in [&mut a, &mut b, &mut c] {
        // Go straight needs a net worth of 250,000 (`lawyer_can_go_straight`)
        sim::week::gang_data_mut(&mut d.s.world, g).cash = 1_000_000;
        entries = vec![retry_entry(d, 0x24, lt), retry_entry(d, 0x24, lt), retry_entry(d, 0x29, lt)];
    }
    // an accountant and a lawyer, hired by command when the gang has none (the fixture's gangs start without
    // candidates: the test offers the city's first free ones to every game alike)
    let staff = |a: &mut Driver, b: &mut Driver, c: &mut Driver, list: &str, class: sim::world::Class| {
        if let Some(&p) = a.s.world.obj(boss).child_list(list).first() {
            return p;
        }
        let w = &a.s.world;
        let who = (0..w.objects.len() as u32)
            .map(sim::world::ObjId)
            .find(|&p| !w.is_removed(p) && w.obj(p).class == class && w.obj(p).owner.is_none())
            .expect("a free candidate in the city");
        for d in [&mut *a, &mut *b, &mut *c] {
            let o = d.s.world.obj_mut(boss);
            match o.children.iter_mut().find(|l| l.field == "any") {
                Some(l) => l.ids.push(who),
                None => o.children.push(sim::world::ChildList { field: "any", ids: vec![who] }),
            }
        }
        let r = a.command(0, vec![Org::Hire { who: who.0, to: HireTo::Pool }]);
        assert!(a.apply(0, &r).unwrap()[0].is_ok());
        who
    };
    let acc = staff(&mut a, &mut b, &mut c, "t1a", sim::world::Class::T1A);
    let law = staff(&mut a, &mut b, &mut c, "t1b", sim::world::Class::T1B);
    let ok = |d: &Driver, k: usize| crate::organiser::reports::retry_ok(&d.s.world, k, Some(lt));
    let queue = |d: &Driver| sim::order_issue::accountant_queue(&d.s.world, acc).len();
    let q = queue(&a);
    // the Audit again: queued, the entry done
    let r = a.command(0, vec![Org::RetryStaff { entry: entries[0] as u16, law: false }]);
    assert!(a.apply(0, &r).unwrap()[0].is_ok());
    assert_eq!((queue(&a), ok(&a, entries[0])), (q + 1, false));
    assert!(a.apply(0, &a.command(0, vec![Org::RetryStaff { entry: entries[0] as u16, law: false }])).unwrap()[0].is_err(), "done: nothing to retry");
    // an equal Audit: queued all the same, not done until the box's Yes
    let r = a.command(0, vec![Org::RetryStaff { entry: entries[1] as u16, law: false }]);
    assert!(a.apply(0, &r).unwrap()[0].is_ok());
    assert_eq!((queue(&a), ok(&a, entries[1])), (q + 2, true));
    let r = a.command(0, vec![Org::StaffYes { staff: acc.0, law: false, handle: 0, entry: Some(entries[1] as u16) }]);
    assert!(a.apply(0, &r).unwrap()[0].is_ok());
    assert!(!ok(&a, entries[1]));
    // a lawyer order again (the lawyer's check may refuse it: then the job is taken back)
    let jobs = lawyer_jobs(&a, law).len();
    let r = a.command(0, vec![Org::RetryStaff { entry: entries[2] as u16, law: true }]);
    let given = a.apply(0, &r).unwrap()[0].is_ok();
    assert_eq!(lawyer_jobs(&a, law).len(), jobs + usize::from(given));
    assert_eq!(ok(&a, entries[2]), !given);
    // the lawyer card twice: the second is an equal job, added without the check; Yes checks
    let card = |add: bool| {
        let (class, price, tiles, flags, target) = (0x1E, 0, None, 0, None);
        if add {
            Org::LawyerAdd { law: law.0, class, price, tiles, flags, target }
        } else {
            Org::Lawyer { law: law.0, class, price, tiles, flags, target }
        }
    };
    let jobs = lawyer_jobs(&a, law).len();
    let first = a.apply(0, &a.command(0, vec![card(false)])).unwrap()[0].is_ok();
    assert!(a.apply(0, &a.command(0, vec![card(true)])).unwrap()[0].is_ok());
    let handle = lawyer_jobs(&a, law).last().unwrap().handle;
    assert_eq!(lawyer_jobs(&a, law).len(), jobs + usize::from(first) + 1);
    let yes = a.apply(0, &a.command(0, vec![Org::StaffYes { staff: law.0, law: true, handle, entry: None }])).unwrap()[0].is_ok();
    assert_eq!(lawyer_jobs(&a, law).iter().any(|j| j.handle == handle), yes);
    let stale = a.command(0, vec![Org::StaffYes { staff: law.0, law: true, handle: handle.wrapping_add(1000), entry: None }]);
    assert!(a.apply(0, &stale).unwrap()[0].is_err(), "no such job");
    // another gang's lawyer: refused
    let other = a.s.world.obj(a.s.world.gangs[usize::from(a.roster.gangs[1])].boss).child_list("t1b").first().copied();
    if let Some(o) = other {
        let x = a.command(0, vec![Org::StaffYes { staff: o.0, law: true, handle: 0, entry: None }]);
        assert!(a.apply(0, &x).unwrap()[0].is_err());
    }
    // Go straight (the jobs above taken off first with Edit Order, so the lawyer has the time), with one more
    // change in the same request
    while !lawyer_jobs(&a, law).is_empty() {
        let r = a.command(0, vec![Org::LawyerEdit { law: law.0, job: 0 }]);
        assert!(a.apply(0, &r).unwrap()[0].is_ok());
    }
    let can = {
        let mut w = a.s.world.clone();
        sim::gang_week_update::lawyer_can_go_straight(&mut w, g, law)
    };
    let straight = Org::Lawyer { law: law.0, class: 0x1B, price: 0, tiles: None, flags: 0, target: None };
    let r = a.command(0, vec![straight, Org::Offer { target: 1, stance: 2 }]);
    let res = a.apply(0, &r).unwrap();
    assert!(res[0].is_ok(), "Go straight refused: {:?} (go-straight check {can})", res[0]);
    assert_eq!(res[1], Err("Your gang has gone straight"));
    assert_eq!(a.seats[0], Seat::Lost(4));
    assert!(!a.playing(0) && a.playing(1));
    assert!(a.apply(0, &a.command(0, vec![Org::HireAll])).is_err(), "an out seat sends no more changes");
    // the client applies the host's log; a rebuilt game replays it
    for cmd in a.log.clone() {
        b.apply(cmd.seat, &cmd).unwrap();
    }
    assert_eq!(a.digest(), b.digest());
    c.replay(&a.tail(0, 0).unwrap()).unwrap();
    assert_eq!(canonical::differences(&a.digest(), &c.digest()), Vec::<&str>::new());
    // the week runs; the seat stays out and the computer has the gang from the next week
    for d in [&mut a, &mut b] {
        d.ready(0, d.last(0)).unwrap();
        d.ready(1, d.last(1)).unwrap();
    }
    open(&mut a, &mut b);
    while a.phase == Phase::Running {
        let batch = a.batch(vec![a.order(1, a.last_live(1) + 1, Live::Speed(10))].into_iter().filter(|_| a.granted == 0).collect());
        for d in [&mut a, &mut b] {
            d.grant(batch.clone()).unwrap();
            d.advance(u64::MAX, |_| Ok(true)).unwrap();
        }
    }
    open(&mut a, &mut b);
    assert_eq!((a.phase, a.seats[0], a.seats[1]), (Phase::Results, Seat::Lost(4), Seat::Playing));
    for d in [&mut a, &mut b] {
        d.next_week(1, d.last(1)).unwrap();
    }
    assert_eq!(a.phase, Phase::Opening);
    assert_eq!(a.s.world.values.per_player[g], 1, "the computer plays the gang");
    assert_eq!(a.digest(), b.digest());
}
