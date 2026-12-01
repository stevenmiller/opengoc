// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/VehicleScript.vs`: vehicle manoeuvre scripts (TURN_RIGHT_SLOW, PARK, U_TURN …), loader 0x6A5150 →
//! script 0x6A4AC0 → step 0x6A4620 (docs/formats/vehscript.md). Step fields: see `sim::tick::vehicle_move`
//! (`a` heading change, `b` length, items `(op, value, at)`). The script header fields (`w0` … `bytes`) and the
//! name are read into a dummy local / a stack buffer and dropped by 0x6A4AC0 (disassembly: every read before the
//! step count goes to `[EBP-0x10]`, the name to `[EBP-0x50]`): the game keeps only the step count and steps
//! (8-byte script object at game `+0x2590`), so the header has no meaning in play.

use crate::{Error, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub a: u8,
    pub b: u16,
    /// `{u8, u8, u16}` items.
    pub items: Vec<(u8, u8, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    pub w0: u32,
    pub w1: u32,
    pub b0: u8,
    pub b1: u8,
    pub words: [u32; 11],
    pub bytes: [u8; 5],
    pub steps: Vec<Step>,
}

pub fn parse(data: &[u8]) -> Result<Vec<Script>> {
    let r = Reader::new(data, "VehicleScript.vs");
    let u8_ = |p: usize| r.bytes(p, 1).map(|b| b[0]);
    let u16_ = |p: usize| r.bytes(p, 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let n = u16_(0)? as usize;
    let mut p = 2;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let (w0, w1, b0, b1) = (r.u32(p)?, r.u32(p + 4)?, u8_(p + 8)?, u8_(p + 9)?);
        let mut words = [0u32; 11];
        for (i, w) in words.iter_mut().enumerate() {
            *w = r.u32(p + 10 + 4 * i)?;
        }
        let mut bytes = [0u8; 5];
        bytes.copy_from_slice(r.bytes(p + 54, 5)?);
        let nsteps = u16_(p + 59)? as usize;
        let raw = r.bytes(p + 61, 50)?;
        let name = raw[..raw.iter().position(|&b| b == 0).unwrap_or(50)].iter().map(|&b| b as char).collect();
        p += 111;
        let mut steps = Vec::with_capacity(nsteps);
        for _ in 0..nsteps {
            let (k, a, b) = (u16_(p)? as usize, u8_(p + 2)?, u16_(p + 3)?);
            p += 5;
            let items = (0..k).map(|j| Ok((u8_(p + 4 * j)?, u8_(p + 4 * j + 1)?, u16_(p + 4 * j + 2)?))).collect::<Result<_>>()?;
            p += 4 * k;
            steps.push(Step { a, b, items });
        }
        out.push(Script { name, w0, w1, b0, b1, words, bytes, steps });
    }
    if p != data.len() {
        return Err(Error::Invalid(format!("VehicleScript.vs: {} bytes left over", data.len() - p)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn game_scripts() {
        let Some(g) = crate::test_game_dir() else { return };
        let s = super::parse(&g.read("Graphics/VehicleScript.vs").unwrap()).unwrap();
        assert_eq!(s.len(), 14);
        assert_eq!(s[2].name, "PARK");
        assert_eq!(s[4].steps.len(), 13);
    }
}
