// SPDX-License-Identifier: GPL-3.0-or-later
//! Playability checks for our generated cities, never applied to install starts.
use crate::session::Session;
use crate::setup::{Leader, Setup};
use formats::GameDir;
use sim::map::Map;
use sim::map_size::MapSize;
use sim::world::World;

// Reapplying the pack after construction restores its zero capacity marker.
// Resolve it as fresh_business_records does, then let weekly demand drift
// around the built supply instead of the placement limit.
pub(crate) fn fit_trade_capacity(w: &mut World) {
    let e = &mut w.game.economy;
    let trades = (e.group_counts[0] + e.group_counts[1]) as usize;
    for r in e.businesses.iter_mut().take(trades) {
        let present = r.i_58[3];
        if r.i_58[0] == 0 && present != 0 {
            r.i_58[0] = present;
            r.i_58[1] = present * 7 / 10;
            r.i_58[2] = present * 13 / 10;
        }
    }
}

/// The launch clock belongs to the running game, not to the city recipe.
pub(crate) fn start(g: &GameDir, setup: &Setup, leader: &Leader, huge: bool, seed: Option<u32>, clock: Option<fn() -> u32>) -> Result<Session, String> {
    use std::hash::{BuildHasher, RandomState};
    if huge {
        return Err("Independent mode supports standard cities only.".into());
    }
    let size = MapSize::ORIGINAL;
    let random = RandomState::new();
    let mut session = choose(seed, |n| random.hash_one(n) as u32, |candidate| {
        let city = Session::new_city_sized(g, setup, leader, candidate, &[], size)?;
        screen(&city.world).map_err(str::to_owned)?;
        Ok(city)
    })?;
    session.finish_file_launch(clock);
    eprintln!("Independent city seed: {}", session.world.game.city.g_86d4);
    Ok(session)
}

pub(crate) fn replace(g: &GameDir, old: &Session, seed: Option<u32>) -> Result<Session, String> {
    let size = old.world.map_size();
    let mut setup = Setup { rules: old.world.city_rules, ..Setup::from_g25a8(&old.world.game.settings.g_25a8) };
    // The builder scales the territory target by area. Undo that once even
    // after loading a save, whose launch block carries the scaled number.
    setup.territory /= size.area_factor();
    let mut next = start(g, &setup, &old.launch.leader, size.is_large(), seed, old.clock)?;
    next.inherit_city_rules(old);
    Ok(next)
}

const TRIES: usize = 12;
pub(crate) const BAD_SEED: &str = "This seed did not pass the city checks. Match the Game Options or leave the seed blank.";
pub(crate) const NO_CITY: &str = "No suitable city found. Try again or choose Dockside Dues in Game Options > Scenarios.";

fn choose<T>(seed: Option<u32>, draw: impl Fn(usize) -> u32, build: impl Fn(u32) -> Result<T, String>) -> Result<T, String> {
    // Never silently substitute another city for a shared seed.
    if let Some(n) = seed {
        return build(n).map_err(|e| {
            eprintln!("City {n}: {e}");
            BAD_SEED.to_string()
        });
    }
    let mut last = String::new();
    for i in 0..TRIES {
        match build(draw(i)) {
            Ok(city) => return Ok(city),
            Err(e) => last = e,
        }
    }
    eprintln!("No suitable city in {TRIES} tries: {last}");
    Err(NO_CITY.to_string())
}

type Point = (i32, i32);
const SIDES: [Point; 4] = [(-1, 0), (0, 1), (0, -1), (1, 0)];

fn distance2((x, y): Point, (u, v): Point) -> i32 {
    (x - u).pow(2) + (y - v).pow(2)
}

fn exits(map: &Map, (x, y): Point) -> impl Iterator<Item = Point> + '_ {
    let doors = map.tile(x, y).filter(|t| t.is_building())
        .and_then(|t| map.doors.get(usize::from(t.building_type))).copied().unwrap_or([-1; 4]);
    SIDES.into_iter().zip(doors).filter_map(move |((dx, dy), door)| {
        let (u, v) = (x + dx, y + dy);
        (door != -1 && sim::path::on_network(map, u as i16, v as i16)).then_some((u, v))
    })
}

pub(crate) fn screen(w: &World) -> Result<(), &'static str> {
    let map = w.place_map_shared();
    check_tracks(w, &map)?;
    let mut hqs = Vec::new();
    for i in 0..w.gangs.len() {
        // The gang stores the block centre, not the building with the door.
        let p = &sim::week::gang_data(w, i).pos_2d0;
        let centre = map.tile(p.x.into(), p.y.into()).filter(|t| t.kind == 2).ok_or("missing headquarters")?;
        hqs.push((i32::from(centre.main.0), i32::from(centre.main.1)));
    }
    check(&map, &hqs)
}

// Huge cities can draw a horizontal avenue across the river band. The
// timetable still sends trams across the full width, even over missing track.
pub(crate) fn check_tracks(w: &World, map: &Map) -> Result<(), &'static str> {
    let mut checked = std::collections::HashSet::new();
    for o in &w.objects {
        let sim::world::ObjData::Tram(tram) = &o.data else { continue };
        let p = &tram.base.base.pos;
        let wp = &tram.base.waypoints.first().ok_or("missing tram route")?.head;
        let horizontal = wp.f_0a != 0;
        let across = i32::from(if horizontal { p.y } else { p.x });
        if !checked.insert((horizontal, across)) {
            continue;
        }
        let n = if horizontal { map.tiles_w() } else { map.tiles_h() };
        for i in 0..n {
            let (x, y, k) = if horizontal { (i, across, 0x25) } else { (across, i, 0x26) };
            if !map.tile(x, y).is_some_and(|t| t.kind == 0 && (t.street_kind == k || t.street_kind == 0x27)) {
                return Err("broken tram track");
            }
        }
    }
    if checked.is_empty() { return Err("missing tram service"); }
    Ok(())
}

fn check(map: &Map, hqs: &[Point]) -> Result<(), &'static str> {
    if hqs.len() != 4 || map.blocks_w < 40 || map.blocks_h < 32 {
        return Err("not enough room for four gangs");
    }
    for (i, &p) in hqs.iter().enumerate() {
        if hqs[..i].iter().any(|&q| distance2(p, q) < 55 * 55) {
            return Err("neighbouring headquarters");
        }
    }
    // Flood the walking network once. A route check per building would be expensive
    // and would mix the planner's random choices into the result.
    let index = |(x, y): Point| (y * map.tiles_w() + x) as usize;
    let mut reached = vec![false; map.tiles.len()];
    let start = exits(map, hqs[0]).next().ok_or("no way out of headquarters")?;
    reached[index(start)] = true;
    let mut todo = vec![start];
    while let Some((x, y)) = todo.pop() {
        for (dx, dy) in SIDES {
            let p = (x + dx, y + dy);
            if sim::path::walkable(map, p.0 as i16, p.1 as i16, 1) && !reached[index(p)] {
                reached[index(p)] = true;
                todo.push(p);
            }
        }
    }
    let connected = |p| exits(map, p).any(|q| reached[index(q)]);
    if !hqs.iter().all(|&p| connected(p)) {
        return Err("isolated headquarters");
    }
    // Treat the four HQ search quadrants as districts. Require a reachable
    // shop in each, plus a choice of unclaimed shops around every HQ.
    let mut districts = [0; 4];
    let mut nearby = [0; 4];
    let mut occupied = vec![false; map.blocks.len()];
    let mut served = vec![false; map.blocks.len()];
    for p @ (x, y) in sim::new_city::hq::controllers(map, hqs) {
        let block = (y / 5 * map.blocks_w + x / 5) as usize;
        occupied[block] = true;
        if !connected(p) {
            continue;
        }
        served[block] = true;
        // Count business anchors only, excluding the four gangs' ownership bits.
        if !map.tile(x, y).is_some_and(|t| t.kind == 3 && t.flags28 & 0xF == 0) {
            continue;
        }
        let district = usize::from(x >= map.tiles_w() / 2) + 2 * usize::from(y >= map.tiles_h() / 2);
        districts[district] += 1;
        for (n, &q) in nearby.iter_mut().zip(hqs) {
            if distance2(p, q) <= 15 * 15 {
                *n += 1;
            }
        }
    }
    if districts.contains(&0) {
        return Err("empty district");
    }
    if nearby.iter().any(|&n| n < 8) {
        return Err("no expansion room");
    }
    if occupied.iter().zip(&served).any(|(&o, &s)| o && !s) {
        return Err("unreachable block");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_search_and_exact_replay() {
        let tries = std::cell::Cell::new(0);
        let draw = |i| {
            tries.set(tries.get() + 1);
            i as u32
        };
        let build = |n| if n < 3 { Err("unreachable".to_string()) } else { Ok(n) };
        assert!(choose(Some(2), draw, build).is_err());
        assert_eq!(choose(Some(42), draw, build), Ok(42));
        assert_eq!(tries.get(), 0);
        assert_eq!(choose(None, draw, build), Ok(3));
        assert_eq!(tries.replace(0), 4);
        let failure = choose::<u32>(None, draw, |_| Err("isolated".into())).unwrap_err();
        assert_eq!(failure, NO_CITY);
        assert_eq!(tries.get(), TRIES);
    }

    #[test]
    fn checks_each_neighbourhood_and_the_walking_network() {
        let mut map = Map::from_spec("size 40 32\nq 0 1 1 1 1\ndoor 0 48 48 48 48");
        let street = sim::map::Tile { flags28: 1, ..Default::default() };
        let shop = sim::map::Tile { kind: 3, ..Default::default() };
        map.tiles.fill(street);
        let hqs = [(20, 20), (160, 20), (20, 120), (160, 120)];
        for &(x, y) in &hqs {
            for i in 0..=10 {
                *map.tile_mut(x + i, y).unwrap() = shop;
            }
        }
        assert_eq!(check(&map, &hqs), Ok(()));
        assert!(check(&map, &hqs[..3]).is_err());
        assert!(check(&Map::from_spec("size 20 16"), &hqs).is_err());
        let mut too_close = hqs;
        too_close[1] = (25, 20);
        assert_eq!(check(&map, &too_close), Err("neighbouring headquarters"));
        let mut divided = map.clone();
        for y in 0..map.tiles_h() {
            divided.tile_mut(90, y).unwrap().flags28 = 0;
        }
        assert_eq!(check(&divided, &hqs), Err("isolated headquarters"));
        for i in 1..=10 {
            *map.tile_mut(20 + i, 20).unwrap() = street;
        }
        assert_eq!(check(&map, &hqs), Err("empty district"));
        *map.tile_mut(60, 40).unwrap() = shop;
        assert_eq!(check(&map, &hqs), Err("no expansion room"));
        for i in 1..=10 {
            *map.tile_mut(20 + i, 20).unwrap() = shop;
        }
        for (dx, dy) in SIDES {
            map.tile_mut(60 + dx, 40 + dy).unwrap().flags28 = 0;
        }
        assert_eq!(check(&map, &hqs), Err("unreachable block"));
    }
}
