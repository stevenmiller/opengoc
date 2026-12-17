// SPDX-License-Identifier: GPL-3.0-or-later
//! Encrypted text tables (`.xtx`) and the game's text-table tokenizer (docs/formats/xtx.md).

use crate::{Error, GameDir, Result};

/// Decrypts (or encrypts — the operation is its own inverse except for the leftover-byte quirk, which is also
/// symmetric) the contents of an `.xtx` file, reproducing the original's leftover-byte behaviour.
pub fn decrypt(data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    let words = data.len() / 4;
    for chunk in out[..words * 4].chunks_exact_mut(4) {
        let w = u32::from_le_bytes(chunk.try_into().unwrap()) ^ 0xFADE_DEAF;
        chunk.copy_from_slice(&w.to_le_bytes());
    }
    // The original loop NOTs the same (first leftover) byte once per leftover byte.
    for _ in 0..data.len() % 4 {
        out[words * 4] = !out[words * 4];
    }
    out
}

/// Loads a text table the way the game does: `name` is the path the code asks for (e.g. `Data\economics.txt`);
/// falls back from `.txt` to the encrypted `.xtx` (and from other extensions to `.txt`).
pub fn load(dir: &GameDir, name: &str) -> Result<Vec<u8>> {
    let lower = name.to_ascii_lowercase();
    if dir.exists(name) {
        let d = dir.read(name)?;
        return Ok(if lower.ends_with(".xtx") { decrypt(&d) } else { d });
    }
    if name.len() <= 4 {
        return Err(Error::Io(format!("{name}: not found")));
    }
    let stem = &name[..name.len() - 4];
    if lower.ends_with(".txt") {
        Ok(decrypt(&dir.read(&format!("{stem}.xtx"))?))
    } else {
        dir.read(&format!("{stem}.txt"))
    }
}

/// Token reader with the game's rules: blanks and `#` comment lines are skipped before every token.
pub struct TextReader<'a> {
    data: &'a [u8],
    pos: usize,
}

fn blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

impl<'a> TextReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        TextReader { data, pos: 0 }
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }

    /// True when only blanks and `#` comment lines remain (nothing left to read).
    pub fn only_blanks_left(&mut self) -> bool {
        self.skip();
        self.at_end()
    }

    fn skip(&mut self) {
        loop {
            while self.pos < self.data.len() && blank(self.data[self.pos]) {
                self.pos += 1;
            }
            if self.data.get(self.pos) != Some(&b'#') {
                return;
            }
            self.skip_line();
        }
    }

    /// Both readers end by skipping blanks (not comments) after the token, like the game.
    fn skip_blanks(&mut self) {
        while self.pos < self.data.len() && blank(self.data[self.pos]) {
            self.pos += 1;
        }
    }

    /// Everything up to and including the end of the current line.
    pub fn skip_line(&mut self) {
        while self.pos < self.data.len() && !matches!(self.data[self.pos], b'\r' | b'\n') {
            self.pos += 1;
        }
        if self.data.get(self.pos) == Some(&b'\r') {
            self.pos += 1;
        }
        if self.data.get(self.pos) == Some(&b'\n') {
            self.pos += 1;
        }
    }

    /// `read_int` (0x701c60): optional `-`, decimal digits, 32-bit wrapping arithmetic.
    pub fn int(&mut self) -> Result<i32> {
        #[cfg(test)]
        let at = self.pos;
        self.skip();
        let neg = self.data.get(self.pos) == Some(&b'-');
        if neg {
            self.pos += 1;
        }
        let start = self.pos;
        let mut v: i32 = 0;
        while let Some(&c) = self.data.get(self.pos) {
            if !c.is_ascii_digit() {
                break;
            }
            v = v.wrapping_mul(10).wrapping_add((c - b'0') as i32);
            self.pos += 1;
        }
        if self.pos == start {
            return Err(Error::Invalid(format!("text table: expected a number at byte {}", self.pos)));
        }
        let v = if neg { v.wrapping_neg() } else { v };
        self.skip_blanks();
        #[cfg(test)]
        trace::push(at, v.to_string());
        Ok(v)
    }

    /// `read_string` (0x701b70): up to the next TAB/CR/LF; spaces are kept.
    pub fn string(&mut self) -> Result<String> {
        #[cfg(test)]
        let at = self.pos;
        self.skip();
        let start = self.pos;
        while self.pos < self.data.len() && !matches!(self.data[self.pos], b'\t' | b'\r' | b'\n') {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(Error::Invalid(format!("text table: expected a string at byte {start}")));
        }
        let s: String = self.data[start..self.pos].iter().map(|&b| b as char).collect();
        self.skip_blanks();
        #[cfg(test)]
        trace::push(at, s.clone());
        Ok(s)
    }
}

/// Test-only record of every token read (file offset at the call, value), to compare a parser's read sequence
/// with the original loader's (emulator logs `re/extract/emu_*.tsv`).
#[cfg(test)]
pub(crate) mod trace {
    use std::cell::RefCell;

    thread_local!(static LOG: RefCell<Option<Vec<(usize, String)>>> = const { RefCell::new(None) });

    pub(crate) fn push(at: usize, v: String) {
        LOG.with(|l| {
            if let Some(l) = l.borrow_mut().as_mut() {
                l.push((at, v))
            }
        });
    }

    /// Runs `f` and returns the tokens it read.
    pub(crate) fn record<T>(f: impl FnOnce() -> T) -> (T, Vec<(usize, String)>) {
        LOG.with(|l| *l.borrow_mut() = Some(Vec::new()));
        let t = f();
        (t, LOG.with(|l| l.borrow_mut().take().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypt_is_involution_and_handles_leftovers() {
        for n in 0..9 {
            let d: Vec<u8> = (0..n).map(|i| (i as u8).wrapping_mul(37)).collect();
            assert_eq!(decrypt(&decrypt(&d)), d);
        }
        // 3 leftover bytes: only the first one is flipped (three times)
        assert_eq!(decrypt(&[0, 0, 0, 0, 0x9B, 0x65, 0x72])[4..], [0x64, 0x65, 0x72]);
        // 2 leftover bytes: flipped twice = unchanged
        assert_eq!(decrypt(&[0, 0, 0, 0, 1, 2])[4..], [1, 2]);
    }

    #[test]
    fn tokens() {
        let mut r = TextReader::new(b"# head\r\n\r\n2000\t# civilians\r\n-20\t#x\r\nPoor Hood\t# type\r\n");
        assert_eq!(r.int().unwrap(), 2000);
        assert_eq!(r.int().unwrap(), -20);
        assert_eq!(r.string().unwrap(), "Poor Hood");
        assert!(r.int().is_err());
    }

    #[test]
    fn constants_table_decrypts() {
        let Some(g) = crate::test_game_dir() else { return };
        let d = load(&g, "Data\\constants.txt").or_else(|_| load(&g, "Data\\Constants.txt")).unwrap();
        let mut r = TextReader::new(&d);
        assert_eq!(r.int().unwrap(), 2000); // civilian count
        assert_eq!(r.int().unwrap(), 12); // judge count
    }
}
