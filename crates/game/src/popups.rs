// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the original puts its popups (docs/systems/frontend7.md): `Popups_add_person` 0x752820 (person popup,
//! window type 6) and `Popups_add_location` 0x752BD0 (building window, type 10). Both keep up to 10 windows of
//! their kind in the popup manager (persons `+0x08..`, count `+0xF8`; locations `+0x80..`, count `+0xFC`; 12-byte
//! slots) and look for a free place the same way ([`place`]):
//!
//! 1. Start at frame top-left (`w3`, `h2 + 0x1A`) with the kind's client size: person `w3 + 0x78` x
//!    (`h4 + 0x4C + h2 + 0x1A`), location `w3 + 0xDC` x (`h4 + 0xB4 + h2 + 0x1A`), where `w3` = width of
//!    `Sprites.spr` frame 3, `h2` = height of its frame 2 and `h4` = height of `WindowIcons.spr` frame 4, the button
//!    strip.
//! 2. Walk the open windows (own kind first, then the other kind); a window that no longer exists (0x62EE40)
//!    has left = 9999 and never overlaps. Each one's rectangle is the frame from virtual `+0x70` 0x737E70: (x, y,
//!    x + client w + w3 + w4, y + client h + h7 + h2). At the first one that overlaps the candidate (all four
//!    tests `<=`, so touching edges overlap) the candidate moves right of it: left = its right + 1, right = its
//!    right + 0x79 (person) / 0xDD (location), so a moved window is 4 px narrower (0x78 / 0xDC). If that right
//!    edge passes the screen width (0x7C0028) the candidate goes back to the first left / right and both top and
//!    bottom move 10 px down from the last row. Then the walk starts again.
//! 3. A walk without overlap places the window; after 1000 walks, or when the bottom passes the screen height
//!    (0x7C002C), there is no place: the oldest window of the kind is reused (its slot moved to the end, given the
//!    new person / tile, brought to the front; 0x62E830). With 10 windows there is no walk, and a stack local that
//!    only the walk writes (`local_34` / `local_3c`, tested at 0x752B1F / 0x752F2A) still holds what earlier calls
//!    left at that depth: 0 reuses the oldest window, anything else opens nothing. Measured in the original
//!    (docs/status/popup-limit.md): over the organiser it is 0, in the week it is not. So with 10 windows the port
//!    reuses the oldest building window over the organiser and opens nothing in the week, for buildings and people.
//!
//! Before that, a person (`+0x40` id) or tile (anchor of the clicked tile, 0x6B... `Tile_anchor`) that already
//! has a popup gets none (returns 0).

/// The sprite sizes the placement uses: of `Sprites.spr` the width of frames 3 and 4 and the height of frames 2 and 7;
/// `h4` is the height of `WindowIcons.spr` frame 4 (the strip).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dims {
    pub w3: i32,
    pub w4: i32,
    pub h2: i32,
    pub h4: i32,
    pub h7: i32,
}

impl Dims {
    /// Fallback for incomplete art banks.
    pub const FALLBACK: Dims = Dims { w3: 4, w4: 4, h2: 21, h4: 32, h7: 4 };

    /// From the loaded banks (`Sprite_width` / `Sprite_height`), else [`Dims::FALLBACK`].
    pub fn from_sprites(s: &[formats::spr::Sprite], icons: &[formats::spr::Sprite]) -> Dims {
        if s.len() < 8 {
            return Dims::FALLBACK;
        }
        let (w, h) = (|i: usize| i32::from(s[i].w), |i: usize| i32::from(s[i].h));
        Dims { w3: w(3), w4: w(4), h2: h(2), h4: icons.get(4).map_or(Dims::FALLBACK.h4, |s| i32::from(s.h)), h7: h(7) }
    }
}

/// The most windows of one kind the popup manager keeps.
pub const MAX: usize = 10;

/// Popup kind: the person popup (type 6) or the building window (type 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Person,
    Location,
}

/// A window as `Window_open` gets it: frame top-left and client size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Place {
    /// The frame rectangle of virtual `+0x70` 0x737E70 (window `+0x48` = -1, the sprite frame): left, top and
    /// the right / bottom edge one past the frame.
    pub fn frame_rect(&self, d: Dims) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.x + self.w + d.w3 + d.w4, self.y + self.h + d.h7 + d.h2)
    }
}

/// The free place for a new popup of `kind`, or `None` (the oldest one is then reused). `open` = the open
/// windows in the order of the walk (the kind's own list first, then the other kind's), `None` for a slot whose
/// window no longer exists. `screen` = (width, height).
pub fn place(kind: Kind, open: &[Option<Place>], screen: (i32, i32), d: Dims) -> Option<Place> {
    let (add_w, add_h, step) = match kind {
        Kind::Person => (0x78, 0x4C, 0x79),
        Kind::Location => (0xDC, 0xB4, 0xDD),
    };
    let (mut l, mut t) = (d.w3, d.h2 + 0x1A);
    let mut r = d.w3 * 2 + add_w;
    let mut b = d.h4 + add_h + t * 2;
    let (l0, r0) = (l, r);
    let (mut t0, mut b0) = (t, b);
    let mut found = false;
    for _ in 0..1000 {
        let hit = open.iter().find_map(|o| {
            let (ol, ot, or, ob) = o.map_or((9999, 0, 0, 0), |p| p.frame_rect(d));
            (ol <= r && l <= or && ot <= b && t <= ob).then_some(or)
        });
        match hit {
            None => {
                found = true;
                break;
            }
            Some(or) => {
                l = or + 1;
                r = or + step;
                if r > screen.0 {
                    t0 += 10;
                    b0 += 10;
                    (l, r, t, b) = (l0, r0, t0, b0);
                }
            }
        }
    }
    // the window's frame step 0x736B90 rounds x and the client width down to a multiple of 4
    (found && b <= screen.1).then_some(Place { x: l & !3, y: t, w: (r - l) & !3, h: b - t })
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Dims = Dims { h4: 137, ..Dims::FALLBACK };

    #[test]
    fn first_places() {
        assert_eq!(place(Kind::Location, &[], (800, 600), D), Some(Place { x: 4, y: 47, w: 224, h: 364 }));
        assert_eq!(place(Kind::Person, &[], (800, 600), D), Some(Place { x: 4, y: 47, w: 124, h: 260 }));
        // A dead slot (window gone) never overlaps.
        assert_eq!(place(Kind::Person, &[None, None], (640, 480), D), Some(Place { x: 4, y: 47, w: 124, h: 260 }));
    }

    #[test]
    fn right_of_the_open_ones_then_down() {
        let first = place(Kind::Location, &[], (800, 600), D).unwrap();
        // Frame right edge 4 + 224 + 8 = 236: the next one starts at 237, rounded down to 236, 0xDC wide.
        assert_eq!(first.frame_rect(D), (4, 47, 236, 436));
        let second = place(Kind::Location, &[Some(first)], (800, 600), D).unwrap();
        assert_eq!(second, Place { x: 236, y: 47, w: 220, h: 364 });
        let third = place(Kind::Location, &[Some(first), Some(second)], (800, 600), D).unwrap();
        assert_eq!(third, Place { x: 464, y: 47, w: 220, h: 364 });
        // Third frame right 692: the next would end at 692 + 0xDD = 913 > 800, so back to x = 4 and 10 px down;
        // that row still meets the three frames (bottom 436), so it goes down 10 px per row until the top is
        // below 436: y = 47 + 390 = 437, bottom 801. That fits 1024 x 768 no more than 800 x 600: no place (the
        // oldest window is reused).
        let three = [Some(first), Some(second), Some(third)];
        assert_eq!(place(Kind::Location, &three, (800, 600), D), None);
        // a person popup is lower and fits below them on a higher screen
        let below = place(Kind::Person, &three, (800, 768), D).unwrap();
        assert_eq!(below, Place { x: 4, y: 437, w: 124, h: 260 });
        assert_eq!(place(Kind::Location, &[Some(first), Some(second)], (640, 480), D), None);
        // Person popups walk their own list, then the building windows.
        let p = place(Kind::Person, &[Some(first)], (640, 480), D).unwrap();
        assert_eq!(p, Place { x: 236, y: 47, w: 120, h: 260 });
    }

    #[test]
    fn no_place_on_a_full_small_screen() {
        // 640 x 480: location windows 364 high can go down to y = 480 - 364 ... until the bottom passes 480.
        let mut open = Vec::new();
        while let Some(p) = place(Kind::Location, &open, (640, 480), D) {
            open.push(Some(p));
            assert!(open.len() < 100);
        }
        assert!(!open.is_empty());
        let last = open.last().unwrap().unwrap();
        assert!(last.y + last.h <= 480);
    }

    /// The shipped `Sprites.spr` and `WindowIcons.spr` frame sizes used by 0x752820 / 0x752BD0 / 0x737E70 (skips without an install).
    #[test]
    fn sprite_dims() {
        let Some(g) = formats::test_game_dir() else { return };
        let Ok(d) = g.read("Graphics/Sprites.spr") else { return };
        let Ok(i) = g.read("Graphics/WindowIcons.spr") else { return };
        let (s, i) = (formats::spr::parse(&d).unwrap(), formats::spr::parse(&i).unwrap());
        assert_eq!(Dims::from_sprites(&s, &i).h4, i32::from(i[4].h));
    }
}
