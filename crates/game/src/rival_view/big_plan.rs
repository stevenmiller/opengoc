// SPDX-License-Identifier: GPL-3.0-or-later
//! One read of the parked game for both the big plan page and the text export.
use super::{goal_text, overlays, Art, Frame, State};
use sim::gang_ai_tree::GoalNode;
use sim::week::gang_alive;
use sim::world::{Ref, World};
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Counts {
    pub waiting: usize,
    pub out: usize,
    pub ended: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Goal {
    pub path: Vec<u8>,
    pub target: Option<usize>,
    pub counts: Counts,
}

#[derive(Debug, Clone)]
pub(super) struct Relation {
    pub gang: usize,
    pub stance: u8,
    pub previous: Option<u8>,
    pub reverse: u8,
    pub hostility: u8,
    pub power: i32,
}

#[derive(Debug, Default, Clone)]
pub(super) struct BigPlan {
    pub goals: Vec<Goal>,
    pub unlinked: Counts,
    pub relations: Vec<Relation>,
}

impl Counts {
    fn total(self) -> usize {
        self.waiting + self.out + self.ended
    }

    fn text(self) -> String {
        let unit = if self.total() == 1 { "order" } else { "orders" };
        format!("{} {unit} ({} waiting, {} handed out, {} ended)", self.total(), self.waiting, self.out, self.ended)
    }
}

/// Only the handlers which read the first byte as a gang (gang_ai.md, Territory and attacks).
fn target(node: &GoalNode, own: usize, gangs: usize) -> Option<usize> {
    let slot = match node.kind {
        26 | 54..=60 => node.data[0],
        29 => match node.data[0] & 15 {
            15 => return Some(own),
            g => g,
        },
        _ => return None,
    };
    (usize::from(slot) < gangs).then_some(usize::from(slot))
}

pub(super) fn gang_name(w: &World, g: usize) -> String {
    crate::names::first_last(w, w.gangs[g].boss).map_or_else(|| format!("Gang {g}"), |(_, last)| last.into_owned())
}

fn other_name(w: &World, g: usize) -> String {
    let name = gang_name(w, g);
    if g == usize::from(w.values.g_505) { format!("You ({name})") } else { name }
}

fn stance(i: u8) -> &'static str {
    crate::organiser::STANCES.get(usize::from(i)).copied().unwrap_or("?")
}

impl Goal {
    fn label(&self, w: &World) -> String {
        let mut name = goal_text(&self.path[self.path.len() - 1..]);
        if let Some(g) = self.target {
            let _ = write!(name, "  >  {}", other_name(w, g));
        }
        name
    }
}

impl BigPlan {
    /// Links on the boss use pre-order indices. Two siblings of the same kind can have different orders.
    pub fn read(w: &World, g: usize) -> (Self, HashMap<i16, usize>) {
        use sim::week::{ai_gang, gang_data};
        fn walk(n: &GoalNode, g: usize, gangs: usize, path: &mut Vec<u8>, out: &mut Vec<Goal>) {
            path.push(n.kind);
            out.push(Goal { path: path.clone(), target: target(n, g, gangs), counts: Counts::default() });
            for c in &n.children {
                walk(c, g, gangs, path, out);
            }
            path.pop();
        }
        let mut goals = Vec::new();
        if let Some(root) = &sim::gang_ai_turn::goal_tree(w, g).root {
            walk(root, g, w.gangs.len(), &mut Vec::new(), &mut goals);
        }
        let mut by_serial = HashMap::new();
        for l in w.obj(w.gangs[g].boss).links.iter().filter(|l| l.field == "tree.node.+0x20") {
            if let Ref::Unresolved { id, .. } = &l.target {
                by_serial.insert(*id as i16, l.at[0] as usize);
            }
        }
        let a = ai_gang(gang_data(w, g), g, w.gang_bytes());
        let relations = (0..w.gang_count()).filter(|&i| i != g && gang_alive(w, i)).map(|i| Relation {
            gang: i,
            stance: a.stance[i],
            previous: (a.stance[i] != a.prev_stance[i]).then_some(a.prev_stance[i]),
            reverse: gang_data(w, i).stance[g],
            hostility: a.hostility[i],
            power: a.power[i],
        }).collect();
        (Self { goals, unlinked: Counts::default(), relations }, by_serial)
    }

    /// Credit just the node that made the order. The order card still needs the whole path.
    pub fn count(&mut self, index: Option<usize>, state: State) -> Vec<u8> {
        let (counts, path) = match index.and_then(|i| self.goals.get_mut(i)) {
            Some(goal) => (&mut goal.counts, goal.path.clone()),
            None => (&mut self.unlinked, Vec::new()),
        };
        match state {
            State::Waiting => counts.waiting += 1,
            State::Out => counts.out += 1,
            State::Ended => counts.ended += 1,
        }
        path
    }

    pub fn write(&self, t: &mut String, w: &World) {
        let _ = writeln!(t, "  Big plan");
        if self.goals.is_empty() {
            let _ = writeln!(t, "  | No active goals");
        }
        for goal in &self.goals {
            let _ = writeln!(t, "  | {}{}: {}", "  ".repeat(goal.path.len() - 1), goal.label(w), goal.counts.text());
        }
        let _ = writeln!(t, "  Orders without an active goal: {}", self.unlinked.text());
        for r in &self.relations {
            let _ = write!(t, "  Towards {}: {}", other_name(w, r.gang), stance(r.stance));
            if let Some(prev) = r.previous {
                let _ = write!(t, " (was {})", stance(prev));
            }
            let _ = writeln!(t, ", in return {}, hostility {}, power {}", stance(r.reverse), r.hostility, r.power);
        }
    }
}

/// Mark any text too long for its column. The export always keeps the full string.
pub(super) fn fit(art: &Art, text: &str, width: i32) -> String {
    if Frame::text_width(art, text) <= width {
        return text.into();
    }
    let room = width - Frame::text_width(art, "...");
    if room < 0 { return String::new(); }
    let mut short = text;
    while Frame::text_width(art, short) > room {
        short = &short[..short.char_indices().next_back().unwrap().0];
    }
    format!("{short}...")
}

const PAPER: u32 = 0xF6EACD;
const STRIPE: u32 = 0xEDE0BE;
const DARK: u32 = 0x234642;
const RULE: u32 = 0xB29A6C;
const ROW: i32 = 18;

impl BigPlan {
    /// Leave room for all living gangs on every page, even in an eight-gang game.
    fn rows(&self, height: i32) -> usize {
        ((height - 151) / ROW - self.relations.len() as i32).max(1) as usize
    }

    pub fn pages(&self, height: i32) -> usize {
        self.goals.len().div_ceil(self.rows(height)).max(1)
    }

    pub fn page(&self, height: i32, page: usize) -> &[Goal] {
        let rows = self.rows(height);
        let start = page * rows;
        &self.goals[start..(start + rows).min(self.goals.len())]
    }

    pub fn draw(&self, f: &mut Frame, art: &Art, w: &World, gang: usize,
                (ox, oy, width, height): (i32, i32, i32, i32), page: &mut usize) -> usize {
        let pages = self.pages(height);
        *page = (*page).min(pages - 1);
        let visible = self.page(height, *page);
        let left = ox + 20;
        let right = ox + width - 20;
        let span = right - left;
        let band = |f: &mut Frame, y, h, colour| f.fill(left - 6, y, span + 12, h, colour);
        f.fill(ox, oy, width, height, crate::EDGE_C);
        f.fill(ox + 4, oy + 4, width - 8, height - 8, PAPER);
        f.rect(ox + 8, oy + 8, width - 16, height - 36, RULE);
        let ink = art.ink.replace(Some(PAPER));
        band(f, oy + 13, 25, DARK);
        let mark = |f: &mut Frame, y, g| {
            f.rect(left, y, 11, 11, crate::EDGE_C);
            f.fill(left + 1, y + 1, 9, 9, overlays::plane_rgb(w, g, &crate::plan::GANG_EDGE_COLOURS, &art.rgb));
        };
        mark(f, oy + 20, gang);
        let title = format!("BIG PLAN    /    {}    /    Week {}", gang_name(w, gang), w.week());
        let orders = self.goals.iter().map(|g| g.counts.total()).sum::<usize>() + self.unlinked.total();
        let status = format!("Goals: {}     Orders: {orders}     Page {} of {}", self.goals.len(), *page + 1, pages);
        let end = right - Frame::text_width(art, &status);
        f.text(art, left + 18, oy + 19, &fit(art, &title, end - left - 28));
        f.text(art, end, oy + 19, &status);

        let columns = [right - 229, right - 161, right - 82, right - 20];
        let numbers = |f: &mut Frame, y, c: Counts| {
            for (x, n) in columns.into_iter().zip([c.total(), c.waiting, c.out, c.ended]) {
                let label = n.to_string();
                f.text(art, x - Frame::text_width(art, &label) / 2, y, &label);
            }
        };
        art.ink.set(Some(DARK));
        band(f, oy + 41, 20, crate::PANEL);
        f.text(art, left, oy + 45, "Active goals");
        for (x, label) in columns.into_iter().zip(["Orders", "Waiting", "Handed out", "Ended"]) {
            f.text(art, x - Frame::text_width(art, label) / 2, oy + 45, label);
        }
        let top = oy + 63;
        if self.goals.is_empty() {
            f.text(art, left, top + 3, "No active goals");
        }
        let slots = visible.len().max(1) as i32;
        let pitch = (self.rows(height) as i32 * ROW / slots).min(24);
        for (i, goal) in visible.iter().enumerate() {
            let y = top + i as i32 * pitch;
            if i % 2 == 1 { band(f, y, pitch, STRIPE); }
            let ty = y + (pitch - 12) / 2;
            let depth = goal.path.len() - 1;
            let x = left + 14 * depth.min(10) as i32;
            if depth > 0 {
                f.fill(x - 9, y, 1, pitch / 2 + 1, RULE);
                f.fill(x - 9, y + pitch / 2, 6, 1, RULE);
            }
            let depth_mark = if depth > 10 { format!("[{depth}] ") } else { String::new() };
            let label = format!("{depth_mark}{}", goal.label(w));
            f.text(art, x, ty, &fit(art, &label, columns[0] - x - 30));
            numbers(f, ty, goal.counts);
        }
        let y = top + slots * pitch;
        band(f, y, 1, RULE);
        f.text(art, left, y + 5, "Orders without an active goal");
        numbers(f, y + 5, self.unlinked);

        let y = height + oy - 58 - self.relations.len() as i32 * ROW;
        let xs = [left, right - 433, right - 338, right - 243, right - 140, right - 66];
        band(f, y, 21, crate::PANEL);
        for (x, label) in xs.into_iter().zip(["Other gang", "Stance", "Last week", "In return", crate::plan::Overlay::Hostility.name(), "Power"]) {
            f.text(art, x, y + 4, label);
        }
        for (i, r) in self.relations.iter().enumerate() {
            let y = y + 23 + i as i32 * ROW;
            if i % 2 == 1 { band(f, y, ROW, STRIPE); }
            mark(f, y + 3, r.gang);
            f.text(art, left + 17, y + 3, &fit(art, &other_name(w, r.gang), xs[1] - left - 25));
            for (col, label) in [(1, stance(r.stance)), (2, r.previous.map_or("-", stance)), (3, stance(r.reverse))] {
                f.text(art, xs[col], y + 3, &fit(art, label, xs[col + 1] - xs[col] - 5));
            }
            f.text(art, xs[4], y + 3, &r.hostility.to_string());
            f.text(art, xs[5], y + 3, &fit(art, &r.power.to_string(), right - xs[5]));
        }
        art.ink.set(ink);
        pages
    }
}

#[test]
fn only_known_targets_and_the_info_flags() {
    for kind in 0..=60 {
        let mut n = GoalNode { kind, ..Default::default() };
        n.data[0] = 2;
        assert_eq!(target(&n, 1, 4), matches!(kind, 26 | 29 | 54..=60).then_some(2), "{kind}");
        n.data[0] = 9;
        assert_eq!(target(&n, 1, 4), None);
    }
    let mut n = GoalNode { kind: 29, ..Default::default() };
    n.data[0] = 0xc2;
    assert_eq!(target(&n, 1, 4), Some(2));
    n.data[0] = 0x4f;
    assert_eq!(target(&n, 1, 4), Some(1));
}
