// SPDX-License-Identifier: GPL-3.0-or-later
//! An organiser that only looks ([`Organiser::watching`], rival_view.rs): each way to change something, tried on an
//! ordinary organiser first (the control: it does change the game) and then on one that only looks.

use super::hotkeys::HotKey;
use super::*;

/// A new game before the streets button: the gangs' hoods are still in their squads. Always the same one: a new game
/// draws from the main thread's generator (crt.rs).
fn scene() -> Option<(crate::gfx::Art, Session)> {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skip: needs a game install");
        return None;
    };
    crate::crt::with_main(|r| *r = Default::default());
    org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    Some((crate::gfx::Art::load(&g).unwrap(), Session::new_game(&g, "Scene2.dat").unwrap()))
}

fn save(s: &Session) -> Vec<u8> {
    crate::save_out::file_bytes_copy(s).unwrap()
}

fn organiser(watch: bool) -> Organiser {
    Organiser { watch, ..Organiser::new() }
}

#[test]
fn a_dragged_hood_goes_nowhere() {
    let Some((_, s0)) = scene() else { return };
    let gang = player_gang(&s0);
    let lt = reports::lt_slots(&s0.world, gang)[0];
    let hood = s0.world.obj(lt).child_list("hoods_a")[0];
    let before = save(&s0);
    for watch in [false, true] {
        let mut s = scene().unwrap().1;
        assert!(save(&s) == before, "the same start");
        let mut o = organiser(watch);
        o.lt = Some(lt);
        o.small = false;
        o.lt_tab_boxes.push((100, 100, 40, 20));
        o.lt_drag = Some((3, hood));
        o.release(&mut s, 110, 110);
        assert_eq!(o.box_open() || save(&s) != before, !watch, "watch {watch}");
        assert!(o.lt_drag.is_none());
    }
}

/// The Lieutenant's Area rectangle on the City Plan window (2) and the Rooftop window (4) of the Lieutenants page.
#[test]
fn no_area_is_painted_on_the_maps() {
    let Some((art, mut s)) = scene() else { return };
    let mut f = Frame::new(800, 600);
    let before = save(&s);
    for right in [2, 4] {
        for watch in [true, false] {
            let mut o = organiser(watch);
            o.set_lt_right(right);
            o.map.overlay.set(crate::plan::Overlay::LieutenantArea);
            o.draw(&mut f, &art, &s);
            assert!(o.plan_area_on(&s.world));
            let map = |b: &Btn| matches!(b, Btn::Acc(accountant::AccBtn::MapClick) | Btn::LtMap(ltmap::MapBtn::Client));
            let &(x, y, w, h, _) = o.buttons.iter().rev().find(|b| map(&b.4)).expect("the map window");
            // around the player's own blocks: a drag over the whole window
            o.click(&mut s, x + 60, y + 60);
            for k in 1..=8 {
                o.draw(&mut f, &art, &s);
                o.held(x + 60 + (w - 120) * k / 8, y + 60 + (h - 120) * k / 8);
            }
            o.release(&mut s, x + w - 60, y + h - 60);
            assert_eq!(save(&s) != before, !watch, "window {right}, watch {watch}");
        }
        s = scene().unwrap().1;
    }
}

/// Every button of a building window of the gang's own business.
#[test]
fn a_building_window_only_shows() {
    let Some((art, s0)) = scene() else { return };
    let gang = s0.player();
    let before = save(&s0);
    let bw = s0.world.game.city.blocks_w as usize;
    let mut own = Vec::new();
    for (bi, b) in sim::plan_overlay::blocks(&s0.world, gang).iter().enumerate() {
        for (slot, _) in b.tiles.iter().enumerate().filter(|(_, t)| t.kind != 0 && t.ctrl_gang == gang as u8) {
            own.push(((bi % bw * 5 + 1 + slot % 3) as i32, (bi / bw * 5 + 1 + slot / 3) as i32));
        }
    }
    assert!(!own.is_empty(), "the gang runs a business");
    let mut f = Frame::new(800, 600);
    let mut changed = [false; 2];
    for watch in [false, true] {
        let mut s = scene().unwrap().1;
        let mut o = organiser(watch);
        for &(tx, ty) in own.iter().take(4) {
            for y in (0..600).step_by(9) {
                for x in (0..800).step_by(9) {
                    if o.wins.buildings.is_empty() {
                        o.building_open(&mut s, tx, ty);
                        let Some(b) = o.wins.buildings.first_mut() else { break };
                        b.draw(&mut f, &art, &s);
                    }
                    if !o.wins.buildings[0].contains(x, y) {
                        continue;
                    }
                    o.wins_press(&art, &mut s, x, y);
                    o.wins_release(&art, &mut s, x, y);
                    if let Some(b) = o.wins.buildings.first_mut() {
                        b.draw(&mut f, &art, &s);
                    }
                }
            }
            o.wins.buildings.clear();
        }
        changed[usize::from(watch)] = save(&s) != before;
    }
    assert_eq!(changed, [true, false]);
}

/// Ctrl+Q, Ctrl+L, Ctrl+S and the Fan edition's order keys.
#[test]
#[cfg(feature = "fan-edition")]
fn hot_keys_do_not_leave_save_load_or_order() {
    let Some((art, mut s)) = scene() else { return };
    let mut f = Frame::new(800, 600);
    let verbs: Vec<u32> = (0x30..=0x5A).filter(|&vk| matches!(HotKey::of_ed(vk, false, true), Some(HotKey::Verb(..)))).collect();
    assert!(!verbs.is_empty());
    let keys = [(0x51, true), (0x4C, true), (0x53, true)].into_iter().chain(verbs.into_iter().map(|vk| (vk, false)));
    for (vk, ctrl) in keys {
        for watch in [false, true] {
            let mut o = organiser(watch);
            o.fan = true;
            o.lt = reports::lt_slots(&s.world, player_gang(&s)).first().copied();
            o.draw(&mut f, &art, &s);
            assert!(o.hot_key(&mut s, vk, ctrl, false).is_some());
            let acted = o.flow.quit || o.page != Page::Lieutenants || o.ord.open;
            assert_eq!(acted, !watch, "key {vk:#x}, watch {watch}");
        }
    }
}
