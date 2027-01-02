// SPDX-License-Identifier: GPL-3.0-or-later
//! Incidents as they happen. A gunfight, the men who fall in it and the arrests that follow share one entry.
//! Names are copied while they still mean the same thing.
use super::{intel, Category, Entry, Journal, Level, Place};
use crate::names;
use sim::{incidents::{Cause, Incident, Kind, Person}, world::World};

/// What happens within a block and an hour of the last event belongs to the same incident.
const NEAR: i32 = 5;
pub(super) const HOUR: u32 = crate::session::WEEK_LENGTH / (5 * 13);

/// An incident that can still grow, with what its title counts.
#[derive(Clone, Default)]
pub(super) struct Scene {
    entry: usize,
    at: Place,
    tick: u32,
    /// The building that was attacked, and whether that was a loss to us.
    site: Option<(Place, bool)>,
    /// The gravest event so far, and its name for the title.
    rank: u8,
    lead: String,
    lost: usize,
    killed: usize,
    dead: usize,
    arrested: usize,
}

const DEATH: u8 = 3;
const ARREST: u8 = 4;

impl Scene {
    fn title(&self) -> String {
        if self.rank == ARREST {
            return if self.arrested == 1 { self.lead.clone() } else { format!("Arrested - {} of our crew", self.arrested) };
        }
        let deaths = [(self.lost, "lost"), (self.killed, "killed"), (self.dead, "dead")];
        // One death is told by name. The count would say it twice.
        let named = self.rank == DEATH && deaths.iter().map(|d| d.0).sum::<usize>() == 1;
        let counts: Vec<_> = deaths.into_iter().filter(|_| !named).chain([(self.arrested, "in custody")])
            .filter(|c| c.0 > 0).map(|(n, what)| format!("{n} {what}")).collect();
        match (self.rank == DEATH && !named, counts.is_empty()) {
            (true, _) => format!("Fight - {}", counts.join(", ")),
            (_, true) => self.lead.clone(),
            _ => format!("{}, {}", self.lead, counts.join(", ")),
        }
    }
}

/// Day and hour as the clock panel shows them.
pub(super) fn time(tick: u32, start: u32) -> String {
    let (_, hour, day) = crate::clock::hands(tick, start, crate::session::WEEK_LENGTH);
    format!("{}  Hour {}", ["Mon", "Tue", "Wed", "Thu", "Fri"][day as usize], hour + 1)
}

/// "On the corner of ...", as the papers put it.
pub(super) fn address(w: &World, (x, y): Place) -> String {
    let place = sim::news::Ctx::new(w, names::all()).place(x, y);
    let mut rest = place.chars();
    rest.next().map_or_else(String::new, |c| c.to_uppercase().chain(rest).collect())
}

/// The building on a tile, if there is one.
pub(super) fn building(w: &World, (x, y): Place) -> Option<String> {
    Some(sim::news::tile_name(w, x, y)).filter(|name| name != "Unknown")
}

pub(super) fn on_map(w: &World, (x, y): Place) -> bool {
    let c = &w.game.city;
    (0..c.blocks_w as i32 * 5).contains(&x) && (0..c.blocks_h as i32 * 5).contains(&y)
}

fn known(p: &Person, me: usize) -> bool {
    p.gang == Some(me as u8) || (me < 8 && p.known & (1 << me) != 0)
}

fn agency(p: &Person) -> Option<&'static str> {
    match p.class {
        0x11 | 0x12 => Some("police"),
        0x13 | 0x14 => Some("FBI"),
        _ => None,
    }
}

/// The papers print names. Whose man he was is another matter.
fn identity(w: &World, me: usize, p: &Person, full: bool) -> String {
    let name = p.name(names::all()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Someone".into());
    let side = match p.gang {
        Some(g) if usize::from(g) == me => Some("our crew".into()),
        Some(g) if full || known(p, me) => Some(format!("{}'s gang", intel::rival_name(w, g.into()))),
        _ => agency(p).map(Into::into),
    };
    match side {
        Some(side) => format!("{name} ({side})"),
        None => name,
    }
}

/// One event in a sentence or two. Without `full` it leaves out what nobody could have told us.
fn tell(w: &World, me: usize, e: &Incident, full: bool) -> String {
    let who = e.victim.as_ref().map_or_else(|| "Someone".into(), |v| identity(w, me, v, full));
    // Officers go by their agency. A stranger stays unknown.
    let actor = e.actor.as_ref().and_then(|a| {
        if full || (known(a, me) && agency(a).is_none()) { Some(identity(w, me, a, full)) } else { agency(a).map(|a| format!("the {a}")) }
    });
    let culprit = |role: &str| actor.as_ref().map_or_else(|| format!("{role} unknown."), |a| format!("{role} - {a}."));
    let by = |deed: String| actor.as_ref().map_or_else(|| format!("{deed}."), |a| format!("{deed} by {a}."));
    let place = building(w, (e.x.into(), e.y.into()));
    match e.kind {
        Kind::Attack(cause) => {
            let what = match cause {
                Cause::Fire => "Arson",
                Cause::Explosion => "Bombing",
                Cause::Smash => "Damage",
                _ => "Attack",
            };
            let ours = Some(me as u8);
            let place = place.unwrap_or_else(|| "building".into());
            let site = match (e.target_gang, &e.victim) {
                (g, Some(v)) if g == ours && v.gang == ours => format!("our {place}"),
                (g, _) if g == ours => format!("the {place} under our protection"),
                (Some(g), Some(v)) if full || known(v, me) => format!("{}'s {place}", intel::rival_name(w, g.into())),
                _ => format!("the {place}"),
            };
            format!("{what} at {site}. {}", culprit("Attacker"))
        }
        Kind::Death(cause) => {
            let how = match cause {
                Cause::Fire => "died from burns",
                Cause::Explosion => "died in a bombing",
                Cause::Gunfire => "was shot dead",
                Cause::Hit => "was killed in a hit",
                Cause::Clash => "was killed in a fight",
                _ => "died",
            };
            // The line for the fire or the bomb already says who set it.
            let blast = matches!(cause, Cause::Fire | Cause::Explosion);
            if blast && !full { format!("{who} {how}.") } else { format!("{who} {how}. {}", culprit("Killer")) }
        }
        Kind::Kidnap => format!("{who} was taken captive. {}", culprit("Captor")),
        Kind::Arrest => by(format!("{who} was arrested")),
        Kind::Raid => by(format!("Raid on {}", place.map_or(who, |place| format!("the {place}")))),
    }
}

/// How grave it is, the photograph, and a short name for the list.
fn headline(w: &World, e: &Incident, loss: bool, deed: bool) -> (u8, Category, String) {
    let person = e.victim.as_ref().and_then(|v| v.name(names::all())).filter(|n| !n.trim().is_empty());
    let person = person.unwrap_or_else(|| "a stranger".into());
    let place = building(w, (e.x.into(), e.y.into()));
    match e.kind {
        Kind::Raid => {
            let federal = e.actor.as_ref().is_some_and(|a| matches!(a.class, 0x13 | 0x14));
            (0, Category::Law, format!("{} raid - {}", if federal { "FBI" } else { "Police" }, place.unwrap_or(person)))
        }
        Kind::Attack(cause) => {
            let what = match (cause, loss) {
                (Cause::Fire, true) => "Arson",
                (Cause::Fire, false) => "Torched",
                (Cause::Explosion, true) => "Bombing",
                (Cause::Explosion, false) => "Bombed",
                (Cause::Smash, true) => "Damage",
                (Cause::Smash, false) => "Smashed up",
                (_, true) => "Attack",
                (_, false) => "Struck",
            };
            (1, Category::Violence, format!("{what} - {}", place.as_deref().unwrap_or("a building")))
        }
        Kind::Kidnap => (2, Category::Violence, format!("{} - {person}", if loss { "Kidnapped" } else { "Taken captive" })),
        Kind::Death(_) => {
            let what = match (loss, deed) { (true, _) => "Lost", (_, true) => "Killed", _ => "Dead" };
            (DEATH, Category::Crew, format!("{what} - {person}"))
        }
        Kind::Arrest => (ARREST, Category::Law, format!("Arrested - {person}")),
    }
}

impl Journal {
    pub(super) fn note(&mut self, w: &World, me: usize, week: u32, start: u32, e: &Incident) {
        let ours = Some(me as u8);
        let at = (i32::from(e.x), i32::from(e.y));
        let gang = |p: &Option<Person>| p.as_ref().and_then(|p| p.gang);
        let loss = e.target_gang == ours || gang(&e.victim) == ours;
        let deed = gang(&e.actor) == ours;
        // Anything after the book was read gets a line of its own, so that it shows up as new. So does the next
        // building to be attacked.
        let far = |s: &Scene| (at.0 - s.at.0).abs().max((at.1 - s.at.1).abs());
        let near = (0..self.scenes.len()).rev().filter(|&k| {
            let s = &self.scenes[k];
            let next = matches!(e.kind, Kind::Attack(_)) && s.site.is_some_and(|(site, _)| site != at);
            s.entry >= self.read && !next && e.tick.wrapping_sub(s.tick) <= HOUR && far(s) <= NEAR
        }).min_by_key(|&k| far(&self.scenes[k]));
        // Whoever died in the attack on our shop is found there, whether or not he was one of us.
        let found = matches!(e.kind, Kind::Death(_)) && gang(&e.victim).is_none()
            && self.scenes.iter().any(|s| s.site == Some((at, true)) && e.tick.wrapping_sub(s.tick) <= HOUR);
        let [public, full] = [false, true].map(|full| tell(w, me, e, full));
        if !(loss || deed || found) {
            // Nobody told us. It may not touch anything but the cheat's account of an incident we know of.
            if let Some(k) = near { self.entries[self.scenes[k].entry].add("", &full); }
            return;
        }
        let k = near.unwrap_or_else(|| {
            let mut entry = Entry::new(Level::Routine, Category::Violence, "");
            entry.time = Some(time(e.tick, start));
            if on_map(w, at) { entry = entry.at([at]).line(address(w, at)); }
            self.append(week, [entry]);
            self.scenes.push(Scene { entry: self.entries.len() - 1, rank: u8::MAX, ..Default::default() });
            self.scenes.len() - 1
        });
        let scene = &mut self.scenes[k];
        let entry = &mut self.entries[scene.entry];
        (scene.at, scene.tick) = (at, e.tick);
        if loss || found { entry.level = Level::Urgent; }
        match e.kind {
            Kind::Attack(_) => scene.site = Some((at, loss)),
            Kind::Death(_) if gang(&e.victim) == ours => scene.lost += 1,
            Kind::Death(_) if deed => scene.killed += 1,
            Kind::Death(_) => scene.dead += 1,
            Kind::Arrest => scene.arrested += 1,
            _ => {}
        }
        // Rival watch lists it as well, once our people know which gang it was.
        let rival = e.actor.iter().chain(&e.victim).filter(|p| known(p, me)).filter_map(|p| p.gang).find(|&g| Some(g) != ours);
        if let Some(g) = rival.and_then(|g| w.gangs.get(usize::from(g))) { entry.rival = w.obj(g.boss).data.game_id(); }
        let (rank, category, lead) = headline(w, e, loss, deed);
        if rank < scene.rank { (scene.rank, entry.category, scene.lead) = (rank, category, lead); }
        entry.title = scene.title();
        // Everybody in the building reports the same raid.
        let once = |line: &str, account: &str| if account.lines().any(|l| l == line) { String::new() } else { line.into() };
        let (public, full) = (once(&public, &entry.detail), once(&full, entry.text(true)));
        entry.add(&public, &full);
    }
}
