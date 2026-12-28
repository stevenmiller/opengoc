// SPDX-License-Identifier: GPL-3.0-or-later
//! Combat tables: `Hit Table.txt` and `Damage Table.txt` (loader `0x5A8200`, object game `+0x11F4`),
//! `CART.txt` (combat animation results, loader `0x464A80`, object game `+0x6F70`) and `graphics\actions.txt`
//! (animation ids, loader `0x48A6B0`, object game `+0x1E98`). Spec: `docs/formats/tables.md`.

use super::{i16_, u8_};
use crate::xtx::TextReader;
use crate::Result;

/// `Hit Table.txt` / `Damage Table.txt`: `n`, then per weapon `len` and `len` ints.
/// Hit table: `+0x04` n, `+0x08` lengths, `+0x00` row pointers; damage table: `+0x0C`, `+0x14`, `+0x10`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct WeaponTable {
    /// One row per weapon (pistol, tommy gun, rifle, shotgun, fist, bat/crowbar, knife, kick[, twin pistols]).
    /// Hit table: hit chance per range; damage table: result per `range * 8 + rand(0..7)`
    /// (1 winded, 2 lightly wounded, 3 badly wounded, 4 dead).
    pub rows: Vec<Vec<i32>>,
}

impl WeaponTable {
    pub fn parse(data: &[u8]) -> Result<WeaponTable> {
        Self::read_rows(&mut TextReader::new(data))
    }

    fn read_rows(r: &mut TextReader<'_>) -> Result<WeaponTable> {
        let n = r.int()?;
        let mut rows = Vec::new();
        for _ in 0..n.max(0) {
            let len = r.int()?;
            rows.push((0..len.max(0)).map(|_| r.int()).collect::<Result<Vec<_>>>()?);
        }
        Ok(WeaponTable { rows })
    }

    /// The installed damage file can contain a complete extra row after its declared rows.
    /// Ignore a missing or malformed tail just as the original loader does.
    pub(super) fn parse_damage(data: &[u8]) -> Result<Self> {
        let mut reader = TextReader::new(data);
        let mut table = Self::read_rows(&mut reader)?;
        if table.rows.len() == Self::PACK_DAMAGE_ROWS && !reader.only_blanks_left() {
            if let Some(row) = Self::extra_damage_row(&mut reader) {
                table.rows.push(row);
            }
        }
        Ok(table)
    }

    fn extra_damage_row(r: &mut TextReader<'_>) -> Option<Vec<i32>> {
        let len = usize::try_from(r.int().ok()?).ok()?;
        if len == 0 || len > Self::PACK_DAMAGE_MAX_LEN || len % 8 != 0 {
            return None;
        }
        let mut row = Vec::with_capacity(len);
        for _ in 0..len {
            let value = r.int().ok()?;
            if !(0..=Self::PACK_DAMAGE_MAX_RESULT).contains(&value) {
                return None;
            }
            row.push(value);
        }
        (r.only_blanks_left() && row.iter().any(|&v| v != 0)).then_some(row)
    }

    /// Rows a pack-supplied hit table must have: one per weapon row the simulation can select (rows 0 to 7) plus
    /// the ninth row used by the optional twin-pistol rule.
    pub const PACK_HIT_ROWS: usize = 9;
    /// Longest row (ranges in tiles) a pack-supplied hit table may have. A longer row is never read further than
    /// the byte-sized range index allows, so this bound only keeps files small and reviewable.
    pub const PACK_HIT_MAX_RANGES: usize = 32;
    /// Largest hit chance a pack-supplied cell may have (a percentage).
    pub const PACK_HIT_MAX_CHANCE: i32 = 100;

    /// Strict parse of a pack-supplied `HIT_TABLE` (docs/status/stage5-step1.md). Same token syntax as [`parse`]
    /// (count, then per row a length and that many ints), but every deviation is an error: exactly
    /// [`PACK_HIT_ROWS`] rows, each of 1 to [`PACK_HIT_MAX_RANGES`] cells, every cell in
    /// `0..=PACK_HIT_MAX_CHANCE`, at least one cell above zero per row (a weapon that can never hit is almost
    /// certainly a mistake), and nothing after the last row. Errors name the row and cell.
    pub fn parse_pack_hit(data: &[u8]) -> Result<WeaponTable> {
        let bad = |m: String| crate::Error::Invalid(m);
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if n != Self::PACK_HIT_ROWS as i32 {
            return Err(bad(format!("hit table has {n} rows, expected {}", Self::PACK_HIT_ROWS)));
        }
        let mut rows = Vec::with_capacity(Self::PACK_HIT_ROWS);
        for row in 0..Self::PACK_HIT_ROWS {
            let len = r.int()?;
            if !(1..=Self::PACK_HIT_MAX_RANGES as i32).contains(&len) {
                return Err(bad(format!("hit table row {row} has length {len}, expected 1 to {}", Self::PACK_HIT_MAX_RANGES)));
            }
            let mut cells = Vec::with_capacity(len as usize);
            for col in 0..len {
                let v = r.int()?;
                if !(0..=Self::PACK_HIT_MAX_CHANCE).contains(&v) {
                    return Err(bad(format!("hit table row {row} cell {col} is {v}, expected 0 to {}", Self::PACK_HIT_MAX_CHANCE)));
                }
                cells.push(v);
            }
            if cells.iter().all(|&v| v == 0) {
                return Err(bad(format!("hit table row {row} never hits (every cell is 0)")));
            }
            rows.push(cells);
        }
        if !r.only_blanks_left() {
            return Err(bad("hit table has data after its last row".into()));
        }
        Ok(WeaponTable { rows })
    }

    /// Rows a pack-supplied damage table must have: the rows 0 to 7 the simulation selects (the installed file
    /// can carry an optional ninth row; the pack format requires eight).
    pub const PACK_DAMAGE_ROWS: usize = 8;
    /// Each damage row has 8 entries per range (the draw is `range * 8 + (random & 7)`), so its length is a
    /// multiple of 8, at most 32 ranges.
    pub const PACK_DAMAGE_MAX_LEN: usize = 8 * Self::PACK_HIT_MAX_RANGES;
    /// Highest damage result (1 winded, 2 lightly wounded, 3 badly wounded, 4 dead).
    pub const PACK_DAMAGE_MAX_RESULT: i32 = 4;

    /// Strict parse of a pack-supplied `DAMAGE_TABLE`: exactly [`PACK_DAMAGE_ROWS`] rows, each of a length that is
    /// a non-zero multiple of 8 up to [`PACK_DAMAGE_MAX_LEN`], every cell 0 to [`PACK_DAMAGE_MAX_RESULT`], at least
    /// one non-zero cell per row, nothing after the last row.
    pub fn parse_pack_damage(data: &[u8]) -> Result<WeaponTable> {
        let bad = |m: String| crate::Error::Invalid(m);
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if n != Self::PACK_DAMAGE_ROWS as i32 {
            return Err(bad(format!("damage table has {n} rows, expected {}", Self::PACK_DAMAGE_ROWS)));
        }
        let mut rows = Vec::with_capacity(Self::PACK_DAMAGE_ROWS);
        for row in 0..Self::PACK_DAMAGE_ROWS {
            let len = r.int()?;
            if len <= 0 || len % 8 != 0 || len > Self::PACK_DAMAGE_MAX_LEN as i32 {
                return Err(bad(format!("damage table row {row} has length {len}, expected a multiple of 8 from 8 to {}", Self::PACK_DAMAGE_MAX_LEN)));
            }
            let mut cells = Vec::with_capacity(len as usize);
            for col in 0..len {
                let v = r.int()?;
                if !(0..=Self::PACK_DAMAGE_MAX_RESULT).contains(&v) {
                    return Err(bad(format!("damage table row {row} cell {col} is {v}, expected 0 to {}", Self::PACK_DAMAGE_MAX_RESULT)));
                }
                cells.push(v);
            }
            if cells.iter().all(|&v| v == 0) {
                return Err(bad(format!("damage table row {row} never does damage (every cell is 0)")));
            }
            rows.push(cells);
        }
        if !r.only_blanks_left() {
            return Err(bad("damage table has data after its last row".into()));
        }
        Ok(WeaponTable { rows })
    }

    /// Cross-check of a pack's hit and damage tables: wherever row `i` of the hit table has a chance above 0 at
    /// range `r`, the damage row needs its 8 entries for that range (length at least `8 * (r + 1)`), otherwise a
    /// hit at that range would always do nothing.
    pub fn cross_check_pack(hit: &WeaponTable, damage: &WeaponTable) -> Result<()> {
        // Only the required damage rows can invalidate a pack. GC2 falls back to the pistol
        // for both lookups when the install's optional tail cannot cover the pack's hit ranges.
        for (row, (h, d)) in hit.rows.iter().zip(&damage.rows).take(Self::PACK_DAMAGE_ROWS).enumerate() {
            if let Some(last) = h.iter().rposition(|&c| c > 0) {
                if d.len() < 8 * (last + 1) {
                    return Err(crate::Error::Invalid(format!(
                        "hit table row {row} can hit at range {last} but damage table row {row} has {} entries, needs {}",
                        d.len(),
                        8 * (last + 1)
                    )));
                }
            }
        }
        Ok(())
    }
}

/// One result of a combat animation (4 bytes in the game).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct CartResult {
    /// `+0` result id (0 head pulled back … 12 get up from fall).
    pub id: u8,
    /// `+1` trigger frame.
    pub trigger_frame: u8,
    /// "Wait time" column: read into a local and **ignored**.
    pub wait_time: u8,
    /// `+2` miss turns.
    pub miss_turns: u8,
    /// `+3` damage.
    pub damage: u8,
}

/// One attack type (0x14-byte record): four result lists, each `u8 count` + pointer to `count` results.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct AttackType {
    /// The attack-type-id column is read into a local that is then reused as loop counter — **ignored**; records are
    /// stored in file order.
    pub id: i32,
    /// Count `+0`, list `+0x04`: non-hit results from behind.
    pub miss_behind: Vec<CartResult>,
    /// Count `+2`, list `+0x0C`: hit results from behind.
    pub hit_behind: Vec<CartResult>,
    /// Count `+1`, list `+0x08`: non-hit results from the front.
    pub miss_front: Vec<CartResult>,
    /// Count `+3`, list `+0x10`: hit results from the front.
    pub hit_front: Vec<CartResult>,
}

/// `CART.txt`: count at `+0x00`, record array at `+0x04`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Cart {
    pub attacks: Vec<AttackType>,
}

impl Cart {
    pub fn parse(data: &[u8]) -> Result<Cart> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        let mut attacks = Vec::new();
        for _ in 0..n.max(0) {
            let mut a = AttackType { id: r.int()?, ..Default::default() };
            for list in [&mut a.miss_behind, &mut a.hit_behind, &mut a.miss_front, &mut a.hit_front] {
                let count = u8_(&mut r)?;
                for _ in 0..count {
                    list.push(CartResult {
                        id: u8_(&mut r)?,
                        trigger_frame: u8_(&mut r)?,
                        wait_time: u8_(&mut r)?,
                        miss_turns: u8_(&mut r)?,
                        damage: u8_(&mut r)?,
                    });
                }
            }
            attacks.push(a);
        }
        Ok(Cart { attacks })
    }

    /// Attack types a pack-supplied `CART` has: exactly 16 (the melee code names types 0 to 15 and the saved record
    /// holds 16).
    pub const PACK_ATTACKS: usize = 16;
    /// Results per list: 1 to 16 (an empty list is a division by zero in the original, a stub here).
    pub const PACK_MAX_RESULTS: i32 = 16;
    /// Result ids the receiver's reaction code knows (0 to 12).
    pub const PACK_MAX_ID: i32 = 12;
    pub const PACK_MAX_FRAME: i32 = 15;
    /// Health is four bits, so a hit takes at most 15.
    pub const PACK_MAX_DAMAGE: i32 = 15;

    /// Strict parse of a pack-supplied `CART` (the same syntax as [`Cart::parse`]; every deviation is an error that
    /// names attack type, list and result): [`Self::PACK_ATTACKS`] attack types whose id column equals their
    /// position, four non-empty lists each (file order: miss from behind, hit from behind, miss from the front, hit
    /// from the front) of 1 to [`Self::PACK_MAX_RESULTS`] results `id, trigger frame, wait, miss turns, damage` with
    /// id 0 to [`Self::PACK_MAX_ID`], frame 0 to [`Self::PACK_MAX_FRAME`], wait 0 (the original ignores it), miss
    /// turns 0 or 1 (only bit 0 is used), damage 0 to [`Self::PACK_MAX_DAMAGE`] (nothing in a miss list), and
    /// nothing after the last result.
    pub fn parse_pack(data: &[u8]) -> Result<Cart> {
        let bad = |m: String| crate::Error::Invalid(m);
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if n != Self::PACK_ATTACKS as i32 {
            return Err(bad(format!("cart table has {n} attack types, expected {}", Self::PACK_ATTACKS)));
        }
        const LISTS: [&str; 4] = ["miss from behind", "hit from behind", "miss from the front", "hit from the front"];
        let mut attacks = Vec::with_capacity(Self::PACK_ATTACKS);
        for t in 0..Self::PACK_ATTACKS {
            let id = r.int()?;
            if id != t as i32 {
                return Err(bad(format!("cart attack type {t} has id {id}, expected {t} (file order is the id)")));
            }
            let mut a = AttackType { id, ..Default::default() };
            for (l, list) in [&mut a.miss_behind, &mut a.hit_behind, &mut a.miss_front, &mut a.hit_front].into_iter().enumerate() {
                let count = r.int()?;
                if !(1..=Self::PACK_MAX_RESULTS).contains(&count) {
                    return Err(bad(format!("cart attack type {t} list \"{}\" has {count} results, expected 1 to {}", LISTS[l], Self::PACK_MAX_RESULTS)));
                }
                for k in 0..count {
                    let mut cell = |name: &str, max: i32| -> Result<u8> {
                        let v = r.int()?;
                        if !(0..=max).contains(&v) {
                            return Err(bad(format!("cart attack type {t} list \"{}\" result {k}: {name} is {v}, expected 0 to {max}", LISTS[l])));
                        }
                        Ok(v as u8)
                    };
                    let res = CartResult {
                        id: cell("id", Self::PACK_MAX_ID)?,
                        trigger_frame: cell("frame index", Self::PACK_MAX_FRAME)?,
                        wait_time: cell("wait time", 0)?,
                        miss_turns: cell("miss turns", 1)?,
                        damage: cell("damage", if l % 2 == 0 { 0 } else { Self::PACK_MAX_DAMAGE })?,
                    };
                    list.push(res);
                }
            }
            attacks.push(a);
        }
        if !r.only_blanks_left() {
            return Err(bad("cart table has data after its last result".into()));
        }
        Ok(Cart { attacks })
    }
}

/// `graphics\actions.txt`: 13 rows × 51 shorts at object `+0x04` (game `+0x1E9C`). Row = weapon / carry state
/// (standard, rifle, shotgun, violin & tommy, bbb, club, …, on fire), column = action (walk, run, stand, flee,
/// …; header line of the file). Values are animation ids, -1 = none. The trailing `# name` of each line is not
/// read because exactly 51 numbers are read per row.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Actions {
    pub rows: Vec<[i16; 51]>,
}

impl Actions {
    pub const ROWS: usize = 13;
    pub const COLS: usize = 51;

    pub fn parse(data: &[u8]) -> Result<Actions> {
        let mut r = TextReader::new(data);
        let mut rows = Vec::with_capacity(Self::ROWS);
        for _ in 0..Self::ROWS {
            let mut row = [0i16; 51];
            for v in row.iter_mut() {
                *v = i16_(&mut r)?;
            }
            rows.push(row);
        }
        Ok(Actions { rows })
    }

    /// The most animations a table can name (an animation number is one byte).
    pub const PACK_MAX_ANIM: i32 = 255;

    /// A pack-supplied table (family `ACTIONS`): exactly 13 rows of 51 numbers, each -1 (the action does not exist
    /// for that body set; `tick::people::anim_index` then uses the first body set that has it) or an animation number
    /// 0 to 255; column 0 (walking), 1 (running) and 2 (standing) must exist in every row, as the engine's goals
    /// start them on every body. Text after the numbers of a line, from a `#`, is ignored by the reader, so a pack may
    /// name the columns there. Nothing else may follow the last row. The animation numbers are checked against the
    /// pack's actor description by the caller that has both (`Tables::cross_check_pack` knows only the table).
    pub fn parse_pack(data: &[u8]) -> Result<Actions> {
        let bad = |m: String| crate::Error::Invalid(m);
        let mut r = TextReader::new(data);
        let mut rows = Vec::with_capacity(Self::ROWS);
        for row_no in 0..Self::ROWS {
            let mut row = [0i16; 51];
            for (col, v) in row.iter_mut().enumerate() {
                let n = r.int().map_err(|e| bad(format!("actions row {row_no} column {col}: {e}")))?;
                if !(-1..=Self::PACK_MAX_ANIM).contains(&n) || (col < 3 && n < 0) {
                    return Err(bad(format!("actions row {row_no} column {col} is {n}, expected {} to {}", if col < 3 { 0 } else { -1 }, Self::PACK_MAX_ANIM)));
                }
                *v = n as i16;
            }
            rows.push(row);
        }
        if !r.only_blanks_left() {
            return Err(bad("actions table has data after its last row".into()));
        }
        Ok(Actions { rows })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    #[test]
    fn optional_damage_row_must_be_complete() {
        let base = format!("8 {}", "8 1 0 0 0 0 0 0 0 ".repeat(8));
        let parse = |tail: &str| WeaponTable::parse_damage(format!("{base}{tail}").as_bytes()).unwrap();
        assert_eq!(parse("8 0 0 1 0 0 0 0 0").rows.len(), 9);
        for tail in ["", "8 1 2", "8 0 0 0 0 0 0 0 5", "264", "8 0 0 0 0 0 0 0 0"] {
            assert_eq!(parse(tail).rows.len(), 8);
        }
    }

    #[test]
    fn weapon_tables() {
        let Some(g) = crate::test_game_dir() else { return };
        let h = WeaponTable::parse(&load(&g, files::HIT_TABLE).unwrap()).unwrap();
        assert_eq!(h.rows.len(), 9);
        assert!(h.rows.iter().all(|r| r.len() == 8));
        let d = WeaponTable::parse(&load(&g, files::DAMAGE_TABLE).unwrap()).unwrap();
        assert_eq!(d.rows.len(), 8);
        assert!(d.rows.iter().all(|r| r.len() == 56));
        assert!(d.rows.iter().all(|r| !r.is_empty()));
    }

    fn hit_text(rows: &[&[i32]]) -> String {
        let mut t = format!("# test table\n{}\n", rows.len());
        for r in rows {
            t += &format!("{}\n{}\n", r.len(), r.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "));
        }
        t
    }

    #[test]
    fn pack_hit_table_accepts_a_valid_table_and_rejects_each_fault() {
        let good: Vec<&[i32]> = vec![&[90, 60, 30]; 9];
        let t = WeaponTable::parse_pack_hit(hit_text(&good).as_bytes()).unwrap();
        assert_eq!(t.rows.len(), 9);
        assert_eq!(t.rows[8], vec![90, 60, 30]);
        // the lenient parser reads the same rows
        assert_eq!(WeaponTable::parse(hit_text(&good).as_bytes()).unwrap(), t);
        // trailing comment lines are fine
        let mut text = hit_text(&good);
        text += "# end\n\n";
        assert!(WeaponTable::parse_pack_hit(text.as_bytes()).is_ok());
        let err = |text: String| WeaponTable::parse_pack_hit(text.as_bytes()).unwrap_err().to_string();
        assert!(err(hit_text(&good[..8])).contains("8 rows"));
        let mut rows = good.clone();
        let empty: &[i32] = &[];
        rows[3] = empty;
        assert!(err(hit_text(&rows)).contains("row 3 has length 0"));
        let long = [1i32; 33];
        rows[3] = &long;
        assert!(err(hit_text(&rows)).contains("row 3 has length 33"));
        rows[3] = &[10, 101];
        assert!(err(hit_text(&rows)).contains("row 3 cell 1 is 101"));
        rows[3] = &[10, -1];
        assert!(err(hit_text(&rows)).contains("row 3 cell 1 is -1"));
        rows[3] = &[0, 0];
        assert!(err(hit_text(&rows)).contains("row 3 never hits"));
        assert!(err(hit_text(&good) + "7\n").contains("after its last row"));
        assert!(err(hit_text(&good).replacen("90 60 30", "90 x 30", 1)).contains("expected a number"));
        assert!(err(String::new()).contains("expected a number"));
        // too few cells: the next token is the next row's length, so the row after it breaks
        assert!(WeaponTable::parse_pack_hit(hit_text(&good).replacen("3\n90 60 30", "4\n90 60 30", 1).as_bytes()).is_err());
    }

    /// A valid pack `CART`: 16 attack types with four one-result lists; `edit(t, list, field, value)` may change a cell.
    fn cart_text(edit: &dyn Fn(usize, usize, usize, i32) -> i32) -> String {
        let mut text = "16\n".to_string();
        for t in 0..16 {
            text += &format!("{t}\n");
            for l in 0..4 {
                let cell = |f: usize, v: i32| edit(t, l, f, v);
                let damage = if l % 2 == 1 { 3 } else { 0 };
                text += &format!("1\n{} {} {} {} {}\n", cell(0, 7), cell(1, 2), cell(2, 0), cell(3, 1), cell(4, damage));
            }
        }
        text
    }

    #[test]
    fn pack_cart_accepts_a_valid_table_and_rejects_each_fault() {
        let good = cart_text(&|_, _, _, v| v);
        let c = Cart::parse_pack(good.as_bytes()).unwrap();
        assert_eq!(c.attacks.len(), 16);
        assert_eq!((c.attacks[5].hit_front[0].id, c.attacks[5].hit_front[0].damage, c.attacks[5].miss_front[0].damage), (7, 3, 0));
        // the lenient parser reads the same table
        assert_eq!(Cart::parse(good.as_bytes()).unwrap(), c);
        assert!(Cart::parse_pack((good.clone() + "# end\n").as_bytes()).is_ok());
        let err = |text: String| Cart::parse_pack(text.as_bytes()).unwrap_err().to_string();
        let fault = |t: usize, l: usize, f: usize, v: i32| err(cart_text(&|tt, ll, ff, d| if (tt, ll, ff) == (t, l, f) { v } else { d }));
        assert!(fault(3, 1, 0, 13).contains("attack type 3 list \"hit from behind\" result 0: id is 13"));
        assert!(fault(3, 1, 1, 16).contains("frame index is 16"));
        assert!(fault(3, 2, 2, 1).contains("list \"miss from the front\" result 0: wait time is 1"));
        assert!(fault(3, 0, 3, 2).contains("miss turns is 2"));
        assert!(fault(3, 3, 4, 16).contains("damage is 16"));
        assert!(fault(3, 0, 4, 1).contains("list \"miss from behind\" result 0: damage is 1, expected 0 to 0"));
        assert!(fault(3, 0, 0, -1).contains("id is -1"));
        assert!(err(good.replacen("16\n0\n", "15\n0\n", 1)).contains("15 attack types"));
        assert!(err(good.replacen("\n2\n1\n", "\n9\n1\n", 1)).contains("attack type 2 has id 9"));
        assert!(err(good.replacen("0\n1\n7 2 0 1 0\n", "0\n0\n", 1)).contains("has 0 results"));
        assert!(err(good.replacen("0\n1\n7 2 0 1 0\n", "0\n17\n", 1)).contains("has 17 results"));
        assert!(err(good.clone() + "7\n").contains("after its last result"));
        assert!(err(String::new()).contains("expected a number"));
        assert!(err(good[..good.len() - 8].to_string()).contains("expected a number"));
    }

    #[test]
    fn pack_damage_table_accepts_a_valid_table_and_rejects_each_fault() {
        let row = |n: usize| (0..n).map(|i| (i % 5) as i32).collect::<Vec<_>>();
        let rows: Vec<Vec<i32>> = (0..8).map(|_| row(16)).collect();
        let text = |rows: &[Vec<i32>]| hit_text(&rows.iter().map(|r| r.as_slice()).collect::<Vec<_>>());
        assert_eq!(WeaponTable::parse_pack_damage(text(&rows).as_bytes()).unwrap().rows, rows);
        let err = |rows: &[Vec<i32>]| WeaponTable::parse_pack_damage(text(rows).as_bytes()).unwrap_err().to_string();
        assert!(err(&rows[..7]).contains("7 rows"));
        let mut r = rows.clone();
        r[2] = row(12);
        assert!(err(&r).contains("row 2 has length 12"));
        r[2] = vec![1; 264];
        assert!(err(&r).contains("row 2 has length 264"));
        r[2] = vec![];
        assert!(err(&r).contains("row 2 has length 0"));
        r[2] = vec![5; 8];
        assert!(err(&r).contains("row 2 cell 0 is 5"));
        r[2] = vec![0; 8];
        assert!(err(&r).contains("row 2 never does damage"));
        assert!(WeaponTable::parse_pack_damage((text(&rows) + "1\n").as_bytes()).is_err());
    }

    #[test]
    fn pack_hit_and_damage_tables_are_cross_checked() {
        let hit = WeaponTable { rows: vec![vec![50, 40, 30], vec![50, 0, 0]] };
        let ok = WeaponTable { rows: vec![vec![1; 24], vec![1; 8]] };
        assert!(WeaponTable::cross_check_pack(&hit, &ok).is_ok());
        let short = WeaponTable { rows: vec![vec![1; 16], vec![1; 8]] };
        let e = WeaponTable::cross_check_pack(&hit, &short).unwrap_err().to_string();
        assert!(e.contains("row 0 can hit at range 2") && e.contains("needs 24"), "{e}");
    }

    #[test]
    fn optional_damage_tail_does_not_reject_a_compatible_hit_pack() {
        let hit = WeaponTable::parse_pack_hit(hit_text(&[&[1, 1][..]; 9]).as_bytes()).unwrap();
        let rows = vec![vec![1; 16]; 8];
        let mut text = hit_text(&rows.iter().map(Vec::as_slice).collect::<Vec<_>>());
        text.push_str("8\n1 1 1 1 1 1 1 1\n");
        let damage = WeaponTable::parse_damage(text.as_bytes()).unwrap();
        assert_eq!(damage.rows.len(), 9);
        WeaponTable::cross_check_pack(&hit, &damage).unwrap();
    }

    fn actions_text(edit: &dyn Fn(&mut Vec<Vec<i32>>)) -> String {
        let mut rows: Vec<Vec<i32>> = (0..13).map(|_| (0..51).collect()).collect();
        edit(&mut rows);
        let mut out = String::from("# test table\n");
        for r in &rows {
            out += &r.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ");
            out += " # row name\n";
        }
        out
    }

    #[test]
    fn pack_actions_accept_a_valid_table_and_reject_each_fault() {
        let ok = Actions::parse_pack(actions_text(&|_| {}).as_bytes()).unwrap();
        assert_eq!((ok.rows.len(), ok.rows[12][50], ok.rows[0][2]), (13, 50, 2));
        let err = |edit: &dyn Fn(&mut Vec<Vec<i32>>)| Actions::parse_pack(actions_text(edit).as_bytes()).unwrap_err().to_string();
        assert!(err(&|r| { r.pop(); }).contains("row 12 column 0"));
        assert!(err(&|r| r[4][7] = 256).contains("row 4 column 7 is 256"));
        assert!(err(&|r| r[4][7] = -2).contains("row 4 column 7 is -2"));
        assert!(err(&|r| r[1][1] = -1).contains("row 1 column 1 is -1, expected 0 to 255"));
        assert!(Actions::parse_pack(actions_text(&|r| r[1][30] = -1).as_bytes()).is_ok());
        assert!(Actions::parse_pack((actions_text(&|_| {}) + "5\n").as_bytes()).unwrap_err().to_string().contains("after its last row"));
    }

    #[test]
    fn cart_and_actions() {
        let Some(g) = crate::test_game_dir() else { return };
        let c = Cart::parse(&load(&g, files::CART).unwrap()).unwrap();
        assert_eq!(c.attacks.len(), 16);
        let a = &c.attacks[0];
        assert_eq!((a.miss_behind.len(), a.hit_behind.len()), (3, 3));
        let ac = Actions::parse(&load(&g, files::ACTIONS).unwrap()).unwrap();
        assert!(ac.rows.iter().all(|row| row.len() > 50));
    }
}
