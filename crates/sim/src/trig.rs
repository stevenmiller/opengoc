// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-point trigonometry tables built at start-up by `Trig_tables_init` (0x6AF560).
//!
//! The original computes them with the x87 FPU (80-bit `fsin`/`fcos`/`fptan`) using the constant
//! `PI = 3.1415926536` (10 decimals, at 0x781168) and stores 32-bit integers. Here they are computed with `f64`;
//! the results can only differ where a value lands within ~1e-11 of a rounding boundary.
//! Margin check (run 50 d2, instead of a memory dump of the running game, which the emulator cannot give: it stubs
//! 0x6AF560): every entry that is not exact (0 and `cos 0`) lies at least 3.3e-7 from its rounding boundary (the
//! closest is `tan[32]` = 65536.00000033 before truncation, because PI is short by 1e-11); the error of `f64` and of
//! the x87's 80-bit `fsin`/`fcos`/`fptan` is below 1e-10 here, so both give the same integers.

/// The program's value of pi.
pub const PI: f64 = 3.1415926536;

/// Entries per row of [`Tables::sine_rows`] (0x141).
pub const ROW: usize = 321;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
    /// Global 0x8FCE80: 8 rows of 321 (`n = 2, 4, … 256`). Entries `0..5n/4` = `sin(i·PI/(n/2))·65536`, rounded
    /// half away from zero; entry 320 = `tan(PI/n)·131072`, rounded the same way (after a store as double).
    /// Unwritten entries stay 0 (static zero-initialised memory).
    pub sine_rows: Vec<[i32; ROW]>,
    /// Global 0x8FCDF8: 33 entries `cos(j·PI/128)·65536`, truncated toward zero.
    pub cos: [i32; 33],
    /// Global 0x8FCD70: 33 entries `tan(j·PI/128)·65536`, truncated toward zero.
    pub tan: [i32; 33],
}

/// `x + 0.5` or `x - 0.5` (by sign, as the original's FCOM/FADD/FSUB), then truncate (`__ftol`).
fn round_away(x: f64) -> i32 {
    (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32
}

impl Tables {
    pub fn build() -> Tables {
        let mut sine_rows = Vec::with_capacity(8);
        let mut n: i32 = 2;
        for _ in 0..8 {
            let mut row = [0i32; ROW];
            let count = (n >> 2) + n;
            let half = f64::from(n >> 1);
            for i in 0..count {
                row[i as usize] = round_away((f64::from(i) * PI / half).sin() * 65536.0);
            }
            row[ROW - 1] = round_away((PI / f64::from(n)).tan() * 131072.0);
            sine_rows.push(row);
            n *= 2;
        }
        let mut cos = [0i32; 33];
        let mut tan = [0i32; 33];
        for j in 0..33 {
            let a = f64::from(j as i32) * PI * 0.0078125;
            cos[j] = (a.cos() * 65536.0) as i32;
            tan[j] = (a.tan() * 65536.0) as i32;
        }
        Tables { sine_rows, cos, tan }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_and_known_values() {
        let t = Tables::build();
        assert_eq!(t.sine_rows.len(), 8);
        // n = 4: quarter turns; sin(pi/2) = 1.0 -> 65536
        assert_eq!(t.sine_rows[1][1], 65536);
        assert_eq!(t.sine_rows[1][0], 0);
        // the last row fills exactly 320 entries, then the tan scale
        assert_ne!(t.sine_rows[7][319], 0);
        assert_eq!(t.cos[0], 65536);
        assert_eq!(t.tan[0], 0);
        // tan(32*pi/128) = tan(pi/4) ~ 1 (PI is slightly above pi, so just above 65536)
        assert!((65535..=65537).contains(&t.tan[32]));
    }

    /// Every value that is not exact lies at least 1e-7 from its rounding boundary (round half away: `x.5`;
    /// truncation: integers), far above the f64 / x87 error, so the tables equal the original's (module docs).
    #[test]
    fn rounding_margin() {
        let mut worst = f64::MAX;
        let mut n: i32 = 2;
        for _ in 0..8 {
            let half = f64::from(n >> 1);
            for i in 0..(n >> 2) + n {
                let x = (f64::from(i) * PI / half).sin() * 65536.0;
                worst = worst.min(((x.abs() - x.abs().floor()) - 0.5).abs());
            }
            let x = (PI / f64::from(n)).tan() * 131072.0;
            worst = worst.min(((x.abs() - x.abs().floor()) - 0.5).abs());
            n *= 2;
        }
        for j in 1..33 {
            let a = f64::from(j) * PI * 0.0078125;
            for x in [a.cos() * 65536.0, a.tan() * 65536.0] {
                worst = worst.min((x - x.round()).abs());
            }
        }
        assert!(worst > 1e-7, "{worst}");
    }
}
