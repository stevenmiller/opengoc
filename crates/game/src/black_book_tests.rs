// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::organiser::{Organiser, Page as Tab};
use crate::session::Session;

const SIZES: [(i32, i32); 7] = [(640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 768), (1365, 768), (1920, 1080)];

fn install() -> Option<(formats::GameDir, Art, Session)> {
    let g = formats::test_game_dir()?;
    crate::org_art::init(&g);
    crate::names::init(&g);
    crate::portrait::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let s = Session::new_game(&g, "Scene1.dat").unwrap();
    Some((g, art, s))
}

fn at(b: &Book, hit: Hit) -> (i32, i32) {
    let h = b.hits.iter().find(|h| h.4 == hit).unwrap_or_else(|| panic!("{hit:?} is not drawn"));
    (h.0 + h.2 / 2, h.1 + h.3 / 2)
}

/// `OPENGOC_BOOK_PNG` = a folder: the frames drawn here, for looking at.
fn keep(f: &Frame, name: &str) {
    if let Some(dir) = std::env::var_os("OPENGOC_BOOK_PNG") {
        let file = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(file, platform::png::encode(&f.px, f.w as usize, f.h as usize)).unwrap();
    }
}

/// The switches our text asks about.
const ASKED: [&str; 4] = ["GO5", "GTIP", "GW15", "GX18"];

/// Our own text with these switches on.
fn text(on: &[&str]) -> Vec<Page> {
    pages(None, &|id| on.contains(&id))
}

/// Section `key` of our own text.
fn ours(key: &str) -> Page {
    text(&[]).into_iter().find(|p| p.key == key).unwrap_or_else(|| panic!("no {key} in docs/player/black-book.md"))
}

#[test]
fn the_text_file_has_every_section() {
    let all = text(&[]);
    assert_eq!(all.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), [FRONTS, "raids", "jobs", "choosing", "leaders"]);
    for p in &all {
        assert!(!p.remark.is_empty() && p.tips.iter().filter(|t| !t.0.is_empty()).count() >= 3, "{}", p.key);
        assert!(p.tips.iter().all(|t| !t.1.is_empty()));
        // the letter and the table are what the other sections have in place of the gauges and the operations
        assert_eq!(p.tips.iter().any(|t| t.0.is_empty()), p.key != FRONTS, "{}", p.key);
        assert_eq!(!p.ask.is_empty() && p.rows.len() >= 4 && p.head.len() >= 3, p.key != FRONTS, "{}", p.key);
        assert!(p.rows.iter().all(|r| r.len() == p.head.len() && r.iter().all(|c| !c.is_empty())), "{}", p.key);
    }
    // no row of a table was dropped for its number of columns
    let written = DEFAULT.split_once("# Pages").unwrap().1.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(all.iter().map(|p| p.rows.len() + usize::from(!p.head.is_empty())).sum::<usize>(), written);
    assert_eq!(all[0].tips.iter().filter(|t| t.1.contains("{housing}")).count(), 1);
    let windows = DEFAULT.replace("\r\n", "\n").replace('\n', "\r\n");
    assert_eq!(parse(&switched(&windows, &|_| false)), all);
    assert!(parse("# Pages\n\n## fronts | T\n\ntext\n").is_empty(), "`# Pages` is a line of its own after the notes");
    assert!(parse("\n# Pages\n\n## a | \n\ntext\n\n## b | B\n\n> only a remark\n").is_empty());
}

#[test]
fn a_pack_replaces_and_adds_sections() {
    let root = std::env::temp_dir().join(format!("opengoc-black-book-{}", std::process::id()));
    std::fs::create_dir_all(root.join("Help")).unwrap();
    let g = formats::GameDir::without_executable(root.join("absent")).with_pack(&root, false);
    std::fs::write(root.join(PACK_FILE), "notes\n# Pages\n\n## fronts | Pack\n\n> R\n\n**A.** b\nc\n\nplain\n\n## own | Own\n\n### Q?\n\n| H | I |\n|---|---|\n| a | b |\n| short |\n").unwrap();
    let tips = vec![("A.".to_string(), "b c".to_string()), (String::new(), "plain".to_string())];
    let all = pages(Some(&g), &|_| false);
    assert_eq!(all[0], Page { key: FRONTS.into(), title: "Pack".into(), remark: "R".into(), tips, ..Page::default() });
    assert_eq!(all[1..5], text(&[])[1..], "the sections it leaves out stay ours");
    assert_eq!((all.len(), all[5].ask.as_str(), &all[5].rows), (6, "Q?", &vec![vec!["a".to_string(), "b".to_string()]]));
    // a pack's words follow the switches too
    std::fs::write(root.join(PACK_FILE), "\n# Pages\n\n## own | Own\n\n{GO5: **A.** on // **B.** off}\n").unwrap();
    for (on, tip) in [(true, ("A.", "on")), (false, ("B.", "off"))] {
        assert_eq!(pages(Some(&g), &|_| on)[5].tips, [(tip.0.to_string(), tip.1.to_string())]);
    }
    std::fs::write(root.join(PACK_FILE), "broken").unwrap();
    assert_eq!(pages(Some(&g), &|_| false), text(&[]));
    std::fs::remove_dir_all(&root).unwrap();
}

/// Advice that a switch changes is worded for the switches in use. What each one does: GO5
/// `sim::tick::order_chain::intimidate_witness`, GTIP the tests `sim::tick::order_business::no_tips_tests`, GW15 and
/// GX18 `crates/game/tests/repaired_shops.rs` and `bombed_lots.rs`.
#[test]
fn the_advice_follows_the_switches() {
    let on = |id: &str| id == "GO5";
    assert_eq!(switched("a {GO5: b // c} {GX18:d//e} {GX18: f}{housing} {x: y // z} {", &on), "a b e {housing} {x: y // z} {");

    let written = DEFAULT.replace("\r\n", "\n");
    let written = written.split_once("\n# Pages\n").unwrap().1;
    let mut asked: Vec<&str> = written.split('{').skip(1).filter(|s| !s.starts_with("housing}")).map(|s| s.split_once(':').unwrap().0).collect();
    asked.sort_unstable();
    asked.dedup();
    assert_eq!(asked, ASKED);
    assert!(asked.iter().all(|id| fix_registry::find(id).is_some()));
    let plain = text(&[]);
    for id in ASKED {
        let other = text(&[id]);
        assert_ne!(other, plain, "{id} changes nothing");
        // the same lines, in other words
        for (a, b) in other.iter().zip(&plain) {
            assert_eq!((a.tips.len(), a.rows.len(), &a.key), (b.tips.len(), b.rows.len(), &b.key));
        }
    }
    for on in [&[][..], &ASKED[..]] {
        let left = switched(written, &|id| on.contains(&id)).replace("{housing}", "");
        assert!(!left.contains(['{', '}']) && !left.contains("//"), "{left}");
    }

    // a game rule is asked of the game, a fix of the way it was started
    let rules = |no_tips| CityRules { no_tips, ..CityRules::STANDARD };
    assert!(is_on(&rules(true), "GTIP") && !is_on(&rules(false), "GTIP"));
    let all = CityRules { g1: true, ga16: true, civic_donations: true, rival_donations: true, rival_bribes: true, rival_cars: true, ..rules(true) };
    for f in fix_registry::FIXES.iter().filter(|f| f.kind == fix_registry::Kind::Rule && f.id != crate::fixes::GL9) {
        assert!(is_on(&all, f.id), "{} is a rule of the game", f.id);
    }
    assert_eq!(is_on(&all, "GO5"), crate::fixes::global().has("GO5"));
}

/// Skills are spelt as on the hood card of the loaded game, and the jobs have the names of its order buttons.
#[test]
fn skills_and_jobs_have_the_games_names() {
    let labels: Vec<String> = (0..11).map(|k| format!("<{k}>")).collect();
    assert_eq!(spell("Intimidation + Intelligence, not Businesslike or business. Stealth", &labels), "<8> + <0>, not Businesslike or business. <10>");
    assert_eq!(spell("No Fists.", &[]), "No Fists.");
    let known = |s: &str| s.split(" + ").all(|k| crate::order_skills::ratings().contains(&k));
    assert!(ours("raids").rows.iter().all(|r| known(&r[0])));
    assert!(ours("jobs").rows.iter().all(|r| known(&r[1])));

    let Some((g, ..)) = install() else { return };
    let card = super::labels();
    assert_eq!(card.len(), crate::order_skills::ratings().len());
    let book = Book::new(Some(&g), &|_| false);
    for (page, own) in book.pages.iter().zip(text(&[])).skip(1) {
        for (r, o) in page.rows.iter().zip(&own.rows) {
            for (c, o) in r.iter().zip(o) {
                assert_eq!(*c, spell(o, &card));
            }
        }
    }
    use crate::organiser::reports::{card_class, class_name};
    let jobs: Vec<String> = (0..=0x1F).map(|k| class_name(card_class(k)).to_lowercase()).collect();
    // the manager's row is about a shop, not an order
    for r in ours("jobs").rows.iter().filter(|r| r[2] != "The manager's").chain(&ours("choosing").rows) {
        assert!(jobs.contains(&r[0].to_lowercase()), "no order button is called {}", r[0]);
    }
}

/// What the sections on raids and jobs say, against the simulation: change the words when one of these changes.
#[test]
fn the_advice_is_what_the_simulation_does() {
    use sim::tick::order_steps3::{attack_test, raid_take_value, Occupant};
    // A raid: even the best man can leave a unit behind when last week's profit is odd.
    assert_eq!([0, 63].map(|b| raid_take_value(0, 1000, b)), [Some(500), Some(1000)]);
    assert_eq!(raid_take_value(0, 1001, 63), Some(1000));
    assert_eq!(raid_take_value(0, 0, 63), Some(0));
    assert!(sim::tick::squad_enter::violent(21), "police inside fight a raid");
    // the shop raided this week (flag 0x20) earns nothing
    use sim::business_week::{income_active, Controller};
    assert!(income_active(0, 0, Controller::Other) && !income_active(0, 0x20, Controller::Other) && !income_active(1, 0, Controller::Other));
    // Torch and Bomb: a match is enough; police count, for less against a bomb
    let guard = |class, f_70, stealth| [Occupant { class, f_70, gang: 1, stealth }];
    for bomb in [false, true] {
        assert!(attack_test(bomb, 0, 30, &guard(0x1D, 0, 30)) && !attack_test(bomb, 0, 30, &guard(0x1D, 0, 31)));
    }
    assert!(!attack_test(false, 0, 30, &guard(0x11, 40, 0)) && attack_test(true, 0, 30, &guard(0x11, 40, 0)));

    // Assault: only Fists decide against a shopkeeper. Just three helpers count, strongest first.
    use sim::tick::order_business::{assault_strength, assault_threshold, hit_shop_fear};
    let owner_stands = assault_threshold(0x0F, 0, 0);
    assert!(assault_strength(17, &[]) > owner_stands && assault_strength(16, &[]) <= owner_stands);
    let help: Vec<i32> = (0..=3).map(|n| assault_strength(0, &[40; 3][..n])).collect();
    assert!(help[1] - help[0] > help[2] - help[1] && help[2] - help[1] > help[3] - help[2], "{help:?}");
    assert_eq!(assault_strength(10, &[40, 32, 24, 16]), 10 + 20 + 8 + 3);
    // an attack scares the owners who pay far more than the others
    assert!(hit_shop_fear(100, true) >= 5 * hit_shop_fear(100, false));

    let Some((_, _, mut s)) = install() else { return };
    // a lieutenant fills a raid by the fighting skills, and Business (slot 3) is not one of them
    let mask = sim::lt_week_start::CLASS_SKILLS[usize::from(sim::tick::gang_fight::order_fight(21))];
    assert!(mask[7] && mask[4] && !mask[3]);

    let w = &mut s.world;
    let map = w.place_map();
    let kind = |w: &sim::world::World, (bi, k): (usize, usize)| w.game.city.blocks[bi].tiles[k].kind;
    let owner = |w: &sim::world::World, (bi, k)| w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj()).and_then(|c| w.obj(c).class.type_id());
    let shops: Vec<(usize, usize)> = (0..w.game.city.blocks.len())
        .flat_map(|bi| (0..25).map(move |k| (bi, k)))
        .filter(|&(bi, k)| kind(w, (bi, k)) == 3 && owner(w, (bi, k)) == Some(0x0F) && sim::building_remove::is_anchor(w, &map, bi, k))
        .collect();
    assert!(shops.len() >= 60, "{} shops", shops.len());
    let state = |w: &sim::world::World, (bi, k): (usize, usize)| match &w.game.city.blocks[bi].tiles[k].body {
        formats::save::city::TileBody::Kind3 { building, .. } => building.bits_38_a & 7,
        _ => 0,
    };
    // the third part of them smashed up, the next burnt, the last bombed
    for (i, &(bi, k)) in shops.iter().enumerate() {
        sim::tick::building_attack::damage_slot(w, bi, k, [3, 2, 1][i % 3], None);
        assert_ne!(state(w, (bi, k)), 0, "a damaged shop is shut");
    }
    let mut weeks = [0usize; 2];
    for _ in 0..12 {
        sim::building_remove::week_tiles(w, false);
        for (i, &shop) in shops.iter().enumerate() {
            match i % 3 {
                2 => assert_ne!(kind(w, shop), 3, "a bombed shop is off its lot after a week"),
                job => {
                    assert_eq!(kind(w, shop), 3, "smashed or burnt, it stays");
                    weeks[job] += usize::from(state(w, shop) != 0);
                }
            }
        }
    }
    assert!(weeks[0] < weeks[1], "a fire takes longer to repair: {weeks:?}");
    // the owner repairs his shop but never opens it again (0x527640 leaves flag 0x100 clear), so it earns nothing
    for (_, &(bi, k)) in shops.iter().enumerate().filter(|(i, _)| i % 3 != 2) {
        let formats::save::city::TileBody::Kind3 { building, .. } = &w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
        assert_eq!((building.bits_38_a & 7, building.bits_38_b & 0x100), (0, 0));
        assert!(!income_active(0, building.bits_38_b, Controller::Other));
    }
}

/// Isolate one visit, after travel and entry. The lieutenant stays behind. Swap the skills of the
/// leader and his helper while keeping the same total, with a fresh copy of the scene for each act.
#[test]
fn who_counts_at_the_door() {
    use formats::save::city::TileBody;
    use sim::actions::hood_part_mut;
    use sim::orders::OrderType::{Bribe, Extort, Intimidate, Recruit};
    use sim::patrol::officer::set_link;
    use sim::tick::{order_business, order_steps4, people, TickState};
    use sim::world::Class;

    let Some((_, _, mut s)) = install() else { return };
    let base = &mut s.world;
    let (gang, lt) = base.gangs.iter().map(|g| g.boss)
        .find_map(|g| base.obj(g).child_list("t1f_a").iter().find(|&&l| base.obj(l).child_list("hoods_a").len() >= 2).map(|&l| (g, l)))
        .expect("two hoods for the visit");
    let gi = usize::from(sim::actions::gang_index(base, gang));
    let mut pair = [base.obj(lt).child_list("hoods_a")[0], base.obj(lt).child_list("hoods_a")[1]];
    let leader = sim::order_run::form_squad(base, lt, &mut pair).unwrap();
    let helper = pair[1];
    assert_ne!(leader, lt);
    assert_eq!(base.obj(leader).child_list("hoods"), [helper]);
    let (bi, k, keeper) = (0..base.game.city.blocks.len()).flat_map(|b| (0..25).map(move |k| (b, k)))
        .find_map(|(b, k)| {
            let tile = &base.game.city.blocks[b].tiles[k];
            let links = base.tile_links.find(b, k)?;
            let c = links.f_2c.obj()?;
            let d = &base.obj(c).data;
            (tile.kind == 3 && tile.a == -1 && links.f_30.obj().is_none()
                && d.entity()?.kind == 0x0F && d.life_state() == Some(0)).then_some((b, k, c))
        }).expect("a free shop");
    let width = base.game.city.blocks_w as usize;
    let (x, y) = (((bi % width) * 5 + k % 5) as i16, ((bi / width) * 5 + k / 5) as i16);
    let a = base.obj_mut(keeper).data.actor_mut().unwrap();
    a.hostility[gi] = 0;
    a.fear[gi] = 0;
    // A neutral keeper with a fee to pay but an empty till.
    base.game.city.blocks[bi].v_79[gi] = 2;
    let TileBody::Kind3 { k3, .. } = &mut base.game.city.blocks[bi].tiles[k].body else { unreachable!() };
    base.game.economy.businesses[usize::from(k3.b_44)].protection = 10;
    k3.v_48 = 0;
    k3.w_54 = 0;
    let recruit = base.lists.mixed_a.iter().chain(&base.lists.hoods).copied()
        .find(|&id| base.obj(id).class == Class::Hood && base.obj(id).data.hood_base().unwrap().flags & 0x1F == 0xF)
        .expect("an unattached hood");
    let candidate = hood_part_mut(&mut base.obj_mut(recruit).data).unwrap();
    candidate.skills = [0; 10];
    candidate.base.intelligence = 0;
    base.obj_mut(recruit).data.actor_mut().unwrap().hostility[gi] = 160;
    base.tile_people.join(recruit, x, y);
    let rival = base.gangs.iter().map(|g| g.boss).find(|&g| g != gang).unwrap();

    for strong_leader in [false, true] {
        for (id, strong) in [(leader, strong_leader), (helper, !strong_leader), (lt, !strong_leader)] {
            let h = hood_part_mut(&mut base.obj_mut(id).data).unwrap();
            h.skills[6] = if strong { 30 } else { 4 };
            h.base.intelligence = if strong { 100 } else { 0 };
        }
        // A point of loyalty separates accepting and refusing the stronger recruiter's direct offer.
        for (kind, loyalty) in [(Extort, None), (Intimidate, None), (Bribe, None), (Recruit, None), (Recruit, Some(17)), (Recruit, Some(18))] {
            let mut w = base.clone();
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            let d = people::TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = people::PeopleRun { d: &d, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            let mut p = r.load(&w, leader).unwrap();
            let mut order = people::new_order(r.next_order_id);
            order.f_10 = kind as u8;
            (order.pos_14.x, order.pos_14.y) = (x, y);
            people::set_order_flags(&mut order, if loyalty.is_some() { 1 << 10 } else { 3 << 10 });
            p.order = Some(order);
            match kind {
                Extort => {
                    assert_eq!(order_business::extort_act(&p, &mut w, &mut r, x, y), strong_leader);
                    let TileBody::Kind3 { k3, .. } = &w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
                    assert_eq!(k3.w_54, if strong_leader { 10 } else { 0 }, "unpaid fee goes into arrears");
                }
                Intimidate => {
                    // At this attitude, even the stronger man falls short alone. Together they succeed.
                    w.obj_mut(keeper).data.actor_mut().unwrap().hostility[gi] = 48;
                    assert!(order_business::intimidate_act(&p, &mut w, &mut r, keeper));
                }
                Bribe => assert_eq!(order_business::bribe_act(&p, &mut w, &mut r, keeper), strong_leader),
                Recruit => {
                    set_link(&mut w, leader, "route.+0x1C", loyalty.map(|_| recruit));
                    if let Some(value) = loyalty {
                        set_link(&mut w, recruit, "+0x74", Some(rival));
                        let rival_index = u32::from(sim::actions::gang_index(&w, rival));
                        let h = &mut hood_part_mut(&mut w.obj_mut(recruit).data).unwrap().base;
                        h.flags = (h.flags & !0x1F) | rival_index;
                        h.loyalty = value;
                    }
                    order_steps4::recruit_step(&mut p, &mut w, &mut r);
                    assert_eq!(w.obj(gang).child_list("any").contains(&recruit), strong_leader && loyalty != Some(18), "{loyalty:?}");
                }
                _ => unreachable!(),
            }
        }
    }
}

/// What the section on lieutenants says, against the simulation.
#[test]
fn lieutenants_do_what_the_book_says() {
    use sim::plans::world::{give_order, Given, OrderCard};
    use sim::tick::gang_fight::order_fight;
    use sim::world::{ObjData, ObjId, World};
    // pay: in full raises loyalty, a little short changes nothing, well short lowers it; an unhappy man walks out
    let paid = |paid| sim::hoods::wage_week(sim::hoods::WageState { paid, demanded: 200, loyalty: 100 }, 200).state.loyalty;
    assert!(paid(200) > 100 && paid(190) == 100 && paid(150) < 100 && paid(100) < paid(150));

    let Some((_, _, mut s)) = install() else { return };
    // which skills he looks at (his jobs' own names are on the page): business heads, talkers, fighters
    let looks = |kind| sim::lt_week_start::CLASS_SKILLS[usize::from(order_fight(kind))];
    for quiet in [0x0F, 0x0C, 0x09] {
        assert!(looks(quiet)[3] && looks(quiet)[9] && looks(quiet).iter().filter(|&&k| k).count() == 2);
    }
    for talk in [0x07, 0x11, 0x12, 0x13] {
        assert!(looks(talk)[6] && looks(talk).iter().filter(|&&k| k).count() == 1);
    }
    for rough in [0x14, 0x15, 0x18, 0x19, 0x1B, 0x1C] {
        assert!(!looks(rough)[3] && !looks(rough)[9] && looks(rough)[7] && order_fight(rough) > order_fight(0x12));
    }

    let brains = |w: &mut World, id: ObjId, intelligence: u8, skills: [u8; 10]| {
        let h = sim::actions::hood_part_mut(&mut w.obj_mut(id).data).unwrap();
        (h.base.intelligence, h.skills) = (intelligence, skills);
    };
    let w = &mut s.world;
    let (g, lt) = w.gangs.iter().map(|x| x.boss).flat_map(|g| crate::organiser::reports::lt_slots(w, g).into_iter().map(move |l| (g, l)).collect::<Vec<_>>())
        .max_by_key(|&(_, l)| w.obj(l).child_list("hoods_a").len()).unwrap();
    let team = w.obj(lt).child_list("hoods_a").to_vec();
    assert!(team.len() >= 3, "{}", team.len());
    // The same adjustment for all candidates cannot overturn this clear lead, even at the two extremes.
    let mut talker = [0; 10];
    talker[6] = 60;
    for &h in &team {
        brains(w, h, 100, [0; 10]);
    }
    brains(w, team[1], 100, talker);
    brains(w, team[2], 200, [0; 10]);
    for own in [(0, [0; 10]), (255, [63; 10])] {
        brains(w, lt, own.0, own.1);
        for _ in 0..50 {
            assert_eq!(sim::lt_week_start::pick_hood(w, lt, order_fight(0x12), &team).0, Some(team[2]));
        }
    }

    // One point apart, rounding can make it a tie (first man wins). With the same draw,
    // changing either of the lieutenant's ratings can change that tie, not reverse the raw ranking.
    let gi = usize::from(sim::actions::gang_index(w, g));
    let a = w.obj_mut(lt).data.actor_mut().unwrap();
    a.hostility[gi] = a.fear[gi];
    brains(w, team[1], 101, [0; 10]);
    for (intel, organisation, winner) in [(128, 32, 0), (0, 32, 1), (128, 0, 1)] {
        let mut skills = [0; 10];
        skills[9] = organisation;
        brains(w, lt, intel, skills);
        w.rng = sim::rng::GameRng::new(1);
        assert_eq!(sim::lt_week_start::pick_hood(w, lt, order_fight(0x12), &team[..2]).0, Some(team[winner]));
    }

    // a named man leads; the crew the card asks for comes one short. Without a name and with everybody needed the
    // lieutenant goes along and leads
    let ObjData::Gang(boss) = &w.obj(g).data else { unreachable!() };
    let at = sim::behaviour::Pos { x: boss.pos_2d0.x, y: boss.pos_2d0.y, sx: 0, sy: 0 };
    let crew = |men: u8, person: Option<ObjId>| {
        let mut w = w.clone();
        let mut next = w.order_serial;
        for p in sim::order_issue::plan_lines(&w, lt) {
            sim::order_issue::cancel(&mut w, g, lt, p.id, &mut next);
        }
        let card = OrderCard { pos: at, men, person, ..OrderCard::new(0) };
        let given = give_order(&mut w, g, lt, &card, &mut next);
        assert!(matches!(given, Given::Added { .. }), "{given:?}");
        sim::order_run::start_week_with(&mut w, lt, &mut next);
        let id = person.and_then(|p| w.obj(p).game_id);
        let lead = std::iter::once(lt).chain(w.obj(lt).child_list("type1c").iter().copied())
            .filter(|&l| !w.obj(l).child_list("hoods").is_empty() || (id.is_some() && w.obj(l).game_id == id)).collect::<Vec<_>>();
        lead.iter().map(|&l| (l == lt, id.is_some() && w.obj(l).game_id == id, w.obj(l).child_list("hoods").len() + 1)).collect::<Vec<_>>()
    };
    assert_eq!(crew(2, Some(team[0])), [(false, true, 1)], "the named man has no helper");
    assert_eq!(crew(3, Some(team[0])), [(false, true, 2)]);
    assert_eq!(crew(2, None), [(false, false, 2)]);
    assert_eq!(crew(team.len() as u8 + 1, None), [(true, false, team.len() + 1)]);
}

/// The lists are the Front table's classes, and follow a changed table; the bars are `reset_value`'s own figures.
#[test]
fn lists_and_bars_follow_the_loaded_tables() {
    let Some((_, _, mut s)) = install() else { return };
    let t = &mut s.world.tables;
    for op in 0..operations(t) {
        let c = cover(t, op);
        assert_eq!(c.good.len() + c.fair.len() + c.poor.len(), fronts::shops(t).count());
        for (class, list) in [(2, &c.good), (1, &c.fair), (0, &c.poor)] {
            let mut want: Vec<_> = fronts::shops(t).filter(|&id| t.business_suspicion.rows[id][op] == class).map(|id| t.economics.businesses[id].name.as_str()).collect();
            want.sort_by_key(|n| n.to_lowercase());
            assert_eq!(list, &want);
        }
    }
    let bars = [2, 1, 0].map(|k| left(t, k).unwrap());
    assert!(bars[0] < bars[1] && bars[1] < bars[2], "{bars:?}");
    assert_eq!(bars[2], 100, "a poor front is no better than none");
    let named = housing(t);
    assert!(!named.is_empty());
    for op in measurable(t) {
        let helps = reset_value(t, op as u8, Front::Kind9 { state: 0 }) != reset_value(t, op as u8, Front::None);
        assert_eq!(named.split(", ").any(|n| n == t.illegal_economics[op].name), helps);
    }
    // a mod that makes one shop good for everything and drops the fair class
    for row in &mut t.business_suspicion.rows {
        *row = [0; 15];
    }
    t.business_suspicion.rows[3] = [2; 15];
    let c = cover(t, 5);
    assert_eq!((c.good.len(), c.fair.len()), (1, 0));
    assert_eq!(c.good[0], t.economics.businesses[3].name);
    assert_eq!(left(t, 1), None, "no fair front: no bar for it");
}

#[test]
fn a_search_is_answered_by_the_words_of_a_name() {
    let name = "Eel and Pie Counter (Small)";
    for (typed, how) in [
        ("", Some(0)), (" - ", Some(0)), ("eel", Some(0)), ("EEL AND P", Some(0)), ("eelandpie", Some(0)), ("eel & pie", Some(2)),
        ("pie", Some(1)), ("piecounter", Some(1)), ("s", Some(1)), ("small eel", Some(2)), ("unter", Some(2)), ("nt", None),
        ("pie shop", Some(3)), ("an shop", None), ("shop", None),
    ] {
        assert_eq!(answers(name, typed), how, "{typed:?}");
    }
    assert_eq!((answers("", "a"), answers("", "")), (None, Some(0)));
}

/// Every shop is found by its name, however it is typed, and its sheet says what the operations' own sheets say.
#[test]
fn every_shop_is_found_and_says_what_it_hides() {
    let Some((_, _, mut s)) = install() else { return };
    let t = &mut s.world.tables;
    let name = |t: &Tables, id: usize| t.economics.businesses[id].name.clone();
    let all = matching(t, "");
    assert_eq!(all.len(), fronts::shops(t).count());
    assert!(all.windows(2).all(|w| name(t, w[0]).to_lowercase() <= name(t, w[1]).to_lowercase()), "in name order");
    for &id in &all {
        let shop = name(t, id);
        let bare: String = shop.chars().filter(|c| c.is_alphanumeric()).collect();
        for typed in [shop.clone(), shop.to_uppercase(), bare.to_lowercase(), format!("{shop} ")] {
            assert_eq!(matching(t, &typed).first().map(|&k| name(t, k)), Some(shop.clone()), "{typed:?}");
        }
        let c = hidden(t, id);
        assert_eq!(c.good.len() + c.fair.len() + c.poor.len(), operations(t));
        for op in 0..operations(t) {
            let (by_op, racket) = (cover(t, op), t.illegal_economics[op].name.as_str());
            for (shops, rackets) in [(&by_op.good, &c.good), (&by_op.fair, &c.fair), (&by_op.poor, &c.poor)] {
                assert_eq!(shops.contains(&shop.as_str()), rackets.contains(&racket), "{shop}: {racket}");
            }
        }
    }
    // one word of two is enough when nothing has both
    let first = name(t, all[0]);
    let word = first.split(|c: char| !c.is_alphanumeric()).next().unwrap().to_string();
    assert!(matching(t, &format!("{word} qqq")).contains(&all[0]) && matching(t, "qqq").is_empty());
    // a mod's own ratings and names
    t.business_suspicion.rows[all[0]] = [2; 15];
    t.economics.businesses[all[0]].name = "Qqq".into();
    assert_eq!((matching(t, "qqq"), hidden(t, all[0]).good.len()), (vec![all[0]], operations(t)));
}

/// Every operation's page at every screen size: all text is on its paper or can be turned to, every name is inside its
/// button, and at 800 x 600 and up the tips need no turning.
#[test]
fn every_page_fits_every_screen() {
    let Some((g, art, s)) = install() else { return };
    let t = &s.world.tables;
    for (w, h) in SIZES {
        crate::org_art::select(w, h);
        let mut book = State { open: Some(Book::new(Some(&g), &|_| false)), held: false };
        for op in 0..operations(t) {
            let mut f = Frame::new(w, h);
            book.open.as_mut().unwrap().op = op;
            draw(&mut f, &art, t, &mut book);
            let b = book.open.as_mut().unwrap();
            for (k, sheet) in b.sheets.iter_mut().enumerate().take(2) {
                assert!(sheet.rows > 0 && sheet.fit >= 5, "{w}x{h} operation {op}: {sheet:?}");
                assert!(sheet.wide <= sheet.at.2, "{w}x{h} operation {op}: a row is wider than its paper, {sheet:?}");
                assert!(sheet.at.0 >= 0 && sheet.at.1 >= 0 && sheet.at.0 + sheet.at.2 <= w && sheet.at.1 + sheet.at.3 <= h);
                let arrows = b.hits.iter().filter(|r| matches!(r.4, Hit::Scroll(s, _) if s == k)).count();
                assert_eq!(arrows, if sheet.rows > sheet.fit { 2 } else { 0 });
                sheet.scroll(1000);
                assert_eq!(sheet.top, (sheet.rows - sheet.fit).max(0), "the last row can be reached");
                sheet.scroll(-1000);
                assert_eq!(sheet.top, 0);
            }
            assert!(w < 800 || b.sheets[0].rows <= b.sheets[0].fit, "the tips fit: {:?}", b.sheets[0]);
            assert_eq!(b.hits.iter().filter(|r| matches!(r.4, Hit::Section(_))).count(), b.pages.len());
            assert!(!b.cut, "the remark is cut short");
            assert_eq!(b.hits.iter().filter(|r| matches!(r.4, Hit::Operation(_))).count(), operations(t));
            for r in &b.hits {
                assert!(within(b.area, r.0, r.1) && within(b.area, r.0 + r.2 - 1, r.1 + r.3 - 1), "{w}x{h}: {r:?} outside {:?}", b.area);
                if let Hit::Operation(k) = r.4 {
                    let font = if w == 640 { &art.font } else { &art.org_font };
                    let tw = Frame::ctext_width(font, &t.illegal_economics[k].name);
                    assert!(tw <= r.2 - 6, "{w}x{h}: name {k} is {tw} wide in {}", r.2);
                }
            }
            if [0, 9, 10, 12].contains(&op) {
                keep(&f, &format!("book-{w}x{h}-{op}"));
            }
        }
    }
}

/// The search at every screen size: every shop's sheet is on its paper, at 800 x 600 and up without turning, and what
/// is clicked lies in the book and under nothing else.
#[test]
fn the_search_fits_every_screen() {
    let Some((g, art, s)) = install() else { return };
    let t = &s.world.tables;
    let all = matching(t, "");
    let mut long = std::collections::BTreeSet::new();
    for (w, h) in SIZES {
        crate::org_art::select(w, h);
        let mut book = State { open: Some(Book::new(Some(&g), &|_| false)), held: false };
        let mut shot = |typed: &str, shop: Option<usize>, top: i32, name: Option<String>| {
            let b = book.open.as_mut().unwrap();
            b.search(Some(Find { typed: typed.into(), shop, ..Find::default() }));
            b.sheets[2].top = top;
            let mut f = Frame::new(w, h);
            draw(&mut f, &art, t, &mut book);
            if let Some(name) = name {
                keep(&f, &format!("find-{w}x{h}-{name}"));
            }
            let b = book.open.as_ref().unwrap();
            for r in &b.hits {
                assert!(within(b.area, r.0, r.1) && within(b.area, r.0 + r.2 - 1, r.1 + r.3 - 1), "{w}x{h}: {r:?} outside {:?}", b.area);
                assert_eq!(b.hit(r.0 + r.2 / 2, r.1 + r.3 / 2), Some(r.4), "{w}x{h} {typed:?}: covered");
            }
            let shops = b.hits.iter().filter(|r| matches!(r.4, Hit::Shop(_))).map(|r| r.4).collect::<Vec<_>>();
            (shops, b.sheets, b.find.as_ref().unwrap().shop)
        };
        for (k, &id) in all.iter().enumerate() {
            let (_, sheets, ringed) = shot("", Some(id), 0, None);
            let sheet = sheets[1];
            assert!(ringed == Some(id) && sheet.rows > 0 && sheet.fit >= 5 && sheet.wide <= sheet.at.2, "{w}x{h} shop {k}: {sheet:?}");
            if w >= 800 && sheet.rows > sheet.fit {
                long.insert(format!("{w}x{h} shop {k}: {} lines, room for {}", sheet.rows, sheet.fit));
            }
        }
        // the whole list in turns
        let mut seen = std::collections::BTreeSet::new();
        for turn in 0..all.len().div_ceil(2 * SHOP_LINES) {
            let (shops, sheets, _) = shot("", None, (turn * 2 * SHOP_LINES) as i32, Some(format!("all-{turn}")));
            assert_eq!(shops.len(), 2 * SHOP_LINES);
            assert!(sheets[2].at.1 + sheets[2].at.3 < sheets[1].at.1, "the list runs into the sheet");
            seen.extend(shops.into_iter().map(|h| if let Hit::Shop(id) = h { id } else { unreachable!() }));
        }
        assert_eq!(seen.len(), all.len());
        // one found, none found, and more typed than the box shows
        let one = &t.economics.businesses[all[all.len() / 2]].name;
        assert!(!shot(one, None, 0, Some("one".into())).0.is_empty());
        for typed in ["qqq", &"W".repeat(TYPED)] {
            assert!(shot(typed, None, 0, Some(format!("none-{}", typed.len()))).0.is_empty());
        }
    }
    assert!(long.is_empty(), "{long:#?}");
}

/// Every row of every other section at every screen size: the list, the letter and the tips are read without turning at
/// 800 x 600 and up, nothing is cut short, and nothing lies over anything else that is clicked.
#[test]
fn every_section_fits_every_screen() {
    let Some((g, art, s)) = install() else { return };
    let mut long = std::collections::BTreeSet::new();
    // the usual switches, all, none, and each half of the pair that shares a sheet of tips
    let settings = [&["GO5", "GX18"][..], &ASKED, &[], &["GTIP"], &["GW15"]];
    for (set, (w, h)) in (0..settings.len()).flat_map(|set| SIZES.map(|size| (set, size))) {
        crate::org_art::select(w, h);
        let mut book = State { open: Some(Book::new(Some(&g), &|id| settings[set].contains(&id))), held: false };
        for section in 1..text(&[]).len() {
            book.open.as_mut().unwrap().turn_to(section);
            let rows = book.open.as_ref().unwrap().pages[section].rows.clone();
            for row in 0..rows.len() {
                let mut f = Frame::new(w, h);
                book.open.as_mut().unwrap().row = row;
                draw(&mut f, &art, &s.world.tables, &mut book);
                if set == 0 || w == 800 {
                    keep(&f, &format!("section-{w}x{h}-{section}-{row}{}", ["", "-all", "-none", "-gtip", "-gw15"][set]));
                }
                let b = book.open.as_mut().unwrap();
                let what = format!("{w}x{h} section {section} row {row} with {:?}", settings[set]);
                for (k, sheet) in b.sheets.iter_mut().enumerate() {
                    assert!(sheet.rows > 0 && sheet.fit >= 4 && sheet.wide <= sheet.at.2, "{what}: sheet {k} {sheet:?}");
                    if w >= 800 && sheet.rows > sheet.fit {
                        long.insert(format!("{what}: sheet {k} has {} lines, room for {}", sheet.rows, sheet.fit));
                    }
                    sheet.scroll(1000);
                    assert_eq!(sheet.top, (sheet.rows - sheet.fit).max(0));
                    sheet.scroll(-1000);
                }
                let font = if w == 640 { &art.font } else { &art.org_font };
                let first = rows.iter().map(|r| Frame::ctext_width(font, &r[0])).max().unwrap();
                let n = |v: i32| if w == 640 { v * 4 / 5 } else { v };
                for r in &rows {
                    if first + n(16) + Frame::ctext_width(font, &r[1]) > n(292) {
                        long.insert(format!("{w}x{h}: {:?} is cut short", &r[..2]));
                    }
                }
                let list = b.hits.iter().filter(|r| matches!(r.4, Hit::Row(_)));
                assert_eq!(list.clone().count(), rows.len());
                assert!(list.map(|r| r.1 + r.3).max().unwrap() <= b.sheets[1].at.1, "{what}: the list runs into the sheet");
                assert!(!b.cut, "{what}: the remark is cut short");
                for r in &b.hits {
                    assert!(within(b.area, r.0, r.1) && within(b.area, r.0 + r.2 - 1, r.1 + r.3 - 1), "{what}: {r:?} outside {:?}", b.area);
                    let middle = b.hit(r.0 + r.2 / 2, r.1 + r.3 / 2);
                    assert_eq!(middle, Some(r.4), "{what}: covered");
                }
            }
        }
    }
    assert!(long.is_empty(), "{long:#?}");
}

/// Long names of a mod stay on the paper, nothing is drawn over the organiser's tabs, and tables without operations or
/// ratings draw an empty page.
#[test]
fn odd_tables_stay_on_the_page() {
    let Some((g, art, mut s)) = install() else { return };
    let t = &mut s.world.tables;
    for b in &mut t.economics.businesses {
        b.name = "A shop with a very very long name for the paper".into();
    }
    for o in &mut t.illegal_economics {
        o.name = "An operation with a long name".repeat(3);
    }
    let mut book = State { open: Some(Book::new(Some(&g), &|_| false)), held: false };
    for (w, h) in [(640, 480), (800, 600)] {
        crate::org_art::select(w, h);
        for op in 0..=operations(t) {
            let mut f = Frame::new(w, h);
            let b = book.open.as_mut().unwrap();
            // the last time round, the search
            b.op = op;
            b.search((op == operations(t)).then(Find::default));
            draw(&mut f, &art, t, &mut book);
            let b = book.open.as_ref().unwrap();
            let shops = b.sheets[1];
            assert!(shops.wide <= shops.at.2, "shop cut off at {w}x{h}: {shops:?}");
            // The binder itself extends to x=786 on the 800-wide layout. Its outer margin stays blank.
            let edge = (w * 786 / 800) as usize;
            assert!(f.px.chunks_exact(w as usize).skip((h / 2) as usize)
                .all(|row| row[edge..].iter().all(|&p| p == f.px[0])), "heading outside book at {w}x{h}");
            assert!(f.px[..(w * (h * 48 / 600 - 1)) as usize].iter().all(|&p| p == f.px[0]), "over the tabs at {w}x{h}");
        }
    }
    // a pack's own section has no drawing: its title starts at the edge of the page
    let b = book.open.as_mut().unwrap();
    b.pages.push(Page { key: "own".into(), title: "Own".into(), ..ours("raids") });
    b.turn_to(b.pages.len() - 1);
    assert_eq!(b.section, 5);
    draw(&mut Frame::new(800, 600), &art, t, &mut book);
    book.open.as_mut().unwrap().turn_to(0);
    t.illegal_economics.clear();
    t.business_suspicion.rows.clear();
    draw(&mut Frame::new(800, 600), &art, t, &mut book);
    book.open.as_mut().unwrap().search(Some(Find::default()));
    draw(&mut Frame::new(800, 600), &art, t, &mut book);
}

#[test]
fn long_operation_names_share_the_page() {
    // the usual columns, room given to a wide second column, and both too wide
    assert_eq!(columns(116, 233, 90, 100), [108, 117]);
    assert_eq!(columns(116, 233, 90, 130), [95, 130]);
    assert_eq!(columns(116, 233, 200, 200), [108, 117]);
    let Some((_, art, _)) = install() else { return };
    let font = art.glyphs();
    let long = "An operation with a long name";
    let w = Frame::ctext_width(font, long);
    assert_eq!(shorten(font, long, w), long);
    let short = shorten(font, long, w - 1);
    assert!(short.ends_with("...") && Frame::ctext_width(font, &short) < w && short.len() > 20, "{short}");
}

/// The whole way through the window's own press, release and key paths: the icon opens the book, nothing under it
/// reacts, Esc and the X close it, and the game is the same afterwards.
#[test]
fn the_open_book_takes_the_mouse_and_keys_alone() {
    let Some((g, art, mut s)) = install() else { return };
    let before = crate::save_out::file_bytes_copy(&s).unwrap();
    for (w, h) in SIZES {
        let mut ui = crate::shell_tests::ui(&g, &art, &s, 1);
        let mut o = Organiser::new();
        o.book = true;
        ui.organiser = Some(o);
        let mut f = Frame::new(w, h);
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        keep(&f, &format!("organiser-{w}x{h}"));
        let icon = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).find(|&(x, y)| on_icon(&ui, &art, x, y)).expect("the icon");
        let icon = (icon.0 + 5, icon.1 + 5);
        let tap = |s: &mut Session, ui: &mut Ui, (x, y): (i32, i32)| {
            ui.left_held = true;
            assert!(crate::click(s, ui, &art, &[], x, y));
            assert!(ui.book.held && !ui.left_held, "the press is the book's, no drag starts under it");
            crate::release(s, ui, &art, x, y);
            assert!(!ui.book.held, "the book takes the release of its own press");
        };
        // help mode on: the icon still opens the book and ends it
        ui.help = true;
        tap(&mut s, &mut ui, icon);
        assert!(ui.book.is_open() && !ui.help);
        ui.debug_info = true;
        assert!(!crate::inspector::available(&s, &ui), "F12 must wait for the book to close");
        crate::render(&mut f, &art, &s, &mut ui, &[]);

        // every point of the book that is not one of its buttons does nothing
        let tab = ui.organiser.as_ref().unwrap().page;
        for y in (0..h).step_by(37) {
            for x in (0..w).step_by(41) {
                if ui.book.covers(x, y) && !ui.book.over(x, y) {
                    tap(&mut s, &mut ui, (x, y));
                }
            }
        }
        assert!(ui.book.is_open() && ui.organiser.as_ref().unwrap().page == tab);
        assert!(!ui.organiser.as_ref().unwrap().box_open());
        crate::render(&mut f, &art, &s, &mut ui, &[]);

        let p = at(ui.book.open.as_ref().unwrap(), Hit::Operation(4));
        tap(&mut s, &mut ui, p);
        assert_eq!(ui.book.open.as_ref().unwrap().op, 4);

        // the search: typing starts it, the first shop found is ringed, and the keys and clicks go through the list
        let all = matching(&s.world.tables, "");
        let shop = s.world.tables.economics.businesses[all[7]].name.clone();
        let enter = |ui: &mut Ui, text: &str| text.chars().for_each(|c| assert!(typed(ui, c as u32), "the open book takes it"));
        let find = |ui: &Ui| ui.book.open.as_ref().unwrap().find.as_ref().map(|q| (q.typed.clone(), q.shop));
        assert_eq!(find(&ui), None);
        enter(&mut ui, " \u{8}\r");
        assert_eq!(find(&ui), None, "nothing to search for");
        enter(&mut ui, &shop);
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        assert_eq!(find(&ui), Some((shop.clone(), Some(all[7]))));
        enter(&mut ui, &"\u{8}".repeat(shop.len() + 2));
        for (k, at) in [(0x26, 0), (0x28, 1), (0x22, 11), (0x22, 21), (0x21, 11), (0x28, 12), (0x22, 22)] {
            crate::render(&mut f, &art, &s, &mut ui, &[]);
            assert!(key(&mut ui, k));
            assert_eq!(find(&ui), Some((String::new(), Some(all[at]))));
            let list = ui.book.open.as_ref().unwrap().sheets[2];
            assert!((list.top..list.top + list.fit).contains(&(at as i32)), "in sight");
        }
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        let p = at(ui.book.open.as_ref().unwrap(), Hit::Shop(all[9]));
        tap(&mut s, &mut ui, p);
        assert_eq!(find(&ui), Some((String::new(), Some(all[9]))));
        enter(&mut ui, &"w".repeat(TYPED + 5));
        assert_eq!(find(&ui).unwrap().0.len(), TYPED);
        // its cross, Esc and the name of the open section are done with it; a click on the box starts it again
        for end in [Some(Hit::Clear), None, Some(Hit::Section(0))] {
            crate::render(&mut f, &art, &s, &mut ui, &[]);
            match end {
                Some(hit) => {
                    let p = at(ui.book.open.as_ref().unwrap(), hit);
                    tap(&mut s, &mut ui, p);
                }
                None => assert!(key(&mut ui, 0x1B)),
            }
            assert!(find(&ui).is_none() && ui.book.is_open());
            crate::render(&mut f, &art, &s, &mut ui, &[]);
            let p = at(ui.book.open.as_ref().unwrap(), Hit::Find);
            tap(&mut s, &mut ui, p);
            assert_eq!(find(&ui), Some((String::new(), None)));
        }
        crate::render(&mut f, &art, &s, &mut ui, &[]);

        // the sections: a click on a name, a click on a row, and the arrow keys round and back
        let p = at(ui.book.open.as_ref().unwrap(), Hit::Section(2));
        tap(&mut s, &mut ui, p);
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        let p = at(ui.book.open.as_ref().unwrap(), Hit::Row(3));
        tap(&mut s, &mut ui, p);
        let place = |ui: &Ui| ui.book.open.as_ref().map(|b| (b.section, b.row, b.op));
        assert_eq!(place(&ui), Some((2, 3, 4)));
        enter(&mut ui, "ab");
        assert_eq!(find(&ui), None, "only Fronts has a search");
        for (k, section) in [(0x27, 3), (0x27, 4), (0x27, 0), (0x25, 4), (0x27, 0)] {
            assert!(key(&mut ui, k));
            assert_eq!(place(&ui), Some((section, 0, 4)), "the operation stays picked");
        }
        crate::render(&mut f, &art, &s, &mut ui, &[]);

        // the X: its release is not the organiser's either
        let p = at(ui.book.open.as_ref().unwrap(), Hit::Close);
        tap(&mut s, &mut ui, p);
        assert!(!ui.book.is_open() && ui.organiser.is_some());

        // keys: every one waits while it is open, Esc closes it, and then they are the organiser's again
        assert!(!key(&mut ui, 0x70) && !typed(&mut ui, 0x61));
        tap(&mut s, &mut ui, icon);
        assert!(key(&mut ui, 0x70) && key(&mut ui, 0x0D) && ui.book.is_open());
        assert!(key(&mut ui, 0x1B) && !ui.book.is_open());
        assert!(!key(&mut ui, 0x1B));

        // the organiser's tabs around it still work: the press closes the book and is theirs
        tap(&mut s, &mut ui, icon);
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        let nav = (0..w).map(|x| (x, h / 2 - if w == 640 { 220 } else { 280 })).filter(|&(x, y)| !on_icon(&ui, &art, x, y) && ui.organiser.as_ref().unwrap().has_button_at(x, y)).nth(60).expect("a tab");
        ui.left_held = true;
        assert!(!ui.book.covers(nav.0, nav.1) && !press(&mut ui, &art, &s.world.city_rules, nav.0, nav.1));
        assert!(!ui.book.is_open() && !ui.book.held && ui.left_held);

        // the icon again closes it too
        tap(&mut s, &mut ui, icon);
        assert!(ui.book.is_open());
        tap(&mut s, &mut ui, icon);
        assert!(!ui.book.is_open());

        // it goes with the organiser
        tap(&mut s, &mut ui, icon);
        ui.organiser = None;
        crate::render(&mut f, &art, &s, &mut ui, &[]);
        assert!(!ui.book.is_open());
    }
    assert!(before == crate::save_out::file_bytes_copy(&s).unwrap(), "reading changed the game");
}

/// The icon lies in a corner no page uses: no button and no tooltip of any page is under it, and without the switch
/// the frame is the same outside it.
#[test]
fn the_icon_covers_nothing_on_any_page() {
    let Some((_, art, s)) = install() else { return };
    for (w, h) in &SIZES[..4] {
        let (w, h) = (*w, *h);
        for tab in [Tab::Lieutenants, Tab::Recruit, Tab::Accountant, Tab::Gangs, Tab::Lawyer, Tab::Resources, Tab::News, Tab::Graphs, Tab::Maps, Tab::Options] {
            let shot = |book| {
                let mut o = Organiser::new();
                (o.page, o.book) = (tab, book);
                let mut f = Frame::new(w, h);
                o.draw(&mut f, &art, &s);
                (o, f)
            };
            // a page's map moves with the clock: a plain frame on either side of the one with the icon
            let ((off, plain), (on, with), (_, after)) = (shot(false), shot(true), shot(false));
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    assert!(!off.on_book(x, y));
                    if on.on_book(x, y) {
                        assert!(!off.has_button_at(x, y), "{tab:?} at {w}x{h}: a button under the icon at {x},{y}");
                        assert!(off.org_tooltip(x, y).is_none(), "{tab:?} at {w}x{h}: a tooltip under the icon at {x},{y}");
                    } else {
                        assert!([plain.px[i], after.px[i]].contains(&with.px[i]), "{tab:?} at {w}x{h}: {x},{y}");
                    }
                }
            }
            if w <= 800 {
                keep(&with, &format!("page-{tab:?}-{w}"));
            }
        }
    }
}
