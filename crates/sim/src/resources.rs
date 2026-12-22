// SPDX-License-Identifier: GPL-3.0-or-later
//! Organiser resources and lawyer actions (docs/systems/actions.md, message kinds 0x1B–0x22 and 0x2E).
//!
//! The resources page (organiser page 10, `sp_resources.spr`) moves weapons and vehicles between the gang's stock
//! and a holder (a lieutenant, the accountant or the lawyer) and trades them on the black market. The game-state
//! part of each action is in the remote appliers of `OrgMsg_apply` 0x687630 (the local versions do the same and then
//! redraw the page):
//!
//! | Kind | Applier | Action |
//! |-----:|---------|--------|
//! | 0x1B | 0x6833C0 | give weapon `k` from the gang stock to a lieutenant |
//! | 0x1C | 0x683680 | take it back |
//! | 0x1D | 0x683980 | buy weapon `k` for a lieutenant: cash − price |
//! | 0x1E | 0x683D00 | sell a lieutenant's weapon `k`: cash + price |
//! | 0x1F | 0x6840A0 | give a vehicle of model `m` from the gang's vehicles (`+0x19C`) to a lieutenant (`+0x220`), the accountant (`+0xAC`) or the lawyer (`+0xEC`) (0x531880 / 0x531CF0) |
//! | 0x20 | 0x684440 | take it back (0x531880 / 0x531A60) |
//! | 0x21 | 0x6851D0 | buy a new vehicle of model `m` for the holder: cash − price (new car 0x5FA0D0 + 0x5FA220(model) / truck 0x605EB0, placed at the HQ `+0x2D0`, flag `+0x54 \|= 4`) |
//! | 0x22 | 0x686080 | sell the holder's vehicle of model `m`: cash + price (0x5320A0 / 0x5322F0: the vehicle is deleted) |
//! | 0x2E | 0x686B90 / 0x75D6E0 | lawyer page: cancel a bribe (remove the entry of the lawyer's list `+0xCC` whose `+4` is the target) |
//!
//! Weapon index `k` (the order of the page's rows) → gang stock / lieutenant count: 0 → `+0x32C` / `+0x184`,
//! 1 → `+0x33C` / `+0x194`, 2 → `+0x338` / `+0x190`, 3 → `+0x334` / `+0x18C`, 4 → `+0x330` / `+0x188`,
//! 5 → `+0x340` / `+0x198` (explosives). The page refuses a give when the lieutenant holds 200 of a kind and a
//! take-back when the stock holds 200 or more (0x5306E0 compares with 200 / 199).
//! Vehicle model `m` → vehicle: 0 → car kind 0 (sedan), 1 → truck (type 0x0C), 2 → car kind 1 (convertible).
//! Prices are the game's fixed table set by the game constructor (game `+0x2542` u16[6] weapons, `+0x254E` u16[3]
//! vehicles; not saved): the page buys at the full price (0x530E00) and sells at half (0x530EC0).

use crate::world::{Class, ObjData, ObjId, World};
use formats::save::objects::person::Gang;

/// Weapon prices, game `+0x2542` (index = page row).
pub const WEAPON_PRICES: [i32; 6] = [3000, 2000, 750, 750, 100, 500];
/// Vehicle prices, game `+0x254E` (index = model).
pub const VEHICLE_PRICES: [i32; 3] = [3000, 3000, 5000];
/// A holder or stock can hold at most this many of one weapon (the page's checks against 200).
pub const MAX_WEAPONS: u32 = 200;

/// Weapon row names, from the page's icons (`sp_resources.spr` 37, 39 … 47: two pistols, tommy gun, rifle, shotgun,
/// revolver, dynamite), which agree with combat.md's weapon of each stock.
pub const WEAPON_NAMES: [&str; 6] = ["Two pistols", "Tommy gun", "Rifle", "Shotgun", "Pistol", "Explosives"];
pub const VEHICLE_NAMES: [&str; 3] = ["Sedan", "Truck", "Convertible"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResError {
    /// Nothing of that kind to move / sell.
    NoneLeft,
    /// The target already holds the maximum.
    Full,
    /// Not enough cash.
    NoMoney,
    /// The holder is not a lieutenant / accountant / lawyer of the gang, or no template for a new vehicle.
    BadHolder,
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

fn stock_mut(g: &mut Gang, k: usize) -> &mut u32 {
    match k {
        0 => &mut g.stock_weapon10,
        1 => &mut g.stock_weapon3,
        2 => &mut g.stock_weapon1,
        3 => &mut g.stock_weapon2,
        4 => &mut g.stock_weapon9,
        _ => &mut g.stock_explosives,
    }
}

/// The gang's stock of weapon row `k`.
pub fn stock(w: &World, g: ObjId, k: usize) -> u32 {
    let mut c = gang(w, g).clone();
    *stock_mut(&mut c, k)
}

fn held_mut(w: &mut World, lt: ObjId, k: usize) -> Option<&mut u32> {
    match &mut w.obj_mut(lt).data {
        ObjData::T1F(p) => Some(match k {
            0 => &mut p.f_184,
            1 => &mut p.f_194,
            2 => &mut p.f_190,
            3 => &mut p.f_18c,
            4 => &mut p.f_188,
            _ => &mut p.f_198,
        }),
        _ => None,
    }
}

/// How many of weapon row `k` lieutenant `lt` holds (`+0x184..+0x198`).
pub fn held(w: &World, lt: ObjId, k: usize) -> u32 {
    match &w.obj(lt).data {
        ObjData::T1F(p) => [p.f_184, p.f_194, p.f_190, p.f_18c, p.f_188, p.f_198][k.min(5)],
        _ => 0,
    }
}

fn cash_add(w: &mut World, g: ObjId, d: i32) {
    let c = &mut gang_mut(w, g).cash;
    *c = (*c as i32).wrapping_add(d) as u32;
}

/// Kind 0x1B (0x6833C0): one weapon of row `k` from the stock to lieutenant `lt`.
pub fn give_weapon(w: &mut World, g: ObjId, lt: ObjId, k: usize) -> Result<(), ResError> {
    if held_mut(w, lt, k).is_none() {
        return Err(ResError::BadHolder);
    }
    if stock(w, g, k) == 0 {
        return Err(ResError::NoneLeft);
    }
    if held(w, lt, k) >= MAX_WEAPONS {
        return Err(ResError::Full);
    }
    *stock_mut(gang_mut(w, g), k) -= 1;
    *held_mut(w, lt, k).unwrap() += 1;
    Ok(())
}

/// Kind 0x1C (0x683680): one weapon of row `k` from lieutenant `lt` back to the stock.
pub fn take_weapon(w: &mut World, g: ObjId, lt: ObjId, k: usize) -> Result<(), ResError> {
    if held_mut(w, lt, k).is_none() {
        return Err(ResError::BadHolder);
    }
    if held(w, lt, k) == 0 {
        return Err(ResError::NoneLeft);
    }
    if stock(w, g, k) >= MAX_WEAPONS {
        return Err(ResError::Full);
    }
    *stock_mut(gang_mut(w, g), k) += 1;
    *held_mut(w, lt, k).unwrap() -= 1;
    Ok(())
}

/// Kind 0x1D (0x683980): buy one weapon of row `k` for lieutenant `lt` at the full price.
pub fn buy_weapon(w: &mut World, g: ObjId, lt: ObjId, k: usize) -> Result<(), ResError> {
    if held_mut(w, lt, k).is_none() {
        return Err(ResError::BadHolder);
    }
    if (gang(w, g).cash as i32) < WEAPON_PRICES[k] {
        return Err(ResError::NoMoney);
    }
    if held(w, lt, k) >= MAX_WEAPONS {
        return Err(ResError::Full);
    }
    cash_add(w, g, -WEAPON_PRICES[k]);
    *held_mut(w, lt, k).unwrap() += 1;
    Ok(())
}

/// Kind 0x1E (0x683D00): sell one of lieutenant `lt`'s weapons of row `k` at half the price.
pub fn sell_weapon(w: &mut World, g: ObjId, lt: ObjId, k: usize) -> Result<(), ResError> {
    if held(w, lt, k) == 0 {
        return Err(ResError::NoneLeft);
    }
    cash_add(w, g, WEAPON_PRICES[k] / 2);
    *held_mut(w, lt, k).unwrap() -= 1;
    Ok(())
}

/// The model of a vehicle object (see the module notes), `None` for other objects.
pub fn vehicle_model(w: &World, v: ObjId) -> Option<usize> {
    match &w.obj(v).data {
        ObjData::Truck(_) => Some(1),
        ObjData::Car(c) if c.kind == 0 => Some(0),
        ObjData::Car(c) if c.kind == 1 => Some(2),
        _ => None,
    }
}

/// The child list holding a holder's vehicles: a lieutenant's `+0x220`, the accountant's `+0xAC`, the lawyer's
/// `+0xEC`, the gang's `+0x19C`.
fn vehicle_field(w: &World, holder: ObjId) -> Option<&'static str> {
    match w.obj(holder).class {
        Class::T1F | Class::Gang => Some("vehicles"),
        Class::T1A | Class::T1B => Some("vehicle"),
        _ => None,
    }
}

/// The vehicles of a holder (or of the gang).
pub fn vehicles(w: &World, holder: ObjId) -> Vec<ObjId> {
    vehicle_field(w, holder).map(|f| w.obj(holder).child_list(f).to_vec()).unwrap_or_default()
}

/// How many vehicles of model `m` a holder has.
pub fn count_vehicles(w: &World, holder: ObjId, m: usize) -> usize {
    vehicles(w, holder).into_iter().filter(|&v| vehicle_model(w, v) == Some(m)).count()
}

fn move_vehicle(w: &mut World, from: ObjId, to: ObjId, m: usize) -> Result<(), ResError> {
    let (Some(ff), Some(tf)) = (vehicle_field(w, from), vehicle_field(w, to)) else { return Err(ResError::BadHolder) };
    // The accountant and the lawyer have one car slot (`+0xAC` / `+0xEC`).
    if tf == "vehicle" && !w.obj(to).child_list(tf).is_empty() {
        return Err(ResError::Full);
    }
    // 0x531880: the first vehicle of the model in the source list.
    let Some(v) = w.obj(from).child_list(ff).iter().copied().find(|&v| vehicle_model(w, v) == Some(m)) else {
        return Err(ResError::NoneLeft);
    };
    if let Some(c) = w.obj_mut(from).children.iter_mut().find(|c| c.field == ff) {
        c.ids.retain(|&x| x != v);
    }
    let o = w.obj_mut(to);
    match o.children.iter_mut().find(|c| c.field == tf) {
        Some(c) => c.ids.push(v),
        None => o.children.push(crate::world::ChildList { field: tf, ids: vec![v] }),
    }
    w.obj_mut(v).owner = Some((to, tf));
    Ok(())
}

/// Kind 0x1F (0x6840A0): a vehicle of model `m` from the gang's vehicles to `holder`.
pub fn give_vehicle(w: &mut World, g: ObjId, holder: ObjId, m: usize) -> Result<(), ResError> {
    move_vehicle(w, g, holder, m)
}

/// Kind 0x20 (0x684440): a vehicle of model `m` from `holder` back to the gang's vehicles.
pub fn take_vehicle(w: &mut World, g: ObjId, holder: ObjId, m: usize) -> Result<(), ResError> {
    move_vehicle(w, holder, g, m)
}

/// Kind 0x21 (0x6851D0, `OrgMsg_buy_vehicle`): a new vehicle of model `m` for `holder`, at the full price, placed at
/// the gang's HQ (`+0x2D0`). Sedan / convertible: `Car0D_ctor` 0x5FA0D0 + `Car0D_set_model` 0x5FA220(0 / 1) +
/// `Car0D_place_at` (vt `+0x3C`) + `+0x54 |= 4`, as the computer gangs' cars ([`crate::police_car::new_gang_car`]:
/// the constructor's colour draw, the placement's spiral and `+0x60` bit 7). Truck: `Truck0C_ctor` 0x605EB0 (colour
/// and sprite draws), sprite `+0xC` = 0x11 (the drawn one is overwritten), the truck's vt `+0x3C` 0x6060B0 (the same
/// body as `Car0D_place_at`: `Vehicle_place_at` 0x614E10, which sizes the part arrays by sprite 0x11, then the facing)
/// and `+0x54 |= 4`. The vehicle goes into the holder's slot / list (`+0xAC` / `+0xEC` / the gang's); then the empty
/// 0x5BBD70. A car still copies the unsaved defaults from a car of the World (as the police / gang cars).
pub fn buy_vehicle(w: &mut World, g: ObjId, holder: ObjId, m: usize) -> Result<(), ResError> {
    let Some(f) = vehicle_field(w, holder) else { return Err(ResError::BadHolder) };
    if f == "vehicle" && !w.obj(holder).child_list(f).is_empty() {
        return Err(ResError::Full);
    }
    if (gang(w, g).cash as i32) < VEHICLE_PRICES[m] {
        return Err(ResError::NoMoney);
    }
    let h = gang(w, g).pos_2d0.clone();
    let hq = crate::behaviour::Pos { x: h.x, y: h.y, sx: h.f_4 as i8, sy: h.f_5 as i8 };
    let map = w.place_map_shared();
    cash_add(w, g, -VEHICLE_PRICES[m]);
    let id = match m {
        1 => new_truck_at(w, &map, holder, f, hq),
        _ => crate::police_car::new_gang_car(w, &map, g, hq, if m == 2 { 1 } else { 0 }),
    };
    let Some(id) = id else { return Err(ResError::BadHolder) };
    if (holder, f) != (g, "vehicles") {
        crate::actions::attach(w, id, holder, f);
    }
    Ok(())
}

/// The truck of [`buy_vehicle`]: `Truck0C_ctor` 0x605EB0 ([`crate::goods_delivery::truck_ctor_draws`],
/// [`crate::goods_delivery::new_truck`]) with sprite 0x11, model template 3 (game `+0x2507`), placed at `at` by
/// 0x6060B0 (`Vehicle_place_at` 0x614E10 + the facing), owned (`+0x54 |= 4`), into `owner`'s list `field`.
fn new_truck_at(w: &mut World, map: &crate::map::Map, owner: ObjId, field: &'static str, at: crate::behaviour::Pos) -> Option<ObjId> {
    use crate::tick::vehicle_run::{pack_54, pack_60};
    let tb: [u8; 11] = w.values.vehicle_templates.get(33..44)?.try_into().ok()?;
    let (colour, _) = crate::goods_delivery::truck_ctor_draws(&mut w.rng);
    let mut t = crate::goods_delivery::new_truck(colour, 0x11);
    let parts = crate::police_car::sprite_parts(w, 0x11).unwrap_or(0);
    let v = &mut t.base;
    let (f54, f60, marks) = crate::police_car::place_new_vehicle(w, map, v, u32::from(colour & 0xF) << 3, tb, parts, at, None);
    // 0x6060B0 after 0x614E10: +0x0E = heading (one wrap), +0x10 = +0x0E + facings / 2 (one wrap), +0x0F = 0
    let n = tb[0].max(1);
    v.base.f_0e = v.f_48[2] % n;
    v.base.f_10 = (v.base.f_0e + n / 2) % n;
    v.base.f_0f = 0;
    v.b_0 = pack_54(f54 | 4);
    v.b_1 = pack_60(f60);
    w.tile_marks.extend(marks);
    let id = w.add_object(Class::Truck, ObjData::Truck(Box::new(t)), Some((owner, field)));
    w.place_on_map(id);
    Some(id)
}

/// Kind 0x22 (0x686080): sell `holder`'s vehicle of model `m` at half the price; the vehicle is deleted.
pub fn sell_vehicle(w: &mut World, g: ObjId, holder: ObjId, m: usize) -> Result<(), ResError> {
    let Some(v) = vehicles(w, holder).into_iter().find(|&v| vehicle_model(w, v) == Some(m)) else {
        return Err(ResError::NoneLeft);
    };
    cash_add(w, g, VEHICLE_PRICES[m] / 2);
    // 0x5320A0 / 0x5322F0: List_remove, then vtable +8 0x618CD0 (passengers not freed): retired into game list
    // +0x24 (run 15 vehicle15, was `remove_object`)
    crate::vehicle_retire::retire_vehicle(w, v, false);
    // The map drains retirements before pending placement marks. A purchase earlier in
    // this planning turn must not reserve the sold vehicle's stop again (0x618CD0).
    let stop = &w.obj(v).data.vehicle().unwrap().pos;
    let release = crate::police_car::TileMark { x: stop.x, y: stop.y, clear: 0xE0, set: 0 };
    w.tile_marks.push(release);
    Ok(())
}

#[cfg(test)]
#[test]
fn selling_before_the_first_tick_releases_the_purchase_stop() {
    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped vehicle sale test without scenario data");
        return;
    };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let mut w = World::from_save(save, tables);
    let g = w.gangs[0].boss;
    let holder = ObjId(w.objects.iter().position(|o| o.class == Class::T1F && o.child_list("vehicles").is_empty()).unwrap() as u32);
    gang_mut(&mut w, g).cash = VEHICLE_PRICES[0] as u32;
    buy_vehicle(&mut w, g, holder, 0).unwrap();
    let car = vehicles(&w, holder)[0];
    let stop = &w.obj(car).data.vehicle().unwrap().pos;
    let (x, y) = (i32::from(stop.x), i32::from(stop.y));
    let reserved = |w: &World| crate::tick::vehicle_leave::week_map(w).tile(x, y).unwrap().flags2c & 0x80;
    assert_eq!(reserved(&w), 0x80);
    sell_vehicle(&mut w, g, holder, 0).unwrap();
    assert_eq!(reserved(&w), 0);
}

/// One entry of the lawyer's bribe list (`+0xCC`, 0x0C bytes: `+0` / `+8` values, `+4` the bribed person).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bribe {
    pub index: usize,
    pub target: Option<ObjId>,
    pub f_0: u32,
    pub f_8: u32,
}

/// The lawyer's bribes (list `+0xCC`).
pub fn bribes(w: &World, lawyer: ObjId) -> Vec<Bribe> {
    let o = w.obj(lawyer);
    let ObjData::T1B(p) = &o.data else { return Vec::new() };
    p.pairs
        .iter()
        .enumerate()
        .map(|(k, e)| Bribe {
            index: k,
            target: o.links.iter().find(|l| l.field == "pairs.+4" && l.at[0] == k as u32).and_then(|l| l.target.obj()),
            f_0: e.f_0,
            f_8: e.f_8,
        })
        .collect()
}

/// 0x75D950 (ECX = the lawyer, the person): the `+0` value of the first entry of the bribe list `+0xCC` whose `+4`
/// is `person`, 0 when none (the officer card's first value, 0x51F1A0). The walk's cursor `+0xD4` / `+0xE8` is
/// not kept.
pub fn payroll_of(w: &World, lawyer: ObjId, person: ObjId) -> i32 {
    bribes(w, lawyer).into_iter().find(|b| b.target == Some(person)).map_or(0, |b| b.f_0 as i32)
}

/// 0x75DA00 (ECX = the lawyer): the sum of the `+0` values of every entry of the bribe list `+0xCC` (32-bit
/// wrapping; the officer card's second value, 0x51F1A0).
pub fn payroll_total(w: &World, lawyer: ObjId) -> i32 {
    bribes(w, lawyer).iter().fold(0i32, |s, b| s.wrapping_add(b.f_0 as i32))
}

/// `Lawyer_cancel_bribe` 0x75D6E0(person) as the officer card's fire button calls it (0x686B90): the first entry
/// whose `+4` is `person` is removed; false when there is none.
pub fn cancel_bribe_of(w: &mut World, lawyer: ObjId, person: ObjId) -> bool {
    match bribes(w, lawyer).into_iter().find(|b| b.target == Some(person)) {
        Some(b) => cancel_bribe(w, lawyer, b.index),
        None => false,
    }
}

/// Kind 0x2E (0x75D6E0): cancel the bribe of entry `index` (the first entry whose `+4` is the target).
/// The officer's hostility increases by three times its previous value and his payroll bit is cleared.
pub fn cancel_bribe(w: &mut World, lawyer: ObjId, index: usize) -> bool {
    let Some(entry) = bribes(w, lawyer).into_iter().nth(index) else { return false };
    let gang = w.obj(lawyer).data.hood_base().map_or(0x1F, |h| (h.flags & 0x1F) as u8);
    if !remove_bribe_entry(w, lawyer, index) {
        return false;
    }
    if let Some(person) = entry.target {
        let hostility = crate::patrol::officer::attitude(w, person, u32::from(gang)).0;
        crate::actions::change_hostility(w, person, gang, 3 * i32::from(hostility));
        if gang < 4 {
            let bits = crate::patrol::officer::bits_90(w, person);
            crate::patrol::officer::set_bits_90(w, person, bits & !(1 << gang));
        } else {
            crate::gang_bits::set_officer_bit(w, person, usize::from(gang), false);
        }
    }
    true
}

/// Storage-only removal for the AI upkeep adapter, which computes the same officer effects in its list walk.
pub(crate) fn remove_bribe_entry(w: &mut World, lawyer: ObjId, index: usize) -> bool {
    let o = w.obj_mut(lawyer);
    let ObjData::T1B(p) = &mut o.data else { return false };
    if index >= p.pairs.len() {
        return false;
    }
    p.pairs.remove(index);
    o.links.retain(|l| !(l.field == "pairs.+4" && l.at[0] == index as u32));
    for l in o.links.iter_mut().filter(|l| l.field == "pairs.+4" && l.at[0] > index as u32) {
        l.at[0] -= 1;
    }
    true
}

#[cfg(test)]
mod bribe_tests {
    use super::*;
    use crate::world::{Link, Ref};

    #[test]
    fn cancelling_payroll_penalizes_the_officer_and_only_removes_the_first_entry() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let Ok(tables) = formats::tables::Tables::load(&dir) else { return };
        let Ok(files) = std::fs::read_dir(dir.path("Saved Games")) else { return };
        let fixture = files.flatten().find_map(|f| {
            let save = formats::save::parse(&std::fs::read(f.path()).ok()?).ok()?;
            let w = World::from_save(save, tables.clone());
            let lawyer = ObjId(w.objects.iter().position(|o| matches!(o.data, ObjData::T1B(_)))? as u32);
            let officer = ObjId(w.objects.iter().position(|o| matches!(o.data, ObjData::T11(_)))? as u32);
            Some((w, lawyer, officer))
        });
        let Some((mut w, lawyer, officer)) = fixture else { return };
        // The executable's 0x75D6E0, called on fabricated objects: hostility 32 -> 128,
        // payroll 15 -> 13 for gang 1; a second cancel saturates hostility at 255.
        if let ObjData::T1B(p) = &mut w.obj_mut(lawyer).data {
            p.base.flags = 1;
        }
        w.obj_mut(officer).data.actor_mut().unwrap().hostility[1] = 32;
        crate::patrol::officer::set_bits_90(&mut w, officer, 15);
        if let ObjData::T1B(p) = &mut w.obj_mut(lawyer).data {
            p.pairs = vec![formats::save::objects::person::Type1BPair { f_0: 17, f_8: 0 }; 2];
        }
        w.obj_mut(lawyer).links.retain(|l| l.field != "pairs.+4");
        for at in 0..2 {
            w.obj_mut(lawyer).links.push(Link { field: "pairs.+4", at: [at, 0, 0], target: Ref::To(officer) });
        }
        assert!(cancel_bribe_of(&mut w, lawyer, officer));
        assert_eq!(crate::patrol::officer::attitude(&w, officer, 1).0, 128);
        assert_eq!(crate::patrol::officer::bits_90(&w, officer), 13);
        assert_eq!(bribes(&w, lawyer).len(), 1);
        assert_eq!(bribes(&w, lawyer)[0].target, Some(officer));
        assert!(cancel_bribe_of(&mut w, lawyer, officer));
        assert_eq!(crate::patrol::officer::attitude(&w, officer, 1).0, 255);
        assert!(!cancel_bribe_of(&mut w, lawyer, officer));
        assert_eq!(crate::patrol::officer::bits_90(&w, officer), 13);
    }
}
