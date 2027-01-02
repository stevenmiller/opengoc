// SPDX-License-Identifier: GPL-3.0-or-later
//! The squad going into a building (`Squad_enter_building` 0x665A90, a method of the map; helper "sqenter") and
//! the gangsters' tile alarm (person virtual `+0x8C` = `Person_alarm_tile` 0x5DD420, every hood class), both
//! called by the order steps (`order_business`, `order_steps`, `order_steps2`, `order_fight`). docs/systems/
//! squad_enter.md.
//!
//! **0x665A90(leader, pos)** (pos = the order position `+0x14`): nothing happens when the leader's gang
//! (`+0x84 & 0x1F`, not 0xF) controls the building (tile virtual `+0x58(g)`). Otherwise everybody hostile on the
//! building's tile (and, for a kind-2 tile, also on its main tile `+0x56`) fights the squad one against one:
//! - the attackers: the leader (only when he has an order) and the living hoods of `+0x114`; the strength base is
//!   0x69 (kind 2: 0x73, or 0x7D when its business type `+0x54` is 10) minus (best stealth `+0xB0` − 0x20);
//! - the defenders (tile list order, `List_add_unique`): for a violent order (types 0x14, 0x15, 0x18..0x1C)
//!   policemen / agents 0x11 / 0x13 without a partner `+0x88`, detectives / FBI leaders 0x12 / 0x14 and their
//!   members; hoods 0x1C / 0x1F of another gang with all their hoods, plain hoods 0x1D of another gang, when the
//!   order is violent or they are hostile (attitude towards the leader's gang above a threshold by their gang's
//!   stance: 0 → 240, 1 → 200, 2 → 50 inside that gang's territory else 200, 3 → 50, 4 → 0; a 0x1C / 0x1F
//!   without a gang: above 200; a 0x1D without a gang only when violent);
//! - rounds: the first attacker (firearms `+0xB3`) against the first defender (police `+0x71`, hoods `+0xB3`,
//!   others 0): `rand() % max(1, base·def / 100 + att) < att` → the defender dies (slot `+0x30`), else the
//!   attacker; the loser leaves his list, then that list drops every person who is no longer alive;
//! - after at least one round a sound burst (game list `+0x184`, ctor 0x672540: one draw) with the round count.
//!
//! **0x5DD420(x, y, code, flags, mode)**: building tile (kinds 1..11) and `flags & 1`: every person on the tile
//! (class > 0x0F) and the tile's controller (virtual `+0xA8`) get slot `+0x60(me, code)`; street tile (kind 0)
//! and `flags & 2`: every person (class ≥ 0x10) on the tile but me, and the passengers (class > 0x10) of the
//! cars 0x0C / 0x0D there. Slot `+0x60` (post a message) is 0x5A40C0 for most classes (pending sender `+0x48`,
//! code `+0x4C`, unless to himself or not alive; delivered by slot `+0x58`), the detectives' / FBI leaders' queue
//! 0x745E30 / 0x5833C0, the gangsters' stack 0x4C9A20 (`+0x158`, not saved: `Markers::gangster_msgs`, popped by 0x4C99D0 in slot `+0x58`). Mode ≠ 0 calls slot
//! `+0x5C` instead, with the same pushed arguments `(me, code)` (disassembly 0x5DD4B8 / 0x5DD521 / 0x5DD5B9 /
//! 0x5DD5F3: one push sequence before the branch to `+0x5C` or `+0x60`; run 49 a6): [`handle_now`].

use super::order_business::{controlled_by, idx, kind, order_pos};
use super::people::{PeopleRun, Person};
use crate::behaviour::Pos;
use crate::patrol::officer::{law_bytes, link_obj, queue_message, set_link};
use crate::world::{ObjData, ObjId, World};
use formats::save::city::TileBody;

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

/// `+0x24 & 0x38000000 == 0`.
fn alive(w: &World, id: ObjId) -> bool {
    !w.is_removed(id) && w.obj(id).data.life_state() == Some(0)
}

fn skill(w: &World, id: ObjId, i: usize) -> u8 {
    super::hood_goals::hood(&w.obj(id).data).map_or(0, |h| h.skills[i])
}

/// `+0x84 & 0x1F` of a hood.
fn gang_byte(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8)
}

/// Person slot `+0x60(from, code)`: post a message (see the module notes).
pub fn post_message(w: &mut World, r: &mut PeopleRun, to: ObjId, from: ObjId, code: u8) {
    match class_of(w, to) {
        0x1C | 0x1F => {
            // 0x4C9A20: an 8-byte (from, code) record pushed on the front of the stack +0x158 (0x514AF0)
            if to != from && alive(w, to) {
                r.markers.gangster_msgs.entry(to).or_default().push((from, code));
            }
        }
        0x12 | 0x14 => queue_message(w, to, from, code),
        _ => {
            if to == from || !alive(w, to) {
                return;
            }
            set_link(w, to, "+0x48", Some(from));
            // 0x5A40C0 for every class but 0x12 / 0x14 / 0x1C / 0x1F (VtSlot 60, run 24 L), civilians included
            if let Some(a) = w.obj_mut(to).data.actor_mut() {
                a.f_4c = code;
            }
        }
    }
}

/// Slot `+0x5C(from, code)` of `to` at once (alarm mode ≠ 0): actors 0x0F `Actor_on_message` 0x5A3C90, people
/// their class handler ([`super::messages::send`]). A message to `from` himself (possible on a building tile) is
/// skipped — he is the person being ticked, held in memory. The same as the original (run 49 a4): the only mode-1
/// callers are a gangster's / lieutenant's order steps (order end 0x14, attack alarm 10) and `Gangster_on_message`
/// 0x4C9A60 drops any code from himself but 2 / 5.
pub fn handle_now(w: &mut World, r: &mut PeopleRun, to: ObjId, from: ObjId, code: u8) {
    if to == from || w.is_removed(to) {
        return;
    }
    if class_of(w, to) == 0x0F {
        super::actor_message::on_message_world(w, r, to, from, code);
    } else {
        super::messages::send(w, r, to, Some(from), code);
    }
}

/// `Person_alarm_tile` 0x5DD420 (person slot `+0x8C(x, y, code, flags, 0)`) by `me`.
pub fn alarm_tile(w: &mut World, r: &mut PeopleRun, me: ObjId, x: i16, y: i16, code: u8, flags: u8) {
    alarm_tile_mode(w, r, me, x, y, code, flags, 0);
}

/// Mode `!= 0` of 0x5DD420 (disassembly 0x5DD4AB / 0x5DD512 / 0x5DD5AC / 0x5DD5ED, run 9): the same people get
/// slot `+0x5C(me, code)` (the handler, at once) instead of `+0x60` (posted). Used by the order-end speech
/// `+0x88(5, 3, 0x14, 1)`.
#[allow(clippy::too_many_arguments)]
pub fn alarm_tile_mode(w: &mut World, r: &mut PeopleRun, me: ObjId, x: i16, y: i16, code: u8, flags: u8, mode: u8) {
    let post_message = |w: &mut World, r: &mut PeopleRun, to: ObjId, from: ObjId, code: u8| {
        if mode == 0 {
            post_message(w, r, to, from, code)
        } else {
            handle_now(w, r, to, from, code)
        }
    };
    if idx(w, x, y).is_none() {
        return;
    }
    // tile virtuals +0x20 (kind) and +0xA8 (controller) per tile class: tile_virtuals (run 20); +0xA8 is only
    // asked on a building tile with flags & 1. The recipients as [`alarm_recipients`] on the tile's objects (run
    // 64 b: the kind first, so a tile that tells no one builds no object list; the same people in the same order).
    let view = super::tile_virtuals::WorldTiles { w, map: r.d.map };
    let (tx, ty) = (i32::from(x), i32::from(y));
    let kd = super::tile_virtuals::kind_20_world(&view, tx, ty).unwrap_or(0xFF);
    let street = kd == 0 && flags & 2 != 0;
    let building = (1..=11).contains(&kd) && flags & 1 != 0;
    if !street && !building {
        return;
    }
    let on_tile = w.tile_people.at(x, y);
    if street && on_tile.is_empty() {
        return;
    }
    let mut to_tell: Vec<ObjId> = Vec::new();
    for &id in on_tile {
        if w.is_removed(id) {
            continue;
        }
        let class = class_of(w, id);
        if street {
            if id == me {
                continue;
            }
            if class >= 0x10 {
                to_tell.push(id);
            } else if matches!(class, 0x0C | 0x0D) {
                for q in crate::car_riders::passengers(w, id) {
                    if class_of(w, q) > 0x10 {
                        to_tell.push(q);
                    }
                }
            }
        } else if class > 0x0F {
            to_tell.push(id);
        }
    }
    if building {
        to_tell.extend(super::tile_virtuals::controller_a8(&view, tx, ty));
    }
    for to in to_tell {
        post_message(w, r, to, me, code);
    }
}

/// An object on an alarmed tile (the tile's list `+0x20`, next `+0x14`) for [`alarm_recipients`]: its class byte
/// and, for a truck / car (0x0C / 0x0D), its passengers (`+0x28`) with their classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileObj<T> {
    pub id: T,
    pub class: u8,
    pub passengers: Vec<(T, u8)>,
}

/// Who `Person_alarm_tile` 0x5DD420 tells, in order (each gets slot `+0x60(me, code)`, or `+0x5C` in mode ≠ 0):
/// tile class 0 (street) with `flags & 2`: every object but `me` of class ≥ 0x10, and the passengers of class
/// > 0x10 of the trucks / cars on it; tile classes 1..=11 with `flags & 1`: every object of class > 0x0F (`me`
/// too), then the tile's controller (slot `+0xA8`). Emulator golden `tools/tick2cases.py alarm`.
pub fn alarm_recipients<T: Copy + PartialEq>(kind: u8, flags: u8, me: T, objs: &[TileObj<T>], ctrl: Option<T>) -> Vec<T> {
    let mut out = Vec::new();
    match kind {
        0 if flags & 2 != 0 => {
            for o in objs.iter().filter(|o| o.id != me) {
                if o.class >= 0x10 {
                    out.push(o.id);
                } else if matches!(o.class, 0x0C | 0x0D) {
                    out.extend(o.passengers.iter().filter(|q| q.1 > 0x10).map(|q| q.0));
                }
            }
        }
        1..=11 if flags & 1 != 0 => {
            out.extend(objs.iter().filter(|o| o.class > 0x0F).map(|o| o.id));
            out.extend(ctrl);
        }
        _ => {}
    }
    out
}

/// `Person_alarm_area` 0x5DD630 (person slot `+0x88(radius, flags, code, mode)`, every person class): slot `+0x8C`
/// ([`alarm_tile`]) on every tile of the square `x − radius ..= x + radius` (outer loop) by `y − radius ..= y +
/// radius` (inner loop) round `me`'s tile (`+4` / `+6`), passing `(x + i, y + j, code, flags, mode)`. Mode 0
/// here; [`alarm_area_mode`] for mode ≠ 0 (slot `+0x5C` at once, [`alarm_tile_mode`]).
pub fn alarm_area(w: &mut World, r: &mut PeopleRun, me: ObjId, at: Pos, radius: i16, flags: u8, code: u8) {
    alarm_area_mode(w, r, me, at, radius, flags, code, 0);
}

/// [`alarm_area`] with the mode argument (0x5DD630 passes it on to every tile).
#[allow(clippy::too_many_arguments)]
pub fn alarm_area_mode(w: &mut World, r: &mut PeopleRun, me: ObjId, at: Pos, radius: i16, flags: u8, code: u8, mode: u8) {
    for i in -radius..=radius {
        for j in -radius..=radius {
            alarm_tile_mode(w, r, me, at.x.wrapping_add(i), at.y.wrapping_add(j), code, flags, mode);
        }
    }
}

/// The order-step call `+0x8C(order x, order y, 0xB, 3, 0)` on arrival.
pub fn arrival_alarm(p: &Person, w: &mut World, r: &mut PeopleRun) {
    let pos = order_pos(p);
    alarm_tile(w, r, p.id, pos.x, pos.y, 0xB, 3);
}

/// The order types that make the police and every enemy hood fight (0x665A90's switch).
pub fn violent(order_type: u8) -> bool {
    matches!(order_type, 0x14 | 0x15 | 0x18..=0x1C)
}

/// The strength base: 0x69, kind 2 0x73 / 0x7D (business type 10), minus (best stealth − 0x20).
pub fn strength_base(kind2_type: Option<u8>, best_stealth: u8) -> i32 {
    let b = match kind2_type {
        None => 0x69,
        Some(10) => 0x7D,
        Some(_) => 0x73,
    };
    b - (i32::from(best_stealth) - 0x20)
}

/// Byte `+0x4BB + g` of a gang object as the original reads it (no bounds test, e.g. `Gangster_feud_gang`
/// 0x4CAD34 `MOV AL,[ECX+EDX+0x4BB]` with `EDX = +0x84 & 0x1F`): g 0..3 the stances, 4..7 the diplomacy offers
/// `+0x4BF`, 8..11 last week's stances `+0x4C3`, 12..15 the stance weights `+0x4C7` (so a gangless 0xF reads the
/// weight towards gang 3: 2, 7, 12, 17 or 22). Run 48 a. g above 15 cannot come from a 5-bit gang field minus 16..31,
/// which are not used (0..3 gangs, 0xF none): 0.
pub fn gang_byte_4bb(d: &formats::save::objects::person::Gang, g: u8) -> u8 {
    let b = [d.stance, d.diplomacy_offer, d.last_stance, d.stance_weight];
    b.get(usize::from(g / 4)).map_or(0, |x| x.to_le_bytes()[usize::from(g % 4)])
}

/// The hostility threshold of a gang stance (`gang +0x4BB + g`); `None` = keep the previous value (the original
/// reuses a stack slot). Not reachable (run 49 a2): `g` is the squad's gang 0..3, so the byte is a stance, and
/// every `+0x4BB..+0x4BE` writer stores 0..4: `Gang_ctor` 0x6CB4F9 (0), `Gang_init` 0x6CBF29.. (1..4),
/// `Gang_ai_diplomacy` 0x6DDA71.. (1..4), `GangGoal_elections` 0x6AFC56 (4), lawyer 0x761D0F.. (3),
/// `Gang_succession` 0x6D21A4 (a copy), `Gang_apply_offers` 0x6DDE7B (the offers `+0x4BF`, written by `Gang_ctor`,
/// `Gang_init` 0x6CBFA7 (= the stance), `Diplomacy_set_offer` 0x74EF63 / `OrgMsg_apply` 0x687B81 with the
/// diplomacy page's button 0..4: 0x5ECC26..0x5ECC7A push 0..4 into 0x750D70 -> page `+0x42D5`).
pub fn stance_threshold(stance: u8, in_their_area: bool) -> Option<i32> {
    match stance {
        0 => Some(0xF0),
        1 => Some(0xC8),
        2 => Some(if in_their_area { 0x32 } else { 0xC8 }),
        3 => Some(0x32),
        4 => Some(0),
        _ => None,
    }
}

/// One round: does the attacker win (`rand() % max(1, base·def / 100 + att) < att`)? `roll` = `rand()`.
pub fn attacker_wins(base: i32, att: u8, def: u8, roll: i32) -> bool {
    let m = (base * i32::from(def) / 100 + i32::from(att)).max(1);
    roll % m < i32::from(att)
}

/// What `Squad_enter_building` reads and does, so the same code runs on the World and on the emulator golden's
/// fake objects (`tests/squad_enter_golden.rs`).
pub trait EnterView {
    /// The tile at (x, y) (None off the map): (kind slot `+0x20`, kind 2: (type `+0x54`, second spot `+0x56`)).
    fn tile(&self, x: i16, y: i16) -> Option<(u8, Option<(u8, i16, i16)>)>;
    /// Tile virtual `+0x58(g)` 0x61FBE0.
    fn controlled_by(&self, x: i16, y: i16, g: u8) -> bool;
    /// The tile's object list `+0x20`, head to tail.
    fn people(&self, x: i16, y: i16) -> Vec<ObjId>;
    fn class(&self, id: ObjId) -> u8;
    /// Life state `+0x24 >> 27 & 7` (0 alive, 3 replaced).
    fn life(&self, id: ObjId) -> u8;
    /// `+0x84 & 0x1F`.
    fn gang_byte(&self, id: ObjId) -> u8;
    /// Police / agents `+0x88`.
    fn has_partner(&self, id: ObjId) -> bool;
    /// Detectives `+0x98` / FBI leaders `+0x94`.
    fn members(&self, id: ObjId) -> Vec<ObjId>;
    /// Hoods `+0x114`.
    fn hoods(&self, id: ObjId) -> Vec<ObjId>;
    /// The hood's gang `+0x74` (None: no gang): (stance `+0x4BB + g`, bit (lx, ly) of its territory `+0x54C`).
    fn gang_stance(&self, id: ObjId, g: u8, lx: i32, ly: i32) -> Option<(u8, bool)>;
    /// `Actor_attitude` 0x5A4400(g).
    fn attitude(&self, id: ObjId, g: u8) -> i32;
    /// Stealth `+0xB0`.
    fn stealth(&self, id: ObjId) -> u8;
    /// Firearms `+0xB3`.
    fn firearms(&self, id: ObjId) -> u8;
    /// Police `+0x71`.
    fn police_defence(&self, id: ObjId) -> u8;
    fn rand(&mut self) -> i32;
    /// Person slot `+0x30`.
    fn die(&mut self, id: ObjId);
    /// The winner of this individual round. Kept separate for readers that only model the casualty.
    fn defeated(&mut self, loser: ObjId, _winner: ObjId) {
        self.die(loser);
    }
    /// `Game_object_by_id` 0x664E30(`+0x40`) of a replaced person (life state 3).
    fn replacement(&mut self, id: ObjId) -> Option<ObjId>;
}

/// The defence skill of a defender: police / FBI `+0x71`, hoods 0x1C / 0x1D / 0x1F firearms `+0xB3`, others 0.
fn defence<V: EnterView>(v: &V, id: ObjId) -> u8 {
    match v.class(id) {
        0x11..=0x14 => v.police_defence(id),
        0x1C | 0x1D | 0x1F => v.firearms(id),
        _ => 0,
    }
}

fn add_unique(v: &mut Vec<ObjId>, id: ObjId) {
    if !v.contains(&id) {
        v.push(id);
    }
}

/// After a death the loser's list drops everybody who is no longer alive; a replaced person (life state 3) is
/// looked up by id `+0x40` and the object found is appended again (List_add_unique) when it is an alive hood
/// 0x1C / 0x1D / 0x1F. The loser himself leaves the list before the sweep (so his own replacement is not added).
fn sweep<V: EnterView>(v: &mut V, list: &mut Vec<ObjId>) {
    let mut readd = Vec::new();
    list.retain(|&id| match v.life(id) {
        0 => true,
        3 => {
            readd.push(id);
            false
        }
        _ => false,
    });
    for id in readd {
        if let Some(n) = v.replacement(id) {
            if v.life(n) == 0 && matches!(v.class(n), 0x1C | 0x1D | 0x1F) {
                add_unique(list, n);
            }
        }
    }
}

/// The body of 0x665A90: `leader`, his order type (None: no order), the order position, his position (tile units).
/// Returns the number of rounds fought (the caller makes the sound burst).
pub fn enter_core<V: EnterView>(v: &mut V, leader: ObjId, order: Option<u8>, pos: (i16, i16), lpos: (i16, i16)) -> u32 {
    let Some((tkind, k2)) = v.tile(pos.0, pos.1) else {
        // the original reads a null tile here
        return 0;
    };
    let g = v.gang_byte(leader);
    if g != 0xF && v.controlled_by(pos.0, pos.1, g) {
        return 0;
    }
    let mut spots = vec![pos];
    let mut kind2 = None;
    if tkind == 2 {
        if let Some((b54, x, y)) = k2 {
            kind2 = Some(b54);
            spots.push((x, y));
        }
    }
    // the attackers
    let mut att: Vec<ObjId> = Vec::new();
    let mut best: u8 = 0;
    let viol = order.is_some_and(violent);
    if order.is_some() {
        best = v.stealth(leader);
        add_unique(&mut att, leader);
    }
    for m in v.hoods(leader) {
        if v.life(m) == 0 {
            add_unique(&mut att, m);
            best = best.max(v.stealth(m));
        }
    }
    let base = strength_base(kind2, best);
    // the defenders
    let mut def: Vec<ObjId> = Vec::new();
    let mut thr = spots.len() as i32;
    let (lx, ly) = (i32::from(lpos.0 / 5), i32::from(lpos.1 / 5));
    for &(x, y) in &spots {
        if v.tile(x, y).is_none() {
            continue;
        }
        for id in v.people(x, y) {
            let c = v.class(id);
            let alive = v.life(id) == 0;
            match c {
                0x11 | 0x13 => {
                    if viol && alive && !v.has_partner(id) {
                        add_unique(&mut def, id);
                    }
                }
                0x12 | 0x14 => {
                    if viol {
                        if alive {
                            add_unique(&mut def, id);
                        }
                        for m in v.members(id) {
                            if v.life(m) == 0 {
                                add_unique(&mut def, m);
                            }
                        }
                    }
                }
                0x1C | 0x1D | 0x1F => {
                    if v.gang_byte(id) == g {
                        continue;
                    }
                    let hostile = match v.gang_stance(id, g, lx, ly) {
                        Some((stance, area)) => {
                            // stances above 4 keep the previous value of the reused stack slot
                            if let Some(t) = stance_threshold(stance, area) {
                                thr = t;
                            }
                            thr < v.attitude(id, g)
                        }
                        None => c != 0x1D && v.attitude(id, g) > 200,
                    };
                    if !(viol || hostile) {
                        continue;
                    }
                    if alive {
                        add_unique(&mut def, id);
                    }
                    if c != 0x1D {
                        for m in v.hoods(id) {
                            if v.life(m) == 0 {
                                add_unique(&mut def, m);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // the fight
    let mut rounds = 0u32;
    while let (Some(&a), Some(&d)) = (att.first(), def.first()) {
        rounds += 1;
        let sa = v.firearms(a);
        let sd = defence(v, d);
        let roll = v.rand();
        if attacker_wins(base, sa, sd, roll) {
            def.retain(|&x| x != d);
            v.defeated(d, a);
            sweep(v, &mut def);
        } else {
            att.retain(|&x| x != a);
            v.defeated(a, d);
            sweep(v, &mut att);
        }
    }
    rounds
}

struct WorldView<'a, 'b, 'c, 'd> {
    w: &'a mut World,
    r: &'b mut PeopleRun<'c, 'd>,
}

impl EnterView for WorldView<'_, '_, '_, '_> {
    fn tile(&self, x: i16, y: i16) -> Option<(u8, Option<(u8, i16, i16)>)> {
        let (bi, k) = idx(self.w, x, y)?;
        let k2 = match &self.w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind2 { k2, .. } => Some((k2.b_54, k2.rec_56.a as i16, k2.rec_56.b as i16)),
            _ => None,
        };
        Some((kind(self.w, bi, k), k2))
    }
    fn controlled_by(&self, x: i16, y: i16, g: u8) -> bool {
        idx(self.w, x, y).is_some_and(|(bi, k)| controlled_by(self.w, self.r.d.map, bi, k, g))
    }
    fn people(&self, x: i16, y: i16) -> Vec<ObjId> {
        self.w.tile_people.at(x, y).iter().copied().filter(|&id| !self.w.is_removed(id)).collect()
    }
    fn class(&self, id: ObjId) -> u8 {
        class_of(self.w, id)
    }
    fn life(&self, id: ObjId) -> u8 {
        if self.w.is_removed(id) {
            return 1;
        }
        self.w.obj(id).data.life_state().unwrap_or(1)
    }
    fn gang_byte(&self, id: ObjId) -> u8 {
        gang_byte(self.w, id)
    }
    fn has_partner(&self, id: ObjId) -> bool {
        link_obj(self.w, id, "+0x88").is_some()
    }
    fn members(&self, id: ObjId) -> Vec<ObjId> {
        self.w.obj(id).child_list("members").to_vec()
    }
    fn hoods(&self, id: ObjId) -> Vec<ObjId> {
        self.w.obj(id).child_list("hoods").to_vec()
    }
    fn gang_stance(&self, id: ObjId, g: u8, lx: i32, ly: i32) -> Option<(u8, bool)> {
        let go = link_obj(self.w, id, "+0x74")?;
        match &self.w.obj(go).data {
            ObjData::Gang(d) => {
                let stance = gang_byte_4bb(d, g);
                Some((stance, crate::territory::bit(crate::week::territory_grid(d), lx, ly)))
            }
            _ => None,
        }
    }
    fn attitude(&self, id: ObjId, g: u8) -> i32 {
        self.w.obj(id).data.actor().map_or(128, |a| {
            if usize::from(g) >= crate::gang_slots::MAX_GANGS {
                128
            } else {
                i32::from(crate::election::attitude(a.hostility[usize::from(g)], a.fear[usize::from(g)]))
            }
        })
    }
    fn stealth(&self, id: ObjId) -> u8 {
        skill(self.w, id, 4)
    }
    fn firearms(&self, id: ObjId) -> u8 {
        skill(self.w, id, 7)
    }
    fn police_defence(&self, id: ObjId) -> u8 {
        law_bytes(self.w, id)[1]
    }
    fn rand(&mut self) -> i32 {
        self.w.rng.next()
    }
    fn die(&mut self, id: ObjId) {
        super::hood_goals::die(self.w, self.r, id);
    }
    fn defeated(&mut self, loser: ObjId, winner: ObjId) {
        crate::incidents::wound(self.w, loser, Some(winner), crate::incidents::Cause::Clash);
        self.die(loser);
    }
    fn replacement(&mut self, id: ObjId) -> Option<ObjId> {
        // run 35 M2: Game_object_by_id 0x664E30 on his id `+0x40` (the live lists, as `fix_refs::lookup_self`).
        // Run 36 H: the lookup with two objects of one id (replaced person and successor) is emulator-checked on the
        // real save (`tests/run36_by_id.rs`: 48 pairs over the hood / gang / for-hire / police / FBI lists, the first
        // of the list walk wins, equal); the sweep itself is the fake-memory golden `squad_enter_golden` ("replaced")
        self.w.refresh_index();
        crate::fix_refs::lookup_self(self.w, id)
    }
}

/// `Squad_enter_building` 0x665A90 for the leader `p` (in memory: written back during the fight and read again).
/// Returns the number of rounds fought.
pub fn enter(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> u32 {
    let pos = order_pos(p);
    let order = p.order.as_ref().map(|o| o.f_10);
    let lpos = (p.body.pos.x, p.body.pos.y);
    r.store(w, p);
    let rounds = enter_core(&mut WorldView { w, r }, p.id, order, (pos.x, pos.y), lpos);
    if let Some(q) = r.load(w, p.id) {
        *p = q;
    }
    if rounds > 0 {
        w.sound_bursts.push(sound_burst(&mut w.rng, rounds as i32, pos));
    }
    rounds
}

/// The sound burst ctor 0x672540(count, pos): lead-in period `(rand() & 3)·8 + 8`, position in sub-tile units.
pub fn sound_burst(rng: &mut crate::rng::GameRng, count: i32, pos: Pos) -> super::SoundBurst {
    let period = ((rng.next() & 3) * 8 + 8) as i32;
    super::SoundBurst {
        done: false,
        count,
        phase: 0,
        timer: 0,
        period,
        x: i32::from(pos.x) * 0x60 + i32::from(pos.sx),
        y: i32::from(pos.y) * 0x60 + i32::from(pos.sy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_and_rounds() {
        assert_eq!(strength_base(None, 0), 0x89);
        assert_eq!(strength_base(Some(10), 0x20), 0x7D);
        assert_eq!(strength_base(Some(3), 0x40), 0x53);
        // m = 0x69 * 50 / 100 + 40 = 92
        assert!(attacker_wins(0x69, 40, 50, 92 + 39));
        assert!(!attacker_wins(0x69, 40, 50, 92 + 40));
        // m below 1 counts as 1: everything below att wins
        assert!(!attacker_wins(-300, 0, 100, 0));
        assert!(violent(0x18) && violent(0x1A) && !violent(0x16) && !violent(0x10));
        assert_eq!(stance_threshold(2, true), Some(50));
        assert_eq!(stance_threshold(2, false), Some(200));
        assert_eq!(stance_threshold(5, false), None);
    }

    /// The sound burst ctor 0x672540 against the emulator (EmuCall, `@this`, the position written as 3 shorts,
    /// the seed at 0x9008E4): (count, x, y, sx, sy, seed) -> (period +0x10, x +0x14, y +0x18, seed after).
    #[test]
    fn sound_burst_golden() {
        let cases: [(i32, i16, i16, i8, i8, u32, i32, i32, i32, u32); 4] = [
            (5, 0x2A, 0x31, 0x3C, 0x1E, 0x3039, 8, 4092, 4734, -1650445800i32 as u32),
            (1, 5, 7, -16, -128, 1, 16, 464, 544, 2745024),
            (3, 0xC7, 0x9F, 0, 0x7F, 0xDEADBEEF, 16, 19104, 15391, -945693194i32 as u32),
            (2, 0, 0, 0, 0, 0x7FFF_FFFF, 32, 0, 0, -2145166650i32 as u32),
        ];
        for (count, x, y, sx, sy, seed, period, ex, ey, after) in cases {
            let mut rng = crate::rng::GameRng::new(seed);
            let b = sound_burst(&mut rng, count, Pos { x, y, sx, sy });
            assert_eq!((b.count, b.phase, b.timer, b.period, b.x, b.y), (count, 0, 0, period, ex, ey));
            assert_eq!(rng.seed, after);
        }
    }
}
