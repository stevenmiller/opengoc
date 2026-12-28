// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use sim::{
    actions,
    tick::{
        accountant_orders,
        people::{self, Person},
    },
    world::Class,
};

pub(super) fn setup() -> Option<(formats::GameDir, Session, ObjId)> {
    let g = formats::test_game_dir()?;
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let gang = super::super::player_gang(&s);
    let i = s
        .world
        .objects
        .iter()
        .position(|o| {
            o.class == Class::T1A && o.owner.is_none() && o.child_list("vehicle").is_empty()
        })
        .unwrap();
    actions::attach(&mut s.world, ObjId(i as u32), gang, "any");
    let acc = actions::hire(&mut s.world, gang, ObjId(i as u32), actions::Hire::Pool).unwrap();
    Some((g, s, acc))
}

fn reload(g: &formats::GameDir, s: &mut Session) -> Session {
    let bytes = crate::save_out::file_bytes(s).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "block-test-{}-{}",
        std::process::id(),
        s.world.surveys.reports.len()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("report.01");
    std::fs::write(&path, bytes).unwrap();
    let result = Session::load(g, &path.to_string_lossy());
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    result.unwrap()
}

fn hq(w: &World) -> (i16, i16) {
    let p = &sim::week::gang_data(w, w.values.g_505 as usize).pos_2d0;
    survey::target(w, p.x.into(), p.y.into()).expect("known building next to HQ")
}

#[test]
fn survey_reserves_the_week_and_reports_interruptions() {
    let Some((_, mut s, acc)) = setup() else {
        return;
    };
    let tile = hq(&s.world);
    let w = &mut s.world;
    w.city_rules.evaluate_block = true;
    let target = w
        .obj(w.gangs[w.values.g_505 as usize].boss)
        .child_list("t1f_a")[0];
    let mut serial = 1;
    assert!(sim::order_issue::issue_audit(w, acc, target, 0, &mut serial).queued);
    assert!(!survey::issue(w, acc, tile, None, &mut serial));
    assert_eq!(
        sim::order_issue::accountant_queue(w, acc),
        [(36, Some(target))]
    );
    accountant_orders::clear_orders(w, acc);
    assert!(survey::issue(w, acc, tile, None, &mut serial));
    assert!(!sim::order_issue::issue_audit(w, acc, target, 0, &mut serial).queued);
    assert_eq!(
        sim::order_issue::accountant_queue(w, acc),
        [(survey::ORDER, None)]
    );
    accountant_orders::clear_orders(w, acc);
    assert!(survey::week_end(w)
        .unwrap()
        .unwrap_err()
        .contains("cancelled"));
    assert!(survey::issue(w, acc, tile, None, &mut serial));
    assert!(survey::week_end(w)
        .unwrap()
        .unwrap_err()
        .contains("could not reach"));
    w.surveys.dormant = true;
    survey::cancel_visits(w, acc);
    assert!(sim::order_issue::accountant_queue(w, acc).is_empty());
    assert!(!survey::issue(w, acc, tile, None, &mut serial));
}

#[test]
fn survey_known_shop_and_vacant_site() {
    use formats::save::city::TileBody;
    let Some((_, mut s, _)) = setup() else { return };
    let w = &mut s.world;
    let (bi, shop, lot) = sample_block(w);
    let visit = Visit {
        block: bi as u32,
        skills: Some([31, 42]),
    };
    let r = snapshot(w, visit).unwrap();
    let block = &w.game.city.blocks[bi];
    let TileBody::Kind3 { k3, .. } = &block.tiles[shop].body else {
        unreachable!()
    };
    let rec = &w.game.economy.businesses[k3.b_44 as usize];
    let pct = rec.i_58[0] * 100 / rec.i_58[3];
    assert_eq!(r.band, (block.b_68 >> 4) + 1);
    assert!(r.text.contains(&format!(
        "{} ({})\tOurs\t{pct}%\t{}%",
        bizcard::type_name(w, k3.b_44.into(), 3),
        site(shop),
        k3.b_4c
    )));
    assert!(r.text.contains("Type\tSite\tIncome"));
    let entries = bizcard::entries(w, 1, false);
    let mut nets = Vec::new();
    for row in r
        .text
        .lines()
        .filter(|s| s.contains(&format!("\t{}\t", site(lot))))
    {
        let name = row.split('\t').next().unwrap();
        let business_type = entries
            .iter()
            .flatten()
            .find(|b| b.group == 3 && b.name == name)
            .unwrap()
            .ty;
        let expected = survey::estimate(w, u8::try_from(business_type).unwrap(), block.b_68, visit.skills.unwrap()).unwrap();
        let net = expected.income.map(|v| v.wrapping_sub(expected.costs));
        assert!(row.ends_with(&format!(
            "\t{}\t{}\t{}",
            range(expected.income),
            money(expected.costs),
            range(net)
        )));
        nets.push(net[0]);
    }
    assert_eq!(nets.len(), 3);
    assert!(nets.windows(2).all(|n| n[0] >= n[1]));
    finish_survey(w, visit);
    w.game.city.blocks[bi].b_68 ^= 0x10;
    assert_eq!(w.surveys.reports, [r]);
    finish_survey(w, visit);
    assert_eq!(w.surveys.reports.len(), 1);
    assert!(w.surveys.reports[0].text.contains("(week "));
}

/// Synthetic conditions: take two ordinary anchors on the same block and close
/// one, so the real set-up picker has a legal site even on the first day.
pub(super) fn sample_block(w: &mut World) -> (usize, usize, usize) {
    use formats::save::city::TileBody;
    let me = w.values.g_505 as usize;
    let boss = w.gangs[me].boss;
    let (bi, a, b) = w
        .game
        .city
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(bi, block)| {
            let mut anchors = block.tiles.iter().enumerate().filter_map(|(k, t)| {
                let TileBody::Kind3 { k3, .. } = &t.body else {
                    return None;
                };
                (k != 12
                    && t.a == -1
                    && w.game.economy.businesses.get(k3.b_44 as usize)?.b_3c[4] == 1
                    && sim::week::tile_controller(w, bi, k).1.is_none())
                .then_some(k)
            });
            Some((bi, anchors.next()?, anchors.next()?))
        })
        .min_by_key(|&(bi, _, _)| {
            let (x, y) = block_xy(w, bi as u32);
            (x - w.game.city.blocks_w as i32 / 2).abs()
                + (y - w.game.city.blocks_h as i32 / 2).abs()
        })
        .unwrap();
    for k in [a, b] {
        sim::tile_controller::set_controller(w, bi, k, Some(boss));
    }
    if let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[bi].tiles[b].body {
        building.bits_28 |= 0x10;
    }
    (bi, a, b)
}

#[test]
fn survey_visit_and_save() {
    let Some((g, mut s, acc)) = setup() else {
        return;
    };
    let tile = hq(&s.world);
    let issue =
        |s: &mut Session| s.with_serial(|w, n| survey::issue(w, acc, tile, Some([20, 30]), n));
    let before = crate::save_out::file_bytes_copy(&s).unwrap();
    assert!(!issue(&mut s));
    assert_eq!(before, crate::save_out::file_bytes_copy(&s).unwrap());
    s.world.city_rules.evaluate_block = true;
    assert!(issue(&mut s));
    assert!(!issue(&mut s));
    accountant_orders::clear_orders(&mut s.world, acc);
    assert!(sim::order_issue::accountant_queue(&s.world, acc).is_empty());
    assert!(issue(&mut s));
    s.hit_the_streets();
    s.set_speed(1);
    let mut travel = false;
    let mut arrived = false;
    for _ in 0..sim::plans::WEEK {
        assert!(!s.tick());
        assert!(s.world.surveys.reports.is_empty());
        let p = Person::load(&s.world, acc).unwrap();
        let Some(o) = p.order.filter(|o| o.f_10 == survey::ORDER) else {
            continue;
        };
        if !travel && !p.goals.is_empty() {
            let travelling = reload(&g, &mut s);
            let id = accountant::accountant(&travelling).unwrap();
            let saved = Person::load(&travelling.world, id).unwrap();
            assert_eq!(saved.goals.len(), p.goals.len());
            assert_eq!(saved.order.unwrap().f_10, survey::ORDER);
            travel = true;
        }
        if people::order_flags(&o) >> 10 & 31 == 2 {
            assert_eq!((p.body.pos.x, p.body.pos.y), (o.pos_14.x, o.pos_14.y));
            arrived = true;
            break;
        }
    }
    assert!(travel && arrived);
    let mut back = reload(&g, &mut s);
    assert!(back.world.city_rules.evaluate_block);
    let a = accountant::accountant(&back).unwrap();
    assert_eq!(back.world.surveys.status, Some(survey::Status::Pending));
    back.set_speed(10);
    for _ in 0..20 {
        assert!(!back.tick());
        assert!(back.world.surveys.reports.is_empty());
        assert_eq!(
            Person::load(&back.world, a).unwrap().order.unwrap().f_10,
            survey::ORDER
        );
    }
    back.skip_to_week_end();
    assert!((0..200).any(|_| {
        assert!(back.world.surveys.reports.is_empty());
        back.tick()
    }));
    assert_eq!(back.world.surveys.reports.len(), 1, "{:?}", back.week_box);
    assert!(back.world.surveys.status.is_none());
    assert!(back
        .week_box
        .as_deref()
        .unwrap()
        .contains("Block report ready"));
    assert!(accountant::audit_target(&back.world, a).is_none());
    assert!(Person::load(&back.world, a).unwrap().order.is_none());
    back.close_week_box();
    let loaded = reload(&g, &mut back);
    assert_eq!(loaded.world.surveys, back.world.surveys);
    // A separate continuation of the same order is interrupted by arrest.
    people::hood_base_mut(&mut s.world.obj_mut(acc).data)
        .unwrap()
        .flags |= 0x80;
    s.end_week();
    assert!(s.world.surveys.reports.is_empty());
    assert!(s
        .week_box
        .unwrap()
        .contains("No report: accountant arrested."));
}
