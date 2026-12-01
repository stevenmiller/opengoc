// SPDX-License-Identifier: GPL-3.0-or-later
//! Object life cycle at the end of the week: reference fix-up, removal of map markers
//! (docs/systems/object_lifecycle.md).

/// Life state of a world object: bits 27–29 of its flags word (`+0x24`), `(flags >> 27) & 7`.
/// 0 = alive; 3 (`0x18000000`) = replaced by another object with the same id (`+0x40`); any other non-zero value
/// = gone. (`Game_tick` sets state 2 when an object is killed and puts it on the graveyard list game `+0x1C4`.)
pub fn life_state(flags: u32) -> u8 {
    ((flags >> 27) & 7) as u8
}

/// State 3: the object was replaced; references follow the id to the new object.
pub const STATE_REPLACED: u8 = 3;

/// The usual weekly fix-up of one reference (slot `+0x54` of most classes, e.g. `0x4C0E40`, `0x4DB5E0`,
/// `0x5870D0`, `0x74A810`, `0x514B80`): keep it if the target is alive, follow the id if the target was replaced
/// (`lookup` = `0x664E30`, find an object by id; the result is not checked again), drop it otherwise.
pub fn fix_reference<T: Copy>(target_state: u8, target: T, lookup: impl FnOnce() -> Option<T>) -> Option<T> {
    match target_state {
        0 => Some(target),
        STATE_REPLACED => lookup(),
        _ => None,
    }
}

/// The stricter variant (`0x5A41B0` actor `+0x48`, `0x51B080` / `0x4295A0` `+0x88`): for any non-alive target
/// look the id up, and keep the result only if it is alive. `lookup` returns the object and its state.
pub fn fix_reference_strict<T: Copy>(
    target_state: u8,
    target: T,
    lookup: impl FnOnce() -> Option<(T, u8)>,
) -> Option<T> {
    if target_state == 0 {
        return Some(target);
    }
    match lookup() {
        Some((t, 0)) => Some(t),
        _ => None,
    }
}

/// Index of the map block that holds map tile (`x`, `y`): blocks are 5 × 5 tiles, stored row by row,
/// `blocks_w` = game `+0x2C8` (`0x51CE40`, `0x51CC80`; byte division of the tile coordinates).
pub fn block_index(x: u16, y: u16, blocks_w: i32) -> i32 {
    i32::from(y / 5) * blocks_w + i32::from(x / 5)
}

/// Removing one map marker (list game `+0xA4`, `0x51CE40`): the block's marker counter (`u8` block `+0x78`) goes
/// down by 1, wrapping at 0 as in the original. All markers are removed every week.
pub fn remove_marker(counter: u8) -> u8 {
    counter.wrapping_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states() {
        assert_eq!(life_state(0x1800_0000), STATE_REPLACED);
        assert_eq!(life_state(0x0800_0000), 1);
        assert_eq!(life_state(0xC7FF_FFFF), 0);
        assert_eq!(fix_reference(0, 7, || Some(9)), Some(7));
        assert_eq!(fix_reference(3, 7, || Some(9)), Some(9));
        assert_eq!(fix_reference(3, 7, || None), None);
        assert_eq!(fix_reference(2, 7, || Some(9)), None);
        assert_eq!(fix_reference_strict(2, 7, || Some((9, 0))), Some(9));
        assert_eq!(fix_reference_strict(3, 7, || Some((9, 1))), None);
    }

    /// Golden values: the original `0x51CE40` run in the emulator (EmuCall oracle) with tile (37, 23) and 7 blocks
    /// per row decremented block 35's counter from 0 to 0xFF and left block 34 alone.
    #[test]
    fn marker_matches_the_original() {
        assert_eq!(block_index(37, 23, 7), 35);
        assert_eq!(remove_marker(0), 0xFF);
        assert_eq!(remove_marker(3), 2);
        assert_eq!(block_index(255, 255, 60), 51 * 60 + 51);
    }
}
