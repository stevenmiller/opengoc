// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting a new game from a scenario file (docs/systems/new_game.md).
//!
//! The original (`App_start_game` 0x72BA90, launch mode 4, single player) does exactly two things for a scenario:
//! 1. `Game_load` 0x450F80 reads the scenario file (`Scenarios\SceneN.dat`, the scenario layout; formats::save).
//!    The only C-runtime draw inside it is the informer loader `Person24_load_scen` 0x444940:
//!    `+0x99 = rand() % 3 + 1` (C runtime `rand`, one draw per informer, chunk-5 list order) — [`draw_informer_levels`].
//!    Its constructors and vehicle placements also draw from the game generator after its `srand(stored value)`
//!    (`World::after_game_load`, [`crate::load_draws`]; run 34 R).
//! 2. `Launch_apply_leaders` 0x669190: for each of the four gang objects (game `+0x1FC + 4g`) the player record `g`
//!    of the launch block (0x902910 `+0x34 + 0x54 g`) is copied in by `Gang_apply_leader` 0x669210 when its first
//!    name is not empty — [`apply_leader`].
//!
//! A network game (`Net_is_network_game` 0x46B540 != 0) also runs the lobby set-up 0x46B7C0 / 0x46BB10 (not ported).
//!
//! A tutorial is launch mode 6 (`FrontEnd_on_command` 0x63C090, Tutorials page: Load Tutorial or a double click on
//! the list, file `Tutorials\<name>`; the player record gets the install's default names when the registry has no name):
//! `Game_load_saved` 0x657D90 (the saved layout, so no informer draw), the launch block's player record 0 kept across
//! the load, `Launch_apply_leaders` 0x669190 and game byte `+0x2EC2` = 1 ([`start_tutorial`]). `+0x2EC2` is what
//! `Week_end` tests to stop the game in weeks 1 and 2 (`crate::game_end::early_stop`): [`World::tutorial`].
//!
//! **No game draw between the loader and the first tick** (run 34 V): after the loader's own draws
//! ([`crate::load_draws`]) the rest of the start path leaves the game generator alone, so the seed a scenario or
//! tutorial starts its first week with is `World::after_game_load`'s. Emulated (`EmuScenStart.java`, 0 draws each, on
//! all 12 files: Scene1..Scene10, Multiplayer Scene8, Tutorial1; run 34 V / V2): `Launch_apply_leaders` with the default leader, the street view
//! `Window_open` 0x62CC00 type 2 (`StreetView_ctor` 0x706E30 and its open), `Game_reset_clock` 0x5C3C50, and the
//! organiser's opening refresh 0x5FD8A0 (`News_build` 0x596640, the graph, the gang / informer / lawyer pages) with
//! `Organiser_set_pages` 0x414BA0(0xB, 0xB) (drawing calls stubbed; on Scene8, Scene10 and Multiplayer Scene8 the
//! newspaper page builds a portrait: `Portrait_get` 0x53F4E0 stubbed, its `Portrait_build` 0x53E090 calls no game
//! `rand` but reseeds the C runtime generator, `srand(game +0x16E0 + person id)`, so `World::crt` at the first tick
//! depends on the portraits drawn; run 48 E code read: after the `srand` it draws `rand()` once for the head variant
//! and once per part of that head's record (`+0x0C` table, count at `+0`); run 50 d5: the later 0x5CE720
//! (`Surface_create`) draws nothing, so the state is set by the last portrait built. Ported in the front
//! end: `game::crt::set_main` (every build leaves its state in the main thread's generator). Run 50 f5: the CRT state is per thread (`_rand`
//! 0x76B160 `__getptd()`); the portraits and the informer draws are the main thread's, `Game_tick` runs on the sim
//! thread `App_start_game` starts after the load (generator 1), so `World::crt` starts at 1 and the portraits reach
//! only the informer draws (`game::session_launch`). Code-read: the other calls of `App_start_game`
//! after the loader (tooltips, sprites, the clock panel, `Organiser_open` 0x5FD740's loads, `Sound_stop_all`, the
//! layer switch, the screen flip 0x62C960, 0x4670C0) reach no `rand` 0x712500 by direct calls. `App_start_game` sets
//! game `+0x16E8` = 1, so `Game_tick` 0x663EF0 does nothing until the week-processing box (the streets button)
//! clears it; the per-frame 0x672EA0 reaches `rand` only in network games, and `App_draw_frame` 0x729CB0 only through
//! the organiser's click handlers.
//! The "normal" new game (launch mode 2, `Game_new_city` 0x654C50) builds a whole city from nothing: `sim::new_city`
//! (the generator) and `game::session_city` (the start). Compared with the original's save field by field, with the
//! classes still open: docs/newgame-compare.md.

use crate::rng::{CrtRng, GameRng};
use crate::world::{ObjData, World};
use formats::save::header::Layout;

/// One player record of the launch block (0x54 bytes; set by the front end's Change Details page from the
/// registry `DEFAULT_*` values; docs/systems/ui.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderDetails {
    /// Record `+0x21` (`DEFAULT_FIRSTNAME`), copied to gang `+0x7F4`.
    pub first_name: String,
    /// Record `+0x2F` (`DEFAULT_SECONDNAME`), copied to gang `+0x802`.
    pub second_name: String,
    /// Record `+0x3D` (`DEFAULT_NICKNAME`), copied to gang `+0x810`.
    pub nick_name: String,
    /// Record `+0x00` bit 0 → `+0x28` bit 0 (sex; `DEFAULT_GENDER`).
    pub sex: u8,
    /// Record `+0x01` bits 0–3 → `+0x28` bits 1–4 (name group; `DEFAULT_ETHNICGROUP`).
    pub name_group: u8,
    /// Record `+0x0C`: bits 0–14 → `+0x24` bits 0–14 (face parts; `DEFAULT_HEAD` … `DEFAULT_MOUTH`; the record is
    /// the front end's `+0x9FC` block, so this is `+0xA08` as 0x63A550 packs it: head bits 0–5, hair 6–7, eyes
    /// 8–10, nose 11, mouth 12–14, `game::prefs::LeaderPrefs` and its test).
    pub face: u32,
}

impl Default for LeaderDetails {
    /// The defaults written by `Registry_write_defaults` 0x5949C0 on the first run: the three default name
    /// strings (read from the install's exe, `ExeTexts::leader_first` and the two after it; a plain placeholder
    /// without an install), gender, ethnic group and all face parts 0.
    fn default() -> Self {
        let e = formats::tables::exe::ExeTexts::install();
        LeaderDetails {
            first_name: e.leader_first.clone(),
            second_name: e.leader_second.clone(),
            nick_name: e.leader_nick.clone(),
            sex: 0,
            name_group: 0,
            face: 0,
        }
    }
}

/// Indices of the sex / name-group bytes in the saved actor bit-field bytes (`Actor.bits_24`): the scenario loader
/// 0x44CC60 reads 12 bytes (10 → `+0x28` bit 0, 11 → bits 1–4), the saved-game loader 0x5A3140 13 (10 → `+0x28`
/// bit 7, 11 → bit 0, 12 → bits 1–4). Bytes 0–4 are the same in both: `+0x24` bits 0–5, 6–7, 8–10, 11, 12–14.
pub fn sex_group_index(layout: Layout) -> (usize, usize) {
    match layout {
        Layout::Scenario => (10, 11),
        _ => (11, 12),
    }
}

/// An actor's sex (`+0x28` bit 0, 1 = woman) and name group (`+0x28` bits 1–4) read from its bit-field bytes at
/// the indices of the World's layout ([`sex_group_index`]). `None` when the bytes are too short.
pub fn sex_and_group(layout: Layout, a: &formats::save::objects::person::Actor) -> Option<(u8, u8)> {
    let (s, g) = sex_group_index(layout);
    let b = &a.bits_24.0;
    Some((*b.get(s)? & 1, *b.get(g)? & 0xF))
}

/// Copies a C string into a fixed char array like `strcpy` with `strlen + 1` bytes: the bytes after the NUL keep
/// their old value. Longer strings are cut so the NUL still fits (the original would overflow).
fn strcpy(dst: &mut [u8], s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&b[..n]);
    dst[n] = 0;
}

/// `Person24_load_scen` 0x444940's draw: every informer (type 0x24, game list `+0x144`, chunk-5 order) gets the
/// knowledge level `+0x99 = rand() % 3 + 1` from the C runtime generator. Stored like the saved-game form of the
/// World (`Type24.f_90` bits 16–23 = `+0x99`, low 16 bits = `+0x90`); the scenario's own bytes `+0x92/+0x93` are
/// dropped (the saved-game loader 0x630D80 does not keep them either). Returns the levels in draw order.
/// The CRT state at that moment has no fixed value (run 48 E, decided): the per-thread `_holdrand` starts at 1,
/// then the front end draws for faces / sounds and `Portrait_build` reseeds it, as the player clicks (networked
/// games reseed in 0x7215B0; docs/systems/rng.md), so the caller passes the generator the front end left.
pub fn draw_informer_levels(w: &mut World, crt: &mut CrtRng) -> Vec<u8> {
    let ids = w.lists.t24.clone();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let level = (crt.next() % 3 + 1) as u8;
        if let ObjData::T24(t) = &mut w.obj_mut(id).data {
            t.f_90 = t.f_90 & 0xFFFF | u32::from(level) << 16;
        }
        out.push(level);
    }
    out
}

/// The informer's knowledge level `+0x99` (1..3) as stored by [`draw_informer_levels`] or a saved game (the
/// saved-game loader turns 0 into 1).
pub fn informer_level(w: &World, id: crate::world::ObjId) -> Option<u8> {
    match &w.obj(id).data {
        ObjData::T24(t) => Some(((t.f_90 >> 16) as u8).max(1)),
        _ => None,
    }
}

/// `Gang_apply_leader` 0x669210(gang, record): nothing when the first name is empty; else first / second / nick
/// names to `+0x7F4` / `+0x802` / `+0x810`, the short name `"F. Second"` (formats `%s` + `'.'`, `' '` over bytes 1–2
/// + `%s`) to `+0x2BC`, sex / name group to `+0x28` bits 0 / 1–4, the name-pool indices `+0x3C`, `+0x3D` and the
/// nickname index `+0x70` cleared (the gang uses its own strings), face bits 0–14 of `+0x24` from the record.
pub fn apply_leader(w: &mut World, slot: usize, d: &LeaderDetails) {
    if d.first_name.is_empty() {
        return;
    }
    let (sex_i, group_i) = sex_group_index(w.layout);
    let boss = w.gangs[slot].boss;
    let ObjData::Gang(g) = &mut w.obj_mut(boss).data else { return };
    strcpy(&mut g.first_name, &d.first_name);
    strcpy(&mut g.nick_name, &d.nick_name);
    strcpy(&mut g.second_name, &d.second_name);
    // wsprintf("%s", first) then [1] = '.', [2] = ' ', then "%s" second at [3].
    let mut short: Vec<u8> = d.first_name.as_bytes().iter().copied().take(1).collect();
    short.extend_from_slice(b". ");
    short.extend_from_slice(d.second_name.as_bytes());
    let short = String::from_utf8_lossy(&short).into_owned();
    strcpy(&mut g.f_2bc, &short);
    let a = &mut g.base.base.base.base;
    a.face = 0;
    a.face_part = 0;
    g.base.nickname = 0;
    let a = &mut g.base.base.base.base;
    let b = &mut a.bits_24.0;
    if b.len() > group_i {
        b[sex_i] = b[sex_i] & !1 | d.sex & 1;
        b[group_i] = b[group_i] & !0xF | d.name_group & 0xF;
        // +0x24 bits 0–14 = bytes 0..=4 of the saved form.
        let f = d.face;
        b[0] = (f & 0x3F) as u8;
        b[1] = (f >> 6 & 3) as u8;
        b[2] = (f >> 8 & 7) as u8;
        b[3] = (f >> 11 & 1) as u8;
        b[4] = (f >> 12 & 7) as u8;
    }
}

/// `Train_place_at_row` 0x52B820 consumes one draw immediately before the remaining free-list vehicle constructors.
/// The PC-trap logs for Scene 4 / Scene 10 / Multiplayer 8 show prior-draw counts 1510 / 1489 / 1474. The ending
/// loader state matches the port exactly; subtracting the post-call constructors (`cars + 2*trucks + trams`) and the
/// row draw from the total loader count gives those same indices. This also leaves the World's final RNG state alone.
///
/// The **row** is the loader's argument at 0x4550FC: `MOV AX,word [G+0x24C4]; CWD; IDIV 5` - the y of the city's rail
/// record, `recs_23f0[35].b` (a signed 16-bit tile y; +0x24C4 = 0x23F0 + 6*35 + 2), divided by 5. The x rewrite below
/// comes from the rail column `chunk0.g_2dc`. An earlier version took the row from the first block of type `0x26` in
/// that column: it agrees on 19 files, but Scene 8 has no `0x26` block at all and the original still places at row 18
/// (that file's record y is 92).
///
/// Returns the tile the train stays listed on: the train's load 0x44FED0 writes the new column straight into the
/// position (0x44FFEC..0x44FFFA, `+0x2DC` * 5 + 2), without the move that leaves one tile's list and joins the other's;
/// `Train_place_at_row` 0x52B820 then sets only the row fields `+0x16C` / `+0x168` / `+0x164`.
fn place_scenario_train(w: &mut World) -> Option<(i16, i16)> {
    if w.layout != Layout::Scenario || w.is_removed(w.lists.train) {
        return None;
    }
    let column = w.game.chunk0.g_2dc as usize;
    let row = i32::from(w.game.city.recs_23f0.get(35).map_or(0, |r| r.b) as i16) / 5;
    let draw_index = crate::load_draws::scenario_train_place_draw_index(w)?;
    let seed = w.game.city.seed;
    let ObjData::Train(train) = &mut w.obj_mut(w.lists.train).data else { return None };
    let listed = (train.base.base.pos.x, train.base.base.pos.y);
    train.base.base.pos.x = (column as i16).wrapping_mul(5).wrapping_add(2);
    let mut rng = GameRng::after_load(seed);
    for _ in 0..draw_index {
        rng.next();
    }
    let jitter = rng.next() & 0x1F;
    let carriages = i32::from(train.f_190);
    let creep = if train.f_178 != 0 {
        (carriages - 4) * 0x42 + row * 0x1E0
    } else {
        carriages * -0x42 + 0x2E8 + row * 0x1E0
    };
    let stop = if train.f_178 != 0 { creep - jitter - 0x268 } else { jitter + creep + 0x268 };
    train.f_16c = row as u32;
    train.f_168 = creep as u32;
    train.f_164 = stop as u32;
    Some(listed)
}

/// The scenario start of `App_start_game` (mode 4, single player) on a World built from the scenario file:
/// the informer draws of the load, then `Launch_apply_leaders` 0x669190 with `players[g]` for gang `g` (`None` or an
/// empty first name = the gang keeps the scenario's boss). Finally the World takes the saved-game form
/// ([`to_saved_layout`]), so that saving it writes the saved layout as the original does.
pub fn start_scenario(w: &mut World, players: &[Option<LeaderDetails>], crt: &mut CrtRng) -> Vec<u8> {
    place_reporter_groups(w);
    place_gang_vehicles(w);
    let train_listed = place_scenario_train(w);
    cap_free_vehicles(w);
    let levels = draw_informer_levels(w, crt);
    // Game_load calls History_week 0x43B370 at 0x456AF5 once with +0x320 = 0. It seeds the current row from
    // the loaded gangs before Launch_apply_leaders; the scenario file's saved history count is not carried forward.
    w.game.report.v_320 = 0;
    let _ = crate::week::history_week(w);
    for (g, p) in players.iter().enumerate().take(w.gang_count()) {
        if let Some(p) = p {
            apply_leader(w, g, p);
        }
    }
    to_saved_layout(w);
    // `Vehicle_place_at` 0x614E10 moves each gang car / truck with its position virtual (`Entity_set_pos` 0x7125C0),
    // which leaves the old tile's list and joins the new one; the lists were built before the placement
    // ([`place_reporter_groups`]). Without this the placed cars stay on the file's tile until the first tick's sync
    // (rooftop view: the HQ cars drawn two tiles off, sideways to their kerb).
    w.sync_all_tiles();
    // The train is the exception: it keeps the list entry of the tile it was loaded on until it first moves. That
    // move then cuts the old tile's list behind it, which takes the tile's street objects out of the game.
    let train = w.lists.train;
    if let (Some(listed), Some(p)) = (train_listed, w.obj(train).data.entity().map(|e| (e.pos.x, e.pos.y))) {
        if listed != p {
            w.tile_people.join_off_pos(train, listed, p);
        }
    }
    levels
}

/// `Game_load` 0x450F80 reads the four reporter-group homes into `G+0x246e + 6*i` from chunk 2's
/// `recs_23f0[21..25]` (read sites 0x451A49 and 0x451A5E), then at 0x455888 assigns each type-0x23 group the
/// corresponding record and calls its position virtual with `&group.pos`. Keep the group's home, its entity position,
/// and the member entity positions together as that virtual does. The four-record selection follows chunk-5 order.
fn place_reporter_groups(w: &mut World) {
    let groups = w.lists.t23.clone();
    for (i, id) in groups.into_iter().enumerate() {
        let Some(rec) = w.game.city.recs_23f0.get(21 + (i & 3)) else { continue };
        let pos = formats::save::objects::Pos { x: rec.a as i16, y: rec.b as i16, f_4: rec.c, f_5: rec.d };
        if let ObjData::T23(group) = &mut w.obj_mut(id).data {
            group.pos = pos.clone();
            group.base.base.base.base.base.pos = pos.clone();
        } else {
            continue;
        }
        let members = w.obj(id).children.iter().find(|c| c.field == "members").map(|c| c.ids.clone()).unwrap_or_default();
        for member in members {
            if let ObjData::T19(person) = &mut w.obj_mut(member).data {
                person.base.base.base.base.pos = pos.clone();
            }
        }
    }
    w.build_tile_people();
}

/// `Gang_load_scen` 0x4474A0's vehicle placement, the part that needs no game draw: every car / truck of a gang's
/// vehicle list gets a **new object id** in `+0x80` (`Vehicle_place_at` 0x614E10: `+0x80` = game `+0x16F4`++, in the
/// gang's list order, gang by gang, before `Train09_ctor` 0x52B230's five ids). Measured on the emulated original
/// (Scene1: the file's counter 18 933, the gang vehicles 18 933..18 959, the train's five 18 960..18 964, the counter
/// after the load 18 965; the port kept the file's ids and the counter at +5). Returns how many vehicles were given an
/// id.
///
/// The placement's *stop* (`Vehicle_find_stop` 0x6161E0, one game draw per vehicle) is modelled in
/// [`place_loaded_vehicle`] / [`place_gang_vehicles_with`]: the loader's stream is replayed in the file's object order,
/// so each vehicle's own placement draw is the one the original spends there.
/// The loader's draws before the gangs' chunks (6..9): chunk 2's `Block_ctor` per block and `TileKind2_ctor` per
/// kind-2 / 4 tile, chunk 5's `Junction_ctor` and marker ctor per marker, chunk 15's and chunk 19's type-7 animation
/// ctors, and the vehicles of game list `+0x24` (chunk 15 may hold some: Scene1.dat has one car, its constructor at
/// the loader's draw 1 399). The same terms [`crate::load_draws::loader_draws`] counts, without the objects after them.
pub fn scenario_loader_prefix_draws(w: &World) -> u32 {
    use crate::world::Class;
    let city = &w.game.city;
    let mut n = city.blocks.len() as u32;
    for b in &city.blocks {
        n += b.tiles.iter().filter(|t| matches!(t.body, formats::save::city::TileBody::Kind2 { .. } | formats::save::city::TileBody::Kind4 { .. })).count() as u32;
    }
    for (i, o) in w.objects.iter().enumerate() {
        if w.is_removed(crate::world::ObjId(i as u32)) {
            continue;
        }
        if o.class == Class::Junction {
            n += match &o.data {
                ObjData::Junction(j) => 1 + marker_count(&j.a) + marker_count(&j.b) + marker_count(&j.c),
                _ => 1,
            };
        }
    }
    n += w.objects.iter().enumerate().filter(|(i, o)| !w.is_removed(crate::world::ObjId(*i as u32)) && o.class == Class::T07).count() as u32;
    n += w.game.chunk19.t07.len() as u32;
    for &id in &w.lists.objects {
        if w.is_removed(id) {
            continue;
        }
        n += match w.obj(id).class {
            Class::Car | Class::Tram | Class::Vehicle0B => 1,
            Class::Truck => 2,
            Class::Train => crate::load_draws::TRAIN_DRAWS,
            _ => 0,
        };
    }
    n
}

fn marker_count(m: &Option<Box<formats::save::objects::chunks::Marker>>) -> u32 {
    let mut n = 0;
    let mut at = m.as_deref();
    while let Some(x) = at {
        n += 1;
        at = x.next.as_deref();
    }
    n
}

/// `Vehicle_place_at` 0x614E10's first step, then `Vehicle_find_stop` 0x6161E0: the stop bits `0x80 / 0x40 / 0x20` of the
/// tile the vehicle **stands on** (`Tile_at(+0x12C)`) are cleared *before* the search — the three stores at
/// 0x614E22..0x614E3A all compute from the same loaded `+0x2C` value, so the last one clears 0xE0. A vehicle parked
/// on a marked kerb therefore finds that same kerb again; clearing the tile after the search instead makes it move
/// on to the next free one (measured: the first vehicle of a gang in Scenarios 4 / 10 and Multiplayer 8 took
/// another gang's kerb, and every later vehicle of the gang inherited the shift).
fn find_stop_after_leaving(
    map: &mut crate::map::Map,
    rng: &mut crate::rng::GameRng,
    q: &mut Vec<crate::path::Waypoint>,
    sv: &crate::vehicle_route::StopVehicle,
    hq: crate::behaviour::Pos,
) -> crate::vehicle_route::Stop {
    if let Some(mut t) = map.tile_mut(i32::from(sv.pos.x), i32::from(sv.pos.y)) {
        t.flags2c &= !0xE0;
    }
    crate::vehicle_route::find_stop(map, rng, q, sv, hq, true)
}

/// One `Vehicle_place_at` 0x614E10 of the scenario load on the vehicle `v`, with the search started from the state
/// the file left in it (not a new car's `(-1, -1) / 0 / NULL`): the stop near `hq` (`Vehicle_find_stop` 0x6161E0,
/// whose spiral is deterministic given the heading, the template's facing count and the tile it stands on - the
/// placements' stop marks make every vehicle of a gang land on its own kerb), the id `+0x80`, the facing by the
/// heading, the axis (`Vehicle_set_axis` 0x613680), the stop's `+0x2C` mark and the `+0x60` bit-7 draw. The other
/// fields are the file's already (the emulated save's records equal the file's in all of them). The stop marks go
/// into `map` and the World as soon as they happen, because the next vehicle's search reads them.
fn place_loaded_vehicle(w: &mut World, map: &mut crate::map::Map, v: crate::world::ObjId, hq: crate::behaviour::Pos) -> Option<()> {
    use crate::tick::vehicle_run::{pack_54, pack_60, unpack_54, unpack_60, unpack_158};
    let mut data = w.obj(v).data.clone();
    let (model, veh) = match &mut data {
        ObjData::Car(c) => (usize::from(c.kind), &mut c.base),
        ObjData::Truck(t) => (3, &mut t.base),
        _ => return None,
    };
    // Vehicle_place_at (0x614E10) leaves only the low five stored +0x158 bits on scenario placements. The
    // high three are transient runtime flags: matched starts show 0xF8 -> 0x18 and 0xFE -> 0x1E.
    veh.bits_158 = scenario_placed_bits_158(veh.bits_158);
    let mut tb = [0u8; 11];
    tb.copy_from_slice(w.values.vehicle_templates.get(model * 11..model * 11 + 11)?);
    let (dirs, shift) = (tb[0].max(1), tb[7]);
    let me = crate::behaviour::Pos { x: veh.base.pos.x, y: veh.base.pos.y, sx: veh.base.pos.f_4 as i8, sy: veh.base.pos.f_5 as i8 };
    let mut q = veh.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect();
    // a copy: the map is written below (the old tile's mark) before the search reads it
    let start_tile = map.tile(i32::from(me.x), i32::from(me.y)).copied();
    let sv = crate::vehicle_route::StopVehicle {
        pos: me,
        heading: veh.f_48[2],
        dirs,
        tile: start_tile.as_ref(),
        flags158: unpack_158(veh.bits_158),
    };
    // 0x614E10's first step: the stop bits of the tile the vehicle stands on are cleared **before** the search - see
    // [`find_stop_after_leaving`].
    let old_tile = (me.x, me.y);
    let s = find_stop_after_leaving(map, &mut w.rng, &mut q, &sv, hq);
    set_tile_mark(w, old_tile.0, old_tile.1, 0xE0, 0);
    let kind = map.tile(i32::from(s.pos.x), i32::from(s.pos.y)).map_or(0xFF, |t| t.street_kind);
    let (heading, (sx, sy)) = crate::police_car::lane_by_street_kind(kind, dirs, (s.pos.sx, s.pos.sy));
    let pl = crate::police_car::Placed { stop: s.pos, at: crate::behaviour::Pos { sx, sy, ..s.pos }, heading };
    // ---- the part of 0x614E10 after the stop ----
    let mut f54 = unpack_54(veh.b_0);
    veh.pos = formats::save::objects::Pos { x: pl.stop.x, y: pl.stop.y, f_4: pl.stop.sx as u8, f_5: pl.stop.sy as u8 };
    veh.f_48[2] = pl.heading;
    // the stop tile's `+0x2C |= 0x80`; the next vehicle's search sees it
    if let Some(mut t) = map.tile_mut(i32::from(pl.stop.x), i32::from(pl.stop.y)) {
        t.flags2c |= 0x80;
    }
    set_tile_mark(w, pl.stop.x, pl.stop.y, 0, 0x80);
    veh.f_64.0[7] = w.game.city.g_16f4;
    w.game.city.g_16f4 = w.game.city.g_16f4.wrapping_add(1);
    if map.block_of(pl.at.x, pl.at.y).is_some_and(|b| (0x22..=0x25).contains(&b.kind)) {
        f54 |= 1;
    }
    veh.base.pos = formats::save::objects::Pos { x: pl.at.x, y: pl.at.y, f_4: pl.at.sx as u8, f_5: pl.at.sy as u8 };
    let mut f60 = unpack_60(veh.b_1) & !0x40;
    f60 = (f60 & !0x80) | (((w.rng.next() & 1) as u32) << 7);
    // `Vehicle_set_axis` 0x613680
    let mut m = crate::tick::vehicle_move::Mover {
        heading: pl.heading,
        facing_off: 0,
        current: 4,
        effective: 4,
        flags_54: f54,
        flags_158: 0,
        wait: 0,
        maneuver: 0,
        step: 0,
        item: 0,
        axis_x: 0,
        axis_y: 0,
        dir_x: 0,
        dir_y: 0,
        acc: 0,
        minor: 0,
        rest: 0,
        dirs,
        top: [tb[4], tb[5]],
        shift,
        queue: vec![],
    };
    m.set_axis(&crate::trig::Tables::build().tan);
    for (i, x) in [m.axis_x, m.axis_y, m.dir_x, m.dir_y, m.acc, m.minor, m.rest].iter().enumerate() {
        veh.f_64.0[i] = *x as u32;
    }
    veh.f_48[8] = m.effective;
    // the class's own `+0x3C` after 0x614E10: the facing by the heading (`Car0D_place_at` 0x5FA380)
    veh.base.f_0e = veh.f_48[2] % dirs;
    veh.base.f_10 = (veh.base.f_0e + dirs / 2) % dirs;
    veh.base.f_0f = 0;
    veh.b_0 = pack_54(f54);
    veh.b_1 = pack_60(f60);
    w.obj_mut(v).data = data;
    w.sync_game_id(v);
    Some(())
}

/// `Vehicle_place_at`'s scenario-start representation of the saved +0x158 byte.
fn scenario_placed_bits_158(bits: u8) -> u8 {
    bits & 0x1F
}

/// `tile +0x2C &= !clear; |= set` on the saved city's street tile `(x, y)`.
fn set_tile_mark(w: &mut World, x: i16, y: i16, clear: u32, set: u32) {
    use formats::save::city::TileBody;
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let (bx, by) = (i32::from(x) / 5, i32::from(y) / 5);
    if bx < 0 || by < 0 || bx >= bw || by >= bh {
        return;
    }
    // the save's tile order inside a block: `k = (y % 5) * 5 + x % 5` (to_saved_blocks / write_tile_flags)
    let k = (i32::from(y) % 5) * 5 + i32::from(x) % 5;
    let Some(t) = w.game.city.blocks.get_mut((by * bw + bx) as usize).and_then(|b| b.tiles.get_mut(k as usize)) else { return };
    let bits = match &mut t.body {
        TileBody::Kind0 { bits_2c, .. } | TileBody::Kind0B { bits_2c, .. } => bits_2c,
        _ => return,
    };
    let v = (u32::from(bits[0]) | u32::from(bits[1]) << 8 | u32::from(bits[2]) << 16) & !clear | set;
    *bits = [v as u8, (v >> 8) as u8, (v >> 16) as u8];
}

/// The random numbers a class's constructor draws in the loader: `Vehicle_ctor` 0x60FCA0 once (the colour) for a car /
/// tram / type 0x0B, `Truck0C_ctor` 0x605EB0 twice (colour, sprite). The train draws its own count
/// ([`crate::load_draws::TRAIN_DRAWS`]).
pub(crate) fn ctor_draws_of(class: crate::world::Class) -> u32 {
    use crate::world::Class;
    match class {
        Class::Car | Class::Tram | Class::Vehicle0B => 1,
        Class::Truck => 2,
        Class::Train => crate::load_draws::TRAIN_DRAWS,
        _ => 0,
    }
}

/// The vehicles a gang's **type-0x1F** objects own (`+0x1F0`-style list `vehicles`, and the `garage` of the type-0x1C
/// part they are built on): `FUN_0044AFB0` (the 0x1F reader, called right after `Gang_ctor` and before the gang's own
/// vehicle list) reads the garage as two lists and then its own `vehicles` list, constructing every car / truck
/// (`Car0D_ctor` / `Truck0C_ctor`: 1 / 2 draws) and inserting it into the world **without placing it and without an
/// id**. So the gang's own vehicle list starts later in the loader's stream than a gang-only model has it.
///
/// Found with the `drawret` probe on Scene 8 (every `rand` call with its return address): the first three draws after
/// `Gang_ctor` 0x6CAB20 come from `FUN_0044AFB0` through `Hood1C_ctor`, and the first `Vehicle_place_at` 0x614E10
/// follows them at draw 1403 while a gang-only model has it at 1400; the per-gang counts are 3 / 2 / 4 / 5 draws there
/// (one vehicle per list in the file), which moved the `+0x60` bit-7 draw of every later placement by that much.
/// [`crate::load_draws::loader_draws`] already counts these objects (they are `Car` / `Truck` objects in the World);
/// this spends their draws where the loader does.
fn consume_person_vehicle_draws(w: &mut World, boss: crate::world::ObjId) {
    for name in ["t1f_a", "t1f_b", "t1c"] {
        for id in w.obj(boss).child_list(name).to_vec() {
            for field in ["garage.cars", "garage.trucks", "vehicles"] {
                for v in w.obj(id).child_list(field).to_vec() {
                    let n = ctor_draws_of(w.obj(v).class);
                    for _ in 0..n {
                        w.rng.next();
                    }
                }
            }
        }
    }
}

pub fn place_gang_vehicles(w: &mut World) -> usize {
    place_gang_vehicles_with(w, |_| true)
}

/// [`place_gang_vehicles`] with a filter (the tests use it to run the placement alone). The steps:
/// 1. the draws: the loader's stream is replayed from the file's stored seed (`game.city.seed`, the `srand` value)
///    through the chunks before the gangs (blocks and kind-2/4 tiles, junctions with their markers, chunk 15's
///    vehicles and its / chunk 19's type-7 ctors - [`scenario_loader_prefix_draws`]) and then, gang by gang, one
///    `Gang_ctor` 0x6CAB20 draw, the vehicle lists of the gang's type-0x1F objects
///    ([`consume_person_vehicle_draws`]) and, per vehicle of the gang's own list, its constructor's (1 for a car,
///    2 for a truck) and the placement's one (the `+0x60` bit-7 draw). The World's own generator is left where
///    `World::after_game_load` put it (the same total); the emulated Scene 8 log (`drawret` probe: every `rand`
///    call with its return address) has exactly this order (the 0x1F cars right after `Gang_ctor`, then the list's
///    ctor/place pairs, the train's row at draw 1462).
/// 2. the placement of every vehicle: `Vehicle_place_at` 0x614E10 through the class's vt `+0x3C` (`Car0D_place_at`
///    0x5FA380 / `Truck0C_place_at` 0x6060B0), with the search started from the vehicle's loaded state (`+4` position,
///    `+0x4A` heading, `+0x124` tile, `+0x158` lane flags) - see [`place_loaded_vehicle`]. The stop marks the
///    placements set (`+0x2C` bit 0x80) are seen by the next vehicle's search (the original writes the live tiles).
/// 3. the ids: `+0x80` = game `+0x16F4`++ in the gang's list order, gang by gang, before the train's five.
pub fn place_gang_vehicles_with(w: &mut World, keep: impl Fn(crate::world::ObjId) -> bool) -> usize {
    if w.layout != Layout::Scenario {
        return 0;
    }
    let base = w.game.city.g_16f4.wrapping_sub(crate::world::LOAD_TRAIN_IDS);
    let mut replay = crate::rng::GameRng::after_load(w.game.city.seed);
    for _ in 0..scenario_loader_prefix_draws(w) {
        replay.next();
    }
    let saved = w.rng;
    w.rng = replay;
    w.game.city.g_16f4 = base;
    // the original's searches read the live map: build it once and keep the stop marks in it
    let mut map = crate::map::Map::from_game(&w.game);
    let mut placed = 0u32;
    for slot in 0..w.gangs.len() {
        let Some(boss) = w.gangs.get(slot).map(|g| g.boss) else { continue };
        let hq = match &w.obj(boss).data {
            ObjData::Gang(d) => crate::behaviour::Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 },
            _ => continue,
        };
        w.rng.next(); // `Gang_ctor`'s profile draw
        // the gang's 0x1F objects' own cars / trucks: constructed, never placed, no id
        consume_person_vehicle_draws(w, boss);
        for v in w.obj(boss).child_list("vehicles").to_vec() {
            if w.is_removed(v) {
                continue;
            }
            let ctor = ctor_draws_of(w.obj(v).class);
            if ctor == 0 {
                continue;
            }
            for _ in 0..ctor {
                w.rng.next();
            }
            if !keep(v) {
                // still consume the placement's draw so the stream stays the loader's
                w.rng.next();
                continue;
            }
            if place_loaded_vehicle(w, &mut map, v, hq).is_some() {
                placed += 1;
            }
        }
    }
    w.rng = saved;
    w.game.city.g_16f4 = base.wrapping_add(placed).wrapping_add(crate::world::LOAD_TRAIN_IDS);
    placed as usize
}

/// `Game_load` 0x450F80's last step (after chunk 14's vehicles are read; it draws nothing): the game caps the free
/// road vehicles at a fraction of the city and retires the excess. Measured on the original with the emulator's
/// `EmuNewGameSave` (`C<hex>` probes of `List_append_unique` 0x45ED70 and of `Entity_leave_world` 0x7127B0 on
/// `Scene1.dat`: 18 + 21 = 39 retirements, all at the loader's last draw, i.e. after the load's constructors):
///
/// - the cap is `min(n / 5, 150)` where `n` counts the map's blocks whose type is 1..4, 6..0x12, 0x27 or 0x2a..0x39
///   (the loop at 0x455f10..0x455f54 counts them over `blocks_w × blocks_h` entries, switching on block `+0x64`);
/// - `total = trucks + cars` of the loaded free lists (game list `+0x23C` / `+0x25C`, i.e. the file's lists);
/// - if `cap < total`: `r = total - cap`, the **cars** lose `cars * r / total` (the division truncates) and the
///   **trucks** `r - that`; taken from the head of each list (the file's order), the cars first;
/// - each removed vehicle is *retired*: off its free list and appended to game list `+0x24` (`Entity_leave_world`
///   0x7127B0, `List_append_unique` at 0x7127EE). Nothing else of it changes (the emulated save's records equal the
///   file's field by field), and no game draw is made (the stored seed is unchanged).
///
/// Measured: `Scene1.dat` 559 counted blocks -> cap 111, 70 cars + 80 trucks -> 39 retired (18 cars, then 21 trucks);
/// `Scene2.dat` 394 -> 78, 76 + 74 -> 72 (36 / 36). Before this the port kept all 150 free vehicles where the
/// original kept 111 / 78 and game list `+0x24` was 39 / 72 objects short, so every later element of chunk 14 (keyed
/// by position, the vehicles have no game id there) shifted: `Scene1.dat` went 12 632 -> **459** differences.
pub fn cap_free_vehicles(w: &mut World) -> usize {
    if w.layout != Layout::Scenario {
        return 0;
    }
    let counted = |t: u32| matches!(t, 1..=4 | 6..=0x12 | 0x27 | 0x2a..=0x39);
    let n = w.game.city.blocks.iter().filter(|b| counted(b.v_64)).count() as i32;
    let cap = (n / 5).min(150);
    let trucks = w.lists.trucks.len() as i32;
    let cars = w.lists.cars.len() as i32;
    let total = trucks + cars;
    if cap >= total || total == 0 {
        return 0;
    }
    let r = total - cap;
    let cars_removed = cars * r / total;
    let trucks_removed = r - cars_removed;
    let mut retired = Vec::new();
    for _ in 0..cars_removed {
        if w.lists.cars.is_empty() {
            break;
        }
        retired.push(w.lists.cars.remove(0));
    }
    for _ in 0..trucks_removed {
        if w.lists.trucks.is_empty() {
            break;
        }
        retired.push(w.lists.trucks.remove(0));
    }
    for id in &retired {
        w.list_add_unique(crate::world::GameList::Objects, *id);
        // a retired vehicle leaves its old tile: its stop mark 0x80 there is cleared (the emulated starts have 39 of
        // their 44 cleared marks at exactly these tiles, Scene1)
        let pos = match &w.obj(*id).data {
            ObjData::Car(c) => (c.base.base.pos.x, c.base.base.pos.y),
            ObjData::Truck(t) => (t.base.base.pos.x, t.base.base.pos.y),
            _ => continue,
        };
        set_tile_mark(w, pos.0, pos.1, 0x80, 0);
        // and its tile's entity list: game list `+0x24` is the list the loaders take off the map (a saved game
        // reloaded from this start has it off the tiles; the rooftop view drew the retired truck of Scene 1 at
        // (45, 77) where the original draws none)
        w.unlink_from_map(*id);
    }
    w.reindex();
    retired.len()
}

/// The tutorial start of `App_start_game` (launch mode 6) on a World built from a tutorial file (saved layout):
/// `Launch_apply_leaders` 0x669190 with `players[g]` for gang `g` (as [`start_scenario`]; no informer draw, the saved
/// layout keeps the informers' levels), then game `+0x2EC2` = 1 ([`World::tutorial`]). No game draw (module doc).
pub fn start_tutorial(w: &mut World, players: &[Option<LeaderDetails>]) {
    for (g, p) in players.iter().enumerate().take(w.gang_count()) {
        if let Some(p) = p {
            apply_leader(w, g, p);
        }
    }
    w.tutorial = true;
}

/// The version string `Game_save` 0x65D320 writes into chunk 24 (constant 0x7B9DB4; the length written includes
/// the NUL).
pub const SAVED_VERSION: &str = "V1.0b2r291098-01(E)";

/// A text-table string as chunk 1 stores it (`u8 len; char[len]`): the bytes of the string (one byte per char,
/// as `TextReader` read them) without its NUL.
pub fn save_string(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// A business phrase ("An …", "The …") as chunk 1 stores it (`u8 len; char[len]`): with its NUL (checked on
/// the saved games).
pub fn save_phrase(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s.chars().map(|c| c as u32 as u8).collect();
    v.push(0);
    v
}

/// A report phrase as chunk 18 stores it (`u32 len; char[len]`).
pub fn report_string(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// Turns a World built from a scenario file (layout `V1.0b1r161098`, `Game_load` 0x450F80) into the form a
/// saved game has, so that [`World::to_save`] writes the saved-game layout (`V1.0b2r291098`) like the original:
/// `Game_save` 0x65D320 has only the saved-game writer, so a game started from a scenario is always saved in
/// the saved layout. What the scenario layout lacks gets the value the original holds in memory after the
/// scenario load (constructor defaults / text tables; docs/systems/new_game.md "Saving a scenario-started game"):
/// - chunk 24: the saved version string;
/// - chunk 1: the business / illegal business names and their five phrases from `economics.txt` /
///   `illegal economics.txt` (the scenario loader reads those tables first and then only the numbers);
/// - chunk 18: the 13 phrases of `LastWeekReport.txt`;
/// - every actor: the bit-field byte 10 (`+0x28` bit 7; `Actor_ctor` 0x5A1580 clears it, the scenario actor
///   loader 0x44CC60 does not read it);
/// - informers (0x24): `+0x9A`; gangs: `+0x51C` (wage mode), `+0x830` (hidden tax); chunk 9: the option flags;
///   chunk 5: the second mixed hood list (empty); police (0x21): the fifth list of type 0x12 (empty).
///
/// Nothing is done for a World that already has the saved layout.
pub fn to_saved_layout(w: &mut World) {
    if w.layout != Layout::Scenario {
        return;
    }
    w.layout = Layout::Saved;
    w.game.layout = Layout::Saved;
    let mut raw = SAVED_VERSION.as_bytes().to_vec();
    raw.push(0);
    w.game.version = formats::save::header::Version { text: SAVED_VERSION.into(), raw };

    // Chunk 1: the names and phrases of the text tables, record by record.
    let t = &w.tables;
    for (k, b) in w.game.economy.businesses.iter_mut().enumerate() {
        let src = t.economics.businesses.get(k);
        b.name = Some(src.map(|s| save_string(&s.name)).unwrap_or_default());
        b.phrases = Some(std::array::from_fn(|i| src.map(|s| save_phrase(&s.phrases[i])).unwrap_or_default()));
    }
    for (k, b) in w.game.economy.illegal.iter_mut().enumerate() {
        let src = t.illegal_economics.get(k);
        b.name = Some(src.map(|s| save_string(&s.name)).unwrap_or_default());
        b.phrases = Some(std::array::from_fn(|i| src.map(|s| save_phrase(&s.phrases[i])).unwrap_or_default()));
    }
    // Chunk 18: the report phrases.
    w.game.report.phrases = Some(t.last_week_report.lines.iter().map(|l| report_string(l)).collect());

    // Objects.
    w.tile_people.dirty.mark_all();
    for o in w.objects.iter_mut() {
        if let Some(a) = o.data.actor_mut() {
            if a.bits_24.0.len() == 12 {
                a.bits_24.0.insert(10, 0);
            }
        }
        match &mut o.data {
            ObjData::T24(p) => {
                if p.f_9a.0.is_none() {
                    // Type24_ctor 0x630B30 clears +0x9A; Person24_load_scen 0x444940 does not read it.
                    p.f_9a.0 = Some(0);
                }
            }
            ObjData::Gang(g) => {
                if g.wage_mode.0.is_none() {
                    // The scenario gang loader 0x4474A0 sets +0x51C = 2 in place of reading it (the gang ctor
                    // 0x6CAB20 clears it); the tutorials' four gangs hold 2 as well.
                    g.wage_mode.0 = Some(2);
                }
                if g.hidden_tax.0.is_none() {
                    // Gang ctor 0x6CAB20: +0x830 = 0; not read by 0x4474A0.
                    g.hidden_tax.0 = Some(0);
                }
            }
            _ => {}
        }
        if matches!(o.data, ObjData::T21(_)) && !o.children.iter().any(|c| c.field == "type12.4") {
            // The scenario loader 0x44D4F0 reads four lists (+0x118, +0x138, two via 0x435B60); the saved form has
            // five and the tutorials (saved layout, same start) hold [4, 38, 0, 16, 0]: the fifth one is missing.
            o.children.push(crate::world::ChildList { field: "type12.4", ids: Vec::new() });
        }
    }
    if w.values.option_flags.is_none() {
        // Written by 0x482BC0 from a message log (ctor 0x47FF60: +0x8C and +0x92..+0x97 = 0), which a scenario does
        // not load: 0 for a fresh game, as in the tutorials. (Filters the player sets later are UI state.)
        w.values.option_flags = Some(0);
    }
}

#[cfg(test)]
mod tests {
    use super::{find_stop_after_leaving, scenario_placed_bits_158};

    /// The loader's constructor draws per class (`Vehicle_ctor` 0x60FCA0 once, `Truck0C_ctor` 0x605EB0 twice, the
    /// train its own count) - the rule both `loader_draws` and the scenario placement use.
    #[test]
    fn the_loaders_constructor_draw_per_class() {
        use super::ctor_draws_of;
        use crate::world::Class;
        assert_eq!(ctor_draws_of(Class::Car), 1);
        assert_eq!(ctor_draws_of(Class::Truck), 2);
        assert_eq!(ctor_draws_of(Class::Tram), 1);
        assert_eq!(ctor_draws_of(Class::Train), crate::load_draws::TRAIN_DRAWS);
        assert_eq!(ctor_draws_of(Class::Actor), 0);
    }

    /// [`consume_person_vehicle_draws`] spends exactly the constructor draws of the vehicles a gang's type-0x1F
    /// objects own (one per car, two per truck, over the `garage` and `vehicles` child lists of the `t1f_a` / `t1f_b`
    /// / `t1c` objects), so the gang's own vehicle list starts at the loader's stream position. Scene 1 has such
    /// vehicles (the file's own records); the test skips without the game install.
    #[test]
    fn the_person_vehicle_lists_cost_their_constructor_draws() {
        use super::{consume_person_vehicle_draws, ctor_draws_of};
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(bytes) = std::fs::read(g.path("Scenarios/Scene1.dat")) else { return };
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let mut w = crate::world::World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        let mut want = 0u32;
        let mut bosses = Vec::new();
        for gang in &w.gangs {
            bosses.push(gang.boss);
        }
        for boss in &bosses {
            for name in ["t1f_a", "t1f_b", "t1c"] {
                for id in w.obj(*boss).child_list(name) {
                    for field in ["garage.cars", "garage.trucks", "vehicles"] {
                        for v in w.obj(*id).child_list(field) {
                            want += match w.obj(*v).class {
                                crate::world::Class::Car | crate::world::Class::Tram => 1,
                                crate::world::Class::Truck => 2,
                                _ => panic!("a person's vehicle is a road vehicle"),
                            };
                        }
                    }
                }
            }
        }
        assert!(want > 0, "Scene1's type-0x1F objects own vehicles");
        // every one of them is a class the shared rule counts the same way
        for boss in &bosses {
            for name in ["t1f_a", "t1f_b", "t1c"] {
                for id in w.obj(*boss).child_list(name) {
                    for field in ["garage.cars", "garage.trucks", "vehicles"] {
                        for v in w.obj(*id).child_list(field) {
                            assert!(ctor_draws_of(w.obj(*v).class) > 0);
                        }
                    }
                }
            }
        }
        let before = w.rng.seed;
        for boss in bosses {
            consume_person_vehicle_draws(&mut w, boss);
        }
        let (a, c) = crate::rng::GameRng::jump_by(u64::from(want));
        assert_eq!(w.rng.seed, before.wrapping_mul(a).wrapping_add(c), "{want} constructor draws");
    }

    /// After a scenario start every car / truck stands on the tile list of its own position, and a retired free
    /// vehicle (game list `+0x24`) is on none (rooftop view of a new game: the placed HQ cars were drawn two tiles
    /// off, sideways to their kerb, and a retired truck was drawn at all). The same lists a save of the start
    /// reloads to. Skips without the game install.
    #[test]
    fn scenario_start_lists_vehicles_on_their_own_tiles() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(bytes) = std::fs::read(g.path("Scenarios/Scene1.dat")) else { return };
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let mut w = crate::world::World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        super::start_scenario(&mut w, &[None], &mut crate::rng::CrtRng::default());
        let retired: std::collections::HashSet<_> = w.lists.objects.iter().copied().collect();
        let mut checked = 0;
        for i in 0..w.objects.len() {
            let id = crate::world::ObjId(i as u32);
            if w.is_removed(id) || !matches!(w.obj(id).class, crate::world::Class::Car | crate::world::Class::Truck) {
                continue;
            }
            let Some(e) = w.obj(id).data.entity() else { continue };
            let own = (e.pos.x, e.pos.y);
            if retired.contains(&id) {
                assert_eq!(w.tile_people.tile_of(id), None, "retired vehicle {i} is still on a tile");
            } else {
                assert_eq!(w.tile_people.tile_of(id), Some(own), "vehicle {i} is listed away from its own tile");
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn scenario_vehicle_placement_clears_transient_158_flags() {
        assert_eq!(scenario_placed_158_cases(), (0x18, 0x1E, 0x18));
    }

    fn scenario_placed_158_cases() -> (u8, u8, u8) {
        (scenario_placed_bits_158(0xF8), scenario_placed_bits_158(0xFE), scenario_placed_bits_158(0x18))
    }

    /// A hand-made map (4 x 4 blocks = 20 x 20 tiles): a two-tile-wide street column at x = 8 / 9 for y = 6..10,
    /// buildings everywhere else. The gang's HQ is the street tile (8, 8).
    const MAP: &str = "\
        size 4 4\n\
        row 6 # # # # # # # # R2 R2 # # # # # # # # # #\n\
        row 7 # # # # # # # # R2 R2 # # # # # # # # # #\n\
        row 8 # # # # # # # # R2 R2 # # # # # # # # # #\n\
        row 9 # # # # # # # # R2 R2 # # # # # # # # # #\n\
        row 10 # # # # # # # # R2 R2 # # # # # # # # # #\n";

    /// `Vehicle_place_at` 0x614E10 clears the stop bits of the tile the vehicle stands on **before** the search, so a
    /// vehicle parked on a marked kerb stops there again (the spiral of `Vehicle_find_stop` 0x6161E0 sees it free).
    /// The same search *without* that first step skips the marked kerb and takes the next free one - the difference
    /// the scenario starts of Scenarios 4 / 10 and Multiplayer 8 showed.
    #[test]
    fn a_vehicle_leaves_its_kerb_mark_before_the_search() {
        use crate::behaviour::Pos;
        use crate::vehicle_route::{find_stop, StopVehicle};
        let vehicle = Pos { x: 8, y: 7, sx: 0x30, sy: 0x30 };
        let hq = Pos { x: 8, y: 8, sx: 0x30, sy: 0x30 };
        let mut map = crate::map::Map::from_spec(MAP);
        // the file's kerb mark on the tile the vehicle stands on
        map.tile_mut(8, 7).unwrap().flags2c = 0x80;
        let tile = map.tile(8, 7).copied();
        let sv = StopVehicle { pos: vehicle, heading: 0, dirs: 16, tile: tile.as_ref(), flags158: 0 };
        // 1. the original's order: cleared first, so the vehicle keeps its own kerb
        let mut rng = crate::rng::GameRng::new(1);
        let mut q = Vec::new();
        let s = find_stop_after_leaving(&mut map, &mut rng, &mut q, &sv, hq);
        assert!(s.found == 1, "a street kerb exists");
        assert_eq!((s.pos.x, s.pos.y), (8, 7), "the vehicle took the kerb it stands on");
        assert_eq!(map.tile(8, 7).unwrap().flags2c & 0xE0, 0, "its own mark stays cleared");
        // 2. the same search with the mark left in place: the marked kerb is skipped and the next kerb is taken
        let mut map = crate::map::Map::from_spec(MAP);
        map.tile_mut(8, 7).unwrap().flags2c = 0x80;
        let tile = map.tile(8, 7).copied();
        let sv = StopVehicle { pos: vehicle, heading: 0, dirs: 16, tile: tile.as_ref(), flags158: 0 };
        let mut q = Vec::new();
        let s = find_stop(&map, &mut rng, &mut q, &sv, hq, true);
        assert_eq!((s.pos.x, s.pos.y), (9, 7), "the marked kerb is skipped without the clear");
    }
}
