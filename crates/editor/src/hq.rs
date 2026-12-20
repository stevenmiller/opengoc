// SPDX-License-Identifier: GPL-3.0-or-later
//! "Move HQ" (docs/map_editor.md §7): a gang's HQ start position moved to another building, as the original's
//! `Gang_move_hq` 0x6DBC70 does it in play (Move HQ, handler 42).
//!
//! `editor_core` (formats only) says which tiles may take the HQ ([`editor_core::City::hq_targets`]: the gang's own
//! kind-2 tiles of list `+0x1FC` with illegal business type 10, flag 0x20 clear, state 0, as `hq_safety`'s
//! candidate test). The move itself also moves people: the gang object and every member of
//! `sim::gang_ai_handlers9::hq_move_people` get the HQ position (`Civilian_set_pos` 0x5D1E50: 6-byte position,
//! `+0x6C` = 0x29, life state 3 skipped) and the home bytes `+0x3E` / `+0x3F`. That needs the sim's person model, so
//! it runs here on a `sim::World` built from the file (`World::from_save`), with the sim's own `move_hq` (called,
//! not changed).
//!
//! Exactness: `World::to_save` is not the identity on every chunk of a loaded file (chunk 2's first u32 is the live
//! generator's peek, run 34; other chunks may be re-encoded). So the file is put together chunk by chunk: the world
//! is written once before and once after the move (`before`, `after`); a chunk the move did not change keeps the
//! file's own bytes; a changed chunk is taken from `after` only when `before` writes that chunk exactly as the file
//! holds it (chunk 2 is compared with the file's seed put back). Anything else is refused, so an edited file differs
//! from the opened one only by what the move wrote (on `Week 25.011` gang 0: chunk 6 only; the tiles' people lists
//! are not saved, the loader lists everyone by position).

use editor_core::NewHqSite;
use formats::chunks::Chunk;
use formats::save::city::TileBody;
use formats::save::report::Rec6;
use formats::GameDir;
use sim::world::{Class, ObjData, Ref, World};

/// The file bytes of `core` with gang `gi`'s HQ moved to `to` (checked by `editor_core`), and the chunk ids that
/// changed.
pub fn move_hq_file(g: &GameDir, core: &editor_core::City, gi: usize, to: (u32, u32)) -> Result<(Vec<u8>, Vec<u8>), String> {
    core.check_hq_move(gi, to).map_err(|e| e.to_string())?;
    edit_world(g, core, "the HQ move", |w| {
        sim::gang_ai_handlers9::move_hq(w, gi, to.0 as u16, to.1 as u16);
        Ok(())
    })
}

/// The gang that owns the building at `at` (chunk 12 `+0x30` of its anchor), found as the owner of a gang's HQ
/// business (each gang owns its HQ tile); `None` for an unowned building.
pub fn owner_gang(core: &editor_core::City, at: (u32, u32)) -> Option<usize> {
    let s = core.raw();
    let bw = s.game.city.blocks_w;
    let owner_of = |(x, y): (u32, u32)| {
        let (x, y) = core.tile(x, y)?.anchor.unwrap_or((x, y));
        let (bi, k) = ((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5);
        s.refs.tiles.iter().find(|r| r.block == bi && u32::from(r.tile) == k)?.f_30
    };
    let owner = owner_of(at)?;
    core.hqs().iter().position(|hq| hq.and_then(|(x, y)| owner_of((x as u32, y as u32))) == Some(owner))
}

/// The gang slot of a controller / owner: a gang object (0x1E) by its slot, a hood (0x1A..0x1F) by his gang (the
/// top of his owner chain); anything else (a civilian owner, none) `None`.
fn gang_slot_of(w: &World, r: Ref) -> Option<usize> {
    let id = r.obj()?;
    let g = match w.obj(id).class {
        Class::Gang => id,
        Class::T1A | Class::T1B | Class::T1C | Class::Hood | Class::T1F => sim::actions::gang_of(w, id)?,
        _ => return None,
    };
    w.gangs.iter().position(|s| s.boss == g)
}

/// **New HQ** (docs/map_editor.md §8): gang `gi` gets the building at `at` (any tile of it) as a new HQ and its HQ
/// moves there, the way the game does it in play (New HQ goal 43, docs/systems/gang_ai.md): the building becomes
/// the gang's (`Tile_set_controller` 0x525710 with the gang object, as the building window's give-business action
/// 0x29: owner `+0x30`, gang bits `+0x28`, block presence `+0x6A + g`, territory grid `+0x54C`, lists `+0x1DC` /
/// `+0x21C`; a civilian owner retires), the block centre becomes the HQ business (`Building_construct` 0x556110
/// kind 2, illegal type 10) whose construction is finished at once as the weekly countdown end does it (state 0,
/// open, nothing left to pay; front `+0x56` = the building tile next to the centre, sub-tile bytes 0x30 0x30 as
/// the start HQs), controller and owner the gang (list `+0x1FC`), and `Gang_move_hq` 0x6DBC70 moves the gang's HQ
/// and people there (as [`move_hq_file`]). The old HQ stays the gang's, so Move HQ can go back to it. Refused when
/// the building or the block centre is run or owned by another gang. The kind-2 ctor and the look draw game
/// random numbers in the World; the file keeps its generator value (chunk 2's first u32).
///
/// `lieutenant` (run 67 h): the building is run by a **new HQ lieutenant**, as the start HQs of `Gang_place_hqs`
/// 0x6566A0 (and the shipped scenarios / tutorials) are, instead of the gang object ([`new_lieutenant`]). Needs the
/// game's data files for the person set-up (names, faces, bodies: [`person_assets`]).
pub fn new_hq_file(g: &GameDir, core: &editor_core::City, gi: usize, at: (u32, u32), lieutenant: bool) -> Result<(Vec<u8>, Vec<u8>, NewHqSite), String> {
    let site = core.new_hq_site(gi, at).map_err(|e| e.to_string())?;
    let assets = if lieutenant { Some(person_assets(g)?) } else { None };
    let (bytes, changed) = edit_world(g, core, "the new HQ", |w| {
        if let Some(a) = assets {
            w.assets = Some(a);
        }
        new_hq(w, gi, &site, lieutenant)
    })?;
    Ok((bytes, changed, site))
}

/// The data-file tables of `sim::world::GameAssets` a person set-up reads (`Body_reroll`'s portraits and look
/// groups, the face / name tables): `locations.dat`, `Heads.dat`, `PeopleSprites.dat`, `Names.dat` (as the game's
/// `session::load_assets`; its runtime-only extras, animations / damage / vehicle parts, are not needed here).
pub(crate) fn person_assets(g: &GameDir) -> Result<sim::world::GameAssets, String> {
    let read = |p: &str| g.read(p).map_err(|e| format!("{p}: {e}"));
    let loc = formats::locations::parse_locations(&read("Graphics/Map Graphics/locations.dat")?).map_err(|e| e.to_string())?;
    let heads = formats::heads::parse(&read("Graphics/Interface/640/Heads.dat")?).map_err(|e| e.to_string())?;
    let people = formats::people::parse(&read("Graphics/PeopleSprites.dat")?).map_err(|e| e.to_string())?;
    let names = formats::names::parse(&formats::pack::unpack(&read("Data/Names/Names.dat")?).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(sim::world::GameAssets::from_files(&loc, &heads, &people.look_groups, &names))
}

/// A new HQ lieutenant of gang `gi`, made the way `Gang_place_hqs` 0x6566A0 makes the start HQs' runner
/// (docs/systems/new_city.md "0x6566A0 gang HQs", docs/map_editor.md §8): `Hood1C_ctor` + `Hood_init` 0x6F1BE0
/// (type 0x1C: `HoodBase_init` id / name group / nickname / loyalty / placement, `Body_reroll`, `HoodGen_roll`,
/// facing, per-gang hostility and fear), then `+0x28 &= ~1`, `Body_reroll` (sex 0), `Name_pick`, hostility = fear
/// = 0x80 towards gang `gi`, intelligence 0x80, the fixed skills, `+0x9C = (rand() & 0x7F) + 0x40`: all of it
/// `sim::new_city::hq::lieutenant_init` (called, not changed), drawn from the World's generator (see [`new_hq`]);
/// the id from the game's counter `+0x16F4` (+1), the name marked used in the name pool (chunk 4). The object is
/// the new city's HQ lieutenant (`sim::new_city::populate::place_gang_members`, emulator-checked on EmuNewCity6 / 8):
/// a fresh `Type1C` (garage and lists empty, `+0x134..+0x13C` 0), `+0x11` = 0, animation 0, a new route
/// (`Person_init`'s `Order_ctor`, the order serial), street kind 0x29, no weapon, suspicion 0; the fields the
/// constructors set and the set-up does not write are the values every start HQ lieutenant of the shipped scenarios
/// and tutorials holds: `+0x4C` = 0, `+0x58` = 0, `+0x98` = 15, `+0xA8` = 0, `Hood` `b_2` = 1, flag word `+0x64` =
/// 0x80018 (`Civilian_ctor`); `+0x84` = 0x2000F before he joins (after it the new city's 0x20000 | 0x100 << g | g).
/// He joins gang list `+0x1BC` (World `t1c`, his `+0x74` the gang) and `Gang_add_member` 0x6D8D10
/// (`sim::actions::add_member`: `+0x84` gang bits, wage paid = demanded = his demand, `+0x9D` = 100, attitudes), as
/// in 0x6566A0; the caller makes him the building's controller.
pub(crate) fn new_lieutenant(w: &mut World, gi: usize) -> Result<sim::world::ObjId, String> {
    use formats::save::objects::person::{Route, Type1C};
    use formats::save::objects::vehicle::Garage;
    let boss = w.gangs.get(gi).map(|s| s.boss).ok_or_else(|| format!("gang {gi} has no gang object"))?;
    // the template hood: a 0x1D of the file (every field the set-up does not write is set below, so only the record
    // shape, e.g. the layout's bit-field length, comes from it)
    let mut h = w
        .objects
        .iter()
        .find_map(|o| match &o.data {
            ObjData::Hood(h) if h.base.base.base.base.base.kind == 0x1D => Some((**h).clone()),
            _ => None,
        })
        .ok_or("the file has no hood to take the record shape from")?;
    let mut kit = w.person_kit().ok_or("the person set-up needs the game's data files")?;
    let (illegal, nicknames) = (kit.illegal, kit.nicknames);
    let i = {
        let assets = w.assets.as_ref().ok_or("the person set-up needs the game's data files")?;
        let views = assets.views();
        let mut pw = kit.person_world(&views);
        sim::new_city::hq::lieutenant_init(&mut pw, &w.tables.character_generation, &w.tables.constants, &illegal, nicknames, gi, &mut w.rng)
    };
    w.store_person_kit(&kit);
    h.skills = i.skills;
    h.bits_b8 = 0;
    h.b_2 = 1;
    h.weapon = 0;
    h.f_c6 = 0;
    h.f_c8 = 0;
    let hb = &mut h.base;
    hb.flags = 0x2000F;
    hb.bits_a0 = 0;
    hb.nickname = i.nickname;
    hb.loyalty = i.loyalty;
    hb.intelligence = i.intelligence;
    hb.suspicion = 0;
    hb.f_98 = 15;
    hb.f_9d = 0;
    hb.f_a8 = 0;
    hb.routes.clear();
    let civ = &mut hb.base;
    civ.seen_by_gang = sim::gang_slots::GangBytes::ZERO;
    civ.f_60 = i.facing;
    civ.street_kind = 0x29;
    civ.bits_64 = sim::tick::people::flags64_to_saved(0x80018);
    civ.base.f_58 = 0;
    civ.base.anim = 0;
    civ.base.route = Some(Route { head: sim::tick::people::new_order(&mut w.order_serial), steps: vec![] });
    let a = &mut civ.base.base;
    a.base.kind = 0x1C;
    a.base.f_0c = i.sprite as u16;
    a.base.f_0e = 0;
    a.base.f_0f = 0;
    a.base.f_10 = 0;
    a.base.f_11 = 0;
    let p = i.pos.or(i.home).unwrap_or((0, 0));
    a.base.pos = formats::save::objects::Pos { x: p.0, y: p.1, f_4: 0x30, f_5: 0x30 };
    let home = i.home.unwrap_or(p);
    a.f_3e = sim::map_size::coord(home.0);
    a.f_3f = sim::map_size::coord(home.1);
    a.tick_counter = i.b44;
    a.hostility = sim::gang_slots::GangBytes::from_le_bytes(i.hostility);
    a.fear = sim::gang_slots::GangBytes::from_le_bytes(i.fear);
    a.attitude = sim::gang_slots::GangBytes::from_u32(0);
    a.face = i.face.0;
    a.face_part = i.face.1;
    a.game_id = i.id as u32;
    a.f_4c = 0;
    a.bits_24b = 0;
    let (sex_i, group_i) = sim::new_game::sex_group_index(w.layout);
    let b = &mut a.bits_24.0;
    if b.len() <= group_i {
        return Err("the template hood's bit fields are too short".into());
    }
    b.iter_mut().for_each(|x| *x = 0);
    b[0] = (i.body & 0x3F) as u8;
    b[1] = (i.body >> 6 & 3) as u8;
    b[2] = (i.body >> 8 & 7) as u8;
    b[3] = (i.body >> 11 & 1) as u8;
    b[4] = (i.body >> 12 & 7) as u8;
    b[sex_i] = i.flags & 1;
    b[group_i] = i.flags >> 1 & 0xF;
    let lt = Type1C { garage: Garage { f_4: 0, cars: vec![], trucks: vec![] }, base: h, f_134: 0, f_138: 0, f_13c: 0, hoods: vec![], routes: vec![], b_0: 0 };
    let id = w.add_object(Class::T1C, ObjData::T1C(Box::new(lt)), Some((boss, "t1c")));
    sim::patrol::officer::set_link(w, id, "+0x74", Some(boss));
    w.reindex();
    sim::actions::add_member(w, boss, id);
    Ok(id)
}

/// The New HQ steps on the World (see [`new_hq_file`]).
pub fn new_hq(w: &mut World, gi: usize, site: &NewHqSite, lieutenant: bool) -> Result<(), String> {
    let bw = w.game.city.blocks_w as usize;
    let idx = |(x, y): (u32, u32)| (((y / 5) as usize) * bw + (x / 5) as usize, ((y % 5) * 5 + x % 5) as usize);
    let link = |w: &World, (bi, k): (usize, usize)| {
        w.tile_links.iter().find(|l| l.block as usize == bi && usize::from(l.tile) == k).map_or((Ref::Null, Ref::Null), |l| (l.f_2c, l.f_30))
    };
    let boss = w.gangs.get(gi).map(|s| s.boss).ok_or_else(|| format!("gang {gi} has no gang object"))?;
    // the territory edge plane of gang gi (chunk 3) is redone at the end when the file's plane is the original's own
    // result for the unedited city (`Plan_territory_edges` 0x5C3C80 rewrites all four at every organiser open, i.e.
    // at every load, so a stale plane is never read; Scene1's planes of gangs 1..3 are not a fresh result); the
    // tally counts of chunk 1 get the change the next `Business_tally_week` makes (run 66 a, `crate::owner`)
    let derived = crate::owner::Derived::before(w);
    let (b, c) = (idx(site.building), idx(site.centre));
    for (what, at, t) in [("building", site.building, b), ("block centre", site.centre, c)] {
        let (ctrl, owner) = link(w, t);
        for (role, r) in [("run", ctrl), ("owned", owner)] {
            if let Some(o) = gang_slot_of(w, r).filter(|&o| o != gi) {
                return Err(format!("the {what} at {at:?} is {role} by gang {o}"));
            }
        }
    }
    // the building: the gang's (controller = the gang object, or with `lieutenant` the new HQ lieutenant, made
    // first as in 0x6566A0 where his draws come before the HQ tile's; owner, bits, presence, grid, list `+0x1DC` and
    // his `+0x150` bit 0, position and home on the building go with `Tile_set_controller`)
    if lieutenant {
        let lt = new_lieutenant(w, gi)?;
        sim::tile_controller::set_controller(w, b.0, b.1, Some(lt));
    } else if link(w, b).0.obj() != Some(boss) {
        sim::tile_controller::set_controller(w, b.0, b.1, Some(boss));
    }
    if link(w, b).1.obj() != Some(boss) {
        sim::tile_controller::set_owner(w, b.0, b.1, Some(boss));
    }
    // the start HQs' new look (run 66 a): `Gang_place_hqs` 0x6566A0's vt `+0x128` (0x628D20) writes `+0x4C` = 0x55
    // for a house, 0x76 / 0x71 / 0x6C for a business of income group 15 / 16 / 17 (`new_city::week_tail::hq_size`);
    // a business of another group (the start pass never takes one) keeps its byte, as in play
    if let Some(v) = hq_look(w, b) {
        if let TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } = &mut w.game.city.blocks[b.0].tiles[b.1].body {
            k3.b_4c = v;
        }
    }
    // the HQ business on the centre
    match sim::building_construct::construct(w, site.centre.0 as i32, site.centre.1 as i32, 2, 10) {
        sim::building_construct::Built::Tile(bi, k) if (bi, k) == c => {}
        r => return Err(format!("the HQ business could not be built on {:?} ({r:?})", site.centre)),
    }
    // construction finished (the countdown end of the weekly 0x6ED000: redraw, `+0x40` bit 0 clear, state 0,
    // `+0x38` bit 14 clear, open; then its flag word step: 0x40 = not open, 0x400 clear); nothing left to pay
    sim::legal_week::redraw_building(w, c.0, c.1);
    if let TileBody::Kind2 { building, k2 } = &mut w.game.city.blocks[c.0].tiles[c.1].body {
        building.bits_40_lo &= !0x80;
        building.bits_38_a = 0;
        building.bits_38_c = 0;
        building.bits_38_b = (building.bits_38_b | 0x100) & !0x440;
        building.b_35 = 0;
        k2.v_70 = 0;
        k2.rec_56 = Rec6 { a: site.front.0 as u16, b: site.front.1 as u16, c: 0x30, d: 0x30 };
    }
    sim::tile_controller::set_controller(w, c.0, c.1, Some(boss));
    sim::gang_ai_handlers9::move_hq(w, gi, site.centre.0 as u16, site.centre.1 as u16);
    derived.after(w, &[gi]);
    Ok(())
}

/// The `+0x4C` byte `Gang_place_hqs` gives an HQ building (see [`new_hq`]); `None` = keep it.
fn hq_look(w: &World, (bi, k): (usize, usize)) -> Option<u8> {
    let t = &w.game.city.blocks[bi].tiles[k];
    match &t.body {
        TileBody::Kind9 { .. } => Some(sim::new_city::week_tail::hq_size(0)),
        TileBody::Kind3 { k3, .. } => {
            let e = &w.game.economy;
            let land = w.game.city.blocks[bi].b_68;
            // the record of a kind-3 business = `+0x44` + the first record of its group (`city_week::tally_record`)
            let pg = e.businesses.get(usize::from(k3.b_44) + e.group_first[0] as usize)?.profit_group;
            let group = i32::from(*e.income_groups.get(usize::from(land >> 4))?.get(usize::from(pg))?);
            (15..=17).contains(&group).then(|| sim::new_city::week_tail::hq_size(group))
        }
        _ => None,
    }
}

/// The four edge planes (chunk 3) and the four gangs' rival-claims grids `+0x53C` (both written by
/// `Plan_territory_edges`).
pub(crate) fn territory_snapshot(w: &mut World) -> (Vec<Vec<u8>>, Vec<Option<formats::save::objects::BitGrid>>) {
    let grids = (0..w.gangs.len()).map(|i| match &w.obj(w.gangs[i].boss).data { ObjData::Gang(d) => Some(d.grid_a.clone()), _ => None }).collect();
    (w.game.block_maps.maps.to_vec(), grids)
}

pub(crate) fn territory_restore(w: &mut World, maps: &[Vec<u8>], grids: &[Option<formats::save::objects::BitGrid>]) {
    for (m, v) in w.game.block_maps.maps.iter_mut().zip(maps) {
        *m = v.clone();
    }
    for (i, gr) in grids.iter().enumerate() {
        let boss = w.gangs[i].boss;
        if let (ObjData::Gang(d), Some(gr)) = (&mut w.obj_mut(boss).data, gr) {
            d.grid_a = gr.clone();
        }
    }
}

/// The file with the values the original's loader replaces while it reads them, as the original then holds them, or
/// `None` when the loader replaces nothing in it. Only the case the port's World also does at load: an informer
/// (type 0x24) of a saved-layout file keeps the low word of `+0x90` and its level byte (bits 16..23), a level 0 is
/// read as 1 and the top byte is not kept (load 0x630D80, write 0x630E50; `sim::world::build` since c52c66db,
/// 2026-11-24). The tutorials and some saved games hold an informer of level 0, so the World writes level 1 there
/// and an edit that changes chunk 5 or 15 was refused on them (editor health check, docs/map_editor.md section 21).
/// Writing the loaded value loads into the same state.
pub(crate) fn as_loaded(file: &formats::save::Save) -> Option<formats::save::Save> {
    use formats::save::objects::chunks::Object;
    use formats::save::objects::person::Type24;
    let loaded = |v: u32| (v & 0xFFFF) | (((v >> 16) & 0xFF).max(1) << 16);
    let differs = |p: &Type24| p.f_9a.0.is_some() && loaded(p.f_90) != p.f_90;
    let o = &file.objects;
    let any = o.chunk5.t24.iter().any(differs) || o.chunk15.objects.iter().any(|x| matches!(x, Object::T24(p) if differs(p)));
    if !any {
        return None;
    }
    let mut f = file.clone();
    let fix = |p: &mut Type24| {
        if p.f_9a.0.is_some() {
            p.f_90 = loaded(p.f_90);
        }
    };
    f.objects.chunk5.t24.iter_mut().for_each(fix);
    for x in &mut f.objects.chunk15.objects {
        if let Object::T24(p) = x {
            fix(p);
        }
    }
    Some(f)
}

/// Runs `edit` on a `World::from_save` of the file and puts the result together chunk by chunk (module docs): a
/// chunk the edit did not change keeps the file's bytes; a changed chunk is taken from the world only when the
/// world writes the unedited chunk exactly as the file holds it (or as the original's loader holds it,
/// [`as_loaded`]), else the edit is refused.
pub(crate) fn edit_world(g: &GameDir, core: &editor_core::City, what: &str, edit: impl FnOnce(&mut World) -> Result<(), String>) -> Result<(Vec<u8>, Vec<u8>), String> {
    let file = core.raw();
    let orig = formats::save::write_chunks::chunks(file);
    let tables = formats::tables::Tables::load(g).map_err(|e| format!("the game's tables: {e}"))?;
    let mut w = World::from_save(file.clone(), tables);
    let mut before = w.to_save(file.raw.clone());
    edit(&mut w)?;
    let mut after = w.to_save(file.raw.clone());
    // the first u32 of chunk 2 is the generator's peek at save time, not map data: keep the file's
    before.game.city.seed = file.game.city.seed;
    after.game.city.seed = file.game.city.seed;
    let (b, a) = (formats::save::write_chunks::chunks(&before), formats::save::write_chunks::chunks(&after));
    // the file as the original's loader holds it (`as_loaded`): a changed chunk may differ from the file only there
    let loaded = as_loaded(file).map(|f| formats::save::write_chunks::chunks(&f));
    let mut out: Vec<Chunk> = Vec::with_capacity(orig.len());
    let mut changed = Vec::new();
    for c in &orig {
        let find = |l: &[Chunk]| l.iter().find(|x| x.id == c.id).map(|x| x.data.clone());
        let (Some(bd), Some(ad)) = (find(&b), find(&a)) else { return Err(format!("chunk {} missing in the world's save", c.id)) };
        if bd == ad {
            out.push(c.clone());
            continue;
        }
        if bd != c.data && loaded.as_deref().and_then(find).as_ref() != Some(&bd) {
            return Err(format!("{what} changes chunk {}, which the game's writer does not write back exactly for this file; not done", c.id));
        }
        changed.push(c.id);
        out.push(Chunk { id: c.id, flags: c.flags, data: ad });
    }
    // run 82 j: a Fan large city's file carries its Fan V2 format record (as `formats::save::write::save_file`), else
    // the original container as before
    // (run 82 aa: with the file's gang count, so a Fan city of more than four gangs reads back 8 wide)
    let v2 = file.is_wide().then(|| formats::save::FanFormat::record_gangs(file.game.city.blocks_w, file.game.city.blocks_h, file.gang_count()));
    let bytes = formats::save::write::write_packed_fan(&out, v2.as_deref()).map_err(|e| format!("writing the edited city: {e}"))?;
    Ok((bytes, changed))
}
