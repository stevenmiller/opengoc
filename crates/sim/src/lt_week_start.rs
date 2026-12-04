// SPDX-License-Identifier: GPL-3.0-or-later
//! Pieces of `Lieutenant_start_week` 0x48FF60 that `order_run::start_week_with` did not have (helper run22i, from
//! the decompiler and the disassembly of 0x494410; re/notes/run22_humanturn_handover.md):
//!
//! - [`pick_hood`] `Lieutenant_pick_hood` 0x49B540: one `rand()` per call, the best hood of the squad `+0x1A0` for
//!   a fight class (the gang's class masks `+0xF4`, built by `Gang_ctor` 0x6CAB20: [`CLASS_SKILLS`]);
//! - [`arm_lieutenant`] 0x494410 (human gangs only): the per-lieutenant arming, the same scores / sort as
//!   `Gang_ai_arm` 0x6DBFE0 but from the lieutenant's own stock `+0x184..+0x194` and with weapon 0 when it runs out;
//! - [`place_vehicles`]: the lieutenant's cars (`+0x220`, World list `vehicles`) are placed at his start position
//!   with vtable `+0x3C` (`Vehicle_place_at` 0x614E10).
//! - [`hand_out_cars`] 0x49C530: the lieutenant's cars go to the schedule slots (`+0x14`), then to him and his
//!   gangsters (`+0x154`).

use crate::behaviour::Pos;
use crate::world::{ObjData, ObjId, World};

/// The gang's fight-class masks (gang `+0xF4` → 3 pointers to 10 bytes, `Gang_ctor` 0x6CAB20): the skills
/// (arson, fists, driving, business, stealth, explosives, intimidation, firearms, knives, organisation) that count
/// for `g_order_fight_table` class 0, 1 and 2.
pub const CLASS_SKILLS: [[bool; 10]; 3] = [
    [false, false, false, true, false, false, false, false, false, true],
    [false, false, false, false, false, false, true, false, false, false],
    [true, true, false, false, true, true, true, true, true, false],
];

fn gang_byte(word: crate::gang_slots::GangBytes, g: u8) -> i32 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        0
    } else {
        i32::from(word[usize::from(g)])
    }
}

/// C division (truncation towards zero) of the decompiler's `(x + (x >> 31 & m)) >> k`.
fn cdiv(x: i32, d: i32) -> i32 {
    x / d
}

/// `Lieutenant_pick_hood` 0x49B540(class) on lieutenant `lt` over the candidates `cands` (his squad `+0x1A0` in list
/// order). spread = (hostility − fear towards his gang) / 16 + (32 − organisation) / 4 + (128 − intelligence) / 16,
/// at least 1; r = `rand()` (always drawn); each hood scores (intelligence + Σ over the class skills (skill + r %
/// spread − spread / 2)) / (1 + number of class skills); the first strictly best wins. Returns the pick (also when
/// the score is ≤ 0x1F; the callers only test for none) and the best score.
pub fn pick_hood(w: &mut World, lt: ObjId, class: u8, cands: &[ObjId]) -> (Option<ObjId>, i32) {
    let me = crate::gang_ai_turn::hood_view(w, lt);
    let (g, act) = match w.obj(lt).data.hood_base() {
        Some(hb) => ((hb.flags & 0x1F) as u8, w.obj(lt).data.actor().map(|a| (a.hostility, a.fear))),
        None => (0, None),
    };
    let (h, f) = act.map_or((0, 0), |(h, f)| (gang_byte(h, g), gang_byte(f, g)));
    let spread = (cdiv(h - f, 16) + cdiv(32 - i32::from(me.skills[9]), 4) + cdiv(128 - i32::from(me.intelligence), 16)).max(1);
    let r = w.rng.next() as i32;
    // The class is `order_fight` of a plan type: 0..2 for types 0..31; types 32..60 would read the next table
    // (0x79D558: 0x1E, 0x0A, 7, ...) and 0x49B540 indexes the gang's three mask pointers `[[gang+0xF4] + 4·class]`
    // (`Gang_ctor` 0x6CAB20: `operator_new(0xC)`) without a bound. Not reachable (run 49 c3, code-read): the
    // lieutenant's `+0x258` copies only hold crime types 0..31 (the Orders page kinds `order_issue::CARD_KINDS`, the
    // book cards' classes 1..23 -> `CLASS_CRIME` 0..31, the AI goal tree's orders (failed-type mask `+0x828` is 32
    // bits), the week start's own 16); types 36..43 are lawyer / accountant jobs (`order_issue::lawyer_head`,
    // `audit_head`) queued on those staff, 32..35 police / court. The cap is a no-op guard.
    let mask = &CLASS_SKILLS[usize::from(class).min(2)];
    let mut best = -1;
    let mut pick = None;
    for &c in cands {
        let v = crate::gang_ai_turn::hood_view(w, c);
        let mut n = 1;
        let mut sum = i32::from(v.intelligence);
        for i in 0..10 {
            if mask[i] {
                n += 1;
                sum += i32::from(v.skills[i]) + (r % spread - spread / 2);
            }
        }
        if best < sum / n {
            best = sum / n;
            pick = Some(c);
        }
    }
    (pick, best)
}

/// Person vtable `+4` (`Civilian_set_pos` 0x5D1E50, no RNG) as 0x48FF60 calls it on the people it puts to work
/// (the whole-week squads and the schedule's slot persons go to the start position `+0x250`): nothing in life
/// state 3; off the map only `+0x6C` = 0x36; else `+0x6C` = the street kind (street tile) or 0x29, the position, and
/// the tile lists follow (`Entity_set_pos` 0x7125C0).
pub fn person_set_pos(w: &mut World, map: &crate::map::Map, id: ObjId, to: Pos) {
    let t = map.tile(to.x.into(), to.y.into()).map(|t| if t.kind == 0 { t.street_kind } else { 0x29 });
    let Some(c) = crate::tick::people::civ_mut(&mut w.obj_mut(id).data) else { return };
    if c.base.base.bits_24b == 3 {
        return;
    }
    match t {
        Some(k) => {
            c.street_kind = k;
            let e = &mut c.base.base.base.pos;
            (e.x, e.y, e.f_4, e.f_5) = (to.x, to.y, to.sx as u8, to.sy as u8);
            // `Entity_set_pos` 0x7125C0: at the head of the tile, also when it stays on the same one
            w.place_on_map(id);
        }
        None => c.street_kind = 0x36,
    }
}

/// The return-to-base order of 0x48FF60 (a stack order head made at its start by 0x566900(0, 1), which takes the
/// next order serial; type `+0x10` = 16, place = gang `+0x2D0`): after a preferred-person group's plans and after
/// each whole-week plan the leader also gets it (`Gangster_take_plan_order` 0x4C8BB0), so the squad goes home when
/// the plan is done. Emulator (run 24 B, Week 25.011 lieutenant 7010): each one-man plan leader's queue `+0x88` =
/// {plan, 16}.
pub fn return_order(w: &World, lt: ObjId, next_order_id: &mut i16) -> formats::save::objects::person::RouteHead {
    let mut h = crate::tick::people::new_order(next_order_id);
    h.f_10 = 16;
    if let Some((g, _)) = w.obj(lt).owner {
        if let ObjData::Gang(gd) = &w.obj(g).data {
            h.pos_14.x = gd.pos_2d0.x;
            h.pos_14.y = gd.pos_2d0.y;
        }
    }
    h
}

/// 0x494410 on lieutenant `lt` of gang slot `gi` (nothing for a computer gang): scores as `Gang_ai_arm` for this
/// lieutenant only (him: firearms + danger + 20; his hoods `+0x114`; his gangsters `+0x1C0` and their hoods; the
/// schedule persons other than him), the sort of 0x6DBFE0 (comparator 0x4959D0, the same sign test), then from the
/// lieutenant's stock (`+0x184` weapon 10, `+0x194` weapon 3, `+0x190` weapon 1, `+0x18C` weapon 2, `+0x188`
/// weapon 9) one weapon per entry in sorted order, weapon 0 when all are used (`Hood_set_weapon` 0x6F9970). The stock
/// fields themselves are not changed. Returns (person, weapon) in hand-out order.
pub fn arm_lieutenant(w: &mut World, gi: usize, lt: ObjId) -> Vec<(ObjId, u8)> {
    if crate::week::gang_is_ai(w, gi) {
        return vec![];
    }
    let entries = crate::gang_ai_arm::lieutenant_scores(w, gi, lt);
    let sorted = crate::gang_ai_arm::arm_sort(entries, &mut w.rng, &|p: &crate::gang_ai_arm::ArmEntry, n: &crate::gang_ai_arm::ArmEntry| {
        // 0x4959D0 (ECX = pivot, EDX = node) compares the node's score with the pivot's: −1 when node < pivot
        crate::gang_ai_arm::score_compare(n.score, p.score)
    });
    let ObjData::T1F(p) = &w.obj(lt).data else { return vec![] };
    let mut left = [p.f_184, p.f_194, p.f_190, p.f_18c, p.f_188].map(|x| x as i32);
    const KINDS: [u8; 5] = [10, 3, 1, 2, 9];
    let mut out = Vec::with_capacity(sorted.len());
    for e in sorted {
        let k = match left.iter().position(|&c| c > 0) {
            Some(k) => {
                left[k] -= 1;
                KINDS[k]
            }
            None => 0,
        };
        crate::gang_ai_arm::set_weapon(w, e.person, k);
        out.push((e.person, k));
    }
    out
}

/// Writes link `field` at `at` of `id`: `to`, or none.
fn put_link(w: &mut World, id: ObjId, field: &'static str, at: [u32; 3], to: Option<ObjId>) {
    let o = w.obj_mut(id);
    o.links.retain(|l| !(l.field == field && l.at == at));
    if let Some(t) = to {
        o.links.push(crate::world::Link { field, at, target: crate::world::Ref::To(t) });
    }
}

/// The car of schedule slot `k` (`+0x248[k] + 0x14`, link `slots.+0x14`).
pub fn slot_car(w: &World, lt: ObjId, k: usize) -> Option<ObjId> {
    w.obj(lt).links.iter().find(|l| l.field == "slots.+0x14" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj())
}

/// 0x49C530 (no draws), called by 0x48FF60 between the arming 0x494410 and the reschedule: the lieutenant's cars
/// `+0x220` (World list `vehicles`, in order) are handed out one per run of consecutive schedule slots with the
/// same hour-0 plan (`+0x248[k] + 4 → [0]`): every slot of the run gets the run's car in `+0x14` (`slots.+0x14`);
/// a slot without an hour-0 plan keeps its `+0x14` and ends the run. Once the cars run out the later runs get
/// none. Then, when the lieutenant is not a slot person himself, he gets the next car in `+0x154`, and the
/// gangsters `+0x1C0` (`type1c`, in order) get the rest in `+0x154`, one each, as long as both last (people
/// after the last car keep their `+0x154`). `Lieutenant_form_squad` 0x495C00 copies the leader's slot car to his
/// `+0x154` (`order_run::reschedule`). Returns the cars handed out.
pub fn hand_out_cars(w: &mut World, lt: ObjId) -> usize {
    let cars: Vec<ObjId> = w.obj(lt).child_list("vehicles").to_vec();
    let mut next = cars.into_iter();
    let mut left = next.len();
    let hours0: Vec<Option<u32>> = match &w.obj(lt).data {
        ObjData::T1F(f) => f.slots.iter().map(|s| s.hours.first().copied().flatten()).collect(),
        _ => return 0,
    };
    let lt_in_slot = w.obj(lt).links.iter().any(|l| l.field == "slots.+0" && l.target.obj() == Some(lt));
    let mut given = 0;
    let mut prev: Option<u32> = None;
    let mut car: Option<ObjId> = None;
    for (k, &key) in hours0.iter().enumerate() {
        if key.is_some() {
            if key != prev {
                car = if left > 0 { next.next() } else { None };
                left = next.len();
                given += usize::from(car.is_some());
            }
            put_link(w, lt, "slots.+0x14", [k as u32, 0, 0], car);
        }
        prev = key;
    }
    if !lt_in_slot && left > 0 {
        let c = next.next();
        left = next.len();
        given += 1;
        put_link(w, lt, "+0x154", [0; 3], c);
    }
    for gs in w.obj(lt).child_list("type1c").to_vec() {
        if left == 0 {
            break;
        }
        let c = next.next();
        left = next.len();
        given += 1;
        put_link(w, gs, "+0x154", [0; 3], c);
    }
    given
}

/// The end of 0x48FF60: every car of the lieutenant's list `+0x220` gets vtable `+0x3C` at `at` (the start position
/// the check left in `+0x250`): `Vehicle_place_at` 0x614E10 ([`crate::vehicle_week::place_pool_car`]: the old stop
/// tile loses its marks 0x80 / 0x40 / 0x20, `Vehicle_find_stop` 0x6161E0 finds the new stop `+0x12C` (avenue stop 1;
/// 0 or 2 draws), the lane by street kind, the stop tile gets mark 0x80, `+0x80` = game `+0x16F4`++, speed bytes
/// `+0x49` / `+0x50` = 4, `Vehicle_set_axis` 0x613680, `+0x158` bits 0-2 cleared, `+0x60` bit 7 = `rand() & 1`),
/// then the car's / truck's facing (`Car0D_place_at` 0x5FA380 / `Truck0C_place_at` 0x6060B0: `+0x0E` = heading mod
/// facings, `+0x10` = `+0x0E` + facings / 2 mod facings, `+0x0F` = 0). The cars are placed one after the other on
/// the same tile map (with the pending marks), so a car does not take the stop of the one before (run 36 D: the
/// gang cars' stops, facing, `+0x50`, axis and `+0x158` after the processing, tests/run35_week_fields.rs).
/// Returns the cars placed.
pub fn place_vehicles(w: &mut World, lt: ObjId, at: Pos) -> usize {
    let cars: Vec<ObjId> = w.obj(lt).child_list("vehicles").iter().copied().filter(|&c| !w.is_removed(c)).collect();
    if cars.is_empty() {
        return 0;
    }
    // The original's Vehicle_leave_world (0x618CD0) releases retired vehicles' destination marks before the AI
    // hands out these cars; include those deferred leaves as well as the pending marks in this working map.
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    let mut placed = 0;
    for &c in &cars {
        let model = match &w.obj(c).data {
            ObjData::Car(x) => usize::from(x.kind),
            ObjData::Truck(_) => 3,
            _ => continue,
        };
        let dirs = w.values.vehicle_templates.get(model * 11).copied().unwrap_or(0);
        crate::vehicle_week::place_pool_car(w, &mut map, c, at);
        let v = match &mut w.obj_mut(c).data {
            ObjData::Car(x) => &mut x.base,
            ObjData::Truck(x) => &mut x.base,
            _ => continue,
        };
        let mut e = v.f_48[2];
        if dirs <= e {
            e = e.wrapping_sub(dirs);
        }
        let mut o = (dirs >> 1).wrapping_add(e);
        if dirs <= o {
            o = o.wrapping_sub(dirs);
        }
        (v.base.f_0e, v.base.f_10, v.base.f_0f) = (e, o, 0);
        placed += 1;
    }
    let bw = before.blocks_w as i32 * 5;
    let bh = before.blocks_h as i32 * 5;
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: x as i16,
                    y: y as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
    }
    placed
}
