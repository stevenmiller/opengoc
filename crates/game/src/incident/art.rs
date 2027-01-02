// SPDX-License-Identifier: GPL-3.0-or-later
//! The binding and original ink illustrations, drawn once at each book size.
//! Nothing here samples the game or the simulation's random stream.
use super::Category;
use crate::gfx::Frame;
use std::sync::OnceLock;

pub(super) const PAPER: u32 = 0xf3e8cc;
pub(super) const INK: u32 = 0x2d231c;
pub(super) const UMBER: u32 = 0x66513a;
pub(super) const RED: u32 = 0x8b251e;
pub(super) const GREEN: u32 = 0x24483f;
pub(super) const BRASS: u32 = 0xab9063;
pub(super) const LEATHER: u32 = 0x4a201b;
pub(super) const SIZE: [(i32, i32); 2] = [(776, 576), (628, 466)];
pub(super) const PLATE: [(i32, i32); 2] = [(324, 102), (262, 82)];

fn noise(x: i32, y: i32) -> i32 {
    let z = x.wrapping_mul(0x1b873593) ^ y.wrapping_mul(0x45d9f3b);
    ((z ^ (z >> 12)).wrapping_mul(0x3449f5) >> 16) & 255
}

fn shade(rgb: u32, d: i32) -> u32 {
    let channel = |k: u32| ((((rgb >> k) & 255) as i32 + d).clamp(0, 255) as u32) << k;
    channel(16) | channel(8) | channel(0)
}

/// The fill marks coverage in scaled UI layers and occludes earlier sharp text. Replace its ink row by row.
fn lay(f: &mut Frame, x: i32, y: i32, (w, h): (i32, i32), pixels: &[u32]) {
    let (x0, y0, x1, y1) = f.clip;
    let (lo, hi) = (x.max(x0), (x + w).min(x1));
    if hi <= lo { return; }
    f.fill(x, y, w, h, PAPER);
    for row in y.max(y0)..(y + h).min(y1) {
        let n = (hi - lo) as usize;
        let dst = (f.w * row + lo) as usize;
        let src = (w * (row - y) + lo - x) as usize;
        f.px[dst..dst + n].copy_from_slice(&pixels[src..src + n]);
    }
}

pub(super) fn binding(f: &mut Frame, x: i32, y: i32, small: bool) {
    static PAGES: [OnceLock<Vec<u32>>; 2] = [const { OnceLock::new() }; 2];
    let (w, h) = SIZE[small as usize];
    let pixels = PAGES[small as usize].get_or_init(|| {
        let mut paper = Vec::with_capacity((w * h) as usize);
        let rim = if small { 9 } else { 13 };
        for j in 0..h {
            for i in 0..w {
                let (dx, dy) = (i.min(w - i - 1), j.min(h - j - 1));
                let edge = dx.min(dy);
                let spine = w / 2 - dx;
                let grain = noise(i, j) - 128;
                let colour = if edge < rim {
                    // Corner guards, hand stitching and a bevel pressed into the cover.
                    if dx + dy < 2 * rim - 2 && edge > 0 {
                        shade(0xc09254, if edge == 1 || edge == 4 { 62 } else { grain / 6 - 16 })
                    } else if edge == 5 && (i + j) % 5 < 3 {
                        0xb48b5a
                    } else {
                        shade(LEATHER, grain / 8 + match edge { 0 => -39, 1 => 40, 2 => 14, 3 => -14, _ => 0 })
                    }
                } else if edge < rim + 4 {
                    [0x32231b, 0xa99068, 0xf1dbb3, 0xbba17d][(edge - rim) as usize]
                } else if spine < 5 {
                    [0, 0x241d1a, 0x78604a, 0xad9270, 0xcdb68e][spine as usize]
                } else {
                    let wear = (rim + 12 - edge).max(0) * 2 + (20 - spine).max(0) * 2;
                    shade(PAPER, grain / 18 + noise(i / 5, j / 5) / 48 - 3 - wear)
                };
                paper.push(colour);
            }
        }
        // Brass rings and reinforced eyelets, two pairs and a single central ring.
        for offset in [-8, -5, 0, 5, 8] {
            let y = h / 2 + offset * (h / 20);
            for j in -7..=8 {
                for i in -18i32..=18 {
                    let hole = (i.abs() - 11).pow(2) + j * j;
                    let at = ((y + j) * w + w / 2 + i) as usize;
                    let height = j + 2 - (i * i) / 43;
                    paper[at] = if i.abs() <= 12 && (-2..=3).contains(&height) {
                        shade([0x392e21, 0xb38b4c, 0xffecae, 0xd7b66c, 0x796035, 0x443623][(height + 2) as usize], -i.abs() * 2)
                    } else if hole <= 14 { 0x38271c }
                    else if hole <= 32 { shade(BRASS, if j < 0 { 16 } else { -28 }) }
                    else if i.abs() <= 12 && (3..=7).contains(&height) { shade(paper[at], -47) }
                    else { paper[at] };
                }
            }
        }
        paper
    });
    lay(f, x, y, (w, h), pixels);
}

/// A small press proof. Coordinates refer to a 320 by 100 plate. The cuts are made at twice that resolution.
struct Print(Vec<u8>);

impl Print {
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, ink: u8) {
        for row in (y * 2).max(0)..((y + h) * 2).min(200) {
            let start = 640 * row + (x * 2).clamp(0, 640);
            let end = 640 * row + ((x + w) * 2).clamp(0, 640);
            if end > start { self.0[start as usize..end as usize].fill(ink); }
        }
    }

    fn stroke(&mut self, (x, y): (i32, i32), (u, v): (i32, i32), ink: u8) {
        let n = ((x - u).abs().max((y - v).abs()) * 2).max(1);
        for i in 0..=n {
            let a = 2 * x + 2 * (u - x) * i / n;
            let b = 2 * y + 2 * (v - y) * i / n;
            if (0..640).contains(&a) && (0..200).contains(&b) { self.0[(b * 640 + a) as usize] = ink; }
        }
    }

    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, ink: u8) {
        for dy in -h * 2..h * 2 {
            let row = y * 2 + dy;
            if !(0..200).contains(&row) { continue; }
            let r = ((1. - ((dy as f32 + 0.5) / (h * 2) as f32).powi(2)).sqrt() * (w * 2) as f32).round() as i32;
            let p = |dx: i32| (row * 640 + (x * 2 + dx).clamp(0, 640)) as usize;
            self.0[p(-r)..p(r)].fill(ink);
        }
    }

    fn polygon(&mut self, points: &[(i32, i32)], ink: u8) {
        let Some(&(mut x, mut y)) = points.last() else { return };
        let mut ends = Vec::new();
        for j in 0..200 {
            ends.clear();
            for &(u, v) in points {
                if (y * 2 <= j) != (v * 2 <= j) {
                    let t = (j * 2 + 1 - 4 * y) as f32 / (4 * (v - y)) as f32;
                    ends.push(((x as f32 + t * (u - x) as f32) * 2.).round().clamp(0., 640.) as usize);
                }
                (x, y) = (u, v);
            }
            ends.sort_unstable();
            for span in ends.chunks_exact(2) {
                let start = (j * 640) as usize;
                self.0[start + span[0]..start + span[1]].fill(ink);
            }
        }
    }

    fn block(&mut self, x: i32, roof: i32, w: i32, shade: u8) {
        self.bar(x, roof, w, 100, shade);
        self.bar(x + w * 2 / 3, roof, w / 3, 100, shade + 26);
        self.bar(x - 1, roof, w + 2, 1, shade - 12);
        self.bar(x + 2, roof - 3, w / 3, 3, shade);
        for i in (x + 2..x + w - 1).step_by(4) {
            for j in (roof + 3..93).step_by(5) {
                self.bar(i, j, 2, 3, if noise(i, j) > 201 { 220 } else { shade - 19 });
            }
        }
    }

    fn skyline(&mut self) {
        for j in 0..100 {
            self.bar(0, j, 320, 1, 141 + j as u8);
        }
        self.oval(207, 42, 34, 34, 246);
        // Wisps of exhaust, two rows of rooftops, a stepped tower and its aerial.
        for i in 0..130 {
            let (x, y) = (noise(i, 9) * 2 - 88, noise(i, 2) / 4);
            self.stroke((x, y), (x + noise(i, 3) / 5, y - 1), if i % 3 == 0 { 202 } else { 134 });
        }
        for n in 0..27 {
            let x = 13 * n - 8;
            self.block(x, 33 + noise(n, 27) / 8, 11 + noise(n, 11) / 24, 118);
        }
        for n in 0..16 {
            self.block(21 * n - 9, 48 + noise(n, 11) / 7, 14 + noise(n, 24) / 20, 69);
        }
        self.block(57, 27, 31, 57);
        self.block(61, 19, 23, 61);
        self.bar(67, 14, 12, 7, 66);
        self.polygon(&[(67, 14), (73, 5), (79, 14)], 62);
        self.stroke((73, 0), (73, 10), 35);
        // Water tank with a conical lid and timber frame.
        for x in [253, 266] {
            self.bar(x, 30, 2, 38, 34);
            self.stroke((x, 39), (519 - x, 57), 33);
        }
        self.polygon(&[(248, 23), (260, 17), (272, 23)], 23);
        self.bar(251, 23, 18, 16, 42);
        for x in [262, 265, 267] { self.bar(x, 24, 1, 14, 116); }
        for y in [25, 34, 38] { self.bar(250, y, 20, 1, 24); }
        // Tram cables and wet street.
        for y in [12, 15, 24] {
            for x in 0..320 {
                let h = |x: i32| y + 15 - (x - 160).pow(2) / 900;
                self.stroke((x, h(x)), (x + 1, h(x + 1)), 38);
            }
        }
        for x in [14, 301] {
            self.bar(x, 0, 4, 90, 20);
            self.bar(x - 7, 6, 20, 2, 14);
            self.bar(x - 4, 4, 2, 5, 24);
            self.bar(x + 8, 4, 2, 5, 24);
        }
        self.bar(0, 83, 320, 17, 12);
        for x in (0..320).step_by(2) {
            self.bar(x, 85 + noise(x, 64) / 16, noise(x, 4) / 8, 1, (noise(x, 35) / 2) as u8);
        }
    }

    /// A touring sedan, looking along the running board towards the radiator.
    fn sedan(&mut self) {
        self.oval(167, 94, 104, 4, 3);
        self.polygon(&[(69, 78), (80, 59), (95, 55), (104, 24), (111, 21), (164, 21), (173, 24), (186, 49),
                        (231, 54), (237, 60), (237, 86), (83, 86)], 9);
        for (x, k) in [(106, 0), (136, 4), (161, 10)] {
            self.polygon(&[(x, 28), (x + 13, 28), (x + 13 + k, 49), (x + k - 4, 49)], 150);
            self.polygon(&[(x, 28), (x + 13, 28), (x + k - 4, 49)], 212);
        }
        self.stroke((181, 51), (231, 55), 205);
        self.stroke((179, 54), (231, 57), 89);
        self.bar(107, 53, 63, 1, 120);
        self.bar(103, 79, 77, 2, 149);
        for x in [118, 148] { self.bar(x, 56, 6, 1, 221); }
        for x in (186..213).step_by(4) { self.bar(x, 59, 1, 11, 152); }
        self.bar(224, 57, 10, 23, 168);
        for x in (226..234).step_by(2) { self.bar(x, 58, 1, 21, 14); }
        self.bar(210, 81, 35, 3, 158);
        for x in [98, 191] {
            self.oval(x, 78, 20, 18, 5);
            self.oval(x, 80, 15, 15, 157);
            self.oval(x, 80, 12, 12, 13);
            for i in 0..16 {
                let (s, c) = (i as f32 * std::f32::consts::PI / 8.).sin_cos();
                self.stroke((x, 80), (x + (11. * c) as i32, 80 + (11. * s) as i32), 193);
            }
            self.oval(x, 80, 5, 5, 67);
            self.oval(x, 80, 3, 3, 226);
            for a in -18..=18 {
                self.bar(x + a, 59 + a * a / 35, 1, 1, 171);
            }
        }
        for x in [217, 239] {
            self.oval(x, 64, 6, 7, 20);
            self.oval(x, 64, 4, 5, 218);
            self.oval(x + 1, 64, 3, 3, 255);
        }
    }

    fn courthouse(&mut self) {
        self.polygon(&[(68, 39), (160, 6), (252, 39)], 28);
        self.polygon(&[(78, 38), (160, 10), (242, 38)], 198);
        self.polygon(&[(87, 36), (160, 14), (233, 36)], 80);
        self.oval(160, 27, 8, 8, 202);
        self.oval(160, 27, 6, 6, 92);
        self.bar(71, 39, 179, 6, 154);
        self.bar(79, 46, 162, 45, 18);
        for x in (80..238).step_by(21) {
            self.bar(x, 46, 13, 42, 171);
            self.bar(x + 9, 46, 4, 42, 90);
            self.bar(x + 2, 46, 2, 42, 229);
            self.bar(x - 2, 45, 17, 5, 142);
            self.bar(x - 1, 45, 15, 2, 220);
            self.bar(x - 2, 85, 17, 4, 177);
        }
        for i in 0..5 {
            self.bar(72 - i * 4, 89 + i * 3, 177 + i * 8, 3, 62);
            self.bar(72 - i * 4, 89 + i * 3, 177 + i * 8, 1, 183);
        }
    }

    fn lookout(&mut self, x: i32, y: i32, direction: i32) {
        let mut cut = |path: &[(i32, i32)], colour| {
            self.polygon(&path.iter().map(|(u, v)| (x + u * direction, y + v)).collect::<Vec<_>>(), colour);
        };
        // Turned-up coat, a sliver of shirt and the lapels.
        cut(&[(-82, 106), (-65, 78), (-30, 65), (-37, 49), (-12, 47), (13, 58), (26, 55), (28, 70),
              (53, 86), (65, 108)], 7);
        cut(&[(-70, 100), (-59, 80), (-27, 69), (-48, 89)], 51);
        cut(&[(-34, 53), (-23, 73), (5, 98), (-15, 62)], 61);
        cut(&[(-23, 69), (-22, 81), (-8, 87), (-13, 89), (9, 103)], 39);
        cut(&[(0, 68), (22, 63), (22, 100)], 190);
        cut(&[(1, 69), (16, 78), (28, 64), (11, 86)], 68);
        cut(&[(9, 81), (16, 78), (23, 87), (20, 89), (29, 107), (15, 107), (16, 89)], 9);
        cut(&[(29, 71), (47, 92), (35, 87), (42, 101)], 67);
        // Profile under a tilted brim.
        cut(&[(-26, 23), (23, 28), (25, 42), (32, 51), (26, 53), (26, 63), (20, 70),
              (7, 70), (-21, 58)], 12);
        cut(&[(20, 40), (30, 50), (24, 51), (26, 54), (15, 52)], 190);
        cut(&[(12, 54), (23, 55), (25, 57), (15, 56)], 121);
        cut(&[(20, 59), (25, 59), (23, 65), (18, 68), (11, 66), (17, 63)], 143);
        cut(&[(-15, 40), (-8, 41), (-8, 49), (-11, 45), (-12, 53), (-17, 45)], 94);
        cut(&[(-46, 22), (-27, 21), (-19, 4), (-10, 0), (12, 5), (22, 6), (30, 31),
              (50, 42), (35, 44), (-17, 34), (-44, 26)], 5);
        cut(&[(-22, 20), (-15, 5), (2, 10), (19, 8), (24, 27), (-11, 17)], 40);
        cut(&[(-18, 14), (-14, 7), (0, 12)], 107);
        cut(&[(-39, 24), (-8, 27), (42, 42), (5, 32)], 128);
        cut(&[(-12, 19), (14, 26), (26, 27), (27, 30), (14, 28)], 88);
    }

    fn till(&mut self) {
        for (x, n) in [(118, 10), (158, 15), (203, 8), (173, 4), (248, 2)] {
            for i in 0..n {
                let y = 89 - i * 5;
                self.oval(x, y, 22, 6, 18);
                self.oval(x, y - 2, 22, 6, 107);
                self.oval(x, y - 4, 22, 6, 234);
                self.oval(x, y - 4, 19, 5, 151);
                self.oval(x - 3, y - 4, 6, 3, 212);
                for d in -10..9 { self.bar(x + 2 * d, y + 1 - d * d / 30, 1, 2, 49); }
            }
        }
    }

    /// A corner shop with a scalloped canvas awning and two stocked windows.
    fn shop(&mut self) {
        self.bar(80, 10, 160, 86, 42);
        for row in 0..20 {
            for col in 0..13 {
                self.bar(80 + col*12 + row%2*6, 10 + row*4, 11, 3, 67);
            }
        }
        for (x, y, w, h, shade) in [(74, 6, 176, 5, 18), (78, 9, 167, 2, 179), (84, 13, 155, 15, 20),
                (87, 15, 149, 1, 191), (87, 25, 149, 1, 169), (87, 45, 148, 50, 14),
                (77, 93, 168, 4, 25), (77, 93, 168, 1, 190)] {
            self.bar(x, y, w, h, shade);
        }
        for (x, y) in [(143, 20), (161, 20), (179, 20)] {
            self.polygon(&[(x-5,y), (x,y-3), (x+5,y), (x,y+3)], 179);
        }
        self.bar(147, 47, 28, 46, 75);
        self.bar(150, 50, 22, 24, 184);
        self.bar(150, 76, 22, 15, 30);
        self.oval(169, 78, 1, 2, 231);
        for x in [91, 180] {
            self.bar(x, 48, 51, 32, 168);
            self.polygon(&[(x,48), (x+28,48), (x,78)], 211);
            self.bar(x+24, 48, 2, 33, 19);
            self.bar(x, 59, 51, 1, 31);
            for j in 0..7 {
                let a = x+3+7*j;
                let h = noise(a, 17) / 24 + 4;
                self.bar(a, 80-h, 5, h, 32);
                self.bar(a+1, 77-h, 2, 4, 32);
                self.bar(a+1, 82-h, 3, 4, 147);
            }
            self.bar(x-1, 81, 54, 2, 161);
        }
        for i in 0..15 {
            let (top, bottom) = (86+i*10, 71+i*12);
            let v = if i%2 == 0 { 201 } else { 48 };
            self.polygon(&[(top,28), (top+10,28), (bottom+12,42), (bottom,42)], v);
            self.bar(bottom,42,12,3,v-24);
            self.oval(bottom+6,45,6,4,v-24);
        }
        self.stroke((71,41),(250,41),24);
    }

    fn develop(category: Category, (w, h): (i32, i32)) -> Vec<u32> {
        let mut p = Self(vec![0; 640 * 200]);
        p.skyline();
        match category {
            Category::Violence => p.sedan(),
            Category::Law => p.courthouse(),
            Category::Money => p.till(),
            Category::Business => p.shop(),
            Category::Crew => {
                p.lookout(217, 13, -1);
                p.lookout(117, 3, 1);
            }
            Category::Intel => p.lookout(153, 4, 1),
        }
        let mut print = Vec::with_capacity((w * h) as usize);
        for j in 0..h {
            for i in 0..w {
                let (x, y) = (i * 638 / w, j * 198 / h);
                let at = (y * 640 + x) as usize;
                let grey = [0, 1, 640, 641].map(|k| i32::from(p.0[at + k])).iter().sum::<i32>() / 4;
                let grain = (noise(i, j) - 128) / 5 + (i + j % 2) % 2 * 18 - 9;
                let a = (grey + grain).clamp(0, 255) as u32;
                let tint = |k: u32| (((0x211c1bu32 >> k & 255) * (255 - a) + (0xffedc5u32 >> k & 255) * a) / 255) << k;
                print.push(tint(16) | tint(8) | tint(0));
            }
        }
        print
    }
}

pub(super) fn picture(f: &mut Frame, x: i32, y: i32, small: bool, category: Category) {
    static PRINTS: [[OnceLock<Vec<u32>>; 6]; 2] = [const { [const { OnceLock::new() }; 6] }; 2];
    let size = PLATE[small as usize];
    let image = PRINTS[small as usize][category as usize].get_or_init(|| Print::develop(category, size));
    let (w, h) = size;
    f.fill(x - 4, y - 3, w + 10, h + 10, 0xb6a586);
    f.fill(x - 5, y - 5, w + 10, h + 10, 0xfff6dc);
    f.rect(x - 5, y - 5, w + 10, h + 10, BRASS);
    lay(f, x, y, size, image);
    // Photo corners.
    for r in 0..13 {
        f.fill(x - 5, y - 5 + r, 13 - r, 1, UMBER);
        f.fill(x + w - 8 + r, y + h + 4 - r, 13 - r, 1, UMBER);
    }
}
