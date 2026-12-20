// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless counter for the "player gang, bombing campaign, no police trial" report (docs/status/player-trials.md).
//! Ignored test; it only reads the install and writes TSV-like lines to stdout. A new game; each week the player's
//! lieutenants are given orders on rival buildings (the organiser's Orders page, `sim::order_issue`), the week is
//! played with the real tick loop, and what the police and the courts do with the player gang's crimes is logged.
//!
//! ```text
//! PT_SEED   = city seed (1)            PT_WEEKS = weeks (14)        PT_BUGS = fixed | original (fixed)
//! PT_ORDERS = order kinds, comma list  (25 bomb; 27 smash up; 28 torch; 24 assault; 26 kill; 18 extort; 19 intimidate)
//! PT_MEN    = men per order (0 = the crime.txt default)   PT_RADIUS = blocks around the target of an area order (1)
//! PT_TARGETS = building targets of a raid (21): rival (default, the rivals' buildings) | legal (any kind 3 / 9 business,
//!              nearest to the HQ first) | bank (a legal business whose name phrase says bank) | any (every building)
//!              (docs/status/raid-events.md; also logs PTTARGET, PTFBI, PTLEGAL, PTRAIDMONEY)
//! PT_KEEP / PT_ONLY = switch lists (as trials_check)     PT_WITNESS_MIN = override the witness threshold
//! cargo test --release -p game --bin game player_trials -- --ignored --nocapture
//! ```
#[cfg(test)]
mod tests {
    use crate::{fixes::FixSet, session::Session};
    use formats::GameDir;
    use sim::world::{ObjData, ObjId, World};
    use std::collections::{BTreeMap, BTreeSet};

    fn kind_at(w: &World, x: i32, y: i32) -> i32 {
        let c = &w.game.city;
        let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
        if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
            return -1;
        }
        c.blocks[((y / 5) * bw + x / 5) as usize].tiles.get(((y % 5) * 5 + x % 5) as usize).map_or(-1, |t| i32::from(t.kind))
    }

    /// The controller entry of the building tile (x, y): (has a tile-link entry, controller's class id, controller's gang bits).
    fn tile_ctrl(w: &World, x: i32, y: i32) -> (bool, Option<u8>, Option<u8>) {
        let c = &w.game.city;
        let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
        if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
            return (false, None, None);
        }
        let (bi, k) = (((y / 5) * bw + x / 5) as usize, ((y % 5) * 5 + x % 5) as usize);
        let (bi, k) = sim::tile_sale::virtual_tile(w, bi, k);
        match w.tile_links.find(bi, k) {
            None => (false, None, None),
            Some(l) => {
                let o = l.f_2c.obj();
                (true, o.and_then(|o| w.obj(o).class.type_id()), o.and_then(|o| w.obj(o).data.hood_base().map(|h| (h.flags & 0x1F) as u8)))
            }
        }
    }

    fn phrase(w: &World, x: i32, y: i32) -> String {
        sim::news::Ctx::new(w, None).building_phrase(x, y, 3)
    }

    fn gang_of(w: &World, p: ObjId) -> u8 {
        w.obj(p).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8)
    }

    #[derive(Default, Clone)]
    struct Ev {
        kind: u8,
        week: u32,
        gang: u8,
        perps: usize,
        max_wit: usize,
        state: u8,
        det_week: Option<u32>,
        samples: u32,
        at_station: u32,
        max_dist: i32,
        kinds_seen: BTreeSet<i32>,
        states: Vec<(u32, u8)>,
        detected_pos: Vec<(i32, i32)>,
        perp_desc: String,
    }

    /// All live police events: id -> (type, state, first perpetrator's gang, perpetrators, witnesses, weeks left, evidence, investigator).
    #[allow(clippy::type_complexity)]
    fn police_events(w: &World) -> Vec<(u32, u8, u8, u8, usize, usize, u8, u32, Option<ObjId>)> {
        let mut v = Vec::new();
        let Some(owner) = w.lists.t21 else { return v };
        for &e in w.obj(owner).child_list("events") {
            if w.is_removed(e) {
                continue;
            }
            let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
            let perps = sim::court_week::linked(w, e, "+0x10");
            let g = perps.first().map_or(0xF, |&p| gang_of(w, p));
            let wit = sim::court_week::linked(w, e, "+0x1C").len();
            let inv = sim::court_week::linked(w, e, "+0x2C").first().copied();
            v.push((d.event_id, d.crime_type, d.bits_14a & 0x1F, g, perps.len(), wit, d.weeks_left, d.evidence, inv));
        }
        v
    }

    fn custody(w: &World) -> Vec<ObjId> {
        w.lists.t21.map(|o| sim::police_week::custody_list(w, o, false)).unwrap_or_default()
    }

    /// Hoods of gang `g`: (count, wanted 0x40, arrested 0x80, max suspicion, sum suspicion).
    fn hoods(w: &World, g: u8) -> (u32, u32, u32, u16, u32) {
        let mut r = (0, 0, 0, 0u16, 0u32);
        for o in &w.objects {
            let Some(h) = o.data.hood_base() else { continue };
            if (h.flags & 0x1F) as u8 != g || !matches!(o.data.life_state(), Some(0) | None) {
                continue;
            }
            if !matches!(o.class.type_id(), Some(0x1A..=0x1F)) {
                continue;
            }
            r.0 += 1;
            r.1 += u32::from(h.flags & 0x40 != 0);
            r.2 += u32::from(h.flags & 0x80 != 0);
            r.3 = r.3.max(h.suspicion);
            r.4 += u32::from(h.suspicion);
        }
        r
    }

    /// Every live hood-type object with game id `gid`: class, gang bits, wanted / arrested, loyalty, in the police custody, in the jail list.
    fn describe_hood(w: &World, gid: u32) -> String {
        let jail: BTreeSet<ObjId> = w.lists.mixed_b.iter().copied().collect();
        let cust = custody(w);
        let mut v = Vec::new();
        for (i, o) in w.objects.iter().enumerate() {
            let Some(h) = o.data.hood_base() else { continue };
            if o.data.game_id() != Some(gid) || !matches!(o.class.type_id(), Some(0x1A..=0x1F)) {
                continue;
            }
            let id = ObjId(i as u32);
            v.push(format!(
                "{:?}(life {:?}) gang={:#x} wanted={} arrested={} loyalty={} susp={} custody={} jail={}",
                o.class, o.data.life_state(), h.flags & 0x1F, h.flags & 0x40 != 0, h.flags & 0x80 != 0, h.loyalty, h.suspicion, cust.contains(&id), jail.contains(&id)
            ));
        }
        v.join(" | ")
    }

    fn arrested_set(w: &World, g: u8) -> BTreeSet<ObjId> {
        w.objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.data.hood_base().is_some_and(|h| h.flags & 0x80 != 0 && (h.flags & 0x1F) as u8 == g))
            .map(|(i, _)| ObjId(i as u32))
            .collect()
    }

    fn cases(w: &World) -> BTreeMap<(bool, u32), (u8, u8, u8)> {
        w.game.chunk16.iter().map(|e| ((e.b[2] != 0, e.v4), (e.b[0], e.b[1], e.b[3]))).collect()
    }

    /// Building tiles of the rival gangs (their property lists), nearest to the player's HQ first.
    fn rival_buildings(w: &World, me: usize) -> Vec<(u16, u16, u8)> {
        let hq = match &w.obj(w.gangs[me].boss).data {
            ObjData::Gang(p) => (i32::from(p.pos_2d0.x), i32::from(p.pos_2d0.y)),
            _ => (0, 0),
        };
        let mut v: Vec<(i32, u16, u16, u8)> = Vec::new();
        for (i, s) in w.gangs.iter().enumerate() {
            if i == me {
                continue;
            }
            let t = &s.tiles;
            for l in [&t.tiles_1dc, &t.tiles_1fc, &t.tiles_23c, &t.tiles_25c] {
                for p in l {
                    let k = kind_at(w, i32::from(p[0]), i32::from(p[1]));
                    if (1..=10).contains(&k) {
                        v.push(((i32::from(p[0]) - hq.0).abs() + (i32::from(p[1]) - hq.1).abs(), p[0], p[1], k as u8));
                    }
                }
            }
        }
        v.sort();
        v.dedup_by_key(|x| (x.1, x.2));
        v.into_iter().map(|x| (x.1, x.2, x.3)).collect()
    }

    /// `PT_SAVE` = a saved game of the install, `PT_TICKS` = ticks (default 12000): the police's investigating
    /// detectives (list `+0x158`, `type12.2`) at the start and every 1000 ticks: how many stand away from the station.
    #[test]
    #[ignore]
    fn detectives_on_save() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let name = std::env::var("PT_SAVE").unwrap_or_else(|_| "Week 11.011".into());
        let ticks: u32 = std::env::var("PT_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(12000);
        let mut s = Session::load(&g, &name).expect("load");
        s.close_week_box();
        s.hit_the_streets();
        let station = match s.world.lists.t21.map(|o| &s.world.obj(o).data) {
            Some(ObjData::T21(p)) => (i32::from(p.pos.x), i32::from(p.pos.y)),
            _ => (-1, -1),
        };
        let report = |s: &Session, t: u32| {
            let w = &s.world;
            let Some(police) = w.lists.t21 else { return };
            let dets = w.obj(police).child_list("type12.2").to_vec();
            let (mut away, mut orders_done, mut with_event) = (0, 0, 0);
            let mut spots = Vec::new();
            for &d in &dets {
                let en = w.obj(d).data.entity().unwrap();
                let dist = (i32::from(en.pos.x) - station.0).abs().max((i32::from(en.pos.y) - station.1).abs());
                if dist > 3 {
                    away += 1;
                    spots.push((en.pos.x, en.pos.y));
                }
                if let ObjData::T12(t12) = &w.obj(d).data {
                    if let Some(r) = t12.base.base.base.route.as_ref() {
                        orders_done += u32::from(r.head.f_10 == 0x21 && sim::tick::people::order_flags(&r.head) & 1 != 0);
                    }
                }
                with_event += u32::from(!sim::court_week::linked(w, d, "+0xC0").is_empty());
            }
            println!("PTSAVE\t{name}\ttick {t}\tinvestigating_detectives={}\twith_event={with_event}\taway_from_station={away}\tinvestigate_order_done_bit={orders_done}\taway_at={spots:?}", dets.len());
        };
        report(&s, 0);
        for t in 1..=ticks {
            if s.tick() {
                break;
            }
            if t % 1000 == 0 {
                report(&s, t);
            }
        }
    }

    /// Every crime event of the police and the F.B.I. as one sortable row: owner, type, state, tile, evidence, weeks left,
    /// perpetrators (game id, gang), witnesses (game ids), investigator's game id.
    fn event_rows(w: &World) -> Vec<String> {
        let mut rows = Vec::new();
        for (name, owner) in [("police", w.lists.t21), ("fbi", w.lists.t22)] {
            let Some(o) = owner else { continue };
            for &e in w.obj(o).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                let gids = |f: &str| {
                    let mut v: Vec<String> = sim::court_week::linked(w, e, f).iter().map(|&p| format!("{:x}/g{}", w.obj(p).data.game_id().unwrap_or(0), gang_of(w, p))).collect();
                    v.sort();
                    v.join(",")
                };
                rows.push(format!(
                    "{name} type={:#04x} state={} pos=({},{}) evidence={} weeks_left={} perps=[{}] witnesses=[{}] investigator=[{}]",
                    d.crime_type,
                    d.bits_14a & 0x1F,
                    d.pos.x,
                    d.pos.y,
                    d.evidence,
                    d.weeks_left,
                    gids("+0x10"),
                    gids("+0x1C"),
                    gids("+0x2C")
                ));
            }
        }
        rows.sort();
        rows
    }

    /// `PT_SAVE` = a saved game (defaults to the pre-raid fixture), `PT_TICKS` (default: the whole week): the crime events of the save,
    /// and of the port after the week, one row each, `PT_ROWS=1` lists them. With `PT_NATIVE` = a save written by the
    /// original (native oracle) the same listing of that save, and the rows that differ.
    #[test]
    #[ignore]
    fn raid_save() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let name = std::env::var("PT_SAVE").unwrap_or_else(|_| "raidbefore.02".into());
        let load = |n: &str| Session::load(&g, n).expect("load");
        let summary = |tag: &str, rows: &[String]| {
            let mut by: BTreeMap<String, u32> = BTreeMap::new();
            for r in rows {
                let key: Vec<&str> = r.split(' ').take(3).collect();
                *by.entry(key.join(" ")).or_default() += 1;
            }
            println!("RS_SUMMARY\t{tag}\trows={} {by:?}", rows.len());
            if std::env::var("PT_ROWS").is_ok() {
                for r in rows {
                    println!("RS_ROW\t{tag}\t{r}");
                }
            }
        };
        let before = event_rows(&load(&name).world);
        summary("input", &before);
        // the player's lieutenants' plans (order kind, target tile, the tile's controller class) of each file
        for (tag, file) in [("input", Some(name.clone())), ("native", std::env::var("PT_NATIVE").ok())] {
            let Some(file) = file else { continue };
            let s = load(&file);
            let me = s.player();
            let gang = s.world.gangs[me].boss;
            for &lt in s.world.obj(gang).child_list("t1f_a") {
                for l in sim::order_issue::plan_lines(&s.world, lt) {
                    let tc = if l.kind == 21 { format!("{:?} {:?}", tile_ctrl(&s.world, i32::from(l.x), i32::from(l.y)), phrase(&s.world, i32::from(l.x), i32::from(l.y))) } else { String::new() };
                    println!("RS_PLAN\t{tag}\tlt={:x} kind={} tile=({},{}) men={} {tc}", s.world.obj(lt).data.game_id().unwrap_or(0), l.kind, l.x, l.y, l.men);
                }
            }
        }
        // what a raid act leaves on the order's tile: the block's land value (-16) and the controller's hostility to the player's gang (+12)
        if let Some((px, py)) = std::env::var("PT_TILE").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.parse::<i32>().unwrap(), b.parse::<i32>().unwrap()))) {
            for (tag, file) in [("input", Some(name.clone())), ("native", std::env::var("PT_NATIVE").ok()), ("port", std::env::var("PT_PORT").ok())] {
                let Some(file) = file else { continue };
                let s = load(&file);
                let w = &s.world;
                let c = &w.game.city;
                let bi = ((py / 5) * c.blocks_w as i32 + px / 5) as usize;
                let (bw, k) = (c.blocks_w as i32, ((py % 5) * 5 + px % 5) as usize);
                let _ = bw;
                let ctrl = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
                let host = ctrl.and_then(|o| w.obj(o).data.actor().map(|a| (a.hostility.to_le_bytes()[0], a.fear.to_le_bytes()[0])));
                println!("RS_TILE\t{tag}\tblock_land_value={} controller_hostility_fear_to_gang0={host:?}", c.blocks[bi].b_68);
            }
        }
        // `PT_PORT` = a save the port wrote after the week (the week harness's `chain` with `WF_TICKS`): no run here
        if let Ok(port_file) = std::env::var("PT_PORT") {
            let port = event_rows(&load(&port_file).world);
            summary("port", &port);
            if let Ok(native) = std::env::var("PT_NATIVE") {
                let nat = event_rows(&load(&native).world);
                summary("native", &nat);
                println!("RS_DIFF\trows_equal={}", port == nat);
                let only_port: Vec<_> = port.iter().filter(|r| !nat.contains(r)).collect();
                let only_native: Vec<_> = nat.iter().filter(|r| !port.contains(r)).collect();
                println!("RS_DIFF\tonly_in_port={} only_in_native={}", only_port.len(), only_native.len());
            }
            return;
        }
        let mut s = load(&name);
        // the original's behaviour (no correction), as the week harness compares it; PT_FIXED=1 keeps the loaded session's switches
        if std::env::var("PT_FIXED").is_err() {
            let f = FixSet::original();
            s.opts = f.week_options();
            s.tick.opts = f.tick_options();
        }
        s.close_week_box();
        s.hit_the_streets();
        let ticks: u32 = std::env::var("PT_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(u32::MAX);
        let mut n = 0u32;
        loop {
            n += 1;
            if s.tick() || n >= ticks {
                break;
            }
        }
        // as the original does at the week's end: save the game (Week_fix_references), then read the save back
        let tmp = std::env::temp_dir().join(format!("raid_save_port_{}.sav", std::process::id()));
        std::fs::write(&tmp, crate::save_out::file_bytes(&mut s).expect("save")).expect("write");
        let port = event_rows(&load(tmp.to_str().unwrap()).world);
        let _ = std::fs::remove_file(&tmp);
        println!("RS_TICKS\t{n}");
        summary("port", &port);
        if let Ok(native) = std::env::var("PT_NATIVE") {
            let nat = event_rows(&load(&native).world);
            summary("native", &nat);
            let (mut only_port, mut only_native) = (Vec::new(), nat.clone());
            for r in &port {
                if let Some(i) = only_native.iter().position(|x| x == r) {
                    only_native.remove(i);
                } else {
                    only_port.push(r.clone());
                }
            }
            println!("RS_DIFF\tonly_in_port={} only_in_native={}", only_port.len(), only_native.len());
            for r in only_port.iter().take(10) {
                println!("RS_ONLY_PORT\t{r}");
            }
            for r in only_native.iter().take(10) {
                println!("RS_ONLY_NATIVE\t{r}");
            }
        }
    }

    #[test]
    #[ignore]
    fn player_trials() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        crate::org_art::init(&g); // the lawyer card's crime line is read from the install, as in the game
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let seed: u32 = env("PT_SEED", "1").parse().unwrap();
        let weeks: u32 = env("PT_WEEKS", "14").parse().unwrap();
        let original = env("PT_BUGS", "fixed") == "original";
        let kinds: Vec<u8> = env("PT_ORDERS", "25").split(',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
        let men: u8 = env("PT_MEN", "0").parse().unwrap();
        let leader = crate::setup::Leader { first: "Earl".into(), ..crate::setup::Leader::default() };
        let mut setup = crate::setup::Setup::default();
        setup.opponents = env("PT_OPP", "1").parse().unwrap();
        setup.hoods = env("PT_HOODS", "6").parse().unwrap();
        setup.economy = env("PT_ECON", "1").parse().unwrap();
        let mut s = Session::new_city(&g, &setup, &leader, seed).expect("new city");
        let list = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let fixes = if let Some(v) = list("PT_ONLY") {
            FixSet::parse(&["x".to_string(), "--fix-bug".to_string(), v], None)
        } else if let Some(v) = list("PT_KEEP") {
            FixSet::for_game(&["x".to_string(), "--keep-bug".to_string(), v], None)
        } else if original {
            FixSet::original()
        } else {
            FixSet::all()
        };
        s.opts = fixes.week_options();
        s.tick.opts = fixes.tick_options();
        // PT_GL10 = 0 off, 1 human gangs, 2 every gang (whatever the switches say)
        if let Some(v) = list("PT_GL10") {
            s.opts.arrest_case = match v.as_str() {
                "1" => sim::police_week::ArrestCase::Human,
                "2" => sim::police_week::ArrestCase::All,
                _ => sim::police_week::ArrestCase::Off,
            };
        }
        if let Some(v) = list("PT_WITNESS_MIN") {
            s.tick.opts.people.witness_min = Some(v.parse().unwrap());
        }
        if env("PT_CENSUS", "0") == "1" {
            // every legal business (kind 3 / 9, one per anchor) of the new city: bank or other, by what controls it
            let mut by: BTreeMap<String, u32> = BTreeMap::new();
            let me0 = s.player();
            for t in sim::order_issue::candidates(&s.world, s.world.gangs[me0].boss, 21, 100_000) {
                let sim::order_issue::Target::Building { x, y, kind: k } = t else { continue };
                if !matches!(k, 3 | 9) {
                    continue;
                }
                let c = &s.world.game.city;
                let (bi, ki) = (((i32::from(y) / 5) * c.blocks_w as i32 + i32::from(x) / 5) as usize, ((i32::from(y) % 5) * 5 + i32::from(x) % 5) as usize);
                if sim::tile_sale::virtual_tile(&s.world, bi, ki) != (bi, ki) {
                    continue; // a part of a bigger building
                }
                let (_, cc, cg) = tile_ctrl(&s.world, i32::from(x), i32::from(y));
                let bank = phrase(&s.world, i32::from(x), i32::from(y)).to_lowercase().contains("bank");
                *by.entry(format!("{}/controller={cc:?}/gang={cg:?}", if bank { "bank" } else { "other" })).or_default() += 1;
            }
            println!("PTCENSUS\tcity:{seed}\t{by:?}");
        }
        for k in 0x11..=0x1Cusize {
            if let Some(c) = s.world.tables.crimes.get(k) {
                println!("PTCRIME\t{k:#x}\tname={:?}\tsuspicion={} (counts at 60 or more: {})\tsentence={}\tinvestigation_weeks={}", c.name, c.suspicion, c.suspicion > 0x3B, c.sentence, c.investigation);
            }
        }
        println!("PTCRIMETXT\tgeneric crime line of the lawyer card (0x7A2804) = {:?}", formats::tables::ui_text::exe(0x7A2804));
        let label = format!("city:{seed}/{}/{}", if original { "original" } else { "fixed" }, env("PT_ORDERS", "25"));
        let me = s.player();
        let me_g = me as u8;
        println!("PTCONF\t{label}\tplayer_gang={me}\tkinds={kinds:?}\tmen={men}");
        let mut evs: BTreeMap<u32, Ev> = BTreeMap::new();
        let mut cases_seen: BTreeSet<(bool, u32)> = BTreeSet::new();
        let mut totals = BTreeMap::<&str, u32>::new();
        let mut bump = |k: &'static str, n: u32| *totals.entry(k).or_default() += n;
        let mut order_no = 0usize;
        let mut logged: BTreeSet<u32> = BTreeSet::new();
        let mut hood_bits: BTreeMap<u32, u8> = BTreeMap::new();
        let mut arrest_watch: BTreeSet<u32> = BTreeSet::new();
        s.close_week_box();
        for wk in 1..=weeks {
            // --- the organiser: orders for every lieutenant of the player's gang ---
            {
                let gang = s.world.gangs[me].boss;
                let p = s.player();
                sim::week::gang_data_mut(&mut s.world, p).cash = 2_000_000;
                // what a player does between weeks: hire the recruits, make lieutenants, fill the squads
                // the Recruit order's result: hoods for hire come to the gang's candidate list (PT_RECRUIT_N a week)
                let recruit_n: usize = env("PT_RECRUIT_N", "4").parse().unwrap();
                let for_hire: Vec<ObjId> = s
                    .world
                    .lists
                    .mixed_a
                    .iter()
                    .copied()
                    .filter(|&h| s.world.obj(h).class == sim::world::Class::Hood && s.world.obj(h).data.hood_base().is_some_and(|b| b.flags & 0x1F == 0xF))
                    .take(recruit_n)
                    .collect();
                for h in for_hire {
                    sim::actions::attach(&mut s.world, h, gang, "any");
                }
                let hired = sim::actions::hire_all(&mut s.world, gang);
                let want_lts: usize = env("PT_LTS", "3").parse().unwrap();
                let mut promoted = 0;
                while s.world.obj(gang).child_list("t1f_a").len() < want_lts {
                    let Some(&h) = s.world.obj(gang).child_list("hoods_a").iter().find(|&&h| s.world.obj(h).class == sim::world::Class::Hood) else { break };
                    if sim::actions::promote(&mut s.world, gang, h).is_err() {
                        break;
                    }
                    promoted += 1;
                }
                let lts = s.world.obj(gang).child_list("t1f_a").to_vec();
                let mut filled = 0;
                for (k, h) in s.world.obj(gang).child_list("hoods_a").to_vec().into_iter().enumerate() {
                    if !lts.is_empty() && sim::actions::assign(&mut s.world, gang, h, lts[k % lts.len()]).is_ok() {
                        filled += 1;
                    }
                }
                let n_any = s.world.obj(gang).child_list("any").len();
                println!("PTGANG\t{label}\t{wk}\thired={hired} promoted={promoted} assigned={filled} candidates_left={n_any} lieutenants={} squad_sizes={:?}", lts.len(), lts.iter().map(|&l| s.world.obj(l).child_list("hoods_a").len()).collect::<Vec<_>>());
                let rivals = rival_buildings(&s.world, me);
                let (mut added, mut refused) = (0, 0);
                let per_lt: usize = env("PT_PER_LT", "1").parse().unwrap();
                let mut why: Vec<String> = Vec::new();
                for (li, &lt) in lts.iter().cycle().take(lts.len() * per_lt).enumerate() {
                    let kind = kinds[order_no % kinds.len()];
                    order_no += 1;
                    let tmode = env("PT_TARGETS", "rival");
                    let targets: Vec<sim::order_issue::Target> = match sim::order_issue::target_class(kind) {
                        sim::order_issue::TargetClass::Building if kind == 21 && tmode != "rival" => {
                            let all = sim::order_issue::candidates(&s.world, gang, kind, 100_000);
                            all.into_iter()
                                .filter(|t| match *t {
                                    sim::order_issue::Target::Building { x, y, kind: k } => {
                                        let (linked, _, g) = tile_ctrl(&s.world, i32::from(x), i32::from(y));
                                        let mine = g == Some(me_g);
                                        match tmode.as_str() {
                                            "legal" => matches!(k, 3 | 9) && linked && !mine,
                                            "bank" => matches!(k, 3 | 9) && linked && !mine && phrase(&s.world, i32::from(x), i32::from(y)).to_lowercase().contains("bank"),
                                            _ => !mine,
                                        }
                                    }
                                    _ => false,
                                })
                                .collect()
                        }
                        sim::order_issue::TargetClass::Building => rivals.iter().map(|&(x, y, k)| sim::order_issue::Target::Building { x, y, kind: k }).collect(),
                        _ => sim::order_issue::candidates(&s.world, gang, kind, 64),
                    };
                    // spread the lieutenants over the targets, week by week
                    for t in 0..targets.len().min(20) {
                        let target = targets[(wk as usize * 3 + li * 5 + t) % targets.len()];
                        let card = sim::order_issue::card_in(s.world.rule_size(), kind, Some(target), env("PT_RADIUS", "1").parse().unwrap(), 0, men, 0);
                        let given = s.with_serial(|w, serial| sim::order_issue::issue(w, gang, lt, &card, serial));
                        match given {
                            sim::plans::world::Given::Added { .. } | sim::plans::world::Given::Duplicate { .. } => {
                                added += 1;
                                if let sim::order_issue::Target::Building { x, y, kind: tk } = target {
                                    let (linked, cc, cg) = tile_ctrl(&s.world, i32::from(x), i32::from(y));
                                    println!("PTTARGET\t{label}\t{wk}\torder={kind} tile=({x},{y}) tile_kind={tk} linked_entry={linked} controller_class={cc:?} controller_gang={cg:?} name={:?}", phrase(&s.world, i32::from(x), i32::from(y)));
                                }
                                break;
                            }
                            other => {
                                refused += 1;
                                if why.len() < 3 {
                                    why.push(format!("{other:?}").chars().take(60).collect());
                                }
                            }
                        }
                    }
                }
                if env("PT_RECRUIT", "1") == "1" {
                    for &lt in &lts {
                        let t = sim::order_issue::candidates(&s.world, gang, 15, 64);
                        for target in t.into_iter().take(6) {
                            let card = sim::order_issue::card_in(s.world.rule_size(), 15, Some(target), 1, 0, 0, 0);
                            if matches!(s.with_serial(|w, serial| sim::order_issue::issue(w, gang, lt, &card, serial)), sim::plans::world::Given::Added { .. }) {
                                break;
                            }
                        }
                    }
                }
                println!("PTORD\t{label}\t{wk}\tlieutenants={} rival_buildings={} orders_added={added} refused={refused} {why:?}", lts.len(), rivals.len());
                bump("orders", added);
            }
            s.hit_the_streets();
            // --- the week ---
            let station = {
                let o = s.world.lists.t21.map(|o| s.world.obj(o));
                match o.map(|o| &o.data) {
                    Some(ObjData::T21(p)) => (i32::from(p.pos.x), i32::from(p.pos.y)),
                    _ => (-1, -1),
                }
            };
            let arrested_before = arrested_set(&s.world, me_g);
            let mut arrested_prev = arrested_before.clone();
            let mut new_arrests: Vec<String> = Vec::new();
            let mut new_ev: BTreeMap<u8, u32> = BTreeMap::new();
            let mut new_ev_me: BTreeMap<u8, u32> = BTreeMap::new();
            let mut pre: BTreeMap<u32, (u8, usize, u8, u32, bool)> = BTreeMap::new();
            let mut i = 0u32;
            let mut cust_max_me = 0;
            let (mut raid_money_pre, mut crimes_pre, mut protect_money_pre) = (0i32, 0i32, 0i32);
            loop {
                i += 1;
                if i % 50 == 1 {
                    let w = &s.world;
                    for (id, kind, st, g, perps, wit, _left, _ev, inv) in police_events(w) {
                        let e = evs.entry(id).or_insert_with(|| {
                            *new_ev.entry(kind).or_default() += 1;
                            if g == me_g {
                                *new_ev_me.entry(kind).or_default() += 1;
                            }
                            Ev { kind, week: wk, gang: g, perps, state: st, states: vec![(wk, st)], ..Ev::default() }
                        });
                        e.max_wit = e.max_wit.max(wit);
                        if g == me_g {
                            let ev_obj = sim::court_week::find_event(w, true, id);
                            if let Some(eo) = ev_obj {
                                if logged.insert(id) {
                                    if let ObjData::CrimeEvent(d) = &w.obj(eo).data {
                                        let victim = w.obj(eo).link("+0x44").and_then(|r| r.obj());
                                        println!(
                                            "PTNEWEV\t{label}\t{wk}\tev{id} type={kind:#x} owner=police pos=({},{}) tile_ctrl={:?} victim_class={:?} perps={perps} witnesses={wit} evidence={} weeks_left={}",
                                            d.pos.x,
                                            d.pos.y,
                                            tile_ctrl(w, i32::from(d.pos.x), i32::from(d.pos.y)),
                                            victim.and_then(|v| w.obj(v).class.type_id()),
                                            d.evidence,
                                            d.weeks_left
                                        );
                                    }
                                }
                                e.perp_desc = sim::court_week::linked(w, eo, "+0x10")
                                    .iter()
                                    .map(|&p| format!("{:?}#{}:life={:?}:gang={}", w.obj(p).class, w.obj(p).data.game_id().unwrap_or(0), w.obj(p).data.life_state(), gang_of(w, p)))
                                    .collect::<Vec<_>>()
                                    .join(",");
                            }
                        }
                        if e.gang != me_g && g == me_g {
                            e.gang = g;
                        }
                        if let Some(d) = inv {
                            e.det_week.get_or_insert(wk);
                            if let Some(en) = w.obj(d).data.entity() {
                                let (x, y) = (i32::from(en.pos.x), i32::from(en.pos.y));
                                let dist = (x - station.0).abs().max((y - station.1).abs());
                                e.samples += 1;
                                e.at_station += u32::from(dist <= 3);
                                e.max_dist = e.max_dist.max(dist);
                                e.kinds_seen.insert(kind_at(w, x, y));
                                if e.detected_pos.len() < 6 && dist > 3 {
                                    e.detected_pos.push((x, y));
                                }
                            }
                        }
                    }
                    // the player's hoods: when does the wanted bit (0x40) and the arrested bit (0x80) change
                    for (oi, o) in w.objects.iter().enumerate() {
                        let Some(h) = o.data.hood_base() else { continue };
                        if (h.flags & 0x1F) as u8 != me_g || !matches!(o.class.type_id(), Some(0x1A..=0x1F)) || !matches!(o.data.life_state(), Some(0) | None) {
                            continue;
                        }
                        let gid = o.data.game_id().unwrap_or(0);
                        if h.flags & 0x80 != 0 {
                            arrest_watch.insert(gid);
                        }
                        let bits = (h.flags & 0xC0) as u8;
                        let old = hood_bits.insert(gid, bits).unwrap_or(0);
                        if old != bits {
                            let owner = w.lists.t21;
                            let ev = owner.and_then(|ow| sim::patrol::steps::event_of_person(w, ow, gid)).map(|e| match &w.obj(e).data {
                                ObjData::CrimeEvent(d) => (d.crime_type, d.bits_14a & 0x1F, d.event_id),
                                _ => (0, 0, 0),
                            });
                            println!(
                                "PTHOODBITS\t{label}\t{wk}\ttick{i}\thood#{gid} {:?} (obj {oi}) bits {old:#x}>{bits:#x} suspicion={} loyalty={} event(type,state,id)={ev:?} in_custody={}",
                                o.class, h.suspicion, h.loyalty, custody(w).contains(&ObjId(oi as u32))
                            );
                        }
                    }
                    let now = arrested_set(w, me_g);
                    for &p in now.difference(&arrested_prev) {
                        let h = w.obj(p).data.hood_base().unwrap();
                        let owner = w.lists.t21;
                        let named = owner.and_then(|o| w.obj(p).data.game_id().and_then(|id| sim::patrol::steps::event_of_person(w, o, id)));
                        let st = named.map(|e| match &w.obj(e).data {
                            ObjData::CrimeEvent(d) => (d.crime_type, d.bits_14a & 0x1F),
                            _ => (0, 0),
                        });
                        new_arrests.push(format!("tick{i}:{:?}:wanted={}:susp={}:event(type,state)={st:?}:in_custody={}", w.obj(p).class, h.flags & 0x40 != 0, h.suspicion, custody(w).contains(&p)));
                    }
                    arrested_prev = now;
                    cust_max_me = cust_max_me.max(custody(w).iter().filter(|&&p| gang_of(w, p) == me_g).count());
                }
                let ended = s.tick_with(|w| {
                    raid_money_pre = w.gang_week_takings[me][1]; protect_money_pre = w.gang_week_takings[me][0];
                    crimes_pre = w.gang_week_crimes[me];
                    for &gid in &arrest_watch {
                        println!("PTWATCH_PRE\t{label}\t{wk}\thood#{gid}: {}", describe_hood(w, gid));
                    }
                    // the week turn is next: what each of the player's events looks like now
                    for (id, _kind, st, g, perps, wit, left, _ev, inv) in police_events(w) {
                        pre.insert(id, (st, wit, left, id, inv.is_some()));
                        let _ = (g, perps);
                    }
                });
                if ended {
                    break;
                }
            }
            let ending = s.game_over.take().map_or(0, |o| o.code);
            for &gid in &arrest_watch {
                println!("PTWATCH_POST\t{label}\t{wk}\thood#{gid}: {}", describe_hood(&s.world, gid));
            }
            // --- the week turn's result ---
            let after = police_events(&s.world);
            let mut by_state = [0u32; 8];
            let mut changes: Vec<String> = Vec::new();
            for &(id, kind, st, g, perps, wit, left, evi, inv) in &after {
                by_state[usize::from(st & 7)] += 1;
                if let Some(e) = evs.get_mut(&id) {
                    if e.state != st {
                        let p = pre.get(&id).copied();
                        if e.gang == me_g {
                            changes.push(format!("ev{id}(type {kind:#x}) perps_before=[{}]:{}>{st} [before the turn: wit={:?} weeks_left={:?} investigator={:?}; now wit={wit} left={left} evidence={evi} inv={} perps={perps}]", e.perp_desc, e.state, p.map(|x| x.1), p.map(|x| x.2), p.map(|x| x.4), inv.is_some()));
                        }
                        if (4..=7).contains(&st) && e.gang == me_g {
                            if let Some(eo) = sim::court_week::find_event(&s.world, true, id) {
                                let l = |f: &str| sim::court_week::linked(&s.world, eo, f).len();
                                changes.push(format!("ev{id} in court state {st}: jurors={} judge={} attorney={} witnesses={} perpetrators={}", l("+0x3C"), l("+0x30"), l("+0x34"), l("+0x1C"), l("+0x10")));
                            }
                        }
                        e.state = st;
                        e.states.push((wk, st));
                    }
                }
                let _ = g;
            }
            // events that vanished this turn
            let live: BTreeSet<u32> = after.iter().map(|e| e.0).collect();
            for (id, e) in evs.iter_mut() {
                if e.state != 99 && !live.contains(id) {
                    if e.gang == me_g {
                        changes.push(format!("ev{id}(type {:#x}):{}>gone", e.kind, e.state));
                    }
                    e.state = 99;
                    e.states.push((wk, 99));
                }
            }
            let cs = cases(&s.world);
            let mut case_lines = Vec::new();
            for (k, v) in &cs {
                if cases_seen.insert(*k) {
                    case_lines.push(format!("{}{}:{}/{}/{}", if k.0 { "p" } else { "f" }, k.1, v.0, v.1, v.2));
                }
            }
            let h_me = hoods(&s.world, me_g);
            let wit_me: usize = after.iter().filter(|e| e.3 == me_g).map(|e| e.5).sum();
            let ev_me: Vec<String> = after.iter().filter(|e| e.3 == me_g).map(|e| format!("{:#x}/s{}/w{}", e.1, e.2 & 7, e.5)).collect();
            println!(
                "PTWEEK\t{label}\t{wk}\tnew_events_by_type={:?}\tnew_events_of_player_gang={:?}\tstates1..7={:?}\tplayer_events_live={} witnesses_on_them={wit_me}\thoods(count,wanted,arrested,maxsusp,sumsusp)={h_me:?}\tplayer_in_custody_max={cust_max_me}\tcases_new={case_lines:?}\tending={ending}",
                new_ev.iter().map(|(k, v)| format!("{k:#x}:{v}")).collect::<Vec<_>>(),
                new_ev_me.iter().map(|(k, v)| format!("{k:#x}:{v}")).collect::<Vec<_>>(),
                &by_state[1..],
                ev_me.len(),
            );
            println!("PTLIVE\t{label}\t{wk}\t{}", ev_me.join(" "));
            for a in &new_arrests {
                println!("PTARREST\t{label}\t{wk}\t{a}");
                bump("arrests", 1);
            }
            for c in &changes {
                println!("PTCHANGE\t{label}\t{wk}\t{c}");
            }
            let released: Vec<_> = arrested_before.difference(&arrested_set(&s.world, me_g)).count().to_string().into_bytes();
            println!("PTCUSTODY\t{label}\t{wk}\tarrested_at_week_start={} arrested_at_week_end={} cleared_during_week={}", arrested_before.len(), arrested_set(&s.world, me_g).len(), String::from_utf8_lossy(&released));
            println!("PTRAIDMONEY\t{label}\t{wk}\traid_money_of_week={raid_money_pre} protection_and_extortion_money_of_week={protect_money_pre} crimes_counter_0x834={crimes_pre}");
            {
                // the "squeal" byte a business owner or civilian keeps toward the player's gang (0x5A4380 +0x20+g): a tip makes an event only above 200
                let (mut n, mut over, mut max) = (0u32, 0u32, 0u8);
                for o in &s.world.objects {
                    if o.class.type_id() != Some(0x10) {
                        continue;
                    }
                    if let Some(a) = o.data.actor() {
                        let v = a.attitude[me];
                        n += 1;
                        over += u32::from(v > 200);
                        max = max.max(v);
                    }
                }
                println!("PTSQUEAL\t{label}\t{wk}\tcivilians={n} squeal_over_200={over} max_squeal={max}");
            }
            // the F.B.I.'s events that name one of the player's people
            if let Some(f) = s.world.lists.t22 {
                for &e in s.world.obj(f).child_list("events") {
                    if s.world.is_removed(e) {
                        continue;
                    }
                    let ObjData::CrimeEvent(d) = &s.world.obj(e).data else { continue };
                    let perps = sim::court_week::linked(&s.world, e, "+0x10");
                    if !perps.iter().any(|&p| gang_of(&s.world, p) == me_g) {
                        continue;
                    }
                    println!(
                        "PTFBI\t{label}\t{wk}\tev{} type={:#x} state={} perps={} witnesses={} evidence={} weeks_left={} investigator={}",
                        d.event_id,
                        d.crime_type,
                        d.bits_14a & 0x1F,
                        perps.len(),
                        sim::court_week::linked(&s.world, e, "+0x1C").len(),
                        d.evidence,
                        d.weeks_left,
                        !sim::court_week::linked(&s.world, e, "+0x2C").is_empty()
                    );
                }
            }
            // what the lawyer page's Legal Proceedings tab lists for the player (the "criminal file")
            {
                let list = crate::organiser::legal::legal_list(&s.world, me);
                let mut by: BTreeMap<String, u32> = BTreeMap::new();
                for n in &list {
                    let ty = match &s.world.obj(n.event).data {
                        ObjData::CrimeEvent(d) => d.crime_type,
                        _ => 0,
                    };
                    *by.entry(format!("status{}/type{ty:#x}/{}", n.status, if n.fbi { "fbi" } else { "police" })).or_default() += 1;
                }
                println!("PTLEGAL\t{label}\t{wk}\tnodes={} {by:?}", list.len());
                for n in list.iter().take(3) {
                    let (text, _) = crate::organiser::legal::card_text(&s.world, me, n);
                    println!("PTLEGALCARD\t{label}\t{wk}\t{}", text.replace('\n', " "));
                }
            }
            if ending != 0 {
                s.week_box = Some(String::new());
                s.processing_due = true;
            }
            s.close_week_box();
        }
        // --- summary of the player's events ---
        let mut by_kind: BTreeMap<u8, (u32, u32, u32, u32, u32, u32)> = BTreeMap::new(); // n, with_wit, investigated, state4+, samples, at_station
        for e in evs.values().filter(|e| e.gang == me_g) {
            let r = by_kind.entry(e.kind).or_default();
            r.0 += 1;
            r.1 += u32::from(e.max_wit > 0);
            r.2 += u32::from(e.det_week.is_some());
            r.3 += u32::from(e.states.iter().any(|s| (4..=7).contains(&s.1) && s.1 != 6) as u32 > 0);
            r.4 += e.samples;
            r.5 += e.at_station;
        }
        for (k, r) in &by_kind {
            println!("PTSUM_KIND\t{label}\ttype={k:#x}\tevents={}\twith_witness={}\tgiven_detective={}\treached_state4+={}\tdetective_samples={}\tat_station={}", r.0, r.1, r.2, r.3, r.4, r.5);
        }
        for (id, e) in evs.iter().filter(|(_, e)| e.gang == me_g) {
            println!(
                "PTEVENT\t{label}\tev{id}\ttype={:#x}\tweek={}\tmax_witnesses={}\tdetective_from_week={:?}\tsamples={} at_station={} max_dist={} tile_kinds={:?} off_station_pos={:?}\tstates={:?}",
                e.kind, e.week, e.max_wit, e.det_week, e.samples, e.at_station, e.max_dist, e.kinds_seen, e.detected_pos, e.states
            );
        }
        let with_det: Vec<&Ev> = evs.values().filter(|e| e.det_week.is_some()).collect();
        let off = with_det.iter().filter(|e| e.at_station < e.samples).count();
        let by_wit_det = with_det.iter().filter(|e| e.max_wit > 0).count();
        let off_wit = with_det.iter().filter(|e| e.max_wit > 0 && e.at_station < e.samples).count();
        let off_nowit = with_det.iter().filter(|e| e.max_wit == 0 && e.at_station < e.samples).count();
        println!("PTSUM_DET\t{label}\tevents_with_detective={}\tever_off_station={off}\twith_witness={by_wit_det} (off {off_wit})\twithout_witness={} (off {off_nowit})", with_det.len(), with_det.len() - by_wit_det);
        let all_ev = evs.len();
        let all_me = evs.values().filter(|e| e.gang == me_g).count();
        let all_with_wit = evs.values().filter(|e| e.max_wit > 0).count();
        let st4 = evs.values().filter(|e| e.states.iter().any(|s| s.1 == 4)).count();
        let st4_me = evs.values().filter(|e| e.gang == me_g && e.states.iter().any(|s| s.1 == 4)).count();
        let case_police = cases_seen.iter().filter(|k| k.0).count();
        let case_fbi = cases_seen.iter().filter(|k| !k.0).count();
        let trials = cases(&s.world).len();
        println!(
            "PTSUM\t{label}\tweeks={weeks}\tevents={all_ev}\tof_player_gang={all_me}\twith_witness={all_with_wit}\tsolved_ever={st4}\tsolved_player={st4_me}\tcases_police={case_police}\tcases_fbi={case_fbi}\tcases_in_list_at_end={trials}\torders={}\tplayer_hood_arrests={}",
            totals.get("orders").copied().unwrap_or(0),
            totals.get("arrests").copied().unwrap_or(0)
        );
    }
}
