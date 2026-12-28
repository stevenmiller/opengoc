// SPDX-License-Identifier: GPL-3.0-or-later
//! The Little Black Book's icon (GU47), painted in code: a worn leather notebook with brass corners, a tooled gold dollar
//! and a red ribbon. Our own artwork; no picture is read or stored.

use std::sync::OnceLock;

/// Its size with the 800 and the 640 art set.
pub const SIZES: [(i32, i32); 2] = [(36, 44), (29, 35)];

/// The icon as (red, green, blue, cover), 0..=255 each, row by row.
pub fn pixels(small: bool) -> &'static [[u8; 4]] {
    static ICONS: OnceLock<[Vec<[u8; 4]>; 2]> = OnceLock::new();
    &ICONS.get_or_init(|| SIZES.map(|(w, h)| paint(w, h)))[usize::from(small)]
}

type Rgb = [f32; 3];
/// Samples a side of each pixel.
const FINE: i32 = 8;

fn paint(w: i32, h: i32) -> Vec<[u8; 4]> {
    let scale = SIZES[0].0 as f32 / w as f32;
    let mut out = Vec::with_capacity((w * h) as usize);
    for i in 0..w * h {
        let (mut sum, mut cover, mut shade) = ([0f32; 3], 0f32, 0f32);
        for k in 0..FINE * FINE {
            let x = ((i % w) as f32 + ((k % FINE) as f32 + 0.5) / FINE as f32) * scale;
            let y = ((i / w) as f32 + ((k / FINE) as f32 + 0.5) / FINE as f32) * scale;
            if let Some(c) = book(x, y) {
                cover += 1.0;
                for (s, c) in sum.iter_mut().zip(c) {
                    *s += c;
                }
            }
            // a soft shadow below and to the right
            shade += (0..9).filter(|n| book(x - 1.4 + (n % 3 - 1) as f32, y - 1.6 + (n / 3 - 1) as f32).is_some()).count() as f32 / 9.0;
        }
        let n = (FINE * FINE) as f32;
        let (cover, shade) = (cover / n, 0.6 * shade / n);
        let all = cover + shade * (1.0 - cover);
        let c = sum.map(|s| if all > 0.0 { (s / n / all).round() as u8 } else { 0 });
        out.push([c[0], c[1], c[2], (all * 255.0).round() as u8]);
    }
    out
}

/// The grain of the leather: smooth noise, -1..=1.
fn grain(x: f32, y: f32) -> f32 {
    let at = |x: i32, y: i32| {
        let n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
        ((n >> 13) & 255) as f32 / 127.5 - 1.0
    };
    let (x, y) = (x * 2.6, y * 2.6);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(ix, iy), at(ix + 1, iy), fx), mix(at(ix, iy + 1), at(ix + 1, iy + 1), fx), fy)
}

/// The colour of the notebook at (x, y) of a 36 x 44 icon; `None` beside it.
fn book(x: f32, y: f32) -> Option<Rgb> {
    // it lies a little askew
    let (s, c) = 6f32.to_radians().sin_cos();
    let (dx, dy) = (x - 18.0, y - 22.0);
    let (x, y) = (18.0 + dx * c - dy * s, 22.0 + dx * s + dy * c);
    let (x0, y0, x1, y1) = (4.0, 3.0, 30.0, 38.0);
    let inside = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let (cx, cy) = (x.clamp(x0 + r, x1 - r), y.clamp(y0 + r, y1 - r));
        (x - cx).hypot(y - cy) <= r
    };
    // the ribbon hangs out below
    if (13.0..16.0).contains(&x) && y > y1 && y < 43.0 - 1.2 * (1.0 - (x - 14.5).abs() / 1.5) {
        return Some(if x < 13.9 { [212.0, 74.0, 58.0] } else { [166.0, 28.0, 24.0] });
    }
    if !inside(x0, y0, x1, y1, 1.6) {
        // the page block between the covers
        if inside(x0 + 2.0, y0 + 2.0, x1 + 1.5, y1 + 1.8, 0.2) {
            let leaf = ((x - x1).max(y - y1) * 2.7).fract() < 0.35;
            return Some(if leaf { [160.0, 138.0, 98.0] } else { [214.0, 198.0, 158.0] });
        }
        return inside(x0 + 1.0, y0 + 2.0, x1 + 2.3, y1 + 2.6, 1.6).then_some([20.0, 14.0, 12.0]);
    }
    // brass corners
    for cy in [y0, y1] {
        let d = 6.5 - (x1 - x) - (y - cy).abs();
        if d >= 0.0 {
            return Some(if d < 0.6 { [236.0, 206.0, 122.0] } else { [158.0, 120.0, 44.0] });
        }
    }
    // the dollar: two bowls and a stroke, with a dark edge pressed into the leather
    let (mx, my) = (18.5, 20.5);
    let dollar = |x: f32, y: f32| {
        let bowl = |cy: f32, open: &dyn Fn(f32, f32) -> bool| {
            let (dx, dy) = (x - mx, y - cy);
            (dx.hypot(dy) - 2.7).abs() < 0.75 && !open(dx, dy)
        };
        bowl(my - 2.5, &|dx, dy| dx > 0.4 && dy > -0.6) || bowl(my + 2.5, &|dx, dy| dx < -0.4 && dy < 0.6) || ((x - mx).abs() < 0.45 && (y - my).abs() < 7.0)
    };
    if dollar(x, y) {
        return Some([226.0, 186.0, 92.0]);
    }
    if dollar(x - 0.5, y - 0.5) {
        return Some([12.0, 8.0, 5.0]);
    }
    // its tooled frame
    let (fx, fy) = ((x - mx).abs() - 7.5, (y - my).abs() - 9.0);
    if fx.max(fy).abs() < 0.3 {
        return Some([176.0, 138.0, 58.0]);
    }
    // the hinge
    if (x - x0 - 4.2).abs() < 0.3 {
        return Some([10.0, 7.0, 6.0]);
    }
    if (x - x0 - 4.8).abs() < 0.2 {
        return Some([92.0, 78.0, 70.0]);
    }
    // leather, lit from the top left and worn paler along the edges
    let edge = (x - x0).min(y - y0).min(x1 - x).min(y1 - y);
    let light = 58.0 - 30.0 * (x + y) / 80.0 + 16.0 * grain(x, y) + 26.0 * (1.0 - edge / 1.3).max(0.0);
    Some([light * 1.08, light * 0.92, light * 0.86])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_a_dark_book_on_nothing() {
        for (small, (w, h)) in [false, true].into_iter().zip(SIZES) {
            let px = pixels(small);
            assert_eq!(px.len(), (w * h) as usize);
            assert_eq!(px[(w - 1) as usize][3], 0, "its corners are clear");
            let solid: Vec<_> = px.iter().filter(|p| p[3] == 255).collect();
            assert!(solid.len() * 2 > px.len());
            assert!(solid.iter().filter(|p| p[0] < 90 && p[1] < 90 && p[2] < 90).count() * 2 > solid.len());
            assert!(solid.iter().any(|p| p[0] > 180 && p[2] < 110) && solid.iter().any(|p| p[0] > 140 && p[1] < 60), "gold and the ribbon");
        }
    }
}
