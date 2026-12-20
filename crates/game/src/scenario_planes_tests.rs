// SPDX-License-Identifier: GPL-3.0-or-later
//! Every game starts in the organiser, and opening it is the same step every week.
//!
//! `App_start_game` 0x72BA90 opens the organiser window, whose opening 0x5FD8A0 runs `Plan_territory_edges` 0x5C3C80
//! and `News_build` 0x596640 before the player can do anything. Checked by running the original's own start-up code for
//! a scenario and for a generated city: one call of each before the first screen. An earlier comparison used a start
//! without any window, so the port kept the file's territory planes (chunk 3) and newspaper milestones (gang `+0x4EC`)
//! through the first opening. The first week's plan then showed old edges, and the newspaper repeated a milestone.

use crate::session::Session;

fn game_dir() -> Option<formats::GameDir> {
    let g = formats::GameDir::locate(&[]).ok()?;
    g.has_executable().then_some(g)
}

fn milestones(s: &Session) -> Vec<u32> {
    (0..s.world.gangs.len()).map(|i| sim::week::gang_data(&s.world, i).f_4ec).collect()
}

/// The first opening leaves what a second one would: nothing is kept from the file or the new city's empty planes.
fn check(mut s: Session, what: &str) -> (bool, bool) {
    let (planes, bits) = (s.world.game.block_maps.clone(), milestones(&s));
    s.open_organiser();
    let (first, first_bits) = (s.world.game.block_maps.clone(), milestones(&s));
    s.open_organiser();
    assert_eq!(s.world.game.block_maps, first, "{what}: the first opening already drew the territory edges");
    assert_eq!(milestones(&s), first_bits, "{what}: the first opening already counted the milestones");
    (first != planes, first_bits != bits)
}

#[test]
fn a_scenario_starts_with_the_organisers_own_planes_and_milestones() {
    let Some(g) = game_dir() else { return };
    let mut changed = (false, false);
    for n in [1, 8] {
        let file = g.path(&format!("Scenarios/Scene{n}.dat"));
        if !file.exists() {
            return;
        }
        let c = check(Session::new_game(&g, &file.to_string_lossy()).expect("the scenario starts"), &format!("scenario {n}"));
        changed = (changed.0 || c.0, changed.1 || c.1);
    }
    assert_eq!(changed, (true, true), "these files hold other planes and milestones than the organiser makes");
}

#[test]
fn a_generated_city_starts_with_territory_edges() {
    let Some(g) = game_dir() else { return };
    let setup = crate::setup::Setup { businesses: 10, ..Default::default() };
    let s = Session::new_city(&g, &setup, &crate::setup::Leader::default(), 1).expect("a city starts");
    assert!(s.world.game.block_maps.maps.iter().all(|m| m.iter().all(|&b| b == 0)), "Game_new_city leaves empty planes");
    assert!(check(s, "city").0, "the first opening fills them");
}
