// SPDX-License-Identifier: GPL-3.0-or-later
//! The building window's actions (window type 10, `BuildingWindow_update` 0x6B3DE0; organiser message kinds
//! 0x24..0x27, docs/systems/actions.md "Building window"). Each changes one building tile, found by its map
//! position with `Map_tile_at` 0x664D50 (no anchor lookup; the window passes its own tile). Nothing happens off
//! the map or on a tile without a building part.
//!
//! The tile flag word (virtual `+0x88` / `+0x8C`, `+0x38` bits 3..13 = save field `bits_38_b`) bits used here:
//! - [`OPEN`] 0x100: the business trades (goods are delivered only to open businesses, `GoodsWeek` 0x41E260;
//!   a new business starts open, `Business_setup` 0x6268D0; a finished construction opens it, 0x52D330).
//! - [`CLOSED`] 0x40: closed for this week; the week end sets it to NOT [`OPEN`] (`City_property_flags_week`
//!   0x6654C0); `active` in business_week.md needs `flags & 0xE0 == 0`.
//! - [`SHUT_DOWN`] 0x80: shut down; the week end removes the building (`Block_clear_destroyed` 0x557A40).
//! - [`FOR_SALE`] 0x200: sold at the week end (`Gang_sell_property` 0x6D8E60).
//!
//! Tile `+0x40` bit 1 (save `bits_40_lo` bit 6; getter 0x529440, setter 0x529420): while the building is under
//! construction (state `+0x38 & 7` != 0) the gang pays the remaining cost / countdown each week and the
//! countdown runs (0x52D330, 0x55F270, 0x627454, 0x6ED1A4); off = the work is suspended. The switch is the
//! window's strip button 0x65 (Repair Business, tooltip 78) of icon strip `+0x40` = 7, which `BuildingWindow_refresh`
//! 0x6B10A0 sets through `Window_set_strip` 0x62EA80 for the player's tiles (run 70 h; runs 35 N5 / 50 d4 had
//! called it never shown).

use crate::world::World;
use formats::save::city::{Building, TileBody};

pub const CLOSED: u16 = 0x40;
pub const SHUT_DOWN: u16 = 0x80;
pub const OPEN: u16 = 0x100;
pub const FOR_SALE: u16 = 0x200;

/// `+0x40` bit 1 in the save byte `bits_40_lo` (bit 6; see `map.rs` for the packing).
const WORKS_BIT: u8 = 1 << 6;

pub(crate) fn building_mut(b: &mut TileBody) -> Option<&mut Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// The building part of a tile body (kinds 1..10).
pub(crate) fn building_of(b: &TileBody) -> Option<&Building> {
    building(b)
}

pub(crate) fn building(b: &TileBody) -> Option<&Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn index(w: &World, x: i16, y: i16) -> Option<(usize, usize)> {
    if !w.tile_exists(x, y) {
        return None;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (x as usize, y as usize);
    Some(((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5))
}

/// The building part of the tile at (x, y) (`Map_tile_at`), if any.
pub fn building_at(w: &World, x: i16, y: i16) -> Option<&Building> {
    let (b, k) = index(w, x, y)?;
    building(&w.game.city.blocks.get(b)?.tiles.get(k)?.body)
}

pub(crate) fn building_at_mut(w: &mut World, x: i16, y: i16) -> Option<&mut Building> {
    let (b, k) = index(w, x, y)?;
    building_mut(&mut w.game.city.blocks.get_mut(b)?.tiles.get_mut(k)?.body)
}

/// The flag word (virtual `+0x88`) of the building at (x, y). A linked kind-3 / 9 part (vtable 0x781260) forwards
/// `+0x88` (0x6B7660) to its anchor `+0x6C` (the block slot `a`, `b`; [`crate::gang_intel::slot_anchor`]), so its
/// anchor's flags answer (run 52 c, as run 51 m's `order_report::tile_info`; sds52: anchor 0x101, parts 0x100).
pub fn flags_at(w: &World, x: i16, y: i16) -> Option<u16> {
    let (ax, ay) = crate::gang_intel::slot_anchor(w, i32::from(x), i32::from(y));
    building_at(w, ax as i16, ay as i16).map(|b| b.bits_38_b)
}

/// The construction switch (`+0x40` bit 1, 0x529440) of the building at (x, y).
pub fn works_at(w: &World, x: i16, y: i16) -> Option<bool> {
    building_at(w, x, y).map(|b| b.bits_40_lo & WORKS_BIT != 0)
}

/// Kind 0x24 (`0x686300`, net 0x686470): open → flags |= 0x100; close → (flags & !0x100) | 0x40 (closed at once;
/// opening only takes effect at the week end, when 0x40 = NOT 0x100).
pub fn open_flags(flags: u16, open: bool) -> u16 {
    if open {
        flags | OPEN
    } else {
        (flags & !OPEN) | CLOSED
    }
}

/// Kind 0x26 (`0x686610`, "Do you really want to shut down …"): (flags & !0x100) | 0xC0.
pub fn shut_down_flags(flags: u16) -> u16 {
    (flags & !OPEN) | SHUT_DOWN | CLOSED
}

/// Kind 0x27 (`0x686740`, "Do you really want to sell for …"): (flags & !0x100) | 0x240.
pub fn sell_flags(flags: u16) -> u16 {
    (flags & !OPEN) | FOR_SALE | CLOSED
}

/// The flag word is 11 bits in the object (`+0x38` bits 3..13; the setter 0x5275B0 masks). The window actions
/// (e.g. 0x686300) read vt `+0x88` and write vt `+0x8C`; a linked kind-3 / 9 part forwards both (0x6B7660 /
/// 0x6B7670, VtDump of 0x781260, run 52 c) to its anchor.
pub fn set_flags(w: &mut World, x: i16, y: i16, f: impl FnOnce(u16) -> u16) -> bool {
    let (ax, ay) = crate::gang_intel::slot_anchor(w, i32::from(x), i32::from(y));
    match building_at_mut(w, ax as i16, ay as i16) {
        Some(b) => {
            b.bits_38_b = f(b.bits_38_b) & 0x7FF;
            true
        }
        None => false,
    }
}

/// Kind 0x24: the open / close toggle (window byte `+0x120`, enabled for state 0 only). False off the map or
/// without a building.
pub fn set_open(w: &mut World, x: i16, y: i16, open: bool) -> bool {
    set_flags(w, x, y, |f| open_flags(f, open))
}

/// Kind 0x25 (`0x6864F0` → 0x529420): the construction switch (window byte `+0x121`, enabled while the state is
/// not 0): `+0x40` bit 1 = `on`.
pub fn set_works(w: &mut World, x: i16, y: i16, on: bool) -> bool {
    match building_at_mut(w, x, y) {
        Some(b) => {
            b.bits_40_lo = if on { b.bits_40_lo | WORKS_BIT } else { b.bits_40_lo & !WORKS_BIT };
            true
        }
        None => false,
    }
}

/// Kind 0x26: shut the business down (removed at the week end).
pub fn shut_down(w: &mut World, x: i16, y: i16) -> bool {
    set_flags(w, x, y, shut_down_flags)
}

/// Kind 0x27: put the building up for sale (sold at the week end).
pub fn sell(w: &mut World, x: i16, y: i16) -> bool {
    set_flags(w, x, y, sell_flags)
}

/// Which buttons of the window are usable (`BuildingWindow_refresh` 0x6B10A0: window bytes `+0x120` open,
/// `+0x121` works, `+0x122` shut down, `+0x123` sell; value 2 = disabled). Only the flag rules are here: open,
/// shut down and sell are off when the building is shut down (0x80) or for sale (0x200). The other rules (the
/// HQ tile, an illegal business at the block centre, a pending countdown `+0xDC`) are `TODO` in the front end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buttons {
    /// `Some(open)` = the open / close toggle with its state; `None` = disabled.
    pub open: Option<bool>,
    /// `Some(on)` = the construction switch; `None` = disabled.
    pub works: Option<bool>,
    pub shut_down: bool,
    pub sell: bool,
}

/// [`Buttons`] from the state (`+0x38 & 7`), the flag word and the construction bit.
pub fn buttons(state: u8, flags: u16, works: bool) -> Buttons {
    let blocked = flags & (SHUT_DOWN | FOR_SALE) != 0;
    Buttons {
        open: (state == 0 && !blocked).then_some(flags & OPEN != 0),
        works: (state != 0).then_some(works),
        shut_down: !blocked,
        sell: !blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_rules() {
        assert_eq!(open_flags(0x100, false), 0x40);
        assert_eq!(open_flags(0x40, true), 0x140);
        assert_eq!(shut_down_flags(0x100), 0xC0);
        assert_eq!(sell_flags(0x140), 0x240);
        // the week end then: 0x40 = NOT 0x100
        assert_eq!(crate::city_week::property_flags_week(open_flags(0x40, true)).0, 0x100);
        assert_eq!(crate::city_week::property_flags_week(sell_flags(0x100)), (0x240, true));
    }

    #[test]
    fn button_rules() {
        assert_eq!(buttons(0, 0x100, false), Buttons { open: Some(true), works: None, shut_down: true, sell: true });
        assert_eq!(buttons(2, 0, true), Buttons { open: None, works: Some(true), shut_down: true, sell: true });
        assert_eq!(buttons(0, 0x240, false), Buttons { open: None, works: None, shut_down: false, sell: false });
    }
}
