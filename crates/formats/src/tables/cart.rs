// SPDX-License-Identifier: GPL-3.0-or-later
//! The cart-attack table `Data\Cart.txt` (loader `0x464A80`, `this` = game `+0x6F70`; `Game_new_city` 0x654C50 runs
//! it in its step 3, and `Game_load` 0x450F80 loads it too). Spec: `docs/formats/tables.md` "CART.txt — 0x464A80".
//!
//! The file holds a count of attack types, then per attack type its id and four result lists in the order
//! `+0x04`, `+0x0C`, `+0x08`, `+0x10` (i.e. list 0, 2, 1, 3 of the saved record `formats::save::city::CartAttack`).
//! Each list is a count and that many results of five numbers `id, trigger frame, wait time, miss turns, damage`; the
//! saved form keeps four of them (`id, frame, miss, damage`) — the wait time is read into a local the game never
//! stores. Measured against the emulator's save of a generated city (chunk 2's cart records: 16 attacks, the list
//! order and the four stored values as above).

use crate::save::city::CartAttack;
use crate::xtx::TextReader;
use crate::Result;

/// The four lists of one attack as the file lists them: the saved index of each.
const FILE_LISTS: [usize; 4] = [0, 2, 1, 3];

pub fn parse(data: &[u8]) -> Result<Vec<CartAttack>> {
    let mut r = TextReader::new(data);
    let n = r.int()?;
    if !(0..=64).contains(&n) {
        return Err(crate::Error::Invalid(format!("cart table: {n} attack types")));
    }
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let _id = r.int()?; // the game ignores the id: the file order is used
        let mut lists: [Vec<[u8; 4]>; 4] = Default::default();
        for &at in &FILE_LISTS {
            let count = r.int()?;
            if !(0..=64).contains(&count) {
                return Err(crate::Error::Invalid(format!("cart table: {count} results in a list")));
            }
            lists[at] = (0..count)
                .map(|_| {
                    let id = r.int()?;
                    let frame = r.int()?;
                    let _wait = r.int()?;
                    let miss = r.int()?;
                    let damage = r.int()?;
                    Ok([id as u8, frame as u8, miss as u8, damage as u8])
                })
                .collect::<Result<_>>()?;
        }
        out.push(CartAttack { lists });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_four_lists_in_the_files_order() {
        let text = b"2\r\n\
            0\t# Attack Type ID\r\n\
            2\t# Number of results\r\n\
            7 0 0 0 0\t# Do nothing\r\n\
            1 3 0 1 1\t# Head hit\r\n\
            1\t# Number of results\r\n\
            2 0 0 0 0\r\n\
            1\t# Number of results\r\n\
            4 3 0 1 1\r\n\
            1\t# Number of results\r\n\
            5 0 9 1 2\r\n\
            1\r\n\
            0\r\n\
            0\r\n\
            0\r\n\
            0\r\n";
        let v = parse(text).expect("cart");
        assert_eq!(v.len(), 2);
        // file list 1 -> saved list 0, file list 2 -> saved list 2, file list 3 -> saved list 1, file list 4 -> list 3
        assert_eq!(v[0].lists[0], vec![[7, 0, 0, 0], [1, 3, 1, 1]]);
        assert_eq!(v[0].lists[2], vec![[2, 0, 0, 0]]);
        assert_eq!(v[0].lists[1], vec![[4, 3, 1, 1]]);
        assert_eq!(v[0].lists[3], vec![[5, 0, 1, 2]]); // the wait time (9) is dropped
        assert!(v[1].lists.iter().all(Vec::is_empty));
    }
}
