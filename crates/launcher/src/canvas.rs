// SPDX-License-Identifier: GPL-3.0-or-later
//! Smooth shapes and picture scaling on a plain `0xRRGGBB` pixel buffer, for the launcher's own drawing.
//! No Win32 here, so it is unit tested.

/// A pixel buffer being drawn on (rows top down).
pub struct Canvas<'a> {
    pub px: &'a mut [u32],
    pub w: i32,
    pub h: i32,
}

/// A rectangle in pixels: left, top, right, bottom.
pub type Box4 = [f32; 4];

fn part(c: u32, shift: u32) -> f32 {
    ((c >> shift) & 0xFF) as f32
}

/// `a` to `b` by `t` (0 to 1).
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let m = |s| ((part(a, s) + (part(b, s) - part(a, s)) * t + 0.5) as u32) << s;
    m(16) | m(8) | m(0)
}

/// The signed distance from a point to a rounded rectangle's edge (negative inside).
fn distance(x: f32, y: f32, r: Box4, radius: f32) -> f32 {
    let (hw, hh) = ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0);
    let radius = radius.min(hw).min(hh).max(0.0);
    let qx = (x - (r[0] + r[2]) / 2.0).abs() - hw + radius;
    let qy = (y - (r[1] + r[3]) / 2.0).abs() - hh + radius;
    qx.max(qy).min(0.0) + (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - radius
}

impl Canvas<'_> {
    fn each(&mut self, r: Box4, grow: f32, mut f: impl FnMut(f32, f32) -> (u32, f32)) {
        let (x0, y0) = (((r[0] - grow).floor() as i32).max(0), ((r[1] - grow).floor() as i32).max(0));
        let (x1, y1) = (((r[2] + grow).ceil() as i32).min(self.w), ((r[3] + grow).ceil() as i32).min(self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (colour, alpha) = f(x as f32 + 0.5, y as f32 + 0.5);
                if alpha > 0.0 {
                    let p = &mut self.px[(y * self.w + x) as usize];
                    *p = mix(*p, colour, alpha);
                }
            }
        }
    }

    /// A filled rounded rectangle, shaded from `top` to `bottom`.
    pub fn fill(&mut self, r: Box4, radius: f32, top: u32, bottom: u32) {
        self.each(r, 1.0, |x, y| {
            let t = (y - r[1]) / (r[3] - r[1]).max(1.0);
            (mix(top, bottom, t), (0.5 - distance(x, y, r, radius)).clamp(0.0, 1.0))
        });
    }

    /// The outline of a rounded rectangle, `width` pixels wide, drawn inside its edge.
    pub fn stroke(&mut self, r: Box4, radius: f32, width: f32, colour: u32) {
        self.each(r, 1.0, |x, y| {
            let d = distance(x, y, r, radius);
            (colour, ((0.5 - d).clamp(0.0, 1.0) - (0.5 - d - width).clamp(0.0, 1.0)).max(0.0))
        });
    }

    /// A soft shadow of a rounded rectangle.
    pub fn shadow(&mut self, r: Box4, radius: f32, blur: f32, strength: f32) {
        self.each(r, blur, |x, y| {
            let t = (0.5 - distance(x, y, r, radius) / (2.0 * blur)).clamp(0.0, 1.0);
            (0, strength * t * t * (3.0 - 2.0 * t))
        });
    }

    /// A line with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, colour: u32) {
        let r = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).max(1e-6);
        self.each(r, width + 1.0, |x, y| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / length).clamp(0.0, 1.0);
            let d = ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt() - width / 2.0;
            (colour, (0.5 - d).clamp(0.0, 1.0))
        });
    }

    /// One colour through a coverage mask (0 to 1) of `mw` columns, at `x`, `y`.
    pub fn mask(&mut self, mask: &[f32], mw: i32, x: i32, y: i32, colour: u32, strength: f32) {
        let mh = mask.len() as i32 / mw.max(1);
        self.each([x as f32, y as f32, (x + mw) as f32, (y + mh) as f32], 0.0, |px, py| {
            (colour, strength * mask[((py as i32 - y) * mw + px as i32 - x) as usize])
        });
    }
}

/// The source pixels one output pixel covers, and how much of each.
fn weights(edges: &[f64], size: usize) -> Vec<(usize, Vec<f32>)> {
    edges
        .windows(2)
        .map(|e| {
            // An enlarged picture has less than one source pixel here: spread it so the steps stay soft.
            let middle = (e[0] + e[1]) / 2.0;
            let half = ((e[1] - e[0]) / 2.0).max(0.5);
            let (a, b) = (middle - half, middle + half);
            let first = a.floor().clamp(0.0, size as f64 - 1.0) as usize;
            let last = (b.ceil().clamp(1.0, size as f64) as usize).max(first + 1);
            let mut w: Vec<f32> = (first..last).map(|i| ((b.min(i as f64 + 1.0) - a.max(i as f64)).max(0.0)) as f32).collect();
            let sum: f32 = w.iter().sum();
            if sum > 0.0 {
                w.iter_mut().for_each(|v| *v /= sum);
            } else {
                w[0] = 1.0;
            }
            (first, w)
        })
        .collect()
}

/// Scales `src` (`sw` columns) so that output column `i` shows the source from `xs[i]` to `xs[i + 1]`, and the same
/// for the rows. The result is `xs.len() - 1` columns wide.
pub fn scale(src: &[u32], sw: usize, xs: &[f64], ys: &[f64]) -> Vec<u32> {
    let (w, sh) = (xs.len() - 1, src.len() / sw.max(1));
    let (cols, rows) = (weights(xs, sw), weights(ys, sh));
    let mut line = vec![[0f32; 3]; sh * w];
    let used = rows.iter().map(|(f, _)| *f).min().unwrap_or(0)..rows.iter().map(|(f, v)| f + v.len()).max().unwrap_or(0);
    for y in used {
        let row = &src[y * sw..(y + 1) * sw];
        for (out, (first, ws)) in line[y * w..(y + 1) * w].iter_mut().zip(&cols) {
            for (p, k) in row[*first..].iter().zip(ws) {
                out[0] += part(*p, 16) * k;
                out[1] += part(*p, 8) * k;
                out[2] += part(*p, 0) * k;
            }
        }
    }
    let mut out = Vec::with_capacity(w * rows.len());
    let mut sum = vec![[0f32; 3]; w];
    for (first, ws) in &rows {
        sum.fill([0.0; 3]);
        for (i, k) in ws.iter().enumerate() {
            for (s, v) in sum.iter_mut().zip(&line[(first + i) * w..(first + i + 1) * w]) {
                for c in 0..3 {
                    s[c] += v[c] * k;
                }
            }
        }
        out.extend(sum.iter().map(|s| {
            let c = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
            c(s[0]) << 16 | c(s[1]) << 8 | c(s[2])
        }));
    }
    out
}

/// Even steps over a source of `size`, for a plain resize to `n`.
pub fn even(size: usize, n: usize) -> Vec<f64> {
    (0..=n).map(|i| i as f64 * size as f64 / n.max(1) as f64).collect()
}

/// Softens a coverage mask by `radius` pixels (two box passes each way).
pub fn blur(mask: &mut [f32], w: usize, radius: usize) {
    if radius == 0 || w == 0 {
        return;
    }
    let h = mask.len() / w;
    let pass = |mask: &mut [f32], n: usize, lines: usize, step: usize, next: usize| {
        let mut copy = vec![0f32; n];
        for l in 0..lines {
            for (i, c) in copy.iter_mut().enumerate() {
                *c = mask[l * next + i * step];
            }
            let mut sum: f32 = copy.iter().take(radius).sum();
            for i in 0..n {
                sum += copy.get(i + radius).copied().unwrap_or(0.0);
                if i > radius {
                    sum -= copy[i - radius - 1];
                }
                mask[l * next + i * step] = sum / (2 * radius + 1) as f32;
            }
        }
    };
    for _ in 0..2 {
        pass(mask, w, h, 1, w);
        pass(mask, h, w, w, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_colour_survives_any_scaling() {
        let src = vec![0x80A0C0; 40 * 30];
        for (w, h) in [(7, 5), (40, 30), (133, 91)] {
            let out = scale(&src, 40, &even(40, w), &even(30, h));
            assert_eq!(out.len(), w * h);
            assert!(out.iter().all(|p| *p == 0x80A0C0), "{w}x{h}");
        }
    }

    #[test]
    fn halving_averages_and_the_natural_size_copies() {
        let src = [0x000000, 0x202020, 0x404040, 0x606060];
        assert_eq!(scale(&src, 4, &even(4, 2), &even(1, 1)), [0x101010, 0x505050]);
        assert_eq!(scale(&src, 4, &even(4, 4), &even(1, 1)), src);
    }

    #[test]
    fn shapes_stay_inside_their_box_and_the_buffer() {
        let mut px = vec![0xFFFFFF; 20 * 20];
        let mut c = Canvas { px: &mut px, w: 20, h: 20 };
        c.fill([5.0, 5.0, 15.0, 15.0], 3.0, 0, 0);
        c.stroke([-4.0, -4.0, 30.0, 30.0], 2.0, 2.0, 0x123456);
        c.line((18.0, 18.0), (40.0, 40.0), 1.0, 0x123456);
        assert_eq!(px[10 * 20 + 10], 0);
        assert_eq!(px[10 * 20 + 4], 0xFFFFFF);
        assert_eq!(px[2 * 20 + 2], 0xFFFFFF);
        assert!(px[5 * 20 + 5] > 0x808080, "a round corner is nearly clear");
    }

    #[test]
    fn a_blurred_mask_keeps_its_weight() {
        let mut m = vec![0f32; 41 * 41];
        m[20 * 41 + 20] = 1.0;
        blur(&mut m, 41, 3);
        assert!((m.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(m[20 * 41 + 20] < 0.1 && m[20 * 41 + 24] > 0.0);
    }
}
