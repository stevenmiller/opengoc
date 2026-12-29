// SPDX-License-Identifier: GPL-3.0-or-later
//! #73: code-backed personnel controls. These are port tests, not paired decision replays.

use super::*;

fn scene() -> Option<Session> {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: personnel checks need installed scenario data");
        return None;
    };
    let tables = formats::tables::Tables::load(&g).unwrap();
    Some(Session::new_game(&g, &tables.scenarios[1].file).unwrap())
}

/// Every lieutenant order in all four categories, not just the selected verb. Original 0x5AB220 builds these states from
/// visit target lists/grids; the personnel actions rebuild slots, not these verb states.
fn orders(o: &mut Organiser, s: &Session) -> Vec<Vec<u8>> {
    let states = o.targets_for(s).verb_states();
    reports::VERB_KINDS.iter().enumerate().map(|(cat, kinds)| {
        kinds.iter().enumerate().filter_map(|(i, &kind)| (states[cat][i] != 2).then_some(kind)).collect()
    }).collect()
}

#[test]
fn personnel_actions_and_complete_order_lists_at_every_badge_rank() {
    for rank in 0..=12 {
        let Some(mut s) = scene() else { return };
        let gang = player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        let hood = s.world.obj(lt).child_list("hoods_a")[0];
        // Synthetic workload selects each badge. Neither 0x5E7990's pool controls nor 0x5E6C20's squad
        // controls test that badge, so it must not restrict an otherwise eligible hood's promotion.
        let week = sim::plans::WEEK as u32;
        let work = (0..=week).find(|&v| {
            let r = ((((u64::from(v) << 6) / u64::from(week)) * 13) >> 6).min(12) as u8;
            (if v != 0 && r == 0 { 1 } else { r }) == rank
        }).unwrap();
        if let ObjData::T1F(p) = &mut s.world.obj_mut(lt).data { p.f_174 = work; }
        assert_eq!(lt_rank(&s.world, lt), rank);
        let mut o = Organiser::new();
        o.lt = Some(lt);
        let before = orders(&mut o, &s);
        let count = s.world.obj(gang).child_list("t1f_a").len();
        // A lieutenant is not a promotable squad/pool hood. No action is applied for that selection.
        assert!(actions::promote(&mut s.world, gang, lt).is_err());
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), count);
        assert_eq!(orders(&mut o, &s), before);
        let person = s.world.obj(hood).game_id;
        o.act_on(&mut s, Act::Promote, hood);
        let new_lt = *s.world.obj(gang).child_list("t1f_a").last().unwrap();
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), count + 1);
        assert_eq!(s.world.obj(new_lt).game_id, person);
        assert_eq!(orders(&mut o, &s), before, "after promotion, rank {rank}");
        let member = s.world.obj(lt).child_list("hoods_a")[0];
        o.act_on(&mut s, Act::Give(new_lt), member);
        assert_eq!(actions::squad_of(&s.world, gang, member), Some(Some(new_lt)));
        assert_eq!(orders(&mut o, &s), before, "after assignment, rank {rank}");
        o.act_on(&mut s, Act::Give(lt), member);
        assert_eq!(actions::squad_of(&s.world, gang, member), Some(Some(lt)));
        assert_eq!(orders(&mut o, &s), before, "after team move, rank {rank}");
        o.act_on(&mut s, Act::Demote, new_lt);
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), count);
        assert_eq!(orders(&mut o, &s), before, "after demotion, rank {rank}");
    }
}

#[test]
fn held_pool_candidates_have_no_promote_or_send_control() {
    let Some(g) = formats::test_game_dir() else { return };
    org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = crate::gfx::Art::load(&g).unwrap();
    let Some(mut s) = scene() else { return };
    let gang = player_gang(&s);
    let lt = s.world.obj(gang).child_list("t1f_a")[0];
    let hood = s.world.obj(lt).child_list("hoods_a")[0];
    let mut o = Organiser::new();
    o.lt = Some(lt);
    o.act_on(&mut s, Act::ToPool, hood);
    o.pool_on = true;
    o.sel = Some(hood);
    let before = orders(&mut o, &s);
    let count = s.world.obj(gang).child_list("t1f_a").len();
    let mut frame = Frame::new(800, 600);
    o.draw(&mut frame, &art, &s);
    assert!(o.buttons.iter().any(|b| b.4 == Btn::PromoteHood), "the unheld pool candidate must be selected");
    for flags in [0x80, 0x80080] {
        let h = sim::tick::people::hood_base_mut(&mut s.world.obj_mut(hood).data).unwrap();
        h.flags = (h.flags & !0x80080) | flags;
        o.draw(&mut frame, &art, &s);
        assert!(!o.buttons.iter().any(|b| b.4 == Btn::PromoteHood));
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Send(_))));
        assert_eq!(s.world.obj(gang).child_list("t1f_a").len(), count);
        assert_eq!(actions::squad_of(&s.world, gang, hood), Some(None));
        assert_eq!(orders(&mut o, &s), before);
    }
}

/// GU38: a full roster must not charge for a ninth, invisible lieutenant.
#[test]
fn squad_promotion_at_the_last_tab() {
    let Some(mut s) = scene() else { return };
    let gang = player_gang(&s);
    let leaders = reports::lt_slots(&s.world, gang);
    let lt = leaders[0];
    let hood = s.world.obj(lt).child_list("hoods_a")[0];
    let mut o = Organiser::new();
    o.lt = Some(lt);
    o.small = false;
    for candidate in s.world.obj(gang).child_list("any").to_vec() {
        if s.world.obj(candidate).class == Class::Hood {
            o.act_on(&mut s, Act::Hire(Hire::Pool), candidate);
        }
    }
    let pool = s.world.obj(gang).child_list("hoods_a").to_vec();
    let squad = leaders.iter().flat_map(|&l| s.world.obj(l).child_list("hoods_a").iter().copied());
    let others: Vec<_> = pool.into_iter().chain(squad).filter(|&p| p != hood).collect();
    for p in others.into_iter().take(8 - leaders.len()) {
        actions::promote(&mut s.world, gang, p).unwrap();
    }
    let full = reports::lt_slots(&s.world, gang);
    assert_eq!(full.len(), 8);
    let bill = sim::hoods::wage_bill(&s.world, gang);
    o.promotion_limit_fix = true;
    o.promote_hood_ask(&mut s, hood);
    assert!(!o.box_open());
    o.lt_tab_boxes.push((100, 100, 40, 20));
    o.lt_drag = Some((3, hood));
    o.lt_drop(&mut s, 110, 110);
    assert!(!o.box_open());
    assert_eq!(actions::squad_of(&s.world, gang, hood), Some(Some(lt)));
    assert_eq!(sim::hoods::wage_bill(&s.world, gang), bill);

    // Original controls: promoted but not in the eight visible slots until one is freed.
    o.promotion_limit_fix = false;
    o.lt_drag = Some((3, hood));
    o.lt_drop(&mut s, 110, 110);
    if o.box_open() {
        o.top_answer(&mut s, 2);
    }
    let all = s.world.obj(gang).child_list("t1f_a");
    assert_eq!(all.len(), 9);
    let ninth = all[8];
    assert_eq!(reports::lt_slots(&s.world, gang), full);
    actions::demote(&mut s.world, gang, full[7]).unwrap();
    assert_eq!(reports::lt_slots(&s.world, gang)[7], ninth);
    o.promotion_limit_fix = true;
    actions::demote(&mut s.world, gang, ninth).unwrap();
    assert!(!o.promotion_blocked(&s));
}

#[test]
fn a_team_filled_by_personnel_actions_rejects_the_next_drop() {
    let Some(mut s) = scene() else { return };
    let gang = player_gang(&s);
    let leaders = s.world.obj(gang).child_list("t1f_a").to_vec();
    let lt = leaders[0];
    let mut o = Organiser::new();
    o.lt = Some(lt);
    let before = orders(&mut o, &s);
    // Empty the chosen team through actual personnel actions, not a fabricated list/count.
    for hood in s.world.obj(lt).child_list("hoods_a").to_vec() {
        o.act_on(&mut s, Act::ToPool, hood);
        assert_eq!(orders(&mut o, &s), before);
    }
    for &other in &leaders[1..] {
        o.act_on(&mut s, Act::Demote, other);
        assert_eq!(orders(&mut o, &s), before);
    }
    for candidate in s.world.obj(gang).child_list("any").to_vec() {
        if s.world.obj(candidate).class == Class::Hood {
            o.act_on(&mut s, Act::Hire(Hire::Pool), candidate);
            assert_eq!(orders(&mut o, &s), before);
        }
    }
    let pool = s.world.obj(gang).child_list("hoods_a").to_vec();
    assert!(pool.len() >= 10, "the scenario must supply nine members and a rejected candidate");
    for (n, &hood) in pool.iter().take(9).enumerate() {
        assert!(!squad_full(&s.world, lt));
        assert_eq!(ltdrag::drop_op(1, ltdrag::DropAt::Left, 1, false, true), Some(ltdrag::DropOp::Give));
        o.act_on(&mut s, Act::Give(lt), hood);
        assert_eq!(squad_rows(&s.world, lt).len(), n + 1);
        assert_eq!(orders(&mut o, &s), before, "after member {}", n + 1);
    }
    assert!(squad_full(&s.world, lt));
    assert_eq!(ltdrag::drop_op(1, ltdrag::DropAt::Left, 1, true, true), None);
    assert_eq!(actions::squad_of(&s.world, gang, pool[9]), Some(None));
    assert_eq!(orders(&mut o, &s), before);
}

#[test]
fn queued_exploration_updates_the_lieutenant_clock_in_both_modes() {
    use sim::plans::world::{block_area, give_order, Given, OrderCard};
    let Some(dir) = crate::pack_table_tests::generated_pack("lt-clock") else { return };
    let pack = formats::GameDir::without_executable(dir.join("absent")).with_pack(&dir, true).with_independent(vec![]);
    for g in formats::test_game_dir().into_iter().chain([pack]) {
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 3).unwrap();
        let gang = player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
        let (x, y) = (i32::from(p.x) / 5, i32::from(p.y) / 5);
        let mut ranks = vec![];
        for dx in [0, 1, -1, 2, -2] {
            let mut card = OrderCard::new(12);
            card.area = Some(block_area(&[(x+dx, y)]));
            let answer = s.with_serial(|w,n| give_order(w, gang, lt, &card, n));
            if !matches!(answer, Given::Added { .. }) { break; }
            let ObjData::T1F(l) = &s.world.obj(lt).data else { unreachable!() };
            ranks.push((l.plans_a.len(), l.f_174, lt_rank(&s.world, lt)));
        }
        eprintln!("independent={} plans, time, clock {ranks:?}", g.is_independent());
        assert!(ranks.len() >= 2 && ranks.windows(2).all(|p| p[1].0 > p[0].0 && p[1].1 >= p[0].1 && p[1].2 >= p[0].2));
        assert!(ranks.last().unwrap().2 > ranks[0].2);
    }
    let _ = std::fs::remove_dir_all(dir);
}
