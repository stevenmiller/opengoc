// SPDX-License-Identifier: GPL-3.0-or-later
//! The four gangs of a new city as World objects (`w.gangs`): `Gang_ctor` 0x6CAB20 / `Gang_init` 0x6CBE10 (step
//! 18, [`super::people::People::gangs`]) and the HQ pass ([`super::start::GangStart`]).
//!
//! A gang object (type 0x1E, the boss) is made from the scenario's first gang object as a template (the fields
//! `Gang_init` / the HQ pass do not set keep the template's values; checked (run 49 E): the GANGS rows of the 12
//! `run34_newcity` emulator goldens cover every scalar field `+0x04..+0x830` except the names, and the actor bit
//! fields beyond the body / sex / group (`+0x24` bits 15-31, `+0x28` bits 5-31, `+0x11`, `+0x4C`) are 0 on the
//! nc33c s2 / s6 / opp2 `.gangs` dumps and in the port; the territory grids / lists are the `TODO` below), with its child lists and
//! references cleared, then: the `HoodBase_init` record (position, home, hostility / fear / attitude per gang,
//! face, id, `+0x70`, `+0x80`, loyalty, sex / name group `+0x28` bits 0–4, body `+0x24` bits 0–14), `Gang_init`'s
//! `+0x0C` / `+0x0E` / `+0x0F` = 0 (the sprite `Body_reroll` drew is dropped), the HQ (`+0x2D0` / `+0x2D6` = the HQ
//! block's centre, sub 0x30/0x30), `+0x4CD` out-of-game 0, the stocks `+0x32C..+0x340` and the size `+0x528` 0
//! (`Gang_ctor` 0x6CAB20; [`apply_members`] sets them after 0x6CC190). The bit-field bytes take the World's layout
//! (the scenario template has 12, a saved-layout World 13: [`crate::new_game::to_saved_layout`]'s byte 10 = 0). The
//! gang slot gets empty tile lists, zero statistics (the template's length) and no deliveries.
//!
//! `TODO`: the lieutenant (`GangStart::lieutenant`, type 0x1C) and the members of `Gang_new_city_members`
//! (`GangMembers`) as objects in the gang's lists; the gang profile byte (`People::profiles`, `Gang_ctor`), the
//! names (`+0x7F4..`), the territory grids; creation order / object ids (the gangs come after the owners here).

use formats::save::objects::person::Gang;

use crate::person::HoodBaseInit;
use crate::world::{Class, GangSlot, GangTiles, ObjData, ObjId, Ref, World};

use super::start::GangStart;

/// The template: the first gang object of the scenario World and its statistics length.
#[derive(Debug, Clone)]
pub struct GangProto {
    pub gang: Gang,
    pub stats_len: usize,
}

/// The template of [`place_gangs`] from a (scenario) World; `None` without gangs.
pub fn proto(w: &World) -> Option<GangProto> {
    let s = w.gangs.first()?;
    match &w.obj(s.boss).data {
        ObjData::Gang(g) => Some(GangProto { gang: (**g).clone(), stats_len: s.stats.len() }),
        _ => None,
    }
}

/// The gang object of gang `slot` (see the module documentation). `money` = game `+0x25C0`: `Gang_init` sets the
/// cash `+0x514` to it and `+0x518` to half (C division); `Gang_ctor` the slot `+0xF8`.
///
/// Run 34 L (EmuNewCity8 `.gangs` of fe4 / opp2 / opp3 / s3 / hum2, every gang): `+0x84` = 0x20F00 | slot; the
/// position and home = the HQ centre `+0x2D0` (sub-tile 0x30, 0x30; `Gang_week_update` of the week tail moves the
/// boss there); the personality `+0x4B4..+0x4BA` = `PERSONALITIES[profile]` (the `Gang_ctor` draw, `profile`),
/// (a human gang's `+0x4B8` becomes 0x7E in [`init_attitudes`]); `+0x824` = `GetTickCount()` of `Gang_ctor`, 1000
/// in the emulator (nothing in the sim reads it).
pub fn gang_object(proto: &Gang, init: &HoodBaseInit, start: &GangStart, slot: usize, money: i32) -> Gang {
    gang_object_with(proto, init, start, slot, money, None)
}

/// [`gang_object`] with the `Gang_ctor` profile draw (run 34 L).
pub fn gang_object_with(proto: &Gang, init: &HoodBaseInit, start: &GangStart, slot: usize, money: i32, profile: Option<u8>) -> Gang {
    let mut d = proto.clone();
    // `Gang_ctor` creates these name buffers empty before `Gang_init`/`Gang_apply_leader` writes them; the scenario
    // prototype's strings must not leak through a shorter generated name.
    d.first_name.fill(0);
    d.second_name.fill(0);
    d.nick_name.fill(0);
    d.f_2bc.fill(0);
    d.gang_index = slot as u8;
    if let Some(p) = profile {
        d.personality = crate::gang_ai::PERSONALITIES[usize::from(p) % 24];
    }
    d.f_824 = 1000;
    d.cash = money as u32;
    d.allowance = (money / 2) as u32;
    let ci = &init.civilian;
    {
        let hb = &mut d.base;
        hb.loyalty = init.loyalty;
        hb.nickname = init.b70;
        hb.intelligence = init.b80;
        hb.flags = 0x20F00 | slot as u32;
        let c = &mut hb.base;
        c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
        c.f_60 = ci.facing;
        c.street_kind = if ci.pos.is_some() { 0x29 } else { 0x36 };
        let a = &mut c.base.base;
        a.base.kind = 0x1E;
        // Gang_init 0x6CBE10: `*(u16 *)(this + 0x0C) = 0` after HoodBase_init (emulator set1.gangs: 0 for all four)
        a.base.f_0c = 0;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        a.base.f_10 = 0;
        // the HQ centre (run 34 L; `HoodBase_init`'s position `ci.pos` does not survive the week tail)
        let (px, py) = (start.site.centre.0 as i16, start.site.centre.1 as i16);
        a.base.pos.x = px;
        a.base.pos.y = py;
        a.base.pos.f_4 = 0x30;
        a.base.pos.f_5 = 0x30;
        a.tick_counter = ci.actor.b44;
        a.hostility = crate::gang_slots::GangBytes::from_le_bytes(init.hostility);
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(init.fear);
        a.attitude = crate::gang_slots::GangBytes::from_le_bytes(init.attitude);
        a.face = init.face.0;
        a.face_part = init.face.1;
        a.game_id = ci.actor.id as u32;
        a.f_3e = crate::map_size::coord_of(px);
        a.f_3f = crate::map_size::coord_of(py);
        a.bits_24b = 0;
    }
    let (cx, cy) = start.site.centre;
    for p in [&mut d.pos_2d0, &mut d.pos_2d6] {
        p.x = cx as i16;
        p.y = cy as i16;
        p.f_4 = 0x30;
        p.f_5 = 0x30;
    }
    d.out_of_game = 0;
    d.running_for_mayor = 0;
    // Gang_ctor 0x6CAB20: the stocks +0x32C..+0x340 and the size +0x528 start at 0 ([`apply_members`] sets them)
    d.stock_weapon10 = 0;
    d.stock_weapon9 = 0;
    d.stock_weapon2 = 0;
    d.stock_weapon1 = 0;
    d.stock_weapon3 = 0;
    d.stock_explosives = 0;
    d.size = 0;
    // Gang_ctor 0x6CAB20: its five bit grids (0x411C90: blocks / blocks / tiles / tiles / blocks) start zeroed; the
    // template's territory `+0x54C` held the scenario's blocks (run 49 E2: 6 shared cells in every new gang's
    // territory, `PowerShare_week` counted them)
    for grid in [&mut d.grid_a, &mut d.grid_b, &mut d.grid_c] {
        grid.data.iter_mut().for_each(|x| *x = 0);
    }
    d
}

/// Writes `HoodBase_init`'s sex / name group (`+0x28` bits 0 / 1–4 = `flags` bits 0–4) and body (`+0x24` bits
/// 0–14) into the actor bit-field bytes of `d` in `layout`, first giving the bytes that layout's length (12 →
/// 13 for the saved layout: byte 10, `+0x28` bit 7, = 0, as [`crate::new_game::to_saved_layout`]).
pub fn set_body_bits(d: &mut Gang, layout: formats::save::header::Layout, body: u32, flags: u8) {
    let (sex_i, group_i) = crate::new_game::sex_group_index(layout);
    let b = &mut d.base.base.base.base.bits_24.0;
    if b.len() == 12 && layout == formats::save::header::Layout::Saved {
        b.insert(10, 0);
    }
    if b.len() > group_i {
        b[0] = (body & 0x3F) as u8;
        b[1] = (body >> 6 & 3) as u8;
        b[2] = (body >> 8 & 7) as u8;
        b[3] = (body >> 11 & 1) as u8;
        b[4] = (body >> 12 & 7) as u8;
        b[sex_i] = b[sex_i] & !1 | flags & 1;
        b[group_i] = b[group_i] & !0xF | flags >> 1 & 0xF;
    }
}

/// The end of `Gang_new_city_members` 0x6CC190(`n`) for every gang: `+0x330` (pistol stock) = `n` (written before
/// the members are made; `Gang_add_member` then adds each member's weapon `+0xC4`, which a new member does not
/// have: the emulator shows `n` and the other weapon stocks 0), `+0x528` = `Gang_size` 0x6D8B80 = the gang, its HQ
/// lieutenant, the boss (type 0x1F), the second and the `n − 2` hoods = `max(n, 2) + 2`, `+0x340` = the
/// `Constants.txt` start explosives (0x902848). Emulator set1 (n = 9): 9 / 11 / 3 for all four gangs.
/// For `n` = 1 (hoods set-up 2, the smallest: `+0x25C4` is clamped to 2..=50) the hood loop `0 < n − 2` makes
/// none (decompile 0x6CC190), so the size is 4 as `max(n, 2) + 2`.
/// Also (run 34 T, EmuNewCity8 snapshots and a probe on 0x6DF6C0, seed 3: called from 0x6CC4DA with (g, 0) for each
/// gang g): 0x6CC190 sets the gang's hostility to itself through its setter `Gang_set_hostility` 0x6DF6C0 (vt
/// `+0x68`) to 0, which the setter raises to 0x6A.
pub fn apply_members(w: &mut World, n: i32, start_explosives: i32) {
    for g in 0..w.gangs.len() {
        let boss = w.gangs[g].boss;
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            d.stock_weapon9 = n as u32;
            d.size = (n.max(2) + 2) as u32;
            d.stock_explosives = start_explosives as u32;
            if g < crate::gang_slots::MAX_GANGS {
                // Gang_set_hostility(g, 0) = max(0, 0x6A)
                d.base.base.base.base.hostility[g] = 0x6A;
            }
        }
    }
}

/// Puts the four gangs into `w` (objects of class `Gang`, slots `w.gangs[0..4]`) with the starting money `money`
/// (game `+0x25C0`), the `Gang_ctor` profiles and `GangIsAi` per gang; returns their ids.
pub fn place_gangs(w: &mut World, proto: &GangProto, inits: &[HoodBaseInit], starts: &[GangStart], money: i32, profiles: &[u8], ai: &[bool], clock: Option<fn() -> u32>) -> Vec<ObjId> {
    w.gangs.clear();
    let mut ids = vec![];
    for (slot, (init, start)) in inits.iter().zip(starts).enumerate() {
        let mut d = gang_object_with(&proto.gang, init, start, slot, money, Some(profiles[slot]));
        if let Some(clock) = clock {
            d.f_824 = clock();
        }
        // FL1 (run 82 ae): the template's 40 x 32 grids at the city's size on a Fan large city
        w.map_size().fit_gang_grids(&mut d);
        // each gang object's own route: `Gang_ctor` 0x6CAB20 runs the person init (`Person_init` 0x4A4380 -> one order
        // serial); the port cloned the prototype's, so all four shared one serial and the city's counter ended one
        // short per gang (measured: the emulated seed-1 city has 2 567..2 570 there and a counter of 2 941, the port
        // 543 four times and 2 936)
        d.base.base.base.route = Some(formats::save::objects::person::Route {
            head: crate::tick::people::new_order(&mut w.order_serial),
            steps: Vec::new(),
        });
        set_body_bits(&mut d, w.layout, init.body, init.flags);
        let id = w.add_object(Class::Gang, ObjData::Gang(Box::new(d)), None);
        w.gangs.push(GangSlot {
            boss: id,
            tiles: GangTiles::default(),
            stats: vec![0; proto.stats_len],
            deliveries: vec![],
            // `GangStats +0x88` points back to this gang object in the generated-city saves.
            stats_88: Ref::To(id),
        });
        ids.push(id);
    }
    // the gang objects' `+0x84` bits 8..11 (`0x20F00`, `Gang_init`'s mark-known loop): gangs 4..7 in
    // `sim::gang_bits` (Fan, run 82 ab; nothing in a game of up to four gangs)
    for &id in &ids {
        crate::gang_bits::hood_know_all(w, id);
    }
    init_attitudes(w, ai);
    ids
}

/// The gang-to-gang part of `Gang_init` 0x6CBE10, gang 0..3 in order (run 34 L; all four gangs were constructed
/// first): a human gang sets its personality byte `+0x4B8` = 0x7E and its hostility towards every gang j to
/// `((+0x4B8 + j's +0x4B8) / 0x7E) · 0x21 + 0x7A` (j's byte as it is at that moment: the later gangs still have
/// their profile's); an AI gang does the same towards the human gangs and sets 0x7A towards the AI gangs. Every
/// value goes through the gang's setter 0x6DF6C0 (at least 0x6A). Then per gang j `+0x490 + j` = 0x7F and the
/// stance `+0x4BB + j` (= `+0x4BF + j` = `+0x4C3 + j`) and its weight `+0x4C7 + j` from that hostility: < 0x7B 1 / 2,
/// < 0x9C 1 / 7, < 0xBD 2 / 12, < 0xDE 3 / 17, else 4 / 22. An AI gang also sets byte `+0x90` = 1 of game
/// `+0x24D4 + 4g` (run 34 Y): that object is the gang's message log (class 0x15, docs/systems/message_log.md) and
/// `+0x90` its "muted" flag (no beep / flashing button for a new message; `Gang_ai_turn` 0x6D6070 sets it again every
/// week, 0x482450 at each week end for every log but the local player's): [`crate::message_log::Log::muted`].
/// EmuNewCity8 fe4 / opp1 / opp2 / opp3 / h10b10 / hum2 / s3: every gang's stances and, after the week tail's decay
/// ([`week_tail_attitudes`]), hostility bytes equal.
pub fn init_attitudes(w: &mut World, ai: &[bool]) {
    let n = w.gang_count();
    let nb = w.gang_bytes();
    let ai = |g: usize| ai.get(g).copied().unwrap_or(true);
    let p4 = |w: &World, j: usize| match &w.obj(w.gangs[j].boss).data {
        ObjData::Gang(d) => u32::from(d.personality[4]),
        _ => 0,
    };
    for g in 0..n {
        let boss = w.gangs[g].boss;
        if !ai(g) {
            if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
                d.personality[4] = 0x7E;
            }
        } else {
            w.message_log.logs[g].muted = true;
        }
        let own = p4(w, g);
        let h: Vec<u8> = (0..nb).map(|j| {
            let v = if !ai(g) || (j < n && !ai(j)) {
                let k = (own + if j < n { p4(w, j) } else { 0 }) / 0x7E;
                ((k as u8).wrapping_mul(0x21)).wrapping_add(0x7A)
            } else {
                0x7A
            };
            v.max(0x6A)
        }).collect();
        let stance = |v: u8| match v {
            0..=0x7A => (1, 2),
            0x7B..=0x9B => (1, 7),
            0x9C..=0xBC => (2, 12),
            0xBD..=0xDD => (3, 17),
            _ => (4, 22),
        };
        let bytes = |f: &dyn Fn(u8) -> u8| {
            let mut b = crate::gang_slots::GangBytes::ZERO;
            for (j, &v) in h.iter().enumerate() {
                b[j] = f(v);
            }
            b
        };
        let (hb, st, wt, f490) = (bytes(&|v| v), bytes(&|v| stance(v).0), bytes(&|v| stance(v).1), bytes(&|_| 0x7F));
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            d.base.base.base.base.hostility = hb;
            d.f_490 = f490;
            d.stance = st;
            d.diplomacy_offer = d.stance;
            d.last_stance = d.stance;
            d.stance_weight = wt;
        }
    }
}

/// The attitudes of the city's people towards the Fan gangs past the fourth (run 82 y, docs/fan_eight_gangs.md
/// "New city"): the original's person inits draw four gang bytes (hostility `+0x18`, fear `+0x1C`, attitude `+0x20`);
/// a gang `g` ≥ 4 takes the bytes of gang `g & 3` (of gang `(g + 1) & 3` for a person of gang `g & 3` itself, whose
/// byte is his own gang's mark), and a member of gang `g` ≥ 4 swaps his own gang's mark into column `g`. No draws.
/// The gang objects keep [`init_attitudes`]'s values. Nothing for a game of up to four gangs.
pub fn mirror_attitudes(w: &mut World) {
    mirror_columns(w, false);
}

/// [`mirror_attitudes`] for the people made during play (run 82 y): every actor whose bytes of gangs 4.. are all 0
/// (a new civilian, recruit, policeman, informer, ... : the original's inits fill four gangs) gets them as a person
/// of the new city does. Called at each week end; nothing in a game of up to four gangs. No draws.
pub fn mirror_new_people(w: &mut World) {
    mirror_columns(w, true);
}

fn mirror_columns(w: &mut World, only_new: bool) {
    let n = w.gang_count();
    if n <= crate::gang_slots::ORIGINAL_GANGS {
        return;
    }
    let bosses: Vec<ObjId> = w.gangs.iter().map(|s| s.boss).collect();
    for i in 0..w.objects.len() {
        let id = ObjId(i as u32);
        if w.is_removed(id) || w.obj(id).class == Class::Gang {
            continue;
        }
        if only_new {
            let Some(a) = w.obj(id).data.actor() else { continue };
            let wide = |b: &crate::gang_slots::GangBytes| b.bytes()[crate::gang_slots::ORIGINAL_GANGS..n].iter().any(|&v| v != 0);
            if wide(&a.hostility) || wide(&a.fear) || wide(&a.attitude) {
                continue;
            }
        }
        let own = crate::actions::gang_of(w, id).and_then(|g| bosses.iter().position(|&b| b == g));
        let Some(a) = w.obj_mut(id).data.actor_mut() else { continue };
        for f in [&mut a.hostility, &mut a.fear, &mut a.attitude] {
            for g in crate::gang_slots::ORIGINAL_GANGS..n {
                let mut src = g & 3;
                if own == Some(src) {
                    src = (src + 1) & 3;
                }
                f[g] = f[src];
            }
            if let Some(o) = own.filter(|&o| o >= crate::gang_slots::ORIGINAL_GANGS) {
                // his own gang's mark (written at `o & 3` by the four-gang inits) goes to column o
                f[o] = f[o & 3];
                f[o & 3] = f[((o & 3) + 1) & 3];
            }
        }
    }
}

/// The week tail's hostility step of each new gang (run 34 L): `Gang_week_update`'s decay of the bytes `+0x18 + j`
/// (`crate::gang_week::decay_gang_attitude`). The gang's own byte is 0x6A already ([`apply_members`]: 0x6CC190's
/// setter call; run 34 T) and stays.
pub fn week_tail_attitudes(w: &mut World) {
    let nb = w.gang_bytes();
    for g in 0..w.gang_count() {
        let boss = w.gangs[g].boss;
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            let a = &mut d.base.base.base.base;
            for j in 0..nb {
                a.hostility[j] = crate::gang_week::decay_gang_attitude(a.hostility[j]);
            }
        }
    }
}

/// `Gang_init` 0x6CBE10's names of a gang without a player record (or with an empty first name): `+0x7F4` = the
/// first name `Name_get(+0x3C, group, 1, sex)` (0x461A90), `+0x802` = the surname `(+0x3D, 2)` (0x461AC0), `+0x810` =
/// the nickname `(+0x70, 3)` (0x461AF0), from the indices `HoodBase_init` picked; then 0x46BB10 (after
/// `Game_new_city`, every gang of a single-player game): the short name `+0x2BC` = first letter + ". " + surname
/// (as `crate::new_game::apply_leader`). `name_get(index, group, which, sex)` is `Name_get` 0x58DEC0 (the strings
/// of `Data/Names/Names.dat`, which the World does not keep). Gangs with a record got their names in
/// [`super::build::build_with`] (`apply_leader`) and only get the short name here.
pub fn gang_names(w: &mut World, settings: &super::build::NewGameSettings, name_get: &dyn Fn(u8, u8, u8, u8) -> Option<String>) {
    // the game's strings are bytes (Latin-1)
    let latin1 = |s: &str| -> Vec<u8> { s.chars().map(|c| u32::from(c).min(0xFF) as u8).collect() };
    let layout = w.layout;
    for g in 0..w.gang_count() {
        let recorded = settings.leaders.get(g).and_then(|l| l.as_ref()).is_some_and(|l| !l.first_name.is_empty());
        let boss = w.gangs[g].boss;
        let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { continue };
        if !recorded {
            let a = &d.base.base.base.base;
            let (sex, group) = crate::new_game::sex_and_group(layout, a).unwrap_or((0, 0));
            let (i1, i2, i3) = (a.face, a.face_part, d.base.nickname);
            if let (Some(f), Some(s), Some(n)) = (name_get(i1, group, 1, sex), name_get(i2, group, 2, sex), name_get(i3, group, 3, sex)) {
                // `Gang_init`'s own `strcpy`s (run 46 E2): a long name runs on into the next field
                crate::succession::gang_init_names_from(d, [Some(&latin1(&f)), Some(&latin1(&s)), Some(&latin1(&n))], false);
            }
        }
        // 0x46BB10 = `Gang_set_name`
        crate::succession::gang_set_name(d);
    }
}

/// The HQ pass's links of each gang `g` (run 34 L; EmuNewCity8 maps and `plist` lines of s3e / fe4e / h10e): the
/// HQ centre (the kind-2 tile) has the gang as controller `+0x2C` and owner `+0x30`, the HQ building (kind 3 / 9)
/// the gang as owner; the gang's tile lists `+0x1DC` = [building], `+0x1FC` = [centre], `+0x21C` = [building] (the
/// claims of [`super::start::claim_businesses`] are appended after it).
pub fn hq_links(w: &mut World, gangs: &[GangStart]) {
    let bw = w.game.city.blocks_w as i32;
    for (g, gs) in gangs.iter().enumerate() {
        let Some(boss) = w.gangs.get(g).map(|s| s.boss) else { continue };
        let (centre, building) = (gs.site.centre, gs.site.building);
        for ((x, y), ctl) in [(centre, true), (building, false)] {
            let (bi, k) = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
            let i = match w.tile_links.iter().position(|l| l.block == bi && l.tile == k) {
                Some(i) => i,
                None => {
                    w.tile_links.push(crate::world::TileLink { block: bi, tile: k, f_2c: Ref::Null, f_30: Ref::Null });
                    w.tile_links.len() - 1
                }
            };
            let l = &mut w.tile_links[i];
            if ctl {
                l.f_2c = Ref::To(boss);
            }
            l.f_30 = Ref::To(boss);
        }
        let t = &mut w.gangs[g].tiles;
        let (c, b) = ([crate::map_size::pos16(centre.0), crate::map_size::pos16(centre.1)], [crate::map_size::pos16(building.0), crate::map_size::pos16(building.1)]);
        t.tiles_1dc = vec![b];
        t.tiles_1fc = vec![c];
        t.tiles_21c = vec![b];
    }
}
