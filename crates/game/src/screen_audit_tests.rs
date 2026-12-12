// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless screen input audits on installed data. No saves or windows are written/opened.
//! `UI_SCREEN_SAVE` selects a read-only fixture; default: citybefore.01.
use crate::{
    gfx::{Art, Frame},
    session::Session,
    street_balloons as balloons, street_orders as orders,
};
use sim::world::ObjId;

fn fixture() -> Option<(formats::GameDir, Art, Session)> {
    let g = formats::test_game_dir()?;
    let name = std::env::var("UI_SCREEN_SAVE").unwrap_or_else(|_| "citybefore.01".into());
    let mut s = crate::testdata::session(&g, &name)?;
    let art = Art::load(&g).unwrap();
    let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
    orders::leave_businesses(&mut s.world, gang);
    for _ in 0..600 {
        s.tick();
    }
    Some((g, art, s))
}

/// Find a real drawn person, not a world-space point which may be indoors or behind a roof.
fn drawn_person(
    st: &mut crate::street_ui::Street,
    s: &Session,
    art: &Art,
    own: bool,
    col: Option<&orders::Column>,
) -> (ObjId, (i32, i32)) {
    let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
    for id in (0..s.world.objects.len()).map(|i| ObjId(i as u32)) {
        if s.world.is_removed(id) || !orders::alive(&s.world, id) {
            continue;
        }
        let k = orders::kind(&s.world, id);
        let is_ours = orders::is_own_hood(&s.world, id, gang);
        if if own {
            !is_ours || !matches!(k, 0x1C | 0x1D | 0x1F)
        } else {
            is_ours || !(0x1A..=0x24).contains(&k)
        } {
            continue;
        }
        let Some(p) = s.world.obj(id).data.entity().map(|e| &e.pos) else {
            continue;
        };
        if p.x < 0
            || !s.tick.map.on_pavement(sim::behaviour::Pos {
                x: p.x,
                y: p.y,
                sx: p.f_4 as i8,
                sy: p.f_5 as i8,
            })
        {
            continue;
        }
        st.centre_on_tile(s, i32::from(p.x), i32::from(p.y));
        let mut frame = Frame::new(800, 600);
        st.render(&mut frame, art, s, 0, 0);
        if let Some(at) = (0..575)
            .flat_map(|y| (0..800).map(move |x| (x, y)))
            .find(|&(x, y)| {
                col.is_none_or(|c| c.hit(x, y).is_none()) && st.person_at(x, y) == Some(id)
            })
        {
            return (id, at);
        }
    }
    panic!(
        "no drawn {} hood/person in fixture",
        if own { "own" } else { "target" }
    );
}

fn press(
    o: &mut orders::Orders,
    s: &mut Session,
    st: &crate::street_ui::Street,
    art: &Art,
    p: (i32, i32),
    double: bool,
) -> balloons::Click {
    let result = balloons::map_click(o, s, st, art, p.0, p.1, false, double, 1000);
    balloons::button_up(o);
    result
}

/// The popup uses the live order/goal states, not stale values left by opening it. The equivalent original
/// 0x4A9DA0 matrix is exercised by the private read-only probe recorded in docs/status/ui-screens.md.
#[test]
fn drawn_popup_refreshes_all_three_order_buttons() {
    let Some((g, art, mut s)) = fixture() else {
        return;
    };
    let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
    let id = (0..s.world.objects.len())
        .map(|i| ObjId(i as u32))
        .find(|&id| {
            !s.world.is_removed(id)
                && orders::kind(&s.world, id) == 0x1C
                && orders::is_own_hood(&s.world, id, gang)
        })
        .expect("own squad leader");
    let original = sim::tick::people::Person::load(&s.world, id).unwrap();
    let st = crate::street_ui::Street::new(&g, &s, 800, 575).unwrap();
    let mut popups = crate::person_popup::Popups::default();
    assert!(popups.open(&art, &mut s, id, &[], (800, 600)));
    for own in [false, true] {
        for arrested in [false, true] {
            for kind in [None, Some(0), Some(4), Some(16), Some(26)] {
                for goal in [None, Some(1), Some(10)] {
                    let mut p = original.clone();
                    p.body.f_84 = (p.body.f_84 & !0x9F)
                        | u32::from(if own { gang } else { (gang + 1) % 4 })
                        | if arrested { 0x80 } else { 0 };
                    p.order = kind.map(|kind| {
                        let mut serial = 0;
                        let mut order = sim::tick::people::new_order(&mut serial);
                        order.f_10 = kind;
                        order
                    });
                    p.goals.clear();
                    if let Some(kind) = goal {
                        p.goals.push_back(sim::tick::goals::Goal::new(kind));
                    }
                    p.store(&mut s.world);
                    let expected = if own && !arrested && kind.is_some() {
                        [
                            if kind == Some(16) { 2 } else { 0 },
                            u8::from(kind == Some(4)),
                            if goal == Some(10) { 0 } else { 2 },
                        ]
                    } else {
                        [2, 2, 2]
                    };
                    let mut frame = Frame::new(800, 600);
                    popups.draw(&mut frame, &art, &s, &st);
                    assert_eq!(
                        popups.list[0].states, expected,
                        "own={own} arrested={arrested} order={kind:?} goal={goal:?}"
                    );
                }
            }
        }
    }
}

/// Select a drawn hood, then click every column button. Person verbs use a drawn target's double click;
/// Go to uses a drawn street cell; Flee and Cancel act directly. Compare objects, globals and tick runtime
/// with the same request through the API, including gunless Kill refusal and squad formation.
#[test]
fn every_street_column_verb_matches_the_order_api() {
    let Some((g, art, mut s)) = fixture() else {
        return;
    };
    let initial_world = s.world.clone();
    let initial_tick = s.tick.clone();
    for index in 0..6 {
        s.world = initial_world.clone();
        s.tick = initial_tick.clone();
        let mut st = crate::street_ui::Street::new(&g, &s, 800, 575).unwrap();
        let (hood, at) = drawn_person(&mut st, &s, &art, true, None);
        let mut o = orders::Orders::new(&art);
        assert_eq!(
            press(&mut o, &mut s, &st, &art, at, false),
            balloons::Click::Act(orders::Act::Select(hood, true))
        );
        let button = (o.col.x + 10, o.col.y + 9 + 22 * index);
        let zone = orders::ZONE_KILL + index;
        assert_eq!(o.col.hit(button.0, button.1), Some(zone));
        let mut expected_world = s.world.clone();
        let mut expected_tick = s.tick.clone();
        let mut expected_sel = o.sel.clone();
        if index == 5 {
            assert_eq!(
                press(&mut o, &mut s, &st, &art, button, false),
                balloons::Click::Act(orders::Act::Button(zone))
            );
            assert!(o.sel.is_empty() && !o.col.visible());
            assert_eq!(orders::f84(&s.world, hood) & 0x1F000, 0);
            continue;
        }
        let mode = [
            orders::Mode::Kill,
            orders::Mode::Assault,
            orders::Mode::Tail,
            orders::Mode::GoTo,
            orders::Mode::Flee,
        ][index as usize];
        let (actual, target, place) = if index == 4 {
            (press(&mut o, &mut s, &st, &art, button, false), None, None)
        } else {
            assert_eq!(
                press(&mut o, &mut s, &st, &art, button, false),
                balloons::Click::Act(orders::Act::Button(zone))
            );
            assert_eq!(o.col.mode, Some(mode));
            if mode.wants_person() {
                let (target, p) = drawn_person(&mut st, &s, &art, false, Some(&o.col));
                o.balloons.clear();
                (
                    press(&mut o, &mut s, &st, &art, p, true),
                    Some(target),
                    None,
                )
            } else {
                o.balloons.clear();
                let p=(0..575).step_by(5).flat_map(|y|(0..800).step_by(5).map(move|x|(x,y)))
                    .find(|&(x,y)| o.col.hit(x,y).is_none() && st.person_at(x,y).is_none()
                        && matches!(st.cell_at(x,y),crate::street_ui::Cell::Tile(tx,ty) if balloons::tile_kind(&s.world,tx,ty)==0))
                    .expect("drawn empty street cell");
                let (x, y) = st.view.map_at(p.0, p.1);
                let place = formats::save::objects::Pos {
                    x: (x / 0x60) as i16,
                    y: (y / 0x60) as i16,
                    f_4: (x % 0x60) as u8,
                    f_5: (y % 0x60) as u8,
                };
                (
                    press(&mut o, &mut s, &st, &art, p, false),
                    None,
                    Some(place),
                )
            }
        };
        let expected = orders::give(
            &mut expected_world,
            &mut expected_tick,
            &mut expected_sel,
            mode,
            target,
            place,
        );
        assert_eq!(
            actual,
            balloons::Click::Act(orders::Act::Order(expected)),
            "{mode:?}"
        );
        // Rendering refreshes interior-mutable lookup-cache epochs, which are not game state.
        assert!(
            format!("{:?}", s.world.objects) == format!("{:?}", expected_world.objects),
            "objects after {mode:?}"
        );
        assert!(
            format!("{:?}", s.world.game) == format!("{:?}", expected_world.game),
            "game globals after {mode:?}"
        );
        assert_eq!(
            s.world.rng, expected_world.rng,
            "random generator after {mode:?}"
        );
        assert_eq!(
            s.world.order_serial, expected_world.order_serial,
            "serial after {mode:?}"
        );
        assert_eq!(
            format!("{:?}", s.tick),
            format!("{:?}", expected_tick),
            "runtime after {mode:?}"
        );
        assert!(o.sel.is_empty() && !o.col.visible(), "{mode:?}");
    }
}
