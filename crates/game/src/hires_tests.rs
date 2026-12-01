// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 70 i: the Fan edition's big screens (docs/fan_hires.md) do not change the simulation.
//!
//! The same save is played for N ticks with the street view open (drawn every tick and its marker counts written
//! back, as the window loop does) at 800 x 600 and at Fan sizes; the game's generator, the sim thread's C-runtime
//! generator and the saved world must be identical after every tick / at the end.

use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::{street_ui, toolbar};

fn game() -> Option<formats::GameDir> {
    let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
    g.has_executable().then_some(g)
}

/// Plays `ticks` ticks on Week 25.011 with the street view of a `w` x `h` screen; returns the per-tick (game
/// seed, CRT state) trace, the saved world's bytes and the street view's client size.
fn play(g: &formats::GameDir, art: &Art, w: i32, h: i32, ticks: u32) -> Option<(Vec<String>, Vec<u8>, (i32, i32))> {
    play_zoom(g, art, w, h, ticks, 4)
}

/// [`play`] with the Fan street zoom `k` quarters (run 79 e: 8 = 2x; run 81 a: 5 = 1.25x .. 12 = 3x); the client
/// size returned is the view's (the client / zoom, plus a few pixels). `ticks` 0: until the week ends.
fn play_zoom(g: &formats::GameDir, art: &Art, w: i32, h: i32, ticks: u32, k: i32) -> Option<(Vec<String>, Vec<u8>, (i32, i32))> {
    let mut s = crate::testdata::session(g, "Week 25.011")?;
    s.close_week_box();
    s.hit_the_streets();
    let (cx, cy, cw, ch) = toolbar::Layout::new(art, toolbar::Kind::Street, w, h).client();
    let mut st = street_ui::Street::new(g, &s, cw, ch).unwrap();
    st.at = (cx, cy);
    st.set_zoom(k, &art.rgb, (cw, ch), &s);
    let (cw, ch) = (st.view.w, st.view.h);
    let mut f = Frame::new(w, h);
    let mut trace = Vec::new();
    for t in 0..if ticks == 0 { u32::MAX } else { ticks } {
        if s.tick() {
            if ticks == 0 {
                trace.push(format!("{:?} {:?}", s.world.rng, s.world.crt));
                break;
            }
            s.close_week_box();
            s.hit_the_streets();
        }
        // the window loop's order: draw, then the drawing's marker counts back into the world
        st.render(&mut f, art, &s, cx, cy);
        st.take_counters(&mut s.world);
        // follow some scrolling so different parts of the city are drawn
        if t % 40 == 39 {
            st.scroll(96, 48, &s);
        }
        trace.push(format!("{:?} {:?}", s.world.rng, s.world.crt));
    }
    let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
    let bytes = formats::save::write::write_packed(&formats::save::write_chunks::chunks(&save)).unwrap();
    Some((trace, bytes, (cw, ch)))
}

/// 800 x 600 against 1920 x 1080 and 2560 x 1440 (Fan edition `--res WxH`) and (run 72 a) the UI scale's logical
/// frames 1280 x 720 (2560 x 1440 at Auto = 2x, 3840 x 2160 at 3x: the smallest one the UI scale makes) and
/// 1720 x 720 (3440 x 1440 at 2x): same draws, same saved world.
#[test]
fn big_screen_does_not_change_the_simulation() {
    use crate::edition::UiScale;
    let Some(g) = game() else { return };
    let Ok(art) = Art::load(&g) else { return };
    let n = 240;
    let Some((base, base_save, c)) = play(&g, &art, 800, 600, n) else { return };
    assert_eq!(c, (792, 551));
    let scaled = [UiScale::Auto.logical((2560, 1440)), UiScale::Auto.logical((3440, 1440))];
    assert_eq!(scaled, [((1280, 720), 2), ((1720, 720), 2)]);
    for (w, h) in [(1920, 1080), (2560, 1440), scaled[0].0, scaled[1].0] {
        let Some((trace, save, c)) = play(&g, &art, w, h, n) else { return };
        assert!(c.0 > 792 && c.1 > 551, "{w}x{h}: client {c:?}");
        for (t, (a, b)) in base.iter().zip(&trace).enumerate() {
            assert_eq!(a, b, "{w}x{h}: tick {t}");
        }
        assert!(base_save == save, "{w}x{h}: saved world differs after {n} ticks");
    }
    // run 79 e: the Fan street zoom 2x on the owner's 1904 x 1000 window (a 948 x ~475 view drawn twice as big)
    let Some((trace, save, c)) = play_zoom(&g, &art, 1904, 1000, n, 8) else { return };
    assert!(c.0 < 1000 && c.1 < 551, "zoom 2x: view {c:?}");
    for (t, (a, b)) in base.iter().zip(&trace).enumerate() {
        assert_eq!(a, b, "street zoom 2x: tick {t}");
    }
    assert!(base_save == save, "street zoom 2x: saved world differs after {n} ticks");
    // run 81 a: the mouse wheel's levels, the smallest and the largest, on a 2560 x 1440 window
    for q in [5, 12] {
        let Some((trace, save, c)) = play_zoom(&g, &art, 2560, 1440, n, q) else { return };
        assert_eq!(c, crate::street_ui::view_size(q, (2552, 1391)), "zoom {q}/4");
        for (t, (a, b)) in base.iter().zip(&trace).enumerate() {
            assert_eq!(a, b, "street zoom {q}/4: tick {t}");
        }
        assert!(base_save == save, "street zoom {q}/4: saved world differs after {n} ticks");
    }
}

/// Run 81 a: a whole week (Week 25.011 from Hit the streets to the week's end) played with the street view drawn
/// every tick at 800 x 600, and on a 1920 x 1080 window at the street zooms 1x, 1.25x and 3x: the same generators
/// every tick, the same saved world at the end (`cargo test --release -p game week_at_every_zoom -- --ignored`).
#[test]
#[ignore]
fn week_at_every_zoom_does_not_change_the_simulation() {
    let Some(g) = game() else { return };
    let Ok(art) = Art::load(&g) else { return };
    let Some((base, base_save, _)) = play_zoom(&g, &art, 800, 600, 0, 4) else { return };
    println!("week: {} ticks", base.len());
    for q in [4, 5, 12] {
        let Some((trace, save, _)) = play_zoom(&g, &art, 1920, 1080, 0, q) else { return };
        assert_eq!(trace.len(), base.len(), "zoom {q}/4: ticks");
        for (t, (a, b)) in base.iter().zip(&trace).enumerate() {
            assert_eq!(a, b, "zoom {q}/4: tick {t}");
        }
        assert!(base_save == save, "zoom {q}/4: saved world differs at the week's end");
    }
}

/// Run 79 e: the Fan street zoom's cost on the owner's 1904 x 1000 window, release build (`cargo test --release -p
/// game bench_street_zoom -- --ignored --nocapture`): the first frame (every sprite in view upscaled), then frames
/// of a playing, scrolling street at 1x and 2x, and the cost of upscaling every street sprite at once. Run 81 a:
/// every wheel level, and the upscaled sprites' memory after a zoom through all levels.
#[test]
#[ignore]
fn bench_street_zoom() {
    use std::time::{Duration, Instant};
    let Some(g) = game() else { return };
    let Ok(art) = Art::load(&g) else { return };
    let (w, h) = (1904, 1000);
    for k in crate::street_ui::ZOOM_STEPS {
        let Some(mut s) = crate::testdata::session(&g, "Week 25.011") else { return };
        s.close_week_box();
        s.hit_the_streets();
        let (cx, cy, cw, ch) = toolbar::Layout::new(&art, toolbar::Kind::Street, w, h).client();
        let mut st = street_ui::Street::new(&g, &s, cw, ch).unwrap();
        st.at = (cx, cy);
        st.set_zoom(k, &art.rgb, (cw, ch), &s);
        let mut f = Frame::new(w, h);
        let t = Instant::now();
        st.render(&mut f, &art, &s, cx, cy);
        let first = t.elapsed();
        let (mut sum, mut worst, n) = (Duration::ZERO, Duration::ZERO, 300);
        for i in 0..n {
            s.tick();
            if i % 3 == 0 {
                st.scroll(8, 4, &s);
            }
            let t = Instant::now();
            st.render(&mut f, &art, &s, cx, cy);
            let e = t.elapsed();
            sum += e;
            worst = worst.max(e);
            st.take_counters(&mut s.world);
        }
        let made = st.canvas.zoom.as_ref().map_or((0, 0, Duration::ZERO), |z| z.made);
        println!(
            "zoom {k}: view {}x{}, first frame {:.1} ms, then {:.2} ms per frame (worst {:.1} ms) over {n} frames; sprites upscaled {} ({:.1} MB, {:.0} ms)",
            st.view.w,
            st.view.h,
            first.as_secs_f64() * 1e3,
            sum.as_secs_f64() * 1e3 / n as f64,
            worst.as_secs_f64() * 1e3,
            made.0,
            made.1 as f64 / 1e6,
            made.2.as_secs_f64() * 1e3
        );
    }
    // every sprite at once (what an eager load would cost)
    let a = crate::street::StreetArt::load(&g).unwrap();
    let mut up = platform::pixel_filter::SpriteUpscaler::new(&art.rgb);
    let t = Instant::now();
    let mut bytes = 0usize;
    let mut n = 0usize;
    for p in &a.pieces {
        bytes += up.upscale(&p.pixels, 32, 32, 2).len();
        n += 1;
    }
    for sp in a.veh.sprites.iter().chain(a.people.sprites.iter()) {
        bytes += up.upscale(&sp.pixels, sp.w.max(0) as usize, sp.h.max(0) as usize, 2).len();
        n += 1;
    }
    println!("all {n} street sprites at 2x: {:.1} MB, {:.1} s on one thread", bytes as f64 / 1e6, t.elapsed().as_secs_f64());
    let t = Instant::now();
    let mut bytes = 0usize;
    for p in &a.pieces {
        bytes += up.upscale(&p.pixels, 32, 32, 3).len();
    }
    for sp in a.veh.sprites.iter().chain(a.people.sprites.iter()) {
        bytes += up.upscale(&sp.pixels, sp.w.max(0) as usize, sp.h.max(0) as usize, 3).len();
    }
    println!("all {n} street sprites at 3x: {:.1} MB, {:.1} s on one thread", bytes as f64 / 1e6, t.elapsed().as_secs_f64());
    // one street view zoomed through every level and scrolled around: what its caches hold
    let mut s = crate::testdata::session(&g, "Week 25.011").unwrap();
    s.close_week_box();
    s.hit_the_streets();
    let (cx, cy, cw, ch) = toolbar::Layout::new(&art, toolbar::Kind::Street, 2560, 1440).client();
    let mut st = street_ui::Street::new(&g, &s, cw, ch).unwrap();
    st.at = (cx, cy);
    let mut f = Frame::new(2560, 1440);
    for q in crate::street_ui::ZOOM_STEPS.into_iter().chain(crate::street_ui::ZOOM_STEPS.into_iter().rev()) {
        st.set_zoom(q, &art.rgb, (cw, ch), &s);
        for _ in 0..40 {
            st.scroll(48, 24, &s);
            st.render(&mut f, &art, &s, cx, cy);
        }
        if let Some(z) = &st.canvas.zoom {
            println!("2560x1440 after zoom {q}/4: {} sprites upscaled, {:.1} MB", z.made.0, z.made.1 as f64 / 1e6);
        }
    }
}

/// The ear of a big street view (`StreetView::ear`) is the 800 x 600 client at the same centre; a view of the
/// original's sizes is its own ear.
#[test]
fn ear_is_the_legacy_view_at_the_same_centre() {
    use crate::street::StreetView;
    for (w, h) in [(632, 431), (792, 551), (1016, 719)] {
        let v = StreetView { sx: 1000, sy: 300, w, h, flip: false };
        assert_eq!(v.ear(), v);
    }
    for flip in [false, true] {
        let v = StreetView { sx: 4000, sy: 900, w: 1912, h: 1031, flip };
        let e = v.ear();
        assert_eq!((e.w, e.h, e.flip), (792, 551, flip));
        let (a, b) = (v.centre(), e.centre());
        assert!((a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2, "flip {flip}: {a:?} {b:?}");
        // the same map point under the same screen point
        assert_eq!(v.map_at(560, 240), e.map_at(560 - (1912 - 792) / 2, 240 - (1031 - 551) / 2));
    }
}

/// The City Plan view on a client at least as big as the city shows all of it, centred; smaller clients keep the
/// original's border clamp (the Legacy sizes are all smaller than the 1280 x 1024 city).
#[test]
fn plan_centres_a_city_smaller_than_the_client() {
    let Some(g) = game() else { return };
    let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
    let mut v = crate::plan::View { x: 4, y: 45, w: 1912, h: 1031, sx: 52, sy: -275 };
    v.clamp(&s.world);
    assert_eq!((v.sx, v.sy), ((1280 - 1912) / 2, (1024 - 1031) / 2));
    let mut v = crate::plan::View { x: 4, y: 45, w: 792, h: 551, sx: -5000, sy: 5000 };
    v.clamp(&s.world);
    assert_eq!((v.sx, v.sy), (-13 * 32, 1024 + 9 * 32 - 551));
}
