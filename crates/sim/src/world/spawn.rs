// SPDX-License-Identifier: GPL-3.0-or-later
//! Creating people and businesses in the World with the data-file tables ([`super::GameAssets`]): the weekly
//! civilian top-up (`new Civilian` 0x5D1D20 + `Civilian_init` 0x5D1FB0) and a new legal business on an empty lot
//! (`Lot_build` 0x54FA60, size-1 records, with `Business_setup` 0x6268D0 and its independent owner). The random
//! draws are those of `sim::person` / `sim::new_business` (verified in the emulator); how the results are stored in
//! the saved object structs is described at each function (all fields decided, run 50 b3). Spec:
//! docs/systems/week_run.md.

use super::{GameList, ObjData, ObjId, Ref, TileLink, World};
use crate::new_business::{business_setup, Look, OwnerContext};
use crate::person::{civilian_init, Territory};
use formats::save::city::{Kind3, TileBody};

/// What [`World::build_lot`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LotBuild {
    /// A kind-3 business with record `t` was set up; `owner` = the new independent owner (an Actor).
    Business { owner: Option<ObjId> },
    /// `Lot_build` builds nothing (a size-1 record at the block centre). The other sizes (the size-3 free-line
    /// test, the 8 / 9 builders) and the kind-7 record are `crate::block_lots::lot_build`'s, which calls this only for
    /// a size-1 business (run 50 b2).
    Nothing,
    /// Not implemented: the reason (the RNG goes out of step with the original from here on).
    NotImplemented(&'static str),
}

fn u32_of(b: [u8; 4]) -> u32 {
    u32::from_le_bytes(b)
}

/// A freshly constructed Civilian (run 50 d6): every saved field is zero except the constructor values of the chain
/// `TileSub_ctor` 0x712580 (position `Pos_ctor` (-1, -1, 0x30, 0x30); `+0x0C`, `+0x0E`, `+0x0F`, `+0x10`, `+0x11` = 0),
/// `Actor_ctor` 0x5A1580 (`+0x24` = 0, `+0x28` bits 0-7 = 0, `+0x4C` = 0), `Person_ctor` 0x4A4270 (`+0x58` / `+0x59`
/// = 0, no route) and `Civilian_ctor` 0x5D1D20 (type `+0x0A` = 0x10, `+0x64` = 0x80018, the rest 0; run 9's ctor
/// dump on a 0xEE-filled block: no other saved field is left from the heap). The packed actor bytes have the
/// World layout's length (13 in saves, 12 in scenarios). The subclass ctor and the init fill in the rest; replaces
/// the template copies of the judge / attorney, informer and dock-group spawns.
pub fn ctor_civilian(layout: formats::save::header::Layout) -> formats::save::objects::person::Civilian {
    use formats::save::objects::person::{Actor, ActorBits, Civilian, Person};
    use formats::save::objects::{Entity, Pos};
    let (_, group_i) = crate::new_game::sex_group_index(layout);
    Civilian {
        base: Person {
            base: Actor {
                base: Entity { f_0e: 0, f_10: 0, f_0f: 0, f_0c: 0, f_11: 0, kind: 0x10, pos: Pos { x: -1, y: -1, f_4: 0x30, f_5: 0x30 } },
                tick_counter: 0,
                hostility: crate::gang_slots::GangBytes::from_u32(0),
                fear: crate::gang_slots::GangBytes::from_u32(0),
                attitude: crate::gang_slots::GangBytes::from_u32(0),
                face: 0,
                face_part: 0,
                game_id: 0,
                f_3e: formats::save::objects::Coord(0),
                f_3f: formats::save::objects::Coord(0),
                bits_24: ActorBits(vec![0; group_i + 1]),
                f_4c: 0,
                bits_24b: 0,
            },
            f_58: 0,
            anim: 0,
            route: None,
        },
        seen_by_gang: crate::gang_slots::GangBytes::from_u32(0),
        street_kind: 0,
        f_60: 0,
        bits_64: crate::tick::people::flags64_to_saved(0x80018),
    }
}

/// A civilian object from a `Civilian_init` 0x5D1FB0 record on a template civilian (the fields
/// [`World::create_civilians`] lists; the rest are the template's).
pub fn civilian_object(template: &formats::save::objects::person::Civilian, ci: &crate::person::CivilianInit) -> formats::save::objects::person::Civilian {
    let mut c = template.clone();
    let a = &mut c.base.base;
    a.base.kind = 0x10;
    a.base.f_0c = ci.sprite as u16;
    a.base.f_0e = 0;
    a.base.f_0f = 0;
    let (px, py) = ci.pos.unwrap_or((-1, -1));
    a.base.pos.x = px;
    a.base.pos.y = py;
    a.base.pos.f_4 = 0x30;
    a.base.pos.f_5 = 0x30;
    a.tick_counter = ci.actor.b44;
    a.hostility = crate::gang_slots::GangBytes::from_u32(u32_of(ci.hostility));
    a.fear = crate::gang_slots::GangBytes::from_u32(u32_of(ci.fear));
    a.attitude = crate::gang_slots::GangBytes::from_u32(u32_of(ci.attitude));
    a.face = ci.actor.face.0;
    a.face_part = ci.actor.face.1;
    a.game_id = ci.actor.id as u32;
    let (hx, hy) = ci.home.unwrap_or((-1, -1));
    a.f_3e = crate::map_size::coord_of(hx);
    a.f_3f = crate::map_size::coord_of(hy);
    c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
    c.f_60 = ci.facing;
    c.street_kind = if ci.pos.is_some() { 0x29 } else { 0x36 };
    c
}

impl World {
    /// The weekly civilian top-up for `n` new civilians (`Week_end`, inline): each is a `new Civilian` (ctor
    /// 0x5D1D20) initialised by `Civilian_init` 0x5D1FB0 and appended to game list `+0x04`. Returns the new
    /// objects; none without assets (the caller reports the step as a stub then).
    ///
    /// Stored fields: id `+0x40`, `+0x44`, hostility / fear / attitude `+0x18..+0x23`, name `+0x3C/+0x3D`, home
    /// `+0x3E/+0x3F`, position `+4` (x, y, 0x30, 0x30), sprite `+0x0C` and `+0x0E/+0x0F` = 0, facing `+0x60`,
    /// `+0x5C` = 0, `+0x6C` = 0x29 (a building tile; 0x5D1E50). The body bits (`+0x24` bits 0-14, 15-19 cleared)
    /// and sex / name group (`+0x28` bits 0 / 1-4) come from the init (run 49 b2). Constructor defaults (run 49 b5,
    /// code-read of `TileSub_ctor` 0x712580, `Actor_ctor` 0x5A1580, `Person_ctor` 0x4A4270, `Civilian_ctor`):
    /// `+0x10` = `+0x11` = `+0x4C` = `+0x58` = `+0x59` = 0, no route `+0x54`, so `Person_init` 0x4A4380 (first call of
    /// `Civilian_init`) makes a new empty route (`Order_ctor` 0x568670: the next order serial, global 0x79D59C + 1;
    /// was: the template's route, no serial). The `+0x64` bit field is the ctor's (run 50 b: bits 3, 4, 19 set, 0-23
    /// otherwise clear; bits 24-31 are left from the heap and not saved: 0 here. No code reads them (run 50 b3, code-read: every
    /// constant mask the decompile applies to a person's `+0x64` dword tests bits below 24 or clears with the top byte
    /// kept, and no byte read of `+0x67` exists); a loaded person has heap bits there too, so the World holds no field for them).
    ///
    /// Run 51 d: every other saved field is the constructed object's ([`ctor_civilian`], as the group followers,
    /// judges / attorneys and informers since run 50 d6; was a copy of the first resident, whose remaining fields,
    /// `+0x24` bytes 6 / 8.. and `bits_24b`, were the same zeros in the emulator-checked weeks). A World without
    /// residents now gets its civilians too (it got none before).
    pub fn create_civilians(&mut self, n: i32) -> Vec<ObjId> {
        let (Some(mut kit), Some(assets)) = (self.person_kit(), self.assets.clone()) else { return vec![] };
        let template = ctor_civilian(self.layout);
        let views = assets.views();
        let mut inits = Vec::new();
        for _ in 0..n.max(0) {
            inits.push(civilian_init(&mut kit.person_world(&views), 0x10, &mut self.rng));
        }
        self.store_person_kit(&kit);
        let mut out = Vec::new();
        let sg = crate::new_game::sex_group_index(self.layout);
        for ci in inits {
            let mut c = civilian_object(&template, &ci);
            c.base.base.base.f_10 = 0;
            c.base.base.base.f_11 = 0;
            c.base.base.f_4c = 0;
            c.base.f_58 = 0;
            c.base.anim = 0;
            // run 50 b: `Civilian_ctor` 0x5D1D20's `+0x64` (decompile: `& 0xFFC80018 | 0x80018`, then `& 0xFF3FFFFF`):
            // bits 3, 4 and 19 set, 0-2, 5-18 and 20-23 clear; `Person_init` / `Civilian_init` / `Civilian_set_pos`
            // do not write it. Bits 24-31 (left from the heap) are not saved (`tick::people::UNSAVED_FLAGS`): 0 here.
            // Before: the template's saved bits.
            c.bits_64 = crate::tick::people::flags64_to_saved(0x80018);
            let mut serial = self.order_serial;
            c.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut serial), steps: vec![] });
            self.order_serial = serial;
            // run 49 b2: `Civilian_init` writes the body (bits 0-14 of `+0x24` after `Body_reroll`; `Actor_init`
            // clears 15-19) and sex / name group (`+0x28` bits 0 / 1-4) here too, as in the new city
            // (`new_city::populate::place_civilians`); before, the template's bits stayed
            crate::new_city::populate::set_body_flags(&mut c.base.base, sg, ci.body, ci.actor.flags);
            let id = self.add_object(super::Class::Civilian, ObjData::Civilian(Box::new(c)), None);
            self.list_add_unique(GameList::Residents, id);
            out.push(id);
        }
        out
    }

    /// `Lot_build` 0x54FA60 for record `t` on the kind-1 lot `tile` (index in the block's `tiles`) of block `bi`
    /// at pointer index `p` (row `p / 5`, col `p % 5`), after `Block_week`'s choice. Implemented: a size-1 record
    /// other than `first[5]` off the centre — the lot becomes a kind-3 business (class 0x626520, tile `a` = −1)
    /// set up by `Business_setup(t, 2, 2)` (look, owner, start percent, efficiency; 2–29 draws), then the
    /// block-type re-roll (`reroll_small`, 1 draw when the type is not 0xF..0x12). Without assets nothing happens.
    ///
    /// Stored: the look in the tile base (`path_words` pieces, `path_bytes` offsets, `path_c` record, `path_e` /
    /// `path_10` colours — the Look reader 0x726430); kind-3 fields `+0x44` = t, `+0x48` bank, `+0x4C`
    /// efficiency, `+0x52` start percent, `+0x60`, `+0x64..+0x69` = 0; building countdown `+0x34` = 0, state bits
    /// 0–2 of `+0x38` = 0, flag word |= 0x100 (run 35 K3: all building fields are the new object's, `building_construct::fresh_building`); record `t` supply `+0x64` += 0x40; the owner (an Actor copied from
    /// the first one of list `+0x27C` as a template, fields of `Actor_init`, position = the tile) becomes the
    /// tile's controller `+0x2C` and is appended to list `+0x27C`.
    /// Constructor 0x626520 defaults `+0x50` = 8, `+0x51` = 1, `+0x5A` = 1 and `+0x4E` = record `+0x3A` (virtual
    /// `+0x138` 0x626D20 in `Business_setup`), as `building_construct` (run14 golden l2d).
    /// The old lot is deleted by its destructor (vt `+0(1)`, decompile `Lot_build.c` case 1; no
    /// `Tile_clear_building` 0x550A70): the slot's controller and owner links go (owner `+0x30` cleared, the
    /// controller becomes the new owner). The kind-7 record `first[5]` (0x55E740) and the size-3 / 8 / 9 builders
    /// are ported in `crate::block_lots::lot_build` (which never sends them here; the arms below stay as guards).
    /// The owner's position at `Actor_init` time (its attitude, outside-the-area bonus) is the Pos constructor's
    /// (−1, −1): `Business_setup` calls `Actor_ctor`, then vt `+0xC` (`Actor_init`), and only then vt `+0xAC`
    /// (`Tile_set_controller`, which moves him to the tile); `TileSub_ctor` runs `Pos_ctor` on `+4` (run 50 b3,
    /// disassembly 0x7125A2). The owner's saved fields are the constructors' and `Actor_init`'s, none from the
    /// template actor (run 50 b3, see the code).
    pub fn build_lot(&mut self, bi: usize, tile: usize, p: usize, t: u8) -> LotBuild {
        let Some(assets) = self.assets.clone() else { return LotBuild::NotImplemented("no data-file tables") };
        let e = &self.game.economy;
        let Some(rec) = e.businesses.get(usize::from(t)) else { return LotBuild::NotImplemented("record out of range") };
        let size = rec.b_3c[4];
        let first5 = e.group_first[5] as i32;
        let record_bank = rec.i_58[4] as i32;
        let protection = rec.protection;
        match size {
            1 if p == 12 => return LotBuild::Nothing,
            1 if i32::from(t) == first5 => return LotBuild::NotImplemented("kind-7 tile (record first[5], 0x55E740)"),
            1 => {}
            3 => return LotBuild::NotImplemented("size-3 builder 0x552910"),
            _ => return LotBuild::NotImplemented("size-8/9 builders (0x552170, 0x5534A0, 0x5532D0, 0x553670, 0x545A40)"),
        }
        let Some(mut kit) = self.person_kit() else { return LotBuild::NotImplemented("no data-file tables") };
        let views = assets.views();
        let looks = views.looks();
        let in_area: [bool; 4] = std::array::from_fn(|g| kit.territory.in_area(g, -1, -1));
        let mut look = Look::default();
        let setup = {
            let mut owner = OwnerContext {
                consts: kit.owner,
                faces: &mut kit.names,
                bodies: views.bodies(),
                in_area,
                next_id: &mut kit.next_id,
            };
            business_setup(t, 2, 2, false, record_bank, &looks, &mut look, &mut owner, &mut self.rng)
        };
        self.store_person_kit(&kit);
        let b = &mut self.game.city.blocks[bi];
        b.v_64 = crate::lot_build::reroll_small(b.v_64 as i32, &mut self.rng) as u32;
        let (tx, ty);
        {
            let tl = &mut b.tiles[tile];
            if !matches!(&tl.body, TileBody::Kind1 { .. }) {
                return LotBuild::NotImplemented("not a kind-1 lot");
            }
            // Run 35 K3: 0x54FA60 case 1 deletes the old tile (vt `+0(1)`) and makes a new object
            // (`TileKind3_ctor` 0x626520): the building fields are the constructor's, nothing is copied from the lot
            // (emulator, fourth played week of sds.02: lot (47, 18) of block 129 carried the shut-down flag 0x80 of
            // `+0x38 >> 3`; the original's new tile has it clear, so `Block_tiles_week` does not remove it; the port
            // kept it and removed the new business, 3 draws). Business_setup's `+0x38 |= 0x800` = `bits_38_b` 0x100.
            let building = crate::building_construct::fresh_building();
            // ctor 0x626520 defaults (+0x50 = 8, +0x51 = 1, +0x5A = 1; run14 golden l2d) and Business_setup's vt
            // +0x138 (0x626D20): +0x4E = record +0x3A
            let k3 = Kind3 {
                b_44: t,
                w_4e: protection,
                w_54: 0,
                b_50: 8,
                b_51: 1,
                w_56: 0,
                b_52: setup.start_pct,
                w_58: [0, 1, 0, 0],
                b_4c: setup.efficiency,
                v_48: setup.bank as u32,
                w_64: [0; 3],
                v_60: 0,
            };
            tl.kind = 3;
            tl.a = -1;
            tl.base.b_7 = 3;
            // `Tile_ctor` 0x61ED70: the new object has no hot-spot flag (native Scenario 4 week 17)
            tl.base.b_8 = 0;
            // ... and its look word `+0x12` is 0 (native Scenario 5 week 16: a lot's 15 stayed on the two new tiles)
            tl.base.path_12 = 0;
            if !look.pieces.is_empty() {
                tl.base.path_words = look.pieces.clone();
                tl.base.path_bytes = look.offsets.clone();
                tl.base.path_c = look.record as u16;
                tl.base.path_e = look.colour0;
                tl.base.path_10 = look.colour1;
            }
            tl.body = TileBody::Kind3 { building, k3 };
            (tx, ty) = (tl.base.b_4, tl.base.b_5);
        }
        if let Some(r) = self.game.economy.businesses.get_mut(usize::from(t)) {
            r.i_58[3] = r.i_58[3].wrapping_add(0x40);
        }
        let owner = setup.owner.and_then(|o| {
            let mut a = self.lists.actors.iter().find_map(|&x| match &self.obj(x).data {
                ObjData::Actor(a) => Some(a.clone()),
                _ => None,
            })?;
            // run 50 b3: every saved field is the new object's (the template only gives the bit-field length of
            // the layout): `TileSub_ctor` 0x712580 zeroes +0xC/+0xE/+0xF/+0x10/+0x11 and runs `Pos_ctor` on +4
            // (disassembly: `LEA ECX,[ESI+4]`, (-1, -1, 0x30, 0x30)); `Actor_ctor` 0x5A1580: kind +0xA = 0xF,
            // `+0x24` = 0, `+0x28` bits 0-7 = 0, `+0x4C` = 0; `Actor_init` sets only `+0x24` bits 0-14 and `+0x28`
            // bits 0-4; `Tile_set_controller` 0x525710 (case 0xF) sets `+0x3E/+0x3F` and `+4/+6` to the tile
            // (sub-tile bytes stay 0x30).
            a.base.f_0c = 0;
            a.base.f_0e = 0;
            a.base.f_0f = 0;
            a.base.f_10 = 0;
            a.base.f_11 = 0;
            a.base.kind = 0x0F;
            a.base.pos.x = tx as i16;
            a.base.pos.y = ty as i16;
            a.base.pos.f_4 = 0x30;
            a.base.pos.f_5 = 0x30;
            a.bits_24.0.iter_mut().for_each(|b| *b = 0);
            a.f_4c = 0;
            a.bits_24b = 0;
            a.tick_counter = o.b44;
            a.hostility = crate::gang_slots::GangBytes::from_u32(u32_of(o.hostility));
            a.fear = crate::gang_slots::GangBytes::from_u32(u32_of(o.fear));
            a.attitude = crate::gang_slots::GangBytes::from_u32(u32_of(o.attitude));
            a.face = o.face.0;
            a.face_part = o.face.1;
            a.game_id = o.id as u32;
            a.f_3e = crate::map_size::coord(tx);
            a.f_3f = crate::map_size::coord(ty);
            crate::new_business::store_actor_bits(&mut a.bits_24.0, self.layout, o.body, o.flags);
            let id = self.add_object(super::Class::Actor, ObjData::Actor(a), None);
            self.list_add_unique(GameList::Actors, id);
            Some(id)
        });
        // the old lot's destructor (vt `+0(1)`): its controller / owner links go, as `block_lots`' `delete` (run 50 b2)
        crate::tile_controller::set_controller(self, bi, tile, None);
        crate::tile_controller::set_owner(self, bi, tile, None);
        let target = owner.map_or(Ref::Null, Ref::To);
        match self.tile_links.iter_mut().find(|l| l.block == bi as u32 && usize::from(l.tile) == tile) {
            Some(l) => l.f_2c = target,
            None => self.tile_links.push(TileLink { block: bi as u32, tile: tile as u8, f_2c: target, f_30: Ref::Null }),
        }
        LotBuild::Business { owner }
    }
}

#[cfg(test)]
mod build_lot_tests {
    use super::*;
    use crate::world::GameAssets;

    /// Run 83 (native Scenario 5 week 16): a business built on a lot is a new tile object, its look word `+0x12` is 0
    /// whatever the lot had. Skipped without the install.
    #[test]
    fn a_business_on_a_lot_starts_with_look_word_zero() {
        let Some(dir) = std::env::var_os("GANGSTERS_DIR").or_else(|| std::env::var_os("OPENGOC_GAME_DIR")) else { return };
        let game = formats::GameDir::new(std::path::PathBuf::from(dir));
        let Ok(tables) = formats::tables::Tables::load(&game) else { return };
        let Ok(bytes) = std::fs::read(game.path("Saved Games/Week 11.011")) else { return };
        let Ok(save) = formats::save::parse(&bytes) else { return };
        let g = &game;
        let load = || -> Option<GameAssets> {
            let loc = formats::locations::parse_locations(&g.read("Graphics/Map Graphics/locations.dat").ok()?).ok()?;
            let heads = formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").ok()?).ok()?;
            let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").ok()?).ok()?;
            let names = formats::names::parse(&formats::pack::unpack(&g.read("Data/Names/Names.dat").ok()?).ok()?).ok()?;
            Some(GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people))
        };
        let Some(assets) = load() else { return };
        let mut w = World::from_save(save, tables).after_game_load().with_assets(assets);
        let first5 = w.game.economy.group_first[5] as usize;
        let Some(t) = (0..w.game.economy.businesses.len()).find(|&t| w.game.economy.businesses[t].b_3c[4] == 1 && t != first5) else { return };
        let found = (0..w.game.city.blocks.len()).find_map(|bi| {
            (0..25).find(|&k| k != 12 && matches!(w.game.city.blocks[bi].tiles[k].body, TileBody::Kind1 { .. })).map(|k| (bi, k))
        });
        let Some((bi, k)) = found else { return };
        w.game.city.blocks[bi].tiles[k].base.path_12 = 15;
        let built = w.build_lot(bi, k, k, t as u8);
        assert!(matches!(built, LotBuild::Business { .. }), "built: {:?}", match &built { LotBuild::NotImplemented(s) => s.to_string(), LotBuild::Nothing => "nothing".into(), _ => "?".into() });
        {
            assert_eq!(w.game.city.blocks[bi].tiles[k].base.path_12, 0);
        }
    }
}
