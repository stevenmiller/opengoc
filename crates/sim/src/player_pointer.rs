// SPDX-License-Identifier: GPL-3.0-or-later
//! Game `+0x210`, the local player's gang pointer, after bug GX9 (docs/BUGS.md) has overwritten its low byte.
//!
//! `Gang_succession` 0x6D1410 can put its breakaway gang in "slot 4" (the free-slot loop counts once too far): the
//! gang's alive byte goes to game `+0x20C + 4`, which is the low byte of `+0x210`. From then on the original reads
//! and writes "the player's gang" at an address a few bytes below the real gang object, until a load resets it
//! (`Game_load` 0x450F80 sets `+0x210` from the slot of `+0x505`).
//!
//! Run 50 c3, emulator case succ3 (`tests/run50c2_week_cases.rs`): `+0x210` 0x10A15830 before 0x6D1410, 0x10A15801
//! from its end on (X probes with a V print of game `+0x210`); the `GameEnd_check` 0x666F40 later in the same
//! `Week_end` then took the free-game branch "lawyer weeks > 2" on gang 0's bytes `+0x4B9..+0x4BC` (= the shifted
//! `+0x4E8`: personality bytes 5, 6 and two stance bytes, 0x020200BF), set the ending code `+0x16D0` = 4 and wrote
//! its bonus 1 over the shifted `+0x4E4` = personality bytes 1..4 (2, 1, 63, 126 -> 1, 0, 0, 0; reads of game
//! `+0x16D0` and gang `+0x490..+0x4F0` before / after `Week_end`).
//!
//! The shift depends on the gang object's heap address, which the port has no model of: [`GANG_ADDR_LOW`] takes the
//! emulator's (low byte 0x30). Decided run 51 d: the real game's address comes from the Windows heap (`operator new`
//! 0x76A240 -> `__nh_malloc` -> `__heap_alloc` 0x76AC80, which rounds the size up to 16 (`_Size + 0xf & 0xfffffff0`)
//! and serves requests up to `__sbh_threshold` (0x1E0) from the paragraph small-block heap, else calls `HeapAlloc`),
//! which depends on the Windows version and on everything allocated before the gang since the program started, so it
//! is not a property of the game state: any multiple-of-8 low byte is possible (Windows x86 heap blocks are 8-byte
//! aligned; the shift is that byte minus the value written). A gang object is `operator_new(0x844)`, i.e. 0x850 bytes
//! past the 16-byte rounding and over the small-block threshold, so it takes the `HeapAlloc` arm: the allocation sites
//! are 0x45457A / 0x454C43 / 0x454CA8 / 0x454D0D / 0x454D72 (scenario loader 0x450F80), 0x656022 / 0x6560A5 /
//! 0x6560EB / 0x656131 (`Game_new_city` 0x654C50) and 0x65C24E (saved-game loader 0x657D90). The port reproduces the
//! emulator's deterministic bump allocator, the oracle every GX9 golden was made with; `--fix-bug GX9` avoids the
//! corruption altogether. Any other observed low byte can be given to the same model (see [`shift_with`]).

use crate::world::World;
use formats::save::objects::person::Gang;

/// Low byte of the player's gang object address assumed for the shift (the emulator loader's 0x10A15830).
pub const GANG_ADDR_LOW: u8 = 0x30;

/// The object game `+0x210` points to, for the original's pointer compares (`+0x210 == person +0x74`, `== gang`):
/// the local player's gang (slot `+0x505`), or `None` once bug GX9 has shifted the pointer below the gang object,
/// where no object starts, so no compare matches until a load (run 51 d / h).
pub fn local_gang(w: &World) -> Option<crate::world::ObjId> {
    if shift(w).is_some_and(|s| s != 0) {
        return None;
    }
    w.gangs.get(usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1))).map(|g| g.boss)
}

/// How far below the real gang object the corrupted pointer points (`None` = the pointer is intact).
pub fn shift(w: &World) -> Option<i64> {
    shift_with(w.player_ptr_low, GANG_ADDR_LOW)
}

/// [`shift`] for a written low byte and the gang object's own address low byte: the pointer becomes
/// `(gang & !0xff) | written`, i.e. it moves `addr_low − written` bytes below the object (negative: into it, when
/// `addr_low` is 0 or below the written value). The real `addr_low` is the heap address's (see the module note) and
/// comes in from outside the game state; every pair goes through the same model.
pub fn shift_with(written: Option<u8>, addr_low: u8) -> Option<i64> {
    written.map(|b| i64::from(addr_low) - i64::from(b))
}

fn u32_byte(v: u32, k: i64) -> u8 {
    v.to_le_bytes()[k as usize]
}

/// The byte at gang offset `off` as far as the port keeps it (`None` = not modelled: outside the object, pointers,
/// unsaved fields other than the ones below).
pub fn read_byte(d: &Gang, off: i64) -> Option<u8> {
    let pers = d.personality;
    Some(match off {
        0x490..=0x493 => u32_byte(d.f_490.low_u32(), off - 0x490),
        // `+0x494` the record list object: zero words, its head pointer at `+0x49C` (the emulator's gang 0, an empty
        // list: `+0x494..+0x4A3` all 0). A non-empty list's bytes are heap pointers (same decision as
        // [`GANG_ADDR_LOW`]: not a property of the game state), read as 0 by the callers.
        0x494..=0x4A3 if d.pairs.is_empty() => 0,
        0x4B4..=0x4BA => pers[(off - 0x4B4) as usize],
        0x4BB..=0x4BE => u32_byte(d.stance.low_u32(), off - 0x4BB),
        0x4BF..=0x4C2 => u32_byte(d.diplomacy_offer.low_u32(), off - 0x4BF),
        0x4C3..=0x4C6 => u32_byte(d.last_stance.low_u32(), off - 0x4C3),
        0x4C7..=0x4CA => u32_byte(d.stance_weight.low_u32(), off - 0x4C7),
        0x4CB => d.running_for_mayor,
        0x4CC => d.f_4cc,
        0x4CD => d.out_of_game,
        0x4D0..=0x4D3 => u32_byte(d.f_4d0, off - 0x4D0),
        0x4D4..=0x4D7 => u32_byte(d.record_blocks, off - 0x4D4),
        0x4D8..=0x4DB => u32_byte(d.record_size, off - 0x4D8),
        0x4DC..=0x4DF => u32_byte(d.record_net_worth, off - 0x4DC),
        0x4E0..=0x4E3 => u32_byte(d.record_income, off - 0x4E0),
        // `+0x4E4` the ending bonus: not kept by the port (0 until an ending, which stops the game)
        0x4E4..=0x4E7 => 0,
        0x4E8..=0x4EB => u32_byte(d.lawyer_weeks, off - 0x4E8),
        0x4EC..=0x4EF => u32_byte(d.f_4ec, off - 0x4EC),
        0x4F0..=0x4F3 => u32_byte(d.legal_income, off - 0x4F0),
        0x4F4..=0x4F7 => u32_byte(d.illegal_income, off - 0x4F4),
        0x4F8..=0x4FB => u32_byte(d.other_income, off - 0x4F8),
        0x4FC..=0x4FF => u32_byte(d.wages, off - 0x4FC),
        0x500..=0x503 => u32_byte(d.f_500, off - 0x500),
        0x504..=0x507 => u32_byte(d.f_504, off - 0x504),
        0x508..=0x50B => u32_byte(d.f_508, off - 0x508),
        0x50C..=0x50F => u32_byte(d.tax, off - 0x50C),
        0x510..=0x513 => u32_byte(d.tax_paid, off - 0x510),
        0x514..=0x517 => u32_byte(d.cash, off - 0x514),
        0x518..=0x51B => u32_byte(d.allowance, off - 0x518),
        _ => return None,
    })
}

fn set_u32_byte(v: &mut u32, k: i64, b: u8) {
    let mut a = v.to_le_bytes();
    a[k as usize] = b;
    *v = u32::from_le_bytes(a);
}

/// Writes byte `b` at gang offset `off` where the port keeps that byte (else the write is lost).
pub fn write_byte(d: &mut Gang, off: i64, b: u8) {
    match off {
        0x490..=0x493 => d.f_490[(off - 0x490) as usize] = b,
        0x4B4..=0x4BA => d.personality[(off - 0x4B4) as usize] = b,
        0x4BB..=0x4BE => d.stance[(off - 0x4BB) as usize] = b,
        0x4BF..=0x4C2 => d.diplomacy_offer[(off - 0x4BF) as usize] = b,
        0x4C3..=0x4C6 => d.last_stance[(off - 0x4C3) as usize] = b,
        0x4C7..=0x4CA => d.stance_weight[(off - 0x4C7) as usize] = b,
        0x4CB => d.running_for_mayor = b,
        0x4CC => d.f_4cc = b,
        0x4CD => d.out_of_game = b,
        0x4D0..=0x4D3 => set_u32_byte(&mut d.f_4d0, off - 0x4D0, b),
        0x4D4..=0x4D7 => set_u32_byte(&mut d.record_blocks, off - 0x4D4, b),
        0x4D8..=0x4DB => set_u32_byte(&mut d.record_size, off - 0x4D8, b),
        0x4DC..=0x4DF => set_u32_byte(&mut d.record_net_worth, off - 0x4DC, b),
        0x4E0..=0x4E3 => set_u32_byte(&mut d.record_income, off - 0x4E0, b),
        0x4E8..=0x4EB => set_u32_byte(&mut d.lawyer_weeks, off - 0x4E8, b),
        0x4EC..=0x4EF => set_u32_byte(&mut d.f_4ec, off - 0x4EC, b),
        0x514..=0x517 => set_u32_byte(&mut d.cash, off - 0x514, b),
        _ => {}
    }
}

/// The dword "player gang `+off`" through the corrupted pointer (`s` = [`shift`]); unmodelled bytes read 0.
pub fn read_u32(d: &Gang, s: i64, off: i64) -> u32 {
    u32::from_le_bytes(std::array::from_fn(|k| read_byte(d, off - s + k as i64).unwrap_or(0)))
}

/// The byte "player gang `+off`" through the corrupted pointer; unmodelled bytes read 0.
pub fn read_u8(d: &Gang, s: i64, off: i64) -> u8 {
    read_byte(d, off - s).unwrap_or(0)
}

/// The dword write "player gang `+off` = v" through the corrupted pointer.
pub fn write_u32(d: &mut Gang, s: i64, off: i64, v: u32) {
    for (k, b) in v.to_le_bytes().into_iter().enumerate() {
        write_byte(d, off - s + k as i64, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GX9's write is the breakaway gang's alive byte (1) over the low byte of `game +0x210`, so the pointer lands
    /// `(object & !0xff) | 1`: the shift is the object's own low byte minus 1. The object's low byte is the Windows
    /// heap's (module note), so the model takes it from outside instead of assuming the emulator's 0x30; these are
    /// the ends of the possible set (8-aligned: 0x00 .. 0xF8).
    #[test]
    fn shift_follows_the_heap_address_low_byte() {
        assert_eq!(shift_with(Some(1), 0x30), Some(0x2F), "the emulator's gang object (0x10A15830)");
        assert_eq!(shift_with(Some(1), 0x10), Some(0x0F));
        assert_eq!(shift_with(Some(1), 0xF8), Some(0xF7));
        assert_eq!(shift_with(Some(1), 0x08), Some(0x07));
        assert_eq!(shift_with(Some(1), 0x00), Some(-1), "an object at a page start: the pointer lands inside it");
        assert_eq!(shift_with(None, 0x30), None, "an intact pointer has no shift");
        assert_eq!(i64::from(GANG_ADDR_LOW) - 1, shift_with(Some(1), GANG_ADDR_LOW).unwrap());
    }
}
