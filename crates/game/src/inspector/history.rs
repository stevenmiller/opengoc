// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the actual City Plan positions. No re-simulation, input injection or save/reload.
use super::{records, Art, Frame, Session};
use crate::{plan, rival_view};
use sim::world::{ObjId, World};

#[derive(Default)]
pub(crate) struct History {
    current: Option<Box<Reel>>,
    pub(super) last: Option<Box<Reel>>,
}

impl History {
    pub fn before_tick(&mut self, s: &Session) {
        if self.current.is_none() {
            self.current = Some(Box::new(Reel::start(s)));
        }
    }

    pub fn after_tick(&mut self, s: &Session, ended: bool) {
        if ended {
            self.last = self.current.take();
            // Start on a member who moved, not a commander who stayed at headquarters.
            if let Some(reel) = &mut self.last {
                for (_, tracks) in &mut reel.gangs {
                    tracks.sort_by_key(|t| std::cmp::Reverse(t.changes.len()));
                }
            }
        } else if let Some(r) = &mut self.current {
            r.sample(&s.world);
        }
    }
}

type Point = (i32, i32);

struct Track {
    id: ObjId,
    changes: Vec<(u32, Option<Point>)>,
}

impl Track {
    fn sample(&mut self, w: &World, tick: u32) {
        let data = &w.obj(self.id).data;
        let pos = data.entity().filter(|_| !w.is_removed(self.id) && !matches!(data.life_state(), Some(2 | 3)))
            .map(|e| &e.pos).filter(|p| p.x >= 0 && p.y >= 0)
            .map(|p| (plan::plan_px(p.x, p.f_4), plan::plan_px(p.y, p.f_5)));
        if self.changes.last().is_none_or(|(_, prev)| *prev != pos) {
            self.changes.push((tick, pos));
        }
    }

    fn at(&self, tick: u32) -> Option<Point> {
        let end = self.changes.partition_point(|&(t, _)| t <= tick);
        self.changes[..end].last()?.1
    }
}

pub(super) struct Reel {
    opening: World,
    gangs: Vec<(usize, Vec<Track>)>,
    tick: u32,
}

impl Reel {
    pub fn start(s: &Session) -> Self {
        let w = &s.world;
        let mut gangs = vec![];
        for g in rival_view::rivals(w) {
            let mut tracks = vec![];
            for lt in rival_view::gang_plans(w, g).lts {
                for id in std::iter::once(lt.lt).chain(crate::organiser::squad_rows(w, lt.lt)) {
                    let mut t = Track { id, changes: Vec::new() };
                    t.sample(w, 0);
                    tracks.push(t);
                }
            }
            if !tracks.is_empty() { gangs.push((g, tracks)); }
        }
        Self { opening: w.clone(), gangs, tick: 0 }
    }

    pub fn sample(&mut self, w: &World) {
        self.tick += 1;
        for (_, tracks) in &mut self.gangs {
            for track in tracks { track.sample(w, self.tick); }
        }
    }

    pub fn len(&self) -> u32 { self.tick }

    pub fn available(&self) -> bool { !self.gangs.is_empty() }

    pub fn draw(&self, f: &mut Frame, art: &Art, gang: usize, member: usize, tick: u32) {
        let w = &self.opening;
        let (g, tracks) = &self.gangs[gang % self.gangs.len()];
        let who = &tracks[member % tracks.len()];
        let points: Vec<_> = tracks.iter().filter_map(|t| {
            let (px, py) = t.at(tick)?;
            Some(plan::Marker { id: t.id, kind: plan::MarkerKind::Person,
                px, py, gang: Some(*g), dot: plan::gang_colour(w, *g) })
        }).collect();
        let mut v = plan::View { x: 0, y: 71, w: f.w, h: f.h - 108, sx: 0, sy: 0 };
        let here = who.at(tick);
        let centre = here.or_else(|| points.first().map(|p| (p.px, p.py))).unwrap_or_default();
        v.centre(centre.0, centre.1, w);
        plan::draw(f, art, w, &v, plan::Overlay::None, Some(&points), Some(plan::Selection::Object(who.id)));
        if let Some((x, y)) = here {
            let (x, y) = (x - v.sx + v.x, y - v.sy + v.y);
            f.rect(x - 8, y - 8, 17, 17, 0xFFF4AB);
            f.rect(x - 9, y - 9, 19, 19, 0x302115);
        }
        let off = if here.is_none() { "  (off map)" } else { "" };
        let label = format!("Week {}    /    {}    /    {}{off}    /    Tick {tick} of {}",
            w.week() + 1, records::name(w, w.gangs[*g].boss), records::name(w, who.id), self.tick);
        f.text(art, 16, 48, &label);
        f.fill(0, f.h - 37, f.w, 4, crate::BG);
        f.fill(0, f.h - 37, (u64::from(tick) * f.w as u64 / u64::from(self.tick.max(1))) as i32, 4, 0xBC5D34);
    }
}
