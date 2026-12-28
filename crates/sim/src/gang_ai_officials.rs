// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-tree handlers of the law branch and the shop (docs/systems/gang_ai_officials.md): **Officials** (31,
//! 0x4B10F0) and **FBI** (32, 0x4B1D50), written against [`Handlers`] so the emulator oracle
//! (tools/officialscase.py) can run them with stubbed children.

use crate::gang_ai_goals::officials_wants_police_chief;
use crate::gang_ai_tree::{expand, subtree_has, GoalNode, GoalTree, Handlers};
use crate::world::{ObjData, World};

/// PoliceChief, Court Cases, FBI, Recruit Accountant, Buy Legal.
pub const POLICE_CHIEF: u8 = 38;
pub const COURT_CASES: u8 = 34;
pub const FBI: u8 = 32;
pub const RECRUIT_ACCOUNTANT: u8 = 53;
pub const BUY_LEGAL: u8 = 3;

/// `GangTreeNode_add_child` 0x677A80: appended while the node has fewer than 20 children, else deleted.
pub fn add_child(tree: &mut GoalTree, parent: &mut GoalNode, n: GoalNode) -> bool {
    if parent.children.len() < 20 {
        parent.children.push(n);
        true
    } else {
        tree.delete(n);
        false
    }
}

/// The child step of Officials: a new node expanded at once, deleted when it finished (2), otherwise (1 **and 0**)
/// kept via 0x677A80. Returns the expand result.
pub fn make_child_unless_done(tree: &mut GoalTree, parent: &mut GoalNode, kind: u8, h: &mut dyn Handlers) -> u8 {
    let mut n = tree.new_node(kind);
    let r = expand(tree, &mut n, h);
    if r == 2 {
        tree.delete(n);
    } else {
        add_child(tree, parent, n);
    }
    r
}

/// What Officials reads of the World: `police` = per gang g the police object's actor (`+0x48`) hostility − fear
/// (`Actor_hostility` 0x5A2AB0 − `Actor_fear` 0x5A42B0), `None` without a police object (game `+0x29C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficialsInput {
    /// One per gang slot in play (`World::gang_bytes`: the original's four in a game of up to four gangs).
    pub police: Option<Vec<i32>>,
    /// Gang `+0xF8` (index, 0..3).
    pub me: usize,
    /// Gang `+0x4BA`.
    pub temper: u8,
}

/// Officials 0x4B10F0 (re-run every turn, `+0x44` = 0, `+0x46` = 1): with a police object, a PoliceChief (38) child
/// when [`officials_wants_police_chief`]; then Court Cases (34); then, with a police object, FBI (32) — each only
/// when the subtree has none (0x677970), kept unless it finished at once. Always 1.
pub fn officials(tree: &mut GoalTree, node: &mut GoalNode, inp: &OfficialsInput, h: &mut dyn Handlers) -> u8 {
    node.expanded = false;
    node.rerun = true;
    if let Some(v) = &inp.police {
        if officials_wants_police_chief(v, inp.me, inp.temper) && !subtree_has(node, POLICE_CHIEF) {
            make_child_unless_done(tree, node, POLICE_CHIEF, h);
        }
    }
    if !subtree_has(node, COURT_CASES) {
        make_child_unless_done(tree, node, COURT_CASES, h);
    }
    if inp.police.is_some() && !subtree_has(node, FBI) {
        make_child_unless_done(tree, node, FBI, h);
    }
    1
}

/// FBI 0x4B1D50 (not re-run). `suspicion` = FBI (game `+0x2A0`) `+0x190 + 4 × gang` (signed), `None` without an FBI
/// object; `has_accountant` = gang `+0x488` set. With suspicion > 0 one new child: Recruit Accountant (53) without
/// an accountant, else Buy Legal (3); kept on 1, deleted on 0 / 2, and 1 or 2 count as "acted". Then: no children →
/// 2 when acted, else **0** (the parent drops all its children); children → `+0x44` = 1, result 1.
pub fn fbi(tree: &mut GoalTree, node: &mut GoalNode, suspicion: Option<i32>, has_accountant: bool, h: &mut dyn Handlers) -> u8 {
    let mut acted = false;
    if suspicion.is_some_and(|s| s > 0) {
        let kind = if has_accountant { BUY_LEGAL } else { RECRUIT_ACCOUNTANT };
        let mut n = tree.new_node(kind);
        match expand(tree, &mut n, h) {
            1 => {
                acted = true;
                add_child(tree, node, n);
            }
            2 => {
                acted = true;
                tree.delete(n);
            }
            _ => tree.delete(n),
        }
    }
    if node.children.is_empty() {
        if acted { 2 } else { 0 }
    } else {
        node.expanded = true;
        1
    }
}

/// [`OfficialsInput`] of gang `gi` from the World (police object = `lists.t21`).
pub fn officials_input(w: &World, gi: usize) -> OfficialsInput {
    let nb = w.gang_bytes();
    let police = w.lists.t21.and_then(|p| w.obj(p).data.actor()).map(|a| {
        let (h, f) = (a.hostility, a.fear);
        (0..nb).map(|g| i32::from(h[g]) - i32::from(f[g])).collect()
    });
    let temper = crate::week::gang_data(w, gi).personality[6];
    OfficialsInput { police, me: gi, temper }
}

/// FBI suspicion of gang `gi` (FBI object = `lists.t22`, `+0x190 + 4 gi`), `None` without an FBI object.
pub fn fbi_suspicion(w: &World, gi: usize) -> Option<i32> {
    let f = w.lists.t22?;
    match &w.obj(f).data {
        ObjData::T22(t) if gi < w.gang_bytes() => Some(i32::from_le_bytes(t.f_190[4 * gi..4 * gi + 4].try_into().unwrap())),
        _ => None,
    }
}

/// Whether the gang has an accountant (gang `+0x488`, the World's `t1a` child list).
pub fn has_accountant(w: &World, gi: usize) -> bool {
    !w.obj(w.gangs[gi].boss).child_list("t1a").is_empty()
}

// ---------------------------------------------------------------------------------------------------------------
// Buy Vehicles (46)

/// Buy Vehicles 0x4B79B0 (not re-run) after the purchase decision: `decision` = `None` when the planning did not
/// ask for a car (gang `+0x58C` = 0) ? 0; a car ? 2 (bought by the caller); not affordable ? a Gain Money (1) child
/// with `+0x08` = the dearer price, kept (via 0x677A80) on any result but 0 with `+0x44` = 1 and result 1, else
/// deleted and 0.
pub fn buy_vehicles(tree: &mut GoalTree, node: &mut GoalNode, decision: Option<crate::gang_ai_goals::BuyVehicle>, h: &mut dyn Handlers) -> u8 {
    use crate::gang_ai_goals::BuyVehicle;
    match decision {
        None => 0,
        Some(BuyVehicle::Car { .. }) => 2,
        Some(BuyVehicle::NeedMoney(t)) => {
            let mut n = tree.new_node(1);
            n.data[..4].copy_from_slice(&t.to_le_bytes());
            if expand(tree, &mut n, h) != 0 {
                add_child(tree, node, n);
                node.expanded = true;
                1
            } else {
                tree.delete(n);
                0
            }
        }
    }
}

/// The World part of Buy Vehicles for gang `gi`: the decision ([`crate::gang_ai_goals::buy_vehicle`], one
/// `rand() & 1` when the dearer car is affordable), the price taken from the allowance `+0x518` and the cash `+0x514`,
/// the car made at the HQ ([`crate::police_car::new_gang_car`]). The price table game `+0x254E` /
/// `+0x2552` is only written by `Game_ctor` (run 48 C), so its constants are used.
pub fn buy_vehicles_world(w: &mut World, gi: usize) -> Option<crate::gang_ai_goals::BuyVehicle> {
    use crate::gang_ai_goals::{buy_vehicle, BuyVehicle, DEFAULT_VEHICLE_PRICES};
    let g = crate::week::gang_data(w, gi);
    if g.ai_wants_car == 0 {
        return None;
    }
    let budget = g.allowance as i32;
    let d = buy_vehicle(budget, &DEFAULT_VEHICLE_PRICES, &mut w.rng);
    if let BuyVehicle::Car { model, price } = d {
        let g = crate::week::gang_data_mut(w, gi);
        g.allowance = (g.allowance as i32).wrapping_sub(price) as u32;
        g.cash = (g.cash as i32).wrapping_sub(price) as u32;
        let hq = crate::behaviour::Pos { x: g.pos_2d0.x, y: g.pos_2d0.y, sx: g.pos_2d0.f_4 as i8, sy: g.pos_2d0.f_5 as i8 };
        let boss = w.gangs[gi].boss;
        // 0x4B79B0 -> 0x614E10: placement sees stops released or reserved earlier in this week.
        let map = crate::tick::vehicle_leave::week_map(w);
        // None (no car in the world to copy the unsaved defaults from) is a port guard, not met: a new city makes the
        // start vehicles (step 11) and every gang's start car (step 22), and the saves hold cars (run 49 c3)
        let at = if w.city_rules.rival_cars && crate::week::gang_is_ai(w, gi) { spread_car_spot(w, gi, hq) } else { hq };
        crate::police_car::new_gang_car(w, &map, boss, at, model);
    }
    Some(d)
}

/// OpenGOC rule GRCARS: where an AI gang's bought car is placed instead of the HQ (0x4B79B0 places every bought car
/// at the HQ `+0x2D0`). The spots are the HQ, then the gang's other kind-2 tiles (`+0x1FC`) and its legal
/// businesses (`+0x1DC`), each position once; the car goes to spot (cars the gang has) modulo (spots), so the
/// cars take turns over the buildings. No random draw; the placement still looks for a free stop near the spot.
pub fn spread_car_spot(w: &World, gi: usize, hq: crate::behaviour::Pos) -> crate::behaviour::Pos {
    let lists = &w.gangs[gi].tiles;
    let mut spots = vec![(hq.x, hq.y)];
    for t in lists.tiles_1fc.iter().chain(&lists.tiles_1dc) {
        let p = (t[0] as i16, t[1] as i16);
        if !spots.contains(&p) {
            spots.push(p);
        }
    }
    let cars = w.obj(w.gangs[gi].boss).child_list("vehicles").len();
    let (x, y) = spots[cars % spots.len()];
    crate::behaviour::Pos { x, y, ..hq }
}

#[cfg(test)]
mod vehicle_purchase_tests {
    use super::*;

    /// GRCARS on Scene 1: off (or a human gang), every bought car stops near the HQ as in 0x4B79B0; on, the cars
    /// take turns over the gang's buildings, and the purchase itself (price, draws) is unchanged.
    #[test]
    fn rival_cars_take_turns_over_the_gangs_buildings() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped: rival car test needs the scenario");
            return;
        };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let base = World::from_save(save, tables).after_game_load();
        let gi = 1;
        let boss = base.gangs[gi].boss;
        let g = crate::week::gang_data(&base, gi);
        let hq = crate::behaviour::Pos { x: g.pos_2d0.x, y: g.pos_2d0.y, sx: g.pos_2d0.f_4 as i8, sy: g.pos_2d0.f_5 as i8 };
        let far = |p: &formats::save::objects::Pos, x: i16, y: i16| (p.x - x).abs().max((p.y - y).abs());
        let mut runs = Vec::new();
        for (enabled, ai) in [(false, true), (true, false), (true, true)] {
            let mut w = base.clone();
            w.city_rules.rival_cars = enabled;
            w.values.per_player[gi] = ai as u8;
            w.rng = crate::rng::GameRng::new(7);
            let mut spots = Vec::new();
            let mut places = Vec::new();
            for _ in 0..6 {
                let g = crate::week::gang_data_mut(&mut w, gi);
                g.ai_wants_car = 1;
                g.allowance = 1_000_000;
                g.cash = 1_000_000;
                let spot = spread_car_spot(&w, gi, hq);
                assert!(matches!(buy_vehicles_world(&mut w, gi), Some(crate::gang_ai_goals::BuyVehicle::Car { .. })));
                let car = *w.obj(boss).child_list("vehicles").last().unwrap();
                let at = w.obj(car).data.vehicle().unwrap().pos.clone();
                spots.push((spot.x, spot.y));
                places.push(at);
            }
            let money = crate::week::gang_data(&w, gi);
            runs.push((money.allowance, money.cash, w.rng));
            if enabled && ai {
                assert!(spots.iter().collect::<std::collections::BTreeSet<_>>().len() > 1, "Scene 1's gang owns more than its HQ");
                for (p, s) in places.iter().zip(&spots) {
                    assert!(far(p, s.0, s.1) <= 12, "a car stops near its spot");
                }
                assert!(spots.iter().any(|s| *s != (hq.x, hq.y)));
            } else {
                for p in &places {
                    assert!(far(p, hq.x, hq.y) <= 12, "off: near the HQ");
                }
            }
        }
        // same prices and draws either way: only the place differs
        assert!(runs.iter().all(|r| (r.0, r.1) == (runs[0].0, runs[0].1)));
    }

    /// A fabricated pending reservation and budget on a copied world's map and vehicle scaffolding.
    #[test]
    #[ignore = "requires an install and a copied save selected through WF_SAVEDIR and WF_SAVE"]
    fn bought_car_respects_pending_stop_reservation() {
        use formats::GameDir;
        let game = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let file = std::path::PathBuf::from(std::env::var_os("WF_SAVEDIR").expect("WF_SAVEDIR")).join(std::env::var_os("WF_SAVE").expect("WF_SAVE"));
        let tables = formats::tables::Tables::load(&game).expect("tables");
        let save = formats::save::parse(&std::fs::read(file).unwrap()).expect("save");
        let mut w = World::from_save(save, tables).after_game_load();
        let g = crate::week::gang_data_mut(&mut w, 0);
        g.ai_wants_car = 1;
        g.allowance = 1_000_000;
        g.cash = 1_000_000;
        w.rng = crate::rng::GameRng::new(1);
        let boss = w.gangs[0].boss;
        let n = w.obj(boss).child_list("vehicles").len();
        let mut unreserved = w.clone();
        assert!(matches!(buy_vehicles_world(&mut unreserved, 0), Some(crate::gang_ai_goals::BuyVehicle::Car { .. })));
        assert_eq!(unreserved.obj(boss).child_list("vehicles").len(), n + 1);
        let first = *unreserved.obj(boss).child_list("vehicles").last().unwrap();
        let stop = unreserved.obj(first).data.vehicle().unwrap().pos.clone();
        assert_eq!(w.place_map_shared().tile(stop.x.into(), stop.y.into()).unwrap().flags2c & 0x80, 0);
        w.tile_marks.push(crate::police_car::TileMark { x: stop.x, y: stop.y, clear: 0, set: 0x80 });
        assert!(matches!(buy_vehicles_world(&mut w, 0), Some(crate::gang_ai_goals::BuyVehicle::Car { .. })));
        let second = *w.obj(boss).child_list("vehicles").last().unwrap();
        let next = &w.obj(second).data.vehicle().unwrap().pos;
        assert_ne!((next.x, next.y), (stop.x, stop.y), "the purchase must keep the earlier reservation");
        let map = crate::tick::vehicle_leave::week_map(&w);
        assert_ne!(map.tile(stop.x.into(), stop.y.into()).unwrap().flags2c & 0x80, 0);
        assert_ne!(map.tile(next.x.into(), next.y.into()).unwrap().flags2c & 0x80, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Elections (50)

/// Elections 0x6AFA90 when no election runs (election object game `+0x2554`, its week `+0x2555` = 0; chunk 23
/// `g_2555`): `+0x46` = 1, `+0x44` = 0, gang `+0x4CB` (running for mayor) = 0; result 2 without children, else 1.
/// The running-election branches are in [`crate::gang_ai_handlers9::elections`] (the whole handler, used by the
/// planning); this older part (`None` while an election runs) is not called any more (run 49 c3).
pub fn elections_no_race(w: &mut World, gi: usize, node: &mut GoalNode) -> Option<u8> {
    if w.game.chunk23.g_2555 != 0 {
        return None;
    }
    node.rerun = true;
    node.expanded = false;
    crate::week::gang_data_mut(w, gi).running_for_mayor = 0;
    Some(if node.children.is_empty() { 2 } else { 1 })
}
