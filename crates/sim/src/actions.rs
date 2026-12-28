// SPDX-License-Identifier: GPL-3.0-or-later
//! Organiser actions: what the planning screen's buttons do to the game (docs/systems/actions.md).
//!
//! The original keeps every player action of the organiser in one module (0x67C300..0x688440): for each action a
//! "local" function changes the game directly, and in a network game a message of the same kind is sent instead
//! and applied by the network dispatcher `OrgMsg_apply` 0x687630 (message kinds 1–0x2F, listed in actions.md).
//! The functions here are the game-state part of those actions, as pure functions on [`World`]; the page state of
//! the organiser (selected slot, pressed buttons, the "Do you really want to sack …" boxes) stays in the front end.
//!
//! People move between object lists here (the World keeps them as child lists of their owner): a gang's
//! accountant (`t1a`, gang `+0x488`), lawyer (`t1b`, `+0x48C`), lieutenants (`t1f_a` `+0xFC`, `t1f_b` `+0x11C`),
//! gangster pool (`hoods_a` `+0x13C`, `hoods_b` `+0x15C`), business runners (`t1c` `+0x1BC`) and candidates
//! (`any` `+0x27C`); a lieutenant's squad (`hoods_a` `+0x1A0`, `hoods_b` `+0x1E0`, gangsters `type1c` `+0x1C0`,
//! hoods `+0x114` = `hoods`); the people for hire (game list `+0x124`, [`GameList::MixedA`]).
//! A change of class (hood → lieutenant and back) makes a new object, as the original does (`new` + copy + delete).

use crate::hoods::{self, Abilities, HoodClass, WageInputs};
use crate::world::{ChildList, Class, GameList, ObjData, ObjId, World};
use formats::save::objects::person::{Civilian, Gang, Hood, HoodBase, Type1C, Type1F};
use formats::save::objects::vehicle::Garage;
use formats::save::objects::{BitGrid, Blob};

// ---------------------------------------------------------------------------------------------------------------
// Field access

pub(crate) fn hb_mut(d: &mut ObjData) -> Option<&mut HoodBase> {
    use ObjData::*;
    Some(match d {
        T1A(p) => &mut p.base,
        T1B(p) => &mut p.base,
        T1C(p) => &mut p.base.base,
        Hood(p) => &mut p.base,
        Gang(p) => &mut p.base,
        T1F(p) => &mut p.base.base.base,
        _ => return None,
    })
}

fn civ_mut(d: &mut ObjData) -> Option<&mut Civilian> {
    hb_mut(d).map(|h| &mut h.base)
}

/// The type 0x1D part of a hood, gangster (0x1C) or lieutenant (0x1F).
fn hood_part(d: &ObjData) -> Option<&Hood> {
    match d {
        ObjData::Hood(p) => Some(p),
        ObjData::T1C(p) => Some(&p.base),
        ObjData::T1F(p) => Some(&p.base.base),
        _ => None,
    }
}

pub fn hood_part_mut(d: &mut ObjData) -> Option<&mut Hood> {
    match d {
        ObjData::Hood(p) => Some(p),
        ObjData::T1C(p) => Some(&mut p.base),
        ObjData::T1F(p) => Some(&mut p.base.base),
        _ => None,
    }
}

fn gang(w: &World, g: ObjId) -> &Gang {
    match &w.obj(g).data {
        ObjData::Gang(p) => p,
        _ => panic!("not a gang object"),
    }
}

fn gang_mut(w: &mut World, g: ObjId) -> &mut Gang {
    match &mut w.obj_mut(g).data {
        ObjData::Gang(p) => p,
        _ => panic!("not a gang object"),
    }
}

/// The gang's index (gang `+0xF8`, 0–3).
pub fn gang_index(w: &World, g: ObjId) -> u8 {
    gang(w, g).gang_index
}

/// The gang object of player slot `i` (game `+0x1FC + 4i`; the local player's is game `+0x210`).
pub fn gang_of_player(w: &World, i: usize) -> ObjId {
    w.gangs[i].boss
}

/// The gang a person belongs to: the gang object at the top of his owner chain.
pub fn gang_of(w: &World, id: ObjId) -> Option<ObjId> {
    let mut o = w.obj(id).owner;
    while let Some((p, _)) = o {
        if w.obj(p).class == Class::Gang {
            return Some(p);
        }
        o = w.obj(p).owner;
    }
    None
}

/// The original's "nothing for g > 3" ([`World::gang_bytes`] = 4 in a game of up to four gangs).
fn byte_add(word: &mut crate::gang_slots::GangBytes, g: u8, delta: i32, gangs: usize) {
    if usize::from(g) >= gangs {
        return;
    }
    let b = &mut word[g as usize];
    *b = (i32::from(*b) + delta).clamp(0, 255) as u8;
}

/// `Actor_change_hostility` 0x5A2B10 (vtable `+0x6C`): hostility byte `+0x18 + g` += delta, clamped to 0..255;
/// nothing for g > 3. (For an Actor of type 0x0F the original also refreshes the block values, 0x664E10/0x555C10.)
pub fn change_hostility(w: &mut World, id: ObjId, g: u8, delta: i32) {
    let n = w.gang_bytes();
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        byte_add(&mut a.hostility, g, delta, n);
    }
}

/// `Actor_change_fear` 0x5A2BB0: fear byte `+0x1C + g` += delta, clamped to 0..255.
pub fn change_fear(w: &mut World, id: ObjId, g: u8, delta: i32) {
    let n = w.gang_bytes();
    if let Some(c) = civ_mut(&mut w.obj_mut(id).data) {
        byte_add(&mut c.base.base.fear, g, delta, n);
    }
}

/// `Hood_change_loyalty` 0x463400: loyalty `+0x9C` += delta, clamped to 0..255.
pub fn change_loyalty(w: &mut World, id: ObjId, delta: i32) {
    if let Some(h) = hb_mut(&mut w.obj_mut(id).data) {
        h.loyalty = (i32::from(h.loyalty) + delta).clamp(0, 255) as u8;
    }
}

/// The people `Gang_change_loyalty_all` 0x6D40A0 walks, in its order: accountant, lawyer, then per lieutenant
/// (`+0xFC`, then `+0x11C`) the lieutenant, his `+0x1A0`, `+0x1E0` hoods, his gangsters `+0x1C0` each followed by
/// the gangster's `+0x114` hoods; then the gang's `+0x13C`, `+0x15C` hoods and `+0x1BC` gangsters (the same lists
/// as the wage bill, `hoods::wage_bill`).
pub fn loyalty_members(w: &World, g: ObjId) -> Vec<ObjId> {
    let go = w.obj(g);
    let mut out: Vec<ObjId> = go.child_list("t1a").iter().chain(go.child_list("t1b")).copied().collect();
    for field in ["t1f_a", "t1f_b"] {
        for &l in go.child_list(field) {
            let lo = w.obj(l);
            out.push(l);
            out.extend(lo.child_list("hoods_a"));
            out.extend(lo.child_list("hoods_b"));
            for &c in lo.child_list("type1c") {
                out.push(c);
                out.extend(w.obj(c).child_list("hoods"));
            }
        }
    }
    out.extend(go.child_list("hoods_a"));
    out.extend(go.child_list("hoods_b"));
    out.extend(go.child_list("t1c"));
    out
}

/// `Gang_change_loyalty_all` 0x6D40A0: loyalty += delta for every person of [`loyalty_members`].
pub fn change_loyalty_all(w: &mut World, g: ObjId, delta: i32) {
    for id in loyalty_members(w, g) {
        change_loyalty(w, id, delta);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// List moves

/// Takes `id` out of its owner's child list and out of the game lists of people (owner = none).
pub fn detach(w: &mut World, id: ObjId) {
    if let Some((o, field)) = w.obj(id).owner {
        if let Some(c) = w.obj_mut(o).children.iter_mut().find(|c| c.field == field) {
            c.ids.retain(|&x| x != id);
        }
    }
    w.obj_mut(id).owner = None;
    for l in [GameList::MixedA, GameList::MixedB, GameList::Hoods] {
        w.list_remove(l, id);
    }
}

/// Appends `id` to the child list `field` of `owner` unless it is there (the game's `List_add_unique`).
pub fn attach(w: &mut World, id: ObjId, owner: ObjId, field: &'static str) {
    detach(w, id);
    let o = w.obj_mut(owner);
    match o.children.iter_mut().find(|c| c.field == field) {
        Some(c) => {
            if !c.ids.contains(&id) {
                c.ids.push(id);
            }
        }
        None => o.children.push(ChildList { field, ids: vec![id] }),
    }
    w.obj_mut(id).owner = Some((owner, field));
}

fn in_list(w: &World, owner: ObjId, field: &str, id: ObjId) -> bool {
    w.obj(owner).child_list(field).contains(&id)
}

fn life_state(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.life_state().unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------------------------
// Wages, attitudes

/// `Hood_set_wage` 0x4633B0: the wage paid `+0x7E` (the organiser's pay buttons; message kinds 0xB, 0xC, 0x23,
/// 0x2A, 0x2B). Returns false when the object is not a hood class.
pub fn set_wage(w: &mut World, id: ObjId, wage: i16) -> bool {
    match hb_mut(&mut w.obj_mut(id).data) {
        Some(h) => {
            h.wage_paid = wage as u16;
            true
        }
        None => false,
    }
}

/// The organiser's pay +/− buttons (zones 0xA0..0xA3 in the page update 0x5E6C20): while a button is held the
/// edited wage (organiser `+0x4138`) changes by 1 per frame, kept within 0..=999; closing the editor sets it
/// with [`set_wage`]. Returns the new edited value.
pub fn pay_step(edited: i16, delta: i16) -> i16 {
    let mut v = i32::from(edited);
    for _ in 0..delta.unsigned_abs() {
        if delta > 0 && v < 999 {
            v += 1;
        } else if delta < 0 && v > 0 {
            v -= 1;
        }
    }
    v as i16
}

pub fn wage_inputs(w: &World, id: ObjId, g: u8) -> Option<WageInputs> {
    let o = w.obj(id);
    let class = HoodClass::from_type(o.class.type_id()?)?;
    let h = o.data.hood_base()?;
    let a = &h.base.base.base;
    let skills = hood_part(&o.data).map(|p| p.skills);
    // The attitude getters return zero for a gang outside the active columns (including 15, no gang).
    let gi = usize::from(g);
    let (hostility, fear) = if gi < w.gang_bytes() { (a.hostility[gi], a.fear[gi]) } else { (0, 0) };
    Some(WageInputs {
        class,
        abilities: Abilities { intelligence: h.intelligence, skills },
        hostility,
        fear,
    })
}

/// `HoodBase_set_demand` 0x460A20: wage demanded `+0x9A` = the weekly demand formula (`hoods::wage_demand`) towards
/// the person's own gang (`+0x84 & 0x1F`); 0 for a class that has no wage base.
pub fn demand_now(w: &World, id: ObjId) -> i16 {
    let Some(h) = w.obj(id).data.hood_base() else { return 0 };
    let g = (h.flags & 0x1F) as u8;
    wage_inputs(w, id, g).map_or(0, |i| demand_formula(&i))
}

/// The demand formula of 0x460A20 / 0x460870: `hoods::wage_demand`, but 0 for a class without a wage (the
/// gang object 0x1E and every other type), as a 16-bit value.
pub fn demand_formula(i: &WageInputs) -> i16 {
    if i.class == HoodClass::Boss {
        0
    } else {
        hoods::wage_demand(i) as i16
    }
}

/// 0x460870's last step: the current demand `cur` is kept unless `new` is more than 20 above it.
pub fn keep_demand(new: i16, cur: i16) -> i16 {
    if i32::from(new) <= i32::from(cur) + 20 {
        cur
    } else {
        new
    }
}

/// `+0x84` after `Gang_add_member`: gang bits 0–4 = the gang index, bit `8 + g` set ("known to gang g",
/// 0x4615A0; nothing for an index above 3).
pub fn joined_flags(f84: u32, gi: u8) -> u32 {
    let mut f = (f84 & !0x1F) | u32::from(gi & 0x1F);
    if gi < 4 {
        f |= (1u32 << gi) << 8;
    }
    f
}

/// Which gang stock a hood's weapon `+0xC4` is counted into by `Gang_add_member`: index into gang
/// `+0x32C, +0x330, +0x334, +0x338, +0x33C` (10 → 0, 9 → 1, 2 → 2, 1 → 3, 3 → 4; other kinds are not counted).
pub fn weapon_stock(weapon: u8) -> Option<usize> {
    match weapon {
        10 => Some(0),
        9 => Some(1),
        2 => Some(2),
        1 => Some(3),
        3 => Some(4),
        _ => None,
    }
}

/// `HoodBase_demand_kept` 0x460870(class): the demand formula for class `class` (base 100 for 0x1A/0x1B/0x1F,
/// 50 for 0x1C/0x1D, 0 otherwise), but the current demand `+0x9A` when the new value is not more than 20 above it.
pub fn demand_kept(w: &World, id: ObjId, class: HoodClass) -> i16 {
    let Some(h) = w.obj(id).data.hood_base() else { return 0 };
    let g = (h.flags & 0x1F) as u8;
    let Some(mut i) = wage_inputs(w, id, g) else { return 0 };
    i.class = class;
    if class == HoodClass::Boss {
        return 0;
    }
    keep_demand(demand_formula(&i), h.wage_demanded as i16)
}

/// Gang `g` exists and its territory grid `+0x54C` has the block of map tile (x, y) (0x6096B0).
fn in_area(w: &World, g: usize, x: i16, y: i16) -> bool {
    if g >= w.gangs.len() || x < 0 || y < 0 {
        return false;
    }
    let d = gang(w, w.gangs[g].boss);
    crate::territory::bit(crate::week::territory_grid(d), i32::from(x) / 5, i32::from(y) / 5)
}

/// Virtual `+0x9C` of the hood classes (`Hood_set_attitudes` 0x6F96F0 / 0x49B470 / 0x4DB670): per gang g the
/// squeal value (vtable `+0x78`: `base + hostility − fear + 20 when the person stands outside gang g's area`,
/// base HOOD_SQUEAL_BASE for 0x1D, ILLEGALPERSON_SQUEAL_BASE for 0x1A/0x1B, 50 for 0x1C, 10 for 0x1F:
/// [`crate::objects_week::hood_squeal_base`]) stored in the attitude byte `+0x20 + g` (0x5A43B0). The virtual
/// returns a byte and the caller zero-extends it (`MOV CL, AL`), so the clamp of 0x5A43B0 never applies: the value
/// wraps (run 30 B, EmuWeek golden `run30_weekly::squeal_golden`; was clamped).
pub fn refresh_attitudes(w: &mut World, id: ObjId) {
    let o = w.obj(id);
    let Some(t) = o.class.type_id() else { return };
    let Some(h) = o.data.hood_base() else { return };
    // Other classes keep the ILLEGALPERSON base: not reachable (run 48 d): the callers are the hire (people for hire:
    // 0x1A..0x1D) and the class changes into 0x1C / 0x1D / 0x1F; the boss 0x1E is never one.
    let base = crate::objects_week::hood_squeal_base(w, t).unwrap_or(w.tables.constants.illegalperson_squeal_base);
    let a = &h.base.base.base;
    let (x, y) = (a.base.pos.x, a.base.pos.y);
    let (hs, fs) = (a.hostility, a.fear);
    let mut v = a.attitude;
    for g in 0..w.gang_bytes() {
        let inside = in_area(w, g, x, y);
        v[g] = (base + i32::from(hs[g]) - i32::from(fs[g]) + if inside { 0 } else { 20 }) as u8;
    }
    if let Some(c) = civ_mut(&mut w.obj_mut(id).data) {
        c.base.base.attitude = v;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Joining the gang: Gang_add_member 0x6D8D10

/// `Gang_add_member` 0x6D8D10: makes `id` a member of gang `g` (the caller puts him in a list):
/// an accountant's history `+0xB0..+0xEF` and `+0xF0` are cleared (0x4BEEE0); gang bits `+0x84 & 0x1F` = the gang
/// index, the person moves to the headquarters (vtable `+4` with gang `+0x2D0`; home `+0x3E/+0x3F` = its x / y low
/// bytes), `+0x84 |= (1 << g) << 8`; the demand `+0x9A` is recomputed (0x460A20), `+0x9D` = 100, **wage paid =
/// demand**; the attitudes (vtable `+0x9C`); a hood's weapon `+0xC4` is counted into the gang's stock
/// (1 → `+0x338`, 2 → `+0x334`, 3 → `+0x33C`, 9 → `+0x330`, 10 → `+0x32C`) and cleared; his current order `+0x54`
/// is deleted. He leaves his tile first (`Entity_unlink_from_map` 0x712810 at 0x6D8D31) and joins the HQ tile
/// (the tile part of vtable `+4`, [`World::place_on_map`]). Vtable `+4` of every class here is `Civilian_set_pos`
/// 0x5D1E50 with the gang's Pos `+0x2D0` (decompile 0x6D8D10, run 50 d): the Pos is copied as it is and the tile
/// kind byte `+0x6C` follows the tile (0x29 on a building, the street kind on a street, 0x36 and no move off the
/// map; nothing in life state 3), as `building_construct::controller_move`.
pub fn add_member(w: &mut World, g: ObjId, id: ObjId) {
    let gi = gang_index(w, g);
    let hq = gang(w, g).pos_2d0.clone();
    let street = crate::gang_ai_recruit::saved_tile(w, hq.x.into(), hq.y.into())
        .map(|t| if t.kind == 0 { crate::map::Tile::from_saved(t).street_kind } else { 0x29 });
    let t = w.obj(id).class.type_id();
    if hb_mut(&mut w.obj_mut(id).data).is_some() {
        w.unlink_from_map(id);
        // joined_flags' "known to gang g" for gangs 4..7 of a game of more gangs (run 82 z)
        crate::gang_bits::hood_mark(w, id, usize::from(gi));
    }
    {
        let d = &mut w.obj_mut(id).data;
        if let ObjData::T1A(a) = d {
            a.tax_cut_history = [0; 64];
            a.tax_cut_index = 0;
        }
        let Some(h) = hb_mut(d) else { return };
        h.flags = joined_flags(h.flags, gi);
        if h.base.base.base.bits_24b != 3 {
            match street {
                Some(k) => {
                    h.base.street_kind = k;
                    h.base.base.base.base.pos = hq.clone();
                }
                None => h.base.street_kind = 0x36,
            }
        }
        let a = &mut h.base.base.base;
        a.f_3e = crate::map_size::coord_of(hq.x);
        a.f_3f = crate::map_size::coord_of(hq.y);
    }
    // The gang pointer `+0x74` = this gang (HoodBase "added to a gang" 0x6D8D10; hoods.md "join": `+0x74` = gang,
    // gang bits, HQ tile). The old gang stays in `+0x78` (only the release paths write that one), and the save's
    // reference writer (`refs.gangs[].t1a.base.f_74`) reads this link: without it a person hired during a played week
    // saves no gang pointer while the original's does (ticked loop, week 5: three gangs' accountants).
    crate::patrol::officer::set_link(w, id, "+0x74", Some(g));
    let demand = demand_now(w, id);
    {
        let h = hb_mut(&mut w.obj_mut(id).data).expect("hood class");
        h.wage_demanded = demand as u16;
        h.f_9d = 100;
        h.wage_paid = h.wage_demanded;
    }
    w.place_on_map(id);
    refresh_attitudes(w, id);
    if matches!(t, Some(0x1C | 0x1D | 0x1F)) {
        let weapon = hood_part(&w.obj(id).data).map_or(0, |p| p.weapon);
        let gd = gang_mut(w, g);
        if let Some(k) = weapon_stock(weapon) {
            let slot = match k {
                0 => &mut gd.stock_weapon10,
                1 => &mut gd.stock_weapon9,
                2 => &mut gd.stock_weapon2,
                3 => &mut gd.stock_weapon1,
                _ => &mut gd.stock_weapon3,
            };
            *slot = slot.wrapping_add(1);
        }
        if let Some(p) = hood_part_mut(&mut w.obj_mut(id).data) {
            p.weapon = 0;
        }
    }
    if let Some(c) = civ_mut(&mut w.obj_mut(id).data) {
        c.base.route = None;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Leaving the gang: the "released" virtual (+0x108) of each class

/// Hood 0x6F9300 / accountant 0x4C0A20 / lawyer 0x760170 (vtable `+0x108`, "released"): hostility towards the old
/// gang +64; the accountant's / lawyer's car goes back to the gang's vehicles (`+0x19C`); gang `+0x74` = none
/// (the old one kept in `+0x78`), the hood's gang bits `+0x84 & 0x1F` = 0xF (no gang; not the accountant's / lawyer's,
/// which keep their old gang bits); a hood who is not alive is retired
/// (vtable `+8`, [`retire`]), else (and the accountant / lawyer always) he goes to the people for hire (game list `+0x124`) and leaves the map
/// (0x712810; the accountant 0x4C0CB2 and lawyer 0x760402 do this whatever the life state, the hood 0x6F9565
/// only when alive).
/// All three end with `Hood_left_while_arrested` 0x668AD0 when `+0x84 & 0x80` (run 49 c, disassembly: 0x6F957D..84,
/// 0x4C0CB7..C9, 0x760419 all call thunk 0x405CEA; run 48 d's "lawyer only" read the decompile export, which shows
/// only the lawyer's call): ported as [`hood_left_while_arrested`].
fn release_person(w: &mut World, g: ObjId, id: ObjId) {
    // Hood_release (0x6F931D..0x6F932D) takes the hostility column from the hood before clearing his mark.
    // After a split this can differ from his gang link (GX17; seed 458, week 14).
    let gi = match &w.obj(id).data {
        ObjData::Hood(h) => (h.base.flags & 0x1F) as u8,
        _ => gang_index(w, g),
    };
    if matches!(w.obj(id).class, Class::T1A | Class::T1B) {
        let cars: Vec<ObjId> = w.obj(id).child_list("vehicle").to_vec();
        for c in cars {
            attach(w, c, g, "vehicles");
        }
    }
    change_hostility(w, id, gi, 0x40);
    // Hood_release 0x6F9300: gang bits 0xF ("for hire"), bit 4 cleared. Accountant_released 0x4C0A20 / Lawyer_released
    // 0x760170 do not touch `+0x84` (run 34 U3, decompile and emulator: lawyer 0x14D4 sacked in the second played
    // week of Week 25.011 keeps gang bits 1 in `+0x124`, so `Population_week`'s reuse test, which takes a person who
    // is not for hire, moves him into a 0x1B building instead of creating one).
    if !matches!(w.obj(id).class, Class::T1A | Class::T1B) {
        if let Some(h) = hb_mut(&mut w.obj_mut(id).data) {
            h.flags = (h.flags & !0x10) | 0xF;
        }
    }
    // run 31 A: Hood_release 0x6F9300 also clears `+0xBC` and `+0xC0` (`param_1[0x2f]` / `[0x30]`), alive or not
    // (emulator sk_sq / sk_m: a sacked street-squad hood kept in his leader's `+0x114` reads bc=- c0=-)
    if !matches!(w.obj(id).class, Class::T1A | Class::T1B) {
        clear_links(w, id, &["+0xBC", "+0xC0"]);
    }
    // gang +0x74 = none, the old one kept in +0x78
    if let Some(old) = w.obj(id).links.iter().find(|l| l.field == "+0x74" && l.at == [0; 3]).map(|l| l.target) {
        clear_links(w, id, &["+0x74", "+0x78"]);
        w.obj_mut(id).links.push(crate::world::Link { field: "+0x78", at: [0; 3], target: old });
    }
    // Hood_release 0x6F9300: not alive (`+0x24 & 0x38000000`) -> vt +8, i.e. retired (run 15, was
    // `remove_object`); Accountant_released 0x4C0A20 / Lawyer_released 0x760170 have no such branch: always
    // appended to `+0x124` (0x434960) and off the map
    if life_state(w, id) != 0 && !matches!(w.obj(id).class, Class::T1A | Class::T1B) {
        retire(w, id);
    } else {
        detach(w, id);
        w.list_add_unique(GameList::MixedA, id);
        // off the map until hired again (0x712810 at 0x6F9565 / 0x4C0CB2 / 0x760402; `add_member` places him)
        w.unlink_until_moved(id);
    }
    // last in all three (0x6F9584, also on the hood's not-alive path; 0x4C0CC9; 0x760419): arrested -> 0x668AD0
    hood_left_while_arrested(w, id);
}

/// `Hood_left_while_arrested` 0x668AD0 (this = game), called at the end of `Hood_release` 0x6F9300 (both life
/// paths), `Accountant_released` 0x4C0A20 and `Lawyer_released` 0x760170 when the person is arrested
/// (`+0x84 & 0x80`). Run 40 B (sadasd.01 week 64: gang 2 ends in `Gang_succession`, two arrested hoods released;
/// emulator dump of the police list `+0xF8` at 0x56D5E0: state-7 copies of events 0x12F / 0x105 appended, whose
/// investigator draws at 0x576E87 the port lacked).
/// 1. With a gang `+0x74` holding members (`+0x208`), two random members' `+0x44` += 0x28 (two draws). All three
///    callers clear `+0x74` before the call, so this never happens from them (not ported).
/// 2. The police events (list `+0xF8`, in order), then the FBI's (`+0x138`): while no event was made yet, each
///    perpetrator slot is visited with an index that keeps growing while a removal shifts the array (as in
///    [`crate::court_week::case_remove_people`]); the first perpetrator with his id `+0x40` is removed
///    (`CrimeEvent_remove_perp`), then by the event's state:
///    - 1..4: a new event of the owner (`Police_new_event` 0x573880 / `Fbi_new_event` 0x4F7480: id counter + 1,
///      appended to the list), `CrimeEvent_copy` 0x722F80 of the event (the id too, position, kind, `+7`, state
///      word, owner, evidence, timer, victim `+0x44`; not the lists nor the room `+0x40`), counts / investigator /
///      judge / attorney cleared, state 7 (`& ~0x18 | 7`), him as the only perpetrator (0x723A10, room = his gang
///      bits) and a court case {state 3, weeks 1, verdict 2} for it (`CourtCases_add` 0x485890);
///    - 5: the court cases are walked; the one whose event is this event gets {3, 1, verdict 2} and the event state
///      7; the walk's last event counts as "made" (stops further matches) even when no case matched;
///    - other states: only the removal.
///    Every other visited perpetrator with his gang bits (`+0x84 & 0x1F`, 0xF after the release) becomes wanted
///    (`+0x84 |= 0x40`).
/// 3. The made event's perpetrators with a gang `+0x74` lose the arrest bit and the gang (0x6D87A0): never here (he
///    has no gang any more).
/// BUGS.md GE4: the copy keeps the original id, so its case finds the original event first.
pub(crate) fn hood_left_while_arrested(w: &mut World, p: ObjId) {
    let Some(f84) = w.obj(p).data.hood_base().map(|h| h.flags) else { return };
    if f84 & 0x80 == 0 {
        return;
    }
    let Some(pid) = w.obj(p).data.game_id() else { return };
    let g = (f84 & 0x1F) as u8;
    let mut made = false;
    for owner in [w.lists.t21, w.lists.t22].into_iter().flatten() {
        let events = w.obj(owner).child_list("events").to_vec();
        for e in events {
            let ObjData::CrimeEvent(ed) = &w.obj(e).data else { continue };
            let state = ed.bits_14a & 0x1F;
            let mut j = 0;
            while let Some(&q) = crate::court_week::linked(w, e, "+0x10").get(j) {
                if !made && w.obj(q).data.game_id() == Some(pid) {
                    remove_perp(w, e, q);
                    match state {
                        1..=4 => {
                            event_copy_closed(w, owner, e, p, g, FIX_GE4.load(std::sync::atomic::Ordering::Relaxed));
                            made = true;
                        }
                        5 => {
                            for k in 0..w.game.chunk16.len() {
                                let ev = crate::court_week::case_event(w, k);
                                made = ev.is_some();
                                if ev == Some(e) {
                                    let c = &mut w.game.chunk16[k];
                                    (c.b[0], c.b[1], c.b[3]) = (3, 1, 2);
                                    if let ObjData::CrimeEvent(d) = &mut w.obj_mut(e).data {
                                        d.bits_14a = 7;
                                    }
                                    break;
                                }
                            }
                        }
                        _ => {}
                    }
                } else if let Some(h) = hb_mut(&mut w.obj_mut(q).data) {
                    if (h.flags & 0x1F) as u8 == g {
                        h.flags |= 0x40;
                    }
                }
                j += 1;
            }
        }
    }
}

/// `CrimeEvent_remove_perp` 0x4037EC: the first entry naming `q` leaves the array (the rest move up).
fn remove_perp(w: &mut World, e: ObjId, q: ObjId) {
    let mut list = crate::court_week::linked(w, e, "+0x10");
    if let Some(i) = list.iter().position(|&x| x == q) {
        list.remove(i);
    }
    let o = w.obj_mut(e);
    o.links.retain(|l| l.field != "+0x10");
    for (k, &x) in list.iter().enumerate() {
        o.links.push(crate::world::Link { field: "+0x10", at: [k as u32, 0, 0], target: crate::world::Ref::To(x) });
    }
}

static FIX_GE4: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keep a closed plea from resolving to the earlier investigation.
pub fn set_fix_ge4(on: bool) {
    FIX_GE4.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn free_plea_id(w: &World) -> u32 {
    // A loaded save can have IDs ahead of its counter even with this fix enabled.
    let mut id = w.event_counter;
    while crate::court_week::has_case(w, id)
        || crate::court_week::find_event(w, true, id).is_some()
        || crate::court_week::find_event(w, false, id).is_some()
    {
        id = id.wrapping_add(1);
    }
    id
}

/// The new state-7 copy of event `e` of `owner` for the released person `p` (gang bits `g`) and its closed court
/// case ([`hood_left_while_arrested`] step 2).
fn event_copy_closed(w: &mut World, owner: ObjId, e: ObjId, p: ObjId, g: u8, fix_ge4: bool) {
    let ObjData::CrimeEvent(src) = &w.obj(e).data else { return };
    let mut ev = (**src).clone();
    // 0x722F80 overwrites the new ID with the source event's ID. The original
    // lookup then finds that earlier entry before it reaches the plea.
    if fix_ge4 {
        ev.event_id = w.consume_event_id(free_plea_id(w));
    } else {
        w.consume_event_id(w.event_counter);
    }
    ev.room = 0xF;
    ev.bits_14a = 7;
    let police = ev.owner == 0;
    let id = ev.event_id;
    let victim: Vec<crate::world::Link> = w.obj(e).links.iter().filter(|l| l.field == "+0x44").cloned().collect();
    let n = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(ev)), Some((owner, "events")));
    let ob = w.obj_mut(owner);
    match ob.children.iter_mut().find(|l| l.field == "events") {
        Some(l) if !l.ids.contains(&n) => l.ids.push(n),
        Some(_) => {}
        None => ob.children.push(ChildList { field: "events", ids: vec![n] }),
    }
    let o = w.obj_mut(n);
    o.links.extend(victim);
    // CrimeEvent_add_perp 0x723A10
    o.links.push(crate::world::Link { field: "+0x10", at: [0; 3], target: crate::world::Ref::To(p) });
    if let ObjData::CrimeEvent(d) = &mut o.data {
        d.room = g;
    }
    // CourtCases_add 0x485890 (police flag from the owner, as court_week's `CourtCase::new`), then {3, 1, verdict 2}
    w.game.chunk16.push(formats::save::misc::Chunk16Entry { b: [3, 1, u8::from(police), 2], b8: 0, v4: id });
}

/// A new type 0x1D object copied from the hood part of a 0x1C / 0x1F (`Hood_copy_from` 0x6F8C60 / 0x6F8B60:
/// hood-base fields, skills, `+0xB8` bit 0, weapon `+0xC4`, `+0xC6`, `+0xC8`, `+0x28` bits 5–6, type 0x1D).
/// The links are copied as well: gang `+0x74`, old gang `+0x78` (HoodBase copy 0x4613E0 / 0x4614C0), `+0xBC` and
/// lieutenant `+0xC0` (0x6F8B60 / 0x6F8C60); callers that zero `+0xBC` / `+0xC0` drop them afterwards.
/// The old object is retired (vtable `+8`, [`retire`]); returns the new one (no owner yet).
pub(crate) fn convert_to_hood(w: &mut World, id: ObjId) -> Option<ObjId> {
    convert_to_hood_with(w, id, true)
}

/// [`convert_to_hood`] with the old object's retire (vtable `+8`) left to the caller (`retire_old` false):
/// `Gangster_released` 0x4D93F0 / the lieutenant's 0x48D500 release the new copy first and retire the old one last,
/// so a copy that is not alive reaches game list `+0x24` before the old object does (native comparison of a
/// torched own HQ, exact-orders lane).
pub(crate) fn convert_to_hood_with(w: &mut World, id: ObjId, retire_old: bool) -> Option<ObjId> {
    let mut h = hood_part(&w.obj(id).data)?.clone();
    // the copy constructor's `OrderQueue_copy` 0x569660: one `Order_ctor` per queued order (the global order
    // serial 0x79D59C + 1 each; `Order_copy` then gives the copy the source's serials). Run 35 L4: a lieutenant
    // sacked after a failed week start that had queued him a whole-week plan (fuzz case sds_g1_s5_4).
    let queued = w.obj(id).data.hood_base().map_or(0, |b| b.routes.len());
    // run 36 E3: `Person_copy` 0x4A4610 deep-copies a current order `+0x54` with `Order_ctor` 0x568670 (call
    // 0x4A4683): one serial more (emulator X566900 trace: a lieutenant left with the follow order of his
    // surrender, dissolved by `Gang_ai_dissolve_lieutenants` 0x6D6DA0; fuzz case w25_g1_e3_s1)
    let current = w.obj(id).data.civilian().is_some_and(|c| c.base.route.is_some());
    w.order_serial = w.order_serial.wrapping_add(queued as i16 + i16::from(current));
    h.base.base.base.base.base.kind = 0x1D;
    let mut links = copied_links(w, id, &["+0x74", "+0x78", "+0xBC", "+0xC0"]);
    // the order and the queue are copied whole (Order_copy 0x568CF0: the head with its target `+0x1C`, then every goal
    // with Goal_copy 0x5617B0), so the copy's goals point at the same people
    links.extend(w.obj(id).links.iter().filter(|l| l.field.starts_with("route.") || l.field.starts_with("routes_88.")).cloned());
    if retire_old {
        retire(w, id);
    }
    let new = w.add_object(Class::Hood, ObjData::Hood(Box::new(h)), None);
    // Entity_copy (0x7128B0) places the copy immediately, before the next
    // squad member joins the same tile. Building fights use this list order.
    w.place_on_map(new);
    copy_flags64(w, new);
    w.obj_mut(new).links.extend(links);
    w.reindex();
    refresh_attitudes(w, new);
    Some(new)
}

/// The plain (`at == [0; 3]`) links `fields` of `id`, for a copy constructor to give to the new object, plus the
/// pending message's sender `+0x48`: every caller is a person copy whose civilian part (`Civilian_copy` 0x5DC340
/// family: 0x5DC5C0 / 0x5DC740 / 0x5DC7C0 / 0x5DC840) copies `+0x48` and `+0x4C` (run 36 D: the gangsters made
/// from hoods in the week processing keep the hood's sender, tests/run35_week_fields.rs) — and the seen list
/// `+0x2C` with its count (`+0x28` bits 5-6): the family ends in `Actor_copy` 0x5A18C0 (via 0x4A4610), which copies
/// the count and slots `0..count`, before the caller retires the old one (run 38 A: busy week sadasd.01 tick 8774, the
/// hood 0x1343 promoted to gangster by `Lieutenant_die` keeps his three seen people; the port's empty list found no
/// enemy at tick 8780).
pub(crate) fn copied_links(w: &World, id: ObjId, fields: &[&str]) -> Vec<crate::world::Link> {
    w.obj(id)
        .links
        .iter()
        .filter(|l| l.field == "+0x2C" || (l.at == [0; 3] && (l.field == "+0x48" || fields.contains(&l.field))))
        .cloned()
        .collect()
}

/// The civilian flag word `+0x64` of a person copy (the callers of [`copied_links`]): the `Civilian_copy` family
/// (0x5DC5C0 / 0x5DC740 / 0x5DC7C0 / 0x5DC840) takes only bit 0 and bits 13-16 from the source, the rest is the
/// constructor's (`Civilian_ctor` 0x5D1D20: bits 3, 4 and 19; no hood-class constructor or copy step writes the word),
/// as `police_week::copied_flags64` (run 36 D: bits 1 and 17 of re-made lieutenants / gangsters after the week
/// processing, tests/run35_week_fields.rs). The actor bits `+0x24` too: `Actor_copy` 0x5A18C0, which all of them end
/// in, leaves out whom he tipped off about and his age ([`crate::tick::people::actor_copy_bits_24`]; a gangster made a
/// hood again at a week end, native save).
pub(crate) fn copy_flags64(w: &mut World, new: ObjId) {
    if let Some(a) = w.obj_mut(new).data.actor_mut() {
        crate::tick::people::actor_copy_bits_24(&mut a.bits_24.0);
    }
    if let Some(c) = w.obj_mut(new).data.civilian_mut() {
        let v = crate::tick::people::flags64_from_saved(&c.bits_64);
        c.bits_64 = crate::tick::people::flags64_to_saved(0x80018 | (v & 0x1E001));
    }
}

/// Drops the links `fields` of `id` (a pointer field set to 0).
pub(crate) fn clear_links(w: &mut World, id: ObjId, fields: &[&str]) {
    w.obj_mut(id).links.retain(|l| !fields.contains(&l.field));
}

fn actor_dtor_unsee(seen: &[ObjId], tags: u8, mut unsee: impl FnMut(ObjId, u8)) {
    for (slot, &id) in seen.iter().enumerate() {
        unsee(id, crate::tick::actor_message::seen_slot_tag(tags, slot));
    }
}

/// Vtable slot `+8` of the person classes ("replaced / taken out of the world"), the chain lieutenant 0x49C150 ->
/// gangster 0x4E05D0 -> Hood 0x6F98F0 -> HoodBase 0x4633C0 -> Civilian 0x5DC040 -> Actor 0x5A3830 -> Entity
/// 0x7127B0: Hood types 0x1C / 0x1D / 0x1F tell each person in their seen list `+0x2C` "gang `+0x84 & 0x1F` lost
/// me" (vt `+0x94`); base Actors 0x0F use the per-slot two-bit gang tags in `+0x51`. Both clear the seen count;
/// `+0xBC`, `+0xC0`, `+0x74`, `+0x78`, `+0xA4`, `+0x68` and the route `+0x54` cleared; out of the
/// actor list `+0x27C`; **life state 3** (`+0x24 & ~0x20000000 | 0x18000000`); off his map tile; appended to game
/// list `+0x24` (0x7127EE: `ECX = game + 0x24`, `List_append_unique`). The object is not freed: pointers to it stay
/// valid (the save writer drops dead seen-list targets, the weekly fix follows the id) and it is saved in chunk 15,
/// like the state-3 copies in the shipped saves. Here it also leaves its owner's child list (the callers unlink it
/// first in the original). The Actor part's home tile (run 50 d6): the building at his home `+0x3E` / `+0x3F` whose
/// controller slot names him loses its controller ([`crate::tick::building_attack::actor_release_home`],
/// `Tile_set_controller(0)`), for every class. Run 50 d4's attempt broke `run34_newcity_week` hum2 week end 6: the
/// lieutenant-to-gangster conversion (`takings::lt_week::to_gangster`) retired the lieutenant before the new
/// gangster took over his business; the original (0x48E140) takes over first (releasing him and moving his home to
/// the HQ) and calls vt `+8` last, so this part finds nothing there. Not modelled: the order lists 0x4E05D0 /
/// 0x49C150 free.
pub(crate) fn retire(w: &mut World, id: ObjId) {
    retire_with(w, id, false)
}

/// [`retire`] whose entry in game list `+0x24` is made later (`World::retire_later`, flushed by [`flush_retired`]).
pub(crate) fn retire_later(w: &mut World, id: ObjId) {
    retire_with(w, id, true)
}

/// Game list `+0x24` entries of the objects [`retire_later`] retired, in their order.
pub(crate) fn flush_retired(w: &mut World) {
    for id in std::mem::take(&mut w.retire_later) {
        w.list_add_unique(GameList::Objects, id);
    }
}

fn retire_with(w: &mut World, id: ObjId, later: bool) {
    // Hood 0x6F98F0 notifies each seen person with its current gang (`+0x84 & 0x1F`). The base Actor dtor
    // 0x5A3830 does the same for type 0x0F, using the two-bit gang tag for each `+0x2C` slot in `+0x51` (the
    // captured Week_end calls at 0x5A3871: targets 0x1441 and 0x15AF, both tag 2). The other classes keep their list.
    if w.obj(id).class == Class::Actor {
        let tags = w.actor_tags.get(&id).copied().unwrap_or(0);
        let seen: Vec<ObjId> = crate::patrol::officer::seen(w, id).listed().collect();
        // GB3 does not apply to this generic Actor: it has no gang to substitute, so Actor_dtor stays tag-based.
        actor_dtor_unsee(&seen, tags, |q, g| {
            crate::tick::hood_goals::unseen_by_gang(w, q, g)
        });
        crate::patrol::officer::set_seen(w, id, &Default::default());
        w.actor_tags.remove(&id);
        w.wide_bits.seen_tags.remove(&id);
    } else if matches!(w.obj(id).class, Class::T1C | Class::Hood | Class::T1F) {
        let g = (w.obj(id).data.hood_base().map_or(0xF, |h| h.flags) & 0x1F) as u8;
        let seen: Vec<ObjId> = crate::patrol::officer::seen(w, id).listed().collect();
        for q in seen {
            crate::tick::hood_goals::unseen_by_gang(w, q, g);
        }
        crate::patrol::officer::set_seen(w, id, &Default::default());
    }
    // run 50 b (decompile 0x4C13C0 / 0x762300): the accountant 0x1A (car `+0xAC`) and the lawyer 0x1B (car `+0xEC`) give
    // their car to their gang `+0x74`'s vehicles `+0x19C` (add unique, 0x42C4B0 / inlined) and clear the pointer;
    // their destructors 0x4C2060 / 0x763C50 never touch the car. Without a gang the pointer is cleared and the car
    // is owned by no one; run 50 b2: unreachable. Only the "released" virtual `+0x108` clears `+0x74` (accountant
    // 0x4C0A20 / lawyer 0x760170, also from `Gang_end` 0x6E01B0) and it hands the car to the gang first; a released
    // one waits off the map in `+0x124` (no kidnap victim, the only other car writer: order_steps4 phase 5) and
    // hiring sets `+0x74` again. Such a car would stay his child here.
    if matches!(w.obj(id).class, Class::T1A | Class::T1B) {
        if let Some(g) = crate::patrol::officer::link_obj(w, id, "+0x74") {
            for v in w.obj(id).child_list("vehicle").to_vec() {
                attach(w, v, g, "vehicles");
            }
        }
    }
    // run 50 b2 (decompile 0x762300): after HoodBase 0x4633C0 the lawyer frees his job list `+0xF0` (each element
    // destroyed, 0x76243C) and zeroes its head / tail / count: a retired lawyer saves no items (as `Lawyer_die`).
    if let ObjData::T1B(p) = &mut w.obj_mut(id).data {
        p.items.clear();
        w.obj_mut(id).links.retain(|l| l.field != "items");
    }
    // run 82 k (decompile 0x49C150, the lieutenant's own part before the gangster's 0x4E05D0): `+0x27C` = 0,
    // `+0x240` = 0 and the schedule `+0x248` freed (each 0x18-byte slot destroyed, the pointer zeroed): a retired
    // lieutenant saves no schedule. Kept, its slot persons named people that the week cleanup deletes later (the
    // reload check's dropped `slots.+0` of a Fan Huge 25-week soak, seed 4 week 8: a hood promoted, demoted and
    // promoted again, each copy retired with his schedule).
    if let ObjData::T1F(t) = &mut w.obj_mut(id).data {
        t.slots.clear();
        // `+0x240` = 0 (0x49C150), not the "no array" -1 of a load: the marker goes with the count.
        t.slots_none = false;
        t.f_27c = 0;
        w.obj_mut(id).links.retain(|l| !l.field.starts_with("slots."));
    }
    // the gangster's part 0x4E05D0 (the lieutenant's 0x49C150 calls it too) ends with `+0x154` = 0 (0x4E060F): a retired
    // one names no car. Kept, the save named a car that the week cleanup deletes.
    if matches!(w.obj(id).class, Class::T1C | Class::T1F) {
        clear_links(w, id, &["+0x154"]);
    }
    detach(w, id);
    w.list_remove(GameList::Actors, id);
    w.obj_mut(id).links.retain(|l| {
        !["+0xBC", "+0xC0", "+0x74", "+0x78", "+0xA4", "+0x68"].contains(&l.field) && !l.field.starts_with("route.")
    });
    if let Some(c) = w.obj_mut(id).data.civilian_mut() {
        c.base.route = None;
    }
    // Agent retirement (0x429A60) drops the leader link and the pending
    // orders. A promotion has already copied those orders to the new leader.
    if let ObjData::T13(agent) = &mut w.obj_mut(id).data {
        agent.routes.clear();
        w.obj_mut(id).links.retain(|l| l.field != "+0x88" && !l.field.starts_with("routes_78."));
    }
    // HoodBase 0x4633C0, after the Civilian dtor 0x5DC040: the order queue `+0x88` is freed (`OrderQueue_dtor`
    // 0x569230: head / tail / count = 0). A retired hood / gangster / lieutenant / accountant / lawyer saves an
    // empty queue; the port kept it (a shipped save's week 6: 39 + 39 + … retired copies with one queued route
    // each, the whole 158,184-leaf difference of that week). The copy the retire follows was taken before
    // (`HoodBase_copy` 0x4613E0 -> `OrderQueue_copy` 0x569660 copies the queue), so it keeps its entries.
    if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
        h.routes.clear();
    }
    // the Actor part 0x5A3830 (after HoodBase cleared `+0x74`, before the actor list `+0x27C` and Entity's map tile):
    // his home building's controller slot, when it names him (run 50 d6)
    if w.tile_links.names_2c(id) {
        let map = w.place_map_shared();
        crate::tick::building_attack::actor_release_home(w, &map, id);
    }
    // Entity 0x7127B0 sets it for every class (set_life_state reaches the HoodBase classes only)
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        a.bits_24b = 3;
    }
    w.tile_people.leave(id);
    if later {
        w.retire_later.push(id);
    } else {
        w.list_add_unique(GameList::Objects, id);
    }
}

/// A 0x1C / 0x1F part's hoods `+0x114` go to the gang's pool `+0x13C` (the loop of 0x4D9720; alone: the
/// gangster's vt `+0x154` 0x4DD460 of `Lieutenant_kill_member`, which ends with vt `+8` and keeps `+0x154`).
pub(crate) fn hoods_114_to_pool(w: &mut World, g: ObjId, of: ObjId) {
    for h in w.obj(of).child_list("hoods").to_vec() {
        attach(w, h, g, "hoods_a");
        // 0x4D9720's tail, per moved hood: `+0xC0 = 0`, `+0xBC = 0`, then vt +0x50 (`4_5C670`). Run 85 a: the
        // untouched `+0xBC` made the week's save fix follow the retired gangster to the plain-hood copy and the
        // tenth save's week 7 lieutenant kept a `+0xBC` link the original has as NULL.
        clear_links(w, h, &["+0xBC", "+0xC0"]);
    }
}

/// `Gangster_hoods_to_pool` 0x4D9720 (gangster vt `+0x158`; the lieutenant's 0x48D8F0 calls it on himself): the
/// hoods `+0x114` to the gang's pool ([`hoods_114_to_pool`]), then the car `+0x154` = 0, unconditionally
/// (decomp/all/0x004d0000.c, the function's last store). Run 82 h: the port kept `+0x154`, so a gangster retired by
/// `Gang_end` 0x6E01B0 (`Gangster_released` 0x4D93F0: vt `+0x158`, copy, vt `+8`) still named his car, which
/// `Gang_end` retires and `World_cleanup_week` deletes: the dead gangster in game list `+0x24` saved the deleted
/// car's id, which the reload dropped (Fan Huge seed 2 week 4: "1 dropped reference, 1 unresolved").
pub(crate) fn gangster_hoods_to_pool(w: &mut World, g: ObjId, of: ObjId) {
    hoods_114_to_pool(w, g, of);
    clear_links(w, of, &["+0x154"]);
}

/// Lieutenant virtual `+0x158` (0x48D8F0): his counts `+0x184..+0x198` go back to the gang's stock
/// `+0x32C..+0x340` (0x48D830); his `+0x114`, `+0x1A0` hoods go to the gang's pool `+0x13C`, his `+0x1E0` hoods to the
/// gang's jail list `+0x15C` (run 35 L3, disassembly); each gangster
/// `+0x1C0` puts his own hoods in the pool, becomes a plain hood (0x6F8B60) and joins the pool; his vehicles
/// `+0x220` go to the gang's vehicles `+0x19C` (0x42C4B0; disassembly 0x48DBE6, run 35 L3).
pub(crate) fn release_squad(w: &mut World, g: ObjId, lt: ObjId) {
    let counts = match &mut w.obj_mut(lt).data {
        ObjData::T1F(p) => {
            let c = [p.f_184, p.f_188, p.f_18c, p.f_190, p.f_194, p.f_198];
            p.f_184 = 0;
            p.f_188 = 0;
            p.f_18c = 0;
            p.f_190 = 0;
            p.f_194 = 0;
            p.f_198 = 0;
            Some(c)
        }
        _ => None,
    };
    if let Some(c) = counts {
        let gd = gang_mut(w, g);
        gd.stock_weapon10 = gd.stock_weapon10.wrapping_add(c[0]);
        gd.stock_weapon9 = gd.stock_weapon9.wrapping_add(c[1]);
        gd.stock_weapon2 = gd.stock_weapon2.wrapping_add(c[2]);
        gd.stock_weapon1 = gd.stock_weapon1.wrapping_add(c[3]);
        gd.stock_weapon3 = gd.stock_weapon3.wrapping_add(c[4]);
        gd.stock_explosives = gd.stock_explosives.wrapping_add(c[5]);
    }
    gangster_hoods_to_pool(w, g, lt);
    // 0x48D8F0: the squad `+0x1A0` goes to the pool `+0x13C`, the (arrested) hoods `+0x1E0` to the gang's jail list
    // `+0x15C` (disassembly 0x48DA35: ECX = gang + 0x15C; run 35 L3, emulator: an arrested hood of a dissolved AI
    // lieutenant is not in the pool when `Gang_ai_plan` picks men); each gets `+0xC0` = `+0xBC` = 0
    for (field, to) in [("hoods_a", "hoods_a"), ("hoods_b", "hoods_b")] {
        for h in w.obj(lt).child_list(field).to_vec() {
            attach(w, h, g, to);
            clear_links(w, h, &["+0xBC", "+0xC0"]);
        }
    }
    for c in w.obj(lt).child_list("type1c").to_vec() {
        gangster_hoods_to_pool(w, g, c);
        if let Some(h) = convert_to_hood(w, c) {
            attach(w, h, g, "hoods_a");
            clear_links(w, h, &["+0xBC", "+0xC0"]);
        }
    }
    for v in w.obj(lt).child_list("vehicles").to_vec() {
        attach(w, v, g, "vehicles");
    }
}

/// The "released" virtual of a person found in a gang list: hood / accountant / lawyer → [`release_person`];
/// lieutenant 0x48D500 → squad to the pool, a plain-hood copy is released; gangster 0x4D93F0 → his business
/// tile goes to the gang ([`gangster_business_to_gang`]), his hoods to the pool, a plain-hood copy is released.
pub(crate) fn release(w: &mut World, g: ObjId, id: ObjId) {
    match w.obj(id).class {
        Class::T1F => {
            release_squad(w, g, id);
            if let Some(h) = convert_to_hood_with(w, id, false) {
                release_person(w, g, h);
                retire(w, id);
            }
        }
        Class::T1C => {
            gangster_business_to_gang(w, g, id);
            gangster_hoods_to_pool(w, g, id);
            if let Some(h) = convert_to_hood_with(w, id, false) {
                release_person(w, g, h);
                retire(w, id);
            }
        }
        _ => release_person(w, g, id),
    }
}

/// The start of `Gangster_released` 0x4D93F0 (decompile, run 40 B): a gangster who runs a business (`+0x150` bit 0)
/// hands the tile at his `+0x3E` / `+0x3F` (kind 1..10, `Map_tile_at`) to his gang `+0x74` when he is its controller
/// (vt `+0xA8` / `+0xAC(gang)`, [`crate::tile_controller::set_controller_on`]: he goes home to the gang's HQ, his
/// `+0x3E` / `+0x3F` become the HQ, which the plain-hood copy keeps). Sadasd.01 week 64: gang 2's gangster 0x15D5
/// was otherwise a resident of his business (176, 132) in `Population_week`.
fn gangster_business_to_gang(w: &mut World, g: ObjId, id: ObjId) {
    let runs = matches!(&w.obj(id).data, ObjData::T1C(t) if t.b_0 & 1 != 0);
    let Some((x, y)) = w.obj(id).data.hood_base().map(|h| (h.base.base.base.f_3e, h.base.base.base.f_3f)) else { return };
    if !runs {
        return;
    }
    let Some((bi, k)) = crate::tick::building_attack::save_tile(w, i16::from(x), i16::from(y)) else { return };
    if !(1..=10).contains(&w.game.city.blocks[bi].tiles[k].base.b_7) {
        return;
    }
    let ctrl = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
    if ctrl == Some(id) {
        let map = w.place_map_shared();
        crate::tile_controller::set_controller_on(w, Some(&map), bi, k, Some(g));
    }
}

/// Lieutenant virtual `+0x150` (0x48D5A0) / gangster `+0x150` (0x4D94F0): finds `id` in his `+0x114`, `+0x1A0`,
/// `+0x1E0` lists or (recursively) among his gangsters `+0x1C0` and releases him.
fn release_from_squad(w: &mut World, g: ObjId, lt: ObjId, id: ObjId) -> bool {
    // run 31 A: 0x48D5A0 / 0x4D94F0 match the game id `+0x40`, not the pointer, in this order: his own `+0x114`
    // (0x4D94F0), `+0x1A0`, `+0x1E0`, then each gangster `+0x1C0` (himself, then 0x4D94F0 on his `+0x114`). The
    // first match is released, also a retired copy kept in `+0x1A0` with the same id (a hood made a gangster by a
    // meeting, `crate::lt_squad`): the gangster himself then stays. Only the list he is found in loses him
    // (`lt_squad::remove_from`).
    let Some(gid) = w.obj(id).data.game_id() else { return false };
    let find = |w: &World, o: ObjId, f: &str| w.obj(o).child_list(f).iter().copied().find(|&x| w.obj(x).data.game_id() == Some(gid));
    let mut hit = None;
    for field in ["hoods", "hoods_a", "hoods_b"] {
        if hit.is_none() {
            hit = find(w, lt, field).map(|x| (x, (lt, field)));
        }
    }
    if hit.is_none() {
        for c in w.obj(lt).child_list("type1c").to_vec() {
            if w.obj(c).data.game_id() == Some(gid) {
                hit = Some((c, (lt, "type1c")));
                break;
            }
            if let Some(x) = find(w, c, "hoods") {
                hit = Some((x, (c, "hoods")));
                break;
            }
        }
    }
    let Some((x, from)) = hit else { return false };
    crate::lt_squad::remove_from(w, x, from, |w| release(w, g, x));
    true
}

/// `Gang_remove_member` 0x6D87A0 ("sack"; message kinds 1, 2, 0xD, 0x11, 0x13, 0x28): when the person was a
/// member at the last week end (`+0x84 & 0x200000`) every member loses 2 loyalty first (0x6D40A0(−2)); then the
/// person is looked up as accountant, lawyer, in the pool `+0x13C` / `+0x15C`, as a lieutenant (`+0xFC`, `+0x11C`)
/// or in a lieutenant's squad, or as a business runner `+0x1BC`, taken out and released (vtable `+0x108`): a
/// sacked person ends up among the people for hire (game list `+0x124`); a sacked lieutenant's squad goes to the
/// pool and he becomes a plain hood. Returns whether the person was found.
pub fn sack(w: &mut World, g: ObjId, id: ObjId) -> bool {
    if w.obj(id).data.hood_base().is_some_and(|h| h.flags & 0x200000 != 0) {
        change_loyalty_all(w, g, -2);
    }
    for field in ["t1a", "t1b", "hoods_a", "hoods_b"] {
        if in_list(w, g, field, id) {
            release(w, g, id);
            return true;
        }
    }
    for field in ["t1f_a", "t1f_b"] {
        for lt in w.obj(g).child_list(field).to_vec() {
            if lt == id {
                release(w, g, id);
                return true;
            }
            if release_from_squad(w, g, lt, id) {
                return true;
            }
        }
    }
    if in_list(w, g, "t1c", id) {
        release(w, g, id);
        return true;
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------
// Killing: Gang_kill_member 0x6D8360

/// Life state the kill sets: `+0x24 = (+0x24 & 0xD7FFFFFF) | 0x10000000` → bits 27–29 = 2.
pub const KILLED: u8 = 2;

/// `Gang_kill_member`'s accountant / lawyer / pool / lieutenant branches: vtable `+8` (the lieutenant's through
/// `+0x154` 0x48D170), i.e. [`retire`]d (game list `+0x24`, not freed), then `+0x24` written to life state 2
/// after the call (0x6D8360, e.g. decomp/all/0x006d0000.c l.5842-5844, 5920-5922, 5964-5967; run 15, was
/// `remove_object`). The killed hood also stays in the hood list until `Objects_week` drops state 2.
fn kill_remove(w: &mut World, id: ObjId) {
    retire(w, id);
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        a.bits_24b = KILLED;
    }
}

/// `Lieutenant_fear_all` 0x48D0B0: fear of gang g += delta for the lieutenant, his `+0x114`, `+0x1A0`, `+0x1E0`
/// hoods and each gangster `+0x1C0` with the gangster's `+0x114` hoods.
fn fear_team(w: &mut World, lt: ObjId, gi: u8, delta: i32) {
    let lo = w.obj(lt);
    let mut ids = vec![lt];
    ids.extend(lo.child_list("hoods"));
    ids.extend(lo.child_list("hoods_a"));
    ids.extend(lo.child_list("hoods_b"));
    for &c in lo.child_list("type1c") {
        ids.extend(w.obj(c).child_list("hoods"));
        ids.push(c);
    }
    for i in ids {
        change_fear(w, i, gi, delta);
    }
}

/// `Lieutenant_kill_member` 0x48D1A0: `id` in his `+0x114` / `+0x1A0` hoods, his gangsters `+0x1C0` (whose own
/// squad is released first, vtable `+0x154`) or a gangster's `+0x114` hoods: removed and retired (life state 3);
/// the lieutenant's hostility towards the gang +16 and his team's fear +16 (0x48D0B0). His `+0x1E0` list is not
/// searched.
fn kill_in_squad(w: &mut World, g: ObjId, lt: ObjId, id: ObjId) -> bool {
    let gi = gang_index(w, g);
    // run 31 A: 0x48D1A0 matches the pointer in this order: `+0x114`, `+0x1A0`, then each gangster `+0x1C0`
    // (himself, then his `+0x114`); only the list he is found in loses him (`lt_squad::remove_from`: a street-squad
    // hood is in his leader's `+0x114` and his lieutenant's `+0x1A0` at once)
    let mut from = ["hoods", "hoods_a"].into_iter().find(|f| in_list(w, lt, f, id)).map(|f| (lt, f));
    if from.is_none() {
        for c in w.obj(lt).child_list("type1c").to_vec() {
            if c == id {
                from = Some((lt, "type1c"));
                break;
            }
            if in_list(w, c, "hoods", id) {
                from = Some((c, "hoods"));
                break;
            }
        }
    }
    let Some(from) = from else { return false };
    // 0x48D1A0 only calls vtable +8 (a gangster's +0x154 0x4DD460: his hoods out, then +8) and never writes life
    // state 2: the person is retired with life state 3 (run 15, was `kill_remove`)
    crate::lt_squad::remove_from(w, id, from, |w| {
        if w.obj(id).class == Class::T1C {
            hoods_114_to_pool(w, g, id);
        }
        retire(w, id);
    });
    change_hostility(w, lt, gi, 0x10);
    fear_team(w, lt, gi, 0x10);
    true
}

/// `Gang_kill_member` 0x6D8360 (the organiser's Kill buttons; message kinds 3, 4, 0xE, 0x12, 0x14): every member
/// loses 10 loyalty (0x6D40A0(−10)), then by where the person is:
/// - accountant: slot cleared, killed; the lawyer's fear of the gang +16; every accountant for hire (type 0x1A in
///   game list `+0x124`) hostility towards the gang +16;
/// - lawyer: the same with the accountant's fear and the lawyers for hire (0x1B);
/// - pool `+0x13C` / `+0x15C`: killed; every hood left in the pool `+0x13C` fears the gang +16;
/// - lieutenant `+0xFC`: his team fears the gang +16, his squad goes to the pool (0x48D170), killed; every
///   lieutenant left in `+0xFC` fears the gang +16; (`+0x11C`: the same without the last step);
/// - in a lieutenant's squad: [`kill_in_squad`].
///
/// The business runners `+0x1BC` are not searched (returns false). "Killed" = vtable `+8` ([`retire`]) and then
/// life state 2 ([`kill_remove`]).
pub fn kill(w: &mut World, g: ObjId, id: ObjId) -> bool {
    let gi = gang_index(w, g);
    change_loyalty_all(w, g, -10);
    let acc = w.obj(g).child_list("t1a").first().copied();
    let law = w.obj(g).child_list("t1b").first().copied();
    for (slot, other, t) in [(acc, law, 0x1A), (law, acc, 0x1B)] {
        if slot == Some(id) {
            kill_remove(w, id);
            if let Some(o) = other {
                change_fear(w, o, gi, 0x10);
            }
            for p in w.list(GameList::MixedA).to_vec() {
                if w.obj(p).class.type_id() == Some(t) {
                    change_hostility(w, p, gi, 0x10);
                }
            }
            return true;
        }
    }
    for field in ["hoods_a", "hoods_b"] {
        if in_list(w, g, field, id) {
            kill_remove(w, id);
            for h in w.obj(g).child_list("hoods_a").to_vec() {
                change_fear(w, h, gi, 0x10);
            }
            return true;
        }
    }
    for field in ["t1f_a", "t1f_b"] {
        for lt in w.obj(g).child_list(field).to_vec() {
            if lt == id {
                fear_team(w, lt, gi, 0x10);
                release_squad(w, g, lt);
                kill_remove(w, lt);
                if field == "t1f_a" {
                    for l in w.obj(g).child_list("t1f_a").to_vec() {
                        change_fear(w, l, gi, 0x10);
                    }
                }
                return true;
            }
            if kill_in_squad(w, g, lt, id) {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------
// Hiring the candidates of gang +0x27C

/// Where a candidate goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hire {
    /// The recruit-to-pool action (`OrgRecruit_to_pool` 0x681460, kind 0x1A): a hood joins the pool `+0x13C`.
    Pool,
    /// The recruit-to-team action (0x680980, kind 0xF): a hood joins this lieutenant's squad `+0x1A0` (0x48DE90).
    Team(ObjId),
    /// The new-lieutenant recruit action (0x680E40, kind 0x10): a new lieutenant made from the hood (0x499F80) or a
    /// lieutenant copy (0x499F30), appended to `+0xFC`.
    Lieutenant,
}

/// Errors of the actions: the port's guards for calls the original never makes (decided run 51 d). Its organiser
/// pages act only on a person of the list they show, through the button of that list's class, so neither case
/// has an original behaviour; which buttons a page offers is the front end's (`game::organiser`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionError {
    /// The person is not in the list the action takes him from.
    NotFound,
    /// The person's class cannot do this (e.g. an accountant as lieutenant).
    WrongClass,
}

static FIX_GW12: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--fix-bug GW12` (docs/BUGS.md): a hired candidate leaves every gang's candidate list, not only the hiring one's.
pub fn set_fix_gw12(on: bool) {
    FIX_GW12.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fix_gw12() -> bool {
    FIX_GW12.load(std::sync::atomic::Ordering::Relaxed)
}

/// A pool or squad move updates the saved pointers as well as the owning list.
/// 0x681460 and 0x67E3F0 clear both. 0x48DE90 sets the new lieutenant at +0xC0.
fn place_hood(w: &mut World, g: ObjId, id: ObjId, leader: Option<ObjId>) {
    clear_links(w, id, &["+0xBC"]);
    crate::patrol::officer::set_link(w, id, "+0xC0", leader);
    attach(w, id, leader.unwrap_or(g), "hoods_a");
}

/// Hire All (`Org_hire_all` 0x681980, the Recruit page's button `+0x9A4`): every candidate of gang `+0x27C` in list
/// order but the accountant / lawyer ones (0x1A / 0x1B) leaves the list, `Gang_add_member` 0x6D8D10, his `+0xBC` /
/// `+0xC0` links are zeroed and he joins the pool `+0x13C` (0x45C670). Returns how many joined. A 0x1F candidate (a
/// rival HQ lieutenant a Recruit order won over) joins the pool as a lieutenant object in the original (no class test
/// but 0x1A / 0x1B), and the next save cannot be read back (`docs/BUGS.md` GU17: the gang save writes him with his
/// own record, `Gang_load` reads every pool entry as a hood); here he stays a candidate (`hire` refuses him for the
/// pool) and can be hired as a lieutenant.
pub fn hire_all(w: &mut World, g: ObjId) -> usize {
    let cands: Vec<ObjId> = w.obj(g).child_list("any").iter().copied().filter(|&c| !matches!(w.obj(c).class, Class::T1A | Class::T1B)).collect();
    let mut n = 0;
    for c in cands {
        if hire(w, g, c, Hire::Pool).is_ok() {
            n += 1;
        }
    }
    n
}

/// Hiring a candidate of gang `+0x27C` (the recruiting page): he is taken out of the candidates; an accountant
/// (0x1A) or lawyer (0x1B) replaces the gang's current one, who is sacked ([`sack`]); otherwise `to` decides.
/// Every hire runs [`add_member`] (wage paid = demand). The candidate keeps his place in the original's
/// order of steps: to the pool and as lieutenant `add_member` comes after the list moves, to a team before.
///
/// The original takes him out of the hiring gang's `+0x27C` only (0x680980 and the other hire paths). A Recruit
/// order on a person (0x4CF0A0, person form) adds its target to its own gang's list without looking at the other
/// gangs' lists, so one person can be another gang's candidate too; he stays there after this hire (bug GW12;
/// `--fix-bug GW12` takes him off every gang's candidate list). When the World has him owned by another gang's
/// list (that gang listed him first), he is left in that list here, as in the original.
pub fn hire(w: &mut World, g: ObjId, cand: ObjId, to: Hire) -> Result<ObjId, ActionError> {
    if !in_list(w, g, "any", cand) {
        return Err(ActionError::NotFound);
    }
    let class = w.obj(cand).class;
    match class {
        Class::T1A | Class::T1B => {
            let field = if class == Class::T1A { "t1a" } else { "t1b" };
            unlist(w, g, cand);
            detach(w, cand);
            if let Some(old) = w.obj(g).child_list(field).first().copied() {
                sack(w, g, old);
            }
            add_member(w, g, cand);
            attach(w, cand, g, field);
            Ok(cand)
        }
        Class::Hood | Class::T1C | Class::T1F => match to {
            Hire::Pool | Hire::Team(_) if class == Class::T1F => Err(ActionError::WrongClass),
            Hire::Pool => {
                unlist(w, g, cand);
                detach(w, cand);
                add_member(w, g, cand);
                place_hood(w, g, cand, None);
                Ok(cand)
            }
            Hire::Team(lt) => {
                if !w.obj(g).child_list("t1f_a").contains(&lt) && !w.obj(g).child_list("t1f_b").contains(&lt) {
                    return Err(ActionError::NotFound);
                }
                unlist(w, g, cand);
                add_member(w, g, cand);
                place_hood(w, g, cand, Some(lt));
                Ok(cand)
            }
            Hire::Lieutenant => {
                unlist(w, g, cand);
                detach(w, cand);
                // 0x680FF1: a 0x1D candidate takes 0x499F80, any other (0x1C / 0x1F) the copy 0x499F30
                let new = if class == Class::Hood { make_lieutenant(w, cand) } else { make_lieutenant_copy(w, cand) };
                let new = new.ok_or(ActionError::WrongClass)?;
                attach(w, new, g, "t1f_a");
                add_member(w, g, new);
                Ok(new)
            }
        },
        _ => Err(ActionError::WrongClass),
    }
}

/// A hired candidate leaves gang `g`'s candidates `+0x27C` (with `--fix-bug GW12` every gang's). Owned by another
/// gang's list (listed there first), he stays in that list, as in the original: only the World's owner link goes.
fn unlist(w: &mut World, g: ObjId, cand: ObjId) {
    let gangs: Vec<ObjId> = if fix_gw12() { w.gangs.iter().map(|x| x.boss).collect() } else { vec![g] };
    for o in gangs {
        if let Some(c) = w.obj_mut(o).children.iter_mut().find(|c| c.field == "any") {
            c.ids.retain(|&x| x != cand);
        }
    }
    if matches!(w.obj(cand).owner, Some((o, "any")) if o != g) {
        w.obj_mut(cand).owner = None;
    }
}

/// The team name `+0x160` that `Lieutenant_from_hood` 0x499F80 gives a new lieutenant (EmuCall golden, run 14
/// hoodlist): `Name_get(+0x3C, (+0x28 >> 1) & 0xF, 1, +0x28 & 1)` 0x58DEC0 = his **first** name, then "' team"
/// (0x79BE50) when it ends in 's', else "'s team" (0x79BE58); "Jones' team", "Bob's team". Returned as the saved
/// buffer bytes (with the NUL). `None` without a name. The 0x1F copy 0x499F30 sets no team name.
pub fn team_name(w: &World, id: ObjId, names: &formats::names::Names) -> Option<Vec<u8>> {
    team_name_with(w, id, |group, sex, face| {
        let first = names.groups.get(group)?.lists.get(sex)?.get(face)?;
        Some(first.chars().map(|c| c as u32 as u8).collect())
    })
}

/// [`team_name`] with the first names of the World's assets ([`crate::world::GameAssets::first_names`]).
pub fn team_name_from_assets(w: &World, id: ObjId) -> Option<Vec<u8>> {
    let names = &w.assets.as_ref()?.first_names;
    team_name_with(w, id, |group, sex, face| names.get(group)?.get(sex)?.get(face).cloned())
}

fn team_name_with(w: &World, id: ObjId, first: impl Fn(usize, usize, usize) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let a = w.obj(id).data.actor()?;
    let (sex, group) = crate::new_game::sex_and_group(w.layout, a)?;
    Some(team_name_text(first(usize::from(group), usize::from(sex.min(1)), usize::from(a.face))?))
}

fn team_name_text(mut first: Vec<u8>) -> Vec<u8> {
    first.extend_from_slice(if first.last() == Some(&b's') { b"' team" } else { b"'s team" });
    first.push(0);
    first
}

/// Sets the team name `+0x160` of lieutenant `lt` ([`team_name`]); the frontends call it after [`make_lieutenant`]
/// from a hood (the sim has no name tables).
pub fn set_team_name(w: &mut World, lt: ObjId, names: &formats::names::Names) {
    let Some(b) = team_name(w, lt, names) else { return };
    if let ObjData::T1F(p) = &mut w.obj_mut(lt).data {
        p.blob = Blob(b);
    }
}

/// A new lieutenant object made from a hood, gangster or lieutenant by `Lieutenant_from_hood` 0x499F80 (every
/// caller but one: promotions, the AI's hires 0x6D77BC.., the patrols' answer): the hood part is copied (0x6F8A70:
/// skills, `+0xB8` bit 0, weapon `+0xC4`, `+0xC6`, `+0xC8`), type 0x1F, `+0xC0` = itself, the attitudes are
/// refreshed; his lists, schedule and plans start empty. The old object is retired ([`retire`], its vt `+8`). The team name `+0x160` is
/// set from the World's assets when they hold the name tables ([`team_name_from_assets`]; run 35 M4: the computer
/// gangs' lieutenants, all remade by the AI turn, kept their team names in the emulated processing), else left
/// empty: [`set_team_name`].
pub fn make_lieutenant(w: &mut World, from: ObjId) -> Option<ObjId> {
    new_lieutenant(w, from, false)
}

/// The other maker, `Lieutenant_from_lieutenant` 0x499F30 (only the new-lieutenant recruit action 0x680E40 for a
/// candidate that is not a 0x1D): the HoodBase part only (0x461080); the hood fields keep `Hood1F_ctor` 0x48C950's
/// defaults (EmuCases run 14: skills `+0xAC..+0xB5` = 0, `+0xB8` bit 0 = 0, `+0xC4` = `+0xC6` = `+0xC8` = 0), links
/// `+0x74 +0x78` copied, `+0xBC` none, `+0xC0` = itself; no team name.
pub fn make_lieutenant_copy(w: &mut World, from: ObjId) -> Option<ObjId> {
    new_lieutenant(w, from, true)
}

fn new_lieutenant(w: &mut World, from: ObjId, from_lt: bool) -> Option<ObjId> {
    let mut hood = hood_part(&w.obj(from).data)?.clone();
    // the copy makes its own order queue and current order (`OrderQueue_copy` 0x569660, `Person_copy` 0x4A4610), as
    // [`convert_to_hood_with`]: one order serial each
    let queued = w.obj(from).data.hood_base().map_or(0, |b| b.routes.len());
    let current = w.obj(from).data.civilian().is_some_and(|c| c.base.route.is_some());
    w.order_serial = w.order_serial.wrapping_add(queued as i16 + i16::from(current));
    hood.base.base.base.base.base.kind = 0x1F;
    if from_lt {
        hood.skills = [0; 10];
        hood.bits_b8 = 0;
        hood.weapon = 0;
        hood.f_c6 = 0;
        hood.f_c8 = 0;
    }
    let grid_dims = |b: &BitGrid| BitGrid { w: b.w, h: b.h, data: vec![0; b.data.len()].into() };
    let grid = match &w.obj(from).data {
        ObjData::T1F(p) => grid_dims(&p.grid),
        _ => w
            .objects
            .iter()
            .find_map(|o| match &o.data {
                ObjData::T1F(p) => Some(grid_dims(&p.grid)),
                _ => None,
            })
            .unwrap_or(BitGrid { w: 0, h: 0, data: vec![].into() }),
    };
    let lt = Type1F {
        base: Type1C {
            garage: Garage { f_4: 0, cars: vec![], trucks: vec![] },
            base: hood,
            f_134: 0,
            f_138: 0,
            f_13c: 0,
            hoods: vec![],
            routes: vec![],
            b_0: 0,
        },
        f_244: 0,
        slots: vec![],
        // the original's constructor 0x48C950 writes `+0x240` = 0 (emulated), not -1
        slots_none: false,
        f_178: 0,
        f_179: 0,
        f_174: 0,
        f_184: 0,
        f_188: 0,
        f_18c: 0,
        f_190: 0,
        f_194: 0,
        f_198: 0,
        f_19c: 0,
        f_27c: 0,
        grid,
        blob: Blob(vec![]),
        plans_a: vec![],
        plans_b: vec![],
        hoods_a: vec![],
        hoods_b: vec![],
        type1c: vec![],
        vehicles: vec![],
        f_17c: 0,
        f_180: 0,
        // global 0x79BE28 (the next plan id): `Game_save` writes it into every lieutenant record, the port keeps it
        // in the records (`plans::world::next_plan_id`, the largest), so a new record starts with it, not 0
        // (docs/tick-compare.md E: a hood promoted on arrest mid-week, `Hood_arrest` 0x6F8F90)
        g_79be28: crate::plans::world::next_plan_id(w) as u32,
    };
    // Links (run 13 soak; EmuCases golden run 14 hoodlist, tests/run14_hoodlist.rs): from a hood 0x499F80 ->
    // 0x6F8A70 -> 0x461300 copies `+0x74 +0x78 +0xBC +0xC0`, then `+0xC0` = itself; from a lieutenant 0x499F30 ->
    // 0x461080 (HoodBase copy) copies `+0x74 +0x78` only and keeps `Hood1F_ctor` 0x48C950's `+0xBC` = 0 and
    // `+0xC0` = itself.
    let fields: &[&str] = if from_lt { &["+0x74", "+0x78"] } else { &["+0x74", "+0x78", "+0xBC"] };
    let links = copied_links(w, from, fields);
    // Every caller (0x680E40, Hood_arrest 0x6F8F90, 0x67F2F0, the AI hires in 0x6D0000.., 0x670000..) calls the
    // old object's vt `+8` right after: it stays as a retired state-3 copy (run 14 retire2).
    retire(w, from);
    let new = w.add_object(Class::T1F, ObjData::T1F(Box::new(lt)), None);
    // Entity_copy (0x7128B0) places the copy immediately, before the next
    // squad member joins the same tile. Building fights use this list order.
    w.place_on_map(new);
    copy_flags64(w, new);
    w.obj_mut(new).links.extend(links);
    crate::patrol::officer::set_link(w, new, "+0xC0", Some(new));
    w.reindex();
    refresh_attitudes(w, new);
    // 0x499F80 names the team (0x499F30 does not)
    if !from_lt {
        if let Some(b) = team_name_from_assets(w, new) {
            if let ObjData::T1F(p) = &mut w.obj_mut(new).data {
                p.blob = Blob(b);
            }
        }
    }
    Some(new)
}

// ---------------------------------------------------------------------------------------------------------------
// Moving hoods between the pool and the lieutenants; promotion and demotion

/// Where a hood of the gang is: the lieutenant whose squad holds him (`None` = the pool).
pub fn squad_of(w: &World, g: ObjId, id: ObjId) -> Option<Option<ObjId>> {
    if in_list(w, g, "hoods_a", id) || in_list(w, g, "hoods_b", id) {
        return Some(None);
    }
    for field in ["t1f_a", "t1f_b"] {
        for &lt in w.obj(g).child_list(field) {
            if ["hoods", "hoods_a", "hoods_b"].iter().any(|f| in_list(w, lt, f, id)) {
                return Some(Some(lt));
            }
        }
    }
    None
}

fn is_lieutenant(w: &World, g: ObjId, lt: ObjId) -> bool {
    w.obj(g).child_list("t1f_a").contains(&lt) || w.obj(g).child_list("t1f_b").contains(&lt)
}

/// The send-hood-to-pool action (`OrgSend_to_pool` 0x67E3F0, kind 7): the lieutenant drops the hood (vtable `+0x15C`,
/// 0x48DC70), `+0xBC` = `+0xC0` = 0, and he is appended to the gang's pool `+0x13C`.
pub fn send_to_pool(w: &mut World, g: ObjId, id: ObjId) -> Result<(), ActionError> {
    match squad_of(w, g, id) {
        Some(Some(_)) => {
            place_hood(w, g, id, None);
            Ok(())
        }
        _ => Err(ActionError::NotFound),
    }
}

/// Giving a hood to a lieutenant: from the pool (0x67ED30, kind 8: out of `+0x13C`) or from another lieutenant
/// (0x67F9A0 / 0x67FB50, kind 10); `Lieutenant_add_hood` 0x48DE90 appends him to the squad `+0x1A0`
/// (`+0xBC` = 0, `+0xC0` = the lieutenant).
pub fn assign(w: &mut World, g: ObjId, id: ObjId, lt: ObjId) -> Result<(), ActionError> {
    if !is_lieutenant(w, g, lt) {
        return Err(ActionError::NotFound);
    }
    match squad_of(w, g, id) {
        Some(Some(cur)) if cur == lt => Ok(()),
        Some(_) => {
            place_hood(w, g, id, Some(lt));
            Ok(())
        }
        None => Err(ActionError::NotFound),
    }
}

/// The promote action (0x67DC90 from a squad, kind 6; 0x67F2F0 from the pool, kind 9): the hood leaves his
/// lieutenant / the pool, a new lieutenant is made from him (0x499F80), his demand and wage become
/// `HoodBase_demand_kept(0x1F)` 0x460870 (base 100, `+0x9A` kept unless the new value is more than 20 above
/// it), the hood object is removed and the lieutenant appended to gang `+0xFC`. Returns the new lieutenant.
pub fn promote(w: &mut World, g: ObjId, id: ObjId) -> Result<ObjId, ActionError> {
    if squad_of(w, g, id).is_none() {
        return Err(ActionError::NotFound);
    }
    if w.obj(id).class != Class::Hood {
        return Err(ActionError::WrongClass);
    }
    let new = make_lieutenant(w, id).ok_or(ActionError::WrongClass)?;
    let wage = demand_kept(w, new, HoodClass::Lieutenant);
    if let Some(h) = hb_mut(&mut w.obj_mut(new).data) {
        h.wage_paid = wage as u16;
        h.wage_demanded = wage as u16;
    }
    attach(w, new, g, "t1f_a");
    Ok(new)
}

/// The demote action (0x67D3D0, kind 5): his squad goes to the pool (vtable `+0x158`, [`release_squad`]), his
/// order plans `+0x200` are cancelled (0x687E10), a plain hood is made from him (0x6F8C60, `+0xBC` = `+0xC0` = 0)
/// and appended to the pool `+0x13C`; the lieutenant is removed. His wage stays. Returns the new hood.
/// 0x687E10 (thiscall on the organiser, ECX = the Org object, once per plan) touches no person or order: it builds a
/// map grid of the plan's tiles by order type (point, area, block inner tiles; tile vt `+0x70` `Tile_mark_building`)
/// and ORs it (0x412420) into an organiser grid (Org `+0x3108`; type 9, a build order, ORs its lot into another one and
/// re-runs `Org_build_lot_grids` 0x5AF9B0).
/// Organiser (UI) state only, not part of this sim action (run 49 d4, decompile 0x687E10 / 0x67D3D0).
pub fn demote(w: &mut World, g: ObjId, lt: ObjId) -> Result<ObjId, ActionError> {
    if !is_lieutenant(w, g, lt) {
        return Err(ActionError::NotFound);
    }
    release_squad(w, g, lt);
    let h = convert_to_hood(w, lt).ok_or(ActionError::WrongClass)?;
    clear_links(w, h, &["+0xBC", "+0xC0"]);
    attach(w, h, g, "hoods_a");
    Ok(h)
}

/// The organiser's own end of 0x67D3D0 (0x67D540..0x67D5A8): the demoted man `h`'s id goes on the gang's list `+0x29C`
/// unless it is there already; the next week start raises his hostility to his own gang and empties the list
/// (`human_turn::seen_ids`). The computer gangs' demotions do not note it.
pub fn note_demoted(w: &mut World, g: ObjId, h: ObjId) {
    let Some(gid) = w.obj(h).data.game_id() else { return };
    let ids = &mut gang_mut(w, g).ids;
    if !ids.contains(&gid) {
        ids.push(gid);
    }
}

/// The end of the organiser's Promote (0x67DD98 from a squad, 0x67F4BF from the pool): the promoted man `l` is no longer
/// on that list.
pub fn forget_demoted(w: &mut World, g: ObjId, l: ObjId) {
    let gid = w.obj(l).data.game_id();
    gang_mut(w, g).ids.retain(|&x| Some(x) != gid);
}

// ---------------------------------------------------------------------------------------------------------------
// Accountant and diplomacy settings

/// The accountant's "Evade Tax" switch (`OrgSet_evade_tax` 0x680530, kind 0x2C): accountant `+0xF8` = 1 / 0.
pub fn set_evade_tax(w: &mut World, accountant: ObjId, on: bool) -> bool {
    match &mut w.obj_mut(accountant).data {
        ObjData::T1A(a) => {
            a.keeps_cut = u8::from(on);
            true
        }
        _ => false,
    }
}

/// The accountant's "Evade Tax" switch, read back.
pub fn evade_tax(w: &World, accountant: ObjId) -> Option<bool> {
    match &w.obj(accountant).data {
        ObjData::T1A(a) => Some(a.keeps_cut != 0),
        _ => None,
    }
}

/// Diplomacy page (`Diplomacy_set_offer` 0x74EF40, kind 0x2D): the stance the player offers gang `target`:
/// byte `+0x4BF + target` of gang `g` (0 Alliance … 4 War as the stances `+0x4BB`). The week reads it in
/// `Gang_apply_offers` 0x6DDE60 (`human_turn::apply_offers`, `gang_ai_handlers9::apply_offers` for the computer gangs):
/// stance = offer, stance weight = 2 + 5 x offer; the Diplomacy page shows the other gangs' offers to the player
/// (game organiser).
pub fn set_offer(w: &mut World, g: ObjId, target: u8, stance: u8) {
    if usize::from(target) < w.gang_bytes() {
        gang_mut(w, g).diplomacy_offer[usize::from(target)] = stance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_rank_places_the_copy_at_the_head_of_its_tile() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(GameList::Hoods).iter().chain(w.list(GameList::MixedA)).copied()
            .find(|&id| w.obj(id).class == Class::Hood && w.tile_people.tile_of(id).is_some()).expect("a hood on the map");
        let (x, y) = w.tile_people.tile_of(id).unwrap();
        let lt = make_lieutenant(&mut w, id).unwrap();
        assert_eq!(w.tile_people.at(x, y).first(), Some(&lt));
        assert!(!w.tile_people.at(x, y).contains(&id));
        let hood = convert_to_hood(&mut w, lt).unwrap();
        assert_eq!(w.tile_people.at(x, y).first(), Some(&hood));
        assert!(!w.tile_people.at(x, y).contains(&lt));
    }

    /// `Actor_copy` 0x5A18C0 leaves out bits 20-23 (whom he tipped off about) and 30-31 (age) of `+0x24`: the new
    /// object starts without them, the retired one keeps them. Found in a recorded campaign (week 27): a gangster who
    /// had tipped off about gang 1 became a hood when his gang got a new boss.
    #[test]
    fn a_change_of_rank_forgets_whom_he_tipped_off_about() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(GameList::Hoods).iter().chain(w.list(GameList::MixedA)).copied()
            .find(|&id| w.obj(id).class == Class::Hood).expect("a hood");
        let bits = |w: &World, id: ObjId| w.obj(id).data.actor().unwrap().bits_24.0.clone();
        let mark = |w: &mut World, id: ObjId| {
            let b = &mut w.obj_mut(id).data.actor_mut().unwrap().bits_24.0;
            (b[8], b[9]) = (b[8] | 2, b[9] | 1);
        };
        mark(&mut w, id);
        let lt = make_lieutenant(&mut w, id).unwrap();
        assert_eq!((bits(&w, id)[8] & 0xF, bits(&w, id)[9] & 3), (2, 1), "the old object keeps them");
        assert_eq!((bits(&w, lt)[8] & 0xF, bits(&w, lt)[9] & 3), (0, 0));
        mark(&mut w, lt);
        let before = bits(&w, lt);
        let hood = convert_to_hood(&mut w, lt).unwrap();
        let after = bits(&w, hood);
        assert_eq!((after[8] & 0xF, after[9] & 3), (0, 0));
        assert_eq!(after[..8], before[..8], "the other fields are copied");
    }

    #[test]
    fn plea_can_resolve_to_its_own_event_even_after_a_reload() {
        use formats::save::objects::person::CrimeEvent;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let tables = formats::tables::Tables::load(&dir).unwrap();
        for fix in [false, true] {
            let mut w = World::from_save(save.clone(), tables.clone());
            let police = w.lists.t21.unwrap();
            let person = w.gangs[0].boss;
            let id = free_plea_id(&w);
            let event = CrimeEvent {
                pos: w.obj(person).data.entity().unwrap().pos.clone(), crime_type: 1, event_id: id,
                bits_14a: 2, bits_14b: 0, bits_14c: 0, evidence: 0, weeks_left: 1, owner: 0, f_07: 0, room: 0,
            };
            let original = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(event)), Some((police, "events")));
            w.event_counter = id;
            event_copy_closed(&mut w, police, original, person, 0, fix);
            let copy = *w.obj(police).child_list("events").last().unwrap();
            assert_ne!(copy, original);
            let case = w.game.chunk16.len() - 1;
            assert_eq!(crate::court_week::case_event(&w, case), Some(if fix { copy } else { original }));
            assert_eq!(crate::court_week::find_event(&w, true, id), Some(original));
        }
    }

    /// A copied person gets copies of his queued orders and of his current one (0x569660, 0x4A4610), and each copy
    /// takes an order serial, also when the copy is a new lieutenant.
    #[test]
    fn a_new_lieutenant_takes_an_order_serial_for_each_order_he_had() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(GameList::Hoods).iter().chain(w.list(GameList::MixedA)).copied().find(|&id| w.obj(id).class == Class::Hood).expect("a hood");
        let order = formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut w.order_serial), steps: Vec::new() };
        if let ObjData::Hood(p) = &mut w.obj_mut(id).data {
            p.base.routes = vec![order.clone(), order.clone()];
            p.base.base.base.route = Some(order);
        }
        let before = w.order_serial;
        make_lieutenant(&mut w, id).unwrap();
        assert_eq!(w.order_serial, before.wrapping_add(3));
    }

    /// 0x67D3D0 notes a demoted lieutenant on the gang's list `+0x29C`; the next week start raises his hostility to his own
    /// gang. 0x67DC90 / 0x67F2F0 (Promote) take him off again.
    #[test]
    fn a_demoted_lieutenant_resents_it_unless_promoted_again() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let (Ok(tables), Ok(raw)) = (formats::tables::Tables::load(&dir), dir.read("Scenarios/Scene1.dat")) else { return };
        let mut w = World::from_save(formats::save::parse(&raw).unwrap(), tables);
        let g = w.gangs.iter().map(|x| x.boss).find(|&g| w.obj(g).child_list("t1f_a").len() >= 2).unwrap();
        let lts = w.obj(g).child_list("t1f_a").to_vec();
        let id = |w: &World, o: ObjId| w.obj(o).data.game_id().unwrap();
        let ids = |w: &World| match &w.obj(g).data { ObjData::Gang(d) => d.ids.clone(), _ => unreachable!() };
        let (a, b) = (id(&w, lts[0]), id(&w, lts[1]));
        let first = demote(&mut w, g, lts[0]).unwrap();
        let second = demote(&mut w, g, lts[1]).unwrap();
        assert!(ids(&w).is_empty(), "a computer gang's demotion");
        for h in [first, second, second] {
            note_demoted(&mut w, g, h);
        }
        assert_eq!(ids(&w), [a, b]);
        let again = promote(&mut w, g, first).unwrap();
        forget_demoted(&mut w, g, again);
        assert_eq!(ids(&w), [b], "promoted again");
        let me = gang_mut(&mut w, g).gang_index;
        let before = w.obj(second).data.actor().unwrap().hostility[usize::from(me)];
        assert_eq!(crate::human_turn::seen_ids(&mut w, g), 1);
        assert_eq!(w.obj(second).data.actor().unwrap().hostility[usize::from(me)], before.saturating_add(0x20));
        assert!(ids(&w).is_empty());
    }

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn saving_a_team_move_uses_the_new_leader() {
        use crate::patrol::officer::set_link;
        use crate::world::Ref;

        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let g = w.gangs.iter().map(|gang| gang.boss).find(|&g| w.obj(g).child_list("t1f_a").len() >= 2).unwrap();
        let leaders = w.obj(g).child_list("t1f_a");
        let (first, next) = (leaders[0], leaders[1]);
        let template = w.list(GameList::Hoods).iter().chain(w.list(GameList::MixedA))
            .find(|&&id| w.obj(id).class == Class::Hood).expect("hood template");
        let id = w.add_object(Class::Hood, w.obj(*template).data.clone(), Some((g, "any")));
        let check = |w: &World, leader: Option<ObjId>| {
            assert_eq!(squad_of(w, g, id), Some(leader));
            assert_eq!(w.obj(id).owner, Some((leader.unwrap_or(g), "hoods_a")));
            assert_eq!(w.obj(id).link("+0x74").and_then(Ref::obj), Some(g));
            assert_eq!(w.obj(id).link("+0xBC"), None);
            assert_eq!(w.obj(id).link("+0xC0").and_then(Ref::obj), leader);
        };

        assert_eq!(hire(&mut w, g, id, Hire::Team(first)), Ok(id));
        check(&w, Some(first));
        assert_eq!(assign(&mut w, g, id, g), Err(ActionError::NotFound));
        check(&w, Some(first));
        set_link(&mut w, id, "+0xBC", Some(first));
        send_to_pool(&mut w, g, id).unwrap();
        check(&w, None);
        assign(&mut w, g, id, next).unwrap();
        check(&w, Some(next));
        set_link(&mut w, id, "+0xBC", Some(next));
        assign(&mut w, g, id, first).unwrap();
        check(&w, Some(first));

        let other = w.add_object(Class::Hood, w.obj(id).data.clone(), Some((g, "any")));
        set_link(&mut w, other, "+0xBC", Some(first));
        set_link(&mut w, other, "+0xC0", Some(first));
        assert_eq!(hire(&mut w, g, other, Hire::Pool), Ok(other));
        assert_eq!(squad_of(&w, g, other), Some(None));
        assert_eq!(w.obj(other).link("+0xBC"), None);
        assert_eq!(w.obj(other).link("+0xC0"), None);
    }

    /// `HoodBase` "added to a gang" 0x6D8D10 (`add_member`): the person's `+0x74` = that gang (hoods.md, "join"). The
    /// save's reference writer reads this link (`refs.gangs[].t1a.base.f_74`), so a person hired during a played week
    /// keeps his gang pointer in the save, as the original's does (ticked loop, week 5: three gangs' accountants were
    /// the only difference of that week's save). Skipped without the install.
    /// `HoodBase_dtor` 0x4633C0 -> `OrderQueue_dtor` 0x569230 (commit `8139079`): a retired person's `+0x88` queue is
    /// freed, so the copy saved in chunk 15 has no queued routes. Skipped without the install.
    #[test]
    fn retire_later_waits_for_the_flush_and_release_retires_the_copy_first() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone());
            let found = (0..w.gangs.len()).find_map(|i| {
                let boss = w.gangs[i].boss;
                w.obj(boss).child_list("t1f_a").first().copied().map(|lt| (boss, lt))
            });
            let Some((boss, lt)) = found else { continue };
            // retire_later: off the list until the flush, then at its end
            let hoods: Vec<ObjId> = w.obj(boss).child_list("hoods_a").to_vec();
            let Some(&h) = hoods.first() else { continue };
            retire_later(&mut w, h);
            assert!(!w.list(GameList::Objects).contains(&h));
            assert_eq!(w.retire_later, vec![h]);
            flush_retired(&mut w);
            assert_eq!(w.list(GameList::Objects).last(), Some(&h));
            assert!(w.retire_later.is_empty());
            // release of a lieutenant who is not alive: the plain-hood copy is retired first, the old object last
            if let Some(a) = w.obj_mut(lt).data.actor_mut() {
                a.bits_24b = 1;
            }
            let n = w.objects.len();
            release(&mut w, boss, lt);
            let list = w.list(GameList::Objects).to_vec();
            let (old, copy) = (list.iter().position(|&x| x == lt), list.iter().position(|&x| x.index() >= n));
            assert!(copy.is_some() && old.is_some(), "both are in the +0x24 list");
            assert!(copy < old, "the copy came first: {copy:?} / {old:?}");
            return;
        }
    }

    /// 0x4E05D0 ends with `+0x154` = 0 (0x4E060F), for a gangster and a lieutenant. Skipped without the install.
    #[test]
    fn a_retired_gangster_names_no_car() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped the retired gangster test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        for class in [Class::T1C, Class::T1F] {
            let Some(k) = w.objects.iter().position(|o| o.class == class) else { panic!("{class:?} in Scene 1") };
            let id = ObjId(k as u32);
            // any object will do as the car: only the link counts
            let car = w.gangs[0].boss;
            crate::patrol::officer::set_link(&mut w, id, "+0x154", Some(car));
            retire(&mut w, id);
            assert!(w.obj(id).link("+0x154").is_none(), "{class:?}");
        }
    }

    #[test]
    fn retire_frees_the_order_queue() {
        use crate::world::Ref;
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut found = None;
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = World::from_save(save, tables.clone());
            let ids = (0..w.objects.len() as u32).map(ObjId).collect::<Vec<_>>();
            if let Some(id) = ids.into_iter().find(|&id| {
                matches!(w.obj(id).class, Class::T1C | Class::T1F | Class::Hood)
                    && w.obj(id).data.hood_base().is_some_and(|h| !h.routes.is_empty())
            }) {
                found = Some((w, id));
                break;
            }
        }
        let Some((mut w, id)) = found else { return };
        let before = w.obj(id).data.hood_base().map_or(0, |h| h.routes.len());
        assert!(before > 0, "the fixture has a queued route");
        retire(&mut w, id);
        assert_eq!(w.obj(id).data.hood_base().map_or(0, |h| h.routes.len()), 0, "the queue is freed with him");
        assert!(w.list(GameList::Objects).contains(&id), "he is in the +0x24 list");
        assert!(w.obj(id).links.iter().all(|l| !l.field.starts_with("routes")), "the queue links are gone");
        let _ = Ref::Null;
    }

    #[test]
    fn released_breakaway_hood_blames_the_marked_gang_but_remembers_his_employer() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let (g, id) = w.gangs.iter().find_map(|slot| {
            w.obj(slot.boss).child_list("hoods_a").first().map(|&h| (slot.boss, h))
        }).expect("a gang with a free hood");
        let employer = usize::from(gang_index(&w, g));
        let marked = (employer + 1) % w.gangs.len();
        let h = hb_mut(&mut w.obj_mut(id).data).unwrap();
        h.flags = (h.flags & !0x1F) | marked as u32;
        h.base.base.base.hostility[marked] = 0;
        h.base.base.base.hostility[employer] = 0;
        release(&mut w, g, id);
        let actor = w.obj(id).data.actor().unwrap();
        assert_eq!(actor.hostility[marked], 0x40);
        assert_eq!(actor.hostility[employer], 0);
        assert_eq!(w.obj(id).link("+0x78").and_then(crate::world::Ref::obj), Some(g));
    }

    #[test]
    fn add_member_sets_the_gang_link() {
        use crate::world::Ref;
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut found = None;
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = World::from_save(save, tables.clone());
            let Some(gid) = w.gangs.first().map(|x| x.boss) else { continue };
            let ids = (0..w.objects.len() as u32).map(ObjId).collect::<Vec<_>>();
            // a plain hood (0x1D) that is in no gang: the people for hire
            let p = ids.into_iter().find(|&id| {
                w.obj(id).class == Class::Hood && w.obj(id).link("+0x74").and_then(Ref::obj).is_none()
            });
            if let Some(p) = p {
                found = Some((w, gid, p));
                break;
            }
        }
        let Some((mut w, gid, p)) = found else { return };
        add_member(&mut w, gid, p);
        assert_eq!(w.obj(p).link("+0x74").and_then(Ref::obj), Some(gid), "the hired hood points at his new gang");
        // the gang bits `+0x84 & 0x1F` name the same gang (the join's other effect, unchanged)
        let gi = gang_index(&w, gid);
        assert_eq!((w.obj(p).data.hood_base().unwrap().flags & 0x1F) as u8, gi);
    }

    #[test]
    fn team_name_text_uses_first_name_and_english_apostrophe_rule() {
        assert_eq!(team_name_text(b"James".to_vec()), b"James' team\0");
        assert_eq!(team_name_text(b"Bob".to_vec()), b"Bob's team\0");
        assert_eq!(team_name_text(Vec::new()), b"'s team\0");
    }

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn wage_demand_before_and_after_hiring() {
        use crate::gang_slots::GangBytes;
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let template = w.list(GameList::Hoods).iter().chain(w.list(GameList::MixedA))
            .find(|&&id| w.obj(id).class == Class::Hood).expect("hood template");
        let mut data = w.obj(*template).data.clone();
        let hood = hood_part_mut(&mut data).unwrap();
        hood.skills = [0; 10];
        hood.base.intelligence = 0;
        hood.base.flags = 15;
        hood.base.wage_demanded = 0;
        let actor = &mut hood.base.base.base.base;
        actor.hostility = GangBytes::from_le_bytes([12, 28, 44, 60, 76, 92, 108, 124]);
        actor.fear = GangBytes::from_le_bytes([4, 8, 12, 16, 20, 24, 28, 32]);
        let gang = w.gangs[2].boss;
        let id = w.add_object(Class::Hood, data, Some((gang, "any")));

        assert_eq!(demand_now(&w, id), 50);
        assert_eq!(demand_kept(&w, id, HoodClass::Lieutenant), 100);
        for (g, expected) in [(0, 52), (1, 55), (2, 58), (3, 61), (4, 50), (15, 50)] {
            assert_eq!(demand_formula(&wage_inputs(&w, id, g).unwrap()), expected, "gang {g}");
        }
        assert_eq!(hire(&mut w, gang, id, Hire::Pool), Ok(id));
        let h = w.obj(id).data.hood_base().unwrap();
        assert_eq!((h.flags & 31, h.wage_paid, h.wage_demanded), (2, 58, 58));

        w.gangs.resize(8, w.gangs[0].clone());
        for (g, expected) in [(4, 64), (7, 73), (15, 50)] {
            assert_eq!(demand_formula(&wage_inputs(&w, id, g).unwrap()), expected, "Fan gang {g}");
        }
    }

    /// Golden values from `Gang_add_member` 0x6D8D10 run in the emulator on fabricated people with the real vtables
    /// (tools/actioncases.py; move and attitude virtuals stubbed): (type, gang index, intelligence, skills,
    /// hostility, fear, `+0x84` before, weapon) → (`+0x9A` = `+0x7E`, `+0x84` after, stock index counted).
    #[test]
    fn add_member_golden() {
        let s = |v: [u8; 10]| Some(v);
        #[allow(clippy::type_complexity)]
        let cases: [(u8, u8, u8, Option<[u8; 10]>, u8, u8, u32, u8, (i16, u32, Option<usize>)); 6] = [
            (0x1D, 0, 200, s([10, 20, 30, 40, 50, 60, 53, 52, 0, 63]), 150, 40, 0x0F, 1, (182, 256, Some(3))),
            (0x1D, 2, 0, s([0; 10]), 10, 250, 0x40000F, 9, (-10, 4195330, Some(1))),
            (0x1D, 1, 255, s([63; 10]), 200, 0, 0x0F, 3, (295, 513, Some(4))),
            (0x1D, 3, 99, s([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), 250, 3, 0x20000F, 10, (144, 2099203, Some(0))),
            (0x1A, 1, 120, None, 90, 80, 0x0F, 0, (147, 513, None)),
            (0x1D, 0, 77, s([55, 54, 53, 0, 0, 0, 0, 0, 0, 1]), 0, 0, 0x0F, 2, (117, 256, Some(2))),
        ];
        for (k, &(t, gi, intel, skills, hostility, fear, f84, weapon, want)) in cases.iter().enumerate() {
            let i = WageInputs {
                class: HoodClass::from_type(t).unwrap(),
                abilities: Abilities { intelligence: intel, skills },
                hostility,
                fear,
            };
            let stock = if skills.is_some() { weapon_stock(weapon) } else { None };
            assert_eq!((demand_formula(&i), joined_flags(f84, gi), stock), want, "case {k}");
        }
    }

    /// Golden values from `HoodBase_demand_kept` 0x460870(class) in the emulator (tools/actioncases.py):
    /// (class argument, current demand) → result, for a hood with intelligence 200 and the skills of case 0 above
    /// (hostility 150, fear 40), and a weak hood (intelligence 50, skills 5, fear 255) as 0x1D and 0x1E.
    #[test]
    fn demand_kept_golden() {
        let strong = Abilities { intelligence: 200, skills: Some([10, 20, 30, 40, 50, 60, 53, 52, 0, 63]) };
        let weak = Abilities { intelligence: 50, skills: Some([5; 10]) };
        let cases = [(strong, 150, 40, 0x1F, 90, 232), (strong, 150, 40, 0x1F, 250, 250), (strong, 150, 40, 0x1F, 235, 235), (weak, 0, 255, 0x1D, 0, 0), (weak, 0, 255, 0x1E, 0, 0)];
        for (k, &(a, hostility, fear, class, cur, want)) in cases.iter().enumerate() {
            let class = HoodClass::from_type(class).unwrap();
            let i = WageInputs { class, abilities: a, hostility, fear };
            let got = if class == HoodClass::Boss { 0 } else { keep_demand(demand_formula(&i), cur) };
            assert_eq!(got, want, "case {k}");
        }
    }

    /// Week 25.011 (skipped without the install): the world, for the gang-list actions.
    fn week25_world() -> Option<World> {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let tables = formats::tables::Tables::load(&g).ok()?;
        let bytes = std::fs::read(g.path("Saved Games").join("Week 25.011")).ok()?;
        Some(World::from_save(formats::save::parse(&bytes).ok()?, tables))
    }

    /// A gangster who becomes a plain hood keeps his order, his goals and whom they aim at (`Person_copy` 0x4A4610).
    #[test]
    fn a_converted_gangster_keeps_the_targets_of_his_goals() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let lt = (0..w.gangs.len()).find_map(|g| w.obj(w.gangs[g].boss).child_list("t1f_a").first().copied()).unwrap();
        let aim = w.lists.residents[0];
        let mut serial = w.order_serial;
        let mut head = crate::tick::people::new_order(&mut serial);
        head.f_10 = 3;
        let goal = || formats::save::objects::person::Step { kind: 3, args: formats::save::objects::person::StepArgs::C { f_0c: 0, f_0d: 0, pos: formats::save::objects::Pos { x: 5, y: 5, f_4: 0, f_5: 0 } }, f_4: 0 };
        hb_mut(&mut w.obj_mut(lt).data).unwrap().base.base.route = Some(formats::save::objects::person::Route { head: head.clone(), steps: vec![goal()] });
        hb_mut(&mut w.obj_mut(lt).data).unwrap().routes = vec![formats::save::objects::person::Route { head, steps: vec![goal()] }];
        let aims = [("route.step", [0, 0, 0]), ("route.+0x1C", [0; 3]), ("routes_88.step", [0, 0, 0]), ("routes_88.+0x1C", [0; 3])];
        w.obj_mut(lt).links.retain(|l| !l.field.starts_with("route"));
        for (field, at) in aims {
            w.obj_mut(lt).links.push(crate::world::Link { field, at, target: crate::world::Ref::To(aim) });
        }
        let h = convert_to_hood(&mut w, lt).unwrap();
        for (field, at) in aims {
            assert!(w.obj(h).links.iter().any(|l| l.field == field && l.at == at && l.target == crate::world::Ref::To(aim)), "{field}");
        }
    }

    /// `Gangster_hoods_to_pool` 0x4D9720's tail (decompiled at the end of the `+0x114` move loop): every moved hood
    /// gets `+0xC0 = 0` and `+0xBC = 0`. The weekly's save fix (0x6635D0) otherwise follows the retired gangster
    /// to the plain-hood copy and keeps a link the original has as NULL (tenth save week 7).
    #[test]
    fn gangster_hoods_to_pool_clears_the_moved_hoods_links() {
        let Some(mut w) = week25_world() else { return };
        // a gangster (a lieutenant's type 0x1C) with a hood squad
        let mut found = None;
        for gi in 0..w.gangs.len() {
            let gang = w.gangs[gi].boss;
            for lt in w.obj(gang).child_list("t1f_a").to_vec() {
                for c in w.obj(lt).child_list("type1c").to_vec() {
                    if !w.obj(c).child_list("hoods").is_empty() {
                        found = Some((gang, c));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((gang, c)) = found else { panic!("Week 25.011 has no gangster with a squad") };
        let moved = w.obj(c).child_list("hoods").to_vec();
        for &h in &moved {
            crate::patrol::officer::set_link(&mut w, h, "+0xBC", Some(c));
            crate::patrol::officer::set_link(&mut w, h, "+0xC0", Some(h));
        }
        gangster_hoods_to_pool(&mut w, gang, c);
        for h in moved {
            assert_eq!(w.obj(h).link("+0xBC"), None, "hood {h:?} +0xBC");
            assert_eq!(w.obj(h).link("+0xC0"), None, "hood {h:?} +0xC0");
            assert_eq!(w.obj(h).owner, Some((gang, "hoods_a")), "hood {h:?} in the gang's pool");
        }
    }

    #[test]
    fn actor_dtor_uses_each_slot_tag_to_decrement_its_gang_counter() {
        // Fabricated Actor_dtor layout from the Week_end capture: +0x2C has these two targets and +0x51
        // stores gang 2 in each slot. The existing unseen_by_gang path consumes the emitted tags.
        let seen = [ObjId(0x1441), ObjId(0x15AF)];
        let mut gang_counters = [0i32; 4];
        gang_counters[2] = 2;
        let mut notified = Vec::new();
        actor_dtor_unsee(&seen, 0b0000_1010, |id, gang| {
            notified.push((id, gang));
            gang_counters[usize::from(gang)] -= 1;
        });
        assert_eq!(notified, [(ObjId(0x1441), 2), (ObjId(0x15AF), 2)]);
        assert_eq!(
            gang_counters[2], 0,
            "both captured targets decrement gang 2"
        );

        let mut slot_counters = [0i32; 4];
        slot_counters[1] = 1;
        slot_counters[2] = 1;
        let mut slot_tags = Vec::new();
        actor_dtor_unsee(&seen, 0b0000_0110, |id, gang| {
            slot_tags.push((id, gang));
            slot_counters[usize::from(gang)] -= 1;
        });
        assert_eq!(slot_tags, [(ObjId(0x1441), 2), (ObjId(0x15AF), 1)]);
        assert_eq!(
            slot_counters[1..3], [0, 0],
            "slot 1 decodes bits 2-3"
        );
    }

    #[test]
    fn byte_add_clamps() {
        let mut v = crate::gang_slots::GangBytes::from_le_bytes([250, 3, 0, 9]);
        byte_add(&mut v, 0, 16, 4);
        byte_add(&mut v, 1, -16, 4);
        byte_add(&mut v, 3, 4, 4);
        byte_add(&mut v, 7, 4, 4);
        byte_add(&mut v, 5, 4, 4);
        assert_eq!(v.bytes(), [255, 0, 0, 13, 0, 0, 0, 0]);
        byte_add(&mut v, 5, 4, 8);
        assert_eq!(v.bytes(), [255, 0, 0, 13, 0, 4, 0, 0]);
    }
}
