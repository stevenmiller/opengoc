// SPDX-License-Identifier: GPL-3.0-or-later
//! The Little Black Book's drawings (GU47): the old boss's own pencil sketches, one for each section, and the bars he
//! fills in by hand. Our own artwork. `tools/make_black_book_art.py` draws the sketches and the build embeds them, like
//! the launcher's desk; a build without them has a book without drawings. The bars and the small signs are drawn here.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

include!(concat!(env!("OUT_DIR"), "/black_book_drawings.rs"));

/// The side of an embedded drawing.
const SHEET: i32 = 296;

/// How much graphite lies on each pixel of a drawing, row by row.
pub type Lead = Arc<Vec<u8>>;

/// Drawing `key`, `side` pixels square; `None` for a section without one.
pub fn drawing(key: &str, side: i32) -> Option<Lead> {
    let (_, sheet) = DRAWINGS.iter().find(|d| d.0 == key)?;
    let sheet = sheet.filter(|s| s.len() == (SHEET * SHEET) as usize)?;
    Some(kept(format!("{key} {side}"), || shrink(sheet, side)))
}

/// The sheet at `side` pixels, each the mean of the part it covers.
fn shrink(sheet: &[u8], side: i32) -> Vec<u8> {
    let step = SHEET as f32 / side as f32;
    // the points a pixel covers, and how much of each
    let parts = |i: i32| {
        let (from, to) = (i as f32 * step, ((i + 1) as f32 * step).min(SHEET as f32));
        (from as i32..(to.ceil() as i32).min(SHEET)).map(move |p| (p, to.min((p + 1) as f32) - from.max(p as f32)))
    };
    let at = |i: i32| {
        let (mut sum, mut all) = (0.0, 0.0);
        for (y, h) in parts(i / side) {
            for (x, w) in parts(i % side) {
                sum += f32::from(sheet[(y * SHEET + x) as usize]) * w * h;
                all += w * h;
            }
        }
        (sum / all).round() as u8
    };
    (0..side * side).map(at).collect()
}

/// A bar of `w` x `h` pixels as one draws it by hand: its box, and the strokes that fill `percent` of it. Each `turn`
/// of the hand is a little different.
pub fn bar((w, h): (i32, i32), percent: i32, turn: usize) -> [Lead; 2] {
    let (l, t, r, b) = (2.5, 2.5, w as f32 - 2.5, h as f32 - 2.5);
    let end = l + (r - l) * percent.clamp(0, 100) as f32 / 100.0;
    let part = |what: &str, draw: &dyn Fn(&mut Pad)| {
        kept(format!("{what} {w} {h} {percent} {turn}"), || pad((w, h), turn as i32 * 97, draw))
    };
    let edge = part("box", &|pad| {
        for (a, b) in [((l - 1.0, t), (r + 0.6, t - 0.4)), ((r, t - 1.2), (r + 0.4, b + 0.8)), ((r + 1.0, b), (l - 0.6, b + 0.4)), ((l, b + 0.9), (l + 0.2, t - 0.6))] {
            pad.pull(a, b, 1.3, 0.9);
        }
    });
    let fill = part("fill", &|pad| {
        let lean = (b - t) * 0.6;
        let mut x = l - lean + 1.5;
        while x < end {
            // up from the bottom edge, stopping at the sides
            let on = |k: f32| (x + lean * k, b - (b - t) * k);
            let (from, to) = (((l - x) / lean).max(0.0), ((end - x) / lean).min(1.0));
            if to - from > 0.1 {
                pad.pull(on(from), on(to), 2.0, 0.8);
            }
            x += 2.7 + 0.5 * noise(pad.seed, 9);
        }
        if percent > 0 {
            pad.pull((end, t), (end, b), 1.3, 0.9);
        }
    });
    [edge, fill]
}

/// A magnifying glass, `side` pixels square.
pub fn glass(side: i32) -> Lead {
    kept(format!("glass {side}"), || {
        pad((side, side), 11, &|pad| {
            let s = side as f32;
            let on = |k: i32| (s * 0.42 + s * 0.23 * (k as f32 * 0.55).cos(), s * 0.42 + s * 0.23 * (k as f32 * 0.55).sin());
            for k in 0..12 {
                pad.pull(on(k), on(k + 1), 1.2, 0.8);
            }
            pad.pull((s * 0.6, s * 0.6), (s * 0.82, s * 0.82), 2.2, 0.9);
        })
    })
}

/// A cross, `side` pixels square.
pub fn cross(side: i32) -> Lead {
    kept(format!("cross {side}"), || {
        pad((side, side), 23, &|pad| {
            let (a, b) = (side as f32 * 0.3, side as f32 * 0.7);
            pad.pull((a, a), (b, b + 0.4), 1.6, 0.9);
            pad.pull((b + 0.3, a - 0.3), (a, b), 1.6, 0.9);
        })
    })
}

/// What `draw` leaves on a clean sheet.
fn pad((w, h): (i32, i32), seed: i32, draw: &dyn Fn(&mut Pad)) -> Vec<u8> {
    let mut pad = Pad { w, h, lead: vec![0.0; (w * h) as usize], seed };
    draw(&mut pad);
    pad.lead.iter().map(|p| (p * 255.0).round() as u8).collect()
}

/// A drawing is made once.
fn kept(name: String, draw: impl FnOnce() -> Vec<u8>) -> Lead {
    static DONE: OnceLock<Mutex<HashMap<String, Lead>>> = OnceLock::new();
    let mut done = DONE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    done.entry(name).or_insert_with(|| Arc::new(draw())).clone()
}

/// -1..=1, always the same for the same place.
fn noise(x: i32, y: i32) -> f32 {
    let n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 15)) >> 8 & 1023) as f32 / 511.5 - 1.0
}

/// The paper a bar is drawn on.
struct Pad {
    w: i32,
    h: i32,
    lead: Vec<f32>,
    seed: i32,
}

impl Pad {
    /// One pull of the pencil, a little bent, its pressure `press` broken up by the tooth of the paper.
    fn pull(&mut self, a: (f32, f32), b: (f32, f32), width: f32, press: f32) {
        self.seed += 1;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy).max(0.01);
        let bend = (long * 0.02).min(0.7) * noise(self.seed, 5);
        let press = press * (1.0 + 0.12 * noise(self.seed, 6));
        for i in 0..self.w * self.h {
            let (x, y) = ((i % self.w) as f32 + 0.5 - a.0, (i / self.w) as f32 + 0.5 - a.1);
            let k = ((x * dx + y * dy) / (long * long)).clamp(0.0, 1.0);
            let bow = bend * 4.0 * k * (1.0 - k) / long;
            let far = (x - dx * k + dy * bow).hypot(y - dy * k - dx * bow);
            let tooth = 0.85 + 0.15 * noise(i % self.w * 7 + 3, i / self.w * 5 + 1);
            let p = &mut self.lead[i as usize];
            *p += (1.0 - *p) * (width / 2.0 + 0.5 - far).clamp(0.0, 1.0) * press * tooth;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How dark a drawing is on the whole, 0..=1.
    fn dark(px: &[u8]) -> f32 {
        px.iter().map(|&p| f32::from(p)).sum::<f32>() / 255.0 / px.len() as f32
    }

    #[test]
    fn the_drawings_are_embedded_whole() {
        if DRAWINGS.iter().all(|d| d.1.is_none()) {
            return eprintln!("skipped: no drawings in this build (tools/make_black_book_art.py makes them)");
        }
        for (key, sheet) in DRAWINGS {
            let sheet = sheet.unwrap_or_else(|| panic!("no drawing for {key}"));
            assert_eq!(sheet.len(), (SHEET * SHEET) as usize, "{key}");
            for side in [90, 104, 130, 148] {
                let px = drawing(key, side).unwrap();
                assert_eq!(px.len(), (side * side) as usize);
                assert!((0.12..0.6).contains(&dark(&px)) && (dark(&px) - dark(sheet)).abs() < 0.01, "{key}: {}", dark(&px));
                assert!(px.iter().any(|&p| p > 170) && px.iter().any(|&p| p < 10), "{key}: graphite and bare paper");
                assert!(Arc::ptr_eq(&px, &drawing(key, side).unwrap()), "made once");
            }
        }
        assert!(drawing("own", 118).is_none());
    }

    #[test]
    fn a_sheet_shrinks_evenly() {
        let flat = vec![200; (SHEET * SHEET) as usize];
        assert!([90, 104, 130, 148].iter().all(|&side| shrink(&flat, side) == vec![200; (side * side) as usize]));
        let half: Vec<u8> = (0..SHEET * SHEET).map(|i| if i % SHEET < SHEET / 2 { 255 } else { 0 }).collect();
        let small = shrink(&half, 90);
        assert!(small.chunks(90).all(|r| r[..45].iter().all(|&p| p == 255) && r[45..].iter().all(|&p| p == 0)));
    }

    #[test]
    fn a_bar_is_filled_as_far_as_it_says() {
        let fill = |percent| {
            let [edge, fill] = bar((112, 20), percent, 1);
            assert_eq!((edge.len(), fill.len()), (112 * 20, 112 * 20));
            assert!(dark(&edge) > 0.05);
            fill
        };
        let [none, quarter, half, all] = [0, 25, 50, 100].map(fill);
        assert_eq!(dark(&none), 0.0);
        assert!(dark(&quarter) > 0.06 && dark(&half) > 1.5 * dark(&quarter) && dark(&all) > 1.5 * dark(&half));
        let end = |px: &[u8]| (0..112).rev().find(|x| (0..20).any(|y| px[y * 112 + x] > 60)).unwrap();
        assert!((26..=34).contains(&end(&quarter)) && (52..=60).contains(&end(&half)) && end(&all) >= 106);
        assert_ne!(bar((112, 20), 100, 0)[1], bar((112, 20), 100, 1)[1], "no two alike");
        for side in [16, 20] {
            assert!([glass(side), cross(side)].iter().all(|s| s.len() == (side * side) as usize && (0.03..0.3).contains(&dark(s))));
        }
    }
}
