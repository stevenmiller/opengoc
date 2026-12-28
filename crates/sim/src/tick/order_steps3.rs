// SPDX-License-Identifier: GPL-3.0-or-later
//! The building orders of a gangster: **guard business** (1, `Order_guard_step` 0x4CBD00), **raid** (21,
//! `Order_raid_step` 0x4D2250), **bomb** (25, `Order_bomb_step` 0x4D2950), **smash up** (27, `Order_smash_step`
//! 0x4D3290) and **torch** (28, `Order_torch_step` 0x4D3AB0). Code-read from the decompile (helper "ordsteps3");
//! docs/systems/order_steps3.md.
//!
//! All five start like the other building orders: phase 0 waits for the squad (`Gangster_squad_ready`), walks to a
//! street spot next to the building (the order keeps the building's position), phase 1 tests the arrival and lines
//! the squad up (`Gangster_walk_squad`, slot `+0x8C(x, y, 0xB, 3, 0)`); a failed arrival makes the order-failed
//! report 0x481290 (flag bit 5 or 7, in a gang) after the failure sound (one CRT `rand() & 1` for the human gang).
//! Bomb, smash up and torch have two forms: with order flag bit 2 the squad goes in (phase 2 → 3 + 0x665A90, the
//! act when the timer `+0x08` has run down), without it the gangster throws from the street (phase 1 → throw /
//! stand goals, phase 2 the act).
//!
//! The slot `+0x88(radius, 2, 10, 1)` calls are the attack alarm `Person_alarm_area` ([`attack_alarm`]; run 28 G: they were
//! listed as "speech" stubs before). Ported: the police
//! tip slot `+0x144`, 0x4C64C0 after a failed bomb / torch test ([`attack_test`]) and smash up's, 0x6DF6E0 on the
//! controller ([`attitude_hit`]), the squad wait order 0x4DC130 ([`super::order_steps4::wait_order`]). The raid's act
//! ([`raid_act`]: take, goods, controller, block `+0x6A`, hot spot) is ported and emulator-golden'd.
//! The outside forms walk to the far side of the street ([`crate::path::street_spot_far`], 0x60B5C0).

use super::goals::{self, Goal};
use super::order_business::{street_tile_near, hit_effects, idx, is_human, kind, my_gang, order_pos, report_failed, rivals_ok, set_order_pos};
use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_to_target, with_phase};
use super::people::{order_flags, set_order_flags, PeopleRun, Person};
use super::sounds::{self, Ph};
use crate::behaviour::Pos;
use crate::world::{ObjData, ObjId, Ref, World};

pub const GUARD: u8 = 1;
pub const RAID: u8 = 0x15;
pub const BOMB: u8 = 0x19;
pub const SMASH: u8 = 0x1B;
pub const TORCH: u8 = 0x1C;

fn flags_of(p: &Person) -> u16 {
    order_flags(p.order.as_ref().unwrap())
}

fn set_flags(p: &mut Person, v: u16) {
    set_order_flags(p.order.as_mut().unwrap(), v);
}

fn set_done(p: &mut Person) {
    let f = flags_of(p);
    set_flags(p, f | 1);
}

/// `& 0xFFFF87FF | 0x400` etc.: the phase bits replaced (bit 15 kept).
fn set_phase(p: &mut Person, ph: u16) {
    let f = flags_of(p);
    set_flags(p, with_phase(f, ph));
}

fn start(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    super::hood_goals::start_goal(p, w, r);
}

/// `GoalList_push_stop` 0x565C30(mode, ticks) at the front (no slot `+0x80`).
fn push_stop(p: &mut Person, mode: u8, ticks: i16) {
    let mut g = Goal::new(1);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    p.goals.push_front(g);
}

/// `GoalList_push_throw` 0x5659F0(pos, kind, flag): a throw goal (kind 8: `+8` target, `+0xE` 0, `+0xF` the
/// projectile kind, `+0x10` the flag) at the front of the list.
fn push_throw(p: &mut Person, to: Pos, kind: u8, flag: u8) {
    let mut g = Goal::new(8);
    g.set_pos(8, to);
    g.b[0xE] = 0;
    g.b[0xF] = kind;
    g.b[0x10] = flag;
    p.goals.push_front(g);
}

/// `Person_face` 0x5D7FA0(pos).
fn face(p: &mut Person, r: &PeopleRun, to: Pos) {
    let (d, d2) = goals::face_dirs(r.d.anims.dirs(p.body.anim), p.body.pos, to);
    p.body.dir = d;
    p.body.dir2 = d2;
}

fn human(w: &World, p: &Person) -> bool {
    is_human(w, my_gang(w, p))
}

fn me(p: &Person) -> u8 {
    (p.body.f_84 & 0x1F) as u8
}

/// A one-phrase speech (`Speech_say` 0x6ABEA0) of the human gang's gangster `p`; a [`Ph::Rand`] makes its CRT
/// `rand()` draw (`tick::sounds`).
fn sound(w: &mut World, p: &Person, human: bool, ph: Ph) {
    sounds::human_say1(w, human, p.id, p.body.pos, ph);
}

/// The "attack alarm" of the bomb / smash / torch / raid steps: person slot `+0x88(radius, 2, 10, 1)` =
/// `Person_alarm_area` 0x5DD630 in mode 1 (slot `+0x5C(me, 10)` "attacked" at once on everybody of the street tiles
/// within `radius`, `squad_enter::alarm_area_mode`). Radius: raid / smash 3, bomb 0xF, torch 10. (Run 22-27 called
/// these "speech" stubs: slot `+0x88` is the alarm, not `Speech_say`.)
fn attack_alarm(p: &mut Person, w: &mut World, r: &mut PeopleRun, radius: i16) {
    // the handlers run at once on other people and may change `p` himself (the original works in place: a hood who
    // sees him sets his seen byte): `p` is written back first and read again after, as `messages::send_holding`
    r.store(w, p);
    super::squad_enter::alarm_area_mode(w, r, p.id, p.body.pos, radius, 2, 10, 1);
    r.load_into(w, p.id, p);
}

/// The smash-up speech (0x4D3290): the controller of the tile (`+0xA8`, voice 0 without one) answers "NoPlease1..3"
/// (drawn first) to the gangster's "WordWanted1..3" (drawn second).
fn smash_speech(w: &mut World, p: &Person, human: bool, ctrl: Option<ObjId>) {
    let g2 = ctrl.map_or(0, |c| sounds::gender(w, c));
    sounds::human_say(w, human, p.id, p.body.pos, |w, g| {
        let reply = sounds::roll(w, 0x2D, 3);
        [(sounds::roll(w, 0x1D, 3), g), (reply, g2), sounds::NO]
    });
}

/// The failure of the arrival test: sound `4 + (rand & 1)` (human gang), report 0x481290, done.
fn arrival_failed(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let h = human(w, p);
    sound(w, p, h, Ph::Rand(4, 2)); // "Targetdestroyed1/2"
    report_failed(w, r, p, me(p));
    set_done(p);
}

/// `Pos_street_tile_near` 0x609F40 on the order's place for the gangster's gang ([`street_tile_near`]: the closed-lot
/// search, the centre search, the door scan); a tile that is not a building (a street tile, off the map) gives 0, as
/// the decompile.
fn street_near(w: &mut World, r: &PeopleRun, p: &Person, pos: Pos) -> bool {
    street_tile_near(w, r, me(p), pos.x, pos.y)
}

/// `Other_officers_near` 0x4C6A10(pos): any officer (not of the order target's squad) within 10 tiles in sight.
fn officers_near(p: &Person, w: &mut World, r: &mut PeopleRun, at: Pos) -> bool {
    use super::fight_counts::{ent, other_officers_near, WorldCounts};
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    let lawyer = super::gangster_orders::lawyer_gang(w, p.id);
    let order = p.order.as_ref().map(|o| (order_flags(o), target.map(|t| ent(w, t))));
    let mut c = WorldCounts { w: &mut *w, r: &mut *r, at };
    let tile = c.tile();
    other_officers_near(&mut c, tile, lawyer, order)
}

/// Phase 0 of the building orders: the squad ready → the walk to the street spot next to the building
/// (`Pos_is_building` 0x6064C0 → `Pos_street_spot` 0x607530, or with `far` the far side 0x60B5C0), the order keeps
/// the building's position, phase 1; else a stop goal (mode 1).
fn walk_phase(p: &mut Person, w: &mut World, r: &mut PeopleRun, far: bool) {
    if !squad_ready(w, p.id) {
        push_stop_wait(p, w, r);
        return;
    }
    let pos = order_pos(p);
    if let Some((bi, k)) = idx(w, pos.x, pos.y) {
        if (1..11).contains(&kind(w, bi, k)) {
            let mut spot = pos;
            if far {
                // 0x60B5C0 works on the order's place itself (a failed second door call may move it too).
                crate::path::street_spot_far(r.d.map, &mut w.rng, &mut spot);
                set_order_pos(p, spot);
            } else if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                set_order_pos(p, spot);
            }
        }
    }
    walk_to_target(p, w, r);
    set_order_pos(p, pos);
    set_phase(p, 1);
}

/// The squad lines up at the building (`Gangster_walk_squad` 0x4C56E0, slot `+0x8C(x, y, 0xB, 3, 0)`), phase 2;
/// with bit 8 instead the bit is cleared and the squad's wait order 0x4DC130 ([`super::order_steps4::wait_order`]).
fn line_up(p: &mut Person, w: &mut World, r: &mut PeopleRun, snd: Option<u8>, n: i32) {
    let f = flags_of(p);
    if f & 0x100 != 0 {
        set_flags(p, f & !0x100);
        super::order_steps4::wait_order(p, w, r);
        return;
    }
    super::order_steps::walk_squad_n(p, w, r, n);
    if let Some(s) = snd {
        let h = human(w, p);
        sound(w, p, h, Ph::Fixed(s));
    }
    super::squad_enter::arrival_alarm(p, w, r);
    set_phase(p, 2);
}

/// Tile slot `+0xA8` (the controller `+0x2C`) of the building at (x, y).
/// Virtual `+0xA8` of the tile at (x, y) ([`super::order_business::controller_at`]): a linked part of a kind-3 / 9
/// business answers with its anchor's controller (the raw `+0x2C` of a part is empty; native comparison of a smash-up
/// on a part tile, exact-orders lane: the original's attitude hit reached the anchor's gang).
fn controller(w: &World, map: &crate::map::Map, x: i16, y: i16) -> Option<ObjId> {
    super::order_business::controller_at(w, map, x, y)
}

/// The controller of a kind-3 / kind-9 tile (bomb, torch); `None` otherwise.
fn shop_controller(w: &World, map: &crate::map::Map, x: i16, y: i16) -> Option<ObjId> {
    let (bi, k) = idx(w, x, y)?;
    if matches!(kind(w, bi, k), 3 | 9) {
        controller(w, map, x, y)
    } else {
        None
    }
}

fn class(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

/// `Person_set_attitude_hit` 0x6DF6E0(our gang `+0x84 & 0x1F`, amount) ([`super::plan_finish::attitude_hit`])
/// for a controller of class 0x1C (ECX = its gang `+0x74`) or 0x1E (ECX = the controller, a gang boss); amount by
/// order: bomb 0x64, smash up 0x21, torch 0x42 (disassembly 0x4D2C73 / 0x4D3627 / 0x4D3E34 and the outside forms).
fn attitude_hit(p: &Person, w: &mut World, r: &mut PeopleRun, ctrl: Option<ObjId>, ty: u8) {
    let Some(c) = ctrl else { return };
    let boss = match class(w, c) {
        0x1C => crate::patrol::officer::link_obj(w, c, "+0x74"),
        0x1E => Some(c),
        _ => return,
    };
    let amount = match ty {
        BOMB => 0x64,
        SMASH => 0x21,
        _ => 0x42,
    };
    match boss {
        Some(b) => super::plan_finish::attitude_hit(w, b, me(p), amount),
        None => r.stubs.hit("0x6DF6E0 on the NULL gang of a 0x1C controller (bomb / smash / torch)"),
    }
}

/// The police slot `+0x144(place, controller)` when the tile is not kind 2 (result not used; no attitude test).
fn tip(p: &Person, w: &mut World, r: &mut PeopleRun, pos: Pos, ctrl: Option<ObjId>) {
    if idx(w, pos.x, pos.y).is_some_and(|(bi, k)| kind(w, bi, k) != 2) {
        super::crime_commit::slot_144(p, w, r, ctrl);
    }
}

/// Block `+0x68` (land value) of the order's block lowered by `by`, not below 0. Bomb, smash up and torch all use the
/// order's place `+0x14` / `+0x16` here (decompile run 23), unlike the raid (the gangster's own block).
fn lower_land(w: &mut World, pos: Pos, by: u8) {
    let bw = w.game.city.blocks_w as usize;
    let bi = (pos.y / 5) as usize * bw + (pos.x / 5) as usize;
    if let Some(b) = w.game.city.blocks.get_mut(bi) {
        b.b_68 = b.b_68.saturating_sub(by);
    }
}

/// `Projectile_spawn` 0x6651D0(kind, place, no target, the gangster, 1).
fn projectile(p: &Person, w: &mut World, r: &mut PeopleRun, kind: u8, at: Pos) {
    let pr = super::projectile::setup(kind, at, None, Some(p.id), 1, r.d.sin, &|_, _, _| 8, &mut w.rng);
    super::projectile::spawn(w, pr);
}

/// The bomb's use of the lieutenant's bombs: `+0x198` −1 when it is above 0 or the gang has explosives `+0x340`.
fn use_bomb(p: &Person, w: &mut World) {
    let lt = w.obj(p.id).link("+0xC0").and_then(Ref::obj);
    let explosives = my_gang(w, p).map_or(0, |g| match &w.obj(g).data {
        ObjData::Gang(gd) => gd.stock_explosives as i32,
        _ => 0,
    });
    if let Some(lt) = lt {
        if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
            if (l.f_198 as i32) > 0 || explosives > 0 {
                l.f_198 = l.f_198.wrapping_sub(1);
            }
        }
    }
}

/// One entity on the target tile, as the bomb / torch tests read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occupant {
    /// Type byte `+0x0A`.
    pub class: u8,
    /// Officer byte `+0x70` (classes 0x11..0x14).
    pub f_70: u8,
    /// `+0x84 & 0x1F` (the gang byte of a hood).
    pub gang: u8,
    /// Hood skill `+0xB0` (stealth).
    pub stealth: u8,
}

/// `Order_bomb_test` 0x4DFB70 (`bomb`) / `Order_torch_test` 0x4E03F0: the highest guard value among the entities
/// on the target tile (tile list `+0x20`, 0x61EF40 / 0x61EF60): officers 0x11..0x14 `+0x70` (bomb: `>> 2`), hoods
/// 0x1C / 0x1D / 0x1F of another gang (`+0x84 & 0x1F` ≠ ours) their stealth `+0xB0`, everyone else 0. Success
/// when it is ≤ the gangster's skill (bomb: explosives `+0xB1`, torch: arson `+0xAC`). No tile: failure (without
/// 0x4C64C0). No random draws. Emulator golden: `bomb_torch_tests_golden`.
pub fn attack_test(bomb: bool, my_gang: u8, my_skill: u8, occ: &[Occupant]) -> bool {
    let mut best = 0i32;
    for o in occ {
        let v = match o.class {
            0x11..=0x14 => i32::from(if bomb { o.f_70 >> 2 } else { o.f_70 }),
            0x1C | 0x1D | 0x1F if o.gang & 0x1F != my_gang & 0x1F => i32::from(o.stealth),
            _ => 0,
        };
        best = best.max(v);
    }
    best <= i32::from(my_skill)
}

/// [`attack_test`] on the world at the order's place; a failure also runs 0x4C64C0(place) (the police tip when
/// the controller's stored attitude toward the gang is above 200: [`super::crime_commit::tip_on_tile`]).
fn attack_ok(p: &Person, w: &mut World, r: &mut PeopleRun, bomb: bool, pos: Pos) -> bool {
    if !w.tile_exists(pos.x, pos.y) {
        return false;
    }
    let occ: Vec<Occupant> = w
        .tile_people
        .at(pos.x, pos.y)
        .iter()
        .map(|&id| {
            let d = &w.obj(id).data;
            Occupant {
                class: class(w, id),
                f_70: crate::patrol::officer::law_bytes(w, id)[0],
                gang: d.hood_base().map_or(0, |h| (h.flags & 0x1F) as u8),
                stealth: crate::patrol::officer::hood_skills(d).map_or(0, |s| s[4]),
            }
        })
        .collect();
    let skill = crate::patrol::officer::hood_skills(&w.obj(p.id).data).map_or(0, |s| s[if bomb { 5 } else { 0 }]);
    let ok = attack_test(bomb, me(p), skill, &occ);
    if !ok {
        super::crime_commit::tip_on_tile(p, w, r, pos.x, pos.y);
    }
    ok
}

// ---------------------------------------------------------------------------------------------------------------
// Guard business (1)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_guard_step` 0x4CBD00. Done (bit 0): on the guarded tile → a stop goal of 12000 ticks (he stays all week);
/// else, when 0x609F40 finds the street spot, the order starts again (bit 0 and the phase cleared), otherwise
/// `Gangster_next_order`. Phase 0: squad ready → already on the tile: done; else the walk (phase 1). Phase 1:
/// squad ready → 0x609F40 passes: line up (sound 0x18), phase 2; fails: sound, report 0x481290, done. Phase 2:
/// squad ready → done. Other phases: done.
pub fn guard_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    let pos = order_pos(p);
    let on_tile = p.body.pos.x == pos.x && p.body.pos.y == pos.y;
    if f & 1 != 0 {
        if on_tile {
            push_stop(p, 0, 12000);
            start(p, w, r);
            return;
        }
        if street_near(w, r, p, pos) {
            set_flags(p, f & 0x83FE);
            return;
        }
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            if on_tile {
                set_done(p);
                return;
            }
            set_phase(p, 1);
            walk_phase(p, w, r, false);
        }
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            if !street_near(w, r, p, pos) {
                arrival_failed(p, w, r);
                return;
            }
            line_up(p, w, r, Some(0x18), -1); // "GuardBusiness"
        }
        2 => {
            if squad_ready(w, p.id) {
                set_done(p);
            } else {
                push_stop_wait(p, w, r);
            }
        }
        _ => set_done(p),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Raid (21)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_raid_step` 0x4D2250. Done: `Gangster_next_order` once the squad is ready. Phase 0 the walk; phase 1
/// 0x609F40 and the rival check 0x4DD1B0 pass → line up (sound 0xB), phase 2; else failure (report); phase 2 →
/// phase 3 + the squad enters (0x665A90); phase 3 the timer runs down by the game speed, then the act on a
/// kind-3 / 9 tile ([`raid_act`]) and done; other phases: done.
pub fn raid_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    if f & 1 != 0 {
        if squad_ready(w, p.id) {
            next_order(p, w, r);
        }
        return;
    }
    match phase(f) {
        0 => walk_phase(p, w, r, false),
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            if street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y) {
                line_up(p, w, r, Some(0xB), 1); // "Raid1"
            } else {
                arrival_failed(p, w, r);
            }
        }
        2 => {
            set_phase(p, 3);
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let speed = i16::from(w.game.city.g_16d8);
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(speed);
                return;
            }
            let pos = order_pos(p);
            if idx(w, pos.x, pos.y).is_some_and(|(bi, k)| matches!(kind(w, bi, k), 3 | 9)) {
                raid_act(p, w, r, pos);
            }
            set_done(p);
        }
        _ => set_done(p),
    }
}

/// The raid itself (phase 3 of 0x4D2250 on a kind-3 / 9 tile): the attack alarm `+0x88(3, 2, 10, 1)` ([`attack_alarm`]); the take = tile
/// slot `+0x110(squad + 1, +0xAF)` ([`raid_take_value`]) goes to the order's counter `+0x20` and the gangster's
/// takings `+0x134`; phase 4; with a car `+0x154` the business's goods go to the gang's stores ([`raid_goods`]);
/// the controller (tile slot `+0xA8`, a linked part forwards) is told, `g` = our gang (`+0x84 & 0x1F`): class 0x1C
/// (a gangster) `Actor_hostility_add` (vt `+0x6C`) `(g, 0xC)` and `Person_set_attitude_hit` 0x6DF6E0 `(g, 0xC)` on
/// his gang (`+0x74`); class 0x1E (a gang boss) `+0x6C(g, 0x10)`; other classes the police tip slot `+0x144`
/// (stub) and `+0x6C(g, 0xC)`. Then, on the block of the **gangster's** position (`+4`, `+6`; not the order's),
/// 0x5A2AE0 ([`chief_hostility`]) and land value `+0x68` −16 (not below 0); tile slot `+0x2C(+0x28() | 0x50)`
/// ([`World::or_hot_spot`]). Emulator golden: `tests/run22_raid_golden.rs`.
fn raid_act(p: &mut Person, w: &mut World, r: &mut PeopleRun, pos: Pos) {
    crate::block_survey::incident(w, me(p), pos, 21);
    attack_alarm(p, w, r, 3);
    let skill = crate::patrol::officer::hood_skills(&w.obj(p.id).data).map_or(0, |s| s[3]);
    let take = raid_take(w, pos, skill);
    if take != 0 {
        if let Some(t) = super::order_business::takings_mut(&mut w.obj_mut(p.id).data) {
            *t = t.wrapping_add(take as u32);
        }
    }
    let o = p.order.as_mut().unwrap();
    o.f_20 = formats::save::objects::Wide(take as u32);
    let f = order_flags(o);
    set_order_flags(o, (f & 0x93FF) | 0x1000);
    if let Some(car) = w.obj(p.id).link("+0x154").and_then(Ref::obj) {
        if let Some(gang) = crate::patrol::officer::link_obj(w, p.id, "+0x74") {
            raid_goods(w, pos, car, gang);
        } else {
            r.stubs.hit("raid goods: gangster without a gang (+0x74 NULL; the original calls 0x6E1150 on NULL)");
        }
    }
    let g = (p.body.f_84 & 0x1F) as u8;
    let ctrl = idx(w, pos.x, pos.y).and_then(|(bi, k)| super::order_business::links(w, bi, k).0);
    if let Some(c) = ctrl {
        use super::plan_finish::{attitude_hit, hostility_add};
        match class(w, c) {
            0x1C => {
                hostility_add(&mut w.obj_mut(c).data, g, 0xC);
                match crate::patrol::officer::link_obj(w, c, "+0x74") {
                    Some(boss) => attitude_hit(w, boss, g, 0xC),
                    None => r.stubs.hit("raid: 0x1C controller without a gang (0x6DF6E0 on NULL)"),
                }
            }
            0x1E => hostility_add(&mut w.obj_mut(c).data, g, 0x10),
            _ => {
                super::crime_commit::slot_144(p, w, r, Some(c));
                hostility_add(&mut w.obj_mut(c).data, g, 0xC);
            }
        }
    }
    if let Some(bi) = block_of(w, p.body.pos.x, p.body.pos.y) {
        chief_hostility(w, bi, 0xC);
        let b = &mut w.game.city.blocks[bi];
        b.b_68 = b.b_68.saturating_sub(0x10);
    }
    w.or_hot_spot(pos.x, pos.y, 0x50);
}

/// The block index of tile (x, y) as the original computes it (`Map_width_blocks() * (y / 5) + x / 5`, C
/// division); `None` off the block array.
fn block_of(w: &World, x: i16, y: i16) -> Option<usize> {
    let bw = w.game.city.blocks_w as i32;
    let i = bw * i32::from(y / 5) + i32::from(x / 5);
    (i >= 0 && (i as usize) < w.game.city.blocks.len()).then_some(i as usize)
}

/// 0x5A2AE0 on the police (ECX = game `+0x29C` + 0x48, the police object's actor part, vtable 0x77FC20) with block
/// `+0x6A` (4 bytes, one per gang): for each gang `g` 0..3 whose byte is not 0, vt `+0x6C(g, amount)` =
/// `Actor_hostility_add` 0x5A2B10 (VtDump: slot `+0x6C` of 0x77FC20).
pub fn chief_hostility(w: &mut World, bi: usize, amount: i16) {
    let bytes = w.game.city.blocks[bi].v_6a.bytes();
    let Some(chief) = w.lists.t21 else { return };
    for (g, &b) in bytes.iter().enumerate() {
        if b != 0 {
            super::plan_finish::hostility_add(&mut w.obj_mut(chief).data, g as u8, amount);
        }
    }
}

/// `(stock + 99) / 100` of a hundredths stock (unsigned 16-bit, as the original's `ushort`).
fn crates_of(v: u16) -> i32 {
    (i32::from(v) + 99) / 100
}

/// The goods part of the raid (0x4D25AE..0x4D26B5; car = gangster `+0x154`, `gang` = his `+0x74`, the business
/// tile itself, not forwarded): room = the car's template byte 3 (`+0x120`→`+3`; cars `game +0x24E6 + 11 × kind`)
/// minus its load `+0x4E`. In the order counterfeit (0x628A90: legal record `+0x50` set → `(+0x68 + 99) / 100`),
/// stolen goods (0x6287C0: `+0x4F`, `+0x66`) and liquor (0x628500: `+0x4E`, `+0x64`): when that is > 0 and there
/// is room, `min(it, room)` goes to [`gang_store_goods`] (kind 2 / 1 / 0) and the load grows by what it returns
/// (as a byte). Then, still room: `profit (vt +0x108 = i16 +0x58, a linked part forwards) / 400 + 1` (at most the
/// room) of kind 1. The business's own stock does not change.
fn raid_goods(w: &mut World, pos: Pos, car: ObjId, gang: ObjId) {
    use formats::save::city::TileBody;
    let Some((bi, k)) = idx(w, pos.x, pos.y) else { return };
    let k3_of = |w: &World, bi: usize, k: usize| match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } | TileBody::Kind5 { k3, .. } => Some(*k3),
        _ => None,
    };
    let Some(k3) = k3_of(w, bi, k) else { return };
    let rec = w.game.economy.businesses.get(usize::from(k3.b_44)).map_or([0; 5], |b| b.b_4e);
    let model = match &w.obj(car).data {
        ObjData::Car(c) => usize::from(c.kind),
        ObjData::Truck(_) => 3,
        _ => return,
    };
    let cap = i32::from(w.values.vehicle_templates.get(model * 11 + 3).copied().unwrap_or(0));
    let load = |w: &World| w.obj(car).data.vehicle().map_or(0, |v| i32::from(v.f_48[6]));
    let add_load = |w: &mut World, n: i32| {
        if let ObjData::Car(c) = &mut w.obj_mut(car).data {
            c.base.f_48[6] = c.base.f_48[6].wrapping_add(n as u8);
        } else if let ObjData::Truck(t) = &mut w.obj_mut(car).data {
            t.base.f_48[6] = t.base.f_48[6].wrapping_add(n as u8);
        }
    };
    for (good, flag, stock) in [(2u8, rec[2], k3.w_64[2]), (1, rec[1], k3.w_64[1]), (0, rec[0], k3.w_64[0])] {
        let n = if flag != 0 { crates_of(stock) } else { 0 };
        if n > 0 && load(w) < cap {
            let got = gang_store_goods(w, gang, good, n.min(cap - load(w)));
            add_load(w, got);
        }
    }
    if load(w) < cap {
        let (fbi, fk) = super::order_business::fwd(w, bi, k);
        let profit = k3_of(w, fbi, fk).map_or(0, |a| a.w_58[0] as i16);
        let n = (i32::from(profit / 400) + 1).min(cap - load(w));
        let got = gang_store_goods(w, gang, 1, n);
        add_load(w, got);
    }
}

/// 0x6E1150 (ECX = a gang, `good` 0 liquor / 1 stolen / 2 counterfeit, `n`): stores up to `n` crates in the gang's
/// buildings and returns the sum of the free spaces it looked at, each cut to what was left (`n < 1`: 0, nothing).
/// First the HQ (the tile at `+0x2D0`, when it is kind 2 with illegal type `+0x54` = 10; the free space
/// 0x6EDAB0 / 0x6EDDB0 / 0x6EE090, the adders 0x6EDBC0 / 0x6EDEB0 / 0x6EE140), then every tile of the gang's list
/// `+0x23C` in order (kind 6; 0x52CB90 / 0x52CD20 / 0x52CEA0, adders 0x52CC40 / 0x52CDC0 / 0x52CF20). A space that
/// is not positive stores nothing but is still added to the result (so a full building lowers it: original
/// behaviour, kept).
pub fn gang_store_goods(w: &mut World, gang: ObjId, good: u8, n: i32) -> i32 {
    use formats::save::city::TileBody;
    if n < 1 {
        return 0;
    }
    let mut left = n;
    let mut total = 0;
    let hq = match &w.obj(gang).data {
        ObjData::Gang(d) => Some((d.pos_2d0.x, d.pos_2d0.y)),
        _ => None,
    };
    if let Some((bi, k)) = hq.and_then(|(x, y)| idx(w, x, y)) {
        let illegal = &w.game.economy.illegal;
        if let TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
            if k2.b_54 == 10 {
                let rec = illegal.get(usize::from(k2.b_54));
                let flag = |i: usize| rec.map_or(0, |r| r.b_50[i]);
                let cap = rec.map_or(0, |r| i32::from(r.b_41[14]));
                let (liq, sto, cf) = (crates_of(k2.w_62[3]), crates_of(k2.w_62[4]), crates_of(k2.w_62[5]));
                let open = flag(4) != 0;
                let space = match good {
                    0 if flag(0) != 0 && open => cap * 10 - liq - if flag(1) != 0 { sto } else { 0 },
                    1 if flag(1) != 0 && open => cap * 10 - if flag(0) != 0 { liq } else { 0 } - sto,
                    2 if flag(2) != 0 && open => cap - cf,
                    _ => 0,
                };
                total = space;
                if space > 0 && good <= 2 {
                    let put = space.min(left);
                    left -= put;
                    total = put;
                    if flag(usize::from(good)) != 0 {
                        let s = &mut k2.w_62[3 + usize::from(good)];
                        *s = (*s as i16).wrapping_add((put as i16).wrapping_mul(100)) as u16;
                    }
                }
            }
        }
    }
    let gi = w.gangs.iter().position(|g| g.boss == gang);
    let stores = gi.map(|gi| w.gangs[gi].tiles.tiles_23c.clone()).unwrap_or_default();
    let cap = w
        .game
        .economy
        .group_first
        .get(3)
        .and_then(|&i| w.game.economy.businesses.get(i as usize))
        .map_or(0, |b| i32::from(b.b_3c[16]));
    for [x, y] in stores {
        let Some((bi, k)) = idx(w, (x as i16), (y as i16)) else { continue };
        let TileBody::Kind6 { w_64, .. } = &mut w.game.city.blocks[bi].tiles[k].body else { continue };
        let space = match good {
            0 | 1 => cap * 10 - crates_of(w_64[0]) - crates_of(w_64[1]),
            2 => cap - crates_of(w_64[2]),
            _ => 0,
        };
        let mut got = space;
        if space > 0 && good <= 2 {
            got = space.min(left);
            left -= got;
            let s = &mut w_64[usize::from(good)];
            *s = (*s as i16).wrapping_add((got as i16).wrapping_mul(100)) as u16;
        }
        total += got;
    }
    total
}

/// Tile slot `+0x110` of kinds 3 / 5 / 9 (`Tile_raid_take` 0x626620, the squad-size argument is not used): no take
/// (`None`, nothing else happens) for business type `+0x44` = 0x96; else `profit` (`i16 +0x56`, last week's
/// profit) < 1 → 0, otherwise `business × profit / 0x7E + profit / 2` (the gangster's business skill `+0xAF`), and
/// the tile's flag word gets bit 0x20 (slot `+0x88` / `+0x8C`). No random draws. Emulator golden:
/// `raid_take_golden`.
pub fn raid_take_value(business_type: u8, profit: i16, business: u8) -> Option<i32> {
    if business_type == 0x96 {
        return None;
    }
    let s = i32::from(profit);
    Some(if s < 1 { 0 } else { i32::from(business) * s / 0x7E + s / 2 })
}

/// [`raid_take_value`] on the tile at `pos` (kinds 3 / 9). A linked part (vtable 0x781260) forwards the slot to its
/// anchor (`TileLinked_raid_take` 0x6B7770: `MOV ECX,[ECX+0x6C]`, same slot), so the anchor's fields count and
/// the anchor gets bit 0x20.
fn raid_take(w: &mut World, pos: Pos, business: u8) -> i32 {
    use formats::save::city::TileBody;
    let Some((bi, k)) = idx(w, pos.x, pos.y) else { return 0 };
    let (bi, k) = super::order_business::fwd(w, bi, k);
    let tile = &w.game.city.blocks[bi].tiles[k];
    let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } | TileBody::Kind5 { k3, .. }) = &tile.body else {
        return 0;
    };
    let Some(take) = raid_take_value(k3.b_44, k3.w_56 as i16, business) else { return 0 };
    let f = super::order_business::flags(w, bi, k);
    super::order_business::set_flags(w, bi, k, f | 0x20);
    take
}

// ---------------------------------------------------------------------------------------------------------------
// Bomb (25), smash up (27), torch (28)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_bomb_step` 0x4D2950, `Order_smash_step` 0x4D3290 and `Order_torch_step` 0x4D3AB0 (`ty` = 0x19, 0x1B,
/// 0x1C). Done: smash / torch `Gangster_next_order`; bomb only once the squad is ready (else slot `+0x80`).
/// Inside (flag bit 2): phase 0 the walk, 1 the arrival (0x609F40, rivals 0x4DD1B0, no officers near the
/// building 0x4C6A10) → line up, phase 2, else failure; 2 → 3 + the squad enters; 3 timer, then the act; 4 and
/// others: done. Outside: phase 0 the walk to the far side of the street; 1 bit 8 → squad wait order; officers
/// near him → sound `2 + (rand & 1)` and a 0xA6-tick stop; else the throw (smash: throw goal 1 behind a 0x20-tick
/// stop, slot `+0xC8`; bomb / torch: a 0x20-tick stop), he faces the building, speech, phase 2; 2 the act; others:
/// done.
pub fn attack_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, ty: u8) {
    let f = flags_of(p);
    if f & 1 != 0 {
        if ty != BOMB || squad_ready(w, p.id) {
            next_order(p, w, r);
        } else {
            start(p, w, r);
        }
        return;
    }
    let pos = order_pos(p);
    if f & crate::plans::flag::PRIVATE != 0 {
        match phase(f) {
            0 => walk_phase(p, w, r, false),
            1 => {
                if !squad_ready(w, p.id) {
                    push_stop_wait(p, w, r);
                    return;
                }
                if street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y) && !officers_near(p, w, r, pos) {
                    line_up(p, w, r, None, 1);
                } else {
                    arrival_failed(p, w, r);
                }
            }
            2 => {
                set_phase(p, 3);
                super::squad_enter::enter(p, w, r);
            }
            3 => {
                let speed = i16::from(w.game.city.g_16d8);
                let o = p.order.as_mut().unwrap();
                if o.f_08 > 0 {
                    o.f_08 = o.f_08.wrapping_sub(speed);
                    return;
                }
                inside_act(p, w, r, ty, pos);
            }
            _ => set_done(p),
        }
        return;
    }
    match phase(f) {
        0 => walk_phase(p, w, r, true),
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            if f & 0x100 != 0 {
                set_flags(p, f & !0x100);
                super::order_steps4::wait_order(p, w, r);
                return;
            }
            let here = p.body.pos;
            if officers_near(p, w, r, here) {
                let h = human(w, p);
                sound(w, p, h, Ph::Rand(2, 2)); // "Enemyspotted1/2"
                push_stop(p, 0, 0xA6);
                start(p, w, r);
                return;
            }
            if ty == SMASH {
                push_throw(p, pos, 1, 1);
                push_stop(p, 0, 0x20);
                super::gangster_orders::copy_order_to_squad(p, w, r);
                start(p, w, r);
                face(p, r, pos);
                attack_alarm(p, w, r, 3);
            } else {
                push_stop(p, 0, 0x20);
                face(p, r, pos);
                attack_alarm(p, w, r, if ty == BOMB { 0xF } else { 10 });
                start(p, w, r);
            }
            set_phase(p, 2);
        }
        2 => outside_act(p, w, r, ty, pos),
        _ => set_done(p),
    }
}

/// Phase 2 of the outside form: the act from the street.
fn outside_act(p: &mut Person, w: &mut World, r: &mut PeopleRun, ty: u8, pos: Pos) {
    let h = human(w, p);
    if ty == SMASH {
        // no kind test here: the controller of any tile
        let ctrl = controller(w, r.d.map, pos.x, pos.y);
        smash_speech(w, p, h, ctrl);
        tip(p, w, r, pos, ctrl);
        attitude_hit(p, w, r, ctrl, ty);
        hit_effects(p, w, r, 100, ctrl);
        crate::block_survey::incident(w, me(p), pos, ty);
        lower_land(w, pos, 8);
        let f = flags_of(p);
        set_flags(p, with_phase(f, 3) | 1);
        return;
    }
    let ctrl = shop_controller(w, r.d.map, pos.x, pos.y);
    let ok = attack_ok(p, w, r, ty == BOMB, pos);
    let pkind = if ty == BOMB { 3 } else { 0 };
    if !ok {
        push_throw(p, pos, pkind, 0);
        start(p, w, r);
        sound(w, p, h, Ph::Fixed(0x27)); // "PubFail"
        report_failed(w, r, p, me(p));
        hit_effects(p, w, r, 0x32, ctrl);
        if ty == BOMB {
            use_bomb(p, w);
        }
        set_done(p);
        return;
    }
    set_phase(p, 3);
    push_throw(p, pos, pkind, 1);
    start(p, w, r);
    if ty == BOMB {
        sound(w, p, h, Ph::Rand(0x20, 4)); // "PubBomb1..4"
        attitude_hit(p, w, r, ctrl, ty);
        tip(p, w, r, pos, ctrl);
        hit_effects(p, w, r, 400, ctrl);
        use_bomb(p, w);
    } else {
        attitude_hit(p, w, r, ctrl, ty);
        tip(p, w, r, pos, ctrl);
        crate::block_survey::incident(w, me(p), pos, ty);
        lower_land(w, pos, 0x10);
        hit_effects(p, w, r, 200, ctrl);
        sound(w, p, h, Ph::Rand(0x20, 4));
    }
    set_done(p);
}

/// Phase 3 of the inside form, when the timer has run down.
fn inside_act(p: &mut Person, w: &mut World, r: &mut PeopleRun, ty: u8, pos: Pos) {
    let h = human(w, p);
    if ty == SMASH {
        let ctrl = controller(w, r.d.map, pos.x, pos.y);
        smash_speech(w, p, h, ctrl);
        super::building_attack::attacked(w, r, pos.x, pos.y, 3, Some(p.id));
        tip(p, w, r, pos, ctrl);
        let f = flags_of(p);
        set_flags(p, (f & 0x93FF) | 0x1000);
        projectile(p, w, r, 1, pos);
        attitude_hit(p, w, r, ctrl, ty);
        crate::block_survey::incident(w, me(p), pos, ty);
        lower_land(w, pos, 8);
        hit_effects(p, w, r, 100, ctrl);
        super::crime_commit::tip_on_tile(p, w, r, pos.x, pos.y);
        return;
    }
    let ctrl = shop_controller(w, r.d.map, pos.x, pos.y);
    let ok = attack_ok(p, w, r, ty == BOMB, pos);
    if !ok {
        if ty == BOMB {
            sound(w, p, h, Ph::Fixed(0x28)); // "PrivFail"
        } else {
            // "PrivBomb1..3", the shop's controller (voice 0 without one) "PrivFail" (0x4D3AB0)
            let g2 = ctrl.map_or(0, |c| sounds::gender(w, c));
            sounds::human_say(w, h, p.id, p.body.pos, |w, g| [(sounds::roll(w, 0x24, 3), g), (0x28, g2), sounds::NO]);
        }
        report_failed(w, r, p, me(p));
        set_done(p);
        hit_effects(p, w, r, 0x32, ctrl);
        return;
    }
    if ty == TORCH {
        sound(w, p, h, Ph::Rand(0x24, 3)); // "PrivBomb1..3"
    }
    let f = flags_of(p);
    set_flags(p, (f & 0x93FF) | 0x1000);
    projectile(p, w, r, if ty == BOMB { 3 } else { 0 }, pos);
    attitude_hit(p, w, r, ctrl, ty);
    tip(p, w, r, pos, ctrl);
    if ty == BOMB {
        attack_alarm(p, w, r, 0xF);
        use_bomb(p, w);
        hit_effects(p, w, r, 400, ctrl);
        sound(w, p, h, Ph::Rand(0x24, 3));
    } else {
        crate::block_survey::incident(w, me(p), pos, ty);
        lower_land(w, pos, 0x10);
        attack_alarm(p, w, r, 10);
        hit_effects(p, w, r, 200, ctrl);
    }
}

#[cfg(test)]
mod tests {
    use super::{attack_test, raid_take_value, Occupant};

    /// A linked part of a kind-3 / 9 business has no controller of its own; the order steps' controller is the
    /// slot `+0xA8` of the tile, which answers with the anchor's. Skipped without the install.
    #[test]
    fn controller_of_a_linked_part_is_its_anchors() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = crate::world::World::from_save(save, tables.clone());
            let map = w.place_map();
            let bw = w.game.city.blocks_w as usize;
            for bi in 0..w.game.city.blocks.len() {
                for k in 0..25 {
                    if !matches!(super::kind(&w, bi, k), 3 | 9) {
                        continue;
                    }
                    let (ab, ak) = super::super::order_business::fwd(&w, bi, k);
                    if (ab, ak) == (bi, k) {
                        continue;
                    }
                    let anchor = w.tile_links.find(ab, ak).and_then(|l| l.f_2c.obj());
                    let own = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
                    if anchor.is_none() || own.is_some() {
                        continue;
                    }
                    let (x, y) = (((bi % bw) * 5 + k % 5) as i16, ((bi / bw) * 5 + k / 5) as i16);
                    assert_eq!(super::shop_controller(&w, &map, x, y), anchor, "part ({x}, {y})");
                    assert_eq!(super::controller(&w, &map, x, y), anchor);
                    return;
                }
            }
        }
    }

    fn occ(s: &str) -> Vec<Occupant> {
        s.split(',')
            .filter(|e| !e.is_empty())
            .map(|e| {
                let v: Vec<u32> = e.split(':').map(|x| u32::from_str_radix(x, 16).unwrap()).collect();
                Occupant { class: v[0] as u8, f_70: v[1] as u8, gang: (v[2] & 0x1F) as u8, stealth: v[3] as u8 }
            })
            .collect()
    }

    /// EmuCall goldens of 0x4DFB70 (bomb) / 0x4E03F0 (torch): a fabricated gangster (`+0x84` gang, `+0xB1` /
    /// `+0xAC` skill), `Map_tile_at` stubbed to one tile whose list `+0x20` holds the occupants (class `+0x0A`,
    /// `+0x70`, `+0x84`, `+0xB0`; hex), 0x4C64C0 stubbed. Returned EAX.
    #[test]
    fn bomb_torch_tests_golden() {
        let cases: &[(&str, bool, u8, u8, &str, bool)] = &[
            ("b_empty", true, 2, 0, "", true),
            ("b_off_eq", true, 2, 0x14, "11:50:0:0", true),
            ("b_off_lt", true, 2, 0x13, "11:50:0:0", false),
            ("b_off12", true, 2, 0x13, "12:4f:0:0", true),
            ("b_hood_other", true, 2, 29, "1d:0:3:1e", false),
            ("b_hood_same", true, 2, 0, "1d:0:2:c8", true),
            ("b_1e_civ", true, 2, 0, "1e:0:3:ff,10:ff:3:ff,1a:ff:3:ff", true),
            ("b_mix", true, 2, 63, "1c:0:1:0a,14:ff:0:0,1f:0:22:3f", true),
            ("b_mix_fail", true, 2, 62, "1c:0:1:0a,13:ff:0:0,1f:0:22:3f", false),
            ("t_empty", false, 2, 0, "", true),
            ("t_off_lt", false, 2, 0x4F, "13:50:0:0", false),
            ("t_off_eq", false, 2, 0x50, "14:50:0:0", true),
            ("t_hood", false, 2, 99, "1f:0:0:64", false),
            ("t_mix", false, 5, 10, "1c:0:5:ff,12:0a:0:0,1d:0:25:0a,1e:0:1:ff", true),
            ("t_mix_fail", false, 5, 9, "1c:0:5:ff,11:0a:0:0,1b:0:1:ff", false),
        ];
        for &(name, bomb, gang, skill, people, want) in cases {
            assert_eq!(attack_test(bomb, gang, skill, &occ(people)), want, "{name}");
        }
    }

    /// EmuCall goldens of `Tile_raid_take` 0x626620 on a fabricated kind-3 tile (vtable 0x780AC0): type `+0x44`,
    /// profit `+0x56`, business skill; returned EAX and the flag word after the call.
    #[test]
    fn raid_take_golden() {
        let cases: &[(&str, u8, i16, u8, Option<i32>)] = &[
            ("r_96", 0x96, 500, 50, None),
            ("r_zero", 3, 0, 99, Some(0)),
            ("r_neg", 3, -5, 99, Some(0)),
            ("r_one", 3, 1, 0, Some(0)),
            ("r_1000", 3, 1000, 100, Some(1293)),
            ("r_max", 3, 0x7FFF, 255, Some(82697)),
            ("r_small", 5, 7, 9, Some(3)),
            ("r_251", 9, 251, 126, Some(376)),
        ];
        for &(name, ty, profit, skill, want) in cases {
            assert_eq!(raid_take_value(ty, profit, skill), want, "{name}");
        }
    }
}