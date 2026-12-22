// SPDX-License-Identifier: GPL-3.0-or-later
//! The hi-res UI scale at 2x, on the windows the owner asked about (task follow-up): the building window and the
//! plain tile's location popup are drawn on the UI layer, blitted at twice the size and clicked through the same
//! mapping the game loop uses ([`crate::uiscale`]).
//!
//! The frames are the real ones: a 1280x720 UI layer for the 2560x1440 view at `--ui-scale 2` ([`Scale::new`]) and
//! the same window drawn by [`BuildingWin::draw`] on it, blitted into a 1x frame and into a 2x frame. The window's
//! pixels in the 2x frame must be exactly the 1x pixels, each repeated in a 2x2 block; a click on the close box must
//! map from the frame pixel to the same control at both scales.

use crate::building_win::BuildingWin;
use crate::gfx::{Art, Frame};
use crate::uiscale;
use crate::Session;

fn game() -> Option<formats::GameDir> {
    let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
    g.has_executable().then_some(g)
}

fn session(g: &formats::GameDir) -> Option<Session> {
    crate::testdata::session(g, "Week 10.012")
}

/// The first tile of a building the player's gang controls (the window kind the owner's hi-res check looks at) and
/// the first plain tile (the location popup of an empty tile: the other window in the same suite).
fn tiles(world: &sim::world::World) -> Option<((i32, i32), (i32, i32))> {
    let w = world.game.city.blocks_w as i32 * 5;
    let h = world.game.city.blocks_h as i32 * 5;
    let (mut building, mut plain) = (None, None);
    for ty in 0..h {
        for tx in 0..w {
            let has = sim::buildings::building_at(world, tx as i16, ty as i16).is_some();
            if has && building.is_none() {
                building = Some((tx, ty));
            }
            if !has && plain.is_none() {
                plain = Some((tx, ty));
            }
        }
    }
    Some((building?, plain?))
}

/// Draw `b` on a UI layer of `lw` x `lh` and blit it into a frame at `k` times the size; the frame is the drawn
/// picture (the world beneath is black, so only the window is in it).
fn render(b: &mut BuildingWin, art: &Art, s: &Session, lw: i32, lh: i32, k: i32) -> Frame {
    let mut layer = Frame::ui(lw, lh);
    b.draw(&mut layer, art, s);
    let mut f = Frame::new(lw * k, lh * k);
    f.blit_scaled(&layer, k, false);
    f
}

/// The scale the owner's 2560x1440 frame uses at `--ui-scale 2`: a 1280x720 UI layer.
fn view_scale() -> uiscale::Scale {
    uiscale::Scale::new((2560, 1440), 2)
}

/// Count the pixels of a rectangle that are not the world's black.
fn lit(f: &Frame, (x, y, w, h): (i32, i32, i32, i32)) -> usize {
    let mut n = 0;
    for yy in y.max(0)..(y + h).min(f.h) {
        for xx in x.max(0)..(x + w).min(f.w) {
            if f.px[(yy * f.w + xx) as usize] != 0 {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn the_building_window_and_the_location_popup_draw_doubled_at_2x() {
    let Some(g) = game() else { return };
    let Some(mut art) = Art::load(&g).ok() else { return };
    let Some(s0) = session(&g) else { return };
    let Some((building, plain)) = tiles(&s0.world) else { return };
    let sc = view_scale();
    assert_eq!((sc.k, sc.logical), (2, (1280, 720)));
    for (name, (tx, ty)) in [("building window", building), ("location popup", plain)] {
        let mut s1 = session(&g).expect("the seed save loads twice");
        let mut b1 = BuildingWin::open(&mut s1, tx as i16, ty as i16).unwrap_or_else(|| panic!("{name} at {tx},{ty}"));
        let one = render(&mut b1, &art, &s1, sc.logical.0, sc.logical.1, 1);
        let at = b1.place();
        let (rw, rh) = (at.w + 2 * crate::winframe::LEFT, at.h + crate::winframe::TOP + crate::winframe::LEFT);
        // visible at 1x: the harness's own trap is a window that draws nothing (an empty tile used to give a small
        // popup, and a window at the wrong place draws off the layer)
        let n1 = lit(&one, (at.x, at.y, rw, rh));
        assert!(n1 > 20_000, "{name}: only {n1} px drawn in {}x{} at {},{} of {}x{}", rw, rh, at.x, at.y, one.w, one.h);
        // the 2x frame: the same window, at twice the place and twice the size
        let mut s2 = session(&g).expect("the seed save loads twice");
        let mut b2 = BuildingWin::open(&mut s2, tx as i16, ty as i16).unwrap();
        let two = render(&mut b2, &art, &s2, sc.logical.0, sc.logical.1, sc.k);
        assert_eq!((two.w, two.h), (one.w * 2, one.h * 2));
        assert_eq!(b2.place(), at, "{name}: the window keeps its place in the UI layer");
        let n2 = lit(&two, (at.x * 2, at.y * 2, rw * 2, rh * 2));
        assert_eq!(n2, n1 * 4, "{name}: every lit pixel becomes a 2x2 block");
        // every pixel of the window's rectangle: the 2x frame is the 1x frame doubled
        for yy in at.y.max(0)..(at.y + rh).min(one.h) {
            for xx in at.x.max(0)..(at.x + rw).min(one.w) {
                let c = one.px[(yy * one.w + xx) as usize];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let i = ((yy * 2 + dy) * two.w + (xx * 2 + dx)) as usize;
                        assert_eq!(two.px[i], c, "{name}: ({xx}, {yy}) block ({dx}, {dy})");
                    }
                }
            }
        }
        // and nothing of the window reaches outside its rectangle (the blit copies only what the UI drew)
        let outside = lit(&two, (0, 0, at.x * 2, two.h));
        assert_eq!(outside, 0, "{name}: pixels left of the window");
    }
}

#[test]
fn a_click_on_the_close_box_maps_to_the_same_control_at_2x() {
    let Some(g) = game() else { return };
    let Some(mut art) = Art::load(&g).ok() else { return };
    let Some(mut s) = session(&g) else { return };
    let Some((building, _)) = tiles(&s.world) else { return };
    let mut b = BuildingWin::open(&mut s, building.0 as i16, building.1 as i16).unwrap();
    let sc = view_scale();
    let mut layer = Frame::ui(sc.logical.0, sc.logical.1);
    b.draw(&mut layer, &art, &s);
    // the close box is zone 400 (`Window_update` 0x7368C0): find a point of it on the drawn window
    let at = b.place();
    let logical = (at.x..at.x + at.w.max(1))
        .flat_map(|x| (at.y..at.y + at.h.max(1)).map(move |y| (x, y)))
        .find(|&(x, y)| b.zone(x, y) == Some(400))
        .expect("the close box was drawn");
    // the game loop's rule: a frame pixel becomes a UI point by the scale's division, and a click on the control is
    // that control (the close box is zone 400, the original's `Window_update` 0x7368C0)
    let old = uiscale::runtime_scale();
    for k in [1, 2] {
        uiscale::set_scale(k);
        let physical = (logical.0 * k + (k - 1), logical.1 * k + (k - 1));
        assert_eq!(uiscale::to_logical(physical), logical, "the {k}x mapping lands on the drawn control");
        assert_eq!(b.zone(logical.0, logical.1), Some(400), "the drawn control is the close box at {k}x");
        if k == 2 {
            // reading the 2x frame pixel as a UI point without the mapping would miss the 1x control
            assert_ne!(b.zone(physical.0, physical.1), Some(400), "the unmapped point is not the control");
        }
    }
    uiscale::set_scale(old);
}

#[test]
fn the_ui_layer_is_reused_between_frames() {
    // the layer's allocation was most of the 2x frame cost (`--bench-frames`): the same size must reuse the buffer
    let mut dest = Frame::new(1280, 720);
    let mut ptr = 0usize;
    for i in 0..2 {
        uiscale::with_ui_layer(
            dest.w,
            dest.h,
            platform::sharptext::Map::SAME,
            &mut dest,
            |layer| {
                // empty at the start of every pass (the last frame's drawing is gone)
                let marked = layer.mask.as_ref().map_or(0, |m| m.iter().filter(|&&v| v).count());
                assert_eq!(marked, 0, "pass {i}");
                layer.fill(0, 0, 8, 8, 0xFF00FF);
                ptr = layer.px.as_ptr() as usize;
            },
            |f, layer| f.blit_scaled(layer, 1, false),
        );
    }
    // a third frame of the same size keeps the buffer; a different size gets a layer of its own
    uiscale::with_ui_layer(
        dest.w,
        dest.h,
        platform::sharptext::Map::SAME,
        &mut dest,
        |layer| assert_eq!(layer.px.as_ptr() as usize, ptr, "the layer's pixels are the same allocation"),
        |_, _| {},
    );
    let mut other = Frame::new(640, 480);
    uiscale::with_ui_layer(640, 480, platform::sharptext::Map::SAME, &mut other, |layer| assert_eq!((layer.w, layer.h), (640, 480)), |_, _| {});
}
