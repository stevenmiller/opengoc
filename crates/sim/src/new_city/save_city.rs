// SPDX-License-Identifier: GPL-3.0-or-later
//! The new city's map in the save format (`formats::save::city`): the inverse of [`crate::map::Tile::from_saved`] /
//! [`crate::map::Map::from_game`], so a `World` (whose rules read `game.city` through `TileIndex`, `place_map`)
//! can be built from the generated city (plan: `re/notes/run14_newcity2_handover.md`).
//!
//! Only the fields the Rust [`Tile`] carries are written, plus the kind-3 / kind-9 business byte `k3.b_44` when the
//! caller knows it (the generator's business record, [`super::StreetTiles::record`]). Everything else is zero
//! here; the build fills the rest. Checked against the emulator's new-city end dumps (run 49 E): the looks (record
//! `+0x18` = `path_c`, pieces, offsets, colours: TILES of the 12 `run34_newcity` goldens), the street furniture
//! (FURN), the kind-3 / kind-9 business fields (BTILES, `newcity_objs_cmp.btile_rows`), block `+0x64`..`+0x6F`
//! (`new_city_settings`); `+0x78` / `+0x79` from `Block_ctor` (see [`to_saved_blocks`]).

use crate::map::{flag2c, Map, Tile};
use formats::save::city::{Block, Building, Kind2, Kind3, Tile as STile, TileBase, TileBody};
use formats::save::report::Rec6;

fn building(t: &Tile) -> Building {
    let b40 = t.bits40;
    Building {
        bits_28: t.flags28,
        b_34: 0,
        b_35: 0,
        bits_40_hi: (b40 >> 8) as u16,
        bits_38_a: (t.bits38 & 7) as u8,
        bits_38_b: ((t.bits38 >> 3) & 0x7FF) as u16,
        bits_38_c: ((t.bits38 >> 14) & 1) as u16,
        b_3c: t.b3c,
        // run 50 d6: the runtime land band (`+0x40` bits 2..5, `legal_business::tile_band`) rides in the unused bits
        // 2..5 of the packed byte, so the new city keeps the bands the build set (0x55E8B0, kind-1 vt `+4`)
        bits_40_lo: ((b40 & 1) << 7 | ((b40 >> 1) & 1) << 6 | ((b40 >> 6) & 3) | (b40 & 0x3C)) as u8,
    }
}

fn kind2(t: &Tile) -> Kind2 {
    Kind2 {
        b_54: 0,
        b_44: 0,
        w_46: 0,
        v_48: 0,
        v_4c: 0,
        v_50: 0,
        rec_56: Rec6 { a: t.main.0 as u16, b: t.main.1 as u16, c: 0, d: 0 },
        b_5c: 0,
        b_5d: 0,
        w_5e: 0,
        b_60: 0,
        w_62: [0; 7],
        v_70: 0,
    }
}

/// The constructors' defaults of a kind-3 / kind-9 tile (run 34 T, EmuNewCity8 maps of fe4 / s3 / h10b10: every
/// anchor and linked part): efficiency `+0x4C` 100, trend `+0x50` 8, `+0x51` 1, weeks `+0x5A` 1 (as
/// `building_construct::fresh_k3`); an anchor's set-up then writes its own (`template::apply_setups`).
fn kind3(b44: u8) -> Kind3 {
    Kind3 { b_44: b44, w_4e: 0, w_54: 0, b_50: 8, b_51: 1, w_56: 0, b_52: 0, w_58: [0, 1, 0, 0], b_4c: 100, v_48: 0, w_64: [0; 3], v_60: 0 }
}

/// One tile in the save format. `own`: the tile's own position bytes `+4` / `+5` ([`crate::map::Map::own_xy`]).
/// `b44`: the business byte `k3.b_44` of a kind-3 / kind-9 tile (`None`: the defaults below).
pub fn to_saved(t: &Tile, own: (i32, i32), b44: Option<u8>) -> STile {
    let base = TileBase {
        b_7: t.kind,
        b_4: own.0 as u16,
        b_5: own.1 as u16,
        b_6: t.b6,
        sub_count: 0,
        subs: vec![],
        b_8: t.b8,
        path_words: vec![],
        path_bytes: vec![],
        path_c: t.building_type,
        path_e: 0,
        path_10: 0,
        path_12: 0,
    };
    // kinds 3 / 9: a = -1 for an anchor, else the anchor's column / row in the block
    let (mut a, mut b) = (0, 0);
    if t.kind == 3 || t.kind == 9 {
        (a, b) = match t.anchor {
            Some((ax, ay)) => (i32::from(ax) - (own.0 - own.0 % 5), i32::from(ay) - (own.1 - own.1 % 5)),
            None => (-1, -1),
        };
    }
    let bl = building(t);
    // defaults when the caller has no record: a linked part (class 0x6B74D0) 0x80, a house (kind 9) 0xAA (every
    // such tile of the 10 scenarios / of the emulated new city of seed 1 after 0x53B0A0). 0x80 is the kind-3 base
    // constructor's 0x626520 (`+0x44` = 0x80; the house ctor 0x58E880 runs it too); 0xAA = 170 is the shipped
    // residential record `group_first[7]` (as `week_tail::hq_takings`); its writer for houses is not found (no
    // constant 0xAA store in the decompile), but the value is checked: BTILES (`+0x44` of every kind-3 / kind-9
    // tile) equal on the 12 `run34_newcity` emulator goldens (run 49 E)
    // (a linked part keeps 0x80 even when the generator has a record for its slot: the save holds 0x80)
    let k3 = kind3(match (t.kind, t.anchor) {
        (3 | 9, Some(_)) => 0x80,
        (9, None) => b44.unwrap_or(0xAA),
        _ => b44.unwrap_or(0),
    });
    let bits_2c = [t.flags2c as u8, (t.flags2c >> 8) as u8, (t.flags2c >> 16) as u8];
    let body = match t.kind {
        0 if t.flags2c & flag2c::JUNCTION != 0 => {
            b = 1;
            // the object's +0x30 (run 82 b): the junction index in bits 5..15 (5..18 on a Fan large city, its V2 layout
            // writes the u32; the original layouts the packed u16, formats::save::city::junction_word_to_v1)
            TileBody::Kind0B { b_29: t.street_kind, b_28: t.flags28, bits_2c, bits_30: t.bits30 & 0x7FFFF }
        }
        0 => TileBody::Kind0 { b_29: t.street_kind, b_28: t.flags28, bits_2c },
        1 => TileBody::Kind1 { building: bl },
        2 => TileBody::Kind2 { building: bl, k2: kind2(t) },
        3 => TileBody::Kind3 { building: bl, k3 },
        4 => TileBody::Kind4 { building: bl, k2: kind2(t), b_78: [0; 3] },
        5 => TileBody::Kind5 { building: bl, k3, items: vec![] },
        6 => TileBody::Kind6 { building: bl, w_64: [0; 3], v_6c: 0, items: vec![] },
        7 => TileBody::Kind7 { building: bl, v_44: [u32::from(t.sub44), 0, 0] },
        8 => TileBody::Kind8 { building: bl, b_44: t.sub44 },
        9 if a != -1 => TileBody::Kind3 { building: bl, k3 },
        9 => TileBody::Kind9 { building: bl, k3, v_6c: 0 },
        10 => TileBody::Kind10 { building: bl },
        _ => TileBody::Plain,
    };
    STile { kind: t.kind, a, b, base, body }
}

/// The blocks of `map` in the save order (rows of blocks; per block its 25 tiles row-major, as
/// [`Map::from_game`] reads them). `b44(x, y)`: the business byte of a kind-3 / kind-9 tile. Block fields other
/// than `+0x64` (kind) and `+0x68` (density) are 0 here; the caller sets `+0x69` (`Block_ctor`'s draw) and the
/// presence bytes `+0x6A..`. Emulator end maps (nc15 seed 1, nc33c S6 / opp2, nc26m set1): `+0x6E` / `+0x6F` are 0
/// on every block. `+0x78` (marker count) = 0 and the per-gang protection levels `+0x79..+0x7C` = 2, 2, 2, 2: the
/// values of `Block_ctor` 0x545890 (decompile: byte `+0x78` = 0, dword `+0x79` = 0x02020202; EmuCall golden
/// `new_city::tests::block_ctor_golden`); nothing else in `Game_new_city` writes them (the AI protection goal,
/// `gang_ai_protection`, does in the week processing). Run 49 E: the port wrote `+0x79` = 0 (a human gang's
/// buildings then lost 16 attitude a week in `legal_week::attitude` and collected no protection).
pub fn to_saved_blocks(map: &Map, b44: &dyn Fn(i32, i32) -> Option<u8>) -> Vec<Block> {
    to_saved_blocks_with(map, b44, &|_, _| false)
}

/// [`to_saved_blocks`] with the kind-7 tiles `TileKind7_setup` 0x55E8B0 made (`k7_ctor`): their `+0x48` is 999,
/// saved as `v_44[1]` (0x55EBE0's tiles keep the constructor's 0). Emulated seed 1: 13 of the 29 kind-7 tiles.
pub fn to_saved_blocks_with(map: &Map, b44: &dyn Fn(i32, i32) -> Option<u8>, k7_ctor: &dyn Fn(i32, i32) -> bool) -> Vec<Block> {
    let bw = map.blocks_w;
    map.blocks
        .iter()
        .enumerate()
        .map(|(bi, blk)| {
            let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
            let tiles = (0..25)
                .map(|k| {
                    let (x, y) = (bx * 5 + k % 5, by * 5 + k / 5);
                    let mut st = to_saved(map.tile(x, y).expect("tile"), map.own_xy(x, y).expect("tile"), b44(x, y));
                    if k7_ctor(x, y) {
                        if let TileBody::Kind7 { v_44, .. } = &mut st.body {
                            v_44[1] = 999;
                        }
                    }
                    st
                })
                .collect();
            Block { b_68: blk.density, b_69: 0, b_6e: 0, b_6f: 0, v_64: blk.kind, v_6a: crate::gang_slots::GangBytes::ZERO, b_78: 0, v_79: 0x0202_0202.into(), tiles }
        })
        .collect()
}

/// The location pieces (`TilePath` `+0x0C..+0x1E`: pieces, row offsets, the two alternative pieces) of every tile
/// of a new city whose look the generator does not keep: the builders draw each look (`Look_generate` 0x726C40)
/// but [`super::StreetTiles`] keeps only its record `+0x18` (= the saved `path_c`), so without this the street view
/// has nothing to draw. The HQ tiles take the HQ pass's own looks (`hq`: map tile, look).
///
/// Run 32 I: `tracked` (per block, slot `tx·5 + ty`: [`super::StreetTiles::tile_looks`]) holds the look each
/// builder made for its tile; a tile takes it when its record is the tile's `+0x18`.
///
/// The other tiles get a stand-in: `Look_generate` on the tile's record with 2 floors and mode 2 (the arguments of
/// most builders) on a generator of its own (seeded from `seed`), so the new city's draws are untouched. Records
/// without sequences (the street tiles) give the exact pieces (one piece, the record's base). Not reached with a
/// draw (run 49 E): on seeds 1..24 (EMULATOR settings), s2 and opp2 every tile with a sequenced record had its
/// tracked or HQ look; the 12 emulator goldens' TILES (pieces, offsets, record, colours of all 32000 tiles) are
/// equal.
pub fn fill_looks(
    c: &mut formats::save::city::City,
    looks: &crate::new_business::LookTables,
    hq: &[((i32, i32), &crate::new_business::Look)],
    tracked: &[Vec<Option<crate::new_business::Look>>],
    seed: u32,
) {
    let mut rng = crate::rng::GameRng::new(seed ^ 0x5EED_100C);
    let bw = c.blocks_w as i32;
    for (bi, b) in c.blocks.iter_mut().enumerate() {
        for (k, t) in b.tiles.iter_mut().enumerate() {
            if !t.base.path_words.is_empty() {
                continue;
            }
            let (x, y) = ((bi as i32 % bw) * 5 + k as i32 % 5, (bi as i32 / bw) * 5 + k as i32 / 5);
            let own = tracked.get(bi).and_then(|b| b.get((k % 5) * 5 + k / 5)).and_then(|l| l.as_ref()).filter(|l| l.record as u16 == t.base.path_c);
            let look = match hq.iter().find(|h| h.0 == (x, y)) {
                Some(h) => h.1.clone(),
                None if own.is_some() => own.cloned().unwrap_or_default(),
                None => {
                    let r = i32::from(t.base.path_c);
                    // the category whose range holds the record (`category_start` ascending)
                    let Some(cat) = looks.category_start.iter().rposition(|&s| s as i32 <= r) else { continue };
                    let mut l = crate::new_business::Look::default();
                    if !crate::new_business::look_generate(looks, &mut l, cat as u32, r - looks.category_start[cat] as i32, 2, 2, &mut rng) {
                        continue;
                    }
                    l
                }
            };
            t.base.path_words = look.pieces;
            t.base.path_bytes = look.offsets;
            t.base.path_e = look.colour0;
            t.base.path_10 = look.colour1;
        }
    }
}
