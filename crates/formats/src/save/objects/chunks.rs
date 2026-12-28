// SPDX-License-Identifier: GPL-3.0-or-later
//! The object-list chunks as the save loader `0x657D90` reads them.

use super::vehicle::{RoadVehicle, Tram, Train, Vehicle0B, Truck, Car};
use super::person::*;
use super::{bad, record, Entity, Rd};
use crate::cur::Cur;
use crate::Result;

/// Reads a whole chunk with `T::rd` and checks that it was consumed exactly.
pub(crate) fn whole<T: Rd>(data: &[u8], what: &'static str, id: u8) -> Result<T> {
    let mut c = Cur::new(data, what);
    let v = T::rd(&mut c)?;
    crate::save::finish(&c, id)?;
    Ok(v)
}

/// A person of chunk 5's first list (type byte 0x10 or 0x18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resident {
    Civilian(Box<Civilian>),
    T18(Box<Type18>),
}
impl Rd for Resident {
    fn rd(c: &mut Cur) -> Result<Self> {
        match c.u8()? {
            0x10 => Ok(Resident::Civilian(Rd::rd(c)?)),
            0x18 => Ok(Resident::T18(Rd::rd(c)?)),
            t => Err(bad(c, "person type", t as u32)),
        }
    }
}

/// Chained map object, type 6 (0x24 bytes, vtable `0x780988`), load `0x623EB0`: entity, two `u32`, then an
/// optional next object of the same class (`+0x18`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Marker {
    pub base: Entity,
    pub f_1c: u32,
    pub f_20: u32,
    pub next: Option<Box<Marker>>,
}
impl Rd for Marker {
    fn rd(c: &mut Cur) -> Result<Self> {
        let (base, f_1c, f_20) = (Entity::rd(c)?, c.u32()?, c.u32()?);
        let next = super::nested(c, Option::<Box<Marker>>::rd)?;
        Ok(Marker { base, f_1c, f_20, next })
    }
}

record! {
    /// 0x34-byte map object (ctor `0x6240C0`), vtable `0x7809C8`, load `0x624980` (scenarios `0x447300`): entity and
    /// three optional chains of [`Marker`]s.
    #[derive(canonical::Encode)]
    pub struct Junction {
        base: Entity,
        f_1c: u32,
        f_20: u32,
        a: Option<Box<Marker>>,
        f_24: u32,
        f_28: u32,
        b: Option<Box<Marker>>,
        c: Option<Box<Marker>>,
    }
}

record! {
    /// 0x30-byte object (ctor `0x7219F0`), load `0x7227D0` (not virtual).
    #[derive(canonical::Encode)]
    pub struct Type7219 {
        base: Entity,
        f_1a: u16,
        f_1c: u16,
        f_18: u8,
        f_1e: u8,
        f_24: u32,
        f_20: u32,
    }
}

/// A hood of chunk 5's two mixed lists (type byte 0x1A, 0x1B or 0x1D).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixedHood(pub AnyHood);
impl Rd for MixedHood {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(MixedHood(AnyHood::rd_of(c, &[0x1A, 0x1B, 0x1D])?))
    }
}

record! {
    /// Chunk 5: the population (loader `0x657D90` from `0x659500`).
    pub struct Chunk5 {
        /// Civilians and type 0x18 (game list `+0x04`).
        residents: Vec<Resident>,
        /// Type 0x24 (game list `+0x144`).
        t24: Vec<Type24>,
        /// Game list `+0xC4`.
        junctions: Vec<Junction>,
        /// Type 0x23 (game list `+0x44`).
        t23: Vec<Type23>,
        /// Hoods, type 0x1D (game list `+0x64`).
        hoods: Vec<Hood>,
        mixed_a: Vec<MixedHood>,
        /// Saved games only.
        mixed_b: super::SaveOnly<Vec<MixedHood>>,
        t7219: Vec<Type7219>,
        /// Type 0x0F.
        actors: Vec<Actor>,
        /// Game `+0x2A4`.
        t20: Option<Type20>,
    }
}

record! {
    /// Chunk 22: two people lists (type 0x15, type 0x16).
    pub struct Chunk22 {
        t15: Vec<Type15>,
        t16: Vec<Type16>,
    }
}

record! {
    /// Type 0x07 (ctor `0x43E100`, vtable `0x77E3F8`), load `0x43E200` (from its disassembly; not present in the
    /// shipped files). The scenario load `0x44FE20` reads the same: the legacy entity reader
    /// (`TileSub_read_legacy` 0x44CB70, same bytes as `Entity_load` 0x7126D0) and the byte `+0x18`.
    #[derive(canonical::Encode)]
    pub struct Type07 {
        base: Entity,
        f_18: u8,
    }
}

/// An object of chunk 15 with its type byte (switch in `0x657D90` at `0x65BE0F`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Object {
    /// Types 1–3: plain map objects (ctor `0x712580`, 0x18 bytes).
    Plain(Box<Entity>),
    T07(Box<Type07>),
    Tram(Box<Tram>),
    Train(Box<Train>),
    Vehicle0B(Box<Vehicle0B>),
    Truck(Box<Truck>),
    Car(Box<Car>),
    Actor(Box<Actor>),
    Civilian(Box<Civilian>),
    T11(Box<Type11>),
    T12(Box<Type12>),
    T13(Box<Type13>),
    T14(Box<Type14>),
    T15(Box<Type15>),
    T16(Box<Type16>),
    T18(Box<Type18>),
    T19(Box<Type19>),
    T1A(Box<Type1A>),
    T1B(Box<Type1B>),
    T1C(Box<Type1C>),
    Hood(Box<Hood>),
    Gang(Box<Gang>),
    T1F(Box<Type1F>),
    T20(Box<Type20>),
    T21(Box<Type21>),
    T22(Box<Type22>),
    T23(Box<Type23>),
    T24(Box<Type24>),
}
impl Rd for Object {
    fn rd(c: &mut Cur) -> Result<Self> {
        use Object::*;
        let t = c.u8()?;
        Ok(match t {
            1..=3 => Plain(Rd::rd(c)?),
            7 => T07(Rd::rd(c)?),
            8 => Tram(Rd::rd(c)?),
            9 => Train(Rd::rd(c)?),
            0x0B => Vehicle0B(Rd::rd(c)?),
            0x0C => Truck(Rd::rd(c)?),
            0x0D => Car(Rd::rd(c)?),
            0x0F => Actor(Rd::rd(c)?),
            0x10 => Civilian(Rd::rd(c)?),
            0x11 => T11(Rd::rd(c)?),
            0x12 => T12(Rd::rd(c)?),
            0x13 => T13(Rd::rd(c)?),
            0x14 => T14(Rd::rd(c)?),
            0x15 => T15(Rd::rd(c)?),
            0x16 => T16(Rd::rd(c)?),
            0x18 => T18(Rd::rd(c)?),
            0x19 => T19(Rd::rd(c)?),
            0x1A => T1A(Rd::rd(c)?),
            0x1B => T1B(Rd::rd(c)?),
            0x1C => T1C(Rd::rd(c)?),
            0x1D => Hood(Rd::rd(c)?),
            0x1E => Gang(Rd::rd(c)?),
            0x1F => T1F(Rd::rd(c)?),
            0x20 => T20(Rd::rd(c)?),
            0x21 => T21(Rd::rd(c)?),
            0x22 => T22(Rd::rd(c)?),
            0x23 => T23(Rd::rd(c)?),
            0x24 => T24(Rd::rd(c)?),
            _ => return Err(bad(c, "object type", t as u32)),
        })
    }
}

/// `u8 len; char[len]` (no terminator).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Str8(pub Vec<u8>);
impl Rd for Str8 {
    fn rd(c: &mut Cur) -> Result<Self> {
        let n = c.u8()? as usize;
        Ok(Str8(c.take(n)?.to_vec()))
    }
}

record! {
    /// Record of the list after the objects of chunk 15 (0x1C bytes): six strings (pointers `+4` … `+0x18`),
    /// then a `u32` at `+0`; added to the list at game `+0x25F0` (`0x45C380`).
    #[derive(canonical::Encode)]
    pub struct TextRecord {
        texts: super::Fixed<Str8, 6>,
        f_0: u32,
    }
}

record! {
    /// Chunk 15: all other map objects, then a list of text records.
    pub struct Chunk15 {
        objects: Vec<Object>,
        texts: Vec<TextRecord>,
    }
}

record! {
    /// One of the per-gang statistics blocks (`0x419B30`, read into game `+0x84C4 + 0x8C i`).
    pub struct GangStats {
        values: super::Fixed<u32, 26>,
        deliveries: Vec<Delivery>,
    }
}

/// 0x10-byte element of [`GangStats`] (`0x419530`): a goods delivery of the gang's goods ledger (docs/systems/goods.md,
/// `GoodsLedger_tick_deliveries` 0x41DFA0): the delivering vehicle plus bytes. `+9`/`+0xA` = the tile x / y the
/// vehicle starts from, `+0xB`/`+0xC` = the destination tile: 0x41FA80 passes them as (from x, from y, to x, to y)
/// to `Vehicle_dispatch` 0x618A20 (`sim::goods_ledger::dispatch`); a delivery turned back swaps the two pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub vehicle: RoadVehicle,
    /// Bit field `+4` **as in memory** (bits 0–1 good, 2 second slot, 4 arrived, ...). The file byte packs the
    /// fields MSB first; the reader / writer convert ([`delivery_bits_from_file`], [`delivery_bits_to_file`]).
    pub bits_4: u8,
    pub f_8: u8,
    /// `+9..+0xC` the tiles (u16 in memory and in the Fan V2 layout, run 82 b).
    pub f_9: u16,
    pub f_a: u16,
    pub f_b: u16,
    pub f_c: u16,
}
/// Memory `+4` bits of a delivery from its saved byte `f`: `Holding_load` 0x419530 (0x41962B..0x419697) puts file
/// bits 6–7 into bits 0–1, bit 5 into 2, bit 4 into 3, bit 3 into 4 and bits 0–2 into 5–7 (run 48 d; the byte was
/// taken as is before, which mattered only for saves with deliveries under way: none among the shipped ones).
pub fn delivery_bits_from_file(f: u8) -> u8 {
    (f >> 6) | ((f >> 5) & 1) << 2 | ((f >> 4) & 1) << 3 | ((f >> 3) & 1) << 4 | (f & 7) << 5
}

/// The inverse of [`delivery_bits_from_file`]: `Holding_save` 0x419460 (0x41948C..0x4194C3) packs bits 0–1, 2, 3,
/// 4, 5–7 from the top of the byte down.
pub fn delivery_bits_to_file(m: u8) -> u8 {
    (m & 3) << 6 | ((m >> 2) & 1) << 5 | ((m >> 3) & 1) << 4 | ((m >> 4) & 1) << 3 | (m >> 5)
}

impl Rd for Delivery {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(Delivery {
            vehicle: Rd::rd(c)?,
            bits_4: delivery_bits_from_file(c.u8()?),
            f_8: c.u8()?,
            f_9: c.pos()?,
            f_a: c.pos()?,
            f_b: c.pos()?,
            f_c: c.pos()?,
        })
    }
}

record! {
    /// Chunk 6: game fields, then gang 0.
    pub struct Chunk6 {
        /// Game `+0x505`: the local player's gang index. `Game_ctor` 0x650EE0 sets 0; only the network lobby
        /// `Net_lobby_setup` 0x46B7C0 sets 0..3 from the player's seat (1..4); `Players_assign_ai` 0x46AB20 makes
        /// every other gang AI. 0 in all 517 shipped / saved files (single player).
        g_505: u8,
        /// Game `+0x214 + g`: gang g's colour slot (0 red, 1 green, 2 blue, 3 yellow; Fan 4..7 purple, orange, cyan,
        /// white), one byte per gang.
        g_214: super::GangBytes,
        /// Four bytes passed to `0x46C4D0(i, value)` (one per gang slot; [`super::GangBytes`] since run 82 y).
        per_player: super::GangBytes,
        gang: Gang,
        stats: GangStats,
    }
}

record! {
    /// Chunks 7 and 8: gangs 1 and 2.
    pub struct ChunkGang {
        gang: Gang,
        stats: GangStats,
    }
}

/// Chunk 9: gang 3, then a `u32` of option flags (`0x482C50`: bit 0 → game `+0x8C`, bits 1–6 → bytes `+0x92` …
/// `+0x97`). Fan, 2..3 gangs (run 82 ab, docs/fan_eight_gangs.md): a Fan V2 file of fewer than four gangs has no
/// gang 3, and its chunk 9 holds only the flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk9 {
    /// Gang 3 (`None` in a Fan file of 2..3 gangs).
    pub gang3: Option<ChunkGang>,
    /// Saved games only.
    pub flags: super::SaveOnly<u32>,
}

impl Rd for Chunk9 {
    fn rd(c: &mut Cur) -> Result<Self> {
        let gang3 = if crate::save::gang_slots() > 3 { Some(ChunkGang::rd(c)?) } else { None };
        Ok(Chunk9 { gang3, flags: super::SaveOnly::rd(c)? })
    }
}

impl super::write::Wr for Chunk9 {
    fn wr(&self, w: &mut Vec<u8>) {
        if let Some(g) = &self.gang3 {
            g.wr(w);
        }
        self.flags.wr(w);
    }
}

record! {
    /// Chunk 10: optional type 0x22 (game `+0x2A0`) and type 0x21 (game `+0x29C`), both loaded through
    /// vtable slot `+4`.
    pub struct Chunk10 {
        t22: Option<Type22>,
        t21: Option<Type21>,
    }
}

record! {
    /// Chunk 14: vehicle model templates and the vehicles of the game lists.
    pub struct Chunk14 {
        /// Game `+0x24E6`: 7 vehicle model templates of 11 bytes: 0–2 cars (type 0x0D, by its kind byte), 3 truck
        /// (`+0x2507`), 4 tram (`+0x2512`), 5 train (`+0x251D`), 6 train carriage (`+0x2528`). Byte 0 = number of
        /// facing directions; bytes 4 / 5 = top speed (`Vehicle_tick` 0x611300).
        templates: [u8; 0x4D],
        train: Train,
        trams: Vec<Tram>,
        trucks: Vec<Truck>,
        cars: Vec<Car>,
    }
}

/// All object-list chunks of a file (5, 6, 7, 8, 9, 10, 14, 15, 22). Chunk 12 (the references between these
/// objects) is parsed by [`crate::save::refs`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objects {
    pub chunk5: Chunk5,
    pub chunk6: Chunk6,
    pub chunk7: ChunkGang,
    /// Gang 2 (`None` in a Fan V2 file of two gangs, run 82 ab).
    pub chunk8: Option<ChunkGang>,
    pub chunk9: Chunk9,
    pub chunk10: Chunk10,
    pub chunk14: Chunk14,
    pub chunk15: Chunk15,
    pub chunk22: Chunk22,
    /// Fan, more than four gangs (run 82 y, docs/fan_eight_gangs.md "Save"): gangs 4.. as chunks
    /// [`GANG_CHUNK_MORE`] + k (the body of chunks 7 / 8), written after chunk 9 of a Fan V2 file. Empty in every
    /// original file.
    pub more_gangs: Vec<ChunkGang>,
}

/// The container id of gang 4's chunk in a Fan V2 file of more than four gangs (gang 4 + k: this + k).
pub const GANG_CHUNK_MORE: u8 = 0x40;

impl Objects {
    /// `chunk` returns the data of a chunk id; `layout` = which loader wrote the file (chunk 24 version).
    pub fn parse<'a>(chunk: impl Fn(u8) -> Result<&'a [u8]>, layout: crate::save::header::Layout) -> Result<Self> {
        let fmt = match layout {
            crate::save::header::Layout::Scenario => super::Format::Scenario,
            crate::save::header::Layout::Saved => super::Format::Save,
        };
        super::with_format(fmt, || {
            Ok(Objects {
                chunk5: whole(chunk(5)?, "save chunk 5", 5)?,
                chunk6: whole(chunk(6)?, "save chunk 6", 6)?,
                chunk7: whole(chunk(7)?, "save chunk 7", 7)?,
                chunk8: if crate::save::gang_slots() > 2 { Some(whole(chunk(8)?, "save chunk 8", 8)?) } else { None },
                chunk9: whole(chunk(9)?, "save chunk 9", 9)?,
                chunk10: whole(chunk(10)?, "save chunk 10", 10)?,
                chunk14: whole(chunk(14)?, "save chunk 14", 14)?,
                chunk15: whole(chunk(15)?, "save chunk 15", 15)?,
                chunk22: whole(chunk(22)?, "save chunk 22", 22)?,
                more_gangs: (0..(super::MAX_GANGS - super::ORIGINAL_GANGS) as u8)
                    .map_while(|k| chunk(GANG_CHUNK_MORE + k).ok().map(|d| whole(d, "save gang chunk", GANG_CHUNK_MORE + k)))
                    .collect::<Result<_>>()?,
            })
        })
    }
}

#[cfg(test)]
mod delivery_bits_tests {
    use super::{delivery_bits_from_file, delivery_bits_to_file};

    /// 0x419530 / 0x419460 (run 48 d): the good (bits 0–1) sits in file bits 6–7, the second-slot bit 2 in file bit 5,
    /// bit 3 in 4, the arrived bit 4 in 3, bits 5–7 in 0–2; the two are inverse.
    #[test]
    fn delivery_bits_permutation() {
        assert_eq!(delivery_bits_from_file(0x80), 2);
        assert_eq!(delivery_bits_from_file(0x20), 4);
        assert_eq!(delivery_bits_from_file(0x10), 8);
        assert_eq!(delivery_bits_from_file(0x08), 0x10);
        assert_eq!(delivery_bits_from_file(0x05), 0xA0);
        for m in 0..=255u8 {
            assert_eq!(delivery_bits_from_file(delivery_bits_to_file(m)), m);
        }
    }
}
