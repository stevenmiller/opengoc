// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks the built city, after the normal strict table readers and before play.
use crate::session::Session;
use sim::behaviour::action;
use sim::map::{flag2c, Map};
use sim::tick::people::{head_goal, Person};
use sim::world::{ObjData, ObjId};
use std::collections::{HashMap, HashSet};

fn roads(map: &Map) {
    // A tram intersection has a separate street class. It still joins roads.
    let road = |x, y| {
        map.tile(x, y)
            .is_some_and(|t| t.kind == 0 && (t.flags28 & 2 != 0 || t.street_kind == 0x27))
    };
    let mut stops = vec![];
    for y in 0..map.tiles_h() {
        for x in 0..map.tiles_w() {
            let t = map.tile(x, y).unwrap();
            if t.kind != 0 {
                if t.is_building() {
                    assert!(
                        usize::from(t.building_type) < map.doors.len(),
                        "building at {x},{y}"
                    );
                }
                continue;
            }
            let k = t.street_kind;
            assert!(usize::from(k) * 4 + 3 < map.quarters.len());
            let class = sim::new_city::world_map::street_class(k);
            assert_eq!(t.flags28 & 2, class & 2, "road class at {x},{y}");
            if matches!(k, 4..=7 | 12..=15 | 0x27) {
                assert!(t.junction_index().is_some(), "crossing at {x},{y}");
            }
            if let Some((sx, sy)) = sim::path::kerb_lane(k) {
                assert!(sim::path::on_network(map, x as i16, y as i16));
                assert!(
                    !map.quarter(k, (sx / 48).into(), (sy / 48).into()),
                    "parking on pavement at {x},{y}"
                );
                if t.flags2c & flag2c::JUNCTION == 0 {
                    stops.push((x, y));
                }
            }
        }
    }
    // Physical connectivity, independent of route selection and RNG.
    let mut stack = vec![stops[0]];
    let mut seen = HashSet::new();
    while let Some((x, y)) = stack.pop() {
        if road(x, y) && seen.insert((x, y)) {
            stack.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
    for p in stops {
        assert!(seen.contains(&p), "isolated kerb {p:?}");
    }
}

pub(super) fn validate(s: &Session) {
    let w = &s.world;
    let map = w.place_map_shared();
    assert_eq!(map.blocks.len(), (map.blocks_w * map.blocks_h) as usize);
    assert_eq!(map.tiles.len(), map.blocks.len() * 25);
    roads(&map);
    for j in map.tiles.iter().filter_map(|t| t.junction_index()) {
        assert!(w.game.city.slots[usize::from(j)].is_some(), "junction {j}");
    }
    crate::independent_city::check_tracks(w, &map).unwrap();
    for o in w.objects.iter() {
        let ObjData::Tram(tram) = &o.data else {
            continue;
        };
        let v = &tram.base;
        let p = &v.base.pos;
        let wp = &v.waypoints[0].head;
        let (dx, dy) = (wp.f_0a as i8, wp.f_0b as i8);
        assert_eq!(dx.abs() + dy.abs(), 1);
        let (along, end, lane, n) = if dx != 0 {
            (p.x, wp.pos.x, p.f_5, map.tiles_w())
        } else {
            (p.y, wp.pos.y, p.f_4, map.tiles_h())
        };
        assert!((0..n).contains(&i32::from(along)));
        assert_eq!(i32::from(end), if dx + dy > 0 { n } else { -1 });
        assert_eq!(lane, if dx > 0 || dy < 0 { 72 } else { 24 });
    }
    assert_eq!(s.tick.maneuvers.0.len(), 14);
    assert!(s.tick.maneuvers.0.iter().all(|script| !script.is_empty()));
    assert_eq!(
        w.tables.crimes.len(),
        formats::tables::crime::CrimeType::COUNT
    );
    assert!(
        w.tables.pack_families.is_empty()
            || w.tables
                .crimes
                .iter()
                .all(|c| c.order_time > 0 && c.manpower <= c.max_manpower)
    );
}

// Run only this test in a separate process. The fix registry and name pools
// initialise once. Set CITY_AUDIT_CASES to semicolon-separated seeds or save
// paths, CITY_AUDIT_WEEKS to the duration and CITY_AUDIT_PACK for a pack run.
// Or set CITY_AUDIT_STARTS to the same pack directory in both processes
// to run every listed start with matching seed and launch settings.
#[test]
#[ignore]
fn soak() {
    let env = |key| std::env::var(key).ok();
    let g = match env("CITY_AUDIT_PACK") {
        Some(pack) => formats::GameDir::without_executable(std::path::PathBuf::new())
            .with_pack(pack, true)
            .with_independent(vec![]),
        None => formats::GameDir::locate(&[]).unwrap(),
    };
    if g.is_independent() {
        g.check_independent().unwrap();
    }
    crate::fixes::init(&[], crate::edition::Edition::Legacy);
    crate::fixes::init_rules(&[], None);
    crate::names::init(&g);
    let anims = match g.simulation_actor_description().unwrap() {
        Some(desc) => desc.anims,
        None => formats::actor_desc::PeopleAnim::from_install(
            &formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap())
                .unwrap()
                .anims,
        ),
    };
    // This headless test assumes our posed people layout for the generated
    // pack. Measure picture reuse, not the motion of individual pixels.
    let loops: Vec<Vec<IdleLoops>> = anims
        .iter()
        .map(|a| {
            a.dirs
                .iter()
                .map(|frames| IdleLoops::measure(frames, g.is_independent()))
                .collect()
        })
        .collect();
    let weeks = env("CITY_AUDIT_WEEKS")
        .unwrap_or("6".into())
        .parse::<usize>()
        .unwrap();
    // Use only the recipe (seed and launch options) from each pack start
    // for the install comparison. Build the city from its own data.
    if let Some(pack) = env("CITY_AUDIT_STARTS") {
        let source = formats::GameDir::without_executable(std::path::PathBuf::new())
            .with_pack(pack, true)
            .with_independent(vec![]);
        for entry in formats::tables::Tables::load(&source).unwrap().scenarios {
            println!("start {}", entry.title);
            let city = crate::direct_start(&source, &["--new".into(), entry.title], None).unwrap();
            let seed = city.world.game.city.g_86d4;
            let setup = crate::setup::Setup::from_g25a8(&city.launch.g25a8);
            let s = Session::new_city(&g, &setup, &Default::default(), seed).unwrap();
            if g.is_independent() {
                crate::independent_city::screen(&s.world).unwrap();
            }
            validate(&s);
            run_weeks(s, weeks, &loops);
        }
        return;
    }
    for case in env("CITY_AUDIT_CASES")
        .unwrap_or("3;7;3035".into())
        .split(';')
    {
        let s = if let Ok(seed) = case.parse::<u32>() {
            let size = if cfg!(feature = "fan-edition")
                && !g.is_independent()
                && env("CITY_AUDIT_HUGE").is_some()
            {
                sim::map_size::MapSize::HUGE
            } else {
                sim::map_size::MapSize::ORIGINAL
            };
            let s = Session::new_city_sized(
                &g,
                &Default::default(),
                &Default::default(),
                seed,
                &[],
                size,
            )
            .unwrap();
            validate(&s);
            s
        } else {
            Session::load(&g, case).unwrap()
        };
        run_weeks(s, weeks, &loops);
    }
}

fn run_weeks(mut s: Session, weeks: usize, loops: &[Vec<IdleLoops>]) {
    if let Ok(view) = std::env::var("CITY_AUDIT_VIEW") {
        let (x, y) = view.split_once(',').unwrap();
        s.tick.lod.view = Some((x.parse().unwrap(), y.parse().unwrap()));
    }
    let w = &s.world;
    let loads: Vec<_> = w
        .obj(w.gangs[s.player()].boss)
        .child_list("t1f_a")
        .iter()
        .filter_map(|&id| match &w.obj(id).data {
            ObjData::T1F(p) => Some((p.plans_a.len(), p.f_174)),
            _ => None,
        })
        .collect();
    println!("seed {} workload {loads:?}", w.game.city.g_86d4);
    for week in 0..weeks {
        if s.game_over.is_some() {
            break;
        }
        if s.tick.clock.time == s.tick.clock.week_start {
            s.hit_the_streets();
        }
        let mut totals = Counts::default();
        let mut last = HashMap::new();
        let mut ids = vec![];
        let mut end = false;
        let limit = std::env::var("CITY_AUDIT_TICKS")
            .ok()
            .map(|n| n.parse::<usize>().unwrap());
        for tick in 0..limit.unwrap_or(25000) {
            if tick % 120 == 0 {
                ids = s
                    .world
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.data.vehicle().is_some() || o.data.civilian().is_some())
                    .map(|(i, _)| ObjId(i as u32))
                    .collect();
            }
            if tick % 30 == 0 || limit.is_some() {
                totals.sample(&s, &ids, &mut last, tick, loops);
            }
            if s.tick() {
                end = true;
                s.close_week_box();
                break;
            }
        }
        assert!(end || limit.is_some(), "week clock stopped");
        for id in &ids {
            if let Some(at) = last.get(id).filter(|at| at.reported) {
                println!("last seen {id:?} {:?}", at.history.recent.last().unwrap());
            }
        }
        println!("week {week} {totals:?}");
        if let Some(over) = s.game_over {
            println!(
                "game over week {week} code {} ({}) cash {}",
                over.code,
                ending_reason(over.code),
                s.cash()
            );
        }
    }
}

// Use the checks in sim::game_end, including the cases where no movie
// name is available in the independent pack.
fn ending_reason(code: u8) -> &'static str {
    match code {
        1 => "early exit",
        2 => "no remaining rivals",
        3 => "won election",
        4 => "went straight",
        5 => "reached net worth target",
        6 => "reached block target",
        7 => "won on score",
        8 => "player gang eliminated",
        9 => "out of cash",
        10 => "boss imprisoned",
        11 => "boss sentenced to death",
        12 => "lost election",
        13 => "rival reached net worth target",
        14 => "rival reached block target",
        15 => "lost on score",
        sim::hold_city::ENDING_WIN => "held city",
        sim::hold_city::ENDING_LOSS => "rival held city",
        _ => "unknown ending",
    }
}

#[test]
fn reports_elimination_separately_from_running_out_of_cash() {
    assert_eq!(ending_reason(8), "player gang eliminated");
    assert_eq!(ending_reason(9), "out of cash");
    assert_eq!(ending_reason(255), "unknown ending");
}

struct IdleLoops {
    glance: bool,
    long_look: bool,
    smoke: bool,
}

impl IdleLoops {
    fn measure(frames: &[formats::actor_desc::PeopleFrame], posed: bool) -> Self {
        let sequence = |action, duration| {
            let layers: Vec<_> = (0..duration)
                .map(|f| {
                    let i = if posed {
                        crate::street_draw::standing_picture(action, f, duration)
                    } else {
                        f
                    };
                    &frames[i].layers
                })
                .collect();
            repeats(&layers)
        };
        let n = frames.len();
        let long = if posed && n >= 4 {
            crate::street_draw::IDLE_SWEEP
        } else {
            n
        };
        Self {
            glance: sequence(action::LOOK, n),
            long_look: sequence(action::LOOK, long),
            smoke: sequence(action::SMOKE, n),
        }
    }
}

// A short moving picture sequence repeated in one action, even if
// the person's position and facing never change. Ignore static holds.
fn repeats<T: Eq>(seq: &[T]) -> bool {
    seq.windows(2).any(|w| w[0] != w[1])
        && (2..=seq.len() / 2).any(|n| seq.len() % n == 0 && seq[n..] == seq[..seq.len() - n])
}

#[test]
fn detects_repeated_moving_pictures_only() {
    assert!(repeats(&[0, 1, 2, 3, 0, 1, 2, 3]));
    assert!(!repeats(&[0, 0, 1, 1, 2, 2, 3, 3]));
    assert!(!repeats(&[0, 0, 0, 0]));
}

#[derive(Debug, Default)]
struct Counts {
    trams: u64,
    off_track: u64,
    cars: u64,
    off_road: u64,
    pavement: u64,
    parked_pavement: u64,
    coincident: u64,
    parked_coincident: u64,
    jumps: u64,
    walkers: u64,
    road_only: u64,
    road_vehicle_goal: u64,
    road_riding: u64,
    road_walking: u64,
    road_avenue: u64,
    idle_looks: u64,
    idle_cycles: u64,
    idle_smokes: u64,
    looks_again: u64,
    act_looks: u64,
    stop_looks: u64,
    turning_in_place: u64,
    long_stops: u64,
    stalled_routes: u64,
    routes_moved: u64,
    routes_ended: u64,
    turns_moved: u64,
}
// Keep the moving car as the witness even if a parked car is
// enumerated between two moving cars at the same position.
#[derive(Clone, Copy)]
struct Car {
    id: ObjId,
    parked: bool,
}

impl Counts {
    fn observe_car(
        &mut self,
        occupied: &mut HashMap<(i32, i32), Car>,
        pos: (i32, i32),
        car: Car,
        pavement: bool,
    ) -> Option<Car> {
        self.pavement += u64::from(pavement && !car.parked);
        self.parked_pavement += u64::from(pavement && car.parked);
        let peer = occupied.get(&pos).copied();
        if let Some(other) = peer {
            let parking = car.parked || other.parked;
            self.parked_coincident += u64::from(parking);
            self.coincident += u64::from(!parking);
        }
        if !car.parked || peer.is_none() {
            occupied.insert(pos, car);
        }
        peer
    }
}

#[test]
fn parking_is_separate_in_either_order() {
    for first in 0..3 {
        let mut counts = Counts::default();
        let mut occupied = HashMap::new();
        for i in 0..3 {
            let car = Car {
                id: ObjId(i),
                parked: i == first,
            };
            counts.observe_car(&mut occupied, (0, 0), car, true);
        }
        assert_eq!((counts.coincident, counts.parked_coincident), (1, 1));
        assert_eq!((counts.pavement, counts.parked_pavement), (2, 1));
    }
}

// Kept in memory for this ignored, private audit only. Print the previous
// three samples, the flag and three more, then the first resolution.
#[derive(Clone, Copy, Default)]
struct Frame {
    tick: usize,
    pos: (i32, i32),
    occupancy: u32,
    facing: u8,
    action: u8,
    goal: Option<(u8, u32, u32)>,
    waypoint: Option<(u8, i16, i16)>,
    instruction: Option<[u8; 2]>,
    ahead: Option<ObjId>,
    speed: u8,
    wait: u8,
    state: u8,
    flags: u32,
    active_parts: usize,
    owned: bool,
    plan: bool,
    next: Option<(u16, u16, u32, u32)>,
}

impl Frame {
    // Vehicle_tick (0x611300) ignores the parked bit on owned cars.
    // Vehicle_move (0x6121F0) holds kind 3 and kind 2 without a countdown.
    fn parked(&self) -> bool {
        (!self.owned && self.flags & 0x80 != 0)
            || (!self.plan && self.waypoint.is_none())
            || matches!(self.waypoint, Some((3, ..)))
            || (matches!(self.waypoint, Some((2, ..))) && !matches!(self.instruction, Some([1, _])))
    }

    fn driving(&self) -> bool {
        self.plan && self.waypoint.is_some() && !self.parked()
    }
}

#[test]
fn a_parked_bit_can_survive_departure() {
    let mut f = Frame {
        flags: 0x80,
        plan: true,
        waypoint: Some((1, 0, 0)),
        ..Frame::default()
    };
    assert!(f.parked());
    f.owned = true;
    assert!(f.driving());
    f.flags = 0;
    f.waypoint = Some((2, 0, 0));
    assert!(f.parked());
    f.instruction = Some([1, 0]);
    assert!(f.driving());
    f.waypoint = Some((3, 0, 0));
    assert!(f.parked());
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tick {} pos {:?} occupancy {:#x} facing {} action {} goal {:?} waypoint {:?} instruction {:?} ahead {:?} speed {} wait {} state {} flags {:#x} active_parts {} owned {} plan {} next {:?}",
            self.tick, self.pos, self.occupancy, self.facing, self.action, self.goal, self.waypoint, self.instruction, self.ahead, self.speed, self.wait, self.state, self.flags, self.active_parts, self.owned, self.plan, self.next)
    }
}

#[derive(Default)]
struct History {
    recent: [Option<Frame>; 4],
    follow: usize,
}

impl History {
    fn record(&mut self, id: ObjId, frame: Frame) {
        self.recent.rotate_left(1);
        self.recent[3] = Some(frame);
        if self.follow > 0 {
            println!("after {id:?} {frame:?}");
            self.follow -= 1;
        }
    }

    fn report(&mut self, id: ObjId) {
        for frame in self.recent.iter().flatten() {
            println!("trace {id:?} {frame:?}");
        }
        self.follow = 3;
    }
}

#[test]
fn trace_keeps_the_three_samples_around_a_flag() {
    let mut h = History::default();
    let id = ObjId(1);
    for tick in 0..8 {
        h.record(
            id,
            Frame {
                tick,
                ..Frame::default()
            },
        );
    }
    h.report(id);
    assert_eq!(h.recent.map(|f| f.unwrap().tick), [4, 5, 6, 7]);
    for tick in 8..11 {
        h.record(
            id,
            Frame {
                tick,
                ..Frame::default()
            },
        );
        assert_eq!(h.follow, 10 - tick);
    }
    assert_eq!(h.recent.map(|f| f.unwrap().tick), [7, 8, 9, 10]);
}

#[derive(Default)]
struct Sample {
    pos: (i32, i32),
    since: usize,
    tick: usize,
    facing: u8,
    changes: usize,
    saw_look: bool,
    looking: bool,
    repeated: bool,
    reported: bool,
    history: History,
    drive_since: Option<usize>,
    stop_reported: bool,
}

impl Counts {
    fn sample(
        &mut self,
        s: &Session,
        ids: &[ObjId],
        last: &mut HashMap<ObjId, Sample>,
        tick: usize,
        loops: &[Vec<IdleLoops>],
    ) {
        let map = &s.tick.map;
        let mut occupied = HashMap::new();
        for &id in ids {
            if s.world.is_removed(id) {
                continue;
            }
            let o = s.world.obj(id);
            let Some(e) = o.data.entity() else { continue };
            let p = &e.pos;
            // Restrict camera runs to a patch contained in the live region.
            if let Some((x, y)) = s.tick.lod.view {
                if (i32::from(p.x) - x).abs() > 24 || (i32::from(p.y) - y).abs() > 18 {
                    continue;
                }
            }
            let Some(t) = map.tile(p.x.into(), p.y.into()) else {
                continue;
            };
            let pos = (
                i32::from(p.x) * 96 + i32::from(p.f_4),
                i32::from(p.y) * 96 + i32::from(p.f_5),
            );
            let at = last.entry(id).or_insert(Sample {
                pos,
                since: tick,
                ..Default::default()
            });
            let d = (pos.0 - at.pos.0).abs().max((pos.1 - at.pos.1).abs());
            let consecutive = at.tick + 1 == tick;
            let vehicle = o.data.vehicle();
            let frame = Frame {
                tick,
                pos,
                occupancy: t.flags2c,
                facing: e.f_0e,
                action: e.f_11,
                goal: head_goal(&s.world, id),
                waypoint: vehicle
                    .and_then(|v| v.waypoints.first())
                    .map(|w| (w.head.kind, w.head.pos.x, w.head.pos.y)),
                instruction: vehicle
                    .and_then(|v| v.waypoints.first())
                    .and_then(|w| w.f_08),
                ahead: vehicle.and_then(|_| o.link("+0x148")).and_then(|r| r.obj()),
                speed: vehicle.map_or(0, |v| v.f_48[1]),
                wait: vehicle.map_or(0, |v| v.f_5e),
                state: vehicle.map_or(0, |v| v.f_48[7]),
                // Vehicle_tick returns before the drive while a door or
                // another animated part is still open, even at zero speed.
                active_parts: vehicle.map_or(0, |v| {
                    v.list_a
                        .iter()
                        .zip(v.list_b.iter())
                        .filter(|(frame, _)| **frame != 0xff)
                        .count()
                }),
                owned: vehicle.is_some_and(|v| sim::tick::vehicle_run::unpack_54(v.b_0) & 4 != 0),
                plan: vehicle.is_some_and(|v| v.drive_plan.is_some()),
                next: vehicle.and_then(|v| {
                    let slot = &v.tiles.0[1];
                    let tile = map.tile(slot.x.0.into(), slot.y.0.into())?;
                    Some((
                        slot.x.0,
                        slot.y.0,
                        sim::tick::vehicle_slots_run::unpack_slot_bits(slot.bits),
                        tile.flags2c,
                    ))
                }),
                flags: vehicle.map_or(0, |v| sim::tick::vehicle_run::unpack_60(v.b_1)),
            };
            if tick - at.tick > 30 {
                at.history = History::default();
            }
            at.history.record(id, frame);
            if at.reported && tick - at.tick <= 30 {
                if pos != at.pos {
                    self.routes_moved += u64::from(vehicle.is_some());
                    self.turns_moved += u64::from(vehicle.is_none());
                    println!("moved {id:?} {frame:?}");
                } else if vehicle.is_some() && !frame.driving() {
                    self.routes_ended += 1;
                    println!("ended {id:?} {frame:?}");
                    at.reported = false;
                    at.since = tick;
                }
            }
            if pos != at.pos || tick - at.tick > 30 {
                *at = Sample {
                    pos,
                    since: tick,
                    history: std::mem::take(&mut at.history),
                    ..Default::default()
                };
            }
            if tick > at.since && at.facing != e.f_0e {
                at.changes += 1;
            }
            at.tick = tick;
            at.facing = e.f_0e;
            if vehicle.is_some() {
                if e.kind == 8 {
                    self.trams += 1;
                    if t.kind != 0 || !matches!(t.street_kind, 0x25..=0x27) {
                        self.off_track += 1;
                        println!("off track {id:?} tick {tick}");
                        at.history.report(id);
                    }
                } else if matches!(e.kind, 12 | 13) {
                    self.cars += 1;
                    let off_road = t.kind != 0 || (t.flags28 & 2 == 0 && t.street_kind != 0x27);
                    let pavement =
                        map.quarter(t.street_kind, (p.f_4 / 48).into(), (p.f_5 / 48).into());
                    let parked = frame.parked();
                    let peer = self.observe_car(&mut occupied, pos, Car { id, parked }, pavement);
                    self.off_road += u64::from(off_road);
                    let jump = consecutive && d > 12;
                    if jump {
                        self.jumps += 1;
                    }
                    if jump || off_road || pavement || peer.is_some() {
                        println!("traffic {id:?} tick {tick} tile {},{} +{},{} street {} jump={jump} off_road={off_road} pavement={pavement} peer={:?} parked={parked} peer_parked={:?}",
                            p.x, p.y, p.f_4, p.f_5, t.street_kind, peer.map(|c| c.id), peer.map(|c| c.parked));
                        at.history.report(id);
                    }
                    if !frame.driving() {
                        at.drive_since = None;
                        if frame.waypoint.is_some() && tick - at.since >= 2400 && !at.stop_reported
                        {
                            self.long_stops += 1;
                            at.stop_reported = true;
                            println!("stop {id:?} ticks {}..{tick}", at.since);
                            at.history.report(id);
                        }
                    } else if tick - *at.drive_since.get_or_insert(tick) >= 2400 && !at.reported {
                        self.stalled_routes += 1;
                        println!("stall {id:?} ticks {}..{tick}", at.drive_since.unwrap());
                        at.history.report(id);
                        at.reported = true;
                    }
                    if let Some(peer) = peer {
                        last.get_mut(&peer.id).unwrap().history.report(peer.id);
                    }
                }
            } else if t.kind == 0 {
                self.walkers += 1;
                let c = o.data.civilian().unwrap();
                if t.flags28 & 3 == 2 && t.flags2c & flag2c::JUNCTION == 0 {
                    self.road_only += 1;
                    self.road_avenue += u64::from(t.street_kind == 0x36);
                    // Keep the original count intact. Phase 2 includes
                    // squad members absent from the car's passenger list.
                    match frame.goal {
                        Some((10, ..)) => {
                            self.road_vehicle_goal += 1;
                            let person = Person::load(&s.world, id).unwrap();
                            if person.goals.front().unwrap().b[0xC] == 2 {
                                self.road_riding += 1;
                            }
                        }
                        Some((2, ..)) => self.road_walking += 1,
                        _ => {}
                    }
                }
                let looking = e.f_11 == action::LOOK;
                let cycle = loops
                    .get(c.base.anim as usize)
                    .and_then(|dirs| dirs.get(e.f_0e as usize).or_else(|| dirs.first()));
                if tick > at.since && e.f_11 == action::SMOKE {
                    self.idle_smokes += 1;
                    self.idle_cycles += u64::from(cycle.is_some_and(|a| a.smoke));
                }
                if tick > at.since && looking {
                    self.idle_looks += 1;
                    let goal = frame.goal;
                    match goal {
                        Some((14, ..)) => self.act_looks += 1,
                        Some((1, ..)) => self.stop_looks += 1,
                        _ => {}
                    }
                    self.idle_cycles += u64::from(cycle.is_some_and(|a| {
                        if matches!(goal, Some((14, ..))) {
                            a.long_look
                        } else {
                            a.glance
                        }
                    }));
                    if !at.looking && at.saw_look && !at.repeated {
                        self.looks_again += 1;
                        at.repeated = true;
                    }
                    at.saw_look = true;
                }
                at.looking = looking;
                if tick - at.since >= 240 && at.changes >= 6 && !at.reported {
                    self.turning_in_place += 1;
                    at.history.report(id);
                    let goal = frame.goal.map(|g| g.0);
                    println!(
                        "turn {id:?} class {} at {},{} ticks {}..{tick} action {} goal {goal:?}",
                        e.kind, p.x, p.y, at.since, e.f_11
                    );
                    at.reported = true;
                }
            }
        }
    }
}
