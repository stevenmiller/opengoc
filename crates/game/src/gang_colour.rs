// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan "up to 8 gangs", step 7 (run 82 aa, docs/fan_eight_gangs.md): the colours of gangs 5..8 (colour slots
//! 4..7: purple, copper, cyan, white; owner answer 2) for the front end, made at run time from the original's art by
//! palette remapping (no new art in git).
//!
//! The original has four colour slots (game `+0x214 + gang`, 0..3: red, green, blue, gold) and draws a gang's
//! sprites (street markers, City Plan marks, the organiser's gang art) from per-colour frames. A colour slot 4..7
//! takes the **red** frame (slot 0) and a palette whose red shades are turned to the new hue ([`recolour_rgb`]:
//! hue replaced, saturation and value kept; white: saturation 0). The original's own pixels of other hues are
//! untouched. Palette-index tables (the inks of the gang colours) get the remapped red ink (RGB on the RGB frames,
//! [`ink_rgb`]) or the palette entry nearest to it ([`ink_index`]) where an index is stored.
//!
//! In a game of up to four gangs (every Legacy game, every 4-gang Fan game) every helper here answers exactly what
//! the original's `& 3` lookups answer ([`slot`], [`mask`]), so nothing drawn changes.

use sim::world::World;

/// The colour slots of the Fan edition: the original's four and gangs 5..8's four.
pub const COLOURS: usize = 8;

/// The colours' names (the main menu's "Red Gang" .. and the Fan legend). Slot 5 (hue 18) is "Copper", not "Orange":
/// the original's own texts call slot 3 (gold) the "Orange Gang", and two gangs carried that name (owner decision,
/// 2026-11-24).
pub const NAMES: [&str; COLOURS] = ["Red", "Green", "Blue", "Gold", "Purple", "Copper", "Cyan", "White"];

/// The hue (degrees) of colour slots 4..6; slot 7 (white) is greyed instead ([`recolour_rgb`]).
const HUES: [f32; 3] = [282.0, 18.0, 184.0];

/// The mask of a colour slot byte: the original's `& 3` in a game of up to four gangs, `& 7` in a game of more.
pub fn mask(w: &World) -> u8 {
    if w.gang_bytes() == sim::gang_slots::ORIGINAL_GANGS {
        3
    } else {
        7
    }
}

/// Gang `g`'s colour slot as the front end's `w.values.g_214[g & 3] & 3` lookups read it (0x666AB0): exactly that
/// in a game of up to four gangs; in a game of more gangs the gang's own byte, 0..7.
pub fn slot(w: &World, g: usize) -> usize {
    usize::from(w.values.g_214[w.gang_slot_index(g)] & mask(w))
}

/// The art frame of colour slot `c` that a per-colour sprite set is drawn from: the slot itself for the original's
/// slots (and any slot above 7, as before), the red slot 0 for slots 4..7 (drawn with [`palette`]).
pub fn source(c: usize) -> usize {
    if (4..COLOURS).contains(&c) {
        0
    } else {
        c
    }
}

/// Whether colour slot `c` needs the remapped palette ([`palette`]).
pub fn remapped(c: usize) -> bool {
    (4..COLOURS).contains(&c)
}

fn hsv(rgb: u32) -> (f32, f32, f32) {
    let (r, g, b) = (((rgb >> 16) & 0xFF) as f32 / 255.0, ((rgb >> 8) & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max <= 0.0 { 0.0 } else { d / max }, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let q = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    q(r) << 16 | q(g) << 8 | q(b)
}

/// Whether a colour is one of the red gang's shades: a red hue (330..15 degrees) with some saturation.
pub fn is_red(rgb: u32) -> bool {
    let (h, s, v) = hsv(rgb);
    (h >= 330.0 || h <= 15.0) && s >= 0.35 && v >= 0.12
}

/// A red shade turned to colour slot `c` (4..7): the hue of the slot, saturation and value kept (white: saturation 0
/// and the value raised a little, so the darkest shades stay grey, not black). Other colours and slots unchanged.
pub fn recolour_rgb(rgb: u32, c: usize) -> u32 {
    if !remapped(c) || !is_red(rgb) {
        return rgb;
    }
    let (_, s, v) = hsv(rgb);
    match c {
        7 => from_hsv(0.0, 0.0, (0.25 + v * 0.8).min(1.0)),
        _ => from_hsv(HUES[c - 4], s, v),
    }
}

/// The palette that draws the red frame of a per-colour sprite set as colour slot `c`: `base` itself for slots
/// 0..3 (and above 7), the red shades remapped ([`recolour_rgb`]) for slots 4..7.
pub fn palette(base: &[u32; 256], c: usize) -> std::borrow::Cow<'_, [u32; 256]> {
    if !remapped(c) {
        return std::borrow::Cow::Borrowed(base);
    }
    let mut p = *base;
    for v in p.iter_mut().skip(1) {
        *v = recolour_rgb(*v, c);
    }
    std::borrow::Cow::Owned(p)
}

/// The palette index (1..255) nearest to `rgb` (squared RGB distance; the first of equals).
pub fn nearest_index(base: &[u32; 256], rgb: u32) -> u8 {
    let ch = |v: u32, k: u32| ((v >> k) & 0xFF) as i32;
    let d = |v: u32| (0..3).map(|k| (ch(v, 8 * k) - ch(rgb, 8 * k)).pow(2)).sum::<i32>();
    (1..256usize).min_by_key(|&i| d(base[i])).unwrap_or(1) as u8
}

/// The RGB ink of colour slot `c` from a four-entry palette-index table of the original (`table[c]` for 0..3, the
/// red ink `table[0]` remapped for 4..7, 0 past them as the original's out-of-table reads give nothing).
pub fn ink_rgb(base: &[u32; 256], table: &[u8; 4], c: usize) -> u32 {
    match c {
        0..=3 => base[usize::from(table[c])],
        4..=7 => fan_ink(base[usize::from(table[0])], c),
        _ => 0,
    }
}

/// The palette index of colour slot `c` for a table that stores indices: `table[c]` for 0..3, the palette entry
/// nearest to the remapped red ink for 4..7 (`None` past them).
pub fn ink_index(base: &[u32; 256], table: &[u8; 4], c: usize) -> Option<u8> {
    match c {
        0..=3 => Some(table[c]),
        4..=7 => Some(nearest_index(base, fan_ink(base[usize::from(table[0])], c))),
        _ => None,
    }
}

/// A text / line ink of slot 4..7: the remapped red ink, made a little brighter for the dark purple so it reads
/// on the book's paper as the original's inks do.
fn fan_ink(red: u32, c: usize) -> u32 {
    let out = recolour_rgb(red, c);
    if out == red {
        // a red ink that is not a red shade (no table has one): the slot's plain colour
        return [0x9040D0, 0xFF6A00, 0x00B8C8, 0xF0F0F0][c - 4];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_slots_unchanged() {
        let base: [u32; 256] = std::array::from_fn(|i| (i as u32).wrapping_mul(0x010307) & 0xFF_FFFF);
        for c in 0..4 {
            assert!(matches!(palette(&base, c), std::borrow::Cow::Borrowed(_)));
            assert_eq!(source(c), c);
        }
        assert_eq!(source(5), 0);
        assert_eq!(source(9), 9);
        // the red gang ink (0xD7254D, index 188 of game.pal / the book) turned to the four new hues
        let red = 0xD7254D;
        let (hp, sp, vp) = hsv(recolour_rgb(red, 4));
        assert!((275.0..290.0).contains(&hp) && sp > 0.7 && vp > 0.8, "purple {hp} {sp} {vp}");
        let (ho, ..) = hsv(recolour_rgb(red, 5));
        assert!((15.0..30.0).contains(&ho), "orange {ho}");
        let (hc, ..) = hsv(recolour_rgb(red, 6));
        assert!((175.0..195.0).contains(&hc), "cyan {hc}");
        let (_, sw, vw) = hsv(recolour_rgb(red, 7));
        assert!(sw == 0.0 && vw > 0.9, "white {sw} {vw}");
        // not a red shade: kept
        assert_eq!(recolour_rgb(0x00CE00, 4), 0x00CE00);
        assert_eq!(recolour_rgb(0x202020, 6), 0x202020);
        let table = [1u8, 2, 3, 4];
        let mut pal = base;
        pal[1] = red;
        assert_eq!(ink_rgb(&pal, &table, 2), pal[3]);
        assert_eq!(ink_index(&pal, &table, 3), Some(4));
        assert_eq!(ink_index(&pal, &table, 8), None);
    }
}
