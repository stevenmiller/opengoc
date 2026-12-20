// SPDX-License-Identifier: GPL-3.0-or-later
//! A measuring aid for the art audit (docs/status/art-audit.md): with `OPENGOC_TRACE_PLACEHOLDERS=<file>` set, every
//! sprite or tile the frame draws that is one of the pack generator's numbered stand-in squares
//! (`tools/make_placeholder_pack.py`: a 32 x 32 square with a light border and its number in 3 x 5 digits) is counted
//! by that number, and the counts are written to `<file>` (and stderr) when the program ends. Without the variable one
//! atomic load per drawn sprite is all it costs. It recognises only that one pattern: other stand-ins (flat bitmaps,
//! the glyph fonts, the car squares) are found from the pack's files and the street draw log instead.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

static STATE: AtomicU8 = AtomicU8::new(0); // 0 not looked at yet, 1 off, 2 on
static SEEN: Mutex<BTreeMap<u32, u64>> = Mutex::new(BTreeMap::new());

const DIGITS: [&str; 10] = [
    "111101101101111", "010110010010111", "111001111100111", "111001111001111", "101101111001001",
    "111100111001111", "111100111101111", "111001001001001", "111101111101111", "111101111001111",
];
const SIZE: usize = 32;
const BORDER: u8 = 192;
const FILL: u8 = 32;
const INK: u8 = 255;

fn on() -> bool {
    match STATE.load(Ordering::Relaxed) {
        0 => {
            let set = std::env::var_os("OPENGOC_TRACE_PLACEHOLDERS").is_some_and(|v| !v.is_empty());
            STATE.store(if set { 2 } else { 1 }, Ordering::Relaxed);
            set
        }
        s => s == 2,
    }
}

/// The number of a generated stand-in square, or `None` for any other picture.
pub fn square_number(px: &[u8], w: usize, h: usize) -> Option<u32> {
    if w != SIZE || h != SIZE || px.len() < SIZE * SIZE {
        return None;
    }
    let at = |x: usize, y: usize| px[y * SIZE + x];
    if (0..SIZE).any(|i| at(i, 0) != BORDER || at(i, SIZE - 1) != BORDER || at(0, i) != BORDER || at(SIZE - 1, i) != BORDER) {
        return None;
    }
    let mut number = 0u32;
    let mut digits = 0;
    for pos in 0..5 {
        let mut bits = String::new();
        for y in 0..5 {
            for x in 0..3 {
                bits.push(if at(3 + pos * 5 + x, 13 + y) == INK { '1' } else { '0' });
            }
        }
        if bits.bytes().all(|b| b == b'0') {
            break;
        }
        number = number * 10 + DIGITS.iter().position(|d| *d == bits)? as u32;
        digits += 1;
    }
    // the interior is the fill colour outside the digits
    let clean = (1..SIZE - 1).all(|y| (1..SIZE - 1).all(|x| {
        let in_digit = (13..18).contains(&y) && (3..3 + 5 * digits).contains(&x);
        in_digit || at(x, y) == FILL
    }));
    (digits > 0 && clean).then_some(number)
}

/// Called for each drawn picture; counts a stand-in square.
pub fn note(px: &[u8], w: i32, h: i32) {
    if !on() || w != SIZE as i32 || h != SIZE as i32 {
        return;
    }
    if let Some(n) = square_number(px, SIZE, SIZE) {
        *SEEN.lock().unwrap_or_else(|e| e.into_inner()).entry(n).or_default() += 1;
    }
}

/// `<number>\t<times drawn>` per line, sorted by number.
pub fn report() -> String {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(n, c)| format!("{n}\t{c}\n")).collect()
}

/// Writes [`report`] to the file named by the variable (and says so on stderr). Nothing without the variable.
pub fn finish() {
    if !on() {
        return;
    }
    let text = report();
    eprintln!("placeholder squares drawn: {} numbers", text.lines().count());
    if let Some(file) = std::env::var_os("OPENGOC_TRACE_PLACEHOLDERS").filter(|v| !v.is_empty()) {
        if let Err(e) = std::fs::write(&file, text) {
            eprintln!("could not write the placeholder trace to {}: {e}", file.to_string_lossy());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(number: u32) -> Vec<u8> {
        let mut p = vec![FILL; SIZE * SIZE];
        for i in 0..SIZE {
            p[i] = BORDER;
            p[(SIZE - 1) * SIZE + i] = BORDER;
            p[i * SIZE] = BORDER;
            p[i * SIZE + SIZE - 1] = BORDER;
        }
        for (pos, c) in number.to_string().chars().enumerate() {
            let d = DIGITS[c.to_digit(10).unwrap() as usize].as_bytes();
            for y in 0..5 {
                for x in 0..3 {
                    if d[y * 3 + x] == b'1' {
                        p[(13 + y) * SIZE + 3 + pos * 5 + x] = INK;
                    }
                }
            }
        }
        p
    }

    #[test]
    fn numbered_squares_are_read_back_and_other_pictures_are_not() {
        for n in [0, 7, 10, 255, 8191, 24_017, 99_999] {
            assert_eq!(square_number(&square(n), 32, 32), Some(n), "{n}");
        }
        let mut damaged = square(42);
        damaged[20 * SIZE + 20] = 7;
        assert_eq!(square_number(&damaged, 32, 32), None);
        assert_eq!(square_number(&vec![FILL; SIZE * SIZE], 32, 32), None);
        assert_eq!(square_number(&square(5), 31, 32), None);
    }

    #[test]
    fn report_lists_counts_by_number() {
        STATE.store(2, Ordering::Relaxed);
        let sq = square(31_337);
        note(&sq, 32, 32);
        note(&sq, 32, 32);
        assert!(report().lines().any(|l| l == "31337\t2"));
        STATE.store(0, Ordering::Relaxed);
    }
}
