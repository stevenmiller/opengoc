// SPDX-License-Identifier: GPL-3.0-or-later
//! Port-side runner for the human-action follow-up cases.
//!
//! Run one row per process from a private copy of a save that has the original loader seed recorded:
//! `HUMAN_ACTION=<row> HUMAN_SAVE_FILE=<private path> HUMAN_SEED=<hex> HUMAN_OUT=<private path>`.
//! It applies one organiser-equivalent simulation action, runs the following `Week_end` and processing turn,
//! then writes a packed save for the original-vs-port leaf comparator. No private saves or row values live here.

use crate::{
    actions, buildings,
    order_issue::{self as oi, Target, TargetClass},
    plans::flag,
    rng::GameRng,
    week::{self, WeekOptions},
    world::{GameAssets, ObjData, ObjId, World},
};
use formats::GameDir;
use std::path::PathBuf;

const CASES: &[&str] = &[
    "setup-illegal",
    "hit",
    "bribe",
    "raid",
    "protection",
    "squad",
    "sell",
    "accountant-audit",
    "lawyer-bribe",
    "lawyer-police",
    "lawyer-straight",
    "lawyer-campaign",
    "lawyer-withdraw",
    "lawyer-crime",
];

fn game_dir() -> GameDir {
    let p = PathBuf::from(std::env::var_os("OPENGOC_GAME_DIR").expect("OPENGOC_GAME_DIR"));
    GameDir::new(p)
}

fn assets(g: &GameDir) -> GameAssets {
    let loc = formats::locations::parse_locations(
        &g.read("Graphics/Map Graphics/locations.dat").unwrap(),
    )
    .unwrap();
    let heads =
        formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
    let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let names = formats::names::parse(
        &formats::pack::unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap(),
    )
    .unwrap();
    GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people)
}

fn hit_lieutenant(lieutenants: &[ObjId], mut has_weapon: impl FnMut(ObjId) -> bool) -> ObjId {
    let first = *lieutenants.first().expect("case needs a player lieutenant");
    lieutenants
        .iter()
        .copied()
        .find(|&id| has_weapon(id))
        .unwrap_or(first)
}

fn selected_lt(w: &World, g: ObjId, action: &str) -> ObjId {
    let lieutenants = w.obj(g).child_list("t1f_a");
    if action == "hit" {
        hit_lieutenant(lieutenants, |id| match &w.obj(id).data {
            ObjData::T1F(p) => [p.f_184, p.f_188, p.f_18c, p.f_190, p.f_194]
                .iter()
                .any(|&n| n != 0),
            _ => false,
        })
    } else {
        *lieutenants.first().expect("case needs a player lieutenant")
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn bytes_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

fn tile_bitmap_bytes(width: usize, height: usize, x: usize, y: usize) -> Vec<u8> {
    assert!(x < width && y < height, "selected tile outside native grid");
    assert_eq!((width * height) % 8, 0, "native grid must be byte-aligned");
    let mut bytes = vec![0; width * height / 8];
    let bit = y * width + x;
    bytes[bit >> 3] |= 0x80 >> (bit & 7);
    bytes
}

fn selected_tile_bitmap(w: &World, x: u16, y: u16) -> String {
    let blocks_w = w.game.city.blocks_w as usize;
    let blocks_h = w.game.city.blocks.len().div_ceil(blocks_w);
    bytes_hex(&tile_bitmap_bytes(
        blocks_w * 5,
        blocks_h * 5,
        usize::from(x),
        usize::from(y),
    ))
}

fn write_private_binding(w: &World, action: &str) {
    let Some(path) = std::env::var_os("HUMAN_BINDING_OUT") else {
        return;
    };
    let g = actions::gang_of_player(w, usize::from(w.values.g_505));
    let lt = selected_lt(w, g, action);
    let selected = match action {
        "accountant-audit" => *w
            .obj(g)
            .child_list("t1a")
            .first()
            .expect("case needs an accountant"),
        "lawyer-bribe" | "lawyer-police" | "lawyer-straight" | "lawyer-campaign"
        | "lawyer-withdraw" | "lawyer-crime" => *w
            .obj(g)
            .child_list("t1b")
            .first()
            .expect("case needs a lawyer"),
        _ => lt,
    };
    let mut fields = vec![
        format!("\"action\":\"{}\"", action),
        format!(
            "\"selected_id\":\"{:x}\"",
            w.obj(selected).game_id.expect("selected game id")
        ),
        format!("\"manpower\":1"),
        format!(
            "\"output\":\"{}\"",
            escape_json(&std::env::var("HUMAN_ORIG_OUT").expect("HUMAN_ORIG_OUT"))
        ),
    ];
    let mut writes = Vec::new();
    match action {
        "setup-illegal" => {
            let Target::Building { x, y, .. } = target(w, g, 9, TargetClass::Building) else {
                unreachable!()
            };
            fields.push(format!("\"tile\":[{x},{y}]"));
            fields.push(format!(
                "\"area_hex\":\"{}\"",
                selected_tile_bitmap(w, x, y)
            ));
            fields.push("\"amount\":500".to_owned());
            fields.push("\"verify_issue\":true".to_owned());
            writes.extend([
                "\"3154\":{\"value\":2,\"size\":1}".to_owned(),
                "\"3150\":{\"value\":0,\"size\":1}".to_owned(),
                "\"3158\":{\"value\":0,\"size\":4}".to_owned(),
                "\"315c\":{\"value\":0,\"size\":4}".to_owned(),
            ]);
        }
        "hit" => {
            let Target::Person(id) = target(w, g, 26, TargetClass::Person) else {
                unreachable!()
            };
            fields.push(format!(
                "\"target_id\":\"{:x}\"",
                w.obj(id).game_id.expect("target game id")
            ));
            fields.push("\"verify_issue\":true".to_owned());
        }
        "bribe" | "lawyer-bribe" => {
            let Target::Person(id) = target(w, g, 17, TargetClass::Person) else {
                unreachable!()
            };
            fields.push(format!(
                "\"target_id\":\"{:x}\"",
                w.obj(id).game_id.expect("target game id")
            ));
            fields.push("\"amount\":500".to_owned());
            if action == "bribe" {
                fields.push("\"verify_issue\":true".to_owned());
            }
        }
        "raid" => {
            let Target::Building { x, y, .. } = target(w, g, 21, TargetClass::Building) else {
                unreachable!()
            };
            fields.push(format!("\"tile\":[{x},{y}]"));
            fields.push(format!(
                "\"area_hex\":\"{}\"",
                selected_tile_bitmap(w, x, y)
            ));
            fields.push("\"verify_issue\":true".to_owned());
        }
        "protection" | "lawyer-police" => {
            let ObjData::T1F(p) = &w.obj(lt).data else {
                unreachable!()
            };
            fields.push(format!("\"area_hex\":\"{}\"", bytes_hex(&p.grid.data)));
            if action == "protection" {
                fields.push("\"verify_issue\":true".to_owned());
                writes.push("\"313c\":{\"value\":3,\"size\":4}".to_owned());
            }
        }
        "accountant-audit" => {
            fields.push(format!(
                "\"target_id\":\"{:x}\"",
                w.obj(lt).game_id.expect("audit target id")
            ));
        }
        "lawyer-campaign" => fields.push("\"amount\":500".to_owned()),
        "lawyer-straight" | "lawyer-withdraw" | "lawyer-crime" => {}
        _ => panic!("unknown card binding {action}"),
    }
    if !writes.is_empty() {
        fields.push(format!("\"writes\":{{{}}}", writes.join(",")));
    }
    let json = format!("{{{}}}", fields.join(","));
    std::fs::write(path, json).expect("write private direct-call binding");
}

fn target(w: &World, g: ObjId, kind: u8, class: TargetClass) -> Target {
    let t = oi::candidates(w, g, kind, 1)
        .into_iter()
        .next()
        .expect("case needs one eligible target");
    assert_eq!(oi::target_class(kind), class);
    t
}

fn issue(w: &mut World, g: ObjId, lt: ObjId, kind: u8, target: Option<Target>, money: i32) {
    let mut card = oi::card(kind, target, 0, money, 1, flag::PRIORITY);
    if kind == 9 {
        // The original setup-business card selects the illegal-business group and a table-backed business type.
        card.f_48 = 2;
        card.f_49 = 0;
    }
    let mut serial = w.order_serial;
    let given = oi::issue(w, g, lt, &card, &mut serial);
    w.order_serial = serial;
    assert!(
        matches!(given, crate::plans::world::Given::Added { .. }),
        "order {kind}: {given:?}"
    );
}

fn first_business(w: &World) -> (i16, i16) {
    let bw = w.game.city.blocks_w as usize;
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            if (1..=10).contains(&t.kind) {
                let x = ((bi % bw) * 5 + k % 5) as i16;
                let y = ((bi / bw) * 5 + k / 5) as i16;
                if buildings::building_at(w, x, y).is_some() {
                    return (x, y);
                }
            }
        }
    }
    panic!("case needs a building tile")
}

fn apply(w: &mut World, action: &str) {
    let g = actions::gang_of_player(w, usize::from(w.values.g_505));
    let lt = selected_lt(w, g, action);
    match action {
        "setup-illegal" => {
            let t = target(w, g, 9, TargetClass::Building);
            issue(w, g, lt, 9, Some(t), 500);
        }
        "hit" => {
            let t = target(w, g, 26, TargetClass::Person);
            issue(w, g, lt, 26, Some(t), 0);
        }
        "bribe" => {
            let t = target(w, g, 17, TargetClass::Person);
            issue(w, g, lt, 17, Some(t), 500);
        }
        "raid" => {
            let t = target(w, g, 21, TargetClass::Building);
            issue(w, g, lt, 21, Some(t), 0);
        }
        "protection" => {
            let mut card = crate::plans::world::OrderCard::new(5);
            let ObjData::T1F(p) = &w.obj(lt).data else {
                unreachable!()
            };
            card.area = Some(p.grid.clone());
            card.money = 3; // Adjust protection levels are 0..4; use a non-default level.
            let mut serial = w.order_serial;
            let given = oi::issue(w, g, lt, &card, &mut serial);
            w.order_serial = serial;
            assert!(
                matches!(given, crate::plans::world::Given::Added { .. }),
                "protection: {given:?}"
            );
        }
        "squad" => {
            let hood = w
                .obj(g)
                .child_list("t1f_a")
                .iter()
                .flat_map(|&other| {
                    w.obj(other)
                        .child_list("hoods")
                        .iter()
                        .copied()
                        .map(move |id| (other, id))
                })
                .find(|(owner, _)| *owner != lt)
                .map(|(_, id)| id)
                .or_else(|| w.obj(g).child_list("hoods_a").first().copied())
                .expect("case needs a hood outside the selected squad");
            actions::assign(w, g, hood, lt).expect("move squad hood");
        }
        "sell" => {
            let (x, y) = first_business(w);
            assert!(buildings::sell(w, x, y), "sell the selected business");
        }
        "accountant-audit" => {
            let acc = *w
                .obj(g)
                .child_list("t1a")
                .first()
                .expect("case needs an accountant");
            let target = lt;
            let mut serial = w.order_serial;
            let given = oi::issue_audit(w, acc, target, flag::PRIORITY, &mut serial);
            w.order_serial = serial;
            assert!(given.queued, "queue accountant audit: {given:?}");
        }
        "lawyer-bribe" | "lawyer-police" | "lawyer-straight" | "lawyer-campaign"
        | "lawyer-withdraw" | "lawyer-crime" => {
            let law = *w
                .obj(g)
                .child_list("t1b")
                .first()
                .expect("case needs a lawyer");
            let class = match action {
                "lawyer-bribe" => 0x19,
                "lawyer-police" => 0x1A,
                "lawyer-straight" => 0x1B,
                "lawyer-campaign" => 0x1C,
                "lawyer-withdraw" => 0x1D,
                _ => 0x1E,
            };
            let person = if class == 0x19 {
                match target(w, g, 17, TargetClass::Person) {
                    Target::Person(id) => Some(id),
                    _ => unreachable!(),
                }
            } else {
                None
            };
            let tiles = (class == 0x1A).then(|| match &w.obj(lt).data {
                ObjData::T1F(p) => p.grid.clone(),
                _ => unreachable!(),
            });
            let mut serial = w.order_serial;
            let mut head =
                oi::lawyer_head(w, class, 500, tiles.as_ref(), flag::PRIORITY, &mut serial);
            let given = oi::lawyer_give(w, law, &mut head, person, &mut serial);
            w.order_serial = serial;
            assert_ne!(given.handle, 0, "queue lawyer class {class:#x}");
        }
        _ => panic!("unknown HUMAN_ACTION {action:?}; expected one of {CASES:?}"),
    }
}

#[test]
fn action_case_matrix_is_complete() {
    assert_eq!(CASES.len(), 14);
    for action in [
        "setup-illegal",
        "hit",
        "bribe",
        "raid",
        "protection",
        "squad",
        "sell",
        "accountant-audit",
    ] {
        assert!(CASES.contains(&action));
    }
    assert_eq!(CASES.iter().filter(|x| x.starts_with("lawyer-")).count(), 6);
}

#[test]
fn order_rows_use_the_native_card_target_classes() {
    assert_eq!(oi::target_class(9), TargetClass::Building);
    assert_eq!(oi::target_class(26), TargetClass::Person);
    assert_eq!(oi::target_class(17), TargetClass::Person);
    assert_eq!(oi::target_class(21), TargetClass::Building);
    assert_eq!(oi::target_class(5), TargetClass::None);
}

#[test]
fn lawyer_rows_map_to_the_six_native_job_types() {
    assert_eq!(
        oi::LAWYER_CLASSES,
        [
            (0x19, 0x29),
            (0x1A, 0x26),
            (0x1B, 0x27),
            (0x1C, 0x28),
            (0x1D, 0x2B),
            (0x1E, 0x2A)
        ]
    );
}

#[test]
fn native_single_tile_bitmap_uses_msb_first_row_major_bits() {
    assert_eq!(tile_bitmap_bytes(8, 1, 0, 0), [0x80]);
    assert_eq!(tile_bitmap_bytes(8, 1, 3, 0), [0x10]);
    assert_eq!(tile_bitmap_bytes(8, 1, 7, 0), [0x01]);
}

#[test]
fn hit_case_selects_the_first_lieutenant_with_weapon_stock() {
    let lieutenants = [ObjId(1), ObjId(2), ObjId(3)];
    assert_eq!(
        hit_lieutenant(&lieutenants, |id| id == ObjId(2) || id == ObjId(3)),
        ObjId(2)
    );
    assert_eq!(hit_lieutenant(&lieutenants, |_| false), ObjId(1));
}

#[test]
fn accountant_and_sale_rows_match_their_native_fields() {
    assert_eq!(oi::AUDIT_ORDER, 36);
    assert_eq!(oi::AUDIT_CLASS, 0x18);
    assert_eq!(buildings::sell_flags(0x100), 0x240);
    assert_eq!(buildings::sell_flags(0x40), 0x240);
}

#[test]
#[ignore = "private original-vs-port follow-up case; set HUMAN_ACTION, HUMAN_SAVE_FILE, HUMAN_SEED and HUMAN_OUT"]
fn run_one_action_and_the_following_week() {
    let action = std::env::var("HUMAN_ACTION").expect("HUMAN_ACTION");
    assert!(CASES.contains(&action.as_str()), "unknown case {action}");
    let g = game_dir();
    let path =
        PathBuf::from(std::env::var_os("HUMAN_SAVE_FILE").expect("private copied HUMAN_SAVE_FILE"));
    let bytes = std::fs::read(path).expect("read copied input save");
    let save = formats::save::parse(&bytes).expect("parse input save");
    let raw = save.raw.clone();
    let mut w = World::from_save(save, formats::tables::Tables::load(&g).expect("tables"))
        .after_game_load()
        .with_assets(assets(&g));
    let seed = u32::from_str_radix(
        std::env::var("HUMAN_SEED")
            .expect("original loader seed")
            .trim_start_matches("0x"),
        16,
    )
    .unwrap();
    w.rng = GameRng::new(seed);
    write_private_binding(&w, &action);
    apply(&mut w, &action);
    if let Some(path) = std::env::var_os("HUMAN_PRE_OUT") {
        let pre = w.game_save(raw.clone());
        let chunks = formats::save::write_chunks::chunks(&pre);
        let container = formats::save::write::container(&chunks);
        std::fs::write(path, container).expect("write pre-week port container");
    }
    let opts = WeekOptions {
        goods_ledgers: true,
        ..WeekOptions::default()
    };
    week::run_week(&mut w, &opts);
    let out = w.game_save(raw);
    let chunks = formats::save::write_chunks::chunks(&out);
    let packed = formats::save::write::write_packed(&chunks).expect("pack output save");
    std::fs::write(
        std::env::var_os("HUMAN_OUT").expect("private HUMAN_OUT"),
        packed,
    )
    .expect("write port save");
    println!("action row complete: {action}");
}
