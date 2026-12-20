// SPDX-License-Identifier: GPL-3.0-or-later
//! Seeded, headless player-action soak. Run the long form with
//! `cargo test --release -p game --bin game seeded_player_actions_20_weeks -- --ignored --nocapture`.
//! The cargo example `cargo run --release -p game --example monkey -- [seed] [weeks]` runs this same test.

#[cfg(test)]
mod tests {
    use crate::{
        building_win::BuildingWin,
        gfx::{Art, Frame},
        mainmenu::{Menu, Page as MenuPage},
        organiser::{Click, Organiser, Page},
        session::Session,
        street_orders::{self, Mode, Orders as StreetOrders},
    };
    use formats::GameDir;
    use sim::{
        actions, order_issue,
        world::{ObjId, Ref, World},
    };
    use std::{collections::HashSet, path::PathBuf};

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() as usize) % n.max(1)
        }
    }

    fn invariant(w: &World, seed: u64, week: usize) {
        let ids: HashSet<ObjId> = (0..w.objects.len()).map(|i| ObjId(i as u32)).collect();
        assert_eq!(
            ids.len(),
            w.objects.len(),
            "seed {seed} week {week}: object ids are not unique"
        );
        for (i, o) in w.objects.iter().enumerate() {
            assert_eq!(
                o.game_id,
                o.data.game_id(),
                "seed {seed} week {week}: object {i} cached id differs"
            );
            if let Some((owner, _)) = o.owner {
                assert!(
                    ids.contains(&owner),
                    "seed {seed} week {week}: object {i} has dangling owner {owner:?}"
                );
            }
            for c in &o.children {
                for id in &c.ids {
                    assert!(
                        ids.contains(id),
                        "seed {seed} week {week}: object {i} child list {} has dangling {id:?}",
                        c.field
                    );
                }
            }
            for l in &o.links {
                if let Ref::To(id) = l.target {
                    assert!(
                        ids.contains(&id),
                        "seed {seed} week {week}: object {i} link {} has dangling {id:?}",
                        l.field
                    );
                }
            }
        }
        for (i, g) in w.gangs.iter().enumerate() {
            assert!(
                ids.contains(&g.boss),
                "seed {seed} week {week}: gang {i} has dangling boss"
            );
        }
    }

    fn issue_order_kind(s: &mut Session, rng: &mut Rng, kind: u8) -> bool {
        let gang = s.world.gangs[s.player()].boss;
        let lts = s.world.obj(gang).child_list("t1f_a").to_vec();
        if lts.is_empty() {
            return false;
        }
        // Targets come from the same legality filter as the job-card picker, never arbitrary map/person ids.
        let mut targets = order_issue::candidates(&s.world, gang, kind, 64);
        if targets.is_empty() {
            return false;
        }
        for i in (1..targets.len()).rev() {
            targets.swap(i, rng.below(i + 1));
        }
        for target in targets.into_iter().take(12) {
            for (men, amount) in [(0, 0), (2, 500), (4, 2_000), (8, 5_000)] {
                let lt = lts[rng.below(lts.len())];
                let card = order_issue::card(kind, Some(target), 4, amount, men, 0);
                let given =
                    s.with_serial(|w, serial| order_issue::issue(w, gang, lt, &card, serial));
                if matches!(
                    given,
                    sim::plans::world::Given::Added { .. }
                        | sim::plans::world::Given::Duplicate { .. }
                ) {
                    return true;
                }
            }
        }
        false
    }

    fn issue_order_for_lt(s: &mut Session, rng: &mut Rng, lt: ObjId) -> bool {
        let gang = s.world.gangs[s.player()].boss;
        let mut kinds = order_issue::CARD_KINDS.to_vec();
        for i in (1..kinds.len()).rev() {
            kinds.swap(i, rng.below(i + 1));
        }
        for (kind, _) in kinds {
            let targets = order_issue::candidates(&s.world, gang, kind, 64);
            for target in targets.into_iter().take(8) {
                let card = order_issue::card(kind, Some(target), 4, 0, 0, 0);
                let given =
                    s.with_serial(|w, serial| order_issue::issue(w, gang, lt, &card, serial));
                if matches!(
                    given,
                    sim::plans::world::Given::Added { .. }
                        | sim::plans::world::Given::Duplicate { .. }
                ) {
                    return true;
                }
            }
        }
        false
    }

    fn issue_random_order(s: &mut Session, rng: &mut Rng) {
        let (kind, _) = order_issue::CARD_KINDS[rng.below(order_issue::CARD_KINDS.len())];
        let _ = issue_order_kind(s, rng, kind);
    }

    fn random_legal_action(s: &mut Session, rng: &mut Rng) {
        let gang = s.world.gangs[s.player()].boss;
        match rng.below(8) {
            0 => {
                let candidates = s.world.obj(gang).child_list("any").to_vec();
                if let Some(&c) = candidates.get(rng.below(candidates.len())) {
                    let _ = actions::hire(&mut s.world, gang, c, actions::Hire::Pool);
                }
            }
            1 => {
                let members = s.world.obj(gang).child_list("t1f_a").to_vec();
                if let Some(&id) = members.get(rng.below(members.len())) {
                    let _ = actions::sack(&mut s.world, gang, id);
                }
            }
            2 => {
                let members = s.world.obj(gang).child_list("t1f_a").to_vec();
                if let Some(&id) = members.get(rng.below(members.len())) {
                    let wage = actions::demand_now(&s.world, id);
                    let _ = actions::set_wage(&mut s.world, id, wage);
                }
            }
            3 => issue_random_order(s, rng),
            4 => {
                if s.world.gangs.len() > 1 {
                    let other =
                        (s.player() + 1 + rng.below(s.world.gangs.len() - 1)) % s.world.gangs.len();
                    actions::set_offer(&mut s.world, gang, other as u8, rng.below(5) as u8);
                }
            }
            5 => {
                let player = s.player() as u8;
                let mut owned = Vec::new();
                for (bi, b) in s.world.game.city.blocks.iter().enumerate() {
                    for (ti, _) in b.tiles.iter().enumerate() {
                        if sim::tile_sale::controlled_by_gang(&s.world, bi, ti, player) {
                            owned.push((bi, ti));
                        }
                    }
                }
                if let Some(&(bi, ti)) = owned.get(rng.below(owned.len())) {
                    let _ = sim::tile_sale::gang_sell_property(&mut s.world, gang, bi, ti);
                }
            }
            6 => issue_random_order(s, rng),
            _ => {
                // Exercise building-window business controls on a player-controlled building.
                let player = s.player() as u8;
                let mut tiles = Vec::new();
                for (bi, b) in s.world.game.city.blocks.iter().enumerate() {
                    for (ti, _) in b.tiles.iter().enumerate() {
                        if sim::tile_sale::controlled_by_gang(&s.world, bi, ti, player) {
                            tiles.push(sim::tick::building_attack::map_pos(&s.world, bi, ti));
                        }
                    }
                }
                if let Some(&(x, y)) = tiles.get(rng.below(tiles.len())) {
                    match rng.below(5) {
                        0 => {
                            sim::buildings::set_open(&mut s.world, x.into(), y.into(), true);
                        }
                        1 => {
                            sim::buildings::set_open(&mut s.world, x.into(), y.into(), false);
                        }
                        2 => {
                            sim::buildings::set_works(&mut s.world, x.into(), y.into(), true);
                        }
                        3 => {
                            sim::buildings::set_works(&mut s.world, x.into(), y.into(), false);
                        }
                        _ => {
                            sim::buildings::shut_down(&mut s.world, x.into(), y.into());
                        }
                    }
                }
                let cash = s.cash();
                assert!(
                    cash > -10_000_000,
                    "seed {} week {}: player cash underflowed plausible game bounds: {cash}",
                    rng.0,
                    s.shown_week()
                );
            }
        }
    }

    fn click_random_visible(
        org: &mut Organiser,
        frame: &mut Frame,
        art: &Art,
        s: &mut Session,
        rng: &mut Rng,
    ) {
        org.draw(frame, art, s);
        let mut points = org
            .button_list()
            .into_iter()
            .filter_map(|b| {
                let mut p = b.split_whitespace().next()?.split(',');
                Some((
                    p.next()?.parse::<i32>().ok()?,
                    p.next()?.parse::<i32>().ok()?,
                    b,
                ))
            })
            .filter(|(_, _, name)| {
                // Keep the monkey within ordinary gameplay. Do not quit, leave the city or start a new city.
                !name.contains("Quit")
                    && !name.contains("FrontEnd")
                    && !name.contains("NewCity")
                    && !name.contains("HitStreets")
                    && !name.contains("Restart")
            })
            .collect::<Vec<_>>();
        if points.is_empty() {
            return;
        }
        let (x, y, _) = points.swap_remove(rng.below(points.len()));
        let _ = org.click(s, x, y);
        let _ = org.release(s, x, y);
    }

    fn click_named(
        org: &mut Organiser,
        frame: &mut Frame,
        art: &Art,
        s: &mut Session,
        matches: impl Fn(&str) -> bool,
    ) -> Option<Click> {
        org.draw(frame, art, s);
        let buttons = org.button_list();
        let button = buttons.into_iter().find(|b| matches(b)).or_else(|| {
            eprintln!("button not found; visible: {:?}", org.button_list());
            None
        })?;
        let mut p = button.split_whitespace().next()?.split(',');
        let x = p.next()?.parse::<i32>().ok()?;
        let y = p.next()?.parse::<i32>().ok()?;
        let mut size = button.split_whitespace().nth(1)?.split('x');
        let w = size.next()?.parse::<i32>().ok()?;
        let h = size.next()?.parse::<i32>().ok()?;
        let (x, y) = (x + w / 2, y + h / 2);
        let pressed = org.click(s, x, y);
        let released = org.release(s, x, y);
        Some(if matches!(released, Click::None) {
            pressed
        } else {
            released
        })
    }

    fn multi_select_order(s: &mut Session, art: &Art, seed: u64, week: usize) -> bool {
        let selected = s
            .world
            .objects
            .iter()
            .enumerate()
            .filter_map(|(i, _)| {
                let id = ObjId(i as u32);
                (street_orders::is_own_hood(&s.world, id, s.player() as u8)
                    && matches!(
                        s.world.obj(id).class,
                        sim::world::object::Class::T1C
                            | sim::world::object::Class::Hood
                            | sim::world::object::Class::T1F
                    ))
                .then_some(id)
            })
            .take(2)
            .collect::<Vec<_>>();
        if selected.len() != 2 {
            return false;
        }
        let mut orders = StreetOrders::new(art);
        for id in selected {
            assert_eq!(orders.toggle(&mut s.world, id), Some(true));
        }
        assert_eq!(
            orders.sel.len(),
            2,
            "seed {seed} week {week}: multi-select kept both hoods"
        );
        let given = street_orders::give(
            &mut s.world,
            &mut s.tick,
            &mut orders.sel,
            Mode::Flee,
            None,
            None,
        );
        assert_eq!(given.order_type, Mode::Flee.order_type());
        assert!(
            orders.sel.is_empty(),
            "seed {seed} week {week}: order clears selection"
        );
        true
    }

    fn exercise_building_strip(
        g: &GameDir,
        s: &mut Session,
        art: &Art,
        frame: &mut Frame,
    ) -> (bool, bool) {
        let original =
            std::env::temp_dir().join(format!("opengoc-monkey-building-{}.01", std::process::id()));
        let bytes = crate::save_out::file_bytes(s).expect("serialize building-window baseline");
        std::fs::write(&original, bytes).expect("write building-window baseline");
        let mut tiles = Vec::new();
        for (bi, block) in s.world.game.city.blocks.iter().enumerate() {
            for (ti, _) in block.tiles.iter().enumerate() {
                if sim::tile_sale::controlled_by_gang(&s.world, bi, ti, s.player() as u8) {
                    let (x, y) = sim::tick::building_attack::map_pos(&s.world, bi, ti);
                    tiles.push((bi, ti, x, y));
                }
            }
        }
        let mut shut_down = false;
        let mut sold = false;
        // Sell first so the window's own Shutdown state does not disable the Sell button before it can be exercised.
        for &(_, _, x, y) in &tiles {
            let Some(mut win) = BuildingWin::open(s, x.into(), y.into()) else {
                continue;
            };
            win.layer = 1;
            win.draw(frame, art, s);
            let Some(geom) = win.geom else { continue };
            let (sx, sy) = (
                geom.x + crate::winframe::LEFT,
                geom.y + crate::winframe::TOP,
            );
            if win.zone(sx + 3 * 24 + 5, sy + 5) == Some(0x67)
                && win.click(s, sx + 3 * 24 + 5, sy + 5)
            {
                win.draw(frame, art, s);
                let yes = (sx + 10, sy + 24 + 0x78);
                let _ = win.click(s, yes.0, yes.1);
                win.release_at(s, yes.0, yes.1);
                sold = sim::buildings::flags_at(&s.world, x.into(), y.into())
                    .is_some_and(|f| f & sim::buildings::FOR_SALE != 0);
                if sold {
                    break;
                }
            }
        }
        // Test the two confirmation actions on the same originally-owned business independently: Sell marks it for
        // the week-end sale, which correctly disables Shut Down on that window.
        *s =
            Session::load(g, &original.to_string_lossy()).expect("reload building-window baseline");
        for (_, _, x, y) in tiles {
            let Some(mut win) = BuildingWin::open(s, x.into(), y.into()) else {
                continue;
            };
            win.layer = 1;
            win.draw(frame, art, s);
            let Some(geom) = win.geom else { continue };
            let (sx, sy) = (
                geom.x + crate::winframe::LEFT,
                geom.y + crate::winframe::TOP,
            );
            if win.zone(sx + 2 * 24 + 5, sy + 5) == Some(0x66)
                && win.click(s, sx + 2 * 24 + 5, sy + 5)
            {
                let before = sim::buildings::flags_at(&s.world, x.into(), y.into());
                win.draw(frame, art, s);
                let yes = (sx + 10, sy + 24 + 0x78);
                let _ = win.click(s, yes.0, yes.1);
                win.release_at(s, yes.0, yes.1);
                shut_down = before.is_some()
                    && sim::buildings::flags_at(&s.world, x.into(), y.into())
                        .is_some_and(|f| f & sim::buildings::SHUT_DOWN != 0);
                if shut_down {
                    break;
                }
            }
        }
        let _ = std::fs::remove_file(original);
        (shut_down, sold)
    }

    fn exercise_plan_edit(
        org: &mut Organiser,
        frame: &mut Frame,
        art: &Art,
        s: &mut Session,
        rng: &mut Rng,
    ) -> bool {
        let gang = s.world.gangs[s.player()].boss;
        let Some(&lt) = s.world.obj(gang).child_list("t1f_a").first() else {
            return false;
        };
        if !issue_order_for_lt(s, rng, lt) {
            return false;
        }
        if !org.monkey_edit_first_plan(s, lt) {
            return false;
        }
        // The report's Edit Order callback opens this existing order in the job card. Change its crew and confirm.
        let _ = click_named(org, frame, art, s, |b| b.contains("Ord(Men(1))"));
        if click_named(org, frame, art, s, |b| b.contains("Ord(Give)")).is_none() {
            return false;
        }
        if org.button_list().iter().any(|b| b.contains("BoxBtn(")) {
            let _ = click_named(org, frame, art, s, |b| b.contains("BoxBtn("));
        }
        true
    }

    fn exercise_quit_and_hof(
        g: &GameDir,
        org: &mut Organiser,
        frame: &mut Frame,
        art: &Art,
        s: &mut Session,
    ) -> bool {
        let mut menu = Menu::new(g);
        menu.open(MenuPage::HallOfFame);
        menu.render(frame, art);
        if !matches!(org.monkey_quit_dialog(s), Click::None) {
            return false;
        }
        org.monkey_confirm_quit(s)
    }

    fn restart_scenario(org: &mut Organiser, s: &mut Session) -> bool {
        let replaced = org.monkey_restart_scenario(s);
        if replaced {
            *org = Organiser::open();
        }
        replaced
    }

    fn roundtrip(g: &GameDir, s: &mut Session, seed: u64, week: usize, tmp: &PathBuf) {
        let bytes = crate::save_out::file_bytes(s)
            .unwrap_or_else(|e| panic!("seed {seed} week {week}: save: {e}"));
        std::fs::write(tmp, &bytes).expect("write soak save to temp");
        let mut loaded = Session::load(g, &tmp.to_string_lossy())
            .unwrap_or_else(|e| panic!("seed {seed} week {week}: reload: {e}"));
        invariant(&loaded.world, seed, week);
        let second = crate::save_out::file_bytes(&mut loaded)
            .unwrap_or_else(|e| panic!("seed {seed} week {week}: second save: {e}"));
        let parsed = formats::save::parse(&second)
            .unwrap_or_else(|e| panic!("seed {seed} week {week}: parse second save: {e}"));
        assert!(
            !parsed.raw.is_empty(),
            "seed {seed} week {week}: re-saved file has no chunks"
        );
        let stable = crate::playscript::reload(g, s)
            .unwrap_or_else(|e| panic!("seed {seed} week {week}: reload fixed-point check: {e}"));
        eprintln!("seed {seed} week {week}: reload check {stable}");
        *s = loaded;
    }

    fn run(g: &GameDir, mut s: Session, seed: u64, weeks: usize, label: &str) {
        let mut rng = Rng(seed.max(1));
        let art = Art::load(g).expect("load UI art");
        crate::org_art::init(g);
        let mut frame = Frame::new(800, 600);
        let mut org = Organiser::open();
        s.open_organiser();
        let mut scenario_restarted = false;
        if label.starts_with("scenario-") {
            scenario_restarted = restart_scenario(&mut org, &mut s);
            assert!(
                scenario_restarted,
                "seed {seed} {label}: restart confirmation did not replace the scenario world"
            );
            eprintln!("seed {seed} {label}: scenario restart succeeded before week 1");
            s.open_organiser();
        }
        let mut order_coverage = HashSet::new();
        let temp = std::env::temp_dir().join(format!("opengoc-monkey-{seed}-{label}.01"));
        let multi = multi_select_order(&mut s, &art, seed.into(), 0);
        assert!(
            multi,
            "seed {seed} {label}: expected two player hoods for multi-select order"
        );
        let (shut_down, sold) = exercise_building_strip(g, &mut s, &art, &mut frame);
        eprintln!("seed {seed} {label}: building window shutdown={shut_down} sell={sold}");
        let edited = exercise_plan_edit(&mut org, &mut frame, &art, &mut s, &mut rng);
        eprintln!("seed {seed} {label}: plan-card edit offered={edited}");
        let quit_hof = exercise_quit_and_hof(g, &mut org, &mut frame, &art, &mut s);
        assert!(
            quit_hof,
            "seed {seed} {label}: Hall of Fame / quit confirmation path missing"
        );
        org = Organiser::open();
        for week in 1..=weeks {
            s.open_organiser();
            // Bounce through normal organiser pages, and randomly press a legal visible control each frame. The
            // simulation action path below intentionally supplements UI coverage for actions which need map targets.
            for p in [
                Page::Lieutenants,
                Page::Recruit,
                Page::Accountant,
                Page::Lawyer,
                Page::Gangs,
                Page::Options,
            ] {
                org.page = p;
                click_random_visible(&mut org, &mut frame, &art, &mut s, &mut rng);
            }
            // Cycle two order classes each week (a complete pass in ten weeks); targets remain seeded and legal.
            let kinds = order_issue::CARD_KINDS;
            let start = ((week - 1) * 2) % kinds.len();
            for offset in 0..2 {
                let (kind, _) = kinds[(start + offset) % kinds.len()];
                if issue_order_kind(&mut s, &mut rng, kind) {
                    order_coverage.insert(kind);
                }
            }
            for _ in 0..4 {
                random_legal_action(&mut s, &mut rng);
            }
            for _ in 0..240 {
                s.tick();
            }
            s.skip_to_week_end();
            assert!(
                s.tick(),
                "seed {seed} week {week}: week-end tick did not end the week"
            );
            // A terminal week leaves the game at 0x729B22 instead of starting another turn.
            if s.game_over.is_some() {
                assert!(s.week_box.is_none() && !s.processing_due, "seed {seed} week {week}: terminal week re-armed");
            } else {
                assert!(s.week_box.is_some(), "seed {seed} week {week}: no week-end box");
                s.close_week_box();
                assert!(s.hit_the_streets(), "seed {seed} week {week}: week processing did not run");
            }
            invariant(&s.world, seed, week);
            let cash = s.cash();
            assert!(
                cash > -10_000_000,
                "seed {seed} week {week}: player cash underflowed plausible game bounds: {cash}"
            );
            if let Some(ending) = &s.game_over {
                eprintln!("monkey seed={seed} week={week}/{weeks} ending={}", ending.code);
                break;
            }
            if week % 5 == 0 {
                roundtrip(g, &mut s, seed, week, &temp);
                // A UI reload replaces every world-owned window and selection in the real app (`new_world_ui`).
                org = Organiser::open();
            }
            eprintln!(
                "monkey seed={seed} week={week}/{weeks} cash={cash} objects={}",
                s.world.objects.len()
            );
        }
        if label.starts_with("scenario-") && weeks > 0 {
            assert!(
                scenario_restarted,
                "seed {seed} {label}: scenario restart was not exercised"
            );
        }
        eprintln!("monkey seed={seed} {label}: accepted order kinds {order_coverage:?}");
        let _ = std::fs::remove_file(temp);
    }

    fn run_capped(
        g: GameDir,
        s: Session,
        seed: u64,
        weeks: usize,
        label: &'static str,
        deadline: std::time::Instant,
    ) {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(&g, s, seed, weeks, label)
            }));
            let _ = tx.send(outcome);
        });
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            panic!("seed {seed}: total player soak exceeded its 600 s seed cap");
        }
        match rx.recv_timeout(remaining) {
            Ok(Ok(())) => {}
            Ok(Err(payload)) => {
                let message = payload
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| payload.downcast_ref::<&str>().copied())
                    .unwrap_or("non-string panic");
                panic!("seed {seed}: player soak panicked: {message}");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                panic!("seed {seed} {label}: player soak exceeded its 600 s per-seed cap")
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                panic!("seed {seed}: player soak worker disconnected")
            }
        }
    }

    /// Long, deterministic player-action soak. Override `MONKEY_SEED` and `MONKEY_WEEKS`; absent save fixtures are
    /// reported as skipped while the generated-city run is always exercised.
    #[test]
    #[ignore = "20-week seeded player-action soak; run explicitly with --ignored --nocapture"]
    fn seeded_player_actions_20_weeks() {
        let seed = std::env::var("MONKEY_SEED")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1);
        let weeks = std::env::var("MONKEY_WEEKS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);
        let g = GameDir::locate(&[]).expect("set OPENGOC_GAME_DIR to the installed game folder");
        let mut sources = Vec::new();
        for (label, name) in [("save-25", "Week 25.011"), ("save-10", "Week 10.012")] {
            if crate::session::find_save(&g, name).is_some() {
                sources.push((
                    label,
                    Session::load(&g, name).unwrap_or_else(|e| panic!("{name}: {e}")),
                ));
            } else {
                eprintln!("skipped: install has no save {name}");
            }
        }
        for (label, name) in [("scenario-1", "Scene1.dat"), ("scenario-2", "Scene2.dat")] {
            if crate::session::find_save(&g, name).is_some() {
                sources.push((
                    label,
                    Session::new_game(&g, name).unwrap_or_else(|e| panic!("{name}: {e}")),
                ));
            } else {
                eprintln!("skipped: install has no scenario {name}");
            }
        }
        let city = Session::new_city(
            &g,
            &crate::setup::Setup::default(),
            &crate::setup::Leader::default(),
            seed,
        )
        .unwrap_or_else(|e| panic!("seed {seed}: generated city: {e}"));
        sources.push(("generated", city));
        let save_seed = seed.wrapping_add(1);
        let mut city_save = Session::new_city(
            &g,
            &crate::setup::Setup::default(),
            &crate::setup::Leader::default(),
            save_seed,
        )
        .unwrap_or_else(|e| panic!("seed {save_seed}: generated save city: {e}"));
        let save_path = std::env::temp_dir().join(format!("opengoc-monkey-input-{seed}.01"));
        let bytes =
            crate::save_out::file_bytes(&mut city_save).expect("serialize generated save fixture");
        std::fs::write(&save_path, bytes).expect("write generated save fixture to temp");
        let loaded =
            Session::load(&g, &save_path.to_string_lossy()).expect("reload generated save fixture");
        let _ = std::fs::remove_file(save_path);
        sources.push(("generated-save", loaded));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(600);
        for (i, (label, s)) in sources.into_iter().enumerate() {
            let run_seed = u64::from(seed.wrapping_add(i as u32 * 0x9E37_79B9));
            eprintln!("monkey start {label}, seed={run_seed}");
            run_capped(g.clone(), s, run_seed, weeks, label, deadline);
        }
    }
}
