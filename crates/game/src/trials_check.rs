// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless long-game counter for the "no trial" report (docs/status/trials-check.md). Ignored test; it only reads
//! the install and writes one TSV line per week to stdout. Settings from the environment:
//!
//! ```text
//! TRIALS_SOURCE = city:<seed> | save:<name>      (default city:1)
//! TRIALS_WEEKS  = number of weeks (default 30)
//! TRIALS_BUGS   = fixed | original              (default fixed: every switch of `fixes::SWITCHES`)
//! TRIALS_PLAYER = idle | ai                     (default idle: the player's gang gets no orders; ai: gang
//!                                                 slot of the player is marked computer-controlled)
//! TRIALS_HOSTILE=1 (experiment): every civilian hates every gang, set again each week
//! cargo test --release -p game --bin game trials_check -- --ignored --nocapture
//! ```
#[cfg(test)]
mod tests {
    use crate::{fixes::FixSet, session::Session};
    use formats::GameDir;
    use sim::world::{ObjData, ObjId, World};
    use std::collections::{BTreeMap, BTreeSet};

    type Case = (bool, u32); // (police, event id)

    fn cases(w: &World) -> BTreeMap<Case, (u8, u8, u8)> {
        w.game.chunk16.iter().map(|e| ((e.b[2] != 0, e.v4), (e.b[0], e.b[1], e.b[3]))).collect()
    }

    fn custody(w: &World) -> (Vec<ObjId>, Vec<ObjId>) {
        let f = |o: Option<ObjId>, fbi| o.map(|o| sim::police_week::custody_list(w, o, fbi)).unwrap_or_default();
        (f(w.lists.t21, false), f(w.lists.t22, true))
    }

    /// (owner is police, event, state, perpetrator count) of every live crime event.
    fn events(w: &World) -> Vec<(bool, u32, u8, usize)> {
        let mut v = Vec::new();
        for (police, owner) in [(true, w.lists.t21), (false, w.lists.t22)] {
            let Some(owner) = owner else { continue };
            for &e in w.obj(owner).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                if let ObjData::CrimeEvent(d) = &w.obj(e).data {
                    v.push((police, d.event_id, d.bits_14a & 0x1F, sim::court_week::linked(w, e, "+0x10").len()));
                }
            }
        }
        v
    }

    /// `(police, id)` -> (state, witnesses, evidence) of every live event.
    fn witness_map(w: &World) -> BTreeMap<(bool, u32), (u8, usize, u32)> {
        let mut m = BTreeMap::new();
        for (police, owner) in [(true, w.lists.t21), (false, w.lists.t22)] {
            let Some(owner) = owner else { continue };
            for &e in w.obj(owner).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                if let ObjData::CrimeEvent(d) = &w.obj(e).data {
                    m.insert((police, d.event_id), (d.bits_14a & 0x1F, sim::court_week::linked(w, e, "+0x1C").len(), d.evidence));
                }
            }
        }
        m
    }

    /// One line per live event: `(police, id)` -> state, type, owner flag, investigator, perpetrators with their
    /// `+0x84` flags and whether they are in the owner's custody list.
    fn describe(w: &World) -> BTreeMap<(bool, u32), String> {
        let mut m = BTreeMap::new();
        let (pol, fbi) = custody(w);
        for (police, owner) in [(true, w.lists.t21), (false, w.lists.t22)] {
            let Some(owner) = owner else { continue };
            let cust = if police { &pol } else { &fbi };
            for &e in w.obj(owner).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                let ps: Vec<String> = sim::court_week::linked(w, e, "+0x10")
                    .iter()
                    .map(|&p| {
                        format!(
                            "{:?}#{}:f84={:#x}:life={:?}:cust={}",
                            w.obj(p).class,
                            w.obj(p).data.game_id().unwrap_or(0),
                            w.obj(p).data.hood_base().map_or(0, |h| h.flags),
                            w.obj(p).data.life_state(),
                            cust.contains(&p)
                        )
                    })
                    .collect();
                let inv = sim::court_week::linked(w, e, "+0x2C").len();
                m.insert(
                    (police, d.event_id),
                    format!(
                        "type={:#x} owner={} state={} inv={inv} left={} witnesses={} judge30={} judge34={} jurors={} perps=[{}]",
                        d.crime_type,
                        d.owner,
                        d.bits_14a,
                        d.weeks_left,
                        sim::court_week::linked(w, e, "+0x1C").len(),
                        sim::court_week::linked(w, e, "+0x30").len(),
                        sim::court_week::linked(w, e, "+0x34").len(),
                        sim::court_week::linked(w, e, "+0x3C").len(),
                        ps.join(" ")
                    ),
                );
            }
        }
        m
    }

    /// Prisoners of the week-end snapshot: (in custody, wanted and named by an event of the owner, wanted unnamed,
    /// not wanted). The weekly custody check keeps only the first kind.
    fn classify(w: &World) -> (usize, usize, usize, usize) {
        let (pol, fbi) = custody(w);
        let (mut named, mut unnamed, mut not_wanted) = (0, 0, 0);
        for (owner, list) in [(w.lists.t21, &pol), (w.lists.t22, &fbi)] {
            let Some(owner) = owner else { continue };
            for &p in list {
                let f = w.obj(p).data.hood_base().map_or(0, |h| h.flags);
                if f & 0x40 == 0 {
                    not_wanted += 1;
                    continue;
                }
                let id = w.obj(p).data.game_id();
                let hit = id.is_some_and(|id| sim::patrol::steps::event_of_person(w, owner, id).is_some());
                if hit {
                    named += 1;
                } else {
                    unnamed += 1;
                }
            }
        }
        (pol.len() + fbi.len(), named, unnamed, not_wanted)
    }

    /// Every hood-based object with the arrested bit (`+0x84 & 0x80`).
    fn arrested_now(w: &World) -> BTreeSet<ObjId> {
        w.objects.iter().enumerate().filter(|(_, o)| o.data.hood_base().is_some_and(|h| h.flags & 0x80 != 0)).map(|(i, _)| ObjId(i as u32)).collect()
    }

    /// TRIALS_HOSTILE=1 (experiment, not a game rule): every civilian (type 0x10) hates every gang (hostility 255, fear 0),
    /// set again at the start of each week, to see what the rest of the path does once witnesses exist.
    fn hostile(w: &mut World) {
        if std::env::var_os("TRIALS_HOSTILE").is_none() {
            return;
        }
        for o in w.objects.iter_mut().filter(|o| o.class.type_id() == Some(0x10)) {
            if let Some(a) = o.data.actor_mut() {
                for g in 0..4 {
                    a.hostility[g] = 255;
                    a.fear[g] = 0;
                }
            }
        }
    }

    /// For every civilian: the largest (hostility - fear) over the gang slots.
    fn w_civs(w: &World) -> Vec<i32> {
        w.objects
            .iter()
            .filter(|o| o.class.type_id() == Some(0x10))
            .filter_map(|o| o.data.actor())
            .map(|a| (0..4).map(|g| i32::from(a.hostility[g]) - i32::from(a.fear[g])).max().unwrap_or(0))
            .collect()
    }

    #[test]
    #[ignore]
    fn trials_check() {
        let Ok(g) = GameDir::locate(&[]) else { return };
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let source = env("TRIALS_SOURCE", "city:1");
        let weeks: u32 = env("TRIALS_WEEKS", "30").parse().unwrap();
        let original = env("TRIALS_BUGS", "fixed") == "original";
        let ai = env("TRIALS_PLAYER", "idle") == "ai";
        let mut s = match source.split_once(':') {
            Some(("city", seed)) => {
                let leader = crate::setup::Leader { first: "Earl".into(), ..crate::setup::Leader::default() };
                Session::new_city(&g, &crate::setup::Setup::default(), &leader, seed.parse().unwrap()).expect("new city")
            }
            Some(("save", name)) => Session::load(&g, name).expect("load"),
            _ => panic!("TRIALS_SOURCE"),
        };
        // TRIALS_KEEP=GA1,GL1: those switches off (original behaviour) on top of "fixed"; TRIALS_ONLY=GL1: only those on
        let list = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let fixes = if let Some(v) = list("TRIALS_ONLY") {
            FixSet::parse(&["x".to_string(), "--fix-bug".to_string(), v], None)
        } else if let Some(v) = list("TRIALS_KEEP") {
            FixSet::for_game(&["x".to_string(), "--keep-bug".to_string(), v], None)
        } else if original {
            FixSet::original()
        } else {
            FixSet::all()
        };
        if let Some(v) = list("TRIALS_SEED") {
            s.world.rng.seed = v.parse().unwrap();
        }

        s.opts = fixes.week_options();
        s.tick.opts = fixes.tick_options();
        // TRIALS_GL10 = 0 off, 1 human gangs, 2 every gang (whatever the switches say)
        if let Some(v) = list("TRIALS_GL10") {
            s.opts.arrest_case = match v.as_str() {
                "1" => sim::police_week::ArrestCase::Human,
                "2" => sim::police_week::ArrestCase::All,
                _ => sim::police_week::ArrestCase::Off,
            };
        }
        // tuning knob: the witness threshold (hostility - fear above this), whatever the switches say
        if let Some(v) = list("TRIALS_WITNESS_MIN") {
            s.tick.opts.people.witness_min = Some(v.parse().unwrap());
        }
        if ai {
            let p = s.player();
            s.world.values.per_player[p] = 1;
        }
        let label = format!("{source}/{}/{}", if original { "original" } else { "fixed" }, if ai { "ai" } else { "idle" });
        println!("TRIALSHDR\tlabel\tweek\tcust_seen\tcust_end\tkept\tunnamed\tnotwanted\tev_new\tev_st2\tev_st3\tev_st4\tev_st5\tev_st6\tev_st7\tcases\topened\ttrial\tverdict_acq\tverdict_conv\tverdict_none\tclosed_pre\tremoved\tjail\tjail_in\tjail_out\tending\tcaselist");
        {
            let w = &s.world;
            let by = events(w).iter().fold([0u32; 8], |mut a, e| {
                a[usize::from(e.2 & 7)] += 1;
                a
            });
            let wm = witness_map(w);
            for police in [true, false] {
                let with: Vec<(u8, usize)> = wm.iter().filter(|(k, v)| k.0 == police && v.1 > 0).map(|(_, v)| (v.0, v.1)).collect();
                println!("TRIALSINITWIT\t{label}\t{}\tevents={} with_witnesses={} (state, count)={with:?}", if police { "police" } else { "fbi" }, wm.iter().filter(|(k, _)| k.0 == police).count(), with.len());
            }
            println!(
                "TRIALSINIT\t{label}\tweek={}\tcases={:?}\tcustody(total,named,unnamed,notwanted)={:?}\tevents_by_state_1..7={:?}\tjail={}",
                w.week(), cases(w), classify(w), &by[1..], w.lists.mixed_b.len()
            );
        }
        s.close_week_box();
        {
            let p = s.player();
            sim::week::gang_data_mut(&mut s.world, p).cash = 2_000_000;
        }
        hostile(&mut s.world);
        s.hit_the_streets();
        let trace_arrests = std::env::var_os("TRIALS_ARREST_TRACE").is_some();
        let mut arrested_prev: BTreeSet<ObjId> = BTreeSet::new();
        let mut seen_states: BTreeMap<(bool, u32), BTreeSet<u8>> = BTreeMap::new();
        let mut total = [0u32; 8];
        let mut prev: BTreeMap<(bool, u32), u8> = BTreeMap::new();
        let mut trans: BTreeMap<(u8, u8, bool), u32> = BTreeMap::new();
        for wk in 1..=weeks {
            let before = cases(&s.world);
            let jail_before: BTreeSet<ObjId> = s.world.lists.mixed_b.iter().copied().collect();
            let mut cust_seen: BTreeSet<ObjId> = BTreeSet::new();
            let mut snap = (0, 0, 0, 0);
            let mut before_ev = BTreeMap::new();
            let mut wit_before = BTreeMap::new();
            let mut i = 0u32;
            loop {
                i += 1;
                if trace_arrests && i > 1 {
                    let now: BTreeSet<ObjId> = arrested_now(&s.world);
                    for id in arrested_prev.difference(&now) {
                        let w = &s.world;
                        let (pol, fbi) = custody(w);
                        let named = [(w.lists.t21, true), (w.lists.t22, false)].into_iter().filter_map(|(o, _)| o).filter_map(|o| {
                            let gid = w.obj(*id).data.game_id()?;
                            let e = sim::patrol::steps::event_of_person(w, o, gid)?;
                            match &w.obj(e).data { ObjData::CrimeEvent(d) => Some(d.bits_14a & 0x1F), _ => None }
                        }).collect::<Vec<_>>();
                        println!("TRIALSARR\t{label}\t{wk}\ttick={i}\tid={:?}\tclass={:?}\tf84={:#x}\tin_custody={}\tevent_states={named:?}", w.obj(*id).data.game_id(), w.obj(*id).class, w.obj(*id).data.hood_base().map_or(0, |h| h.flags), pol.contains(id) || fbi.contains(id));
                    }
                    arrested_prev = now;
                } else if trace_arrests {
                    arrested_prev = arrested_now(&s.world);
                }
                if i % 300 == 0 {
                    let (a, b) = custody(&s.world);
                    cust_seen.extend(a);
                    cust_seen.extend(b);
                }
                let ended = s.tick_with(|w| {
                    snap = classify(w);
                    before_ev = describe(w);
                    wit_before = witness_map(w);
                    let (a, b) = custody(w);
                    cust_seen.extend(a);
                    cust_seen.extend(b);
                });
                if ended {
                    break;
                }
            }
            // an ending (for an idle player: out of cash) is noted and the game goes on, so the weeks keep coming
            let ending = s.game_over.take().map_or(0, |o| o.code);
            let after = cases(&s.world);
            let (mut opened, mut trial, mut acq, mut conv, mut none, mut pre, mut removed) = (0, 0, 0, 0, 0, 0, 0);
            for (k, &(st, _wk, v)) in &after {
                let old = before.get(k);
                if old.is_none() {
                    opened += 1;
                }
                let old_st = old.map_or(0, |o| o.0);
                if st == 1 && old_st != 1 {
                    trial += 1;
                }
                if st == 3 && old_st != 3 {
                    if old_st == 1 {
                        let b = before_ev.get(k).cloned().unwrap_or_else(|| "(none)".into());
                        println!("TRIALSEND\t{label}\t{wk}\t{}{}\tverdict={v}\tbefore: {b}", if k.0 { "p" } else { "f" }, k.1);
                        match v {
                            1 => acq += 1,
                            2 => conv += 1,
                            _ => {
                                none += 1;
                                // a trial that ends with no verdict: the accused as the week turn found them
                                let b = before_ev.get(k).cloned().unwrap_or_else(|| "(none)".into());
                                let a = describe(&s.world).get(k).cloned().unwrap_or_else(|| "(gone)".into());
                                println!("TRIALSNOV\t{label}\t{wk}\t{}{}\tbefore: {b}\tafter: {a}", if k.0 { "p" } else { "f" }, k.1);
                            }
                        }
                    } else {
                        pre += 1;
                        // why a case closes before its trial: the event and the accused as the week left them
                        let w = &s.world;
                        let desc = match sim::court_week::find_event(w, k.0, k.1) {
                            None => "event gone".to_string(),
                            Some(e) => {
                                let ObjData::CrimeEvent(d) = &w.obj(e).data else { unreachable!() };
                                let ps: Vec<String> = sim::court_week::linked(w, e, "+0x10")
                                    .iter()
                                    .map(|&p| {
                                        format!(
                                            "{:?}:f84={:#x}:life={:?}",
                                            w.obj(p).class,
                                            w.obj(p).data.hood_base().map_or(0, |h| h.flags),
                                            w.obj(p).data.life_state()
                                        )
                                    })
                                    .collect();
                                format!("type={:#x} owner={} state={} perps=[{}]", d.crime_type, d.owner, d.bits_14a & 0x1F, ps.join(" "))
                            }
                        };
                        let b = before_ev.get(k).cloned().unwrap_or_else(|| "(none)".into());
                        println!("TRIALSPRE\t{label}\t{wk}\t{}{}\tbefore: {b}\tafter: {desc}", if k.0 { "p" } else { "f" }, k.1);
                    }
                }
            }
            for k in before.keys() {
                if !after.contains_key(k) {
                    removed += 1;
                }
            }
            let ev = events(&s.world);
            let mut by = [0u32; 8];
            for &(p, id, st, _) in &ev {
                by[usize::from(st & 7)] += 1;
                seen_states.entry((p, id)).or_default().insert(st);
            }
            // attitudes of every civilian (type 0x10) toward each gang: hostility - fear, best gang
            {
                let mut b = [0u32; 4];
                let mut n = 0;
                for o in w_civs(&s.world) {
                    n += 1;
                    let hf = o;
                    b[if hf <= 0 { 0 } else if hf <= 32 { 1 } else if hf <= 64 { 2 } else { 3 }] += 1;
                }
                println!("TRIALSATT\t{label}\t{wk}\tcivilians={n} best(h-f) <=0:{} 1..32:{} 33..64:{} >64:{}", b[0], b[1], b[2], b[3]);
            }
            // two live events with one id (a copy keeps the id, BUGS.md GE4): the court's lookups by id take the first
            {
                let mut seen: BTreeMap<(bool, u32), Vec<u8>> = BTreeMap::new();
                for (police, id, st, _) in events(&s.world) {
                    seen.entry((police, id)).or_default().push(st);
                }
                for ((p, id), v) in seen.iter().filter(|(_, v)| v.len() > 1) {
                    println!("TRIALSDUP\t{label}\t{wk}\t{}{id}\tstates={v:?}", if *p { "p" } else { "f" });
                }
            }
            // witnesses of the police's (p) and the FBI's (f) events at the week's end, and what the weekly turn did
            {
                let wa = witness_map(&s.world);
                let mut line = String::new();
                for police in [true, false] {
                    let (mut s1w0, mut s1w1, mut s2w0, mut s2w1, mut lost, mut solved, mut evsum, mut evn) = (0, 0, 0, 0, 0, 0, 0u64, 0u64);
                    for (k, &(st, n, ev_)) in wit_before.iter().filter(|(k, _)| k.0 == police) {
                        match (st, n > 0) {
                            (1, false) => s1w0 += 1,
                            (1, true) => s1w1 += 1,
                            (2, false) => s2w0 += 1,
                            (2, true) => {
                                s2w1 += 1;
                                evsum += u64::from(ev_);
                                evn += 1;
                                match wa.get(k) {
                                    Some(&(st2, n2, _)) if st2 >= 4 && st2 != 7 || (st2 == 7 && n2 > 0) => solved += 1,
                                    Some(&(_, 0, _)) => lost += 1,
                                    _ => {}
                                }
                            }
                            _ => {}
                        }
                    }
                    line += &format!("\t{}:s1w0={s1w0} s1w1+={s1w1} s2w0={s2w0} s2w1+={s2w1} (mean evidence {}) lost_all_witnesses={lost} solved={solved}", if police { "police" } else { "fbi" }, evsum.checked_div(evn).unwrap_or(0));
                }
                println!("TRIALSWIT\t{label}\t{wk}{line}");
            }
            // week-to-week event state changes (0 = not there before, 99 = gone)
            let now: BTreeMap<(bool, u32), u8> = ev.iter().map(|&(p, id, st, _)| ((p, id), st)).collect();
            for (&(p, id), &st) in &now {
                let o = prev.get(&(p, id)).copied().unwrap_or(0);
                if o != st {
                    *trans.entry((o, st, p)).or_default() += 1;
                }
            }
            for (&(p, id), &o) in &prev {
                if !now.contains_key(&(p, id)) {
                    *trans.entry((o, 99, p)).or_default() += 1;
                }
            }
            prev = now;
            let jail: BTreeSet<ObjId> = s.world.lists.mixed_b.iter().copied().collect();
            let jail_in = jail.difference(&jail_before).count();
            let jail_out = jail_before.difference(&jail).count();
            println!(
                "TRIALS\t{label}\t{wk}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{opened}\t{trial}\t{acq}\t{conv}\t{none}\t{pre}\t{removed}\t{}\t{jail_in}\t{jail_out}\t{ending}\t{}",
                cust_seen.len(), snap.0, snap.1, snap.2, snap.3, by[1], by[2], by[3], by[4], by[5], by[6], by[7], after.len(), jail.len(),
                after.iter().map(|(k, v)| format!("{}{}:{}/{}/{}", if k.0 { "p" } else { "f" }, k.1, v.0, v.1, v.2)).collect::<Vec<_>>().join(",")
            );
            total[0] += cust_seen.len() as u32;
            total[1] += opened;
            total[2] += trial;
            total[3] += acq + conv + none;
            total[4] += jail_out as u32;
            total[5] += conv;
            total[6] += none;
            total[7] += acq;
            if ending != 0 {
                s.week_box = Some(String::new());
                s.processing_due = true;
            }
            s.close_week_box();
            // keep an idle player from going broke (ending 9 ends a game at about week 6)
            let p = s.player();
            let g = sim::week::gang_data_mut(&mut s.world, p);
            if g.cash < 200_000 {
                g.cash = 2_000_000;
            }
            hostile(&mut s.world);
        s.hit_the_streets();
        }
        let tr: Vec<String> = trans.iter().map(|((a, b, p), n)| format!("{}{}>{}:{n}", if *p { "p" } else { "f" }, a, b)).collect();
        println!("TRIALTRANS\t{label}\t{}", tr.join(" "));
        let ever = |st: u8| seen_states.values().filter(|v| v.contains(&st)).count();
        println!(
            "TRIALSUM\t{label}\tweeks={weeks}\tarrests_seen={}\tcases_opened={}\tcases_to_trial={}\tverdicts={} (acq {} conv {} none {})\tjail_released={}\tevents={} ever2={} ever3={} ever4={} ever5={} ever7={}",
            total[0], total[1], total[2], total[3], total[7], total[5], total[6], total[4], seen_states.len(), ever(2), ever(3), ever(4), ever(5), ever(7)
        );
    }
}
