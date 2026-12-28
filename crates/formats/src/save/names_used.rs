// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunk 4: which (first name, surname) combinations are already in use, plus 40 bytes.
//! Loader: `0x58DF90` on the name pool (game `+0x1210`, one entry per Names.dat group) reads two `0x4120B0`
//! records per group; then the game loops `game[+0x25E0]` (40) times over `0x6A2360` reading one byte each.

use crate::cur::Cur;
use crate::Result;

/// A bitmap over `first × last` name pairs (bit set = combination used): bit `i = surname · firsts + first`, byte
/// `i >> 3`, most significant bit first (`BitGrid` get / set 0x411D30 / 0x411E80, `sim::new_business::BitGrid`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct PairBitmap {
    pub firsts: u32,
    pub lasts: u32,
    /// `bytes.len()` is stored in the file; equals `ceil(firsts * lasts / 8)` in all shipped files.
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct NamesUsed {
    /// Per Names.dat group: two bitmaps, `[0]` for sex bit 0 (men: Names.dat first-name list 0) and `[1]` for sex
    /// bit 1 (women: list 1); `Name_get` 0x58DEC0 picks the first-name list by the sex bit (name pool game
    /// `+0x1210`, `sim::world::World::name_pool`).
    pub groups: Vec<[PairBitmap; 2]>,
    /// The 40 one-byte records read by `0x6A2360` (count from game `+0x25E0`): per `Hoods.txt` record (the
    /// predefined hoods) 1 once that hood has entered the city (`Hood_from_record` 0x6A24C0;
    /// `sim::population_week` picks only records with 0).
    pub tail: Vec<u8>,
}

/// Number of Names.dat groups in the shipped game; the loader takes the count from the loaded Names.dat.
pub const GROUPS: usize = 15;
/// Count of the trailing bytes in all shipped files (game `+0x25E0`, read earlier from chunk 2).
pub const TAIL: usize = 40;

fn bitmap(c: &mut Cur) -> Result<PairBitmap> {
    let firsts = c.u32()?;
    let lasts = c.u32()?;
    let n = c.u32()? as usize;
    Ok(PairBitmap { firsts, lasts, bytes: c.take(n)?.to_vec() })
}

pub fn parse(data: &[u8]) -> Result<NamesUsed> {
    let mut c = Cur::new(data, "save chunk 4");
    let groups = (0..GROUPS).map(|_| Ok([bitmap(&mut c)?, bitmap(&mut c)?])).collect::<Result<_>>()?;
    let tail = c.take(TAIL)?.to_vec();
    super::finish(&c, 4)?;
    Ok(NamesUsed { groups, tail })
}
