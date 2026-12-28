// SPDX-License-Identifier: GPL-3.0-or-later
//! The informer respawn (type 0x24, game list `+0x144`): `Type24_spawn` 0x663480, run by `Type24_week` 0x6633F0
//! when an informer is due ([`crate::population::type24_week`]). Spec: docs/systems/population.md.
//!
//! 0x663480: marks the `+0x94` "mode" of every informer in list `+0x144` (a 3-byte local table), picks the first
//! unused mode of 0..2 (3 when all are used), `new` 0xB0 bytes + `Person24_ctor` 0x630B30, calls vtable `+0xFC`
//! = `Person24_init` 0x630C50(mode), then `+0x99 = rand() % 3 + 1` (game RNG), and appends the object to
//! `+0x144` (`List_add_unique` 0x6713B0).
//!
//! `Person24_init` 0x630C50 (verified, emulator golden below): `Civilian_init` 0x5D1FB0 (person type 0x24); `+0x90`
//! = 0; the route object's (`+0x54`) byte `+0x10` = 0 and bit 4 of its `+0x0C` cleared; `Person24_pick_waypoints`
//! 0x631190 (one game draw); `+0x94` = mode; hostility to every gang = 0x40 (vtable `+0x68` 0x5A2C50, no attitude
//! update for kind 0x24); fear by mode (0x5A42E0, clamped, no attitude update): mode 0 → 60 A0 80 A0, mode 1 →
//! 80 60 A0 80, mode 2 → A0 80 60 60, other modes keep `Civilian_init`'s fear. The attitude stays the one
//! `Civilian_init` computed.

use crate::objects_week::T24_ORDER;
use crate::person::civilian_init;
use crate::rng::GameRng;
use crate::world::{Class, GameList, ObjData, ObjId, World};
use formats::save::objects::Pos;

/// `Pos_ctor` 0x606340: (−1, −1, 0x30, 0x30).
pub const NO_POS: Pos = Pos { x: -1, y: -1, f_4: 0x30, f_5: 0x30 };

/// `Person24_pick_waypoints` 0x631190: `doors[g]` = gang g's HQ door (`Map_tile_at`(gang `+0x2D0`, `+0x2D2`) tile
/// `+0x56`, 6 bytes), `None` when the gang's boss is dead (`+0x24 & 0x38000000 == 0x10000000`), its HQ x is −1,
/// or the tile's `+0x56` is −1. One game draw `r = rand() & 0x1F`; gang g's door goes to way-point
/// `T24_ORDER[r % 24][g]` (the 32 × 4 table repeats rows 0..7 as 24..31), a missing door stores [`NO_POS`] there.
pub fn pick_waypoints(doors: [Option<Pos>; 4], rng: &mut GameRng) -> [Pos; 4] {
    let r = (rng.next() & 0x1F) as usize;
    let row = T24_ORDER[r % 24];
    let mut out = [NO_POS; 4];
    for g in 0..4 {
        out[usize::from(row[g])] = doors[g].clone().unwrap_or(NO_POS);
    }
    out
}

/// 0x663480's mode choice: the first of 0, 1, 2 that no informer in the list has as `+0x94`, else 3.
/// Not reachable: a mode of 3 would set the saved SEH link byte `[EBP - 0xC]` (0x6634EB) and more would hit the
/// frame, but `Type24_week` 0x6633F0 spawns only while the list `+0x144` has fewer than 3 informers, so the
/// first free mode is always 0..2 (`+0x94` = the mode, `Person24_init`; a loaded informer keeps its saved mode) (run 48 C).
pub fn spawn_mode(used: impl IntoIterator<Item = u32>) -> u32 {
    let mut seen = [false; 3];
    for m in used {
        if let Some(s) = seen.get_mut(m as usize) {
            *s = true;
        }
    }
    seen.iter().position(|&s| !s).map_or(3, |p| p as u32)
}

/// The fear bytes `+0x1C..+0x1F` `Person24_init` sets for `mode` (`None`: unchanged).
pub fn mode_fear(mode: u32) -> Option<[u8; 4]> {
    match mode {
        0 => Some([0x60, 0xA0, 0x80, 0xA0]),
        1 => Some([0x80, 0x60, 0xA0, 0x80]),
        2 => Some([0xA0, 0x80, 0x60, 0x60]),
        _ => None,
    }
}

/// The 6 bytes at `+0x56` of the saved tile at (x, y): kind-2/4 tiles hold the HQ door there (`rec_56`).
/// Other tile kinds keep other fields at `+0x56` (the original reads them all the same); `None` here. Not reached:
/// every HQ tile `+0x2D0` of a gang in play in 517 saves (1 280) is kind 2 (run 49 d6 probe).
fn tile_door(w: &World, x: i16, y: i16) -> Option<Pos> {
    use formats::save::city::TileBody;
    let t = crate::gang_ai_recruit::saved_tile(w, i32::from(x), i32::from(y))?;
    match &t.body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => {
            let p = Pos { x: k2.rec_56.a as i16, y: k2.rec_56.b as i16, f_4: k2.rec_56.c, f_5: k2.rec_56.d };
            (p.x != -1).then_some(p)
        }
        _ => None,
    }
}

/// The four doors 0x631190 reads from the World (gang slots 0..3).
pub fn hq_doors(w: &World) -> [Option<Pos>; 4] {
    std::array::from_fn(|g| {
        if g >= w.gangs.len() {
            return None;
        }
        let d = crate::week::gang_data(w, g);
        let boss = &d.base.base.base.base;
        if boss.bits_24b == 2 || d.pos_2d0.x == -1 {
            return None;
        }
        tile_door(w, d.pos_2d0.x, d.pos_2d0.y)
    })
}

impl World {
    /// `Type24_spawn` 0x663480 on the World: one new informer appended to game list `+0x144`. `None` without the
    /// data-file tables; the RNG is untouched then.
    ///
    /// Draws: `Civilian_init` (person type 0x24), one for the way-points, one for `+0x99`.
    /// The Civilian ctor defaults, the new route and the body / sex / name-group bits are those of
    /// [`World::create_civilians`] (run 50 d4: the ctor chain 0x630B30 → 0x5D1D20 and the init 0x630C50 →
    /// `Civilian_init`); run 50 d6: every other saved field is the constructed object's
    /// ([`crate::world::ctor_civilian`], was a template copy). The route object's `+0x0C` bit 4 / `+0x10` that
    /// `Person24_init` clears are the route head's saved `bits_0c` / `f_10`; the new route (`tick::people::new_order`,
    /// `Order_ctor` 0x568670) already has both 0, so the clears change nothing (run 51 d).
    pub fn spawn_informer(&mut self) -> Option<ObjId> {
        let (mut kit, assets) = (self.person_kit()?, self.assets.clone()?);
        // run 50 d6: `Person24_ctor` 0x630B30 = `Civilian_ctor` + its own fields (`+0x98` = 1, `+0x9A` = 0, the four
        // way-point Pos): a freshly constructed object instead of a template copy (`crate::world::ctor_civilian`)
        let scenario = matches!(self.layout, formats::save::header::Layout::Scenario);
        let template = formats::save::objects::person::Type24 {
            base: crate::world::ctor_civilian(self.layout),
            f_90: 0,
            f_94: 0,
            f_98: 1,
            pos_a: NO_POS,
            pos_b: NO_POS,
            pos_c: NO_POS,
            pos_d: NO_POS,
            f_9a: formats::save::objects::SaveOnly(if scenario { None } else { Some(0) }),
        };
        let used: Vec<u32> = self
            .lists
            .t24
            .iter()
            .filter_map(|&o| match &self.obj(o).data {
                ObjData::T24(p) => Some(p.f_94),
                _ => None,
            })
            .collect();
        let mode = spawn_mode(used);
        let doors = hq_doors(self);
        let views = assets.views();
        let ci = civilian_init(&mut kit.person_world(&views), 0x24, &mut self.rng);
        self.store_person_kit(&kit);
        let way = pick_waypoints(doors, &mut self.rng);
        let level = (self.rng.next() % 3 + 1) as u32;

        let mut p = template;
        let c = &mut p.base;
        let a = &mut c.base.base;
        a.base.kind = 0x24;
        a.base.f_0c = ci.sprite as u16;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        let (px, py) = ci.pos.unwrap_or((-1, -1));
        a.base.pos.x = px;
        a.base.pos.y = py;
        a.base.pos.f_4 = 0x30;
        a.base.pos.f_5 = 0x30;
        a.tick_counter = ci.actor.b44;
        a.hostility = crate::gang_slots::GangBytes::from_le_bytes([0x40; 4]);
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(mode_fear(mode).unwrap_or(ci.fear));
        a.attitude = crate::gang_slots::GangBytes::from_le_bytes(ci.attitude);
        a.face = ci.actor.face.0;
        a.face_part = ci.actor.face.1;
        a.game_id = ci.actor.id as u32;
        let (hx, hy) = ci.home.unwrap_or((-1, -1));
        a.f_3e = crate::map_size::coord_of(hx);
        a.f_3f = crate::map_size::coord_of(hy);
        c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
        c.f_60 = ci.facing;
        c.street_kind = if ci.pos.is_some() { 0x29 } else { 0x36 };
        // run 50 d4: `Person24_ctor` 0x630B30 starts with `Civilian_ctor` 0x5D1D20 and the init vt `+0xFC` (0x630C50)
        // runs `Civilian_init` 0x5D1FB0 (with `Person_init`'s new empty route): the same defaults as the weekly
        // civilians ([`World::create_civilians`]) instead of the template's. Run 50 c2: emulator case `inf`
        // (tests/run50c2_week_cases.rs, `Type24_spawn` 0x663480 inside `Week_end` of Week 25.011): every saved field
        // of the new informer and the rest of the save equal the original's
        c.base.base.base.f_10 = 0;
        c.base.base.base.f_11 = 0;
        c.base.base.f_4c = 0;
        c.base.anim = 0;
        c.bits_64 = crate::tick::people::flags64_to_saved(0x80018);
        c.base.base.bits_24b = 0;
        let mut serial = self.order_serial;
        c.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut serial), steps: vec![] });
        self.order_serial = serial;
        crate::new_city::populate::set_body_flags(&mut c.base.base, crate::new_game::sex_group_index(self.layout), ci.body, ci.actor.flags);
        // +0x90 = 0 (low 16 bits), +0x99 = level (bits 16..23); +0x94 mode; ctor: +0x98 = 1, +0x9A = 0.
        p.f_90 = level << 16;
        p.f_94 = mode;
        p.f_98 = 1;
        p.f_9a = formats::save::objects::SaveOnly(p.f_9a.0.map(|_| 0));
        [p.pos_a, p.pos_b, p.pos_c, p.pos_d] = way;
        let id = self.add_object(Class::T24, ObjData::T24(Box::new(p)), None);
        self.list_add_unique(GameList::T24, id);
        Some(id)
    }
}

// ------------------------------------------------------------------------------------------------------------
// Selling information: the informer view of the organiser's Gangs page (run 12, re/notes/run12_diplo_handover.md)
// ------------------------------------------------------------------------------------------------------------

/// The "gang" of the unattached hoods in the informer functions (type 0x1D on game lists `+0x124`, then `+0x64`;
/// the original's gang slot 4). Run 82 z: [`crate::gang_slots::MAX_GANGS`], so it never meets a gang of a game of
/// more than four gangs; the original's five-slot arrays (the organiser's Gangs page tab 4, the informer's
/// `+0x9C[4]`) map their slot 4 to it ([`slot_gang`]).
pub const UNATTACHED: usize = crate::gang_slots::MAX_GANGS;

/// The informer slots: the original's five (gangs 0..3, then the unattached hoods) and, Fan, more than four gangs
/// (run 82 ac), gangs 4..7 after them (slots 5..8, as the Gangs page's tabs).
pub const SLOTS: usize = crate::gang_slots::MAX_GANGS + 1;

/// The gang of informer slot `slot`: slot 4 is [`UNATTACHED`], slots 5..8 gangs 4..7, the others the gang itself.
pub fn slot_gang(slot: usize) -> usize {
    match slot {
        4 => UNATTACHED,
        5..SLOTS => slot - 1,
        _ => slot,
    }
}

/// The informer slot of gang `g` ([`UNATTACHED`]: 4); the inverse of [`slot_gang`].
pub fn gang_slot(g: usize) -> usize {
    match g {
        UNATTACHED => 4,
        4..UNATTACHED => g + 1,
        _ => g,
    }
}

/// Whether gang `me` knows the hood (`+0x84` bit `8 + me`, the `1 << me` switch of 0x74FE30 / 0x631830; gangs 4..7
/// of a game of more gangs: [`crate::gang_bits::hood_knows`]).
pub fn known_by(w: &World, id: ObjId, me: usize) -> bool {
    if me >= 4 {
        return crate::gang_bits::hood_knows(w, id, me);
    }
    w.obj(id).data.hood_base().is_some_and(|h| (h.flags >> 8) & 0xF & (1 << me) != 0)
}

/// 0x631830 / 0x632940 / 0x631FC0 count, price and reveal the same people. They stop after
/// the second lieutenant list (+0x11C). The Gangs page also lists the business runners (+0x1BC).
/// For [`UNATTACHED`] both visit the type-0x1D hoods of game lists +0x124 then +0x64.
fn offer_members(w: &World, g: usize) -> Vec<ObjId> {
    if g == UNATTACHED {
        let kind = |id: ObjId| w.obj(id).data.entity().map_or(0, |e| e.kind);
        return w.lists.mixed_a.iter().chain(&w.lists.hoods).copied().filter(|&id| kind(id) == 0x1D).collect();
    }
    let Some(boss) = w.gangs.get(g).map(|x| x.boss) else { return Vec::new() };
    let go = w.obj(boss);
    let mut all: Vec<ObjId> = go.child_list("hoods_a").iter().chain(go.child_list("hoods_b")).copied().collect();
    for field in ["t1f_a", "t1f_b"] {
        for &l in go.child_list(field) {
            let lo = w.obj(l);
            all.push(l);
            all.extend(lo.child_list("hoods"));
            all.extend(lo.child_list("hoods_a"));
            if field == "t1f_a" {
                all.extend(lo.child_list("hoods_b")); // +0x1E0 only on the first list
            }
            for &c in lo.child_list("type1c") {
                all.push(c);
                all.extend(w.obj(c).child_list("hoods"));
            }
        }
    }
    all
}

/// 0x74FE30 continues at 0x75064D with the gang's own business runners and their crews.
pub fn gang_walk(w: &World, g: usize) -> Vec<ObjId> {
    let mut all = offer_members(w, g);
    let Some(boss) = w.gangs.get(g).map(|x| x.boss) else { return all };
    for &c in w.obj(boss).child_list("t1c") {
        all.push(c);
        all.extend(w.obj(c).child_list("hoods"));
    }
    all
}

/// 0x74FE30: the members of gang `g` (or the unattached hoods, `g` = [`UNATTACHED`]) that gang `me` knows, walk order.
pub fn known_members(w: &World, g: usize, me: usize) -> Vec<ObjId> {
    gang_walk(w, g).into_iter().filter(|&id| known_by(w, id, me)).collect()
}

/// 0x631830: how many members of gang `g` ([`UNATTACHED`]: unattached) gang `me` does not know.
pub fn unknown_count(w: &World, g: usize, me: usize) -> i32 {
    offer_members(w, g).into_iter().filter(|&id| !known_by(w, id, me)).count() as i32
}

/// 0x6317B0's rule for one gang: with `unknown` hoods not known, the informer of level `+0x99` knows `level`
/// of them (9 or more unknown), `level >> 1` (4..7), else 0 (0..3 and, as the original's compares read, 8).
pub fn knows_of(unknown: i32, level: u8) -> i32 {
    if unknown >= 9 {
        i32::from(level)
    } else if (4..=7).contains(&unknown) {
        i32::from(level >> 1)
    } else {
        0
    }
}

/// The informer's level `+0x99` (bits 16..23 of the saved `+0x90` word; 0 is loaded as 1).
pub fn level(w: &World, inf: ObjId) -> u8 {
    match &w.obj(inf).data {
        ObjData::T24(p) => ((p.f_90 >> 16) as u8).max(1),
        _ => 0,
    }
}

/// Whether the informer sold this week (`+0x9A`; the week resets it, 0x631130).
pub fn sold(w: &World, inf: ObjId) -> bool {
    matches!(&w.obj(inf).data, ObjData::T24(p) if p.f_9a.0.unwrap_or(0) != 0)
}

/// 0x6317B0 (informer `+0x9C[g]`): how many hoods of each informer slot 0..4 ([`slot_gang`]) the informer can tell gang `me` about.
/// The player's own slot stays 0 (the original leaves it untouched). Slots 5..8 (gangs 4..7, run 82 ac): only
/// in a game of more than four gangs, 0 otherwise.
pub fn knowledge(w: &World, inf: ObjId, me: usize) -> [i32; SLOTS] {
    let lv = level(w, inf);
    std::array::from_fn(|k| {
        if slot_gang(k) == me || (k > 4 && !crate::gang_bits::is_wide(w, slot_gang(k))) {
            0
        } else {
            knows_of(unknown_count(w, slot_gang(k), me), lv)
        }
    })
}

/// 0x632940: the summed intelligence (`+0x80`) of the first `n` members of gang `g` that `me` does not know.
pub fn price_base(w: &World, g: usize, me: usize, n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    offer_members(w, g)
        .into_iter()
        .filter(|&id| !known_by(w, id, me))
        .take(n.max(0) as usize)
        .map(|id| i32::from(w.obj(id).data.hood_base().map_or(0, |h| h.intelligence)))
        .sum()
}

/// 0x631F40's scaling of [`price_base`] `s` by the informer's mood towards gang `me`:
/// `m = (hostility − fear + 256) >> 1`; `m <= 80`: `s >> 2`, `m <= 111`: `(s >> 2) + (s >> 3)`, else `(s >> 2) * 2`.
pub fn price_scale(s: i32, hostility: u8, fear: u8) -> i32 {
    let m = (i32::from(hostility) - i32::from(fear) + 0x100) >> 1;
    let q = s >> 2;
    if m < 0x51 {
        q
    } else if m < 0x70 {
        (s >> 3) + q
    } else {
        q * 2
    }
}

/// 0x631F40: the informer's price for what he knows of gang `g` (`knows` = his [`knowledge`] of it), for gang `me`.
pub fn price(w: &World, inf: ObjId, g: usize, me: usize, knows: i32) -> i32 {
    let (h, f) = w.obj(inf).data.actor().map_or((0, 0), |a| {
        // run 82 z: a gang past the fourth in a game of more gangs reads its own bytes
        let m = if me < w.gang_bytes() { me } else { me.min(3) };
        (a.hostility[m], a.fear[m])
    });
    price_scale(price_base(w, g, me, knows), h, f)
}

/// 0x631FC0: gang `me` gets to know the first `n` members of gang `g` it does not know (`HoodBase_mark_known`
/// 0x4615A0). Returns how many were marked. Like the original, `n` = 0 marks every unknown member (its counter
/// never equals 0); Accept only calls it for ticked gangs.
pub fn reveal(w: &mut World, g: usize, me: usize, n: i32) -> i32 {
    let ids: Vec<ObjId> = offer_members(w, g).into_iter().filter(|&id| !known_by(w, id, me)).collect();
    let mut k = 0;
    for id in ids {
        if me >= 4 {
            crate::gang_bits::hood_mark(w, id, me);
        } else if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(id).data) {
            h.flags |= 0x100 << me;
        }
        k += 1;
        if k == n {
            break;
        }
    }
    k
}

/// The store side of 0x751230: 0x6317B0 writes each listed informer's `+0x9C[g]` ([`knowledge`]) for gang `me`
/// (`me`'s own slot keeps its old value) into [`World::informer_knows`], which Obtain Info's informer branch reads.
/// The front end does not call it (the organiser computes the offer without storing it; the original stores it
/// in `Organiser_open_headers` 0x5FD8A0 → 0x751230). Decided (run 49 d7): nothing reachable reads the stored values,
/// the only reader is Obtain Info's informer branch, which is latent (`gang_ai_handlers7::informer_offers`, run 49 c).
pub fn store_knowledge(w: &mut World, me: usize) {
    for inf in available(w) {
        let k = knowledge(w, inf, me);
        let e = w.informer_knows.entry(inf).or_insert([0; 5]);
        for g in (0..5).filter(|&g| g != me) {
            e[g] = k[g];
        }
    }
}

/// 0x751230: the informers who have not sold this week (`+0x9A` = 0), game list `+0x144` order.
pub fn available(w: &World) -> Vec<ObjId> {
    w.lists.t24.iter().copied().filter(|&id| matches!(w.obj(id).data, ObjData::T24(_)) && !sold(w, id)).collect()
}

/// The world part of Accept (0x751820): reveal what the informer knows of each ticked informer slot ([`slot_gang`]), take `price` from
/// the player's gang cash (`+0x514`; no check here, the button is disabled when the cash is short) and mark every
/// listed informer as sold this week (`+0x9A` = 1). `knows` is the informer's [`knowledge`] computed when the view
/// was built (the original's `+0x9C`).
pub fn buy(w: &mut World, listed: &[ObjId], knows: [i32; SLOTS], ticked: [bool; SLOTS], me: usize, price: i32) {
    for k in 0..SLOTS {
        if ticked[k] {
            reveal(w, slot_gang(k), me, knows[k]);
        }
    }
    let gang = crate::week::gang_data_mut(w, me);
    gang.cash = (gang.cash as i32).wrapping_sub(price) as u32;
    for &id in listed {
        if let ObjData::T24(p) = &mut w.obj_mut(id).data {
            p.f_9a.0 = Some(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #259. Seven unknown hoods and one unknown business runner. Counting the runner
    /// makes eight and removes the offer at 0x6317B0. The Gangs page still needs him.
    #[test]
    fn informer_skips_the_gangs_business_runner() {
        use crate::world::ChildList;
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped: needs the game's files");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let gang = w.gangs[1].boss;
        let runner = w.objects.iter().position(|o| o.class == Class::T1C).map(|i| ObjId(i as u32)).unwrap();
        let pool: Vec<_> = w.objects.iter().enumerate().filter(|(_, o)| o.class == Class::Hood)
            .take(7).map(|(i, _)| ObjId(i as u32)).collect();
        assert_eq!(pool.len(), 7);
        // Isolate just the two lists for this check.
        w.obj_mut(gang).children = vec![
            ChildList { field: "hoods_a", ids: pool.clone() },
            ChildList { field: "t1c", ids: vec![runner] },
        ];
        w.obj_mut(runner).children.clear();
        for &id in pool.iter().chain([&runner]) {
            let h = crate::actions::hb_mut(&mut w.obj_mut(id).data).unwrap();
            h.flags &= !0x100;
            h.intelligence = 20;
        }
        let n = unknown_count(&w, 1, 0);
        assert_eq!(n, 7);
        assert_eq!(knows_of(n, 2), 1);
        assert_eq!(price_base(&w, 1, 0, 1), 20);
        assert_eq!(reveal(&mut w, 1, 0, 1), 1);
        assert!(known_by(&w, pool[0], 0));
        assert_eq!(price_base(&w, 1, 0, 7), 6 * 20);
        assert_eq!(reveal(&mut w, 1, 0, 0), 6);
        assert!(!known_by(&w, runner, 0));
        assert!(gang_walk(&w, 1).contains(&runner));

        // Both walks visit +0x1E0 only for lieutenants in the first list.
        let lt = w.obj(w.gangs[0].boss).child_list("t1f_a")[0];
        w.obj_mut(lt).children = vec![ChildList { field: "hoods_b", ids: vec![pool[0]] }];
        for (field, expected) in [("t1f_a", vec![lt, pool[0]]), ("t1f_b", vec![lt])] {
            w.obj_mut(gang).children = vec![ChildList { field, ids: vec![lt] }];
            assert_eq!(offer_members(&w, 1), expected);
            assert_eq!(gang_walk(&w, 1), expected);
        }
    }

    /// 0x6317B0 thresholds and 0x631F40 scaling (code-read).
    #[test]
    fn informer_knowledge_and_price_rules() {
        assert_eq!([0, 3, 4, 7, 8, 9, 20].map(|u| knows_of(u, 3)), [0, 0, 1, 1, 0, 3, 3]);
        assert_eq!(price_scale(100, 0, 0xFF), 25); // m = 0
        assert_eq!(price_scale(100, 0x40, 0x40), 50); // m = 128
        assert_eq!(price_scale(100, 0x00, 0x40), 37); // m = 96: 25 + 12
        assert_eq!(price_scale(100, 0x00, 0x60), 25); // m = 80
    }

    fn le(words: [i32; 6]) -> [Pos; 4] {
        let b: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        std::array::from_fn(|k| {
            let s = &b[6 * k..6 * k + 6];
            Pos { x: i16::from_le_bytes([s[0], s[1]]), y: i16::from_le_bytes([s[2], s[3]]), f_4: s[4], f_5: s[5] }
        })
    }

    /// Golden values: the original `Person24_init` 0x630C50 in the emulator (EmuCall, `Civilian_init` stubbed) on
    /// a fake informer with a fake game: gang g's HQ at (5g, 0) in block g, its tile `+0x56` = (0x11(g+1),
    /// 0x22+g, 0x40+g, 0x50+g); `dead` = gangs with `+0x24 & 0x38000000 == 0x10000000`, `nohq` = HQ x = −1.
    /// Read back: `+0x76..+0x8D` as six u32, fear `+0x1C`, game seed after.
    #[test]
    fn golden_person24_init() {
        type Case = (u32, u32, u8, u8, [i32; 6], i32, i32);
        let cases: [Case; 5] = [
            (12345, 0, 4, 8, [2228241, 2248768, 1363214371, -1, -53200, 808517631], -1602183072, -1650445800),
            (999, 1, 0, 0, [2228241, 3362880, 1380057124, 2424900, 2249539, 1363214371], -2136973184, 216329998),
            (4242, 2, 0, 0, [2228241, 4476992, 1396899877, 2293794, 3363137, 1380057124], 1616937120, 910374157),
            (77, 3, 1, 0, [-1, 3354672, 1380057124, 2293794, 4477249, 1396899877], 0, 19010012),
            (31337, 0, 0, 0, [2228241, 3362880, 1380057124, 2424900, 2249539, 1363214371], -1602183072, -1880878200),
        ];
        for (seed, mode, dead, nohq, slots, fear, after) in cases {
            let doors: [Option<Pos>; 4] = std::array::from_fn(|g| {
                (dead >> g & 1 == 0 && nohq >> g & 1 == 0).then_some(Pos {
                    x: 0x11 * (g as i16 + 1),
                    y: 0x22 + g as i16,
                    f_4: 0x40 + g as u8,
                    f_5: 0x50 + g as u8,
                })
            });
            let mut rng = GameRng::new(seed);
            assert_eq!(pick_waypoints(doors, &mut rng), le(slots), "seed {seed}");
            assert_eq!(rng.seed as i32, after, "seed {seed}");
            // Civilian_init stubbed: the fake object's fear bytes were 0.
            assert_eq!(mode_fear(mode).unwrap_or([0; 4]), fear.to_le_bytes(), "seed {seed}");
        }
    }

    #[test]
    fn modes() {
        assert_eq!(spawn_mode([]), 0);
        assert_eq!(spawn_mode([0, 2]), 1);
        assert_eq!(spawn_mode([1, 0]), 2);
        assert_eq!(spawn_mode([0, 1, 2]), 3);
        assert_eq!(spawn_mode([7]), 0);
    }
}
