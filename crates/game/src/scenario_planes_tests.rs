// SPDX-License-Identifier: GPL-3.0-or-later
//! A scenario start keeps the file's territory edge planes (chunk 3).
//!
//! The original's `App_start_game` runs neither `Plan_territory_edges` 0x5C3C80 nor `Organiser_open` 0x5FD8A0 for a
//! fresh scenario (measured: 0 calls of both in an emulated Scene 1 start), so the planes a scenario ships are what its
//! first save holds; the port called `territory_edges` from the organiser's opening at the start, which rewrote them
//! from the port's own claim model (measured on Scene 1: 71 saved bytes differed, gangs 1..3's planes all zero in the
//! port against the file's edges).

use crate::session::Session;

fn game_dir() -> Option<formats::GameDir> {
    let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
    g.has_executable().then_some(g)
}

#[test]
fn a_scenario_start_keeps_the_files_planes() {
    let Some(g) = game_dir() else { return };
    let file = g.path("Scenarios/Scene1.dat");
    if !file.exists() {
        return;
    }
    let s = Session::new_game(&g, &file.to_string_lossy()).expect("Scene 1 starts");
    let parsed = formats::save::parse(&std::fs::read(&file).unwrap()).expect("Scene 1 parses");
    let from_file = parsed.game.block_maps.clone();
    assert_eq!(s.world.game.block_maps, from_file, "the start's planes are the file's");
    assert!(from_file.maps.iter().any(|m| m.iter().any(|&b| b != 0)), "Scene 1 ships non-empty planes");
    // the organiser's opening at the start must not rewrite them ...
    let mut s = s;
    s.open_organiser();
    assert_eq!(s.world.game.block_maps, from_file, "the first organiser open keeps the file's planes");
    // ... and a later one does (`file_planes` is consumed once)
    s.open_organiser();
    assert!(!s.file_planes);
}

/// A generated city starts with the all-zero planes `Game_new_city` 0x654C50 allocated (0x65500F..0x6550C3) and its
/// first organiser open keeps them, as a scenario start keeps the file's: the original's generated-city save holds
/// zeros (emulator `EmuNewGameSave` city mode, seeds 1 / 2 / 3 / 4 / 6), so `Plan_territory_edges` 0x5C3C80 has not
/// run yet when the start is saved.
#[test]
fn a_new_city_start_keeps_its_zeroed_planes() {
    let Some(g) = game_dir() else { return };
    let mut s = Session::new_city(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), 1).expect("a city starts");
    let blocks = s.world.game.city.blocks.len();
    for (g, plane) in s.world.game.block_maps.maps.iter().enumerate() {
        if plane.is_empty() {
            continue;
        }
        assert_eq!(plane.len(), blocks, "plane {g} covers every block");
        assert!(plane.iter().all(|&b| b == 0), "plane {g} is Game_new_city's zeroed allocation");
    }
    // the organiser's opening at the start must not rewrite them ...
    s.open_organiser();
    assert!(s.world.game.block_maps.maps.iter().all(|m| m.iter().all(|&b| b == 0)), "the first open keeps the start's planes");
    // ... and a later one does (`file_planes` is consumed once)
    s.open_organiser();
    assert!(!s.file_planes);
}

/// A scenario start keeps the file's newspaper milestone bits `+0x4EC` through the first organiser opening: the
/// emulated scenario start runs no `Organiser_open` (docs/newgame-compare.md 7c), so its first save holds the file's,
/// while the port's `News_build` ORs the week's milestones in (Scene 8: one gang gets 0x10) - right only for a running
/// game's organiser.
#[test]
fn a_scenario_start_keeps_the_files_milestone_bits() {
    let Some(g) = game_dir() else { return };
    let file = g.path("Scenarios/Scene8.dat");
    if !file.exists() {
        return;
    }
    let mut s = Session::new_game(&g, &file.to_string_lossy()).expect("Scene 8 starts");
    let parsed = formats::save::parse(&std::fs::read(&file).unwrap()).expect("Scene 8 parses");
    let file_bits = vec![
        parsed.objects.chunk6.gang.f_4ec,
        parsed.objects.chunk7.gang.f_4ec,
        parsed.objects.chunk8.as_ref().map_or(0, |c| c.gang.f_4ec),
        parsed.objects.chunk9.gang3.as_ref().map_or(0, |c| c.gang.f_4ec),
    ];
    let bits = |s: &Session| (0..s.world.gangs.len()).map(|i| sim::week::gang_data(&s.world, i).f_4ec).collect::<Vec<_>>();
    assert_eq!(bits(&s), file_bits, "the start keeps the file's milestone bits");
    s.open_organiser();
    assert_eq!(bits(&s), file_bits, "the first organiser opening keeps them");
    assert!(!s.file_milestones);
    // a later opening runs News_build's milestones as a running game's organiser does
    s.open_organiser();
    assert!(bits(&s).iter().any(|&b| b != 0), "a later opening applies the newspaper's milestone bits");
}
