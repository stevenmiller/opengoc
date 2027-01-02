// SPDX-License-Identifier: GPL-3.0-or-later
//! Rival watch. Everybody can see who is at odds with us. Which of our addresses a gang has, and how it came by
//! them, is for the GU51 cheat. A rival who knows the front beside our office has not found the office.
use super::{live, Category, Entry, Level, Place};
use crate::{names, organiser::reports};
use formats::save::city::Tile;
use serde::{Deserialize, Serialize};
use sim::{incidents::{Discovery as Mark, DiscoveryMethod as Via, Person}, world::World};

/// The last of the five stances.
pub(super) const WAR: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rival {
    pub(super) slot: usize,
    /// A successor can take over the same slot. He starts with a clean sheet.
    pub(super) boss: Option<u32>,
    pub(super) name: String,
    pub(super) stance: u8,
    /// The addresses of ours this gang has. Our office comes first, then rackets, then shops.
    pub(super) sites: Vec<(Place, String)>,
}

pub(super) fn rival_name(w: &World, slot: usize) -> String {
    if let Some((first, last)) = w.gangs.get(slot).and_then(|g| names::first_last(w, g.boss)) {
        if !last.trim().is_empty() {
            return first.trim().chars().next().map_or_else(|| last.to_string(), |c| format!("{c}. {last}"));
        }
        if !first.trim().is_empty() {
            return first.into_owned();
        }
    }
    format!("Gang {}", slot + 1)
}

pub(super) fn stance(index: u8) -> &'static str {
    crate::organiser::STANCES.get(usize::from(index)).copied().unwrap_or("?")
}

/// Same controller test as GangIntel_update (0x6DEED0). A shop that only pays us protection is not our business.
fn operations(w: &World, me: usize) -> impl Iterator<Item = (Place, &Tile)> {
    let width = w.game.city.blocks_w as i32;
    w.tile_links.iter().filter_map(move |link| {
        let o = w.obj(link.f_2c.obj()?);
        if !matches!(o.class.type_id(), Some(0x1C..=0x1F)) || (o.data.hood_base()?.flags & 31) as usize != me || width <= 0 {
            return None;
        }
        let tile = w.game.city.blocks.get(link.block as usize)?.tiles.get(usize::from(link.tile))?;
        if !matches!(tile.kind, 2 | 3 | 6 | 7 | 9) || (matches!(tile.kind, 3 | 9) && tile.a != -1) {
            return None;
        }
        let x = link.block as i32 % width * 5 + i32::from(link.tile % 5);
        let y = link.block as i32 / width * 5 + i32::from(link.tile / 5);
        Some(((x, y), tile))
    })
}

pub(super) fn snapshot(w: &World, me: usize) -> Vec<Rival> {
    if me >= w.gang_count() || !sim::week::gang_alive(w, me) {
        return vec![];
    }
    let home = &sim::week::gang_data(w, me).pos_2d0;
    let hq = (i32::from(home.x), i32::from(home.y));
    // The property lists are rebuilt weekly. Follow the live controllers instead.
    let mut ours: Vec<_> = operations(w, me).filter(|&(pos, _)| pos != hq).map(|(pos, tile)| (tile.kind != 2, pos)).collect();
    ours.sort_unstable();
    ours.dedup();
    (0..w.gang_count()).filter(|&slot| slot != me && sim::week::gang_alive(w, slot)).map(|slot| {
        let facts = sim::gang_ai_handlers3::hit_boss_input(w, slot, me as u8);
        let shops = ours.iter().filter(|s| sim::gang_bits::knows_at(w, s.1.0, s.1.1, slot));
        let shops = shops.map(|s| (s.1, sim::news::tile_name(w, s.1.0, s.1.1)));
        Rival {
            slot, boss: w.obj(w.gangs[slot].boss).data.game_id(), name: rival_name(w, slot), stance: facts.stance,
            sites: facts.hq_known.then(|| (hq, "Our office".into())).into_iter().chain(shops).collect(),
        }
    }).collect()
}

/// How a rival came by one of our addresses. Written down as it happens, since a look at the map later on shows
/// who knows a place but not who gave it away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Discovery {
    pub(super) slot: usize,
    pub(super) boss: Option<u32>,
    pub(super) pos: Place,
    pub(super) week: u32,
    pub(super) time: String,
    pub(super) who: String,
    pub(super) how: String,
}

impl Discovery {
    pub(super) fn matches(&self, rival: &Rival, pos: Place) -> bool {
        (self.slot, self.boss, self.pos) == (rival.slot, rival.boss, pos)
    }

    /// The same boss still has the address, and the business is still ours.
    pub(super) fn current(&self, rivals: &[Rival]) -> bool {
        rivals.iter().any(|r| self.matches(r, self.pos) && r.sites.iter().any(|s| s.0 == self.pos))
    }

    pub(super) fn record(w: &World, mark: Mark, week: u32, start: u32, closing: bool) -> Self {
        let (stranger, how) = match mark.method {
            Via::Approach { order } => ("A visitor", match order.map(reports::card_class).unwrap_or(0) {
                0 => "Came to the door. The order is not on file.".into(),
                class => format!("Came to the door on an order to {}.", reports::class_name(class).to_lowercase()),
            }),
            Via::Explore => ("A scout", "Searched the building.".into()),
            Via::Front { x, y, stealth, rating, threshold } => ("A scout", format!(
                "Searched the {} next door. Stealth {stealth} plus building rating {rating} beat {threshold}.", sim::news::tile_name(w, x, y))),
            Via::Newspaper { construction: true } => ("The papers", "Printed a notice of the building work.".into()),
            Via::Newspaper { .. } => ("The papers", "Printed a story about the takeover.".into()),
            Via::Captive { assault: true } => ("A captive", "Talked after a beating.".into()),
            Via::Captive { .. } => ("A captive", "Talked while being held.".into()),
            Via::Control => ("A manager", "Took over a property on the same block.".into()),
        };
        let time = match mark.method {
            Via::Newspaper { .. } => "The weekly paper".into(),
            _ if closing => "End of the week".into(),
            _ => live::time(mark.tick, start),
        };
        let who = mark.actor.as_ref().and_then(|p| recorded_name(w, p)).unwrap_or_else(|| stranger.into());
        Self { slot: mark.slot, boss: mark.boss, pos: (mark.x, mark.y), week, time, who, how }
    }
}

/// The nickname is only on the live person. The weekly turn can replace him, so check that he is still the same.
fn recorded_name(w: &World, p: &Person) -> Option<String> {
    let saved = p.name(names::all()).filter(|s| !s.trim().is_empty())?;
    if matches!(p.class, 0x1c..=0x1f) && w.objects.get(p.id.index()).and_then(|o| o.data.game_id()) == Some(p.game_id) {
        if let Some((first, nick, last)) = names::parts(w, p.id) {
            if !nick.trim().is_empty() && saved == format!("{first} {last}") {
                return Some(format!("{first} '{nick}' {last}"));
            }
        }
    }
    Some(saved)
}

/// The cheat's page on one rival. Every address of ours that the gang has.
pub(super) fn file(rival: &Rival, sources: &[Discovery]) -> Entry {
    let mut page = Entry::new(Level::Urgent, Category::Intel, &rival.name).secret().at(rival.sites.iter().map(|s| s.0));
    if rival.sites.is_empty() { page = page.line("This gang has none of our addresses."); }
    for (pos, name) in &rival.sites {
        let site = format!("{name} at {}, {}", pos.0, pos.1);
        page = match sources.iter().find(|s| s.matches(rival, *pos)) {
            Some(s) => page.line(format!("{site}\tWeek {}  {}", s.week, s.time)).line(format!("{} - {}", s.who, s.how)),
            None => page.line(format!("{site}\tNo record")),
        };
    }
    page
}

/// What the gangs learned in one week, for the cheat.
pub(super) fn found(rivals: &[Rival], sources: &[Discovery], week: u32) -> Option<Entry> {
    let fresh: Vec<_> = rivals.iter().flat_map(|r| r.sites.iter().map(move |s| (r, s)))
        .filter_map(|(r, s)| Some((r, s, sources.iter().find(|d| d.week == week && d.matches(r, s.0))?))).collect();
    let title = format!("Rivals found {}", super::counted(fresh.len(), "address", "addresses"));
    let page = Entry::new(Level::Important, Category::Intel, title).secret().at(fresh.iter().map(|(_, s, _)| s.0));
    (!fresh.is_empty()).then(|| fresh.iter().fold(page, |page, (r, s, d)| {
        page.line(format!("{} - {}\t{}", r.name, s.1, d.time)).line(format!("{} - {}", d.who, d.how))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rival(slot: usize, boss: u32, sites: &[Place]) -> Rival {
        Rival { slot, boss: Some(boss), name: format!("Rival {slot}"), stance: 1, sites: sites.iter().map(|&p| (p, "Shop".into())).collect() }
    }

    fn source(slot: usize, boss: u32, pos: Place, week: u32, who: &str) -> Discovery {
        Discovery { slot, boss: Some(boss), pos, week, time: "Day three".into(), who: who.into(), how: "A visit.".into() }
    }

    #[test]
    fn an_address_belongs_to_one_boss_and_one_gang() {
        let rivals = [rival(1, 1, &[(4, 5), (1, 2)]), rival(2, 2, &[(4, 5)])];
        let sources = [source(1, 9, (4, 5), 4, "Old boss"), source(2, 2, (4, 5), 4, "Other crew"), source(1, 1, (4, 5), 3, "The scout")];
        assert_eq!(sources.iter().map(|s| s.current(&rivals)).collect::<Vec<_>>(), [false, true, true]);
        assert!(!sources[2].current(&[rival(1, 1, &[(1, 2)])]));
        let page = file(&rivals[0], &sources);
        assert_eq!(page.places, [(4, 5), (1, 2)]);
        assert!(page.hidden && page.detail.contains("The scout") && page.detail.contains("Shop at 1, 2\tNo record"));
        assert!(!page.detail.contains("Old boss") && !page.detail.contains("Other crew"));
        // The weekly note lists only what was learned that week.
        let note = found(&rivals, &sources, 4).unwrap();
        assert!(note.hidden && note.detail.contains("Other crew") && !note.detail.contains("scout"));
        assert_eq!(note.places, [(4, 5)]);
        assert!(found(&rivals, &sources, 5).is_none());
    }

    #[test]
    fn a_front_does_not_reveal_the_office_and_extra_gangs_use_their_own_bits() {
        use formats::save::city::TileBody;
        use sim::world::Ref;
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return };
        let scene = formats::save::parse(&g.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(scene, formats::tables::Tables::load(&g).unwrap());
        let locate = |kind| {
            let l = w.tile_links.iter().find(|l| {
                let t = &w.game.city.blocks[l.block as usize].tiles[usize::from(l.tile)];
                t.kind == kind && t.a == -1
            }).unwrap();
            let width = w.game.city.blocks_w as i32;
            let pos = (l.block as i32 % width * 5 + i32::from(l.tile % 5), l.block as i32 / width * 5 + i32::from(l.tile / 5));
            (l.block as usize, usize::from(l.tile), pos)
        };
        let (b, k, shop) = locate(3);
        let (hb, hk, hq) = locate(2);
        let player = w.gangs[1].boss;
        let home = &mut sim::week::gang_data_mut(&mut w, 1).pos_2d0;
        (home.x, home.y) = (hq.0 as i16, hq.1 as i16);
        w.gangs.push(w.gangs[0].clone());
        w.game.city.g_20c[4] = 1;
        let link = w.tile_links.find_mut(b, k).unwrap();
        link.f_30 = Ref::To(player);
        link.f_2c = Ref::Null;
        let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body else { unreachable!() };
        building.bits_28 = 1;
        let TileBody::Kind2 { building, .. } = &mut w.game.city.blocks[hb].tiles[hk].body else { unreachable!() };
        building.bits_28 = 0x10; // Closed. This is not the fifth gang's knowledge bit.
        let has = |w: &World, slot, pos| snapshot(w, 1).iter().find(|r| r.slot == slot).unwrap().sites.iter().any(|s| s.0 == pos);
        assert!(!has(&w, 0, shop), "ownership alone must not expose a business");
        w.tile_links.find_mut(b, k).unwrap().f_2c = Ref::To(player);
        assert!(has(&w, 0, shop));
        assert!(!has(&w, 0, hq) && !has(&w, 4, hq));
        sim::gang_bits::tile_mark(&mut w, hb, hk, 4);
        assert!(has(&w, 4, hq) && !has(&w, 4, shop));
        w.game.city.g_20c[4] = 0;
        assert!(snapshot(&w, 1).iter().all(|r| !matches!(r.slot, 1 | 4)));
    }
}
