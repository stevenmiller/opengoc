// SPDX-License-Identifier: GPL-3.0-or-later
//! Police, FBI and courts (docs/systems/police_fbi.md).

/// Game difficulty (`game+0x25BD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Easy = 0,
    Normal = 1,
    Hard = 2,
}

/// Inputs of the weekly FBI suspicion step for one gang (0x4F5860).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FbiInputs {
    /// `players[+0x5FC + gang]` (0x46C4B0): 1 for computer-controlled gangs, 0 for the player
    /// (saved games have `[0, 1, 1, 1]`).
    pub ai: bool,
    pub difficulty: Difficulty,
    /// Gang `+0x4F0`.
    pub f_4f0: i32,
    /// Gang `+0x4F4`.
    pub f_4f4: i32,
    /// Intelligence byte (`+0x80`) of the person at gang `+0x488`, if any.
    pub advisor_intelligence: Option<u8>,
}

/// The suspicion increase for one week, 0..=255 (0 also when `f_4f4` is negative).
pub fn fbi_suspicion_increase(i: FbiInputs) -> i32 {
    let mult = match (i.ai, i.difficulty) {
        (false, Difficulty::Easy) => 16,
        (false, Difficulty::Hard) => 8,
        (true, Difficulty::Hard) => 14,
        _ => 10,
    };
    let a = i.f_4f4;
    if a < 0 {
        return 0;
    }
    let base = (i.f_4f0.wrapping_mul(mult) / 10).max(100);
    let k = match i.advisor_intelligence {
        Some(intel) if i.ai => i32::from(intel),
        Some(intel) => i32::from(intel) * 2 / 3,
        None => 0,
    };
    let k = if k == 0 { 1 } else { k };
    let x = (f64::from(a / base) - (f64::from(k) * 0.12 + 9.88)) * 2.0;
    (x as i32).clamp(0, 255)
}

/// Adds a week's increase to a gang's suspicion (`i16` at gang `+0x7C`), capped at 255.
pub fn add_suspicion(suspicion: i16, inc: i32) -> i16 {
    if i32::from(suspicion) + inc < 0x100 {
        suspicion.wrapping_add(inc as i16)
    } else {
        0xFF
    }
}

/// Suspicion above which the FBI starts a prosecution (if not already done this period).
pub const PROSECUTION_THRESHOLD: i16 = 200;

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(f_4f0: i32, f_4f4: i32) -> FbiInputs {
        FbiInputs { ai: true, difficulty: Difficulty::Normal, f_4f0, f_4f4, advisor_intelligence: None }
    }

    #[test]
    fn worked_examples() {
        // base = max(100, 0) = 100; a/base = 20; (20 - (0.12 + 9.88)) * 2 = 20
        assert_eq!(fbi_suspicion_increase(inp(0, 2000)), 20);
        // a/base = 5 -> negative -> 0
        assert_eq!(fbi_suspicion_increase(inp(0, 500)), 0);
        // negative input -> 0
        assert_eq!(fbi_suspicion_increase(inp(0, -1)), 0);
        // huge -> 255
        assert_eq!(fbi_suspicion_increase(inp(0, i32::MAX)), 255);
        // advisor intelligence 200 on the player's gang (ai = false): k = 133 -> 0.12*133 + 9.88 = 25.84; a/base = 30 -> 8.32 -> 8
        let ai = FbiInputs { ai: false, advisor_intelligence: Some(200), ..inp(0, 3000) };
        assert_eq!(fbi_suspicion_increase(ai), 8);
        // Golden values: the original 0x4F5860 run in the emulator on the same inputs (EmuCall oracle mode)
        // gave 20, 8 (cases above) and these:
        let c = FbiInputs { ai: false, difficulty: Difficulty::Easy, ..inp(1000, 50_000) };
        assert_eq!(fbi_suspicion_increase(c), 42);
        let d = FbiInputs { difficulty: Difficulty::Hard, ..inp(2000, 100_000) };
        assert_eq!(fbi_suspicion_increase(d), 50);
        let e = FbiInputs { ai: false, advisor_intelligence: Some(100), ..inp(0, 2000) };
        assert_eq!(fbi_suspicion_increase(e), 4);
        assert_eq!(add_suspicion(250, 20), 255);
        assert_eq!(add_suspicion(10, 20), 30);
    }
}
