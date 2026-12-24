// SPDX-License-Identifier: GPL-3.0-or-later
//! `Building_construct` 0x556110 (helper run13 "build"): the build order (order 9 phase 8, `Order_build_finish`
//! 0x4CD2E0) turns a plain kind-1 building tile into a business. ECX = the block (25 tile pointers, slot
//! `(x % 5) * 5 + y % 5`); arguments: the position, the new kind (route `+0x48`) and the type (route `+0x49`).
//! Returns the new tile, or 0 when the tile is not of kind 1 (vt `+0x20`) or the kind is not 2 / 3 / 6 / 7.
//!
//! Ported: kind 2 (illegal business), kind 3 of a size-1 type (record `+0x40` = 1), kind 6 (3 x 3 industrial) and
//! kind 7 (charity); emulator goldens in `tests/run13_build.rs` / `tests/run14_build.rs` (helper run14 "build").
//! Kind 3 of size 3 / 8 (run15) and of a type >= `group_first[1]` (0x552170 / 0x551600, run16) are ported too.
//! Still [`Built::NotPorted`]: a size-3 record without a 0x552910 part table and a size-8 / 9 record other than
//! 0x1F / 0x43 / 0x44 (`Block_build_businesses` 0x54D850) â€” neither exists below group_first[1] = 117 in the
//! shipped economics (run16 probe: size 3 = 4 5 F 13 1A 30 47 49 4F 5F 60 66 67 6E, size 8 = 1F 43 44).
//!
//! Kind 2 (decompile 0x556110 case 2, ctor `TileKind2_ctor` 0x4093A9, vt `+0xF4` = 0x6EC500):
//! 1. old tile vt `+0xAC(0)`: controller none.
//! 2. ctor: `+0x44` = 0, `+0x46` = 100, `+0x48` = 1, `+0x4C` = 0, `+0x50` = 0, `+0x54` = 0xF, `+0x56` Pos,
//!    `+0x5C` = `rand() % 41 + 80` (**1 game draw**), `+0x5D` = 8, `+0x5E`.. `+0x74` = 0.
//! 3. vt `+0xF4(type)`: `+0x54` = type, illegal record `+0x6C` (game `+0xA98 + 0x84 type`) += 0x40,
//!    `Look_generate`(cat 0xD, 0, 2, 2) on the tile look (**3 draws**, overwritten by the copy in 4.), `+0x40`
//!    |= 0x100 (overwritten too), `+0x68..+0x74` = 0.
//! 4. `TileBuilding_copy` 0x527A40 from the old tile (base incl. look, `+0x28`, controller, `+0x30`, `+0x34/+0x35`,
//!    `+0x38` bits 0..13, `+0x3C`, `+0x40` bits 0 / 8..23); old tile deleted; kind 2.
//! 5. vt `+0xC4`: `+0x35` = illegal record `+0x46` (game `+0xA72 + 0x84 type`); `+0x70` = 0.
//! 6. `+0x40` bit 0 clear: look `+0x12` = 1 (state vt `+0xC8` != 3) or one bit per look piece (0x7265D0);
//!    `+0x40` bits 0 and 1 set; vt `+0xCC(4)`: `+0x38` bits 0..2 = 4.

use crate::new_business::{business_setup, Look, OwnerContext};
use crate::person::Territory;
use crate::world::{Class, GameList, ObjData, World};
use formats::save::city::{Kind2, Kind3, TileBody};
use formats::save::report::Rec6;

// Kind 3, size 1 (decompile 0x556110 case 3 / 1, ctor `TileKind3_ctor` 0x626520, run14 "build"):
// 1. old tile vt `+0xAC(0)`: controller none.
// 2. ctor: `+0x44` = 0x80, `+0x48` = 0, `+0x4C` = 100, `+0x4E` = 0, `+0x50` = 8, `+0x51` = 1, `+0x52` = 0,
//    `+0x54`..`+0x58` = 0, `+0x5A` = 1, `+0x5C`, `+0x5E`, `+0x60`, `+0x64..+0x68` = 0; tile `+4` / `+5` = old.
// 3. `Business_setup` 0x6268D0 (type, 2, 2) on the new tile (no controller yet): record `+0x64` += 0x40, `+0x4E` =
//    record `+0x3A` (vt `+0x138`), look (3, type, 2, 2) + a new owner Actor (18 draws, appended to game `+0x27C`;
//    the copy below drops it from the tile again) + `+0x52` start % + `+0x4C` efficiency, `+0x48` = the bank.
// 4. 0x628200: `TileBuilding_copy` 0x527A40 from the old tile (look included), kind 3; then 0x726610(3, type) on
//    the look: record = category start[3] + type, first piece = that record's ground piece.
// 5. old tile deleted; vt `+0xC4`: `+0x35` = record `+0x38` (time); 0x628D60(0): `+0x60` = 0.
// 6. as kind 2: `+0x40` bit 0 clear -> look `+0x12`, `+0x40` bits 0 / 1, `+0x38` state 4.

/// `+0x40` bit 0 / bit 1 in the save byte `bits_40_lo` (as `legal_week`).
const BIT0: u8 = 1 << 7;
const BIT1: u8 = 1 << 6;

/// Result of [`construct`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Built {
    /// The new tile (block, file-order index `(y % 5) * 5 + x % 5`).
    Tile(usize, usize),
    /// 0x556110 returns 0 (not a kind-1 tile, or a kind other than 2 / 3 / 6 / 7).
    Failed,
    /// Kinds 3 / 6 / 7: not ported (nothing changed).
    NotPorted,
}

/// GX5 (docs/BUGS.md) for the big-building branch of [`construct`], default off; set once at start-up.
static FIX_INNER_POS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX5 fix used by [`construct`].
pub fn set_fix_inner_pos(on: bool) {
    FIX_INNER_POS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Map position bytes (`+4`, `+5`) of the inner tile (x, y) (1..=3) of block `bi` (`bw` blocks per row) for a click
/// at in-block index `k`: the original gives every tile (x0 + k % 5, x0 + k / 5) with x0 the block's first map
/// column; with `fix` the tile's own position.
pub fn inner_tile_pos(fix: bool, bi: usize, bw: usize, k: usize, x: usize, y: usize) -> (u16, u16) {
    let x0 = (bi % bw) * 5;
    if fix {
        ((x0 + x) as u16, ((bi / bw) * 5 + y) as u16)
    } else {
        ((x0 + k % 5) as u16, (x0 + k / 5) as u16)
    }
}

/// 0x556110 at (x, y) with `kind` (route `+0x48`) and `ty` (route `+0x49`).
pub fn construct(w: &mut World, x: i32, y: i32, kind: u8, ty: u8) -> Built {
    let bw = w.game.city.blocks_w as i32;
    if x < 0 || y < 0 || bw <= 0 {
        return Built::Failed;
    }
    let (bi, k) = (((y / 5) * bw + x / 5) as usize, ((y % 5) * 5 + x % 5) as usize);
    let Some(t) = w.game.city.blocks.get(bi).map(|b| &b.tiles[k]) else { return Built::Failed };
    if t.kind != 1 {
        return Built::Failed;
    }
    match kind {
        2 => {}
        3 => return legal(w, bi, k, ty),
        7 => return charity(w, bi, k, ty),
        6 => return industrial(w, bi, ty),
        _ => return Built::Failed,
    }
    let TileBody::Kind1 { building: old } = t.body else { return Built::Failed };
    let rec = usize::from(ty);
    let b35 = w.game.economy.illegal.get(rec).map_or(0, |r| r.b_41[5]);
    // 1. old controller none
    crate::tile_controller::set_controller(w, bi, k, None);
    // 2. ctor draw
    let b_5c = (w.rng.next() % 0x29) as u8 + 0x50;
    // 3. vt +0xF4
    if let Some(r) = w.game.economy.illegal.get_mut(rec) {
        r.u_6c = r.u_6c.wrapping_add(0x40);
    }
    if let Some(a) = w.assets.clone() {
        let views = a.views();
        let looks = views.looks();
        let mut look = crate::new_business::Look::default();
        crate::new_business::look_generate(&looks, &mut look, 0xD, 0, 2, 2, &mut w.rng);
    }
    // 4. + 5.
    let mut b = old;
    // +0x38 bit 14: `TileBuilding_copy` 0x527A40 takes only bits 0..13 (masks 7 / 0x3FF8), so the new tile keeps the
    // value of `TileBuilding_ctor` 0x523FD0 (low half of +0x38 ends as 0x800: bit 14 clear; no kind ctor sets it)
    b.bits_38_c = 0;
    b.b_35 = b35;
    let mut k2 = Kind2 {
        b_54: ty,
        b_44: 0,
        w_46: 100,
        v_48: 1,
        v_4c: 0,
        v_50: 0,
        rec_56: Rec6 { a: 0, b: 0, c: 0, d: 0 },
        b_5c,
        b_5d: 8,
        w_5e: 0,
        b_60: 0,
        w_62: [0; 7],
        v_70: 0,
    };
    k2.v_70 = 0;
    let tile = &mut w.game.city.blocks[bi].tiles[k];
    // 6.
    if b.bits_40_lo & BIT0 == 0 {
        let n = tile.base.path_words.len() as u32;
        tile.base.path_12 = if b.bits_38_a != 3 { 1 } else { ((1u32 << n.min(8)) - 1) as u8 };
        b.bits_40_lo |= BIT0 | BIT1;
        b.bits_38_a = 4;
    }
    tile.kind = 2;
    // TileBuilding_copy -> Tile_copy_base (0x61FF10) copies the old hot-spot byte +8 too.
    tile.base.b_7 = 2;
    tile.body = TileBody::Kind2 { building: b, k2 };
    Built::Tile(bi, k)
}

/// Kind 3 of a size-1 legal type `ty` on the kind-1 tile (`bi`, `k`); see the steps above.
fn legal(w: &mut World, bi: usize, k: usize, ty: u8) -> Built {
    let e = &w.game.economy;
    let t = usize::from(ty);
    let Some(rec) = e.businesses.get(t) else { return Built::NotPorted };
    if t as u32 >= e.group_first[1] {
        return legal_big(w, bi, k, ty);
    }
    if rec.b_3c[4] != 1 {
        return legal_multi(w, bi, k, ty, rec.b_3c[4]);
    }
    let (time, protection, record_bank) = (rec.time, rec.protection, rec.i_58[4] as i32);
    let Some(assets) = w.assets.clone() else { return Built::NotPorted };
    let TileBody::Kind1 { building: old } = w.game.city.blocks[bi].tiles[k].body else { return Built::Failed };
    let Some(mut kit) = w.person_kit() else { return Built::NotPorted };
    // 1.
    crate::tile_controller::set_controller(w, bi, k, None);
    // 3. Business_setup
    if let Some(r) = w.game.economy.businesses.get_mut(t) {
        r.i_58[3] = r.i_58[3].wrapping_add(0x40);
    }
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
        business_setup(ty, 2, 2, false, record_bank, &looks, &mut look, &mut owner, &mut w.rng)
    };
    w.store_person_kit(&kit);
    if let Some(o) = &setup.owner {
        let _ = add_owner(w, bi, k, o);
    }
    // 4. copy + 0x726610(3, ty)
    let mut b = old;
    b.bits_38_c = 0; // as kind 2 (`TileKind3_copy_from` 0x628200 = 0x527A40 + vt +0x24(3))
    b.b_35 = time;
    let tile = &mut w.game.city.blocks[bi].tiles[k];
    look_set(&looks, &mut tile.base, 3, t);
    let k3 = Kind3 {
        b_44: ty,
        v_48: setup.bank as u32,
        b_4c: setup.efficiency,
        w_4e: protection,
        b_50: 8,
        b_51: 1,
        b_52: setup.start_pct,
        w_54: 0,
        w_56: 0,
        w_58: [0, 1, 0, 0],
        v_60: 0,
        w_64: [0; 3],
    };
    // 6.
    if b.bits_40_lo & BIT0 == 0 {
        let n = tile.base.path_words.len() as u32;
        tile.base.path_12 = if b.bits_38_a != 3 { 1 } else { ((1u32 << n.min(8)) - 1) as u8 };
        b.bits_40_lo |= BIT0 | BIT1;
        b.bits_38_a = 4;
    }
    tile.kind = 3;
    // The constructor's zero +8 is replaced by TileBuilding_copy's base copy of the old tile.
    tile.a = -1;
    tile.base.b_7 = 3;
    tile.body = TileBody::Kind3 { building: b, k3 };
    block_type_tail(w, bi, ty);
    Built::Tile(bi, k)
}

/// The owner Actor of a new business (0x5A1580 + `Actor_init` 0x5A2CD0, appended unique to game `+0x27C`), as
/// `World::build_lot`; it is the new tile's controller only until `TileBuilding_copy` overwrites `+0x2C`.
/// `Tile_set_controller` 0x525710 with an Actor (`tile_controller::set_controller_on`, Actor arm) gives him the tile
/// position (x / y and `+0x3E` / `+0x3F`, done here) and clears the tile's owner / `+0x28` low bits / `+0x3C` / `+0x34`;
/// those tile fields are the ones `TileBuilding_copy` then overwrites, so only the Actor's are kept (run 49 d2). The
/// callers without a copy call `set_controller` themselves.
fn add_owner(w: &mut World, bi: usize, k: usize, o: &crate::new_business::ActorInit) -> Option<crate::world::ObjId> {
    let (tx, ty) = (w.game.city.blocks[bi].tiles[k].base.b_4, w.game.city.blocks[bi].tiles[k].base.b_5);
    let proto = w.lists.actors.iter().find_map(|&x| match &w.obj(x).data {
        ObjData::Actor(a) => Some(a.clone()),
        _ => None,
    });
    let mut a = proto?;
    crate::new_business::construct_actor(&mut a);
    a.base.pos.x = tx as i16;
    a.base.pos.y = ty as i16;
    a.tick_counter = o.b44;
    a.hostility = crate::gang_slots::GangBytes::from_le_bytes(o.hostility);
    a.fear = crate::gang_slots::GangBytes::from_le_bytes(o.fear);
    a.attitude = crate::gang_slots::GangBytes::from_le_bytes(o.attitude);
    a.face = o.face.0;
    a.face_part = o.face.1;
    a.game_id = o.id as u32;
    a.f_3e = crate::map_size::coord(tx);
    a.f_3f = crate::map_size::coord(ty);
    crate::new_business::store_actor_bits(&mut a.bits_24.0, w.layout, o.body, o.flags);
    let id = w.add_object(Class::Actor, ObjData::Actor(a), None);
    w.list_add_unique(GameList::Actors, id);
    Some(id)
}

/// 0x726610(cat, t) on a tile look: record = category start[cat] + t (when it is a record), first piece = that
/// record's ground piece (`u16 +8`).
fn look_set(looks: &crate::new_business::LookTables, base: &mut formats::save::city::TileBase, cat: usize, t: usize) {
    let Some(&start) = looks.category_start.get(cat) else { return };
    let r = start as usize + t;
    if let Some(lr) = looks.records.get(r) {
        base.path_c = r as u16;
        if let Some(p0) = base.path_words.first_mut() {
            *p0 = lr.base;
        }
    }
}

// Kind 7 (charity, decompile 0x556110 case 7, ctor `TileKind7_ctor` 0x55E740: `+0x44` = 1, `+0x48` = `+0x4C` = 0):
// 1. block `+0x64` outside 15..18: `rand() & 3` + 15 (**1 draw**).
// 2. old tile vt `+0xAC(0)`; `TileKind7_setup` 0x55E8B0(t) on the new tile: `+0x44` = t, `Look_generate`(7, t, 2,
//    2), `+0x48` = 999, t = 0 (soup kitchen): a new owner Actor (18 draws, game `+0x27C`); `+0x4C` = 0; 0x5294A0
//    (land band, not saved).
// 3. `TileBuilding_copy` from the old tile; vt `+0x1C` + 0x726610(7, t); old deleted; kind 7; vt `+0xC4`: `+0x35` =
//    record (group_first[5] + t) `+0x38`; 0x55F650(0): `+0x4C` = 0; the `+0x40` bit 0 part as kind 2.
fn charity(w: &mut World, bi: usize, k: usize, ty: u8) -> Built {
    let t = usize::from(ty);
    let e = &w.game.economy;
    let Some(rec) = e.businesses.get(e.group_first[5] as usize + t) else { return Built::NotPorted };
    let time = rec.time;
    let Some(assets) = w.assets.clone() else { return Built::NotPorted };
    let TileBody::Kind1 { building: old } = w.game.city.blocks[bi].tiles[k].body else { return Built::Failed };
    let Some(mut kit) = w.person_kit() else { return Built::NotPorted };
    let blk = &mut w.game.city.blocks[bi];
    if !(15..=18).contains(&(blk.v_64 as i32)) {
        blk.v_64 = ((w.rng.next() & 3) + 15) as u32;
    }
    crate::tile_controller::set_controller(w, bi, k, None);
    let views = assets.views();
    let looks = views.looks();
    let mut look = Look::default();
    crate::new_business::look_generate(&looks, &mut look, 7, ty.into(), 2, 2, &mut w.rng);
    if ty == 0 {
        let in_area: [bool; 4] = std::array::from_fn(|g| kit.territory.in_area(g, -1, -1));
        let bodies = views.bodies();
        let o = crate::new_business::actor_init(&kit.owner, &mut kit.names, &bodies, in_area, &mut kit.next_id, &mut w.rng);
        w.store_person_kit(&kit);
        let _ = add_owner(w, bi, k, &o);
    }
    let mut b = old;
    b.bits_38_c = 0; // as kind 2 (0x527A40 in 0x556110 case 7)
    // 0x55E8B0's land band (the copy 0x527A40 after it keeps `+0x40` bits 2..5)
    crate::legal_business::set_band(&mut b, crate::legal_week::bytes_land(w, bi, k));
    b.b_35 = time;
    let tile = &mut w.game.city.blocks[bi].tiles[k];
    look_set(&looks, &mut tile.base, 7, t);
    if b.bits_40_lo & BIT0 == 0 {
        let n = tile.base.path_words.len() as u32;
        tile.base.path_12 = if b.bits_38_a != 3 { 1 } else { ((1u32 << n.min(8)) - 1) as u8 };
        b.bits_40_lo |= BIT0 | BIT1;
        b.bits_38_a = 4;
    }
    tile.kind = 7;
    // TileBuilding_copy keeps the old hot-spot byte, unlike a fresh lot-built tile.
    tile.base.b_7 = 7;
    tile.body = TileBody::Kind7 { building: b, v_44: [u32::from(ty), 999, 0] };
    Built::Tile(bi, k)
}

// Kind 6 (3 x 3 industrial building, decompile 0x556110 case 6; the type argument is not used, the record is
// group_first[3]): block `+0x64` = 10; for each inner slot (6, 7, 8, 11, 12, 13, 16, 17, 18 = (x % 5) * 5 + y % 5,
// whatever its kind): old vt `+0xAC(0)`, `TileKind6_ctor` 0x52C210, `TileBuilding_copy` from the old tile, vt `+4`
// 0x52C820 (`Look_generate`(6, 0, 2, 2) on the copied look, `+0x6C` = 0, record supply `+0x64` += 0x40, land band),
// supply -= 0x40, kind 6, vt `+0xC4`: `+0x35` = record `+0x38`, 0x52D710(0), the `+0x40` bit 0 part, old deleted.
// Then supply += 0x40 and the same on the anchor (`Kind6_anchor` 0x5C4950 of slot 6), which is returned.
fn industrial(w: &mut World, bi: usize, _ty: u8) -> Built {
    let e = &w.game.economy;
    let rec = e.group_first[3] as usize;
    let Some(time) = e.businesses.get(rec).map(|r| r.time) else { return Built::NotPorted };
    let Some(assets) = w.assets.clone() else { return Built::NotPorted };
    const SLOTS: [usize; 9] = [6, 7, 8, 11, 12, 13, 16, 17, 18];
    // An inner tile that is not a building (kinds 1..10) is copied as one by the original. Decided run 51 d: not
    // modelled. Such a tile is a plain kind-12 / 13 tile (0x28-byte class 0x61ED70), and `TileBuilding_copy`
    // 0x527A40 reads its `+0x28..+0x43` past the object's end, i.e. whatever heap block follows it. Only the player
    // can order this: the gang AI's set-up orders are modes 2 / 3 (convert to illegal, small legal; handlers 2 / 6,
    // `gang_ai_handlers6`), never kind 6; the organiser's size-9 grid (`Lots::build`: centre + four corners our
    // lots, each corner in a lot row or column) held in only 2 blocks of 487 saves, both with building edge
    // midpoints (run 49 d5 probe). Reported as `NotPorted`.
    if SLOTS.iter().any(|&s| building_of(&w.game.city.blocks[bi].tiles[(s % 5) * 5 + s / 5].body).is_none()) {
        return Built::NotPorted;
    }
    w.game.city.blocks[bi].v_64 = 10;
    let views = assets.views();
    let looks = views.looks();
    for s in SLOTS {
        let k = (s % 5) * 5 + s / 5;
        delete_old(w, bi, k); // vt +0xAC(0); the old tile is deleted after the copy
        let mut b = building_of(&w.game.city.blocks[bi].tiles[k].body).unwrap();
        let mut look = Look::default();
        crate::new_business::look_generate(&looks, &mut look, 6, 0, 2, 2, &mut w.rng);
        b.bits_38_c = 0; // as kind 2 (0x527A40 in 0x556110 case 6)
        // 0x52C820's land band (0x5294A0; the copy 0x527A40 does not take `+0x40` bits 2..5 from the old tile)
        crate::legal_business::set_band(&mut b, crate::legal_week::bytes_land(w, bi, k));
        b.b_35 = time;
        let tile = &mut w.game.city.blocks[bi].tiles[k];
        if !look.pieces.is_empty() {
            tile.base.path_words = look.pieces.clone();
            tile.base.path_bytes = look.offsets.clone();
            tile.base.path_c = look.record as u16;
            tile.base.path_e = look.colour0;
            tile.base.path_10 = look.colour1;
        }
        if b.bits_40_lo & BIT0 == 0 {
            let n = tile.base.path_words.len() as u32;
            tile.base.path_12 = if b.bits_38_a != 3 { 1 } else { ((1u32 << n.min(8)) - 1) as u8 };
            b.bits_40_lo |= BIT0 | BIT1;
            b.bits_38_a = 4;
        }
        tile.kind = 6;
        // Each replacement uses TileBuilding_copy, including the old hot-spot byte.
        tile.a = -1;
        tile.b = -1;
        tile.base.b_7 = 6;
        tile.body = TileBody::Kind6 { building: b, w_64: [0; 3], v_6c: 0, items: Vec::new() };
    }
    if let Some(r) = w.game.economy.businesses.get_mut(rec) {
        r.i_58[3] = r.i_58[3].wrapping_add(0x40);
    }
    let bw = w.game.city.blocks_w as i32;
    let (bx, by) = ((bi as i32 % bw) * 5, (bi as i32 / bw) * 5);
    // the door test needs the door bytes of the look records (`Map::from_world` has none: run14 always fell back)
    let mut map = crate::map::Map::from_world(w);
    map.doors.clone_from(&assets.doors);
    let (mut ax, mut ay) = crate::path::kind67_anchor(&map, bx + 1, by + 1, 6, 0);
    if !(bx..bx + 5).contains(&ax) || !(by..by + 5).contains(&ay) {
        // No door found (0x5C4950 then returns (bx + 5, by + 5), outside the block); slot 6 taken. Not reached
        // (run 49 d5): all 6 366 kind-6 blocks of 487 saves have a door tile (`kind67_anchor` inside the block).
        (ax, ay) = (bx + 1, by + 1);
    }
    let (abi, ak) = (((ay / 5) * bw + ax / 5) as usize, ((ay % 5) * 5 + ax % 5) as usize);
    Built::Tile(abi, ak)
}

fn building_of(body: &TileBody) -> Option<formats::save::city::Building> {
    match body {
        TileBody::Kind1 { building }
        | TileBody::Kind2 { building, .. }
        | TileBody::Kind3 { building, .. }
        | TileBody::Kind4 { building, .. }
        | TileBody::Kind5 { building, .. }
        | TileBody::Kind6 { building, .. }
        | TileBody::Kind7 { building, .. }
        | TileBody::Kind8 { building, .. }
        | TileBody::Kind9 { building, .. }
        | TileBody::Kind10 { building } => Some(*building),
        _ => None,
    }
}

// Kind 3 of size 3 / 8 (decompile 0x556110 case 3, record `+0x40` 3 / 8 / 9; helper run15 "build"). Slots below are
// (x % 5, y % 5) in the block. The old tiles of the new building are deleted (vt `+0xAC(0)`, then the destructor),
// without `TileBuilding_copy`: the new tiles start from the constructor values.
// * Size 3, by the clicked tile's column / row (first match): x 1 -> column 1 rows 1..3 and `Block_build_shop3`
//   0x552910(6, 1, t); x 3 -> column 3, (2, 1); y 1 -> row 1, (0, 1); y 3 -> row 3, (4, 1). The centre: nothing.
// * Size 8 / 9: block `+0x64` = 0x3A, the 8 inner tiles around the centre deleted, then by type: 0x1F
//   `Block_build_landmark` 0x5534A0, 0x43 0x5532D0, 0x44 0x553670, else `Block_build_businesses` 0x54D850 (not
//   ported: no other size-8 / 9 record below group_first[1] in the shipped economics). A size-8 record built from
//   the centre continues from (2, 3).
// Then the inner tiles get their map position (`+4` / `+5`); the anchor (the clicked tile's vt `+0x11C`, or the
// tile itself): its owner Actor (vt `+0xA8`, unless its `+0xA` is 0x1E) moved to the anchor's position; vt
// `+0xC4(time)`, 0x628D60(0) (`+0x60`), the first-time bits; then the same on every other kind-3 tile of the
// building (whose anchor it is). Last the block type: 0x1F -> 0x31, 0x43 -> 0x32, 0x44 -> 0x37, else outside
// 15..18 -> `rand() & 3` + 15 (also for size 1). Returns the tile at the clicked (or moved) slot.

/// Tile index (file order) of the in-block slot (x, y).
fn at(x: usize, y: usize) -> usize {
    y * 5 + x
}

/// The ring position `p & 7` of `Block_build_shop3` 0x552910 as (x, y): (1,1) (2,1) (3,1) (3,2) (3,3) (2,3) (1,3)
/// (1,2).
fn ring(p: u8) -> (usize, usize) {
    [(1, 1), (2, 1), (3, 1), (3, 2), (3, 3), (2, 3), (1, 3), (1, 2)][usize::from(p & 7)]
}

/// The part looks (category 0xB) of `Block_build_shop3` 0x552910 per record: (a, b); `None` = no table (the
/// original then builds nothing and 0x556110 writes through NULL tile pointers).
fn shop3_parts(rec: u8) -> Option<(i32, i32)> {
    Some(match rec {
        4 => (0x11, 0),
        5 => (0x12, 0),
        0xF => (0x1A, 0x1B),
        0x13 => (0x13, 0),
        0x1A => (0x14, 0),
        0x30 => (4, 0),
        0x47 => (0x1E, 0),
        0x49 => (0x15, 0),
        0x4F => (6, 0),
        0x5F => (0x1C, 0x1D),
        0x60 => (7, 0),
        0x66 => (0, 0),
        0x67 => (5, 0),
        0x6E => (9, 0),
        _ => return None,
    })
}

/// `Look_generate` 0x726C40 with a template look `copy` (taken when it has at least `floors + 2` pieces, else as
/// [`crate::new_business::look_generate`]): the mode draw (mode 2), the colours, the sequence pick; then mode 0 or
/// a sequence without extra pieces: base, the template's pieces 1..=floors, the template's last piece; mode 1 with
/// extra pieces: one more piece before the top, the template's when it has the same count (`floors + 3`), else
/// drawn from the extra list; the top is the template's last.
pub fn look_from(
    t: &crate::new_business::LookTables,
    look: &mut Look,
    cat: u32,
    idx: i32,
    floors: u8,
    mode: u8,
    copy: &Look,
    rng: &mut crate::rng::GameRng,
) -> bool {
    let f = usize::from(floors);
    if copy.pieces.len() < f + 2 {
        return crate::new_business::look_generate(t, look, cat, idx, floors, mode, rng);
    }
    let mode = if mode == 2 { (rng.next() & 1) as u8 } else { mode };
    let r = t.category_start.get(cat as usize).map_or(0, |&v| v as i32).wrapping_add(idx);
    if r < 0 || r >= t.records.len() as i32 {
        return false;
    }
    look.record = r as i16;
    look.colour0 = t.colours0[1 + rng.below(t.colours0.len() as i32 - 1) as usize];
    look.colour1 = t.colours1[1 + rng.below(t.colours1.len() as i32 - 1) as usize];
    let rec = &t.records[r as usize];
    if rec.seqs.is_empty() {
        look.pieces = vec![rec.base];
        look.offsets = vec![0];
        return true;
    }
    let s = &t.sequences[rec.seqs[rng.below(rec.seqs.len() as i32) as usize] as usize];
    let last = *copy.pieces.last().unwrap();
    let mut pieces = vec![rec.base];
    pieces.extend_from_slice(&copy.pieces[1..=f]);
    let mut offsets: Vec<u8> = (0..=f).map(|i| (2 * i) as u8).collect();
    if mode != 0 && !s.extra.is_empty() {
        let n = f + 3;
        let extra = if copy.pieces.len() == n { copy.pieces[n - 2] } else { s.extra[rng.below(s.extra.len() as i32) as usize] };
        pieces.push(extra);
        offsets.push((2 * n - 4) as u8);
        pieces.push(last);
        offsets.push((2 * n - 3) as u8);
    } else {
        pieces.push(last);
        offsets.push((2 * (f + 2) - 2) as u8);
    }
    look.pieces = pieces;
    look.offsets = offsets;
    true
}

/// The building fields of a new tile from `TileKind3_ctor` 0x626520 (TileBuilding ctor 0x523FD0, whose last store
/// leaves the low half of `+0x38` at 0x800: `bits_38_b` 0x100). The linked parts get the same: `TileLinkedPart_ctor`
/// 0x6B74D0 is 0x626520 plus the vtable 0x781260 and the anchor `+0x6C` (run 49 d, decompile).
pub(crate) fn fresh_building() -> formats::save::city::Building {
    formats::save::city::Building {
        bits_28: 0,
        b_34: 0,
        b_35: 0,
        bits_40_hi: 0,
        bits_38_a: 0,
        bits_38_b: 0x100,
        bits_38_c: 0,
        b_3c: 0,
        bits_40_lo: 0,
    }
}

/// `TileKind3_ctor` 0x626520's own fields: `+0x44` 0x80, `+0x4C` 100, `+0x50` 8, `+0x51` 1, `+0x5A` 1, the rest 0.
fn fresh_k3() -> Kind3 {
    Kind3 {
        b_44: 0x80,
        v_48: 0,
        b_4c: 100,
        w_4e: 0,
        b_50: 8,
        b_51: 1,
        b_52: 0,
        w_54: 0,
        w_56: 0,
        w_58: [0, 1, 0, 0],
        v_60: 0,
        w_64: [0; 3],
    }
}

/// The deleted old tile (vt `+0xAC(0)`, destructor): controller none (its owner Actor retired) and the tile out
/// of the gangs' business lists. The destructor chain unlinks from no gang list (run 49 d4: `TileKind3_dtor` 0x629790
/// -> 0x5240F0 -> `Tile_dtor` 0x61EDF0, which only moves the tile's object list `+0x24` (all but type 0x1E) to a
/// global list): the list removal is `Tile_set_controller(0)`'s ([`crate::tile_controller::set_controller`]); the
/// `retain` below is a guard (a position the original would leave behind would name a freed tile).
fn delete_old(w: &mut World, bi: usize, k: usize) {
    crate::tile_controller::set_controller(w, bi, k, None);
    // the lists hold tiles (map positions here, crate::tile_controller::list_pos)
    let pos = crate::tile_controller::list_pos(w, bi, k);
    for tiles in w.all_gang_tile_lists_mut() {
        tiles.tiles_1dc.retain(|&p| p != pos);
    }
}

/// A new kind-3 tile in slot `k` of block `bi` with `look`: an anchor (`anchor` None: tile a / b = -1) or a
/// linked part 0x6B74D0 (a / b = the anchor slot), position = the slot's map position.
fn put_tile(w: &mut World, bi: usize, k: usize, look: &Look, anchor: Option<(usize, usize)>, k3: Kind3) {
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = ((bi % bw) * 5 + k % 5, (bi / bw) * 5 + k / 5);
    let t = &mut w.game.city.blocks[bi].tiles[k];
    t.kind = 3;
    (t.a, t.b) = match anchor {
        Some((ax, ay)) => (ax as i32, ay as i32),
        None => (-1, -1),
    };
    t.base.b_7 = 3;
    t.base.b_4 = x as u16;
    t.base.b_5 = y as u16;
    t.base.b_8 = 0; // `Tile_ctor`: no hot-spot flag
    t.base.sub_count = 0; // fresh tile: `Tile_ctor` 0x61ED70 zeroes the sub list `+0x20` (Tile_read vt +0x30) / `+0x24`
    t.base.b_8 = 0; // ... and the hot-spot flag `+8` (the native week after a lot was built on: 3 -> 0)
    t.base.subs.clear();
    t.base.path_words = look.pieces.clone();
    t.base.path_bytes = look.offsets.clone();
    t.base.path_c = look.record as u16;
    t.base.path_e = look.colour0;
    t.base.path_10 = look.colour1;
    t.base.path_12 = 0;
    t.body = TileBody::Kind3 { building: fresh_building(), k3 };
}

/// `Business_setup`(t, floors, mode) on a new anchor tile at `slot`: record supply += 0x40, look, owner Actor, start
/// percent, efficiency, `+0x4E` = record `+0x3A`. Returns the look (the parts' template).
fn setup_anchor(
    w: &mut World,
    kit: &mut crate::world::PersonKit,
    views: &crate::world::AssetViews,
    bi: usize,
    slot: (usize, usize),
    ty: u8,
    floors: u8,
    mode: u8,
) -> Look {
    let t = usize::from(ty);
    let (record_bank, protection) = w.game.economy.businesses.get(t).map_or((0, 0), |r| (r.i_58[4] as i32, r.protection));
    if let Some(r) = w.game.economy.businesses.get_mut(t) {
        r.i_58[3] = r.i_58[3].wrapping_add(0x40);
    }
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
        business_setup(ty, floors, mode, false, record_bank, &looks, &mut look, &mut owner, &mut w.rng)
    };
    let k3 = Kind3 { b_44: ty, v_48: setup.bank as u32, b_4c: setup.efficiency, w_4e: protection, b_52: setup.start_pct, ..fresh_k3() };
    let k = at(slot.0, slot.1);
    put_tile(w, bi, k, &look, None, k3);
    // Business_setup's vt +0xAC: the owner is the new tile's controller (no TileBuilding_copy overwrites it here, so
    // the build's Tile_set_controller(hood) retires him: emulator owner list +0x288 one less than size 1)
    if let Some(id) = setup.owner.as_ref().and_then(|o| add_owner(w, bi, k, o)) {
        crate::tile_controller::set_controller(w, bi, k, Some(id));
    }
    look
}

/// Kind 3 of a size-3 / 8 legal type on the kind-1 tile (`bi`, `k`); see the steps above.
fn legal_multi(w: &mut World, bi: usize, k: usize, ty: u8, size: u8) -> Built {
    let t = usize::from(ty);
    let Some(rec) = w.game.economy.businesses.get(t) else { return Built::NotPorted };
    let time = rec.time;
    let (cx, cy) = (k % 5, k / 5);
    enum Plan {
        Shop3 { p: u8, parts: (i32, i32) },
        Big { part: i32 },
    }
    let (old, plan): (Vec<(usize, usize)>, Plan) = match size {
        3 => {
            let Some(parts) = shop3_parts(ty) else { return Built::NotPorted };
            let (old, p): (Vec<(usize, usize)>, u8) = if cx == 1 {
                ((1..4).map(|y| (1, y)).collect(), 6)
            } else if cx == 3 {
                ((1..4).map(|y| (3, y)).collect(), 2)
            } else if cy == 1 {
                ((1..4).map(|x| (x, 1)).collect(), 0)
            } else if cy == 3 {
                ((1..4).map(|x| (x, 3)).collect(), 4)
            } else {
                // The block centre (decompile 0x556110 lines 155-458: no branch taken): nothing is deleted or
                // built; only the block-type tail runs and the old kind-1 tile is returned (Order_build_finish
                // 0x4CD2E0 then takes its `default` arm: result 1, nothing else).
                block_type_tail(w, bi, ty);
                return Built::Tile(bi, k);
            };
            (old, Plan::Shop3 { p, parts })
        }
        8 | 9 => {
            let part = match ty {
                0x1F => 2,
                0x43 => 0,
                0x44 => 5,
                // Block_build_businesses 0x54D850: not reachable with the shipped economics (its only size-8 / 9
                // records below group_first[1] = 117 are 0x1F, 0x43 and 0x44; run 47 V2)
                _ => return Built::NotPorted,
            };
            // the old tiles are deleted rows outer (decompile 0x556110 case 8 / 9: y 1..3 outer, slot + 5 inner;
            // run 34 AA: it was x outer), the parts are built columns outer ([`Plan::Big`], 0x5534A0)
            let old = (1..4).flat_map(|y| (1..4).map(move |x| (x, y))).filter(|&s| s != (2, 2)).collect();
            (old, Plan::Big { part })
        }
        _ => {
            // Another record size (`+0x40` not 1 / 3 / 8 / 9): the size switch has no case; only the tail runs.
            block_type_tail(w, bi, ty);
            return Built::Tile(bi, k);
        }
    };
    let Some(assets) = w.assets.clone() else { return Built::NotPorted };
    let Some(mut kit) = w.person_kit() else { return Built::NotPorted };
    for &(x, y) in &old {
        delete_old(w, bi, at(x, y));
    }
    let views = assets.views();
    let looks = views.looks();
    let anchor: (usize, usize);
    match plan {
        Plan::Shop3 { p, parts: (a, b) } => {
            let q = [ring(p), ring(p.wrapping_add(1)), ring(p.wrapping_add(2))];
            let mode = (w.rng.next() & 1) as u8;
            if matches!(ty, 0xF | 0x5F) {
                anchor = q[0];
                setup_anchor(w, &mut kit, &views, bi, q[0], ty, 2, mode);
                for (slot, idx) in [(q[1], b), (q[2], a)] {
                    let mut l = Look::default();
                    crate::new_business::look_generate(&looks, &mut l, 0xB, idx, 2, mode, &mut w.rng);
                    put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
                }
            } else {
                anchor = q[1];
                let al = setup_anchor(w, &mut kit, &views, bi, q[1], ty, 2, mode);
                for slot in [q[0], q[2]] {
                    let mut l = Look::default();
                    look_from(&looks, &mut l, 0xB, a, 2, mode, &al, &mut w.rng);
                    put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
                }
            }
        }
        Plan::Big { part } => {
            w.game.city.blocks[bi].v_64 = 0x3A;
            anchor = [(2, 1), (1, 2), (2, 3), (3, 2)][(w.rng.next() & 3) as usize];
            let mode = (w.rng.next() & 1) as u8;
            let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, 2, mode);
            for x in 1..4 {
                for y in 1..4 {
                    if (x, y) == (2, 2) || (x, y) == anchor {
                        continue;
                    }
                    let (cat, idx) = if x == 2 || y == 2 { (3, t as i32) } else { (0xB, part) };
                    let mut l = Look::default();
                    look_from(&looks, &mut l, cat, idx, 2, mode, &al, &mut w.rng);
                    put_tile(w, bi, at(x, y), &l, Some(anchor), fresh_k3());
                }
            }
        }
    }
    w.store_person_kit(&kit);
    finish(w, bi, anchor, time);
    block_type_tail(w, bi, ty);
    let (rx, ry) = if size == 8 && (cx, cy) == (2, 2) { (2, 3) } else { (cx, cy) };
    Built::Tile(bi, at(rx, ry))
}

/// The end of the multi-tile builds: vt `+0xC4(time)`, 0x628D60(0) and the first-time bits on the anchor, then on
/// every other kind-3 tile of the 3 x 3 whose anchor it is.
fn finish(w: &mut World, bi: usize, anchor: (usize, usize), time: u8) {
    // the anchor, then the other kind-3 tiles of the building, rows outer (decompile 0x556110: y 1..3 outer, slot
    // + 5 inner, for every size; run 34 AA: was columns outer; no draws, each tile only writes its own fields)
    let mut tiles: Vec<(usize, usize)> = vec![anchor];
    tiles.extend((1..4).flat_map(|y| (1..4).map(move |x| (x, y))).filter(|&s| s != anchor));
    // A part's vt +0xC4 / +0xCC / +0xC8 (0x6B7920 / 0x6B7950 / 0x6B7940: `mov ecx,[ecx+0x6C]`, the anchor's slot)
    // forward to the anchor: the time is the anchor's (same value each time), state 4 is set on the anchor
    let mut anchor_state4 = false;
    for (x, y) in tiles {
        let tile = &mut w.game.city.blocks[bi].tiles[at(x, y)];
        let is_anchor = (x, y) == anchor;
        if !is_anchor && !(tile.kind == 3 && (tile.a, tile.b) == (anchor.0 as i32, anchor.1 as i32)) {
            continue;
        }
        let TileBody::Kind3 { building: b, k3 } = &mut tile.body else { continue };
        if is_anchor {
            b.b_35 = time;
        }
        k3.v_60 = 0;
        if b.bits_40_lo & BIT0 == 0 {
            // 0x7265D0(anchor state == 3): the anchor's state is 0 (new) or 4 (set first) here
            tile.base.path_12 = 1;
            b.bits_40_lo |= BIT0 | BIT1;
            anchor_state4 = true;
        }
    }
    if anchor_state4 {
        if let TileBody::Kind3 { building: b, .. } = &mut w.game.city.blocks[bi].tiles[at(anchor.0, anchor.1)].body {
            b.bits_38_a = 4;
        }
    }
}

// Kind 3 of a type >= group_first[1] (game `+0x9C0`; decompile 0x556110 lines 592-710, helper run16 "build"):
// block `+0x64` = 0x3A; all 9 inner tiles deleted (centre included); then 0x8E -> 0x551600, else 0x552170(type);
// block type 0x7C -> 9, 0x8B -> 7, 0x8E -> 4, else (it is 0x3A) `rand() & 3` + 0xB; the inner tiles get their map
// positions; the anchor's owner Actor moved, then [`dock_group`] 0x559080(pos) (block type 7 only); vt `+0xC4(time)` / 0x628D60(0) / first-time bits as the other sizes. Returns the
// clicked tile (no (2, 3) move). 0x54AE60(0xF) at the start of both builders only fills NULL street slots of the
// block's outer ring (no draws), a no-op on a city block.
//
// 0x552170(t): 2 draws unused; p = `rand() & 4`; mode = `rand() & 1`; v = `rand() % 6` redrawn while 1; floors 3 if
// v is 2 / 4 / 5, else 2; p += 2 if v is 2 / 3 or t = 0x8B. Anchor (kind 3 ctor + Business_setup(t, floors, mode)) at
// ring(p), then parts 0x6B74D0 at ring(p + i), i = 1..7, looks by [`big_part_look`]; the centre part: (0xB, 0x19,
// floors, mode, anchor) when t = 0x8B or v = 3, else (0xD, 0, 2, 2, none).
// 0x551600 (0x8E): p = `rand() & 6`; step = `rand() & 1` ? +1 : -1; mode = `rand() & 1`; anchor Business_setup(0x8E,
// 2, mode) at ring(p); parts at ring(p + i * step): i 3 (0xB, 0x16, 3, mode, anchor), i 7 (0xB, 0x18, 2, 2, none),
// else (0xB, 0x19, 2, mode, anchor); centre (0xD, 0, 2, 2, none).

/// A part look of 0x552170: (category, index, floors, mode, copy the anchor's look), or `None` (no look: the part
/// keeps its constructor look). `v` = the `rand() % 6` shape, `i` = the part number 1..7.
fn big_part_look(ty: u8, v: i32, i: u8, floors: u8, mode: u8) -> Option<(u32, i32, u8, u8, bool)> {
    let t = i32::from(ty);
    let road = Some((6, 0, 2, 2, false)); // switchD_00552646_caseD_4
    let k19 = |f: u8| Some((0xB, 0x19, f, mode, true));
    let k17 = |f: u8| Some((0xB, 0x17, f, mode, false));
    let k18 = Some((0xB, 0x18, 2, 2, false));
    let cat3 = |f: u8| Some((3, t, f, mode, true));
    match ty {
        0x8B => match i {
            1 | 2 | 3 | 7 => k19(floors),
            _ => road,
        },
        0x75..=0x8A | 0x8C | 0x8D | 0x8F..=0x95 => match (v, i) {
            (0, 1 | 5) => k18,
            (0, 2) => cat3(2),
            (0, 3 | 7) => k19(2),
            (0, _) => k17(2),
            (2, 1 | 3) => k19(3),
            (2, 2 | 4) => k17(3),
            (2, 5 | 7) => k18,
            (2, _) => road,
            (3, 1 | 7) => k19(2),
            (3, 2 | 3) => k17(2),
            (3, _) => road,
            (4, 1 | 5) => k19(3),
            (4, 2 | 4) => k17(3),
            (4, 3 | 7) => k18,
            (4, _) => cat3(3),
            (5, 1..=5) => k19(3),
            (5, 6) => cat3(3),
            (5, _) => k18,
            _ => None,
        },
        // other types (0x8E Radio Station among them) get no part look: the switch of 0x552170 sends them to its
        // default 0x55241E caseD_8E, which only counts on (decided run 47 V2)
        _ => None,
    }
}

/// Kind 3 of a type >= group_first[1] on the kind-1 tile (`bi`, `k`); see the steps above.
fn legal_big(w: &mut World, bi: usize, k: usize, ty: u8) -> Built {
    let Some(time) = w.game.economy.businesses.get(usize::from(ty)).map(|r| r.time) else { return Built::NotPorted };
    let Some(assets) = w.assets.clone() else { return Built::NotPorted };
    let Some(mut kit) = w.person_kit() else { return Built::NotPorted };
    w.game.city.blocks[bi].v_64 = 0x3A;
    for y in 1..4 {
        for x in 1..4 {
            delete_old(w, bi, at(x, y));
        }
    }
    let views = assets.views();
    let looks = views.looks();
    let part = |w: &mut World, slot: (usize, usize), anchor: (usize, usize), al: &Look, spec: Option<(u32, i32, u8, u8, bool)>| {
        let mut l = Look::default();
        match spec {
            Some((cat, idx, f, m, true)) => {
                look_from(&looks, &mut l, cat, idx, f, m, al, &mut w.rng);
            }
            Some((cat, idx, f, m, false)) => {
                crate::new_business::look_generate(&looks, &mut l, cat, idx, f, m, &mut w.rng);
            }
            // the part's own look: `TileLinkedPart_ctor` 0x6B74D0 -> `Tile_ctor` 0x61ED70 -> `TilePath` ctor 0x726340
            // (count 0, record / colours / +0x12 0), i.e. `Look::default()`
            None => {}
        }
        put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
    };
    let anchor;
    if ty == 0x8E {
        let mut p = (w.rng.next() & 6) as u8;
        let step: u8 = if w.rng.next() & 1 != 0 { 1 } else { 0xFF };
        let mode = (w.rng.next() & 1) as u8;
        anchor = ring(p);
        let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, 2, mode);
        for i in 1..8u8 {
            p = p.wrapping_add(step);
            let spec = match i {
                3 => (0xB, 0x16, 3, mode, true),
                7 => (0xB, 0x18, 2, 2, false),
                _ => (0xB, 0x19, 2, mode, true),
            };
            part(w, ring(p), anchor, &al, Some(spec));
        }
        part(w, (2, 2), anchor, &al, Some((0xD, 0, 2, 2, false)));
    } else {
        w.rng.next();
        w.rng.next();
        let mut p = (w.rng.next() & 4) as u8;
        let mode = (w.rng.next() & 1) as u8;
        let v = loop {
            let v = w.rng.next() % 6;
            if v != 1 {
                break v;
            }
        };
        let floors = if matches!(v, 2 | 4 | 5) { 3 } else { 2 };
        if matches!(v, 2 | 3) || ty == 0x8B {
            p += 2;
        }
        anchor = ring(p);
        let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, floors, mode);
        for i in 1..8u8 {
            p = p.wrapping_add(1);
            part(w, ring(p), anchor, &al, big_part_look(ty, v, i, floors, mode));
        }
        let centre = if ty == 0x8B || v == 3 { (0xB, 0x19, floors, mode, true) } else { (0xD, 0, 2, 2, false) };
        part(w, (2, 2), anchor, &al, Some(centre));
    }
    w.store_person_kit(&kit);
    let v = w.game.city.blocks[bi].v_64;
    w.game.city.blocks[bi].v_64 = match ty {
        0x7C => 9,
        0x8B => 7,
        0x8E => 4,
        _ if (0xB..=0xE).contains(&v) => v,
        _ => (w.rng.next() as u32 & 3) + 0xB,
    };
    // the inner tiles' map position bytes +4 / +5 (decompile 0x556110 l.633-641): **original bug** -- every inner
    // tile gets (x0 + clicked x % 5, x0 + clicked y % 5), x0 = the block's first map column (the column is added
    // to both): emulator run17 "build" d8b, clicked (17, 42): all inner tiles (17, 17). Reproduced.
    let bw = w.game.city.blocks_w as usize;
    let fix = FIX_INNER_POS.load(std::sync::atomic::Ordering::Relaxed);
    for y in 1..4 {
        for x in 1..4 {
            let (px, py) = inner_tile_pos(fix, bi, bw, k, x, y);
            let b = &mut w.game.city.blocks[bi].tiles[at(x, y)].base;
            b.b_4 = px;
            b.b_5 = py;
        }
    }
    // the anchor's controller (vt +0xA8), when present and not a gang (type 0x1E), is moved to the anchor's +4 / +5
    // ([`controller_move`]), then 0x559080(that pos, bytes +4 / +5 0x30 / 0x30)
    let ak = at(anchor.0, anchor.1);
    let ctrl = w
        .tile_links
        .find(bi, ak)
        .and_then(|t| t.f_2c.obj())
        .filter(|&o| o.index() < w.objects.len() && !w.is_removed(o));
    if let Some(o) = ctrl.filter(|&o| w.obj(o).class.type_id() != Some(0x1E)) {
        let b = &w.game.city.blocks[bi].tiles[ak].base;
        let (mx, my) = ((b.b_4 as i16), (b.b_5 as i16));
        controller_move(w, o, mx, my);
        dock_group(w, bi, mx, my);
    }
    finish(w, bi, anchor, time);
    Built::Tile(bi, k)
}

/// The controller move of 0x556110's big-building branch (decompile 0x556110 after the inner-tile loop, helper run18 "build"), before
/// `Block_add_dock_group` 0x559080: Pos (x, y, bytes `+4` / `+5` 0x30 / 0x30 from `Pos_ctor`), the controller's
/// vt `+4` with it, then its home `+0x3E` / `+0x3F` = the low bytes of x / y.
/// vt `+4` (VtSlot run18): type 0x0F Actor (vtable 0x780118) = `Entity_set_pos` 0x7125C0 (the Pos is stored; the
/// tile lists follow the position); every civilian class (0x10, 0x1A..0x1F, ...) = `Civilian_set_pos` 0x5D1E50
/// ([`crate::tick::people::civilian_set_pos`]: nothing in life state 3, `+0x6C` = 0x36 off the map, else the street
/// kind of a street tile / 0x29, and the Pos). In a construct the anchor's controller is the new owner Actor of
/// [`setup_anchor`] (the builder becomes controller only in `Order_build_finish` afterwards, which retires the Actor).
/// Public for the tests.
pub fn controller_move(w: &mut World, o: crate::world::ObjId, x: i16, y: i16) {
    let pos = formats::save::objects::Pos { x, y, f_4: 0x30, f_5: 0x30 };
    let street = crate::gang_ai_recruit::saved_tile(w, x.into(), y.into())
        .map(|t| if t.kind == 0 { crate::map::Tile::from_saved(t).street_kind } else { 0x29 });
    let d = &mut w.obj_mut(o).data;
    let mut moved = false;
    if let ObjData::Actor(a) = d {
        a.base.pos = pos;
        moved = true;
    } else if let Some(c) = d.civilian_mut() {
        if c.base.base.bits_24b != 3 {
            match street {
                Some(k) => {
                    c.street_kind = k;
                    c.base.base.base.pos = pos;
                    moved = true;
                }
                None => c.street_kind = 0x36,
            }
        }
    }
    if let Some(a) = d.actor_mut() {
        a.f_3e = crate::map_size::coord_of(x);
        a.f_3f = crate::map_size::coord_of(y);
    }
    if moved {
        w.place_on_map(o);
    }
}

/// The end of 0x556110 case 3 (every size): block `+0x64` = 0x31 / 0x32 / 0x37 for types 0x1F / 0x43 / 0x44,
/// else outside 15..18 `rand() & 3` + 15 (**1 draw**).
fn block_type_tail(w: &mut World, bi: usize, ty: u8) {
    let v = w.game.city.blocks[bi].v_64;
    let v = match ty {
        0x1F => 0x31,
        0x43 => 0x32,
        0x44 => 0x37,
        _ if (15..=18).contains(&v) => v,
        _ => (w.rng.next() as u32 & 3) + 15,
    };
    w.game.city.blocks[bi].v_64 = v;
}

/// `Block_add_dock_group` 0x559080(block, pos) (helper run16 "build2"), after a type-0x8B build moved the anchor's
/// owner Actor: only when the block type `+0x64` is 7 (docks) and the type-0x23 group list (game `+0x44`, count
/// `+0x50`) has at most 3 groups. Then
/// 1. `cover` = a map-size bit grid (blocks, 0x411C90(width, height)) = the OR (0x4122E0) of every group's area
///    grid `+0xBC`;
/// 2. a new group (`Person23_ctor` 0x6EF0A0) with home `+0xCC` = pos (x, y; `+0xD0` = the pos bytes `+4`, `+5`),
///    its vt `+0x0C` = `Group23_regroup_home` 0x6EFA50 ([`crate::regroup::regroup_home`]: the leader's init and 8
///    followers, all the random draws);
/// 3. its area: the map quadrant (20 x 16 blocks: 0 = x < 20, y < 16; 1 = x >= 20, y < 16; 2 = x >= 20, y >= 16;
///    3 = x < 20, y >= 16) of the block (x / 5, y / 5); if `cover` has the block (x / 5, x / 5) (original bug, see [`dock_quadrant`]), the other quadrants are probed
///    at a corner block each ([`dock_quadrant`]); the chosen quadrant's 320 bits are set in the group's grid
///    (cleared first);
/// 4. the group appended to the list (unique).
///
/// The new group object (run 50 d4, decompile of `Person23_ctor` 0x6EF0A0 and of the 0x556110 call site): the
/// ctor's saved fields are the Civilian ctor defaults of the new followers ([`crate::regroup::fill_members`]), an
/// empty member list and grid, `+0xD2` = 0; the pos bytes `+4` / `+5` are those of 0x556110's stack Pos (`Pos_ctor`
/// 0x606340: 0x30 / 0x30). Run 50 d6: every other saved field is the constructed object's
/// ([`crate::world::ctor_civilian`]; was a copy of the first existing group, and with no group nothing was created
/// while the original builds one anyway; run 51 d: the empty-list case is draw- and field-exact against the emulator,
/// `tests/run51d_dock_empty.rs`).
pub fn dock_group(w: &mut World, bi: usize, x: i16, y: i16) -> bool {
    dock_group_opt(w, bi, x, y, FIX_DOCK_COVER.load(std::sync::atomic::Ordering::Relaxed))
}

/// GX4 (docs/BUGS.md) for [`dock_group`], default off; set once at start-up by the front end.
static FIX_DOCK_COVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX4 fix used by [`dock_group`].
pub fn set_fix_dock_cover(on: bool) {
    FIX_DOCK_COVER.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// [`dock_group`] with the GX4 fix explicit: `fix` tests the cover grid at (bx, by) instead of (bx, bx).
pub fn dock_group_opt(w: &mut World, bi: usize, x: i16, y: i16, fix: bool) -> bool {
    use formats::save::objects::BitGrid;
    if w.game.city.blocks.get(bi).map(|b| b.v_64) != Some(7) || w.lists.t23.len() > 3 {
        return false;
    }
    let (gw, gh) = (w.game.city.blocks_w, w.game.city.blocks_h);
    let mut cover = BitGrid { w: gw, h: gh, data: vec![0; (gw * gh) as usize >> 3].into() };
    for &o in &w.lists.t23 {
        if let ObjData::T23(t) = &w.obj(o).data {
            for (c, b) in cover.data.iter_mut().zip(&t.grid.data) {
                *c |= *b;
            }
        }
    }
    // `Person23_ctor` 0x6EF0A0 = `Person19_ctor` 0x702640 (the Civilian ctor chain, [`crate::world::ctor_civilian`])
    // + an empty member list, a cleared map-size grid, a Pos, `+0xD2` = 0, type 0x23 (run 50 d6: built even when no
    // group exists yet; was a copy of the first group, none without one)
    let mut c = crate::world::ctor_civilian(w.layout);
    c.base.base.base.kind = 0x23;
    let mut t = formats::save::objects::person::Type23 {
        base: formats::save::objects::person::Type19 { base: c },
        grid: BitGrid { w: gw, h: gh, data: vec![0; (gw * gh) as usize >> 3].into() },
        pos: formats::save::objects::Pos { x: -1, y: -1, f_4: 0x30, f_5: 0x30 },
        members: vec![],
        f_d2: 0,
    };
    // home `+0xCC` / `+0xD0` = 0x556110's stack Pos: `Pos_ctor` 0x606340 (bytes `+4` / `+5` = 0x30 / 0x30), then x / y
    t.pos.x = x;
    t.pos.y = y;
    t.pos.f_4 = 0x30;
    t.pos.f_5 = 0x30;
    let id = w.add_object(Class::T23, ObjData::T23(Box::new(t)), None);
    crate::regroup::regroup_home(w, id);
    let q = dock_quadrant_opt(&|bx, by| grid_get(&cover, bx, by), i32::from(x / 5), i32::from(y / 5), fix);
    let (qx, qy) = [(0, 0), (20, 0), (20, 16), (0, 16)][usize::from(q)];
    if let ObjData::T23(t) = &mut w.obj_mut(id).data {
        for by in qy..qy + 16 {
            for bx in qx..qx + 20 {
                grid_set(&mut t.grid, bx, by);
            }
        }
    }
    w.list_add_unique(GameList::T23, id);
    w.reindex();
    true
}

/// `BitGrid_get` 0x411D30: bit (x, y) = `data[(y w + x) >> 3] & (0x80 >> ((y w + x) & 7))`, false outside.
fn grid_get(g: &formats::save::objects::BitGrid, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return false;
    }
    let i = (y * g.w as i32 + x) as usize;
    g.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
}

/// `BitGrid_set` 0x411E80 (bounds-checked).
fn grid_set(g: &mut formats::save::objects::BitGrid, x: i32, y: i32) {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return;
    }
    let i = (y * g.w as i32 + x) as usize;
    if let Some(b) = g.data.get_mut(i >> 3) {
        *b |= 0x80 >> (i & 7);
    }
}

/// The quadrant choice of 0x559080 for the block (bx, by): its own quadrant q; when `covered(bx, bx)` (**original
/// bug**: the column is pushed twice; reproduced; switch GX4), three probes
/// in a fixed order per q, each at the probed quadrant's corner block (0, 0) / (20, 0) / (20, 16) / (0, 16): the
/// horizontal neighbour (distance |bx - 20|), the vertical one (|by - 16|, taken when nothing was taken yet or
/// it is nearer), the diagonal one (taken when nothing was taken yet or |by - 16| is nearer than the kept
/// distance). A free probe that is not taken leaves the choice; with every probe covered q stays.
pub fn dock_quadrant(covered: &dyn Fn(i32, i32) -> bool, bx: i32, by: i32) -> u8 {
    dock_quadrant_opt(covered, bx, by, false)
}

/// [`dock_quadrant`] with the GX4 fix: `fix` tests `covered(bx, by)` as intended.
pub fn dock_quadrant_opt(covered: &dyn Fn(i32, i32) -> bool, bx: i32, by: i32, fix: bool) -> u8 {
    let q: u8 = if bx < 20 {
        if by < 16 { 0 } else { 3 }
    } else if by > 15 {
        2
    } else {
        1
    };
    // original bug: `BitGrid_get(bx, bx)` (0x5591EE / 0x5591EF push the column twice), not (bx, by)
    if !covered(bx, if fix { by } else { bx }) {
        return q;
    }
    const CORNER: [(i32, i32); 4] = [(0, 0), (20, 0), (20, 16), (0, 16)];
    // (horizontal, vertical, diagonal) quadrant, horizontal / vertical distance
    let (h, v, dg, dh, dv) = match q {
        0 => (1, 3, 2, 20 - bx, 16 - by),
        1 => (0, 2, 3, bx - 20, 16 - by),
        2 => (3, 1, 0, bx - 20, by - 16),
        _ => (2, 0, 1, 20 - bx, by - 16),
    };
    let free = |k: u8| !covered(CORNER[usize::from(k)].0, CORNER[usize::from(k)].1);
    let mut best = q;
    let mut d = 0;
    if free(h) {
        best = h;
        d = dh;
    }
    if free(v) && (best == q || dv < d) {
        best = v;
        d = dv;
    }
    if free(dg) && (best == q || dv < d) {
        best = dg;
    }
    best
}

// ---------------------------------------------------------------------------------------------------------------
// Builder entry points for `Lot_build` 0x54FA60 (the weekly lots of `Block_week` 0x5511A0; helper run20h, additive:
// the functions above are unchanged). `Lot_build` calls the builders directly, without the 0x556110 frame (no
// `finish`, no block-type tail, no position bug): see `crate::block_lots`.
// ---------------------------------------------------------------------------------------------------------------

/// `Block_build_shop3` 0x552910(`p`, `dir`, `ty`) on block `bi` (the three slots already emptied by the caller):
/// anchor and two parts on the ring slots `p`, `p + dir`, `p + 2·dir` (as the Shop3 branch of `legal_multi`, which
/// always passes `dir` = +1). Returns the anchor slot (x, y); `None` (nothing changed) when the record has no part
/// table or the data-file tables are missing.
pub fn lot_shop3(w: &mut World, bi: usize, p: u8, dir: i8, ty: u8) -> Option<(usize, usize)> {
    let (a, b) = shop3_parts(ty)?;
    let assets = w.assets.clone()?;
    let mut kit = w.person_kit()?;
    let views = assets.views();
    let looks = views.looks();
    let d = dir as u8;
    let q = [ring(p), ring(p.wrapping_add(d)), ring(p.wrapping_add(d).wrapping_add(d))];
    let mode = (w.rng.next() & 1) as u8;
    let anchor;
    if matches!(ty, 0xF | 0x5F) {
        anchor = q[0];
        setup_anchor(w, &mut kit, &views, bi, q[0], ty, 2, mode);
        for (slot, idx) in [(q[1], b), (q[2], a)] {
            let mut l = Look::default();
            crate::new_business::look_generate(&looks, &mut l, 0xB, idx, 2, mode, &mut w.rng);
            put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
        }
    } else {
        anchor = q[1];
        let al = setup_anchor(w, &mut kit, &views, bi, q[1], ty, 2, mode);
        for slot in [q[0], q[2]] {
            let mut l = Look::default();
            look_from(&looks, &mut l, 0xB, a, 2, mode, &al, &mut w.rng);
            put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
        }
    }
    w.store_person_kit(&kit);
    Some(anchor)
}

/// The 3 x 3 builders 0x5534A0 / 0x5532D0 / 0x553670 of records 0x1F / 0x43 / 0x44 (the Big branch of
/// `legal_multi`, without its block-type write): anchor `rand() & 3` of the four edge middles (put over whatever
/// tile is there: its World links are dropped, the original leaks the old object), then a part on every inner slot
/// whose pointer is NULL (`empty[x * 5 + y]`, x outer, y inner; the centre too when empty) — slots still holding a
/// tile keep it (emulator run 20, `Lot_build` case bw_87_11: the other businesses of the block stay). `legal_multi`
/// deletes all but the centre first, so there every part slot is empty. `None` (nothing changed) for another record
/// or without the data-file tables.
pub fn lot_big8(w: &mut World, bi: usize, ty: u8, empty: &[bool; 25]) -> Option<(usize, usize)> {
    let part = match ty {
        0x1F => 2,
        0x43 => 0,
        0x44 => 5,
        _ => return None,
    };
    let t = usize::from(ty);
    let assets = w.assets.clone()?;
    let mut kit = w.person_kit()?;
    let views = assets.views();
    let looks = views.looks();
    let anchor = [(2, 1), (1, 2), (2, 3), (3, 2)][(w.rng.next() & 3) as usize];
    let mode = (w.rng.next() & 1) as u8;
    let ak = at(anchor.0, anchor.1) as u8;
    for l in w.tile_links.iter_mut().filter(|l| l.block as usize == bi && l.tile == ak) {
        l.f_2c = crate::world::Ref::Null;
        l.f_30 = crate::world::Ref::Null;
    }
    let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, 2, mode);
    for x in 1..4 {
        for y in 1..4 {
            if (x, y) == anchor || !empty[x * 5 + y] {
                continue;
            }
            let (cat, idx) = if x == 2 || y == 2 { (3, t as i32) } else { (0xB, part) };
            let mut l = Look::default();
            look_from(&looks, &mut l, cat, idx, 2, mode, &al, &mut w.rng);
            put_tile(w, bi, at(x, y), &l, Some(anchor), fresh_k3());
        }
    }
    w.store_person_kit(&kit);
    Some(anchor)
}

/// 0x552170(`ty`) (0x551600 for 0x8E) on block `bi`, the middle of `legal_big` (no block type, positions, controller
/// move or `finish`): anchor and eight parts, the centre included. Returns the anchor slot; `None` without the
/// data-file tables.
pub fn lot_group1(w: &mut World, bi: usize, ty: u8) -> Option<(usize, usize)> {
    let assets = w.assets.clone()?;
    let mut kit = w.person_kit()?;
    let views = assets.views();
    let looks = views.looks();
    let part = |w: &mut World, slot: (usize, usize), anchor: (usize, usize), al: &Look, spec: Option<(u32, i32, u8, u8, bool)>| {
        let mut l = Look::default();
        match spec {
            Some((cat, idx, f, m, true)) => {
                look_from(&looks, &mut l, cat, idx, f, m, al, &mut w.rng);
            }
            Some((cat, idx, f, m, false)) => {
                crate::new_business::look_generate(&looks, &mut l, cat, idx, f, m, &mut w.rng);
            }
            None => {} // the part keeps its constructor's empty look (as legal_big)
        }
        put_tile(w, bi, at(slot.0, slot.1), &l, Some(anchor), fresh_k3());
    };
    let anchor;
    if ty == 0x8E {
        let mut p = (w.rng.next() & 6) as u8;
        let step: u8 = if w.rng.next() & 1 != 0 { 1 } else { 0xFF };
        let mode = (w.rng.next() & 1) as u8;
        anchor = ring(p);
        let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, 2, mode);
        for i in 1..8u8 {
            p = p.wrapping_add(step);
            let spec = match i {
                3 => (0xB, 0x16, 3, mode, true),
                7 => (0xB, 0x18, 2, 2, false),
                _ => (0xB, 0x19, 2, mode, true),
            };
            part(w, ring(p), anchor, &al, Some(spec));
        }
        part(w, (2, 2), anchor, &al, Some((0xD, 0, 2, 2, false)));
    } else {
        w.rng.next();
        w.rng.next();
        let mut p = (w.rng.next() & 4) as u8;
        let mode = (w.rng.next() & 1) as u8;
        let v = loop {
            let v = w.rng.next() % 6;
            if v != 1 {
                break v;
            }
        };
        let floors = if matches!(v, 2 | 4 | 5) { 3 } else { 2 };
        if matches!(v, 2 | 3) || ty == 0x8B {
            p += 2;
        }
        anchor = ring(p);
        let al = setup_anchor(w, &mut kit, &views, bi, anchor, ty, floors, mode);
        for i in 1..8u8 {
            p = p.wrapping_add(1);
            part(w, ring(p), anchor, &al, big_part_look(ty, v, i, floors, mode));
        }
        let centre = if ty == 0x8B || v == 3 { (0xB, 0x19, floors, mode, true) } else { (0xD, 0, 2, 2, false) };
        part(w, (2, 2), anchor, &al, Some(centre));
    }
    w.store_person_kit(&kit);
    Some(anchor)
}

/// The houses branch of `Block_build_small_lots` 0x54C090 (land value < 0x43) on a `World` block (helper run21c,
/// `Lot_build` 0x54FA60 record `first[7]` → `Block_set_type` 0x545A40, docs/systems/lot_build.md): after the pavement
/// ring (no change here: `Lot_build` never empties an outer slot), `rand() % 3` picks the type (0 → 2, 1 → 1, 2 → 3,
/// returned); the centre is never empty here (a NULL centre would get a `TileBuilding` + look, not ported: `None`
/// before any draw); `rand() & 1` → the house slot (1, 2) / (3, 2), overwritten without a destructor (a kept old
/// house there leaks: only its World links go); `TileKind9_ctor` 0x58E880 + `House_setup` 0x58E9A0(`rand() & 3`, 2,
/// 2): countdown / owner / state / `+0x38` bits 0, flag `0x100`, look (9, n, 2, 2), a new owner Actor (vt `+0xA8` of
/// the fresh tile is NULL: 0x5A1580 + `Actor_init`, controller, owner list `+0x27C`), vt `+0x130` 0x626D00: `+0x44`
/// = `first[7]`, vt `+0x138` 0x626D20: `+0x4E` = record `+0x3A`, 0x628490 `+0x52` = `rand() % 81 + 10`, 0x6284B0
/// `+0x48` = record `+0x68` × (`rand() % 51`) / 100, 0x627A00 `+0x4C` = `rand() % 41 + 80`; then every inner slot
/// still empty (x outer, y inner) a linked part 0x6B74D0(house) with look (9, `rand() & 3`, 2, 2); last record
/// `first[7]` supply += 0x40. `empty` = the slots `Lot_build` deleted (`x * 5 + y`).
pub fn lot_houses(w: &mut World, bi: usize, empty: &[bool; 25]) -> Option<u32> {
    if empty[12] {
        return None;
    }
    let assets = w.assets.clone()?;
    let mut kit = w.person_kit()?;
    let views = assets.views();
    let looks = views.looks();
    let ty = match w.rng.next() % 3 {
        0 => 2,
        1 => 1,
        _ => 3,
    };
    let house = if w.rng.next() & 1 == 0 { (1, 2) } else { (3, 2) };
    let hk = at(house.0, house.1);
    if !empty[house.0 * 5 + house.1] {
        for l in w.tile_links.iter_mut().filter(|l| l.block as usize == bi && usize::from(l.tile) == hk) {
            l.f_2c = crate::world::Ref::Null;
            l.f_30 = crate::world::Ref::Null;
        }
    }
    let rec = w.game.economy.group_first[7] as usize;
    let (record_bank, protection) = w.game.economy.businesses.get(rec).map_or((0, 0), |r| (r.i_58[4] as i32, r.protection));
    let n = (w.rng.next() & 3) as i32;
    let mut look = Look::default();
    crate::new_business::look_generate(&looks, &mut look, 9, n, 2, 2, &mut w.rng);
    let in_area: [bool; 4] = std::array::from_fn(|g| kit.territory.in_area(g, -1, -1));
    let owner = {
        let o = OwnerContext { consts: kit.owner, faces: &mut kit.names, bodies: views.bodies(), in_area, next_id: &mut kit.next_id };
        crate::new_business::actor_init(&o.consts, o.faces, &o.bodies, o.in_area, o.next_id, &mut w.rng)
    };
    let start_pct = (w.rng.below(81) + 10) as u8;
    let bank = record_bank.wrapping_mul(w.rng.below(51)) / 100;
    let efficiency = (w.rng.below(41) + 80) as u8;
    let k3 = Kind3 { b_44: rec as u8, v_48: bank as u32, b_4c: efficiency, w_4e: protection, b_52: start_pct, ..fresh_k3() };
    put_tile(w, bi, hk, &look, None, k3);
    {
        let t = &mut w.game.city.blocks[bi].tiles[hk];
        t.kind = 9;
        t.base.b_8 = 0;
        t.base.b_7 = 9;
        if let TileBody::Kind3 { building, k3 } = &t.body {
            t.body = TileBody::Kind9 { building: *building, k3: k3.clone(), v_6c: 0 };
        }
    }
    if let Some(id) = add_owner(w, bi, hk, &owner) {
        crate::tile_controller::set_controller(w, bi, hk, Some(id));
    }
    for x in 1..4 {
        for y in 1..4 {
            if !empty[x * 5 + y] || (x, y) == house {
                continue;
            }
            let m = (w.rng.next() & 3) as i32;
            let mut l = Look::default();
            crate::new_business::look_generate(&looks, &mut l, 9, m, 2, 2, &mut w.rng);
            let k = at(x, y);
            put_tile(w, bi, k, &l, Some(house), fresh_k3());
            // a linked part answers its anchor's kind (vt +0x20, the save's kind 9); its own byte +7 stays 3
            w.game.city.blocks[bi].tiles[k].kind = 9;
        }
    }
    if let Some(r) = w.game.economy.businesses.get_mut(rec) {
        r.i_58[3] = r.i_58[3].wrapping_add(0x40);
    }
    w.store_person_kit(&kit);
    Some(ty)
}

/// `Lot_build` 0x54FA60, size 1, record `first[5]` (run 22 piece A, decompile `re/notes/decomp/Lot_build.c`,
/// `FUN_0055e8b0.c`) on the lot at file index `k` of block `bi`, after the old tile was deleted: a fresh
/// `TileKind7_ctor` 0x55E740 tile (`TileBuilding_ctor`, not a copy of the old tile: `+0x44` = 1, `+0x48` = `+0x4C` =
/// 0) set up by 0x55E8B0(0): `+0x44` = 0 (charity type 0), `Look_generate`(7, 0, 2, 2) on the fresh look, `+0x48` =
/// 999, then (type 0) a new owner Actor (0x5A1580 + `Actor_init`, 18 draws) as the tile's controller (vt `+0xAC`),
/// appended unique to game list `+0x27C`; `+0x4C` = 0; 0x5294A0 (land band in `+0x40` bits 2..5, not saved). Unlike
/// the player-built charity (0x556110 case 7) no record field, no `+0x35`, no `+0x40` bit 0 part and no supply
/// change. The tile position stays the old lot's (`Lot_build` rewrites it last). Returns the owner. `None` without
/// the data-file tables (nothing changed).
pub fn lot_charity(w: &mut World, bi: usize, k: usize) -> Option<Option<crate::world::ObjId>> {
    let assets = w.assets.clone()?;
    let mut kit = w.person_kit()?;
    let views = assets.views();
    let looks = views.looks();
    let mut look = Look::default();
    crate::new_business::look_generate(&looks, &mut look, 7, 0, 2, 2, &mut w.rng);
    let in_area: [bool; 4] = std::array::from_fn(|g| kit.territory.in_area(g, -1, -1));
    let bodies = views.bodies();
    let o = crate::new_business::actor_init(&kit.owner, &mut kit.names, &bodies, in_area, &mut kit.next_id, &mut w.rng);
    w.store_person_kit(&kit);
    let land = crate::legal_week::bytes_land(w, bi, k);
    {
        let t = &mut w.game.city.blocks[bi].tiles[k];
        t.kind = 7;
        t.a = -1;
        t.b = -1;
        t.base.b_7 = 7;
        t.base.b_6 = 0xFF; // Tile_ctor
        t.base.b_8 = 0; // Tile_ctor: no hot-spot flag
        t.base.sub_count = 0; // fresh tile: `Tile_ctor` 0x61ED70 zeroes the sub list `+0x20` (Tile_read vt +0x30) / `+0x24`
        t.base.b_8 = 0; // and the hot-spot flag `+8`
        t.base.subs.clear();
        t.base.path_words = look.pieces.clone();
        t.base.path_bytes = look.offsets.clone();
        t.base.path_c = look.record as u16;
        t.base.path_e = look.colour0;
        t.base.path_10 = look.colour1;
        t.base.path_12 = 0;
        let mut b = fresh_building();
        crate::legal_business::set_band(&mut b, land); // 0x5294A0 at the end of 0x55E8B0
        t.body = TileBody::Kind7 { building: b, v_44: [0, 999, 0] };
    }
    let owner = add_owner(w, bi, k, &o);
    if let Some(id) = owner {
        crate::tile_controller::set_controller(w, bi, k, Some(id));
    }
    Some(owner)
}

#[cfg(test)]
mod owner_message_tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn controller_move_relinks_an_off_map_civilian() {
        let game = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&game).unwrap();
        let save = formats::save::parse(&std::fs::read(game.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables).after_game_load();
        let id = w.objects.iter().enumerate().find(|(_, o)| o.data.civilian().is_some() && o.data.life_state() == Some(0))
            .map(|(i, _)| crate::world::ObjId(i as u32)).unwrap();
        w.unlink_from_map(id);
        assert!(w.tile_people.is_off_map(id));
        controller_move(&mut w, id, 2, 2);
        assert!(!w.tile_people.is_off_map(id));
        assert_eq!(w.tile_people.tile_of(id), Some((2, 2)));
    }

    #[test]
    #[ignore = "requires the game install and city1.01 save"]
    fn built_business_owner_does_not_inherit_prototype_message() {
        let game = formats::GameDir::locate(&[]).expect("selected game install");
        let tables = formats::tables::Tables::load(&game).expect("game tables");
        let save = formats::save::parse(&std::fs::read(game.path("Saved Games/city1.01")).expect("city1.01 save"))
            .expect("parse city1.01");
        let mut w = World::from_save(save, tables).after_game_load();
        let proto = *w.lists.actors.first().expect("actor prototype");
        w.obj_mut(proto).data.actor_mut().unwrap().f_4c = 9;
        w.obj_mut(proto).data.actor_mut().unwrap().bits_24.0[8] = 2;
        let owner = add_owner(&mut w, 0, 0, &crate::new_business::ActorInit { id: 9008, ..Default::default() })
            .expect("new owner actor");
        assert_eq!(w.obj(owner).data.actor().unwrap().f_4c, 0, "Actor_init clears the template's pending message");
        assert_eq!(w.obj(owner).data.actor().unwrap().bits_24.0[8], 0, "a new actor has tipped nobody");
        assert!(w.obj(owner).link("+0x48").is_none(), "the new owner has no message sender");
        assert_eq!(w.obj(proto).data.actor().unwrap().f_4c, 9, "the prototype remains unchanged");
    }
}

#[cfg(test)]
mod hot_spot_flag_tests {
    use super::*;

    /// `Building_construct` 0x556110 copies the old tile through 0x527A40 -> 0x61FF10: unlike a fresh lot
    /// builder, it inherits +8 after construction (native Random/Strong generated city, week 32).
    /// Skipped without the install.
    #[test]
    fn built_business_tile_copies_hot_spot_flag() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone()).after_game_load();
            let bw = w.game.city.blocks_w as usize;
            let hit = (0..w.game.city.blocks.len()).find_map(|bi| {
                (0..25).find(|&k| matches!(w.game.city.blocks[bi].tiles[k].body, TileBody::Kind1 { .. })).map(|k| (bi, k))
            });
            let Some((bi, k)) = hit else { continue };
            w.game.city.blocks[bi].tiles[k].base.b_8 = 3;
            let (x, y) = (((bi % bw) * 5 + k % 5) as i32, ((bi / bw) * 5 + k / 5) as i32);
            let ty = 2u8;
            if !matches!(construct(&mut w, x, y, 2, ty), Built::Tile(..)) {
                continue;
            }
            assert_eq!(w.game.city.blocks[bi].tiles[k].base.b_8, 3);
            return;
        }
    }
}

#[cfg(test)]
mod gx4_tests {
    use super::*;

    /// BUGS.md GX4: the test for a covered block reads (column, column). With the fix it reads the block itself.
    #[test]
    fn the_dock_groups_own_block_decides() {
        let only = |c: (i32, i32)| move |x: i32, y: i32| (x, y) == c;
        // block (5, 9) is covered: the original looks at (5, 5) and keeps its quarter
        assert_eq!(dock_quadrant_opt(&only((5, 9)), 5, 9, false), 0);
        assert_eq!(dock_quadrant_opt(&only((5, 9)), 5, 9, true), 3, "the nearest free quarter, 7 rows away");
        // block (5, 5) is covered: only the original gives up the free quarter of (5, 9)
        assert_eq!(dock_quadrant_opt(&only((5, 5)), 5, 9, false), 3);
        assert_eq!(dock_quadrant_opt(&only((5, 5)), 5, 9, true), 0);
    }
}
