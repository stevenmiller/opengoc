// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 68 g: the wider street-view draw audit. The original's street view draw chain runs in the emulator
//! (tools/ghidra_scripts/EmuCut.java with "items:<file>": 0x5C5400 -> 0x5C2B20 -> 0x5C7430 on a loaded save) and
//! its whole sorted item list (game `+0x2F14`) is compared with [`crate::street::collect`] on more saves than the
//! owner's Week 3.011 of run 68 d / f: the shipped saves and saves the port wrote in the middle of a week (vehicles,
//! trams and walkers mid-move), on views centred on the headquarters and on tiles with each kind of drawable thing.
//! Goldens: `tests/street_cut/<case>_items.txt`. A case skips when its save is not there (the shipped saves are
//! read from the install, not git). `RUN68G_DUMP=<dir>` writes the emulator's inputs per case (`<case>.bin`,
//! `<case>_views.txt`) and the port's own list (`<case>_port.txt`, the golden format).

use crate::street::{self, ItemKind, StreetView, Thing};
use crate::street_draw::StreetMap;

/// One audit case: a name (golden file stem), the save (relative to the repository) and the golden list.
struct Case {
    name: &'static str,
    save: &'static str,
    gold: &'static str,
}

/// The audit cases (run 68 g): the shipped saves, port-written mid-week saves (`@N`: N ticks; `@1xxxxx`: a weekly
/// turn first) and the projectile throws (`@!N`, [`throw_at_buildings`]).
const CASES: &[Case] = &[
    Case {
        name: "week25",
        save: "re/original/Saved Games/Week 25.011",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25.txt")),
    },
    Case {
        name: "week26",
        save: "re/original/Saved Games/Week 26.012",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week26.txt")),
    },
    Case {
        name: "sadasd",
        save: "re/original/Saved Games/sadasd.01",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_sadasd.txt")),
    },
    Case {
        name: "tutorial3",
        save: "re/original/Tutorials/Tutorial3.dat",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_tutorial3.txt")),
    },
    Case {
        name: "week25_t1500",
        save: "re/original/Saved Games/Week 25.011@1500",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_t1500.txt")),
    },
    Case {
        name: "week25_w1t1000",
        save: "re/original/Saved Games/Week 25.011@101000",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_w1t1000.txt")),
    },
    Case {
        name: "scene1_t800",
        save: "re/original/Scenarios/Scene1.dat@800",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_scene1_t800.txt")),
    },
    Case {
        name: "week25_throw40",
        save: "re/original/Saved Games/Week 25.011@!40",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_throw40.txt")),
    },
    Case {
        name: "week25_throw120",
        save: "re/original/Saved Games/Week 25.011@!120",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_throw120.txt")),
    },
    // run 69 a: a puff (chunk 19 type 7) in the save (Week 25.011 + one week + 7310 ticks), one made in play (+ 7300
    // ticks, then 6 emulated `Game_tick`s: the puff of tick 7304), the body lists and rubble made in play (the throws,
    // 60 ticks, saved, then 90 emulated ticks: 12 bodies, 4 of them on street tile (27, 14)), and Week 25.011 at
    // 640 x 480 (street view client 632 x 431)
    Case {
        name: "week25_w1t7310",
        save: "re/original/Saved Games/Week 25.011@107310",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_w1t7310.txt")),
    },
    Case {
        name: "week25_w1t7300_k6",
        save: "re/original/Saved Games/Week 25.011@107300+6",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_w1t7300_k6.txt")),
    },
    Case {
        name: "week25_throw60_k90",
        save: "re/original/Saved Games/Week 25.011@!60+90",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_throw60_k90.txt")),
    },
    Case {
        name: "week25_640",
        save: "re/original/Saved Games/Week 25.011",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_640.txt")),
    },
    Case {
        name: "week3_t600",
        save: "re/notes/owner_reports/2026-11-11/Week 3.011@600",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week3_t600.txt")),
    },
];

/// The audit views of a save, "sx sy w h flip +0x2534 +0x984 main" (EmuCut's view line): the street view client at
/// 800 x 600 (792 x 551) in the game's start state (B on, Remove Buildings off), normal and flipped, centred on the
/// player's headquarters, on the tile with the most drawable objects within a view's reach and on the first object
/// of each drawable kind (vehicle, tram / train, projectile, bird, map-marker effect, puff, rubble made in play);
/// normal only on the first body and on the first tile with an overlay location.
fn audit_views(
    s: &crate::session::Session,
    sm: &StreetMap,
    objs: &street::Objects,
    (vw, vh): (i32, i32),
) -> Vec<[i32; 8]> {
    let w = &s.world;
    let p = &sim::week::gang_data(w, s.player()).pos_2d0;
    let hq = (street::map_units(p.x, p.f_4), street::map_units(p.y, p.f_5));
    let at = |x: i16, y: i16| (i32::from(x) * 0x60 + 0x30, i32::from(y) * 0x60 + 0x30);
    let mut centres = vec![(hq, true)];
    // the busiest tile: the most drawable objects within 4 tiles
    let mut count: std::collections::HashMap<(i16, i16), usize> = Default::default();
    for (&(x, y), v) in &objs.by_tile {
        for dx in -4..=4 {
            for dy in -4..=4 {
                *count.entry((x + dx, y + dy)).or_default() += v.len();
            }
        }
    }
    if let Some((&(x, y), _)) = count
        .iter()
        .max_by_key(|(k, v)| (**v, std::cmp::Reverse(**k)))
    {
        centres.push((at(x, y), true));
    }
    let kinds: [&dyn Fn(&street::Drawable) -> bool; 7] = [
        &|d| matches!(d.class, 8 | 0xB..=0xE),
        &|d| matches!(d.class, 9 | 0xA),
        &|d| d.class == 5,
        &|d| d.class == 6,
        &|d| d.class == 4,
        &|d| matches!(d.thing, Thing::Sub(_, _, k) if k & 0xC000 == 0x4000),
        &|d| matches!(d.thing, Thing::Sub(x, y, k) if k & 0xC000 == 0 && w.tile_people.sub_stamp(x, y, k as usize, usize::MAX).is_some()),
    ];
    for f in kinds {
        let mut listed: Vec<u32> = objs.by_tile.values().flatten().copied().collect();
        listed.sort_unstable();
        // the class-4 effects by their effect index (run 68 h: they are now among the tile lists by join stamp, no
        // longer appended after everything; the views stay those of the goldens)
        let effect = |d: &street::Drawable| match d.thing {
            Thing::Sub(_, _, k) if d.class == 4 && k & 0x8000 != 0 => u32::from(k & 0x7FFF),
            _ => u32::MAX,
        };
        let mut found: Vec<&street::Drawable> = listed.iter().map(|&i| &objs.all[i as usize]).filter(|d| f(d)).collect();
        found.sort_by_key(|d| effect(d));
        if let Some(d) = found.first() {
            centres.push((at(d.x, d.y), true));
        }
    }
    // the first body on a street tile (only street tiles draw their body list, 0x5C2C30), else the first body
    let mut bodies: Vec<&(i16, i16)> = objs.bodies.keys().collect();
    let street_tile = |&(x, y): &(i16, i16)| sm.tiles.get(w, x.into(), y.into()).is_some_and(|t| t.kind == 0);
    bodies.sort_unstable_by_key(|k| (!street_tile(k), **k));
    if let Some(&&(x, y)) = bodies.first() {
        centres.push((at(x, y), false));
    }
    'o: for y in 0..sm.map.blocks_h * 5 {
        for x in 0..sm.map.blocks_w * 5 {
            if sm.tiles.get(w, x, y).is_some_and(|t| t.b6 != -1) {
                centres.push((at(x as i16, y as i16), false));
                break 'o;
            }
        }
    }
    let mut out: Vec<[i32; 8]> = Vec::new();
    for ((cx, cy), both) in centres {
        for flip in [false, true] {
            if flip && !both {
                continue;
            }
            let mut v = StreetView {
                sx: 0,
                sy: 0,
                w: vw,
                h: vh,
                flip,
            };
            v.centre_on(cx, cy, w);
            let line = [v.sx, v.sy, v.w, v.h, flip as i32, 1, 1, 1];
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// The street view client of a case: 792 x 551 (800 x 600), or 632 x 431 (640 x 480, run 69 a) for a case named
/// "..._640".
fn client(name: &str) -> (i32, i32) {
    if name.ends_with("_640") {
        (632, 431)
    } else {
        (792, 551)
    }
}

/// The `EmuMarker.java` spec of a case (run 69 a): the ticks after the load ("+K" of the save spec, whole
/// `Game_tick` 0x663EF0 runs), then its "street" drawing of the views (`<dir>/<name>_views.txt`) into
/// `<dir>/<name>_emu.txt` (and `.cut`), at 640 x 480 for a "_640" case.
fn marker_spec(name: &str, save: &str, dir: &std::path::Path) -> String {
    let after = match save.rsplit_once('+') {
        Some((_, k)) if k.chars().all(|c| c.is_ascii_digit()) => k.parse::<u32>().unwrap(),
        _ => 0,
    };
    let mut out = String::from("case street
");
    for _ in 0..after {
        out += "pre 663ef0 g
";
    }
    let d = dir.display();
    let screen = if name.ends_with("_640") { " 640 480" } else { "" };
    out += &format!("street {d}/{name}_emu.txt {d}/{name}_views.txt{screen}
");
    out
}

/// The port's sorted item lists of `views` in the golden format (EmuCut "items:"): "view i n", then per item
/// "kind depth tx ty", object items with "o class x y subx suby +0xC +0x1C" (+0x1C only for the birds, class 6;
/// "-" for the others, whose `+0x1C` the port does not keep).
fn port_items(
    s: &crate::session::Session,
    sm: &StreetMap,
    objs: &street::Objects,
    views: &[[i32; 8]],
) -> String {
    let mut out = String::new();
    for (vi, v) in views.iter().enumerate() {
        let items = street::collect(
            &s.world,
            &sm.tiles,
            objs,
            v[0],
            v[1] - 1,
            (v[2] >> 5) + 7,
            (v[3] >> 5) + 5,
            v[4] != 0,
        );
        out += &format!("view {vi} {}\n", items.len());
        for it in &items {
            out += &format!("{} {} {} {}", it.kind as i32, it.depth, it.tx, it.ty);
            if !matches!(
                it.kind,
                ItemKind::Building | ItemKind::Street | ItemKind::Overlay
            ) {
                let d = &objs.all[it.obj as usize];
                out += &format!(
                    " o {} {} {} {} {} {} ",
                    d.class, d.x, d.y, d.sub_x as i8, d.sub_y as i8, d.f0c as i16
                );
                out += &if d.class == 6 {
                    d.wobble.to_string()
                } else {
                    "-".into()
                };
            }
            out += "\n";
        }
    }
    out
}

/// The emulator's list with `+0x1C` dropped for the non-birds (as [`port_items`] writes it).
fn normalise(gold: &str) -> String {
    let mut out = String::new();
    for l in gold.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() == 12 && f[5] != "6" {
            out += &f[..11].join(" ");
            out += " -";
        } else {
            out += &f.join(" ");
        }
        out += "\n";
    }
    out
}

/// The save of case spec `save` ("path", "path@N" or "path@!N", see [`dump_audit_inputs`]; paths relative to the
/// repository or absolute): its file, written into `dir` first for the mid-week forms. `None` without the save.
fn prepare(
    name: &str,
    save: &str,
    dir: &std::path::Path,
) -> Option<(crate::session::Session, String)> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    // run 69 a: "<spec>+K": K ticks of the port after loading the save (the emulator runs K whole `Game_tick`s,
    // `EmuMarker.java` "pre 663ef0 g", before its "street" drawing): the body lists, rubble and puffs made in play
    let (save, after) = match save.rsplit_once('+') {
        Some((p, k)) if k.chars().all(|c| c.is_ascii_digit()) => (p, k.parse::<u32>().unwrap()),
        _ => (save, 0),
    };
    let path = if std::path::Path::new(save).is_absolute() {
        save.to_string()
    } else {
        format!("{root}{save}")
    };
    // "path@N": the save after N ticks of the port (N / 100000 weekly turns first), written by `save_out` and read
    // back (mid-week); "path@!N": with the projectiles of `throw_at_buildings` thrown first
    // run 69 d: "path@Ns": the player's hoods get marker counts before the save is written ([`select_hoods`])
    let (path, ticks, fight, sel) = match path.rsplit_once('@') {
        Some((p, n)) => (
            p.to_string(),
            n.trim_start_matches('!').trim_end_matches('s').parse::<u32>().unwrap(),
            n.starts_with('!'),
            n.ends_with('s'),
        ),
        None => (path, 0, false, false),
    };
    std::fs::metadata(&path).ok()?;
    let g = formats::GameDir::locate(&["--game-dir".into(), format!("{root}re/original")]).ok()?;
    let path = if ticks > 0 || fight {
        std::fs::create_dir_all(dir).unwrap();
        let out = dir
            .join(format!("{name}.011"))
            .to_string_lossy()
            .into_owned();
        write_mid_week(&g, &path, ticks, fight, sel, &out);
        out
    } else {
        path
    };
    let mut s = crate::session::Session::load(&g, &path).ok()?;
    for _ in 0..after {
        // no week end in these few ticks (the cases start mid-week)
        assert!(!s.tick(), "{name}: a week end in the ticks after the load");
    }
    Some((s, path))
}

/// `weeks` weekly turns as `--weeks` (each then hits the streets).
fn run_weeks(s: &mut crate::session::Session, weeks: u32) {
    for _ in 0..weeks {
        s.end_week();
        s.close_week_box();
        s.hit_the_streets();
    }
}

/// Week 25.011 only: gangster 0x1316 throws the projectiles of `sim/tests/combat_ticks_saves.rs` (molotovs,
/// dynamite and a kind-1 at five buildings, each from the nearest street tile, and a burning patch on the first of
/// those), so the saves taken some ticks later have projectiles in flight, fires, effects and rubble.
fn throw_at_buildings(s: &mut crate::session::Session) {
    use sim::behaviour::Pos;
    use sim::tick::projectile;
    let sm = StreetMap::new(&s.world);
    let shots = [
        (0u8, (176i16, 6i16)),
        (3, (102, 62)),
        (1, (191, 46)),
        (0, (181, 26)),
        (3, (27, 16)),
    ];
    // from the nearest street tile (left, above, right, below, up to 4 tiles), so the flight is drawn
    let street = |x: i16, y: i16| {
        sm.tiles
            .get(&s.world, x.into(), y.into())
            .is_some_and(|t| t.kind == 0)
    };
    let patches: Vec<(i16, i16)> = shots
        .iter()
        .map(|&(_, (x, y))| {
            (2..=4)
                .flat_map(|d| [(x - d, y), (x, y - d), (x + d, y), (x, y + d)])
                .find(|&(a, b)| street(a, b))
                .unwrap_or((x - 2, y))
        })
        .collect();
    let w = &mut s.world;
    let thrower = w
        .id_search_order()
        .into_iter()
        .find(|&o| w.obj(o).data.game_id() == Some(0x1316))
        .unwrap();
    let sin = s.tick.sin.clone();
    for (&(kind, (x, y)), &from) in shots.iter().zip(&patches) {
        let pr = projectile::setup(
            kind,
            Pos {
                x: from.0,
                y: from.1,
                sx: 48,
                sy: 48,
            },
            Some(Pos {
                x,
                y,
                sx: 48,
                sy: 48,
            }),
            Some(thrower),
            1,
            &sin,
            &|_, _, _| 8,
            &mut w.rng,
        );
        projectile::spawn(w, pr);
    }
    // a burning patch (kind 2, no target) on the first street tile
    let at = patches[0];
    let pr = projectile::setup(
        2,
        Pos {
            x: at.0,
            y: at.1,
            sx: 48,
            sy: 48,
        },
        None,
        Some(thrower),
        0,
        &sin,
        &|_, _, _| 8,
        &mut w.rng,
    );
    projectile::spawn(w, pr);
}

/// Loads `save`, runs `ticks / 100000` weeks (as `--weeks`), then `ticks` ticks of the port (as `--ticks`) and writes the world to `out` (`--save-out`).
fn write_mid_week(g: &formats::GameDir, save: &str, ticks: u32, fight: bool, sel: bool, out: &str) {
    let mut s = crate::session::Session::load(g, save).unwrap();
    if fight {
        throw_at_buildings(&mut s);
    }
    run_weeks(&mut s, ticks / 100_000);
    for _ in 0..ticks % 100_000 {
        if s.tick() {
            s.close_week_box();
            s.hit_the_streets();
        }
    }
    if sel {
        let p = s.player();
        select_hoods(&mut s.world, p);
    }
    crate::save_out::write(&mut s, out).unwrap();
}

/// Run 69 d: the street selection's marker counts (`+0x84` bits 12..16, bit 17 the direction) on every live hood
/// (0x1A..0x1F) of the player's gang, the k-th (id order) with count k % 6 + 1 and direction k & 1, so the
/// drawings show every frame of the count animation and step it both ways.
fn select_hoods(w: &mut sim::world::World, player: usize) {
    let gang = sim::week::gang_data(w, player).gang_index;
    let mut k = 0u32;
    for id in w.id_search_order() {
        if w.is_removed(id) || w.obj(id).data.life_state().unwrap_or(0) != 0 {
            continue;
        }
        let Some(e) = w.obj(id).data.entity() else { continue };
        if !(0x1A..=0x1F).contains(&e.kind) {
            continue;
        }
        let Some(h) = sim::tick::people::hood_base_mut(&mut w.obj_mut(id).data) else { continue };
        if (h.flags & 0x1F) as u8 != gang {
            continue;
        }
        h.flags = h.flags & !0x3F000 | (k % 6 + 1) << 12 | (k & 1) << 17;
        k += 1;
    }
}

/// Writes the emulator inputs and the port's lists of every case whose save is there (`RUN68G_DUMP=<dir>`; extra
/// cases from `RUN68G_SAVES="name=path;..."`, paths relative to the repository or absolute).
#[test]
fn dump_audit_inputs() {
    let Some(dir) = std::env::var_os("RUN68G_DUMP") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let extra = std::env::var("RUN68G_SAVES").unwrap_or_default();
    let mut cases: Vec<(String, String)> = CASES
        .iter()
        .map(|c| (c.name.to_string(), c.save.to_string()))
        .collect();
    for e in extra.split(';').filter(|e| !e.is_empty()) {
        let (n, p) = e.split_once('=').unwrap();
        cases.push((n.into(), p.into()));
    }
    for (name, save) in cases {
        let Some((mut s, path)) = prepare(&name, &save, &dir) else {
            eprintln!("{name}: no save {save}");
            continue;
        };
        let bytes = std::fs::read(&path).unwrap();
        let sm = StreetMap::new(&s.world);
        let objs = street::objects_by_tile(&s.world, &sm.map);
        let views = audit_views(&s, &sm, &objs, client(&name));
        std::fs::write(
            dir.join(format!("{name}.bin")),
            formats::pack::unpack(&bytes).unwrap(),
        )
        .unwrap();
        let spec: String = views
            .iter()
            .map(|v| {
                v.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
                    + "\n"
            })
            .collect();
        std::fs::write(dir.join(format!("{name}_views.txt")), spec).unwrap();
        std::fs::write(dir.join(format!("{name}_marker.spec")), marker_spec(&name, &save, &dir)).unwrap();
        std::fs::write(
            dir.join(format!("{name}_port.txt")),
            port_items(&s, &sm, &objs, &views),
        )
        .unwrap();
        // run 69 d: the marker views and the port's marker list (EmuMarker "street" with them writes `.mark`)
        let mviews = marker_views(&s, &sm, &objs, client(&name));
        let spec: String = mviews.iter().map(|v| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ") + "
").collect();
        std::fs::write(dir.join(format!("{name}_mviews.txt")), spec).unwrap();
        if let Some(m) = port_marks(&mut s, &sm, &mviews) {
            std::fs::write(dir.join(format!("{name}_portmarks.txt")), m).unwrap();
        }
    }
}

/// The port's sorted item lists equal the original's (EmuCut "items:") on every audit case and view.
#[test]
fn items_match_original_emulator_audit() {
    for c in CASES {
        let tmp = std::env::temp_dir().join(format!("gx_run68g_{}", std::process::id()));
        let Some((s, _)) = prepare(c.name, c.save, &tmp) else {
            continue;
        };
        let _ = std::fs::remove_dir_all(&tmp);
        let sm = StreetMap::new(&s.world);
        let objs = street::objects_by_tile(&s.world, &sm.map);
        let views = audit_views(&s, &sm, &objs, client(c.name));
        let got = port_items(&s, &sm, &objs, &views);
        let want = normalise(c.gold);
        for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
            assert_eq!(g, w, "{}: line {}", c.name, i + 1);
        }
        assert_eq!(
            got.lines().count(),
            want.lines().count(),
            "{}: lines",
            c.name
        );
    }
}

/// `RUN68G_SCAN="path@N"`: prints the ticks (up to N) at which the port's world has projectiles (class 5), puffs,
/// map-marker effects or rubble made in play on the map (to pick mid-week saves for the audit); every 1000 ticks the
/// drawable classes and the objects listed on another tile than their position (the bird leaders after
/// `sim::tick::run` `birds_step`, which runs after the tick's `sync_all_tiles`).
#[test]
fn scan_for_kinds() {
    let Ok(spec) = std::env::var("RUN68G_SCAN") else {
        return;
    };
    let (path, n) = spec.rsplit_once('@').unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let g = formats::GameDir::locate(&["--game-dir".into(), format!("{root}re/original")]).unwrap();
    let path = if std::path::Path::new(path).is_absolute() {
        path.to_string()
    } else {
        format!("{root}{path}")
    };
    let mut s = crate::session::Session::load(&g, &path).unwrap();
    let sm = StreetMap::new(&s.world);
    // run 69 a: "path@!N" throws the projectiles of `throw_at_buildings` first
    if n.starts_with('!') {
        throw_at_buildings(&mut s);
    }
    let n = n.trim_start_matches('!').parse::<u32>().unwrap();
    run_weeks(&mut s, n / 100_000);
    for t in 1..=n % 100_000 {
        if s.tick() {
            s.close_week_box();
            s.hit_the_streets();
        }
        if t % 10 != 0 {
            continue;
        }
        let objs = street::objects_by_tile(&s.world, &sm.map);
        let listed = || {
            objs.by_tile
                .values()
                .flatten()
                .map(|&i| &objs.all[i as usize])
        };
        let proj = listed().filter(|d| d.class == 5).count();
        let puffs = listed()
            .filter(|d| matches!(d.thing, Thing::Sub(_, _, k) if k & 0xC000 == 0x4000))
            .count();
        let eff = listed().filter(|d| d.class == 4).count();
        let rubble = s.world.tile_people.sub_tiles().count();
        let bodies: usize = objs.bodies.values().map(|v| v.len()).sum();
        if t % 1000 == 0 {
            let mut h = std::collections::BTreeMap::new();
            for d in listed() {
                *h.entry(d.class).or_insert(0) += 1;
            }
            eprintln!("tick {t}: classes {h:?} objects {}", s.world.objects.len());
            // bird leaders listed on another tile than their position (drawn by neither tile)
            let stale: Vec<_> = s
                .world
                .lists
                .junctions
                .iter()
                .filter_map(|&id| {
                    let p = &s.world.obj(id).data.entity()?.pos;
                    let at = s.world.tile_people.tile_of(id)?;
                    (at != (p.x, p.y)).then_some((id.0, at, (p.x, p.y)))
                })
                .collect();
            let drawn = objs
                .by_tile
                .iter()
                .flat_map(|(&k, v)| v.iter().map(move |&i| (k, i)))
                .filter(|&(k, i)| {
                    let d = &objs.all[i as usize];
                    d.class == 6 && (d.x, d.y) == k
                })
                .count();
            let mut other = std::collections::BTreeMap::new();
            for (&k, v) in &objs.by_tile {
                for &i in v {
                    let d = &objs.all[i as usize];
                    if (d.x, d.y) != k {
                        *other.entry(d.class).or_insert(0) += 1;
                    }
                }
            }
            eprintln!("  listed off their position by class: {other:?}");
            eprintln!("  birds: {} leaders, {} listed elsewhere, {} bird drawables on their own tile; e.g. {:?}", s.world.lists.junctions.len(), stale.len(), drawn, stale.first());
        }
        if proj + puffs + eff + rubble + bodies > 0 {
            eprintln!("tick {t}: projectiles {proj} puffs {puffs} effects {eff} rubble tiles {rubble} bodies {bodies}");
            // run 69 a: the body tiles and their tile kind (0 = street: only there the body list is drawn)
            let mut bt: Vec<_> = objs
                .bodies
                .iter()
                .map(|(&(x, y), v)| (x, y, v.len(), sm.tiles.get(&s.world, x.into(), y.into()).map(|t| t.kind)))
                .collect();
            bt.sort_unstable();
            if !bt.is_empty() {
                eprintln!("  body tiles (x, y, n, kind): {bt:?}");
            }
        }
    }
}


/// Run 69 a: the cut-away at 640 x 480, where the original sets `+0x2538` / `+0x253C` = 35 / 35 (0x72BD40..: `cmp
/// [0x7C0028], 0x280`): EmuMarker.java "street" with the screen 640 x 480 on Week 25.011's audit views (client 632 x
/// 431, golden `audit_week25_640_cut.txt`, its "rect" and "t" lines as EmuCut.java's): the rectangle `+0x2EE8..+0x2F04`
/// equals [`crate::street_draw::CutRect::of`] with the port's percentages for that client
/// ([`crate::street_ui::cut_pct`]) and every drawn tile's cut equals [`crate::street_draw::tile_cut`].
#[test]
fn cut_at_640_matches_original_emulator() {
    use crate::street_draw::{tile_cut, CutRect, DrawOpts};
    let tmp = std::env::temp_dir().join(format!("gx_run69a_{}", std::process::id()));
    let Some((s, _)) = prepare("week25_640", "re/original/Saved Games/Week 25.011", &tmp) else {
        return;
    };
    let sm = StreetMap::new(&s.world);
    let objs = street::objects_by_tile(&s.world, &sm.map);
    let views = audit_views(&s, &sm, &objs, client("week25_640"));
    let pct = crate::street_ui::cut_pct(client("week25_640").0);
    assert_eq!(pct, (35, 35));
    let (mut vi, mut opts, mut tiles, mut cut) = (0usize, DrawOpts::default(), 0, 0);
    let view = |v: &[i32; 8]| StreetView { sx: v[0], sy: v[1], w: v[2], h: v[3], flip: v[4] != 0 };
    for l in include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/audit_week25_640_cut.txt")).lines() {
        let f: Vec<i64> = l.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
        match l.split_whitespace().next() {
            Some("view") => {
                vi = f[0] as usize;
                let v = views[vi];
                assert_eq!(&f[1..9], &v.map(i64::from)[..], "view {vi}: spec");
                opts = DrawOpts {
                    cut: v[5] != 0,
                    rect: (v[6] != 0).then(|| CutRect::of(&view(&v), v[7] != 0, pct)),
                    ..DrawOpts::default()
                };
            }
            Some("rect") => {
                let r = CutRect::of(&view(&views[vi]), views[vi][7] != 0, pct).r;
                assert_eq!(&f[..8], &r.map(i64::from)[..], "view {vi}: rectangle");
            }
            Some("t") => {
                let (x, y, n) = (f[0] as i32, f[1] as i32, f[5] as usize);
                let t = sm.tiles.get(&s.world, x, y).unwrap();
                let emu: Vec<u16> = f[6..6 + n].iter().map(|&p| p as u16).collect();
                let want = (f[2] != 0).then(|| (f[6 + n] as usize, emu));
                assert_eq!(tile_cut(&s.world, &t, x, y, &opts), want, "view {vi} tile {x},{y}");
                tiles += 1;
                cut += usize::from(f[2] != 0);
            }
            _ => {}
        }
    }
    assert!(tiles > 1000 && cut > 100, "{tiles} tiles, {cut} cut");
}

/// Run 69 a: `StreetDraw_tile_objects` 0x5C2C30 walks a street tile's body list `+0x24` after its entity list `+0x20`
/// also when that list is empty (the port drew bodies only on a tile with a live-object list). Week 25.011 after the
/// throws and 90 ticks (the audit case `week25_throw60_k90`): with street tile (27, 14)'s entity list taken away its
/// four bodies are still drawn.
#[test]
fn bodies_drawn_without_an_entity_list() {
    let tmp = std::env::temp_dir().join(format!("gx_run69a_b_{}", std::process::id()));
    let Some((s, _)) = prepare("week25_throw60_k90", "re/original/Saved Games/Week 25.011@!60+90", &tmp) else {
        return;
    };
    let _ = std::fs::remove_dir_all(&tmp);
    let sm = StreetMap::new(&s.world);
    let mut objs = street::objects_by_tile(&s.world, &sm.map);
    let at = (27, 14);
    assert_eq!(objs.bodies.get(&at).map(|v| v.len()), Some(4));
    objs.by_tile.remove(&at);
    let mut v = StreetView { sx: 0, sy: 0, w: 792, h: 551, flip: false };
    v.centre_on(27 * 0x60 + 0x30, 14 * 0x60 + 0x30, &s.world);
    let items = street::collect(&s.world, &sm.tiles, &objs, v.sx, v.sy - 1, (v.w >> 5) + 7, (v.h >> 5) + 5, false);
    let n = items.iter().filter(|it| matches!(it.kind, ItemKind::Flat) && (it.tx, it.ty) == at).count();
    assert_eq!(n, 4);
}

/// Run 69 d: the port's marker sprites over heads (0x5C8F80 tail) of `views`, drawn one after another (each drawing
/// steps the `+0x84` counts, as the original's): "view i n", then per marker sprite in the original's call order
/// (items front to back) "m class x y subx suby sprite ax ay" (the object; the sprite of the vehicle / furniture
/// sprites; the anchor in view pixels the sprite is placed on, 0x5CBB00).
fn port_marks(s: &mut crate::session::Session, sm: &StreetMap, views: &[[i32; 8]]) -> Option<String> {
    use crate::street_draw::{apply_counters, draw, Canvas, DrawOpts};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let g = formats::GameDir::locate(&["--game-dir".into(), format!("{root}re/original")]).ok()?;
    let art = street::StreetArt::load(&g).ok()?;
    let opts = DrawOpts {
        player_gang: sim::week::gang_data(&s.world, s.player()).gang_index,
        colours: s.world.values.g_214.to_le_bytes(),
        ..DrawOpts::default()
    };
    let mut out = String::new();
    for (vi, v) in views.iter().enumerate() {
        let view = StreetView { sx: v[0], sy: v[1], w: v[2], h: v[3], flip: v[4] != 0 };
        let mut c = Canvas::new(v[2], v[3]);
        let (items, objs) = draw(&mut c, &art, &s.world, sm, &view, &opts);
        let mut m = c.marks.clone();
        m.sort_by_key(|e| e.0);
        out += &format!("view {vi} {}\n", m.len());
        for (i, sp, x, y) in m {
            let d = &objs.all[items[i as usize].obj as usize];
            out += &format!("m {} {} {} {} {} {sp} {x} {y}\n", d.class, d.x, d.y, d.sub_x as i8, d.sub_y as i8);
        }
        let counters = c.counters.clone();
        apply_counters(&mut s.world, &counters);
    }
    Some(out)
}

/// `RUN69D_SCAN=1`: per audit case, the marker sprites the port draws on its views (to pick cases with car
/// passengers' markers, anim-11 hoods and counts).
#[test]
fn scan_marks() {
    if std::env::var_os("RUN69D_SCAN").is_none() {
        return;
    }
    let extra = std::env::var("RUN68G_SAVES").unwrap_or_default();
    let mut cases: Vec<(String, String)> = CASES.iter().map(|c| (c.name.to_string(), c.save.to_string())).collect();
    for e in extra.split(';').filter(|e| !e.is_empty()) {
        let (n, p) = e.split_once('=').unwrap();
        cases.push((n.into(), p.into()));
    }
    for (name, save) in cases {
        let tmp = std::env::temp_dir().join(format!("gx_run69d_{}", std::process::id()));
        let Some((mut s, _)) = prepare(&name, &save, &tmp) else { continue };
        let _ = std::fs::remove_dir_all(&tmp);
        let sm = StreetMap::new(&s.world);
        let objs = street::objects_by_tile(&s.world, &sm.map);
        let views = marker_views(&s, &sm, &objs, client(&name));
        let cars = objs.all.iter().filter(|d| d.rider.is_some()).count();
        let a11 = objs.all.iter().filter(|d| d.order_mark && d.f84 & 0x80 == 0).count();
        let cnt = objs.all.iter().filter(|d| d.f84 & 0x1F000 != 0).count();
        let m = port_marks(&mut s, &sm, &views).unwrap_or_default();
        let mut by: std::collections::BTreeMap<String, usize> = Default::default();
        for l in m.lines().filter(|l| l.starts_with("m ")) {
            *by.entry(l.split(' ').nth(1).unwrap().to_string()).or_default() += 1;
        }
        let sprites: std::collections::BTreeSet<u32> = m.lines().filter(|l| l.starts_with("m ")).map(|l| l.split(' ').nth(6).unwrap().parse().unwrap()).collect();
        let own_a11 = objs.all.iter().filter(|d| (0x1A..=0x1F).contains(&d.class) && d.order_mark && d.f84 & 0x80 == 0 && (d.f84 & 0x1F) as u8 == sim::week::gang_data(&s.world, s.player()).gang_index).count();
        eprintln!("{name}: cars with a marker rider {cars}, anim-11 hoods {a11} (own {own_a11}), counted {cnt}; marks by class {by:?}; sprites {sprites:?}");
    }
}


/// Run 69 d: the views of a marker case: the audit views ([`audit_views`]), then (normal view only) centred on the
/// first drawable own hood with the anim-11 marker ([`crate::street::order_marker`], no tag bit 0x80), the first car
/// / truck with an own marker passenger and the first with another gang's (seen) one.
fn marker_views(s: &crate::session::Session, sm: &StreetMap, objs: &street::Objects, wh: (i32, i32)) -> Vec<[i32; 8]> {
    let mut out = audit_views(s, sm, objs, wh);
    let w = &s.world;
    let gang = sim::week::gang_data(w, s.player()).gang_index;
    let mut listed: Vec<u32> = objs.by_tile.values().flatten().copied().collect();
    listed.sort_unstable();
    let own = |f84: u32| (f84 & 0x1F) as u8 == gang;
    let kinds: [&dyn Fn(&street::Drawable) -> bool; 3] = [
        &|d| (0x1A..=0x1F).contains(&d.class) && d.life() == 0 && own(d.f84) && d.f84 & 0x80 == 0 && d.order_mark,
        &|d| d.rider.is_some_and(|r| own(r.f84)),
        &|d| d.rider.is_some_and(|r| !own(r.f84) && r.seen[usize::from(gang)] != 0),
    ];
    for f in kinds {
        let Some(d) = listed.iter().map(|&i| &objs.all[i as usize]).find(|d| f(d)) else { continue };
        let mut v = StreetView { sx: 0, sy: 0, w: wh.0, h: wh.1, flip: false };
        v.centre_on(i32::from(d.x) * 0x60 + 0x30, i32::from(d.y) * 0x60 + 0x30, w);
        let line = [v.sx, v.sy, v.w, v.h, 0, 1, 1, 1];
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

/// Run 69 d: the marker cases (goldens `tests/street_cut/marks_<case>.txt` = EmuMarker.java "street" `.mark` on the
/// case's save with [`marker_views`]): "@Ns" saves carry marker counts on the player's hoods ([`select_hoods`]).
const MARK_CASES: &[Case] = &[
    Case {
        name: "week25_w1t7310",
        save: "re/original/Saved Games/Week 25.011@107310",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/marks_week25_w1t7310.txt")),
    },
    Case {
        name: "week25_w1t1000s",
        save: "re/original/Saved Games/Week 25.011@101000s",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/marks_week25_w1t1000s.txt")),
    },
    Case {
        name: "week25_w1t7310s",
        save: "re/original/Saved Games/Week 25.011@107310s",
        gold: include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/street_cut/marks_week25_w1t7310s.txt")),
    },
];

/// Run 69 d: the markers over heads (0x5C8F80 tail: the choice of animation / frame, the cars' passenger markers,
/// anim 10 / 11, the count animation over successive drawings) and their anchors equal the original's on every
/// marker case and view.
#[test]
fn marks_match_original_emulator() {
    for c in MARK_CASES {
        let tmp = std::env::temp_dir().join(format!("gx_run69d_{}_{}", c.name, std::process::id()));
        let Some((mut s, _)) = prepare(c.name, c.save, &tmp) else {
            continue;
        };
        let _ = std::fs::remove_dir_all(&tmp);
        let sm = StreetMap::new(&s.world);
        let objs = street::objects_by_tile(&s.world, &sm.map);
        let views = marker_views(&s, &sm, &objs, client(c.name));
        let Some(got) = port_marks(&mut s, &sm, &views) else { continue };
        let want: Vec<&str> = c.gold.lines().map(|l| l.trim_end()).collect();
        assert!(want.iter().filter(|l| l.starts_with("m ")).count() > 20, "{}: golden too small", c.name);
        for (i, (g, w)) in got.lines().zip(&want).enumerate() {
            assert_eq!(g, *w, "{}: line {}", c.name, i + 1);
        }
        assert_eq!(got.lines().count(), want.len(), "{}: lines", c.name);
    }
}
