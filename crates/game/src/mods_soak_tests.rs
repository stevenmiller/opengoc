// SPDX-License-Identifier: GPL-3.0-or-later
//! Long-run mods-layer soak. Ignored because it needs an install and private copied save:
//! `GX_MOD_SOAK_SAVE=<copy> OPENGOC_GAME_DIR=<install> cargo test --release -p game --features mods \
//!   mods_soak_tests::all_mods_draw_for_twenty_weeks_without_panics_or_leak_growth -- --ignored --nocapture --test-threads=1`

use crate::gfx::{Art, Frame};
use crate::session::Session;
use crate::{mods_glue, street_ui, toolbar, ALLOC};
use mods::{ModEntry, Profile};
use std::time::{Duration, Instant};

const WEEKS: usize = 20;
const TICK_BATCH: u32 = 100;
const DRAW_LEAK_CYCLES: usize = 200;
const MOD_DRAW_BUDGET: Duration = Duration::from_millis(2);
const MAX_OBJECTS: usize = 30_000;
const MAX_LIVE_ALLOCATIONS: isize = 500_000;
const MAX_LIVE_BYTES: isize = 256 * 1024 * 1024;

struct Rig {
    size: (i32, i32),
    origin: (i32, i32),
    frame: Frame,
    street: street_ui::Street,
}

#[derive(Clone, Copy, Debug)]
struct WeekSample {
    objects: usize,
    object_capacity: usize,
    live_allocations: isize,
    live_bytes: isize,
}

fn rigs(g: &formats::GameDir, art: &Art, s: &Session) -> Vec<Rig> {
    [(800, 600), (1920, 1080)]
        .into_iter()
        .map(|(w, h)| {
            let (x, y, cw, ch) = toolbar::Layout::new(art, toolbar::Kind::Street, w, h).client();
            let mut street = street_ui::Street::new(g, s, cw, ch).expect("test rig setup failed");
            street.at = (x, y);
            street.set_zoom(4, &art.rgb, (cw, ch), s);
            Rig { size: (w, h), origin: (x, y), frame: Frame::new(w, h), street }
        })
        .collect()
}

fn draw_one(rig: &mut Rig, art: &Art, s: &mut Session, timed: Option<&mut dyn FnMut(&str, Duration)>) {
    rig.street.render(&mut rig.frame, art, s, rig.origin.0, rig.origin.1);
    rig.street.take_counters(&mut s.world);
    let mouse = (rig.size.0 / 2, rig.size.1 / 2);
    if let Some(report) = timed {
        mods_glue::draw_over_street_timed(&mut rig.frame, art, s, &rig.street, &[], mouse, report);
    } else {
        mods_glue::draw_over_street(&mut rig.frame, art, s, &rig.street, &[], mouse);
    }
}

fn allocation_sample() -> crate::slab_alloc::AllocationStats {
    ALLOC.allocation_stats()
}

fn percentile(sorted: &[u128], pct: usize) -> Duration {
    Duration::from_nanos(sorted[((sorted.len() - 1) * pct / 100).min(sorted.len() - 1)] as u64)
}

#[test]
#[ignore = "20-week headless mod soak; needs OPENGOC_GAME_DIR and GX_MOD_SOAK_SAVE private fixture"]
fn all_mods_draw_for_twenty_weeks_without_panics_or_leak_growth() {
    crate::edition::set_running(crate::edition::Edition::Legacy);
    let game_dir = std::env::var("OPENGOC_GAME_DIR").expect("set OPENGOC_GAME_DIR to the read-only game install");
    let g = formats::GameDir::locate(&["--game-dir".into(), game_dir.into()]).expect("game install");
    let save = std::env::var("GX_MOD_SOAK_SAVE").expect("set GX_MOD_SOAK_SAVE to a private copied save");
    let art = Art::load(&g).expect("load art");
    let mut s = Session::load(&g, &save).unwrap_or_else(|e| panic!("load private save {save}: {e}"));

    let registry = mods::default_registry();
    let expected_ids: Vec<String> = registry.iter().map(|e| e.info.id.to_string()).collect();
    let mut profile = Profile::vanilla().renamed("soak-all");
    for entry in registry.iter() {
        profile.entries.push(ModEntry { id: entry.info.id.to_string(), enabled: true, settings: Default::default() });
    }
    let profile_dir = std::env::temp_dir().join(format!("opengoc-mod-soak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&profile_dir);
    std::fs::create_dir_all(&profile_dir).unwrap();
    mods_glue::install_test_profile(profile, profile_dir.clone());
    assert_eq!(mods_glue::test_manager_state().0, expected_ids, "all registry mods are active at the start");

    s.close_week_box();
    s.hit_the_streets();
    let mut rigs = rigs(&g, &art, &s);
    let mut metric_ids = expected_ids.clone();
    metric_ids.sort();
    let mut timings: Vec<(String, Vec<u128>, Vec<u128>)> = metric_ids
        .into_iter()
        .map(|id| (id, Vec::with_capacity(1200), Vec::with_capacity(1200)))
        .collect();
    let mut frame_costs = [Vec::with_capacity(1200), Vec::with_capacity(1200)];

    // Warm both view sizes through their steady-state drawing/caches before measuring live allocations.
    for i in 0..12 {
        for rig in &mut rigs {
            if i % 3 == 0 {
                rig.street.scroll(96, 48, &s);
            }
            draw_one(rig, &art, &mut s, None);
        }
    }
    let warm = allocation_sample();

    // A fixed-world render-only pass isolates persistent allocations in Street + all mod callbacks from normal
    // simulation growth. Each cycle draws both resolutions and then lets all temporary snapshots go out of scope.
    for i in 0..DRAW_LEAK_CYCLES {
        for rig in &mut rigs {
            if i % 4 == 0 {
                rig.street.scroll(32, 16, &s);
            }
            draw_one(rig, &art, &mut s, None);
        }
        let now = allocation_sample();
        assert!(now.live_blocks <= warm.live_blocks + 128,
            "live allocation count grew during fixed-world renders: warm {:?}, now {:?}", warm, now);
        assert!(now.live_bytes <= warm.live_bytes + 2 * 1024 * 1024,
            "live allocation bytes grew during fixed-world renders: warm {:?}, now {:?}", warm, now);
    }
    let warmed = allocation_sample();
    println!(
        "fixed-world render-only allocation check: blocks {} -> {}, bytes {} -> {}, alloc calls {}, frees {}",
        warm.live_blocks,
        warmed.live_blocks,
        warm.live_bytes,
        warmed.live_bytes,
        warmed.total_allocations - warm.total_allocations,
        warmed.total_deallocations - warm.total_deallocations
    );

    let speed = s.tick.clock.speed.max(1);
    let mut total_ticks = 0u64;
    let mut batch_ticks = 0u32;
    let mut frame_no = [0usize; 2];
    let mut weekly = Vec::with_capacity(WEEKS);
    let initial_objects = s.world.objects.len();
    for week in 1..=WEEKS {
        s.set_speed(speed);
        let mut this_week_ticks = 0u64;
        loop {
            let ended = s.tick();
            this_week_ticks += 1;
            total_ticks += 1;
            batch_ticks += 1;
            if ended {
                s.close_week_box();
                s.hit_the_streets();
                s.set_speed(speed);
            }
            if batch_ticks >= TICK_BATCH || ended {
                batch_ticks = 0;
                for (i, rig) in rigs.iter_mut().enumerate() {
                    let start = Instant::now();
                    let mut record = |id: &str, elapsed: Duration| {
                        if let Some((_, at_800, at_1920)) = timings.iter_mut().find(|(name, _, _)| name == id) {
                            if i == 0 { at_800.push(elapsed.as_nanos()); } else { at_1920.push(elapsed.as_nanos()); }
                        } else {
                            panic!("unexpected mod draw callback {id}");
                        }
                    };
                    draw_one(rig, &art, &mut s, Some(&mut record));
                    frame_costs[i].push(start.elapsed().as_nanos());
                    frame_no[i] += 1;
                }
            }
            if ended { break; }
            assert!(this_week_ticks <= 100_000, "week {week} did not end within 100,000 ticks");
        }
        let (active, notice) = mods_glue::test_manager_state();
        assert_eq!(active, expected_ids, "week {week}: no mod panicked or was retired");
        assert!(notice.is_none(), "week {week}: unexpected mod failure notice: {notice:?}");
        let alloc = allocation_sample();
        let sample = WeekSample {
            objects: s.world.objects.len(),
            object_capacity: s.world.objects.capacity(),
            live_allocations: alloc.live_blocks,
            live_bytes: alloc.live_bytes,
        };
        assert!(sample.objects <= MAX_OBJECTS && sample.object_capacity <= 65_536,
            "week {week}: object table exceeded the soak ceiling (start {initial_objects}, now {}/{})", sample.objects, sample.object_capacity);
        assert!(sample.live_allocations <= MAX_LIVE_ALLOCATIONS && sample.live_bytes <= MAX_LIVE_BYTES,
            "week {week}: live allocator state exceeded the soak ceiling: {sample:?}");
        println!(
            "mods-soak week {week:02}: game week {}, ticks {this_week_ticks}, objects {}/{}, live allocations {}, live bytes {}",
            s.world.week(), sample.objects, sample.object_capacity, sample.live_allocations, sample.live_bytes
        );
        weekly.push(sample);
        if week < WEEKS { s.hit_the_streets(); }
    }

    let first = weekly[0];
    let last = weekly[WEEKS - 1];
    println!("mods-soak bounded game state growth: objects {} -> {}, live allocations {} -> {}, live bytes {} -> {}",
        first.objects, last.objects, first.live_allocations, last.live_allocations, first.live_bytes, last.live_bytes);

    for i in 0..2 {
        println!("mods-soak frame {:?}: {} batches, total {:.3} ms avg", rigs[i].size, frame_no[i],
            frame_costs[i].iter().sum::<u128>() as f64 / frame_costs[i].len().max(1) as f64 / 1e6);
    }
    for (id, at_800, at_1920) in &mut timings {
        for (label, samples, size) in [("800x600", at_800, 0usize), ("1920x1080", at_1920, 1usize)] {
            assert!(!samples.is_empty(), "{id} was never drawn at {label}");
            samples.sort_unstable();
            let mean = samples.iter().sum::<u128>() as f64 / samples.len() as f64 / 1e6;
            let p95 = percentile(samples, 95);
            let max = Duration::from_nanos(*samples.last().unwrap() as u64);
            println!("mod-draw {id:10} {label}: n={} mean={mean:.4} ms p95={:.4} ms max={:.4} ms", samples.len(), p95.as_secs_f64()*1e3, max.as_secs_f64()*1e3);
            if size == 1 {
                assert!(p95 <= MOD_DRAW_BUDGET, "{id} p95 draw cost at 1920x1080 is {:.3} ms, over the 2 ms budget", p95.as_secs_f64()*1e3);
            }
        }
    }
    assert_eq!(frame_no[0], frame_no[1], "both view sizes were drawn at each tick batch");
    assert!(total_ticks > WEEKS as u64, "the soak must advance simulation ticks");
    println!("mods-soak complete: {WEEKS} weeks, {total_ticks} ticks, frames {:?}, fixed-world allocation checks {DRAW_LEAK_CYCLES}", frame_no);
    mods_glue::clear_test_profile();
    let _ = std::fs::remove_dir_all(profile_dir);
}
