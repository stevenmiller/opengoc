// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan large city (docs/fan_large_city.md section 5 step 5, docs/fan_large_city_step5.md; run 82 c): the layout
//! stage of `Economy_new` for a city wider or taller than the original's 40 × 32 blocks (the owner's "Huge"
//! 80 × 64, answer Q6). The original's layout draws in absolute 40 × 32 windows (river rows 15..20, avenue
//! columns 4..7 / 11..14 / 26..29, rows 3..5 / 10..12 / 21..23); here the windows are spread over the map:
//!
//! - **6 + 6 tram avenues** ([`AVENUES`]), avenue `i` drawn in a window around `(2i + 1) / 12` of the width /
//!   height (columns `base + (rand() & 3)`, rows `base + rand() % 3`, re-drawn on a diagonal river column / the
//!   railway column / the station row, as the original);
//! - **one river** in the band of the original's rows scaled by `h / 32` ([`band`]; same course rules);
//! - **one railway** (the original's draw: `w/2 + rand() % 6 + (−16 | 10)` is already relative to the middle);
//! - **one downtown**: the city centre, its six landmarks and the civic ring between the middle avenues (2 and 3),
//!   the outer corner blocks at avenues 0 and 5 (the original's code on `CityPlan::inner_box` / `outer_box`);
//! - **three secondary business centres** ([`SECONDARY`], [`secondary`]): in three of the four boxes
//!   diagonal to downtown, a type-0x31 centre block and two type-0x31 landmarks, each a growth seed;
//! - **growth seeds scaled**: the original's 12 seeds claim [`SPREAD`] × their cells, the secondary centres add 9
//!   seeds (table size [`SEEDS`]).
//!
//! Steps 8..10 (civic buildings, corner blocks, lots, multi-block buildings, docks, growth, houses) and everything
//! after `Economy_new` (tiles, junctions, trams, vehicles, people, gang HQs) are the original's code on the bigger
//! plan. A city of the original size never comes here: its layout is the original's code and draws.
//!
//! Run 82 q: a [`super::LayoutEdit`] chooses a large city's layout through its `large` fields
//! ([`super::LargeLayoutEdit`]: the 6 + 6 avenues, the secondary centres) as the original-size fields choose the
//! original's: every draw is still made, a chosen value replaces it when the generator's rules allow it, else the
//! draw is kept and the reason noted. The river course, the railway / river choice, the railway column, the station
//! row, the city centre, the growth values and the parks use the shared code (and its edit fields) unchanged.

use crate::rng::GameRng;

use super::{border, centre, chosen_kind, growth_seed, landmarks, place, rail, river_with, CityPlan, RiverBand, TileLayer, LAYOUT_EDIT, UNSET};

/// Tram avenue columns (and rows) of a large city (owner answer Q6: 6 + 6).
pub const AVENUES: usize = 6;
/// Secondary business centres (owner answer Q6: three).
pub const SECONDARY: usize = 3;
/// Landmark blocks around each secondary centre.
pub const SECONDARY_LANDMARKS: usize = 2;
/// Growth seed table size of a large city (the original's is 12: 12 original + 3 × 3 secondary = 21 used).
pub const SEEDS: usize = 32;
/// The original seeds' spreads (cells claimed) on a large city, × the original's.
pub const SPREAD: i32 = 3;

/// The river band of an `h`-row city: the original's rows 15..20 and start 16 + (0..3) scaled by `h / 32`.
pub fn band(h: i32) -> RiverBand {
    let span = (4 * h / 32).max(4);
    RiverBand { start_row: 16 * h / 32, start_mask: (span as u32).next_power_of_two() as i32 - 1, lo: 15 * h / 32, hi: 20 * h / 32 }
}

/// The draw window of tram avenue column / row `i` (0..[`AVENUES`]) on a `w` × `h` large city: 4 columns /
/// 3 rows from `(2i + 1) · len / 12 − 1`, kept off the map border (columns 4..=w − 2, rows 3..=h − 4, as the
/// original's windows; the junction pass relies on it).
pub fn avenue_window(column: bool, i: usize, w: i32, h: i32) -> std::ops::RangeInclusive<i32> {
    let (len, span, lo, hi) = if column { (w, 4, 4, w - 2) } else { (h, 3, 3, h - 4) };
    let n = AVENUES as i32;
    let base = ((2 * i as i32 + 1) * len / (2 * n) - 1).clamp(lo, (hi - span + 1).max(lo));
    base..=base + span - 1
}

/// The layout stage of a large city (in place of the original's [`super::layout`]): kind draw, river, railway,
/// 6 + 6 avenues, border land values, downtown (centre and landmarks), secondary centres.
pub fn layout(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    let r = rng.next() % 20;
    (p.has_rail, p.has_river) = chosen_kind(match r {
        0 => (false, true),
        1 => (true, false),
        _ => (true, true),
    });
    river_with(p, rng, t, band(h));
    rail(p, rng, t);
    for i in 0..AVENUES {
        let win = avenue_window(true, i, w, h);
        p.tram_cols[i] = loop {
            let c = *win.start() + (rng.next() & 3);
            if !p.river[c as usize].diagonal && c != p.rail_col {
                break c;
            }
        };
        if let Some(c) = chosen_avenue(p, true, i) {
            p.tram_cols[i] = c;
        }
    }
    for i in 0..AVENUES {
        let win = avenue_window(false, i, w, h);
        p.tram_rows[i] = loop {
            let r = *win.start() + rng.next() % 3;
            if !p.has_rail || p.block(p.rail_col, r).kind != 0x26 {
                break r;
            }
        };
        if let Some(r) = chosen_avenue(p, false, i) {
            p.tram_rows[i] = r;
        }
    }
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        (c.1.large_cols, c.1.large_rows) = (p.tram_cols.clone(), p.tram_rows.clone());
        (c.1.has_rail, c.1.has_river, c.1.rail_col, c.1.station_row) = (p.has_rail, p.has_river, p.rail_col, p.station.map(|s| s.1));
    });
    for i in 0..AVENUES {
        let c = p.tram_cols[i];
        for y in 0..h {
            if matches!(p.block(c, y).kind, 0x22 | UNSET | 0x14) {
                p.set(t, rng, c, y, 0x23);
            }
        }
        let r = p.tram_rows[i];
        for x in 0..w {
            if matches!(p.block(x, r).kind, 0x23 | UNSET | 0x27) {
                p.set(t, rng, x, r, 0x22);
            }
        }
    }
    border(p, rng, t);
    centre(p, rng, t);
    landmarks(p, rng, t);
    secondary(p, rng, t);
}

/// The chosen large-city avenue column / row `i` (run 82 q), if the generator's rules allow it (else noted as
/// refused): inside [`avenue_window`], not a diagonal river column or the railway column (columns), not the station's
/// row (rows): the rules the draw loop re-draws on.
fn chosen_avenue(p: &CityPlan, column: bool, i: usize) -> Option<i32> {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let v = if column { c.0.large.cols[i] } else { c.0.large.rows[i] }?;
        let what = if column { "column" } else { "row" };
        let win = avenue_window(column, i, p.w, p.h);
        let why = if !win.contains(&v) {
            Some(format!("outside {win:?}"))
        } else if column && p.river[v as usize].diagonal {
            Some("a diagonal river column".into())
        } else if column && v == p.rail_col {
            Some("the railway column".into())
        } else if !column && p.has_rail && p.block(p.rail_col, v).kind == 0x26 {
            Some("the station's row".into())
        } else {
            None
        };
        match why {
            Some(w) => {
                c.1.refused.push(format!("tram avenue {what} {i} = {v}: {w}"));
                None
            }
            None => Some(v),
        }
    })
}

/// The avenue box of secondary-centre quadrant `q` (0 north-west, 1 north-east, 2 south-west, 3 south-east): the
/// blocks strictly between avenue columns 1 and 2 (west) / `n − 3` and `n − 2` (east) and rows likewise, as
/// `(columns, rows)`. The draw centres on its middle; a chosen centre (run 82 q) must lie inside it.
pub fn secondary_box(tram_cols: &[i32], tram_rows: &[i32], q: usize) -> (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) {
    let n = tram_cols.len();
    let (c, r) = (tram_cols, tram_rows);
    let cols = if q & 1 == 0 { c[1] + 1..=c[2] - 1 } else { c[n - 3] + 1..=c[n - 2] - 1 };
    let rows = if q & 2 == 0 { r[1] + 1..=r[2] - 1 } else { r[n - 3] + 1..=r[n - 2] - 1 };
    (cols, rows)
}

/// The chosen centre of secondary centre `k` in quadrant `q` (run 82 q) in place of the drawn `drawn`, if the rules
/// allow it (inside [`secondary_box`], off the border, a free block); the report gets the centre laid.
fn chosen_secondary(p: &CityPlan, k: usize, q: usize, drawn: Option<(i32, i32)>) -> Option<(i32, i32)> {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let mut got = drawn;
        c.1.secondary_quadrants.push(q);
        if let Some((x, y)) = c.0.large.secondary.get(k).copied().flatten() {
            c.1.secondary_chosen = true;
            let (bc, br) = secondary_box(&p.tram_cols, &p.tram_rows, q);
            let why = if !bc.contains(&x) || !br.contains(&y) {
                Some(format!("outside its avenue box {bc:?}, {br:?}"))
            } else if x <= 0 || y <= 0 || x >= p.w - 1 || y >= p.h - 1 {
                Some("on the map border".into())
            } else if p.block(x, y).kind != UNSET {
                Some(format!("block taken (type {:#x})", p.block(x, y).kind))
            } else {
                None
            };
            match why {
                Some(w) => c.1.refused.push(format!("secondary centre {k} {x},{y}: {w}")),
                None => got = Some((x, y)),
            }
        }
        if let Some(g) = got {
            c.1.secondary.push(g);
        }
        got
    })
}

/// A free block within `±2` of `(mx, my)` (at most 64 draws), else the nearest free one in square rings (no draws).
fn free_near(p: &CityPlan, rng: &mut GameRng, mx: i32, my: i32) -> Option<(i32, i32)> {
    let free = |x: i32, y: i32| x > 0 && y > 0 && x < p.w - 1 && y < p.h - 1 && p.block(x, y).kind == UNSET;
    for _ in 0..64 {
        let x = mx + rng.next() % 5 - 2;
        let y = my + rng.next() % 5 - 2;
        if free(x, y) {
            return Some((x, y));
        }
    }
    (1..p.w.max(p.h)).find_map(|r| {
        (-r..=r).flat_map(|d| [(mx + d, my - r), (mx + d, my + r), (mx - r, my + d), (mx + r, my + d)]).find(|&(x, y)| free(x, y))
    })
}

/// The three secondary business centres: in three of the four avenue boxes diagonal to downtown (west box between
/// avenues 1 and 2 / east box between 3 and 4, north between rows 1 and 2 / south between 3 and 4; `rand() & 3`
/// skips one), a type-0x31 centre block (land value `rand() % 11 + 0xB4`) near the box's middle, then
/// [`SECONDARY_LANDMARKS`] type-0x31 blocks 2..5 blocks from it (`rand() % 11 + 0xAA`), in the quadrants of the
/// original's landmarks (k & 3).
fn secondary(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let n = AVENUES;
    let (c, r) = (p.tram_cols.clone(), p.tram_rows.clone());
    let (west, east) = ((c[1] + c[2]) >> 1, (c[n - 3] + c[n - 2]) >> 1);
    let (north, south) = ((r[1] + r[2]) >> 1, (r[n - 3] + r[n - 2]) >> 1);
    let skip = rng.next() & 3;
    let mut k = 0;
    for q in 0..4 {
        if q == skip {
            continue;
        }
        let (mx, my) = match q {
            0 => (west, north),
            1 => (east, north),
            2 => (west, south),
            _ => (east, south),
        };
        let drawn = free_near(p, rng, mx, my);
        let got = chosen_secondary(p, k, q as usize, drawn);
        k += 1;
        let Some((x, y)) = got else { continue };
        let v = (rng.next() % 11 + 0xB4) as u8;
        place(p, t, rng, x, y, v, 0x31);
        let mut group = vec![(x, y)];
        for k in 0..SECONDARY_LANDMARKS {
            let spot = (0..64).find_map(|_| {
                let mut dx = (rng.next() & 3) + 2;
                let mut dy = (rng.next() & 3) + 2;
                match k & 3 {
                    0 => (dx, dy) = (-dx, -dy),
                    1 => dy = -dy,
                    2 => dx = -dx,
                    _ => {}
                }
                let (lx, ly) = (x + dx, y + dy);
                (lx > 0 && ly > 0 && lx < p.w - 1 && ly < p.h - 1 && p.block(lx, ly).kind == UNSET).then_some((lx, ly))
            });
            let Some((lx, ly)) = spot else { continue };
            let v = (rng.next() % 11 + 0xAA) as u8;
            place(p, t, rng, lx, ly, v, 0x31);
            group.push((lx, ly));
        }
        p.secondary.push(group);
    }
}

/// Step 9's extra growth seeds of a large city (after the original's 11): per secondary centre its centre block
/// (spread 2 × the downtown centre's original spread) and its landmarks (2 × the original landmark spread).
pub fn secondary_seeds(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer, centre_spread: i32, mid: i32) {
    for g in p.secondary.clone() {
        for (k, &(x, y)) in g.iter().enumerate() {
            let v = p.block(x, y).f68;
            let spread = if k == 0 { centre_spread * 2 } else { (mid >> 3) * 2 };
            growth_seed(p, rng, t, x, y, v, [spread, 10, 0x50, 0xF]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_scale() {
        // the original's band from the same formula
        assert_eq!(band(32), RiverBand::ORIGINAL);
        assert_eq!(band(64), RiverBand { start_row: 32, start_mask: 7, lo: 30, hi: 40 });
        let cols: Vec<_> = (0..AVENUES).map(|i| avenue_window(true, i, 80, 64)).collect();
        let rows: Vec<_> = (0..AVENUES).map(|i| avenue_window(false, i, 80, 64)).collect();
        assert_eq!(cols, [5..=8, 19..=22, 32..=35, 45..=48, 59..=62, 72..=75]);
        assert_eq!(rows, [4..=6, 15..=17, 25..=27, 36..=38, 47..=49, 57..=59]);
        // the railway's windows (the original's draw, relative to the middle) lie between avenues 1/2 and 3/4
        assert_eq!(super::super::rail_ranges(80), [24..=29, 50..=55]);
    }

    fn run(seed: u32, e: &super::super::LayoutEdit, w: i32, h: i32) -> (CityPlan, super::super::LayoutReport) {
        super::super::with_layout_edit(e, || {
            let mut rng = GameRng::new(seed);
            let mut p = super::super::create_blocks(w, h, &mut rng);
            super::super::economy_new(&mut p, &mut rng, &mut super::super::NoTiles);
            p
        })
    }

    /// Run 82 q: a large city's layout through `LayoutEdit::large`: choosing the reported avenues and secondary
    /// centres again builds the same plan (every draw still made); a chosen avenue / centre the rules allow is laid,
    /// one they refuse keeps the draw with the reason; four-avenue choices on a large city and large choices on the
    /// original's size are refused; the report's spec names the size, the 6 + 6 avenues and chosen centres.
    #[test]
    fn large_layout_edit() {
        use super::super::{LargeLayoutEdit, LayoutEdit};
        use crate::map_size::MapSize;
        let huge = |large: LargeLayoutEdit| LayoutEdit { size: MapSize::HUGE, large, ..LayoutEdit::default() };
        for seed in [1u32, 2, 5, 9] {
            let (plain, rep) = run(seed, &LayoutEdit::default(), 80, 64);
            assert!(rep.refused.is_empty());
            assert_eq!((rep.large_cols.len(), rep.large_rows.len(), rep.secondary.len(), rep.secondary_quadrants.len()), (6, 6, 3, 3), "seed {seed}");
            assert_eq!(rep.size, MapSize::HUGE);
            assert!(rep.spec().starts_with("size=huge:cols="), "{}", rep.spec());
            // the report's own layout again: the same plan
            let own = LargeLayoutEdit {
                cols: rep.large_cols.clone().into_iter().map(Some).collect::<Vec<_>>().try_into().unwrap(),
                rows: rep.large_rows.clone().into_iter().map(Some).collect::<Vec<_>>().try_into().unwrap(),
                secondary: rep.secondary.clone().into_iter().map(Some).collect::<Vec<_>>().try_into().unwrap(),
            };
            let (p2, r2) = run(seed, &huge(own.clone()), 80, 64);
            assert!(r2.refused.is_empty(), "seed {seed}: {:?}", r2.refused);
            assert!(p2 == plain, "seed {seed}: the reported layout chosen gives another plan");
            assert!(r2.spec().contains(":secondary="));
            // every other value of each avenue window: laid unless refused (then the draw is kept)
            for column in [true, false] {
                for i in 0..AVENUES {
                    for v in avenue_window(column, i, 80, 64) {
                        let mut l = LargeLayoutEdit::default();
                        if column { l.cols[i] = Some(v) } else { l.rows[i] = Some(v) }
                        let (p, r) = run(seed, &huge(l), 80, 64);
                        let got = if column { r.large_cols[i] } else { r.large_rows[i] };
                        if r.refused.is_empty() {
                            assert_eq!(got, v, "seed {seed} {column} {i}");
                        } else {
                            assert_eq!(got, if column { rep.large_cols[i] } else { rep.large_rows[i] });
                            assert!(r.refused[0].starts_with(&format!("tram avenue {} {i} = {v}: ", if column { "column" } else { "row" })), "{:?}", r.refused);
                        }
                        assert!(p.blocks.iter().all(|b| b.kind != UNSET));
                    }
                }
            }
            // outside the window: refused, the draw kept
            let mut l = LargeLayoutEdit::default();
            l.cols[0] = Some(70);
            let (p, r) = run(seed, &huge(l), 80, 64);
            assert_eq!(r.refused, vec![format!("tram avenue column 0 = 70: outside {:?}", avenue_window(true, 0, 80, 64))]);
            assert!(p == plain);
            // a secondary centre moved inside its box
            let q = rep.secondary_quadrants[0];
            let (bc, br) = secondary_box(&rep.large_cols, &rep.large_rows, q);
            let spot = br.clone().flat_map(|y| bc.clone().map(move |x| (x, y))).find(|&(x, y)| plain.block(x, y).kind != 0x31 && (x, y) != rep.secondary[0] && {
                let (_, r) = run(seed, &huge(LargeLayoutEdit { secondary: [Some((x, y)), None, None], ..LargeLayoutEdit::default() }), 80, 64);
                r.refused.is_empty()
            });
            let spot = spot.expect("a free block in the box");
            let (p, r) = run(seed, &huge(LargeLayoutEdit { secondary: [Some(spot), None, None], ..LargeLayoutEdit::default() }), 80, 64);
            assert_eq!(r.secondary[0], spot);
            assert_eq!(p.block(spot.0, spot.1).kind, 0x31);
            // outside its box: refused
            let (_, r) = run(seed, &huge(LargeLayoutEdit { secondary: [Some((1, 1)), None, None], ..LargeLayoutEdit::default() }), 80, 64);
            assert!(r.refused[0].starts_with("secondary centre 0 1,1: outside its avenue box"), "{:?}", r.refused);
            assert_eq!(r.secondary[0], rep.secondary[0]);
        }
        // the other kind's choices are refused, without changing a draw
        let (p, r) = run(3, &LayoutEdit { tram_cols: [Some(6), None, None, None], ..LayoutEdit::default() }, 80, 64);
        assert!(r.refused[0].starts_with("four tram avenues chosen for a large city"));
        assert!(p == run(3, &LayoutEdit::default(), 80, 64).0);
        let mut l = LargeLayoutEdit::default();
        l.cols[0] = Some(6);
        let (p, r) = run(3, &LayoutEdit { large: l, ..LayoutEdit::default() }, 40, 32);
        assert!(r.refused[0].starts_with("large-city avenues"));
        assert!(p == run(3, &LayoutEdit::default(), 40, 32).0);
        // the original's spec is unchanged in form
        assert!(run(3, &LayoutEdit::default(), 40, 32).1.spec().starts_with("cols="));
    }
}
