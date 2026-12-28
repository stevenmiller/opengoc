// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunk 2: RNG seed, game-object fields, 1353 optional records, the city map (block grid, 5 × 5 tiles per
//! block) and the CART attack table. `G+x` = game object offset. Read inline by `Game_load_saved` `0x657D90`
//! (block reader `0x54EE90`, tile readers = virtual slot +0x08 of each tile class) and by the scenario loader
//! `0x450F80` (block reader `0x444EB0`, tile readers = virtual slot +0x74); both read the same bytes except
//! the per-tile sub-objects (see [`TileBase::subs`]).

use super::header::Layout;
use super::report::Rec6;
use crate::cur::Cur;
use crate::{Error, Result};

/// Number of optional records at `G+0x6F78` (fixed in the code).
pub const SLOTS: usize = 0x549;
/// Number of 6-byte records at `G+0x23F0`.
pub const RECS_23F0: usize = 37;

/// One of the [`SLOTS`] optional 0x20-byte objects (ctor `0x47C390`, reader `0x47C500`, legacy `0x444AC0`),
/// pointers at `G+0x6F78 + 4·i`: the junction table. A junction street tile (`TileBody::Kind0B`) holds its index in
/// bits 5–15 of `+0x30`; `+0` kind, `+1` / `+2` the tile, `+4` the kind's lane bits (`Junction_set_kind` 0x47C7C0;
/// `sim::new_city::world_map::junction_object`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Slot {
    /// `+0`: the junction kind.
    pub kind: u8,
    /// `+1`, `+2`: the tile (bytes in the Legacy layouts; u16 in memory since run 81 g, Fan large city step 3).
    pub x: u16,
    pub y: u16,
    /// Packed into `+4`: bits 0–2 = `>> 5`, bits 3–5 = `(>> 2) & 7`, bit 6 = `(>> 1) & 1`, bit 7 = `& 1`.
    pub packed_4: u8,
    /// Four pairs; pair i is packed into `+8 + 4·i`: first byte → bits 8–15 (high/low nibble swapped:
    /// `>> 4` → bits 12–15, `& 0xF` → bits 8–11), second byte → bits 0–7 (`>> 4` → 4–7, `& 0xF` → 0–3).
    pub pairs: [[u8; 2]; 4],
}

/// CART attack type (`G+0x6F70`: `u32 n` then n × 0x14 bytes at `+4`; reader `0x4645E0`). Same data as
/// `Data\CART.txt` (docs/formats/tables.md), saved in binary.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct CartAttack {
    /// Result lists `+0x04` (non-hit from behind), `+0x08` (non-hit from front), `+0x0C` (hit from behind),
    /// `+0x10` (hit from front); the four counts come first (`+0..+3`), then the lists in this order. Each
    /// result: id, trigger frame, miss turns, damage.
    pub lists: [Vec<[u8; 4]>; 4],
}

/// The 0x18-byte object (ctor `0x712580`, vtable `0x7815A8`; reader = virtual +0x14 → `0x7126D0`, legacy
/// virtual +0x20 → `0x44CB70`, same bytes) a tile can carry; after reading, the game attaches it to the tile at
/// (`+4`, `+6`) via `0x664D50` unless both are -1 or `kind` is 0x0F. A plain map entity on the tile's entity
/// list (`Entity_load` 0x7126D0, `Entity_set_pos` 0x7125C0) that is in no game list: street furniture, e.g. the
/// rubble piles of a bombed building (type 3, look `+0x0C` 0x1F; `sim::damage_looks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct TileSub {
    /// `+0x0E`, `+0x10`, `+0x0F` in read order.
    pub b_e: u8,
    pub b_10: u8,
    pub b_f: u8,
    /// `+0x0C`.
    pub w_c: u16,
    /// `+0x11`.
    pub b_11: u8,
    /// `+0x0A`.
    pub kind: u8,
    /// `+4` (i16 tile x), `+6` (i16 tile y), `+8`, `+9` (read by `0x6062F0`). The tile loader afterwards
    /// overwrites `+4`/`+6` with the owning tile's `b_4`/`b_5`.
    pub pos: Rec6,
}

/// The part every tile has (`0x61F530`; legacy `0x44C270`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct TileBase {
    /// `+7`, `+4`, `+5`, `+6` in read order. `+4` / `+5` (the tile's own position) are bytes in the Legacy layouts,
    /// u16 in memory (run 81 g, Fan large city step 3: a large city's positions pass 255).
    pub b_7: u8,
    pub b_4: u16,
    pub b_5: u16,
    pub b_6: u8,
    /// Number of sub-objects (`u32`).
    pub sub_count: u32,
    /// The sub-objects (13 bytes each; `sub_count` of them, none if the count is negative), in file order here; the
    /// original's tile list holds them in reverse (each loaded one goes to the head; `sim::World::after_game_load`
    /// reverses them, the writer writes the list head first: run 34 AA).
    pub subs: Vec<TileSub>,
    /// `+8`.
    pub b_8: u8,
    /// `0x726430` (legacy `0x449E40`): `u8 n; n × u16; n × u8; u16; u16; u16; u8`.
    pub path_words: Vec<u16>,
    pub path_bytes: Vec<u8>,
    pub path_c: u16,
    pub path_e: u16,
    pub path_10: u16,
    pub path_12: u8,
}

/// Extra fields of the building tile classes (base class ctor `0x523FD0`, reader `0x5241B0`; legacy
/// `0x445480`): 12 bytes, mostly packed into bit fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Building {
    /// → `+0x28` bits 0–3, 4, 5–7.
    pub bits_28: u8,
    /// `+0x34`, `+0x35`.
    pub b_34: u8,
    pub b_35: u8,
    /// → `+0x40` bits 8–23 (one nibble each).
    pub bits_40_hi: u16,
    /// → `+0x38` bits 0–2.
    pub bits_38_a: u8,
    /// → `+0x38` bits 3–13.
    pub bits_38_b: u16,
    /// → `+0x38` bit 14.
    pub bits_38_c: u16,
    /// `+0x3C`.
    pub b_3c: u8,
    /// → `+0x40` bits 0, 1, 6–7 (byte bits 7, 6, 0–1). Byte bits 2–5 are 0 in the file; the game crate keeps the
    /// runtime land band (`+0x40` bits 2–5) there, and the writer masks them out.
    pub bits_40_lo: u8,
}

/// Fields of tile kind 2 / 4 (class `0x6EC160`, reader `0x6EC3C0`; legacy `0x449FD0`) after [`Building`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Kind2 {
    pub b_54: u8,
    pub b_44: u8,
    pub w_46: u16,
    pub v_48: u32,
    pub v_4c: u32,
    pub v_50: u32,
    /// `+0x56..+0x5B` (`0x6062F0`; the legacy reader reads the same 6 bytes field by field).
    pub rec_56: Rec6,
    pub b_5c: u8,
    pub b_5d: u8,
    pub w_5e: u16,
    pub b_60: u8,
    /// `+0x62`, `+0x64`, `+0x66`, `+0x68`, `+0x6A`, `+0x6C`, `+0x74`.
    pub w_62: [u16; 7],
    pub v_70: u32,
}

/// Fields of tile kinds 3 / 5 / 9 (class `0x626520`, reader `0x6267B0`; legacy `0x44AE90`) after
/// [`Building`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Kind3 {
    pub b_44: u8,
    pub w_4e: u16,
    pub w_54: u16,
    pub b_50: u8,
    pub b_51: u8,
    pub w_56: u16,
    pub b_52: u8,
    /// `+0x58`, `+0x5A`, `+0x5C`, `+0x5E`.
    pub w_58: [u16; 4],
    pub b_4c: u8,
    pub v_48: u32,
    /// `+0x64`, `+0x66`, `+0x68`.
    pub w_64: [u16; 3],
    pub v_60: u32,
}

/// An object in the lists of tile kinds 5 and 6: `u8 type` then, for type 12 (0x164-byte class `0x605EB0`) or
/// 13 (0x168-byte class `0x5FA0D0`), the object (virtual reader +0x14; legacy +0x20). Other types read
/// nothing. Type 12 is `Truck0C_ctor`, 13 `Car0D_ctor` (vehicles kept in the building). Objects are not
/// supported: not reachable with shipped data, every such list is empty in all 28 shipped files (also the
/// week-25 saves; run 47 V4 scan) and the port never adds to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct TileListItem {
    pub kind: u8,
}

/// What follows the [`TileBase`], by tile kind (class chosen by the block reader from `kind` and the two
/// header values `a`, `b`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum TileBody {
    /// Kind 0 with `b == 0` (0x30-byte class `0x710F10`, reader `0x7110A0`): `u8 +0x29; u8 +0x28;` three
    /// bytes packed into `+0x2C`. Most tiles of the map.
    Kind0 { b_29: u8, b_28: u8, bits_2c: [u8; 3] },
    /// Kind 0 with `b != 0` (0x34-byte class `0x6737A0`, reader `0x6738E0`): as `Kind0` plus a u16 packed
    /// into `+0x30`.
    /// `bits_30` is the object's `+0x30` as `TileKind0B_read` 0x6738E0 builds it (run 82 b): the junction index in bits
    /// 5..15 (5..18 on a Fan large city), the corner bits 2..4 and 0..1. The original layouts store the word packed
    /// into a u16 ([`junction_word_from_v1`]), the Fan V2 layout the u32 itself.
    Kind0B { b_29: u8, b_28: u8, bits_2c: [u8; 3], bits_30: u32 },
    /// Kind 1 (0x44-byte class `0x523FD0`).
    Kind1 { building: Building },
    /// Kind 2 (0x78-byte class `0x6EC160`).
    Kind2 { building: Building, k2: Kind2 },
    /// Kind 3 (`a == -1`: 0x6C-byte class `0x626520`; else 0x70-byte `0x6B7540`), and kind 9 with `a != -1`
    /// (`0x6B7540`).
    Kind3 { building: Building, k3: Kind3 },
    /// Kind 4 (0x7C-byte class `0x6FDDB0`): kind 2 plus `+0x78`, `+0x79`, `+0x7A`.
    Kind4 { building: Building, k2: Kind2, b_78: [u8; 3] },
    /// Kind 5 (0x8C-byte class `0x42BCA0`, reader `0x42BE60`): kind 3 plus an object list.
    Kind5 { building: Building, k3: Kind3, items: Vec<TileListItem> },
    /// Kind 6 (0x70-byte class `0x52C210`, reader `0x52C450`): `u16 +0x64, +0x66, +0x68; u32 +0x6C`; object
    /// list.
    Kind6 { building: Building, w_64: [u16; 3], v_6c: u32, items: Vec<TileListItem> },
    /// Kind 7 (0x50-byte class `0x55E740`, reader `0x55E810`): `u32 +0x44, +0x48, +0x4C`.
    Kind7 { building: Building, v_44: [u32; 3] },
    /// Kind 8 (0x48-byte class `0x6FD6B0`, reader `0x6FD790`): `u8 +0x44`.
    Kind8 { building: Building, b_44: u8 },
    /// Kind 9 with `a == -1` (0x70-byte class `0x58E880`, reader `0x58E970`): kind 3 plus `u32 +0x6C`.
    Kind9 { building: Building, k3: Kind3, v_6c: u32 },
    /// Kind 10 (0x48-byte class `0x5A89E0`): building fields only.
    Kind10 { building: Building },
    /// Kinds 12 and 13 (0x28-byte class `0x61ED70`): base fields only.
    Plain,
}

/// One map tile as stored: `u8 kind; i32 a; i32 b` then the class data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Tile {
    pub kind: u8,
    /// Stored as i32, kept as 16 bits by `Block_read` 0x54EE90: for a linked building part (kinds 3 / 9, class
    /// 0x6B7540) the column (x % 5) of its anchor tile inside the block (`TileLinked_set_anchor` 0x6B7A30 gets the
    /// block's tile `5 a + b`); -1 for every other tile (all 28 shipped files).
    pub a: i32,
    /// Stored as i32, kept as 16 bits: the anchor's row (y % 5) of a linked part (as `a`); for kind 0 a non-zero
    /// value (1 in the files) makes the junction class `0x6737A0` ([`TileBody::Kind0B`]); -1 for the other tiles.
    pub b: i32,
    pub base: TileBase,
    pub body: TileBody,
}

/// One city block (0x80-byte object, ctor `0x545890`); the loader sets `+0x70` = x, `+0x71` = y.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Block {
    /// `+0x68`, `+0x69`, `+0x6E`, `+0x6F` in read order.
    pub b_68: u8,
    pub b_69: u8,
    pub b_6e: u8,
    pub b_6f: u8,
    /// `+0x64`.
    pub v_64: u32,
    /// `+0x6A + g` (unaligned, one byte per gang): the gang's presence in the block (tiles held). [`GangBytes`]
    /// (run 82 w): eight wide in memory, four bytes in the original layouts.
    pub v_6a: super::objects::GangBytes,
    /// `+0x78`.
    pub b_78: u8,
    /// `+0x79` (unaligned u32).
    /// `+0x79 + g`: the protection level per gang ([`crate::save::objects::GangBytes`] since run 82 y).
    pub v_79: crate::save::objects::GangBytes,
    /// 25 tiles in file order; tile `k` (outer loop `i = k / 5`, inner `j = k % 5`) goes to the block's
    /// pointer slot `i + 5·j`; `Map_tile_at` 0x664D50 reads slot `5·(x % 5) + y % 5`, so `i` is the row (y) and
    /// `j` the column (x): row-major.
    pub tiles: Vec<Tile>,
}

/// Chunk 2.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct City {
    /// `srand` seed: the writer stores `rand_peek()` (docs/systems/rng.md).
    pub seed: u32,
    /// `G+0x86D4`.
    pub g_86d4: u32,
    /// `G+0x2C8`: blocks per row.
    pub blocks_w: u32,
    /// `G+0x2CC`: block rows.
    pub blocks_h: u32,
    /// `G+0x16F4`, `G+0x16E0`.
    pub g_16f4: u32,
    pub g_16e0: u32,
    /// `G+0x16D8`, `G+0x16D9`.
    pub g_16d8: u8,
    pub g_16d9: u8,
    /// `G+0x16DC`, `G+0x944`, `G+0x20C`.
    pub g_16dc: u32,
    pub g_944: u32,
    /// `G+0x20C + i`: gang i still plays (one byte per gang slot; [`super::objects::GangBytes`] since run 82 y).
    pub g_20c: super::objects::GangBytes,
    /// `G+0x16EC` (the scenario loader sets it to 1 after reading).
    pub g_16ec: u32,
    /// `G+0x2594`, `G+0x849C`, `G+0x84A0`.
    pub g_2594: u32,
    pub g_849c: u32,
    pub g_84a0: u32,
    /// `G+0x2598`: the power shares, 4 × i32 (one per gang; [`super::objects::GangTable`], run 82 y).
    pub g_2598: super::objects::GangTable<32>,
    /// i (0..4): `G+0x320 + 0x44·i` and `G+0x430 + 0x44·i` — the block column of vertical tram avenue i and the
    /// block row of horizontal tram avenue i (`+0x40` of the tram line objects at `G+0x2E0`, 0x44 bytes each; the
    /// vehicle router reads them, docs/systems/map.md), e.g. (4,4) (13,10) (26,22) (37,27). (Not per player.)
    pub per_player: [[u32; 2]; 4],
    /// Fan large city (run 82 c, docs/fan_large_city_step5.md): the tram avenues past the original's four (column,
    /// row of avenue 4, 5, …; 6 + 6 on Huge). Saved only in the V2 layout (`u32 n` + n pairs right after
    /// `per_player`); always empty in the original layouts.
    pub avenues_more: Vec<[u32; 2]>,
    /// `G+0x23F0 + 6·i`, [`RECS_23F0`] Pos records (tile x, y; sub-tile 0x30, 0x30; (−1, −1) unset): the civic
    /// buildings (police HQ, FBI, city hall, court, …) and the special blocks of the city plan, in the slot order of
    /// `sim::new_city::template::civic_records`.
    pub recs_23f0: Vec<Rec6>,
    /// `G+0x6F78`, [`SLOTS`] optional records (`u32` present flag each).
    pub slots: Vec<Option<Slot>>,
    /// `blocks_w × blocks_h` blocks, row by row (`G+0x00` pointer array). A [`Blocks`]: every mutable access
    /// marks the block (run 62 a: the tick's map re-reads only the marked blocks).
    pub blocks: Blocks,
    pub cart: Vec<CartAttack>,
}

/// The city's blocks: a `Vec<Block>` that notes every mutable access (run 62 a). Reading goes through `Deref` to
/// `[Block]`; writing only through [`IndexMut`](std::ops::IndexMut), [`Blocks::get_mut`], [`Blocks::iter_mut`] (and
/// `&mut Blocks` in a `for`), each of which marks the block(s) it hands out with a fresh version. `sim::map::Map`
/// keeps the version of each block it last copied the building bits of and re-reads only blocks whose version
/// moved, so it equals a full re-read by construction: a block's contents can change only through a marked access
/// (there is no `DerefMut`). Every instance (a new one, a clone, a parsed one) gets its own `id`, so a map synced
/// against one instance never trusts its versions for another.
#[derive(canonical::Encode)]
#[canonical(finish = Blocks::decoded)]
pub struct Blocks {
    v: Vec<Block>,
    /// version of each block (moved by each mutable access)
    #[canonical(skip)]
    ver: Vec<u64>,
    /// the last version handed out
    #[canonical(skip)]
    clock: u64,
    #[canonical(skip)]
    id: u64,
}

static BLOCKS_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Blocks {
    pub fn new(v: Vec<Block>) -> Blocks {
        let ver = vec![0; v.len()];
        Blocks { v, ver, clock: 0, id: BLOCKS_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
    }

    /// A multiplayer checkpoint read back: a new instance, as [`Blocks::new`] makes.
    fn decoded(&mut self) {
        *self = Blocks::new(std::mem::take(&mut self.v));
    }

    /// This instance's id (never 0, unique in the process).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The version of each block: a block whose version did not move since it was read has not been mutably
    /// accessed since.
    pub fn versions(&self) -> &[u64] {
        &self.ver
    }

    fn mark(&mut self, i: usize) {
        if let Some(x) = self.ver.get_mut(i) {
            self.clock += 1;
            *x = self.clock;
        }
    }

    fn mark_all(&mut self) {
        self.clock += 1;
        let c = self.clock;
        self.ver.iter_mut().for_each(|x| *x = c);
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Block> {
        self.mark(i);
        self.v.get_mut(i)
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Block> {
        self.mark_all();
        self.v.iter_mut()
    }

    pub fn push(&mut self, b: Block) {
        self.v.push(b);
        self.clock += 1;
        self.ver.push(self.clock);
    }

    pub fn into_vec(self) -> Vec<Block> {
        self.v
    }
}

impl Default for Blocks {
    fn default() -> Blocks {
        Blocks::new(Vec::new())
    }
}

impl From<Vec<Block>> for Blocks {
    fn from(v: Vec<Block>) -> Blocks {
        Blocks::new(v)
    }
}

impl FromIterator<Block> for Blocks {
    fn from_iter<I: IntoIterator<Item = Block>>(it: I) -> Blocks {
        Blocks::new(it.into_iter().collect())
    }
}

impl Clone for Blocks {
    /// A new instance (new id): maps synced against the original re-read it in full.
    fn clone(&self) -> Blocks {
        Blocks::new(self.v.clone())
    }
}

impl std::fmt::Debug for Blocks {
    /// As the `Vec<Block>` it was (the versions are bookkeeping, not data).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.v.fmt(f)
    }
}

impl PartialEq for Blocks {
    fn eq(&self, o: &Blocks) -> bool {
        self.v == o.v
    }
}

impl Eq for Blocks {}

impl std::ops::Deref for Blocks {
    type Target = [Block];
    fn deref(&self) -> &[Block] {
        &self.v
    }
}

impl std::ops::Index<usize> for Blocks {
    type Output = Block;
    fn index(&self, i: usize) -> &Block {
        &self.v[i]
    }
}

impl std::ops::IndexMut<usize> for Blocks {
    fn index_mut(&mut self, i: usize) -> &mut Block {
        self.mark(i);
        &mut self.v[i]
    }
}

impl<'a> IntoIterator for &'a Blocks {
    type Item = &'a Block;
    type IntoIter = std::slice::Iter<'a, Block>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.iter()
    }
}

impl<'a> IntoIterator for &'a mut Blocks {
    type Item = &'a mut Block;
    type IntoIter = std::slice::IterMut<'a, Block>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl City {
    pub fn block(&self, x: usize, y: usize) -> Option<&Block> {
        if x < self.blocks_w as usize && y < self.blocks_h as usize {
            self.blocks.get(y * self.blocks_w as usize + x)
        } else {
            None
        }
    }
}

fn arr<const N: usize>(c: &mut Cur) -> Result<[u8; N]> {
    Ok(c.take(N)?.try_into().unwrap())
}

/// `+0x30` of a junction tile from the original layouts' saved u16 (`TileKind0B_read` 0x6738E0): bits 0..10 the
/// junction index → bits 5..15, bits 11..13 → 2..4, bits 14..15 → 0..1.
pub const fn junction_word_from_v1(w: u16) -> u32 {
    let w = w as u32;
    (w & 0x7FF) << 5 | ((w >> 11) & 7) << 2 | (w >> 14)
}

/// The inverse of [`junction_word_from_v1`] (the original's writer): the index must fit 11 bits (every city that is
/// not large).
pub const fn junction_word_to_v1(r: u32) -> u16 {
    debug_assert!(r >> 16 == 0, "junction index past the original layouts' 11 bits (Fan V2 layout)");
    ((r >> 5) & 0x7FF | ((r >> 2) & 7) << 11 | (r & 3) << 14) as u16
}

fn slot(c: &mut Cur) -> Result<Slot> {
    let kind = c.u8()?;
    let (x, y) = (c.pos()?, c.pos()?);
    let packed_4 = c.u8()?;
    let mut pairs = [[0u8; 2]; 4];
    for p in &mut pairs {
        *p = arr::<2>(c)?;
    }
    Ok(Slot { kind, x, y, packed_4, pairs })
}

fn base(c: &mut Cur) -> Result<TileBase> {
    let b_7 = c.u8()?;
    let b_4 = c.pos()?;
    let b_5 = c.pos()?;
    let b_6 = c.u8()?;
    let sub_count = c.u32()?;
    let mut subs = Vec::new();
    // Negative counts read nothing (signed loop).
    for _ in 0..(sub_count as i32).max(0) {
        subs.push(TileSub {
            b_e: c.u8()?,
            b_10: c.u8()?,
            b_f: c.u8()?,
            w_c: c.u16()?,
            b_11: c.u8()?,
            kind: c.u8()?,
            pos: Rec6::read(c)?,
        });
        if subs.len() > c.d.len() {
            return Err(Error::Invalid("save chunk 2: tile sub-object count too large".into()));
        }
    }
    let b_8 = c.u8()?;
    let n = c.u8()? as usize;
    let path_words = c.u16s(n)?;
    let path_bytes = c.take(n)?.to_vec();
    Ok(TileBase {
        b_7,
        b_4,
        b_5,
        b_6,
        sub_count,
        subs,
        b_8,
        path_words,
        path_bytes,
        path_c: c.u16()?,
        path_e: c.u16()?,
        path_10: c.u16()?,
        path_12: c.u8()?,
    })
}

fn building(c: &mut Cur) -> Result<Building> {
    Ok(Building {
        bits_28: c.u8()?,
        b_34: c.u8()?,
        b_35: c.u8()?,
        bits_40_hi: c.u16()?,
        bits_38_a: c.u8()?,
        bits_38_b: c.u16()?,
        bits_38_c: c.u16()?,
        b_3c: c.u8()?,
        bits_40_lo: c.u8()?,
    })
}

fn kind2(c: &mut Cur) -> Result<Kind2> {
    let b_54 = c.u8()?;
    let b_44 = c.u8()?;
    let w_46 = c.u16()?;
    let v_48 = c.u32()?;
    let v_4c = c.u32()?;
    let v_50 = c.u32()?;
    let rec_56 = Rec6::read(c)?;
    let b_5c = c.u8()?;
    let b_5d = c.u8()?;
    let w_5e = c.u16()?;
    let b_60 = c.u8()?;
    let mut w_62 = [0u16; 7];
    for w in &mut w_62 {
        *w = c.u16()?;
    }
    let v_70 = c.u32()?;
    Ok(Kind2 { b_54, b_44, w_46, v_48, v_4c, v_50, rec_56, b_5c, b_5d, w_5e, b_60, w_62, v_70 })
}

fn kind3(c: &mut Cur) -> Result<Kind3> {
    let b_44 = c.u8()?;
    let w_4e = c.u16()?;
    let w_54 = c.u16()?;
    let b_50 = c.u8()?;
    let b_51 = c.u8()?;
    let w_56 = c.u16()?;
    let b_52 = c.u8()?;
    let w_58 = [c.u16()?, c.u16()?, c.u16()?, c.u16()?];
    let b_4c = c.u8()?;
    let v_48 = c.u32()?;
    let w_64 = [c.u16()?, c.u16()?, c.u16()?];
    let v_60 = c.u32()?;
    Ok(Kind3 { b_44, w_4e, w_54, b_50, b_51, w_56, b_52, w_58, b_4c, v_48, w_64, v_60 })
}

fn tile_list(c: &mut Cur) -> Result<Vec<TileListItem>> {
    let n = c.u32()? as i32;
    let mut out = Vec::new();
    for _ in 0..n.max(0) {
        let kind = c.u8()?;
        if kind == 12 || kind == 13 {
            return Err(Error::Invalid(format!("save chunk 2: tile list object of type {kind} (layout unknown)")));
        }
        out.push(TileListItem { kind });
        if out.len() > c.d.len() {
            return Err(Error::Invalid("save chunk 2: tile list too long".into()));
        }
    }
    Ok(out)
}

fn tile(c: &mut Cur, _layout: Layout) -> Result<Tile> {
    let kind = c.u8()?;
    let a = c.u32()? as i32;
    let b = c.u32()? as i32;
    // The class is chosen from the 16-bit values the game keeps.
    let (a16, b16) = (a as i16, b as i16);
    let base = base(c)?;
    let body = match kind {
        0 => {
            let b_29 = c.u8()?;
            let b_28 = c.u8()?;
            let bits_2c = arr::<3>(c)?;
            if b16 == 0 {
                TileBody::Kind0 { b_29, b_28, bits_2c }
            } else {
                TileBody::Kind0B { b_29, b_28, bits_2c, bits_30: if super::wide() { c.u32()? } else { junction_word_from_v1(c.u16()?) } }
            }
        }
        1 => TileBody::Kind1 { building: building(c)? },
        2 => TileBody::Kind2 { building: building(c)?, k2: kind2(c)? },
        3 => TileBody::Kind3 { building: building(c)?, k3: kind3(c)? },
        4 => TileBody::Kind4 { building: building(c)?, k2: kind2(c)?, b_78: arr::<3>(c)? },
        5 => TileBody::Kind5 { building: building(c)?, k3: kind3(c)?, items: tile_list(c)? },
        6 => {
            let building = building(c)?;
            let w_64 = [c.u16()?, c.u16()?, c.u16()?];
            let v_6c = c.u32()?;
            TileBody::Kind6 { building, w_64, v_6c, items: tile_list(c)? }
        }
        7 => TileBody::Kind7 { building: building(c)?, v_44: [c.u32()?, c.u32()?, c.u32()?] },
        8 => TileBody::Kind8 { building: building(c)?, b_44: c.u8()? },
        9 if a16 == -1 => TileBody::Kind9 { building: building(c)?, k3: kind3(c)?, v_6c: c.u32()? },
        9 => TileBody::Kind3 { building: building(c)?, k3: kind3(c)? },
        10 => TileBody::Kind10 { building: building(c)? },
        12 | 13 => TileBody::Plain,
        // 11 and > 13: the block reader fails.
        k => return Err(Error::Invalid(format!("save chunk 2: tile kind {k} at byte {}", c.p - 9))),
    };
    Ok(Tile { kind, a, b, base, body })
}

fn block(c: &mut Cur, layout: Layout) -> Result<Block> {
    let b_68 = c.u8()?;
    let b_69 = c.u8()?;
    let b_6e = c.u8()?;
    let b_6f = c.u8()?;
    let v_64 = c.u32()?;
    let v_6a = gang_bytes(c)?;
    let b_78 = c.u8()?;
    let v_79 = gang_bytes(c)?;
    let tiles = (0..25).map(|_| tile(c, layout)).collect::<Result<_>>()?;
    Ok(Block { b_68, b_69, b_6e, b_6f, v_64, v_6a, b_78, v_79, tiles })
}

fn cart(c: &mut Cur) -> Result<CartAttack> {
    let counts = arr::<4>(c)?;
    let mut lists: [Vec<[u8; 4]>; 4] = Default::default();
    for (l, &n) in lists.iter_mut().zip(&counts) {
        *l = (0..n).map(|_| arr::<4>(c)).collect::<Result<_>>()?;
    }
    Ok(CartAttack { lists })
}

/// One byte per gang ([`super::gang_width`] of them; run 82 y).
fn gang_bytes(c: &mut Cur) -> Result<super::objects::GangBytes> {
    let n = super::gang_width();
    let mut o = [0u8; super::objects::MAX_GANGS];
    o[..n].copy_from_slice(c.take(n)?);
    Ok(super::objects::GangBytes(o))
}

pub fn parse(data: &[u8], layout: Layout) -> Result<City> {
    let mut c = Cur::new(data, "save chunk 2");
    let seed = c.u32()?;
    let g_86d4 = c.u32()?;
    let blocks_w = c.u32()?;
    let blocks_h = c.u32()?;
    let g_16f4 = c.u32()?;
    let g_16e0 = c.u32()?;
    let g_16d8 = c.u8()?;
    let g_16d9 = c.u8()?;
    let g_16dc = c.u32()?;
    let g_944 = c.u32()?;
    let g_20c = super::objects::GangBytes::from_le_bytes::<8>({
        let mut b = [0u8; 8];
        b[..super::gang_width()].copy_from_slice(c.take(super::gang_width())?);
        b
    });
    let g_16ec = c.u32()?;
    let g_2594 = c.u32()?;
    let g_849c = c.u32()?;
    let g_84a0 = c.u32()?;
    let g_2598 = super::objects::GangTable::from_slice(c.take(4 * super::gang_width())?);
    let mut per_player = [[0u32; 2]; 4];
    for p in &mut per_player {
        *p = [c.u32()?, c.u32()?];
    }
    // Fan V2 (run 82 c): the avenues past the fourth
    let avenues_more = if super::wide() {
        let n = c.count32()?;
        (0..n).map(|_| Ok([c.u32()?, c.u32()?])).collect::<Result<_>>()?
    } else {
        Vec::new()
    };
    let recs_23f0 = (0..RECS_23F0).map(|_| Rec6::read(&mut c)).collect::<Result<_>>()?;
    // Fan V2 (run 82 b): `u32 n` slots, (w + 1)(h + 1) of a large city; the original layouts' fixed 0x549
    let nslots = if super::wide() { c.count32()? } else { SLOTS };
    let slots = (0..nslots)
        .map(|_| if c.u32()? != 0 { slot(&mut c).map(Some) } else { Ok(None) })
        .collect::<Result<_>>()?;
    let nblocks = (blocks_w as usize).checked_mul(blocks_h as usize).filter(|&n| n <= data.len() / 25);
    let nblocks = nblocks.ok_or_else(|| Error::Invalid(format!("save chunk 2: {blocks_w}x{blocks_h} blocks")))?;
    let blocks = (0..nblocks).map(|_| block(&mut c, layout)).collect::<Result<_>>()?;
    let n = c.count32()?;
    let cart = (0..n).map(|_| cart(&mut c)).collect::<Result<_>>()?;
    super::finish(&c, 2)?;
    Ok(City {
        seed,
        g_86d4,
        blocks_w,
        blocks_h,
        g_16f4,
        g_16e0,
        g_16d8,
        g_16d9,
        g_16dc,
        g_944,
        g_20c,
        g_16ec,
        g_2594,
        g_849c,
        g_84a0,
        g_2598,
        per_player,
        avenues_more,
        recs_23f0,
        slots,
        blocks,
        cart,
    })
}

#[cfg(test)]
mod blocks_tests {
    use super::*;

    fn block(b_68: u8) -> Block {
        Block { b_68, b_69: 0, b_6e: 0, b_6f: 0, v_64: 0, v_6a: crate::save::objects::GangBytes::ZERO, b_78: 0, v_79: crate::save::objects::GangBytes::ZERO, tiles: vec![] }
    }

    /// Run 62 a: every mutable way into [`Blocks`] moves the version of the block(s) it hands out; reads do not;
    /// a clone is a new instance; Debug / PartialEq see only the blocks.
    #[test]
    fn versions_move_on_mutable_access() {
        let mut b: Blocks = (0..4).map(block).collect();
        let v0 = b.versions().to_vec();
        let _ = (&b[1], b.get(2), b.iter().count(), b.len());
        assert_eq!(b.versions(), v0);
        b[1].b_68 = 9;
        assert_ne!(b.versions()[1], v0[1]);
        assert_eq!((b.versions()[0], b.versions()[2], b.versions()[3]), (v0[0], v0[2], v0[3]));
        let v1 = b.versions().to_vec();
        let _ = b.get_mut(3);
        assert_ne!(b.versions()[3], v1[3]);
        let v2 = b.versions().to_vec();
        for x in &mut b {
            x.v_64 = 1;
        }
        assert!(b.versions().iter().zip(&v2).all(|(a, o)| a != o));
        let v3 = b.versions().to_vec();
        b.iter_mut().next();
        assert!(b.versions().iter().zip(&v3).all(|(a, o)| a != o));
        let c = b.clone();
        assert_ne!(c.id(), b.id());
        assert_eq!(c, b);
        let v: Vec<Block> = b.clone().into_vec();
        assert_eq!(format!("{b:?}"), format!("{v:?}"));
    }
}
