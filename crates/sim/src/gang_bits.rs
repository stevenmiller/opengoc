// SPDX-License-Identifier: GPL-3.0-or-later
//! Packed per-gang bits of gangs 4..7 (run 82 z, Fan "up to 8 gangs"; docs/fan_eight_gangs.md "Run 82 z").
//!
//! The original packs a few per-gang facts into four bits (or four 2-bit / 4-bit fields) of a record:
//!
//! - building `+0x28` bits 0..3: gang g knows the building (`Tile_gang_knows` 0x5256A0, `Tile_set_gang_bit` 0x5256E0);
//! - building `+0x3C`: a 2-bit attack counter per gang (`Tile_attack_counter_bump` 0x529000);
//! - building `+0x40` bits 8..23 (`bits_40_hi`): a 4-bit "known" nibble per gang (virtuals `+0xA0` / `+0xA4`);
//! - hood `+0x84` bits 8..11: gang g knows the hood (`HoodBase_mark_known` 0x4615A0);
//! - hood `+0xA8`: a 2-bit attack counter per gang (the rule of 0x529000);
//! - officer `+0x90` bits 0..3: on gang g's payroll (police / detectives); FBI agents: in gang g's territory bits
//!   0..3, the last check 4..7, 4-bit cool-down counters 8..23 (`Fbi_agent_cool_down` 0x429750);
//! - actor `+0x51`: the gang of each of the four seen-list slots, 2 bits each (`Actor_on_message` 0x5A3C90).
//!
//! Those layouts stay exactly the original's. In a game of more than four gangs the facts of gangs 4..7 live here,
//! beside the records ([`WideBits`], `World::wide_bits`): every map stays empty in a game of up to four gangs, so
//! nothing here changes such a game (Legacy, every 4-gang Fan game). A writer of gang g touches this store only when
//! `4 <= g < World::gang_bytes()` ([`is_wide`]); a gang index past the gangs in play (the GX9 breakaway gang 4 of a
//! 4-gang game) keeps the original's behaviour at each site. Saved in the Fan V2 save's Fan block ([`fan_records`],
//! tag [`TAG_WIDE_BITS`]); the seen-list tags are not saved (neither are the original's `+0x51`).

use std::collections::BTreeMap;

use crate::gang_slots::{MAX_GANGS, ORIGINAL_GANGS};
use crate::world::{ObjId, World};

/// The Fan block record of [`WideBits`] (run 82 z).
pub const TAG_WIDE_BITS: u8 = 0x21;

/// The facts of gangs 4..7 (bit / field `g - 4`); see the module documentation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct WideBits {
    /// Building `+0x28`: bit `g - 4` = gang g knows the building. Key [`tile_key`].
    pub tile_known: BTreeMap<u32, u8>,
    /// Building `+0x3C`: the 2-bit attack counter of gang g at bits `2 (g - 4)`.
    pub tile_attack: BTreeMap<u32, u8>,
    /// Building `+0x40` bits 8..23: the "known" nibble of gang g at bits `4 (g - 4)`.
    pub tile_nibble: BTreeMap<u32, u16>,
    /// Hood `+0x84` bits 8..11: bit `g - 4` = gang g knows the hood.
    pub hood_known: BTreeMap<ObjId, u8>,
    /// Hood `+0xA8`: the 2-bit attack counter of gang g at bits `2 (g - 4)`.
    pub hood_attack: BTreeMap<ObjId, u8>,
    /// Officer `+0x90` bits 0..3 (police, detectives: payroll; FBI agents: in the gang's territory): bit `g - 4`.
    pub officer_bits: BTreeMap<ObjId, u8>,
    /// FBI agent `+0x90` bits 4..7 (the last check): bit `g - 4`.
    pub fbi_last: BTreeMap<ObjId, u8>,
    /// FBI agent `+0x90` bits 8..23 (cool-down counters): the counter of gang g at bits `4 (g - 4)`.
    pub fbi_counters: BTreeMap<ObjId, u16>,
    /// Actor `+0x51`: bit n = the gang of seen-list slot n is 4 more than its 2-bit tag. Not saved.
    pub seen_tags: BTreeMap<ObjId, u8>,
    /// Actor `+0x24` bits 20..23 (`Actor_set_flag20` 0x5A4780: he tipped the police about gang g; saved actor bit
    /// byte 8 bits 0..3): bit `g - 4` (run 82 ab).
    pub tipped: BTreeMap<ObjId, u8>,
}

impl WideBits {
    /// Nothing held (every game of up to four gangs).
    pub fn is_empty(&self) -> bool {
        self.tile_known.is_empty()
            && self.tile_attack.is_empty()
            && self.tile_nibble.is_empty()
            && self.hood_known.is_empty()
            && self.hood_attack.is_empty()
            && self.officer_bits.is_empty()
            && self.fbi_last.is_empty()
            && self.fbi_counters.is_empty()
            && self.seen_tags.is_empty()
            && self.tipped.is_empty()
    }
}

/// Gang `g` is one of gangs 4..7 in play (`4 <= g < World::gang_bytes()`; never in a game of up to four gangs).
pub fn is_wide(w: &World, g: usize) -> bool {
    g >= ORIGINAL_GANGS && g < w.gang_bytes().min(MAX_GANGS)
}

/// The key of tile `k` of block `bi`.
pub fn tile_key(bi: usize, k: usize) -> u32 {
    (bi as u32) << 5 | k as u32
}

fn set_bits<K: Ord, V: Copy + Default + PartialEq>(m: &mut BTreeMap<K, V>, key: K, f: impl FnOnce(V) -> V) {
    let old = m.get(&key).copied().unwrap_or_default();
    let new = f(old);
    if new == V::default() {
        m.remove(&key);
    } else {
        m.insert(key, new);
    }
}

/// Mask of the wide gangs in play (bit `g - 4` for every g in `4..gang_bytes`).
pub fn wide_mask(w: &World) -> u8 {
    let n = w.gang_bytes().min(MAX_GANGS).saturating_sub(ORIGINAL_GANGS);
    ((1u16 << n) - 1) as u8
}

// --- building +0x28 -----------------------------------------------------------------------------------------

/// Building `+0x28` bit g for a wide gang g (false otherwise).
pub fn tile_knows(w: &World, bi: usize, k: usize, g: usize) -> bool {
    g >= ORIGINAL_GANGS && g < MAX_GANGS && w.wide_bits.tile_known.get(&tile_key(bi, k)).is_some_and(|b| b >> (g - 4) & 1 != 0)
}

/// Sets building `+0x28` bit g for a wide gang g (nothing otherwise).
pub fn tile_mark(w: &mut World, bi: usize, k: usize, g: usize) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.tile_known, tile_key(bi, k), |b| b | 1 << (g - 4));
    }
}

/// Clears building `+0x28` bit g for a wide gang g (nothing otherwise).
pub fn tile_forget(w: &mut World, bi: usize, k: usize, g: usize) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.tile_known, tile_key(bi, k), |b| b & !(1 << (g - 4)));
    }
}

/// `+0x28 &= 0xF0`: no wide gang knows the building.
pub fn tile_forget_all(w: &mut World, bi: usize, k: usize) {
    if !w.wide_bits.tile_known.is_empty() {
        w.wide_bits.tile_known.remove(&tile_key(bi, k));
    }
}

/// `+0x28 |= 0x0F`: every wide gang in play knows the building.
pub fn tile_know_all(w: &mut World, bi: usize, k: usize) {
    let m = wide_mask(w);
    if m != 0 {
        set_bits(&mut w.wide_bits.tile_known, tile_key(bi, k), |b| b | m);
    }
}

/// A new building record on the tile (`bits_28`, `+0x3C`, `bits_40_hi` = 0): the tile's wide bits go.
pub fn tile_reset(w: &mut World, bi: usize, k: usize) {
    let key = tile_key(bi, k);
    let b = &mut w.wide_bits;
    if !(b.tile_known.is_empty() && b.tile_attack.is_empty() && b.tile_nibble.is_empty()) {
        b.tile_known.remove(&key);
        b.tile_attack.remove(&key);
        b.tile_nibble.remove(&key);
    }
}

/// `Tile_gang_knows` 0x5256A0(g) of the building of tile `k` of block `bi` whose `+0x28` byte is `bits28`: bit g
/// for gangs 0..3, [`tile_knows`] for gangs 4..7 (false past them, as the original's "bits 0..3 only").
pub fn knows(w: &World, bi: usize, k: usize, bits28: u8, g: usize) -> bool {
    if g < ORIGINAL_GANGS {
        bits28 >> g & 1 != 0
    } else {
        tile_knows(w, bi, k, g)
    }
}

/// [`knows`] at map tile (x, y) (no linked-part forwarding; false off the map or without a building).
pub fn knows_at(w: &World, x: i32, y: i32, g: usize) -> bool {
    let Some((bi, k)) = crate::building_window::tile_index(w, x as i16, y as i16) else { return false };
    let Some(b) = crate::buildings::building(&w.game.city.blocks[bi].tiles[k].body) else { return false };
    knows(w, bi, k, b.bits_28, g)
}

/// [`tile_mark`] at map tile (x, y) (a building only).
pub fn mark_at(w: &mut World, x: i32, y: i32, g: usize) {
    let Some((bi, k)) = crate::building_window::tile_index(w, x as i16, y as i16) else { return };
    if crate::buildings::building(&w.game.city.blocks[bi].tiles[k].body).is_some() {
        tile_mark(w, bi, k, g);
    }
}

// --- building +0x3C, hood +0xA8 -------------------------------------------------------------------------------

/// The rule of 0x529000 on a 2-bit counter at bits `2 i`: 0 → 1, any other value → 3.
fn bump2(v: u8, i: usize) -> u8 {
    let s = 2 * i;
    v | (if (v >> s) & 3 == 0 { 1 } else { 3 }) << s
}

/// `Tile_attack_counter_bump` 0x529000 for a wide gang g (nothing otherwise).
pub fn tile_attack_bump(w: &mut World, bi: usize, k: usize, g: usize) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.tile_attack, tile_key(bi, k), |v| bump2(v, g - 4));
    }
}

/// `+0x3C = 0`: the wide gangs' attack counters of the building go.
pub fn tile_attack_clear(w: &mut World, bi: usize, k: usize) {
    if !w.wide_bits.tile_attack.is_empty() {
        w.wide_bits.tile_attack.remove(&tile_key(bi, k));
    }
}

/// The attack counter of a wide gang g (0..3; 0 otherwise). `Tile_gang_bits` 0x528FB0 for gangs 4..7 (shifted
/// down: the original's unshifted value, bug GA10, has no meaning past bit 7).
pub fn tile_attack(w: &World, bi: usize, k: usize, g: usize) -> u8 {
    if !(ORIGINAL_GANGS..MAX_GANGS).contains(&g) {
        return 0;
    }
    w.wide_bits.tile_attack.get(&tile_key(bi, k)).map_or(0, |v| (v >> (2 * (g - 4))) & 3)
}

/// The rule of 0x529000 on hood `+0xA8` for a wide gang g (nothing otherwise).
pub fn hood_attack_bump(w: &mut World, id: ObjId, g: usize) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.hood_attack, id, |v| bump2(v, g - 4));
    }
}

// --- building +0x40 bits 8..23 --------------------------------------------------------------------------------

/// Virtual `+0xA0(g)` for a wide gang g (0 otherwise).
pub fn tile_nibble(w: &World, bi: usize, k: usize, g: usize) -> u8 {
    if !(ORIGINAL_GANGS..MAX_GANGS).contains(&g) {
        return 0;
    }
    w.wide_bits.tile_nibble.get(&tile_key(bi, k)).map_or(0, |v| ((v >> (4 * (g - 4))) & 0xF) as u8)
}

/// Virtual `+0xA4(g, v)` for a wide gang g (v at most 4; nothing otherwise).
pub fn set_tile_nibble(w: &mut World, bi: usize, k: usize, g: usize, v: u8) {
    if is_wide(w, g) {
        let s = 4 * (g - 4);
        set_bits(&mut w.wide_bits.tile_nibble, tile_key(bi, k), |o| (o & !(0xF << s)) | (u16::from(v.min(4)) << s));
    }
}

/// `bits_40_hi = 0`: every wide gang's nibble of the building goes.
pub fn tile_nibbles_clear(w: &mut World, bi: usize, k: usize) {
    if !w.wide_bits.tile_nibble.is_empty() {
        w.wide_bits.tile_nibble.remove(&tile_key(bi, k));
    }
}

// --- hood +0x84 bits 8..11 ------------------------------------------------------------------------------------

/// `Actor_set_flag20` 0x5A4780(g) (`+0x24 |= 0x100000 << g`: he tipped the police about gang g) for a wide gang g
/// (nothing otherwise; run 82 ab).
pub fn tip_mark(w: &mut World, id: ObjId, g: usize) {
    if is_wide(w, g) {
        *w.wide_bits.tipped.entry(id).or_default() |= 1 << (g - ORIGINAL_GANGS);
    }
}

/// Actor `+0x24` bit `20 + g` (0x5A4720: he tipped the police about gang g): saved byte 8 bit g for gangs 0..3, the
/// side store for gangs 4..7.
pub fn tipped(w: &World, id: ObjId, g: usize) -> bool {
    if g < ORIGINAL_GANGS {
        w.obj(id).data.actor().and_then(|a| a.bits_24.0.get(8).copied()).is_some_and(|b| b & (1 << g) != 0)
    } else {
        g < MAX_GANGS && w.wide_bits.tipped.get(&id).is_some_and(|b| b >> (g - ORIGINAL_GANGS) & 1 != 0)
    }
}

/// Hood `+0x84` bit `8 + g` for a wide gang g (false otherwise).
pub fn hood_knows(w: &World, id: ObjId, g: usize) -> bool {
    (ORIGINAL_GANGS..MAX_GANGS).contains(&g) && w.wide_bits.hood_known.get(&id).is_some_and(|b| b >> (g - 4) & 1 != 0)
}

/// `HoodBase_mark_known` 0x4615A0(g) for a wide gang g (nothing otherwise).
pub fn hood_mark(w: &mut World, id: ObjId, g: usize) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.hood_known, id, |b| b | 1 << (g - 4));
    }
}

/// `+0x84 |= 0xF00`: every wide gang in play knows the hood.
pub fn hood_know_all(w: &mut World, id: ObjId) {
    let m = wide_mask(w);
    if m != 0 {
        set_bits(&mut w.wide_bits.hood_known, id, |b| b | m);
    }
}

/// `+0x84 &= ~0xF00` (or any write that clears bits 8..11): no wide gang knows the hood.
pub fn hood_forget_all(w: &mut World, id: ObjId) {
    if !w.wide_bits.hood_known.is_empty() {
        w.wide_bits.hood_known.remove(&id);
    }
}

/// The known-by mask of the hood over every gang in play: bits 0..3 from `+0x84` bits 8..11, bits 4..7 here.
pub fn hood_known_mask(w: &World, id: ObjId) -> u8 {
    let lo = w.obj(id).data.hood_base().map_or(0, |h| ((h.flags >> 8) & 0xF) as u8);
    lo | w.wide_bits.hood_known.get(&id).copied().unwrap_or(0) << 4
}

// --- officer +0x90 --------------------------------------------------------------------------------------------

/// Officer `+0x90` bit g (payroll; FBI: in the gang's territory) for a wide gang g (false otherwise).
pub fn officer_bit(w: &World, id: ObjId, g: usize) -> bool {
    (ORIGINAL_GANGS..MAX_GANGS).contains(&g) && w.wide_bits.officer_bits.get(&id).is_some_and(|b| b >> (g - 4) & 1 != 0)
}

/// Sets / clears officer `+0x90` bit g for a wide gang g (nothing otherwise).
pub fn set_officer_bit(w: &mut World, id: ObjId, g: usize, on: bool) {
    if is_wide(w, g) {
        set_bits(&mut w.wide_bits.officer_bits, id, |b| if on { b | 1 << (g - 4) } else { b & !(1 << (g - 4)) });
    }
}

/// Officer `+0x90` bit g: bits 0..3 of the record for gangs 0..3, [`officer_bit`] for gangs 4..7.
pub fn officer_has(w: &World, id: ObjId, g: usize) -> bool {
    if g < ORIGINAL_GANGS {
        crate::patrol::officer::bits_90(w, id) >> g & 1 != 0
    } else {
        officer_bit(w, id, g)
    }
}

/// The payroll / territory mask of the officer over every gang in play: bits 0..3 from `+0x90`, 4..7 here.
pub fn officer_mask(w: &World, id: ObjId) -> u8 {
    (crate::patrol::officer::bits_90(w, id) & 0xF) as u8 | w.wide_bits.officer_bits.get(&id).copied().unwrap_or(0) << 4
}

/// `Fbi_agent_cool_down` 0x429750 for the wide gangs (after the original's four, which [`crate::patrol::fbi::cool_down`]
/// does on `+0x90`): counter of gang g = 10 when the territory bit and the last-check bit are both set, else down to 0;
/// then the territory bits become the last-check bits and are cleared. Nothing in a game of up to four gangs.
pub fn fbi_cool_down(w: &mut World, id: ObjId) {
    let b = &mut w.wide_bits;
    if b.officer_bits.is_empty() && b.fbi_last.is_empty() && b.fbi_counters.is_empty() {
        return;
    }
    let now = b.officer_bits.get(&id).copied().unwrap_or(0);
    let last = b.fbi_last.get(&id).copied().unwrap_or(0);
    let mut c = b.fbi_counters.get(&id).copied().unwrap_or(0);
    for i in 0..4 {
        let s = 4 * i;
        let n = (c >> s) & 0xF;
        if now >> i & 1 != 0 && last >> i & 1 != 0 {
            c = (c & !(0xF << s)) | (0xA << s);
        } else if n != 0 {
            c = (c & !(0xF << s)) | ((n - 1) << s);
        }
    }
    set_bits(&mut b.fbi_counters, id, |_| c);
    set_bits(&mut b.fbi_last, id, |_| now);
    b.officer_bits.remove(&id);
}

/// The FBI agent's cool-down counter of a wide gang g (0 otherwise).
pub fn fbi_counter(w: &World, id: ObjId, g: usize) -> u8 {
    if !(ORIGINAL_GANGS..MAX_GANGS).contains(&g) {
        return 0;
    }
    w.wide_bits.fbi_counters.get(&id).map_or(0, |c| ((c >> (4 * (g - 4))) & 0xF) as u8)
}

// --- actor +0x51 ----------------------------------------------------------------------------------------------

/// The 4-bit "plus 4" bits of the actor's seen-list tags (bit n for slot n).
pub fn seen_tags_hi(w: &World, id: ObjId) -> u8 {
    w.wide_bits.seen_tags.get(&id).copied().unwrap_or(0)
}

/// Writes the "plus 4" bits of the actor's seen-list tags (0 = absent).
pub fn set_seen_tags_hi(w: &mut World, id: ObjId, v: u8) {
    set_bits(&mut w.wide_bits.seen_tags, id, |_| v & 0xF);
}

/// [`crate::fix_refs_people::seen_tags_remove`] on the one-bit-per-slot "plus 4" bits: the bits above `i` move down
/// one slot, those below stay; the top slot's bit is kept as it was only for `i = 3`.
pub fn seen_hi_remove(hi: u8, i: usize) -> u8 {
    match i {
        0 => hi >> 1,
        1 => (hi & 0xC) >> 1 | hi & 1,
        2 => (hi & 0x8) >> 1 | hi & 3,
        3 => hi & 7,
        _ => hi,
    }
}

// --- save -----------------------------------------------------------------------------------------------------

/// Objects that left the game drop their bits (before a save; the record keys hoods by game id).
fn live_id(w: &World, id: ObjId) -> Option<u32> {
    if w.is_removed(id) {
        return None;
    }
    w.obj(id).data.game_id().filter(|&g| g != 0)
}

/// The Fan block record of [`WideBits`] (`None` when empty, so a game of up to four gangs saves as before):
/// `u32 count, {u32 key, u8 value}` for the tile bits, `u32 count, {u32 key, u8}` the attack counters, `u32 count,
/// {u32 key, u16}` the nibbles, then four lists keyed by game id: hood known (u8), hood attack (u8), officer bits
/// (u8), FBI last check (u8), FBI counters (u16); then (run 82 ab) `u32 count, {u32 game id, u8}` the tip marks.
pub fn fan_records(w: &World) -> Option<Vec<u8>> {
    let b = &w.wide_bits;
    let any = !(b.tile_known.is_empty()
        && b.tile_attack.is_empty()
        && b.tile_nibble.is_empty()
        && b.hood_known.is_empty()
        && b.hood_attack.is_empty()
        && b.officer_bits.is_empty()
        && b.fbi_last.is_empty()
        && b.fbi_counters.is_empty()
        && b.tipped.is_empty());
    if !any {
        return None;
    }
    let mut d = Vec::new();
    fn tiles<V: Copy>(d: &mut Vec<u8>, m: &BTreeMap<u32, V>, put: impl Fn(&mut Vec<u8>, V)) {
        d.extend_from_slice(&(m.len() as u32).to_le_bytes());
        for (&k, &v) in m {
            d.extend_from_slice(&k.to_le_bytes());
            put(d, v);
        }
    }
    let u8_ = |d: &mut Vec<u8>, v: u8| d.push(v);
    let u16_ = |d: &mut Vec<u8>, v: u16| d.extend_from_slice(&v.to_le_bytes());
    tiles(&mut d, &b.tile_known, u8_);
    tiles(&mut d, &b.tile_attack, u8_);
    tiles(&mut d, &b.tile_nibble, u16_);
    let objs = |d: &mut Vec<u8>, m: &BTreeMap<ObjId, u8>| {
        let l: Vec<(u32, u8)> = m.iter().filter_map(|(&id, &v)| live_id(w, id).map(|g| (g, v))).collect();
        d.extend_from_slice(&(l.len() as u32).to_le_bytes());
        for (g, v) in l {
            d.extend_from_slice(&g.to_le_bytes());
            d.push(v);
        }
    };
    objs(&mut d, &b.hood_known);
    objs(&mut d, &b.hood_attack);
    objs(&mut d, &b.officer_bits);
    objs(&mut d, &b.fbi_last);
    let l: Vec<(u32, u16)> = b.fbi_counters.iter().filter_map(|(&id, &v)| live_id(w, id).map(|g| (g, v))).collect();
    d.extend_from_slice(&(l.len() as u32).to_le_bytes());
    for (g, v) in l {
        d.extend_from_slice(&g.to_le_bytes());
        d.extend_from_slice(&v.to_le_bytes());
    }
    // run 82 ab: the tip marks (a list of its own at the end; a record of run 82 z ends before it)
    objs(&mut d, &b.tipped);
    let mut out = vec![TAG_WIDE_BITS];
    out.extend_from_slice(&(d.len() as u32).to_le_bytes());
    out.extend_from_slice(&d);
    Some(out)
}

/// Reads [`fan_records`] from a save's Fan block into the World (other records skipped).
pub fn load_fan_records(w: &mut World, b: &[u8]) {
    let mut p = 0usize;
    while p + 5 <= b.len() {
        let tag = b[p];
        let n = u32::from_le_bytes(b[p + 1..p + 5].try_into().unwrap()) as usize;
        let Some(d) = b.get(p + 5..p + 5 + n) else { return };
        p += 5 + n;
        if tag == TAG_WIDE_BITS {
            if let Some(v) = parse(w, d) {
                w.wide_bits = v;
            }
        }
    }
}

fn parse(w: &World, d: &[u8]) -> Option<WideBits> {
    let mut q = 0usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = d.get(q..q + n)?;
        q += n;
        Some(s)
    };
    let u32_ = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    let mut v = WideBits::default();
    for m in [&mut v.tile_known, &mut v.tile_attack] {
        for _ in 0..u32_(take(4)?) {
            let s = take(5)?;
            m.insert(u32_(s), s[4]);
        }
    }
    for _ in 0..u32_(take(4)?) {
        let s = take(6)?;
        v.tile_nibble.insert(u32_(s), u16::from_le_bytes([s[4], s[5]]));
    }
    for m in [&mut v.hood_known, &mut v.hood_attack, &mut v.officer_bits, &mut v.fbi_last] {
        for _ in 0..u32_(take(4)?) {
            let s = take(5)?;
            if let Some(id) = w.lookup(u32_(s)) {
                m.insert(id, s[4]);
            }
        }
    }
    for _ in 0..u32_(take(4)?) {
        let s = take(6)?;
        if let Some(id) = w.lookup(u32_(s)) {
            v.fbi_counters.insert(id, u16::from_le_bytes([s[4], s[5]]));
        }
    }
    // the tip marks (run 82 ab; absent in a record of run 82 z)
    if let Some(n) = take(4) {
        for _ in 0..u32_(n) {
            let s = take(5)?;
            if let Some(id) = w.lookup(u32_(s)) {
                v.tipped.insert(id, s[4]);
            }
        }
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seen_hi_follows_the_tags() {
        // the 2-bit tags' removal on a value whose slots hold 0..3 = the one-bit removal on each bit
        for hi in 0..16u8 {
            for i in 0..4 {
                let tags: u8 = (0..4).map(|n| (hi >> n & 1) << (2 * n)).sum();
                let t = crate::fix_refs_people::seen_tags_remove(tags, i);
                let want: u8 = (0..4).map(|n| (t >> (2 * n) & 1) << n).sum();
                assert_eq!(seen_hi_remove(hi, i), want, "hi {hi:#x} slot {i}");
            }
        }
    }

    #[test]
    fn bump_rule() {
        assert_eq!(bump2(0, 1), 0b0100);
        assert_eq!(bump2(0b0100, 1), 0b1100);
        assert_eq!(bump2(0b1100, 1), 0b1100);
    }
}
