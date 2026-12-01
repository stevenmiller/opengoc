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
pub struct WeaponTable {
    /// One row per weapon (pistol, tommy gun, rifle, shotgun, fist, bat/crowbar, knife, kick[, twin pistols]).
    /// Hit table: hit chance per range; damage table: result per `range * 8 + rand(0..7)`
    /// (1 winded, 2 lightly wounded, 3 badly wounded, 4 dead).
    pub rows: Vec<Vec<i32>>,
}

impl WeaponTable {
    pub fn parse(data: &[u8]) -> Result<WeaponTable> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        let mut rows = Vec::new();
        for _ in 0..n.max(0) {
            let len = r.int()?;
            rows.push((0..len.max(0)).map(|_| r.int()).collect::<Result<Vec<_>>>()?);
        }
        Ok(WeaponTable { rows })
    }
}

/// One result of a combat animation (4 bytes in the game).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
}

/// `graphics\actions.txt`: 13 rows × 51 shorts at object `+0x04` (game `+0x1E9C`). Row = weapon / carry state
/// (standard, rifle, shotgun, violin & tommy, bbb, club, …, on fire), column = action (walk, run, stand, flee,
/// …; header line of the file). Values are animation ids, -1 = none. The trailing `# name` of each line is not
/// read because exactly 51 numbers are read per row.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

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
