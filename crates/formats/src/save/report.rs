// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunk 18: the last-week report object (`g_last_week_report` 0x7C0038, 0x44C bytes, ctor `0x4372C0`).
//! Loader `0x437740` (`Game_load_saved`), entries `0x4367F0`; the scenario loader uses `0x443350` / `0x442C00`
//! (no strings: it reads them from `Data\LastWeekReport.txt` first).

use super::header::Layout;
use super::names_used::PairBitmap;
use crate::cur::Cur;
use crate::{Error, Result};

/// 6-byte record read by `0x6062F0` (also used by the map tiles): `u16 +0; u16 +2; u8 +4; u8 +5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct Rec6 {
    pub a: u16,
    pub b: u16,
    pub c: u8,
    pub d: u8,
}

impl Rec6 {
    pub(crate) fn read(c: &mut Cur) -> Result<Rec6> {
        Ok(Rec6 { a: c.u16()?, b: c.u16()?, c: c.u8()?, d: c.u8()? })
    }
}

/// The 0x4C-byte object that report entries of kinds 0 / 7 / 2 / 4 own: an **order head** (`OrderHead_ctor`
/// 0x566900, `OrderHead_read` 0x566C60 = the reader of the orders saved with the people; legacy `0x4499D0`): a
/// copy of the order the entry reports on (0x437DC0 fills kinds 0 / 7, 0x4386E0 kind 2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct ReportObject {
    /// Two packed flag bytes → bits of `+0x08`.
    pub flags: [u8; 2],
    /// `+0x00`, `+0x02`.
    pub w_0: u16,
    pub w_2: u16,
    /// Read into the global `0x79D59C` (each load overwrites it).
    pub global_79d59c: u16,
    /// `+0x04`.
    pub w_4: u16,
    /// `+0x0C`, `+0x0D`.
    pub b_c: u8,
    pub b_d: u8,
    /// `+0x1C`: u32 in [`Layout::Saved`], **u16** in the scenario layout (widened here).
    pub v_1c: u32,
    /// `+0x20`, `+0x45`, `+0x44`, `+0x0E` in read order.
    pub b_20: u8,
    pub b_45: u8,
    pub b_44: u8,
    pub b_e: u8,
    /// `+0x24` (with `+0x28..+0x30`) and `+0x34` (with `+0x38..+0x40`), reader `0x4120B0`.
    pub bitmaps: [PairBitmap; 2],
    /// `+0x10` and `+0x46`.
    pub rec_10: Rec6,
    pub rec_46: Rec6,
}

fn bitmap(c: &mut Cur) -> Result<PairBitmap> {
    let firsts = c.u32()?;
    let lasts = c.u32()?;
    let n = c.count32()?;
    Ok(PairBitmap { firsts, lasts, bytes: c.take(n)?.to_vec() })
}

fn object(c: &mut Cur, layout: Layout) -> Result<ReportObject> {
    let flags = [c.u8()?, c.u8()?];
    let w_0 = c.u16()?;
    let w_2 = c.u16()?;
    let global_79d59c = c.u16()?;
    let w_4 = c.u16()?;
    let b_c = c.u8()?;
    let b_d = c.u8()?;
    let v_1c = match layout {
        Layout::Saved => c.u32()?,
        Layout::Scenario => c.u16()? as u32,
    };
    let b_20 = c.u8()?;
    let b_45 = c.u8()?;
    let b_44 = c.u8()?;
    let b_e = c.u8()?;
    let bitmaps = [bitmap(c)?, bitmap(c)?];
    let rec_10 = Rec6::read(c)?;
    let rec_46 = Rec6::read(c)?;
    Ok(ReportObject { flags, w_0, w_2, global_79d59c, w_4, b_c, b_d, v_1c, b_20, b_45, b_44, b_e, bitmaps, rec_10, rec_46 })
}

/// The data of one report entry, by kind (`+0x04`). `d`/`e` are the bytes at entry `+0x0D`/`+0x0E` (a tile; u16 in
/// memory and in the Fan V2 layout, run 82 b).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum EntryData {
    /// Kinds 0 and 7: object, `u32` (→ data `+4`), `u32 n` and `n × 8` bytes (data `+8`, `+0xC`).
    WithList { object: ReportObject, v4: u32, items: Vec<[u8; 8]>, d: u16, e: u16 },
    /// Kinds 1 and 14.
    Plain { d: u16, e: u16 },
    /// Kind 2: optional object (`u32` flag), `u32`.
    OptObject { object: Option<ReportObject>, v4: u32, d: u16, e: u16 },
    /// Kind 3: `u32` → entry `+8`.
    Value { v8: u32, d: u16, e: u16 },
    /// Kind 4.
    Object { object: ReportObject, d: u16, e: u16 },
    /// Kind 6: a 0x20-byte object (ctor `0x5A48F0`): two bytes packed into `+0` (low 7 bits, bit 7), `+1..+5`,
    /// `u32 +8`, six bytes packed into `+0xC` (bits 0–5, 6–7, 8–10, 11, 12–14, 15); then `d`, `e`, and an
    /// optional (`u32` flag) set of three `u8 len; char[len]` strings (`+0x14`, `+0x18`, `+0x1C`).
    /// `id10`: record `+0x10`, the person's game id `+0x40` (written by 0x43AB60, not saved: the constructor's 0
    /// after a load; 0x5A30A0 copies it into the newspaper portrait's actor id, the portrait seed).
    Kind6 { b0: [u8; 2], b1: [u8; 5], v8: u32, bits_c: [u8; 6], d: u16, e: u16, strings: Option<[Vec<u8>; 3]>, id10: u32 },
    /// Kind 8: one byte → entry `+8`.
    Byte8 { b8: u8, d: u16, e: u16 },
    /// Kind 9: `u32` into a new 8-byte buffer.
    Kind9 { v: u32 },
    /// Kinds 10, 11, 19, 20, 21: nothing stored.
    Empty,
    /// Kind 12: `u8`, `u32` into a new 8-byte buffer.
    Kind12 { b: u8, v: u32 },
    /// Kind 13: `d`, `e`, then one byte into a new buffer.
    Kind13 { d: u16, e: u16, b: u8 },
    /// Kinds 15–18: one byte into a new buffer.
    Byte { b: u8 },
}

/// One report entry (0x24-byte object; `u32 kind` → `+4` first, then `u32` → `+0`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Entry {
    pub kind: u32,
    /// `+0x00`: game id (`+0x40`) of the person the entry is about — kind 1 `LastWeekReport_dead` 0x438480 /
    /// 0x438580, kind 6 0x43AB60 (which also skips a second kind-6 entry with the same id), kinds 0 / 7 0x437DC0,
    /// kind 2 0x4386E0; 0 for the other kinds. Scan of 517 shipped / saved files (run 50 h): non-zero for every
    /// entry of kinds 0, 1, 2, 6, 7, zero for kinds 8, 9, 13, 21.
    pub v0: u32,
    pub data: EntryData,
}

fn entry(c: &mut Cur, layout: Layout) -> Result<Entry> {
    let kind = c.u32()?;
    let v0 = c.u32()?;
    let data = match kind {
        0 | 7 => {
            let object = object(c, layout)?;
            let v4 = c.u32()?;
            let n = c.count32()?;
            let items = (0..n).map(|_| Ok(c.take(8)?.try_into().unwrap())).collect::<Result<_>>()?;
            EntryData::WithList { object, v4, items, d: c.pos()?, e: c.pos()? }
        }
        1 | 14 => EntryData::Plain { d: c.pos()?, e: c.pos()? },
        2 => {
            let has = c.u32()?;
            let object = if has != 0 { Some(object(c, layout)?) } else { None };
            EntryData::OptObject { object, v4: c.u32()?, d: c.pos()?, e: c.pos()? }
        }
        3 => EntryData::Value { v8: c.u32()?, d: c.pos()?, e: c.pos()? },
        4 => EntryData::Object { object: object(c, layout)?, d: c.pos()?, e: c.pos()? },
        6 => {
            let b0 = [c.u8()?, c.u8()?];
            let b1 = c.take(5)?.try_into().unwrap();
            let v8 = c.u32()?;
            let bits_c = c.take(6)?.try_into().unwrap();
            let d = c.pos()?;
            let e = c.pos()?;
            let strings = if c.u32()? != 0 {
                let mut s = || -> Result<Vec<u8>> {
                    let n = c.u8()? as usize;
                    Ok(c.take(n)?.to_vec())
                };
                Some([s()?, s()?, s()?])
            } else {
                None
            };
            EntryData::Kind6 { b0, b1, v8, bits_c, d, e, strings, id10: 0 }
        }
        8 => EntryData::Byte8 { b8: c.u8()?, d: c.pos()?, e: c.pos()? },
        9 => EntryData::Kind9 { v: c.u32()? },
        10 | 11 | 19 | 20 | 21 => EntryData::Empty,
        12 => EntryData::Kind12 { b: c.u8()?, v: c.u32()? },
        13 => EntryData::Kind13 { d: c.pos()?, e: c.pos()?, b: c.u8()? },
        15..=18 => EntryData::Byte { b: c.u8()? },
        // 5 and anything above 21: the loader fails.
        k => return Err(Error::Invalid(format!("save chunk 18: report entry kind {k}"))),
    };
    Ok(Entry { kind, v0, data })
}

/// Chunk 18.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct LastWeekReport {
    /// The 13 report phrases (`u32 len; char[len]`, pointers at `+0x3F4`), only in [`Layout::Saved`]:
    /// the we-failed line … the lost-hoods line.
    pub phrases: Option<Vec<Vec<u8>>>,
    /// Header before the entries when there are entries: `x` and, if present, `y` — entries whose `+4`
    /// (kind) equals `y` (default 0x16) are also linked into the list at `+0x444`. `y` is read only when
    /// `x < count` (saved layout) or `x != count` (scenario layout). Meaning (writer 0x437510): `x` = number of
    /// leading entries without a link in the report's filtered view (`+0x1C`), `y` = kind of entry `x`. The view
    /// (`+0x444` / `+0x448`, count `+0x42C`) is rebuilt by every user before it reads it (by kind 0x439A50:
    /// `News_build`, `LastWeekReport_week`, the organiser report pages 0x4ACD60..0x4AD0C0; by order 0x43A580; by
    /// gang 0x43A8F0 / 0x43AA00), so the pair only restores the last view. `x < count` occurs in none of the 517
    /// shipped / saved files (run 50 h scan).
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub entries: Vec<Entry>,
    /// 8-byte records added to the list at `+0x00` (`0x43D960`).
    pub pairs: Vec<[u8; 8]>,
    /// `+0x320`, `+0x324`.
    pub v_320: u32,
    pub v_324: u32,
    /// `+0x20`, 0x300 bytes.
    pub block_20: Vec<u8>,
}

pub fn parse(data: &[u8], layout: Layout) -> Result<LastWeekReport> {
    let mut c = Cur::new(data, "save chunk 18");
    let phrases = match layout {
        Layout::Saved => Some(
            (0..13)
                .map(|_| {
                    let n = c.count32()?;
                    Ok(c.take(n)?.to_vec())
                })
                .collect::<Result<_>>()?,
        ),
        Layout::Scenario => None,
    };
    let count = c.count32()?;
    let (mut x, mut y) = (None, None);
    if count != 0 {
        let xv = c.u32()?;
        x = Some(xv);
        let read_y = match layout {
            Layout::Saved => (xv as i32) < count as i32,
            Layout::Scenario => xv as usize != count,
        };
        if read_y {
            y = Some(c.u32()?);
        }
    }
    let entries = (0..count).map(|_| entry(&mut c, layout)).collect::<Result<_>>()?;
    let n = c.count32()?;
    let pairs = (0..n).map(|_| Ok(c.take(8)?.try_into().unwrap())).collect::<Result<_>>()?;
    let v_320 = c.u32()?;
    let v_324 = c.u32()?;
    // 8 weeks x 0x18 bytes per gang (run 82 y: `gang_width` gangs; the original's 4)
    let block_20 = c.take(8 * 0x18 * super::gang_width())?.to_vec();
    super::finish(&c, 18)?;
    Ok(LastWeekReport { phrases, x, y, entries, pairs, v_320, v_324, block_20 })
}

/// The report history block `+0x20` laid out for `width` gang columns per week (8 weeks × 0x18 bytes per gang): each
/// week's columns copied from the block's own layout (its length / 8 per week), the rest 0; the block itself when it
/// has that size already. Run 82 z: a new city of 5..8 gangs starts with the template's four columns (0x300 bytes),
/// which its Fan V2 save (8 columns) could not hold before the first week end.
pub fn block_20_for(block: &[u8], width: usize) -> std::borrow::Cow<'_, [u8]> {
    let want = 8 * 0x18 * width;
    if block.len() == want {
        return std::borrow::Cow::Borrowed(block);
    }
    let (old, new) = (block.len() / 8, 0x18 * width);
    let mut out = vec![0u8; want];
    for wk in 0..8 {
        let n = old.min(new);
        out[wk * new..wk * new + n].copy_from_slice(&block[wk * old..wk * old + n]);
    }
    std::borrow::Cow::Owned(out)
}
