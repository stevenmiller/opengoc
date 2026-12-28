// SPDX-License-Identifier: GPL-3.0-or-later
//! Setting up a new legal business on a lot (`Business_setup` 0x6268D0) and the two random generators it uses:
//! the street-view look of a building (`Look_generate` 0x726C40, tables from `locations.dat`) and the random
//! owner person (`Actor_init` 0x5A2CD0). See docs/systems/new_business.md.
//!
//! Every function draws from the game RNG in exactly the original order; the data tables are passed in.

use crate::rng::GameRng;

/// One record of the look table (game `+0x7B8`, records `+0x04`, stride 0x14; `formats::locations::NamedRecord`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct LookRecord {
    /// The sequence indices to choose from (record `+0` count, `+4` bytes).
    pub seqs: Vec<u8>,
    /// The ground piece (record `u16 +8`).
    pub base: u16,
}

/// One piece sequence (game `+0x7B8 +0x0C`, stride 0x18; `formats::locations` `sequences`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct LookSequence {
    /// Middle pieces (`+0` count, `+4` u16s), one per floor.
    pub mid: Vec<u16>,
    /// The "extra" pieces (`+8`, `+0xC`); a sequence with any makes mode 1 add one piece and a second top.
    pub extra: Vec<u16>,
    /// Top pieces (`+0x10`, `+0x14`).
    pub top: Vec<u16>,
}

/// The look tables (the object at game `+0x7B8`, loaded from `locations.dat` by 0x727660).
#[derive(Clone, Copy, Debug)]
pub struct LookTables<'a> {
    /// First record of each category (`+0x78` count, `+0x7C` u32s): `table` in `formats::locations`.
    pub category_start: &'a [u32],
    pub records: &'a [LookRecord],
    pub sequences: &'a [LookSequence],
    /// Colour lists `+0x5C/+0x60` and `+0x64/+0x68` (entry 0 is never chosen).
    pub colours0: &'a [u16],
    pub colours1: &'a [u16],
}

/// A generated look (the object the caller passes; for a business tile its virtual `+0x1C`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// `i16 +0x0C`: the record index.
    pub record: i16,
    /// `u16 +0x0E` / `+0x10`: chosen colours.
    pub colour0: u16,
    pub colour1: u16,
    /// `u8 +0` count, `+4` u16 pieces from the ground up.
    pub pieces: Vec<u16>,
    /// `+8` one byte per piece: `2 i` except the last piece of a mode-1 "extra" look (`2 n - 3`).
    pub offsets: Vec<u8>,
}

/// `Look_generate` 0x726C40 (`this` = game `+0x7B8`; args look, category, index, floors, mode, copy-from)
/// for copy-from = null (the only form `Business_setup` uses). Mode 2 means "random": `rand() & 1`.
///
/// Returns false and leaves the look unchanged when the record index `category_start[cat] + index` is out of
/// range (only the mode draw happens then). The original divides by zero when a colour list has fewer than two
/// entries or a chosen list is empty; this panics in the same cases.
/// The copy-from branch (another look given as template; 14 call sites, the multi-tile builders 0x54D850 / 0x54E450 /
/// 0x551950 / 0x552170 / 0x552910 / 0x552DF0 / 0x552FA0 / 0x5532D0 / 0x5534A0 / 0x553670 / 0x553840, run 50 d5
/// call-site disassembly) is [`crate::building_construct::look_from`] (and `new_city`'s `look_copy`, emulator-checked
/// by run33_newcity); decompile re-read run 50 d5: same draws and pieces.
pub fn look_generate(
    t: &LookTables,
    look: &mut Look,
    category: u32,
    index: i32,
    floors: u8,
    mode: u8,
    rng: &mut GameRng,
) -> bool {
    let mode = if mode == 2 { (rng.next() & 1) as u8 } else { mode };
    let base = t.category_start.get(category as usize).map_or(0, |&v| v as i32);
    let r = base.wrapping_add(index);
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
    let pick_seq = |rng: &mut GameRng| &t.sequences[rec.seqs[rng.below(rec.seqs.len() as i32) as usize] as usize];
    let s = pick_seq(rng);
    let mut pieces = vec![rec.base];
    for _ in 0..floors {
        pieces.push(s.mid[rng.below(s.mid.len() as i32) as usize]);
    }
    let n = pieces.len() + 1;
    let mut offsets: Vec<u8> = (0..n).map(|i| (2 * i) as u8).collect();
    if mode != 0 && !s.extra.is_empty() {
        pieces.push(s.extra[rng.below(s.extra.len() as i32) as usize]);
        let s2 = pick_seq(rng);
        pieces.push(s2.top[rng.below(s2.top.len() as i32) as usize]);
        offsets.push((2 * (n + 1) - 3) as u8);
    } else {
        pieces.push(s.top[rng.below(s.top.len() as i32) as usize]);
    }
    look.pieces = pieces;
    look.offsets = offsets;
    true
}

/// The bit grid used to keep faces unique (0x411D30 get, 0x411E80 set, 0x411F40 clear): `w * h` bits, row-major,
/// most significant bit first. Reads and writes outside `w × h` are ignored (read as free).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitGrid {
    pub w: i32,
    pub h: i32,
    pub bits: Vec<u8>,
}

impl BitGrid {
    pub fn new(w: i32, h: i32) -> BitGrid {
        BitGrid { w, h, bits: vec![0; ((w * h + 7) / 8).max(0) as usize] }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|i| self.bits[i >> 3] & (0x80 >> (i & 7)) != 0)
    }

    pub fn set(&mut self, x: i32, y: i32) {
        if let Some(i) = self.index(x, y) {
            self.bits[i >> 3] |= 0x80 >> (i & 7);
        }
    }

    /// 0x411F40 clears `(w * h) >> 3` bytes: when `w * h` is not a multiple of 8 the bits of the last partial
    /// byte stay set (as in the original).
    pub fn clear(&mut self) {
        let n = ((self.w * self.h) >> 3).max(0) as usize;
        self.bits[..n].fill(0);
    }
}

/// One face slot of the face allocator (game `+0x1210`, records `+4`, stride 0x38, one per person kind).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaceSlot {
    /// Columns for sex bit 0 / 1 (`i32 +0x0C` / `+0x10`).
    pub cols: [i32; 2],
    /// Rows (`i32 +0x14`).
    pub rows: i32,
    /// Faces in use for sex bit 0 / 1 (bit grids at `+0x18` / `+0x28`).
    pub used: [BitGrid; 2],
}

/// `Face_pick` 0x58DD20 (`this` = game `+0x1210`; args &x, &y, kind, sex): a random free face (x, y), marked used.
/// Two draws (x = `rand() % cols`, then y = `rand() % rows`); while taken, step x (wrapping into the next row,
/// and from the last row to row 0); after more than `rows * cols` steps the grid is cleared.
pub fn face_pick(slot: &mut FaceSlot, sex: bool, rng: &mut GameRng) -> (u8, u8) {
    let cols = slot.cols[sex as usize];
    let rows = slot.rows;
    let grid = &mut slot.used[sex as usize];
    let mut x = rng.below(cols);
    let mut y = rng.below(rows);
    let mut steps = 0;
    while grid.get(x, y) {
        steps += 1;
        x += 1;
        if cols <= x {
            x = 0;
            y += 1;
            if rows <= y {
                y = 0;
            }
        }
        if rows * cols < steps {
            grid.clear();
        }
    }
    grid.set(x, y);
    (x as u8, y as u8)
}

/// The constants `Actor_init` uses (Constants.txt).
#[derive(Clone, Copy, Debug)]
pub struct OwnerConsts {
    /// OWNER_HOSTILITY_BASE 0x9028EC (20) / OWNER_HOSTILITY_RANGE 0x902B48 (130).
    pub hostility_base: i32,
    pub hostility_range: i32,
    /// OWNER_FEAR_BASE 0x9028F8 (−20) / OWNER_FEAR_RANGE 0x902864 (100).
    pub fear_base: i32,
    pub fear_range: i32,
    /// OWNER_SQUEAL_BASE 0x90277C (125), used by the attitude (virtual `+0x78`, 0x5A4520).
    pub squeal_base: i32,
}

/// The people-graphics tables `Actor_init` draws from (`g_people` 0x7C0018).
#[derive(Clone, Copy, Debug)]
pub struct BodyTables<'a> {
    /// `+0x1C`, per person kind (16 bytes): body lists for sex bit 0 (`+0` count, `+4` u32s) and 1 (`+8`, `+0xC`);
    /// an entry's low 6 bits are the body.
    pub bodies: &'a [[&'a [u32]; 2]],
    /// `+0x24`, per body (stride 0x18, `+0x10` points at the counts): the four part counts in draw order:
    /// `+0x10` (bits 6–7), `+0x0C` (bits 8–10), `+0x08` (bit 11), `+0x14` (bits 12–14).
    pub parts: &'a [[i32; 4]],
}

/// What `Actor_init` sets (on the business owner: an Actor, type 0x0F).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActorInit {
    /// `+0x44`: `rand() & 0xFF`.
    pub b44: u8,
    /// Per gang 0..3: hostility `+0x18+g`, fear `+0x1C+g`, attitude `+0x20+g`.
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
    /// `+0x40`: the person id (game counter `+0x16F4`, then incremented).
    pub id: i32,
    /// Bits 0–4 of `+0x28`: bit 0 = sex (set when the draw is even), bits 1–4 = kind.
    pub flags: u8,
    /// `+0x3C`, `+0x3D`: the face.
    pub face: (u8, u8),
    /// Bits 0–19 of `+0x24` (body 0–5, parts 6–7, 8–10, 11, 12–14; 15–19 cleared). Higher bits are untouched.
    pub body: u32,
}

/// Kind (bits 1–4 of `+0x28`) for `rand() % 29` (the switch in 0x5A2CD0).
pub const OWNER_KIND: [u8; 29] = [0, 0, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 2, 2, 2, 7, 7, 6, 6, 5, 5, 4, 4, 4, 3, 3, 1];

/// `Actor_init` 0x5A2CD0 (virtual `+0x0C` of the Actor, vtable 0x780118; also the first step of every person's
/// init, 0x4A4380): a random person — for `Business_setup` the independent business owner.
/// 18 draws in this order: `+0x44`; per gang 0..3 hostility then fear; sex; kind; face x, y (0x58DD20); body;
/// the four parts. `in_area[g]`: `Pos_in_gang_territory` 0x6096B0(g) is true: the owner's position `+4` lies in
/// the territory grid `+0x54C` of gang g (game `+0x1FC + 4g`; the squeal virtual `+0x78` 0x5A4520 calls it with
/// `ECX` = actor + 4, disassembly 0x5A4589, run 50 d2); the attitude gets +20 when it is false.
/// `next_id` is game `+0x16F4` (incremented).
pub fn actor_init(
    c: &OwnerConsts,
    faces: &mut [FaceSlot],
    t: &BodyTables,
    in_area: [bool; 4],
    next_id: &mut i32,
    rng: &mut GameRng,
) -> ActorInit {
    let mut o = ActorInit { b44: (rng.next() & 0xFF) as u8, ..ActorInit::default() };
    for (g, &inside) in in_area.iter().enumerate() {
        // virtual +0x68 (0x5A2C50) stores the low byte, no clamp
        o.hostility[g] = c.hostility_base.wrapping_add(rng.below(c.hostility_range)) as u8;
        // Actor_set_gang_attr2 0x5A42E0 clamps to 0..255
        let f = i32::from(o.hostility[g]) + rng.below(c.fear_range) + c.fear_base;
        o.fear[g] = f.clamp(0, 255) as u8;
        // virtual +0x78 (0x5A4520), a char: hostility + squeal base - fear (+20 outside the gang's area)
        let bonus = if inside { 0 } else { 20 };
        o.attitude[g] = (i32::from(o.hostility[g]) - i32::from(o.fear[g]) + c.squeal_base + bonus) as u8;
    }
    o.id = *next_id;
    *next_id += 1;
    let sex = rng.next() & 1 == 0;
    let kind = OWNER_KIND[rng.below(29) as usize];
    o.flags = sex as u8 | kind << 1;
    o.face = face_pick(&mut faces[kind as usize], sex, rng);
    o.body = body_draw(t, kind, sex, rng);
    o
}

/// The body draws shared by `Actor_init` and `Body_reroll` 0x666CC0: 5 draws (body from the kind/sex list,
/// then the four part counts); returns bits 0–14 of `+0x24`.
pub fn body_draw(t: &BodyTables, kind: u8, sex: bool, rng: &mut GameRng) -> u32 {
    let list = t.bodies[kind as usize][sex as usize];
    let body = list[rng.below(list.len() as i32) as usize] & 0x3F;
    let p = t.parts[body as usize];
    let b67 = (rng.below(p[0]) & 3) as u32;
    let b8 = (rng.below(p[1]) & 7) as u32;
    let b11 = (rng.below(p[2]) & 1) as u32;
    let b12 = (rng.below(p[3]) & 7) as u32;
    body | b67 << 6 | b8 << 8 | b11 << 11 | b12 << 12
}

/// What `Actor_ctor` 0x5A1580 leaves in a record that the port starts as a copy of another Actor (the saved fields
/// `Actor_init` does not write): the entity bytes, every bit field of `+0x24` / `+0x28` (the tipped flags, the age,
/// the jury and bribe bytes) and the pending-message code are 0. The new owners of a sold or built business used to
/// keep the template's: a template who had tipped the police about a gang passed that mark on (Normal / Territory
/// week 13, actor 7118).
pub fn construct_actor(a: &mut formats::save::objects::person::Actor) {
    a.base.f_0c = 0;
    a.base.f_0e = 0;
    a.base.f_0f = 0;
    a.base.f_10 = 0;
    a.base.f_11 = 0;
    a.base.kind = 0x0F;
    a.base.pos.f_4 = 0x30;
    a.base.pos.f_5 = 0x30;
    a.bits_24.0.iter_mut().for_each(|b| *b = 0);
    a.f_4c = 0;
    a.bits_24b = 0;
}

/// Writes what `Actor_init` sets in the packed actor bytes `+0x24` / `+0x28` (the save's `ActorBits`): the body
/// parts (bits 0-14 of `+0x24` = body, hair, eyes, nose, mouth, one byte each) and the sex / name group of `flags`
/// (bits 0-4 of `+0x28`, at the layout's indices, `new_game::sex_group_index`), as `judge.rs` stores a new judge's.
/// The other bytes are left as they are. Run 33 B: checked against the emulator with Heads.dat (the owner Actor of
/// `run18_build::controller_move_golden`).
pub fn store_actor_bits(bits: &mut [u8], layout: formats::save::header::Layout, body: u32, flags: u8) {
    let (sex_i, group_i) = crate::new_game::sex_group_index(layout);
    if bits.len() > group_i {
        bits[0] = (body & 0x3F) as u8;
        bits[1] = (body >> 6 & 3) as u8;
        bits[2] = (body >> 8 & 7) as u8;
        bits[3] = (body >> 11 & 1) as u8;
        bits[4] = (body >> 12 & 7) as u8;
        bits[sex_i] = flags & 1;
        bits[group_i] = flags >> 1 & 0xF;
    }
}

/// Everything `Actor_init` needs besides the RNG.
pub struct OwnerContext<'a> {
    pub consts: OwnerConsts,
    pub faces: &'a mut [FaceSlot],
    pub bodies: BodyTables<'a>,
    pub in_area: [bool; 4],
    /// Game `+0x16F4`.
    pub next_id: &'a mut i32,
}

/// What `Business_setup` decides with random numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusinessSetup {
    /// The new owner (only when the tile had no controller, virtual `+0xA8` = `+0x2C` null). The original
    /// creates an Actor (0x5A1580, 0x54 bytes), runs [`actor_init`], makes it the controller (virtual `+0xAC` =
    /// `Tile_set_controller` 0x525710, which also gives the owner the tile's map position) and appends it to the
    /// owner list game `+0x27C` (unique append; count `+0x288`).
    pub owner: Option<ActorInit>,
    /// `u8 +0x52` = `rand() % 81 + 10` (10..90).
    pub start_pct: u8,
    /// `i32 +0x48` (the business's own bank) = record `i32 +0x68` × `start_pct` / 100 (C division).
    pub bank: i32,
    /// `u8 +0x4C` = `rand() % 41 + 80` (80..120): the income multiplier of `LegalBusiness_income`.
    pub efficiency: u8,
}

/// `Business_setup` 0x6268D0 (`this` = a kind-3 tile; args record `t`, floors, mode — `Lot_build` passes
/// `(t, 2, 2)`). The steps without random numbers, in order: type `+0x44` = t; countdown (virtual `+0xBC`) = 0;
/// owner (virtual `+0xB4`, 0x526570) = none; state (`+0xC4`) = 0; virtual `+0xCC(0)` (bits 0–2 of `+0x38`);
/// flag word (virtual `+0x88`/`+0x8C`) |= 0x100; record `t` `i32 +0x64` (supply) += 0x40; virtual `+0x138`
/// (0x626D20) with record `i16 +0x3A`. Then the draws: the look ([`look_generate`] on the tile's look, virtual
/// `+0x1C`, with category 3, index t), the owner (18 draws, only without a controller), `start_pct`, `efficiency`.
/// Finally `u16 +0x64`, `+0x66`, `+0x68` and `i32 +0x60` are zeroed.
#[allow(clippy::too_many_arguments)]
pub fn business_setup(
    t: u8,
    floors: u8,
    mode: u8,
    has_controller: bool,
    record_bank: i32,
    looks: &LookTables,
    look: &mut Look,
    owner: &mut OwnerContext,
    rng: &mut GameRng,
) -> BusinessSetup {
    look_generate(looks, look, 3, i32::from(t), floors, mode, rng);
    let owner = (!has_controller).then(|| {
        actor_init(&owner.consts, owner.faces, &owner.bodies, owner.in_area, owner.next_id, rng)
    });
    let start_pct = (rng.below(81) + 10) as u8;
    let bank = record_bank.wrapping_mul(i32::from(start_pct)) / 100;
    let efficiency = (rng.below(41) + 80) as u8;
    BusinessSetup { owner, start_pct, bank, efficiency }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(mid: &[u16], extra: &[u16], top: &[u16]) -> LookSequence {
        LookSequence { mid: mid.to_vec(), extra: extra.to_vec(), top: top.to_vec() }
    }

    fn rec(seqs: &[u8], base: u16) -> LookRecord {
        LookRecord { seqs: seqs.to_vec(), base }
    }

    /// Golden values: the original 0x726C40 run in the emulator (EmuTrace) on the fabricated tables below
    /// (docs/systems/new_business.md, "Verification").
    #[test]
    fn golden_look() {
        let recs = [
            rec(&[0, 1], 100),
            rec(&[1], 101),
            rec(&[], 102),
            rec(&[2, 0, 1], 103),
            rec(&[2], 104),
            rec(&[1, 2], 105),
        ];
        let seqs = [
            seq(&[200, 201, 202], &[], &[210, 211]),
            seq(&[300, 301], &[320, 321, 322], &[310]),
            seq(&[400], &[420], &[410, 411, 412, 413]),
        ];
        let t = LookTables {
            category_start: &[0, 2, 3, 5],
            records: &recs,
            sequences: &seqs,
            colours0: &[0, 11, 12, 13, 14],
            colours1: &[0, 21, 22, 23],
        };
        // (category, index, floors, mode, seed) -> (record, colours, pieces, offsets, seed after)
        type Case = (u32, i32, u8, u8, u32, i16, u16, u16, &'static [u16], &'static [u8], i32);
        let cases: [Case; 7] = [
            (0, 0, 2, 0, 12345, 0, 11, 21, &[100, 301, 300, 310], &[0, 2, 4, 6], -613_572_689),
            (1, 1, 3, 1, 999, 3, 11, 22, &[103, 400, 400, 400, 420, 310], &[0, 2, 4, 6, 8, 9], -625_396_586),
            (2, 0, 1, 2, 4242, 3, 14, 23, &[103, 400, 420, 211], &[0, 2, 4, 5], 71_412_890),
            (0, 2, 2, 0, 777, 2, 14, 22, &[102], &[0], 222_253_515),
            (3, 0, 2, 2, 31337, 5, 13, 22, &[105, 400, 400, 412], &[0, 2, 4, 6], 1_682_617_254),
            (9, 4, 2, 1, 2024, 4, 11, 21, &[104, 400, 400, 420, 411], &[0, 2, 4, 6, 7], 374_955_952),
            (1, 1, 3, 2, 5, 3, 12, 21, &[103, 300, 300, 301, 310], &[0, 2, 4, 6, 8], 1_156_669_165),
        ];
        for (cat, idx, floors, mode, seed, r, c0, c1, pieces, offsets, after) in cases {
            let mut rng = GameRng::new(seed);
            let mut look = Look::default();
            assert!(look_generate(&t, &mut look, cat, idx, floors, mode, &mut rng));
            let want = Look { record: r, colour0: c0, colour1: c1, pieces: pieces.to_vec(), offsets: offsets.to_vec() };
            assert_eq!(look, want, "case {cat} {idx} seed {seed}");
            assert_eq!(rng.seed as i32, after, "seed after, case {cat} {idx}");
        }
        // Out of range (5 + 1): nothing drawn, look unchanged.
        let mut rng = GameRng::new(1);
        let mut look = Look::default();
        assert!(!look_generate(&t, &mut look, 3, 1, 0, 1, &mut rng));
        assert_eq!((look, rng.seed), (Look::default(), 1));
    }

    /// Golden values: the original 0x5A2CD0 run in the emulator on an Actor built by its constructor 0x5A1580 and
    /// fabricated tables: every face slot cols 3 / 2, rows 2; sex-0 grid 4 × 2 pre-filled with one byte, sex-1
    /// grid empty (0 × 0); bodies [5, 70, 2] / [1, 3] for every kind; parts [3 + b % 2, 5, 2, 7]; no gang areas.
    #[test]
    fn golden_owner() {
        let std = OwnerConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100, squeal_base: 125 };
        let bodies: [[&[u32]; 2]; 14] = [[&[5, 70, 2], &[1, 3]]; 14];
        let parts: Vec<[i32; 4]> = (0..8).map(|b| [3 + b % 2, 5, 2, 7]).collect();
        let t = BodyTables { bodies: &bodies, parts: &parts };
        let odd = OwnerConsts { hostility_base: 200, hostility_range: 100, fear_base: 50, fear_range: 300, squeal_base: 10 };
        let low = OwnerConsts { hostility_base: 0, hostility_range: 1, fear_base: -300, fear_range: 5, squeal_base: 0 };
        // (grid byte, consts, id, seed) -> (+0x18, +0x1C, +0x20 as i32 LE, +0x44, +0x28, +0x24, face, kind grid,
        // seed after)
        type Case = (u8, OwnerConsts, i32, u32, i32, i32, i32, u8, u8, u32, (u8, u8), u8, i32);
        let cases: [Case; 5] = [
            (0, std, 7, 12345, 1_729_703_242, -1_689_111_147, 1_566_083_398, 0xA0, 9, 12673, (0, 1), 0, 669_570_763),
            (0xE0, std, 0, 999, -2_106_028_187, -2_020_558_170, -1_938_201_008, 0xE4, 25, 8899, (1, 1), 0xE0, 1_144_779_113),
            (0xEE, odd, 3, 4242, 569_451_791, -1_207_959_553, -2_012_199_890, 67, 26, 22530, (0, 0), 0x80, -2_040_225_492),
            (0xCC, low, 9, 77, 0, 0, 336_860_180, 34, 0, 4358, (2, 0), 0xEC, 212_050_047),
            (0xFF, std, 1, 2024, 353_788_046, 839_676_331, 1_956_348_020, 0xF8, 24, 11397, (0, 0), 0x80, -249_934_158),
        ];
        for (grid, c, id, seed, h, f, a, b44, flags, body, face, kgrid, after) in cases {
            let mut faces: Vec<FaceSlot> = (0..14)
                .map(|_| FaceSlot {
                    cols: [3, 2],
                    rows: 2,
                    used: [BitGrid { w: 4, h: 2, bits: vec![grid] }, BitGrid::default()],
                })
                .collect();
            let mut next = id;
            let mut rng = GameRng::new(seed);
            let o = actor_init(&c, &mut faces, &t, [false; 4], &mut next, &mut rng);
            assert_eq!(o.hostility, h.to_le_bytes(), "seed {seed}");
            assert_eq!(o.fear, f.to_le_bytes(), "seed {seed}");
            assert_eq!(o.attitude, a.to_le_bytes(), "seed {seed}");
            assert_eq!((o.b44, o.id, next, o.flags, o.body, o.face), (b44, id, id + 1, flags, body, face));
            let kind = usize::from(flags >> 1);
            assert_eq!(faces[kind].used[0].bits[0], kgrid, "seed {seed}");
            assert_eq!(rng.seed as i32, after);
        }
    }

    /// Golden values: the original 0x6268D0 run whole in the emulator on a tile built by 0x626520, with the
    /// look tables of `golden_look` at game `+0x7B8`, the owner tables of `golden_owner` (standard constants,
    /// empty face grids) and owner id 40. Category 3 starts at record 5, so only t = 0 has a look.
    #[test]
    fn golden_setup() {
        let recs = [
            rec(&[0, 1], 100),
            rec(&[1], 101),
            rec(&[], 102),
            rec(&[2, 0, 1], 103),
            rec(&[2], 104),
            rec(&[1, 2], 105),
        ];
        let seqs = [
            seq(&[200, 201, 202], &[], &[210, 211]),
            seq(&[300, 301], &[320, 321, 322], &[310]),
            seq(&[400], &[420], &[410, 411, 412, 413]),
        ];
        let looks = LookTables {
            category_start: &[0, 2, 3, 5],
            records: &recs,
            sequences: &seqs,
            colours0: &[0, 11, 12, 13, 14],
            colours1: &[0, 21, 22, 23],
        };
        let bodies: [[&[u32]; 2]; 14] = [[&[5, 70, 2], &[1, 3]]; 14];
        let parts: Vec<[i32; 4]> = (0..8).map(|b| [3 + b % 2, 5, 2, 7]).collect();
        let consts = OwnerConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100, squeal_base: 125 };
        // (t, floors, mode, controller, record +0x68, seed) -> (+0x52, +0x48, +0x4C, look drawn, seed after)
        type Case = (u8, u8, u8, bool, i32, u32, u8, i32, u8, bool, i32);
        let cases: [Case; 6] = [
            (0, 2, 2, false, 1000, 12345, 46, 460, 120, true, 1_402_573_930),
            (3, 1, 1, false, 333, 999, 90, 299, 93, false, -760_106_197),
            (4, 0, 0, false, 77, 4242, 67, 51, 94, false, 1_820_006_662),
            (5, 3, 2, false, -500, 31337, 68, -340, 106, false, 1_337_137_244),
            (0, 3, 1, true, 1000, 4242, 26, 260, 82, true, 67_346_199),
            (0, 1, 2, false, -333, 2024, 88, -293, 100, true, 245_882_554),
        ];
        for (t, floors, mode, ctrl, rb, seed, pct, bank, eff, drawn, after) in cases {
            let mut faces = vec![FaceSlot { cols: [3, 2], rows: 2, used: Default::default() }; 14];
            let mut id = 40;
            let mut ctx = OwnerContext {
                consts,
                faces: &mut faces,
                bodies: BodyTables { bodies: &bodies, parts: &parts },
                in_area: [false; 4],
                next_id: &mut id,
            };
            let mut rng = GameRng::new(seed);
            let mut look = Look::default();
            let s = business_setup(t, floors, mode, ctrl, rb, &looks, &mut look, &mut ctx, &mut rng);
            assert_eq!((s.start_pct, s.bank, s.efficiency), (pct, bank, eff), "seed {seed}");
            assert_eq!((s.owner.is_some(), look.pieces.is_empty()), (!ctrl, !drawn), "seed {seed}");
            assert_eq!(id, if ctrl { 40 } else { 41 });
            assert_eq!(rng.seed as i32, after, "seed {seed}");
        }
    }
}
