// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly steps of `Week_end` 0x65FA00 that walk the people of the World without random numbers:
//! `MostWanted_week` 0x5C4C20 (docs/systems/weekly_report.md). Spec of the call sites: docs/systems/week_run.md.

use crate::weekly_report::MostWanted;
use crate::world::{Link, ObjData, ObjId, Ref, World};
use formats::save::objects::person::HoodBase;

fn hood_base_mut(d: &mut ObjData) -> Option<&mut HoodBase> {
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

/// The most-wanted slots game `+0x1E4` as the World holds them (the game links `g_1e4`, in slot order).
pub fn most_wanted(w: &World) -> Vec<ObjId> {
    w.game_links.iter().filter(|l| l.field == "g_1e4").filter_map(|l| l.target.obj()).collect()
}

/// The most-wanted slots replaced by `list` (slot order).
pub fn set_most_wanted(w: &mut World, list: &[ObjId]) {
    clear_most_wanted(w);
    for (k, &o) in list.iter().enumerate() {
        w.game_links.push(Link { field: "g_1e4", at: [k as u32, 0, 0], target: Ref::To(o) });
    }
}

/// `Week_end`'s clearing of the six slots `+0x1E4` and the count `+0x2EE4`.
pub fn clear_most_wanted(w: &mut World) {
    w.game_links.retain(|l| l.field != "g_1e4");
}

/// The people `MostWanted_week` offers, in its order: per gang slot 0..3 (game `+0x1FC + 4g`) the accountant
/// `+0x488`, the lawyer `+0x48C`, the gang (boss) itself, then for each lieutenant of `+0xFC` the lieutenant,
/// his squad `+0x1A0`, and each gangster of his `+0x1C0` with that gangster's hoods `+0x114`; finally every hood
/// of the hiring pool, game list `+0x64`. (Gangs 2 and 3 are walked by other code, the list iterator 0x5CD470 /
/// 0x5CD490 on gang `+0xFC` and the inlined walk 0x5C4E20; they visit the same people in the same order:
/// disassembly 0x5C4D08..0x5C4D87 and decompile of 0x5C4E20 / 0x5C5020, run 50 d2.)
pub fn most_wanted_candidates(w: &World) -> Vec<ObjId> {
    let mut out = Vec::new();
    for g in &w.gangs {
        let gang = w.obj(g.boss);
        out.extend(gang.child_list("t1a").iter().copied());
        out.extend(gang.child_list("t1b").iter().copied());
        out.push(g.boss);
        for &lt in gang.child_list("t1f_a") {
            out.push(lt);
            let l = w.obj(lt);
            out.extend(l.child_list("hoods_a").iter().copied());
            for &c in l.child_list("type1c") {
                out.push(c);
                out.extend(w.obj(c).child_list("hoods").iter().copied());
            }
        }
    }
    out.extend(w.lists.hoods.iter().copied());
    out.retain(|o| !w.is_removed(*o));
    out
}

/// `MostWanted_week` 0x5C4C20 (`this` = game): clears the slots, offers every candidate (0x5C52E0: suspicion i16
/// `+0x7C` > 9 and not arrested, `+0x84 & 0x80`; the list stays sorted, high first), then marks each listed
/// person known to every gang (0x4615A0(g) for g = 0..3: bits `0x100 << g` of `+0x84`). No random numbers.
pub fn most_wanted_week(w: &mut World) -> Vec<ObjId> {
    let mut m: MostWanted<ObjId> = MostWanted::default();
    for o in most_wanted_candidates(w) {
        if let Some(h) = w.obj(o).data.hood_base() {
            m.offer(o, h.suspicion as i16, h.flags & 0x80 != 0);
        }
    }
    let listed: Vec<ObjId> = m.slots.iter().flatten().map(|(o, _)| *o).collect();
    clear_most_wanted(w);
    for (k, &o) in listed.iter().enumerate() {
        w.game_links.push(Link { field: "g_1e4", at: [k as u32, 0, 0], target: Ref::To(o) });
        if let Some(h) = hood_base_mut(&mut w.obj_mut(o).data) {
            h.flags |= 0xF00;
            crate::gang_bits::hood_know_all(w, o);
        }
    }
    listed
}

static FIX_GW7: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gw7(enabled: bool) {
    FIX_GW7.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

fn stale_police_step(owner: crate::world::Class, link: &Link, removed_car: impl FnOnce(ObjId) -> bool) -> bool {
    use crate::world::Class;
    matches!(owner, Class::T11 | Class::T12)
        && matches!(link.field, "route.step" | "routes_78.step")
        && link.target.obj().is_some_and(removed_car)
}

// The original writer emits the id still in the freed block. Reloading
// cannot resolve it. Keep the route and step, clearing just the target.
fn clear_deleted_car_targets(w: &mut World) {
    use crate::world::Class;
    let mut clear = Vec::new();
    for (i, o) in w.objects.iter().enumerate() {
        if !matches!(o.class, Class::T11 | Class::T12) || w.is_removed(ObjId(i as u32)) {
            continue;
        }
        for (j, link) in o.links.iter().enumerate() {
            if stale_police_step(o.class, link, |id| w.is_removed(id) && w.obj(id).class == Class::Car) {
                clear.push((ObjId(i as u32), j));
            }
        }
    }
    for (owner, index) in clear {
        w.obj_mut(owner).links[index].target = Ref::Null;
    }
}

#[test]
fn gw7_only_drops_police_step_targets_that_are_deleted_cars() {
    use crate::world::Class;
    for owner in [Class::T11, Class::T12] {
        for field in ["route.step", "routes_78.step"] {
            let mut link = Link { field, at: [0; 3], target: Ref::To(ObjId(7)) };
            assert!(stale_police_step(owner, &link, |id| id == ObjId(7)));
            assert!(!stale_police_step(owner, &link, |_| false));
            assert!(!stale_police_step(Class::Hood, &link, |_| true));
            link.field = "route.+0x1C";
            assert!(!stale_police_step(owner, &link, |_| true));
            link.field = field;
            link.target = Ref::Null;
            assert!(!stale_police_step(owner, &link, |_| true));
        }
    }
}

/// What [`world_cleanup_week`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cleanup {
    /// Objects of list `+0x23CC` deleted.
    pub t7219_deleted: u32,
    /// Objects of list `+0x24` deleted (type < 0x0F) / taken out of it (type 0x23, alive).
    pub objects_deleted: u32,
    pub t23_unlisted: u32,
    /// Objects of list `+0x24` that would age (or go after two weeks): not done, see below.
    pub not_aged: u32,
    /// Objects whose age (bits 30-31 of `+0x24`) grew by one / that were deleted at age 2-3.
    pub aged: u32,
    pub aged_out: u32,
    /// Building tiles whose weekly flag bits were cleared.
    pub flags_cleared: u32,
}

/// `World_cleanup_week` 0x663A00 (`this` = game), the parts the World holds:
/// - list `+0x23CC` (`Type7219`) emptied, its objects deleted (0x672320); before it the `+0x20 = −1` marks on list
///   `+0x2A8` and a second `Week_fix_references` 0x6635D0: the markers' part (people's `+0x68` cleared, the markers
///   deleted) is `tick::arrest_marker::Markers::week_cleanup` (run 30 M, the markers live in the tick state); the
///   second fix pass on the World is run by `week::run_week` step 25 right before this function (run 31 E; on the
///   four saves it only re-points links to the people replaced during the week: hoods' `+0xC0` and crime-event
///   perpetrators from a retired lieutenant 0x1F to his hood copy, 1..4 links and 0..2 routes per save, no draws);
/// - list `+0x24` (the dead / removed people of chunk 15): type < 0x0F → taken out (0x670570), off the map
///   (0x712810) and deleted; type 0x23 alive (`+0x24 & 0x38000000 == 0`) → taken out of the list only; others with
///   byte `+0x50 == 0` (0x5A4710) get an age in bits 30–31 of `+0x24` (+1 per week while ≤ 1), then are taken out
///   and deleted (`+0x50` is not saved: [`crate::fix_refs::victim_count`]; the age bits are saved actor bit byte 9,
///   checked in `Actor_load` 0x5A3140 / `Actor_save` 0x5A3440); objects without an actor part are counted in
///   [`Cleanup::not_aged`];
/// - lists `+0x164`, `+0x184`, `+0x84`, `+0xA4` emptied (`+0x164` = the type-7 animations of save chunk 19, kept in
///   `game.chunk19.t07`, and `+0x184`, [`World::sound_bursts`], emptied here; the others are emptied elsewhere or not in the World; `+0x2A8`: see above);
/// - every building tile (kind 1..10): flag word (virtual `+0x88` = `(+0x38 >> 3) & 0xFFFF07FF`, the saved
///   `bits_38_b`) `&= 0xFFFF01C0` through virtual `+0x8C`: weekly flag bits 0–5 and 9–15 cleared (0x200, the
///   player's "sell", too: it lives from the order to the next week end's step 13). Linked parts of kinds 3 / 9
///   (class 0x6B7540) are left as they are: their virtuals 0x6B7660 / 0x6B7670 forward `+0x88` / `+0x8C` to the
///   anchor `+0x6C` (disassembly, run 50 d3), which the loop masks itself: the same mask twice.
/// No random numbers.
pub fn world_cleanup_week(w: &mut World) -> Cleanup {
    let mut c = Cleanup::default();
    // list +0x164 (run 34 X): the type-7 animations loaded from save chunk 19
    w.game.chunk19.t07.clear();
    w.tile_people.clear_puffs();
    // list +0x184 (0x663CAF..0x663D27): the gunfire noise of a building fight still running at the week's end. Each of
    // them draws random numbers, so one that went on into the next week changed it
    w.sound_bursts.clear();
    for o in std::mem::take(&mut w.lists.t7219) {
        w.remove_object(o);
        c.t7219_deleted += 1;
    }
    // run 82 r: the victim counts once (each `victim_count` walked every object: 40 ms on a Huge week end), counted
    // again only after a removal that took more than one object or a crime event (the counts' inputs)
    let mut victims: Option<Vec<u32>> = None;
    let remove = |w: &mut World, o: ObjId, victims: &mut Option<Vec<u32>>| {
        let n = w.removed.len();
        let event = matches!(w.obj(o).data, crate::world::ObjData::CrimeEvent(_));
        w.remove_object(o);
        if event || w.removed.len() != n + 1 {
            *victims = None;
        }
    };
    for o in w.lists.objects.clone() {
        let d = &w.obj(o).data;
        let t = d.entity().map_or(0, |e| e.kind);
        if t < 0x0F {
            w.unlink_from_map(o); // 0x663B0F / 0x663B79
            remove(w, o, &mut victims);
            c.objects_deleted += 1;
        } else if t == 0x23 && d.life_state() == Some(0) {
            w.list_remove(crate::world::GameList::Objects, o);
            c.t23_unlisted += 1;
        } else if let Some(age) = age_bits(w, o) {
            // 0x5A4710 (`+0x50`, the victim counter) != 0: left alone. Else age 0 / 1 -> +1 (`+0x24 += 0x40000000`),
            // age 2 / 3 -> taken out (0x670570), off the map (0x712810) and deleted.
            let count = victims.get_or_insert_with(|| crate::fix_refs::victim_counts_by_index(w)).get(o.index()).copied().unwrap_or(0);
            debug_assert_eq!(count.min(0xFF) as u8, crate::fix_refs::victim_count(w, o));
            if count == 0 {
                if age <= 1 {
                    set_age_bits(w, o, age + 1);
                    c.aged += 1;
                } else {
                    w.unlink_from_map(o);
                    remove(w, o, &mut victims);
                    c.objects_deleted += 1;
                    c.aged_out += 1;
                }
            }
        } else {
            c.not_aged += 1;
        }
    }
    for b in &mut w.game.city.blocks {
        for t in &mut b.tiles {
            if (t.kind == 3 || t.kind == 9) && t.a != -1 {
                continue;
            }
            if let Some(bl) = building_mut(&mut t.body) {
                bl.bits_38_b &= 0x01C0;
                c.flags_cleared += 1;
            }
        }
    }
    // The id lookup reads the age bits live (list `+0x24`: age 2 without a victim count is not found); the World
    // caches the lookup, so it is rebuilt after the ageing.
    if FIX_GW7.load(std::sync::atomic::Ordering::Relaxed) {
        clear_deleted_car_targets(w);
    }
    if c.aged > 0 {
        w.reindex();
    }
    c
}

/// Age bits 30-31 of `+0x24` = saved actor bit byte 9 (new_game.md; load 0x5A3140 / save 0x5A3440 checked, run 12); `None` for an object without an actor part.
pub fn age_bits(w: &World, o: ObjId) -> Option<u8> {
    w.obj(o).data.actor().and_then(|a| a.bits_24.0.get(9).copied()).map(|b| b & 3)
}

fn set_age_bits(w: &mut World, o: ObjId, v: u8) {
    if let Some(b) = w.obj_mut(o).data.actor_mut().and_then(|a| a.bits_24.0.get_mut(9)) {
        *b = v & 3;
    }
}

fn building_mut(b: &mut formats::save::city::TileBody) -> Option<&mut formats::save::city::Building> {
    use formats::save::city::TileBody::*;
    Some(match b {
        Kind1 { building }
        | Kind2 { building, .. }
        | Kind3 { building, .. }
        | Kind4 { building, .. }
        | Kind5 { building, .. }
        | Kind6 { building, .. }
        | Kind7 { building, .. }
        | Kind8 { building, .. }
        | Kind9 { building, .. }
        | Kind10 { building } => building,
        Kind0 { .. } | Kind0B { .. } | Plain => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0x663CAF: a noise that is not finished when the week closes is not heard, and draws nothing, in the next one.
    #[test]
    fn the_week_end_stops_the_noise_of_a_building_fight() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let mut rng = crate::rng::GameRng::new(1);
        w.sound_bursts.push(crate::tick::squad_enter::sound_burst(&mut rng, 9, crate::behaviour::Pos { x: 5, y: 5, sx: 0, sy: 0 }));
        let seed = w.rng.seed;
        world_cleanup_week(&mut w);
        assert!(w.sound_bursts.is_empty());
        assert_eq!(w.rng.seed, seed);
    }
}
#[test]
fn gw7_cleanup_preserves_the_step_and_its_live_neighbor() {
    use crate::world::Class;
    let Ok(dir) = formats::GameDir::locate(&[]) else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let Some(police) = w.objects.iter().position(|o| o.class == Class::T11) else { return };
    let cars: Vec<_> = w.objects.iter().enumerate().filter(|(_, o)| o.class == Class::Car)
        .map(|(i, _)| ObjId(i as u32)).take(2).collect();
    if cars.len() != 2 { return; }
    let owner = ObjId(police as u32);
    let start = w.obj(owner).links.len();
    for (i, &car) in cars.iter().enumerate() {
        w.obj_mut(owner).links.push(Link { field: "route.step", at: [0, i as u32, 0], target: Ref::To(car) });
    }
    w.removed.insert(cars[0]);
    clear_deleted_car_targets(&mut w);
    let steps = &w.obj(owner).links[start..];
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].target, Ref::Null);
    assert_eq!(steps[1].target, Ref::To(cars[1]));
}
