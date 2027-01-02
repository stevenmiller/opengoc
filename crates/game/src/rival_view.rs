// SPDX-License-Identifier: GPL-3.0-or-later
//! The rival gangs' plans of the week in the player's own organiser (`--debug-info`; not in the original;
//! docs/systems/frontend.md "Rival plans").
//!
//! A computer gang makes its plans in the week processing, right after the player's streets button, and its
//! lieutenants carry them out during the week. So there is something to see while a week runs and nothing before.
//!
//! The view never touches the game being played. Opening it parks the live [`Session`] as it is and shows an
//! organiser on a **copy** in which that gang is the local player. Going back drops the copy and puts the parked
//! session in place, with the main thread's generator (crt.rs) and the overlay settings as they were. Nothing done in
//! the view can reach the game: the clock stands still, and [`Organiser::watching`] refuses every button that would
//! change something, save, load or leave.
//!
//! What the copy shows is what the game holds. The organiser reads a lieutenant's given plans `+0x200`; during the
//! week the plans are his week copies `+0x258` ([`PlanList::Week`]), so the copy gets those in place of the given
//! ones. What is gone by then cannot be shown: a change of protection level (type 5) is carried out at once and never
//! becomes a week copy, a plan whose target died is dropped, and a week copy loaded from a save has lost its target
//! ([`sim::plans::world::WEEK_FIELDS`]).

mod big_plan;

use big_plan::{fit, gang_name, BigPlan};
use crate::gfx::{Art, Frame};
use crate::organiser::{reports, Organiser};
use crate::session::Session;
use crate::{crt, overlays, Ui};
use formats::save::objects::person::Plan;
use sim::plans::world::{plan_link, PlanList, WEEK_FIELDS};
use sim::rng::CrtRng;
use sim::week::{gang_alive, gang_is_ai};
use sim::world::{Link, ObjData, ObjId, Ref, World};
use std::fmt::Write;

const VK_TAB: u32 = 0x09;
const VK_ESC: u32 = 0x1B;
const VK_SHIFT: i32 = 0x10;

/// The lieutenants one organiser shows (its eight tabs).
const TABS: usize = 8;

/// Where the player wants to go; done by [`apply`] outside the frame's input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The next (1) or previous (-1) rival; past either end the game again.
    Step(i32),
    /// This gang.
    Gang(usize),
    /// The next eight lieutenants of the gang shown.
    MoreLieutenants,
    /// Switch between orders and the big plan.
    Toggle,
    /// A zero-based page of the current tree.
    Page(usize),
    /// The game.
    Back,
}

/// The view while it is open ([`Ui::rival`]).
pub struct RivalView {
    /// The game being played, untouched until the view closes.
    pub live: Session,
    /// The main thread's generator when the view opened: the organiser's portraits reseed it.
    main: CrtRng,
    /// The overlay settings (business type, mode, lieutenant) when the view opened: the organiser's maps share them.
    overlay: (i32, u8, usize),
    pub gang: usize,
    /// The first lieutenant shown (a multiple of [`TABS`]).
    first: usize,
    plans: GangPlans,
    /// None shows the orders, Some shows this page of the goal tree.
    page: Option<usize>,
    /// The places of the bar's buttons in the last frame.
    buttons: Vec<((i32, i32, i32, i32), Ask)>,
}

impl RivalView {
    /// `App_restore` 0x72D4E0 while the view is open: the parked game's sim thread is a new one too (crt.rs). It is not
    /// the world a [`crt::enter`] region holds, so its generator is set here.
    pub fn restart_sim(&mut self) {
        self.live.world.crt = CrtRng::default();
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The plans

/// How far an order is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// No man has it yet.
    Waiting,
    /// In a man's orders (`+0x54`; most are from the start of the week).
    Out,
    /// It has ended, whatever came of it (`+0x50`, `Lieutenant_order_done` 0x495770).
    Ended,
}

impl State {
    pub fn text(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Out => "handed out",
            State::Ended => "ended",
        }
    }
}

/// One order of the week.
#[derive(Debug, Clone)]
pub struct WeekOrder {
    pub plan: Plan,
    /// The links of [`WEEK_FIELDS`]: target, preferred person, car.
    links: [Option<ObjId>; 3],
    pub state: State,
    /// The goals it serves, the gang's main goal first (`GOAL_NAMES` types); empty when no goal names it.
    pub goals: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct LtPlans {
    pub lt: ObjId,
    pub orders: Vec<WeekOrder>,
}

#[derive(Debug, Clone)]
pub struct GangPlans {
    pub gang: usize,
    pub lts: Vec<LtPlans>,
    big: BigPlan,
}

/// Everything gang `g`'s lieutenants have to do this week, in the order of the organiser's tabs.
pub fn gang_plans(w: &World, g: usize) -> GangPlans {
    let (mut big, goals) = BigPlan::read(w, g);
    let boss = w.obj(w.gangs[g].boss);
    let lts = boss.child_list("t1f_a").iter().chain(boss.child_list("t1f_b")).map(|&lt| {
        let week = if let ObjData::T1F(f) = &w.obj(lt).data { PlanList::Week.of(f).as_slice() } else { &[] };
        let orders = week.iter().enumerate().map(|(k, p)| {
            let state = match (p.f_54, p.f_50) {
                (_, 1..) => State::Ended,
                (1.., 0) => State::Out,
                (0, 0) => State::Waiting,
            };
            WeekOrder {
                plan: p.clone(),
                links: WEEK_FIELDS.map(|field| plan_link(w, lt, field, k)),
                state,
                goals: big.count(goals.get(&p.head.f_04).copied(), state),
            }
        });
        LtPlans { lt, orders: orders.collect() }
    });
    GangPlans { gang: g, lts: lts.collect(), big }
}

/// The names of `goals`, the gang's main goal first.
fn goal_text(goals: &[u8]) -> String {
    let names = &*sim::gang_ai_goals::GOAL_NAMES;
    goals.iter().map(|&k| names.get(usize::from(k)).copied().unwrap_or("?")).collect::<Vec<_>>().join(" > ")
}

// ---------------------------------------------------------------------------------------------------------------
// The copy

/// The living computer gangs other than the local player's.
pub fn rivals(w: &World) -> Vec<usize> {
    (0..w.gangs.len()).filter(|&g| g != usize::from(w.values.g_505) && gang_alive(w, g) && gang_is_ai(w, g)).collect()
}

/// A copy of the game being played with gang `p.gang` as the local player, its lieutenants from `first` on in the
/// organiser's tabs and their week's orders where the organiser looks for orders.
fn copy(live: &Session, p: &GangPlans, first: usize) -> Session {
    let mut world = live.world.clone();
    world.values.g_505 = p.gang as u8;
    // what waits for the loudspeakers belongs to the game being played
    world.sound_events.clear();
    world.speech_events.clear();
    world.message_log.beep = false;
    let given = PlanList::Given.fields();
    for l in &p.lts {
        let o = world.obj_mut(l.lt);
        o.links.retain(|x| !given.contains(&x.field));
        for (k, order) in l.orders.iter().enumerate() {
            for (field, to) in given.into_iter().zip(order.links) {
                if let Some(to) = to {
                    o.links.push(Link { field, at: [k as u32, 0, 0], target: Ref::To(to) });
                }
            }
        }
        if let ObjData::T1F(f) = &mut o.data {
            *PlanList::Given.of_mut(f) = l.orders.iter().map(|x| x.plan.clone()).collect();
        }
    }
    // the tabs show the first eight lieutenants of the two lists
    if first > 0 {
        let boss = world.gangs[p.gang].boss;
        let mut skip = first;
        for c in world.obj_mut(boss).children.iter_mut().filter(|c| c.field == "t1f_a" || c.field == "t1f_b") {
            let n = skip.min(c.ids.len());
            c.ids.rotate_left(n);
            let keep = c.ids.len() - n;
            c.ids.truncate(keep);
            skip -= n;
        }
    }
    Session {
        world,
        tick: live.tick.clone(),
        opts: live.opts.clone(),
        week_box: None,
        last_report: None,
        source: live.source.clone(),
        raw: Vec::new(),
        saved_balance_rules: live.saved_balance_rules,
        save_mode: live.save_mode,
        data_changed: live.data_changed,
        game_over: None,
        hof_rank: live.hof_rank,
        clock: None,
        processing_due: false,
        proc_step: None,
        proc_marks: None,
        paper: live.paper.clone(),
        launch_leader: None,
        launch: live.launch.clone(),
        local: None,
        journal: None,
        diplomacy: Default::default(),
        wont_pay: None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Opening, stepping, closing

/// The view opens only from the running week, with nothing open that waits for an answer.
fn can_open(s: &Session, ui: &Ui) -> bool {
    ui.debug_info
        && !s.world.shared
        && ui.organiser.is_none()
        && ui.picking.is_none()
        && ui.week_proc.is_none()
        && ui.quit.is_none()
        && ui.merger.is_none()
        && ui.leave.is_none()
        && s.world.gang_merger.pending.is_none()
        && s.week_box.is_none()
        && s.game_over.is_none()
        && !s.processing_due
}

/// Rival navigation, B for the big plan and PgUp / PgDn within it. Esc goes straight back.
pub fn key(s: &Session, ui: &mut Ui, k: u32) -> bool {
    let vk = k & 0xFFFF;
    if vk == VK_ESC && ui.rival.is_some() {
        ui.rival_ask = Some(Ask::Back);
        return true;
    }
    if let Some(v) = &ui.rival {
        let ask = match (vk, v.page) {
            (0x42, Some(_)) => Some(Ask::Toggle),
            (0x42, None) if !ui.organiser.as_ref().is_some_and(|o| o.edit_focus()) => Some(Ask::Toggle),
            (0x21, Some(page)) => Some(Ask::Page(page.saturating_sub(1))),
            (0x22, Some(page)) => Some(Ask::Page(page + 1)),
            (VK_TAB | 0x4F | 0x78, _) => None,
            (_, Some(_)) => return true, // no keys to the organiser underneath
            _ => None,
        };
        if let Some(a) = ask {
            if k & platform::KEY_REPEAT == 0 {
                ui.rival_ask = Some(a);
            }
            return true;
        }
    }
    // (the player's own organiser keeps the key)
    if vk != VK_TAB || !ui.debug_info || s.world.shared || (ui.organiser.is_some() && ui.rival.is_none()) {
        return false;
    }
    if k & platform::KEY_REPEAT == 0 {
        if ui.rival.is_some() || can_open(s, ui) {
            ui.rival_ask = Some(Ask::Step(if crate::view_keys::vk_held(VK_SHIFT) { -1 } else { 1 }));
        } else {
            ui.message = "Rival plans can be seen while a week runs".into();
        }
    }
    true
}

/// A left press at a point of the UI layer: true when the bar took it.
pub fn press(ui: &mut Ui, x: i32, y: i32) -> bool {
    let Some(v) = &ui.rival else { return false };
    let hit = v.buttons.iter().find(|((bx, by, bw, bh), _)| (*bx..bx + bw).contains(&x) && (*by..by + bh).contains(&y));
    let Some(&(_, ask)) = hit else { return v.page.is_some() };
    ui.rival_ask = Some(ask);
    true
}

/// The stop after `at` (`None`: the game) in the round the game, then each of `gangs`.
fn next_stop(gangs: &[usize], at: Option<usize>, d: i32) -> Option<usize> {
    let n = gangs.len() as i32 + 1;
    let i = at.and_then(|g| gangs.iter().position(|&x| x == g)).map_or(0, |i| i as i32 + 1);
    match (i + d).rem_euclid(n) {
        0 => None,
        i => Some(gangs[i as usize - 1]),
    }
}

/// Does what was asked for ([`Ui::rival_ask`]). Called between frames, outside a [`crt::enter`] region. True when `s`
/// is another session now (the caller's markers are of the old one).
pub fn apply(s: &mut Session, ui: &mut Ui) -> bool {
    let ask = ui.rival_ask.take();
    // whatever closed the organiser on the copy, the game comes back with it
    let ask = if ui.rival.is_some() && ui.organiser.is_none() { Some(Ask::Back) } else { ask };
    let Some(ask) = ask else { return false };
    if ui.rival.is_none() && !can_open(s, ui) {
        return false;
    }
    let live = ui.rival.as_ref().map_or(&*s, |v| &v.live);
    let gangs = rivals(&live.world);
    let (at, first) = ui.rival.as_ref().map_or((None, 0), |v| (Some(v.gang), v.first));
    let (to, first) = match ask {
        Ask::Toggle | Ask::Page(_) => {
            if let Some(v) = &mut ui.rival {
                v.page = match ask {
                    Ask::Page(page) => Some(page),
                    _ => v.page.is_none().then_some(0),
                };
                v.buttons.clear();
            }
            return false; // no session swap
        }
        Ask::Back => (None, 0),
        Ask::Gang(g) => (gangs.contains(&g).then_some(g), 0),
        Ask::Step(d) => (next_stop(&gangs, at, d), 0),
        Ask::MoreLieutenants => (at, first + TABS),
    };
    match to {
        Some(g) => show(s, ui, g, first),
        None => back(s, ui),
    }
    true
}

fn show(s: &mut Session, ui: &mut Ui, g: usize, first: usize) {
    let live = ui.rival.as_ref().map_or(&*s, |v| &v.live);
    let plans = gang_plans(&live.world, g);
    let first = if first < plans.lts.len() { first } else { 0 };
    let shown = copy(live, &plans, first);
    let was = std::mem::replace(s, shown);
    match &mut ui.rival {
        Some(v) => {
            (v.gang, v.first, v.plans) = (g, first, plans);
            v.page = v.page.map(|_| 0);
            v.buttons.clear();
        }
        None => {
            ui.rival = Some(Box::new(RivalView {
                live: was,
                main: crt::with_main(|r| *r),
                overlay: (overlays::filter(), overlays::mode(), overlays::lieut()),
                gang: g,
                first,
                plans,
                page: None,
                buttons: Vec::new(),
            }));
            // what the mouse was doing in the city ends here
            ui.left_held = false;
            ui.win_drag = None;
            ui.area_drag = None;
            ui.plan_drag = None;
            ui.street_hold = None;
            ui.tb_pressed = None;
        }
    }
    ui.help = false;
    ui.help_win = None;
    ui.organiser = Some(Organiser::watching(s));
}

fn back(s: &mut Session, ui: &mut Ui) {
    let Some(v) = ui.rival.take() else { return };
    let v = *v;
    *s = v.live;
    crt::with_main(|r| *r = v.main);
    overlays::set_filter(v.overlay.0);
    overlays::set_mode(v.overlay.1);
    overlays::set_lieutenant(v.overlay.2);
    ui.organiser = None;
    ui.help = false;
    ui.help_win = None;
    ui.left_held = false;
    ui.clock.sync(s);
}

/// The game being played: `s`, or the one parked while the view is open.
pub fn live<'a>(s: &'a Session, ui: &'a Ui) -> &'a Session {
    ui.rival.as_ref().map_or(s, |v| &v.live)
}

// ---------------------------------------------------------------------------------------------------------------
// The bar

/// The bar along the organiser's lower edge, where the book has only its cover: one button per rival, what the shown
/// order is for, and the way back.
pub fn draw(f: &mut Frame, art: &Art, s: &Session, ui: &mut Ui) {
    let (Some(v), Some(o)) = (&mut ui.rival, &ui.organiser) else { return };
    const H: i32 = 20;
    let small = std::mem::replace(&mut f.small, false);
    // the 800x600 book, or the whole frame at 640x480; the streets button keeps its corner
    let (x, y, w) = match o.view_rect() {
        Some((ox, oy, _, bh)) => (ox + 4, oy + bh - H - 2, 746),
        None => (2, f.h - 17, f.w - 48),
    };
    let h = if o.view_rect().is_some() { H } else { 16 };
    let world = &v.live.world;
    let pages = v.page.as_mut().map(|page| {
        let book = o.view_rect().unwrap_or((0, 0, f.w, f.h));
        v.plans.big.draw(f, art, world, v.gang, book, page)
    });
    f.fill(x, y, w, h, crate::PANEL);
    f.rect(x, y, w, h, crate::EDGE_C);
    f.set_clip(x + 1, y + 1, x + w - 1, y + h - 1);
    v.buttons.clear();
    let ty = y + (h - 12) / 2;
    let gangs = rivals(&v.live.world);
    let mut button = |f: &mut Frame, at: i32, text: &str, colour: Option<u32>, on: bool, ask: Ask| {
        let swatch = if colour.is_some() { 12 } else { 0 };
        let bw = Frame::text_width(art, text) + swatch + 10;
        f.fill(at, y + 2, bw, h - 4, if on { 0xF4E8C0 } else { crate::BG });
        f.rect(at, y + 2, bw, h - 4, crate::EDGE_C);
        if let Some(c) = colour {
            f.fill(at + 4, y + 5, 8, h - 10, c);
        }
        f.text(art, at + 5 + swatch, ty, text);
        v.buttons.push(((at, y, bw, h), ask));
        at + bw + 3
    };
    let mut at = x + 3;
    let n = v.plans.lts.len();
    let (first, last) = (v.first + 1, (v.first + TABS).min(n));
    let more = if w < 640 { format!("Lts {first}-{last}/{n}") } else { format!("Lieutenants {first}-{last} of {n}") };
    let toggle = if pages.is_some() { "Orders (B)" } else { "Big plan (B)" };
    let mut controls = vec![(toggle, Ask::Toggle), ("Back", Ask::Back)];
    if let (Some(page), Some(count)) = (v.page, pages) {
        if page > 0 { controls.push(("PgUp", Ask::Page(page - 1))); }
        if page + 1 < count { controls.push(("PgDn", Ask::Page(page + 1))); }
    } else if n > TABS {
        controls.push((&more, Ask::MoreLieutenants));
    }
    // Reserve the controls even with seven rivals or long surnames.
    let reserve: i32 = controls.iter().map(|(label, _)| Frame::text_width(art, label) + 13).sum();
    let limit = (w - reserve - 6) / gangs.len().max(1) as i32 - 25;
    for &g in &gangs {
        let name = fit(art, &gang_name(world, g), limit);
        at = button(f, at, &name, Some(overlays::plane_rgb(world, g, &crate::plan::GANG_EDGE_COLOURS, &art.rgb)), g == v.gang, Ask::Gang(g));
    }
    for (label, ask) in controls {
        at = button(f, at, label, None, false, ask);
    }
    if pages.is_none() {
        let text = match o.viewed_order(s) {
            Some((lt, k)) => v.plans.lts.iter().find(|l| l.lt == lt).and_then(|l| Some((l.orders.get(k)?, l.orders.len()))).map(|(order, n)| {
                let goal = order.goals.last().map_or(String::new(), |&g| format!(", for: {}", goal_text(&[g])));
                format!("Order {} of {n}: {}{goal}", k + 1, order.state.text())
            }),
            None => None,
        };
        let text = text.unwrap_or_else(|| "Their plans this week (view only)".into());
        f.text(art, at + 5, ty, &fit(art, &text, x + w - at - 9));
    }
    f.reset_clip();
    f.small = small;
}

// ---------------------------------------------------------------------------------------------------------------
// The text list (`--plans-out FILE`)

/// Every living computer gang's plans as text, for comparing two runs. Names and order texts come from the install
/// and the game in progress.
pub fn text(w: &World) -> String {
    let name = |id: ObjId| crate::names::person(w, id).unwrap_or_else(|| "?".into());
    let mut t = String::new();
    let _ = writeln!(t, "week {}", w.week());
    for g in rivals(w) {
        let p = gang_plans(w, g);
        let orders: usize = p.lts.iter().map(|l| l.orders.len()).sum();
        let _ = writeln!(t, "gang {g} {}: {} lieutenants, {orders} orders", name(w.gangs[g].boss), p.lts.len());
        p.big.write(&mut t, w);
        for l in &p.lts {
            let _ = writeln!(t, "  {} with {} men", name(l.lt), crate::organiser::squad_rows(w, l.lt).len());
            for o in &l.orders {
                let _ = writeln!(t, "    {}", order_text(w, l.lt, o));
            }
        }
    }
    t
}

fn order_text(w: &World, lt: ObjId, o: &WeekOrder) -> String {
    let h = &o.plan.head;
    let view = reports::OrderView {
        kind: h.f_10,
        money: h.f_20.0 as i32,
        target: o.links[0],
        pos: Some((i32::from(h.pos_14.x), i32::from(h.pos_14.y))),
        b_20: h.f_24,
        b_44: h.f_48,
        b_45: h.f_49,
    };
    // the job card's rows below the lieutenant's name and the order's
    let rows = reports::job_card_rows(w, lt, &view, h.f_20.0 as i32);
    let mut t = reports::class_name(reports::card_class(h.f_10)).to_string();
    for r in rows[2..].iter().filter(|r| !r.is_empty()) {
        let _ = write!(t, ", {r}");
    }
    let _ = write!(t, ", men {}", h.f_11);
    if h.pos_14.x >= 0 {
        let _ = write!(t, ", at {},{}", h.pos_14.x, h.pos_14.y);
    }
    let cells: u32 = h.grid_28.data.iter().map(|b| b.count_ones()).sum();
    if cells > 0 {
        let _ = write!(t, ", area of {cells}");
    }
    let _ = write!(t, ", {}", o.state.text());
    if !o.goals.is_empty() {
        let _ = write!(t, ", goal {}", goal_text(&o.goals));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell_tests::ui as test_ui;
    use crate::{click, plan, release, render};
    use formats::GameDir;
    use sim::gang_ai_tree::GoalNode;

    /// The shared part of the tests: the install's art and a new game.
    fn game() -> Option<(GameDir, Art, Session)> {
        let Some(g) = formats::test_game_dir() else {
            eprintln!("skip: needs a game install");
            return None;
        };
        // the organiser's pages as the game lays them out
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        crate::rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        // (a new game draws from the main thread's generator)
        crt::with_main(|r| *r = CrtRng::default());
        let s = Session::new_game(&g, "Scene2.dat").unwrap();
        Some((g, art, s))
    }

    fn save(s: &Session) -> Vec<u8> {
        crate::save_out::file_bytes_copy(s).unwrap()
    }

    /// After a press: the view is still up and asks nothing.
    fn still_looking(ui: &Ui) -> bool {
        ui.rival.is_some() && ui.organiser.as_ref().is_some_and(|o| !o.box_open())
    }

    fn ask(s: &mut Session, ui: &mut Ui, a: Ask) -> bool {
        ui.rival_ask = Some(a);
        apply(s, ui)
    }

    #[test]
    fn tab_goes_round_the_rivals_and_back_to_the_game() {
        let gangs = [1, 3];
        let round = |d| {
            let mut at = None;
            (0..4).map(|_| { at = next_stop(&gangs, at, d); at }).collect::<Vec<_>>()
        };
        assert_eq!(round(1), [Some(1), Some(3), None, Some(1)]);
        assert_eq!(round(-1), [Some(3), Some(1), None, Some(3)]);
        assert_eq!(next_stop(&[], None, 1), None, "no rivals left");
    }

    /// Only with `--debug-info`, and only while a week runs.
    #[test]
    fn opens_only_while_a_week_runs() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        ui.debug_info = true;
        assert!(!ask(&mut s, &mut ui, Ask::Step(1)), "no plans before the week starts");
        assert!(key(&s, &mut ui, VK_TAB) && ui.rival_ask.is_none() && !ui.message.is_empty(), "Tab says so");
        s.hit_the_streets();
        ui.debug_info = false;
        assert!(!key(&s, &mut ui, VK_TAB), "Tab is no key of the ordinary game");
        assert!(!ask(&mut s, &mut ui, Ask::Step(1)) && ui.rival.is_none());
        ui.debug_info = true;
        assert!(key(&s, &mut ui, VK_TAB) && apply(&mut s, &mut ui) && ui.rival.is_some());
        assert!(key(&s, &mut ui, VK_ESC) && apply(&mut s, &mut ui) && ui.rival.is_none() && ui.organiser.is_none());
        ui.organiser = Some(Organiser::new());
        assert!(!key(&s, &mut ui, VK_TAB) && !ask(&mut s, &mut ui, Ask::Step(1)), "the player's own organiser is left alone");
        ui.organiser = None;
        s.end_week();
        assert!(!ask(&mut s, &mut ui, Ask::Step(1)), "not over the week-end box");
    }

    /// The organiser of the copy has every order of the lieutenants' week, with its target, and the text list names
    /// each of them.
    #[test]
    fn shows_every_order_of_the_week() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        ui.debug_info = true;
        s.hit_the_streets();
        let gangs = rivals(&s.world);
        assert!(!gangs.is_empty());
        let mut total = 0;
        for &gang in &gangs {
            assert!(ask(&mut s, &mut ui, Ask::Gang(gang)));
            assert_eq!(s.player(), gang);
            let live = &ui.rival.as_ref().unwrap().live;
            for l in gang_plans(&live.world, gang).lts {
                let ObjData::T1F(f) = &live.world.obj(l.lt).data else { panic!("unexpected object type in squad slot") };
                let shown = sim::order_issue::plan_lines(&s.world, l.lt);
                assert_eq!(shown.len(), f.plans_b.len());
                for (k, (a, b)) in shown.iter().zip(&f.plans_b).enumerate() {
                    assert_eq!((a.id, a.kind, a.men), (b.f_68 as i32, b.head.f_10, b.head.f_11));
                    assert_eq!(a.target, plan_link(&live.world, l.lt, "plans_b.head", k));
                }
                total += shown.len();
            }
            assert!(ui.organiser.as_ref().unwrap().viewed_order(&s).is_some(), "opens on an order");
        }
        assert!(total > 0);
        ask(&mut s, &mut ui, Ask::Back);
        assert_eq!(text(&s.world).lines().filter(|l| l.starts_with("    ")).count(), total);
    }

    #[test]
    fn shared_game_never_parks_the_session() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        ui.debug_info = true;
        s.hit_the_streets();
        assert!(can_open(&s, &ui));
        s.share(0, [0, 1]).unwrap();
        key(&s, &mut ui, VK_TAB);
        assert!(ui.rival_ask.is_none() && !ask(&mut s, &mut ui, Ask::Step(1)));
    }

    fn toggle(s: &mut Session, ui: &mut Ui, art: &Art, f: &mut Frame, on: bool) {
        assert!(key(s, ui, 0x42));
        apply(s, ui);
        render(f, art, s, ui, &[]);
        assert_eq!(ui.rival.as_ref().unwrap().page, on.then_some(0));
    }

    #[test]
    fn big_plan_buttons_keys_and_pages() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        let mut f = Frame::new(640, 480);
        s.hit_the_streets();
        let gangs = rivals(&s.world);
        assert!(!key(&s, &mut ui, 0x42));
        ui.debug_info = true;
        let mut tree = sim::gang_ai_turn::goal_tree(&s.world, gangs[0]);
        let root = tree.root.as_mut().unwrap();
        let mut child = GoalNode { kind: 1, ..Default::default() };
        child.children = (0..12).map(|kind| GoalNode { kind, ..Default::default() }).collect();
        root.children = vec![child; 6];
        let main_goal = root.kind;
        sim::gang_ai_turn::store_goal_tree(&mut s.world, gangs[0], &tree);
        assert!(key(&s, &mut ui, VK_TAB) && apply(&mut s, &mut ui));
        let button = |s: &mut Session, ui: &mut Ui, f: &mut Frame, what| {
            render(f, &art, s, ui, &[]);
            let &((x, y, w, h), _) = ui.rival.as_ref().unwrap().buttons.iter().find(|b| b.1 == what).unwrap();
            assert!(x >= 0 && x + w <= f.w && y >= 0 && y + h <= f.h);
            click(s, ui, &art, &[], x + w/2, y + h/2);
            release(s, ui, &art, x + w/2, y + h/2);
            apply(s, ui);
        };
        button(&mut s, &mut ui, &mut f, Ask::Toggle);
        assert_eq!(ui.rival.as_ref().unwrap().page, Some(0));
        button(&mut s, &mut ui, &mut f, Ask::Page(1));
        assert_eq!(ui.rival.as_ref().unwrap().page, Some(1));
        button(&mut s, &mut ui, &mut f, Ask::Toggle);
        assert_eq!(ui.rival.as_ref().unwrap().page, None);
        toggle(&mut s, &mut ui, &art, &mut f, true);
        let big = &ui.rival.as_ref().unwrap().plans.big;
        let pages = big.pages(480);
        assert_eq!(big.goals.len(), 79);
        assert!(pages > 2);
        let kinds: Vec<_> = (0..pages).flat_map(|page| big.page(480, page)).map(|row| *row.path.last().unwrap()).collect();
        let expected: Vec<_> = std::iter::once(main_goal).chain((0..6).flat_map(|_| std::iter::once(1).chain(0..12))).collect();
        assert_eq!(kinds, expected);
        for page in 1..pages {
            assert!(key(&s, &mut ui, 0x22));
            apply(&mut s, &mut ui);
            render(&mut f, &art, &s, &mut ui, &[]);
            assert_eq!(ui.rival.as_ref().unwrap().page, Some(page));
        }
        assert!(key(&s, &mut ui, 0x21));
        apply(&mut s, &mut ui);
        assert_eq!(ui.rival.as_ref().unwrap().page, Some(pages - 2));
        assert!(key(&s, &mut ui, VK_TAB) && apply(&mut s, &mut ui));
        let v = ui.rival.as_ref().unwrap();
        assert_eq!((v.gang, v.page), (gangs[1], Some(0)));
        assert!(key(&s, &mut ui, VK_ESC) && apply(&mut s, &mut ui) && ui.rival.is_none());
    }

    #[test]
    fn each_goal_and_each_week_order_once() {
        use big_plan::Counts;
        fn visit(n: &GoalNode, depth: usize, out: &mut Vec<(u8, usize)>) {
            out.push((n.kind, depth));
            for c in &n.children {
                visit(c, depth + 1, out);
            }
        }
        let Some((_, _, mut s)) = game() else { return };
        s.hit_the_streets();
        for _ in 0..500 { s.tick(); }
        for g in rivals(&s.world) {
            let w = &s.world;
            let p = gang_plans(w, g);
            let mut expected = vec![];
            visit(sim::gang_ai_turn::goal_tree(w, g).root.as_ref().unwrap(), 0, &mut expected);
            for height in [480, 600] {
                let actual: Vec<_> = (0..p.big.pages(height)).flat_map(|page| p.big.page(height, page))
                    .map(|r| (*r.path.last().unwrap(), r.path.len() - 1)).collect();
                assert_eq!(actual, expected);
            }
            let mut counts = vec![Counts::default(); expected.len() + 1];
            for order in p.lts.iter().flat_map(|l| &l.orders) {
                let index = w.obj(w.gangs[g].boss).links.iter().find(|l| l.field == "tree.node.+0x20"
                    && matches!(l.target, Ref::Unresolved { id, .. } if id as i16 == order.plan.head.f_04))
                    .map_or(expected.len(), |l| l.at[0] as usize);
                let c = &mut counts[index];
                match order.state {
                    State::Waiting => c.waiting += 1,
                    State::Out => c.out += 1,
                    State::Ended => c.ended += 1,
                }
            }
            assert_eq!(counts.pop(), Some(p.big.unlinked));
            assert_eq!(counts, p.big.goals.iter().map(|r| r.counts).collect::<Vec<_>>());
            let mut tree = sim::gang_ai_turn::goal_tree(w, g);
            tree.root = None;
            sim::gang_ai_turn::store_goal_tree(&mut s.world, g, &tree);
            let empty = gang_plans(&s.world, g);
            assert_eq!(empty.big.pages(480), 1);
            assert!(empty.big.page(480, 0).is_empty());
            let c = empty.big.unlinked;
            assert_eq!(c.waiting + c.out + c.ended, p.lts.iter().map(|l| l.orders.len()).sum::<usize>());
            assert!(text(&s.world).contains("No active goals"));
        }
    }

    #[test]
    fn relations_read_both_sides_including_the_player() {
        use sim::week::{gang_data, gang_data_mut, gang_hostility};
        let Some((_, _, mut s)) = game() else { return };
        s.hit_the_streets();
        let me = s.player();
        let w = &mut s.world;
        let gangs = rivals(w);
        let a = gang_data_mut(w, gangs[0]);
        a.last_stance[me] = (a.stance[me] + 1) % 5;
        a.ai_power.0[me] = -17;
        w.game.city.g_20c[gangs[2]] = 0;
        for g in rivals(w) {
            let p = gang_plans(w, g);
            let a = gang_data(w, g);
            assert_eq!(p.big.relations.iter().map(|r| r.gang).collect::<Vec<_>>(),
                (0..w.gangs.len()).filter(|&i| i != g && gang_alive(w, i)).collect::<Vec<_>>());
            for r in &p.big.relations {
                let i = r.gang;
                assert_eq!(r.stance, a.stance[i]);
                assert_eq!(r.previous, (a.stance[i] != a.last_stance[i]).then_some(a.last_stance[i]));
                assert_eq!(r.reverse, gang_data(w, i).stance[g]);
                assert_eq!((r.hostility, r.power), (gang_hostility(a)[i], a.ai_power.0[i]));
            }
        }
        assert!(text(w).contains("power -17"));
    }

    /// A gang with more lieutenants than the organiser has tabs: the rest come on the next page.
    #[test]
    fn more_lieutenants_than_tabs_are_paged() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        ui.debug_info = true;
        s.hit_the_streets();
        let gang = rivals(&s.world)[0];
        let boss = s.world.gangs[gang].boss;
        // lieutenants of the other gangs join until there are ten (a new game may have that many already)
        let lts = |s: &Session| s.world.obj(boss).child_list("t1f_a").iter().chain(s.world.obj(boss).child_list("t1f_b")).copied().collect::<Vec<_>>();
        let extra: Vec<ObjId> = rivals(&s.world)[1..].iter().flat_map(|&g| s.world.obj(s.world.gangs[g].boss).child_list("t1f_a").to_vec()).collect();
        for l in extra {
            if lts(&s).len() < 10 {
                sim::actions::attach(&mut s.world, l, boss, "t1f_a");
            }
        }
        let all = lts(&s);
        assert!((10..=16).contains(&all.len()), "{} lieutenants", all.len());
        ask(&mut s, &mut ui, Ask::Gang(gang));
        assert_eq!(reports::lt_slots(&s.world, boss), all[..8]);
        ask(&mut s, &mut ui, Ask::MoreLieutenants);
        assert_eq!(reports::lt_slots(&s.world, boss), all[8..]);
        ask(&mut s, &mut ui, Ask::MoreLieutenants);
        assert_eq!(reports::lt_slots(&s.world, boss), all[..8]);
        ask(&mut s, &mut ui, Ask::Back);
        assert_eq!(lts(&s), all);
    }

    /// Presses every button of every page and every key of the organiser, on every rival.
    fn look_round(s: &mut Session, ui: &mut Ui, art: &Art, f: &mut Frame) -> usize {
        let marks: Vec<plan::Marker> = Vec::new();
        let mut presses = 0;
        for gang in rivals(&s.world) {
            assert!(ask(s, ui, Ask::Gang(gang)));
            toggle(s, ui, art, f, true);
            toggle(s, ui, art, f, false);
            for page in 0..8u32 {
                for vk in [0x70 + page, 0x31, 0x32] {
                    ui.organiser.as_mut().unwrap().hot_key(s, vk, false, false);
                }
                render(f, art, s, ui, &marks);
                // the bar's own buttons lead elsewhere
                let spots: Vec<(i32, i32)> = ui.organiser.as_ref().unwrap().button_centres().into_iter().filter(|&(_, y)| y < 576).collect();
                for (x, y) in spots {
                    render(f, art, s, ui, &marks);
                    click(s, ui, art, &marks, x, y);
                    release(s, ui, art, x, y);
                    crate::org_settle(s, ui);
                    ui.help = false;
                    ui.help_win = None;
                    assert!(still_looking(ui), "gang {gang} page {page}: the press at {x},{y}");
                    presses += 1;
                }
            }
            // Ctrl+L, Ctrl+S, Ctrl+Q and the Fan edition's order verbs
            for (vk, ctrl) in [(0x4C, true), (0x53, true), (0x51, true), (0x52, false), (0x45, false), (0x49, false), (0x41, false), (0x50, false)] {
                ui.organiser.as_mut().unwrap().hot_key(s, vk, ctrl, false);
                crate::org_settle(s, ui);
            }
        }
        assert!(ask(s, ui, Ask::Back) && ui.rival.is_none() && ui.organiser.is_none());
        presses
    }

    /// The game goes on exactly as if nobody had looked: the same saves and generators with the view opened again and
    /// again during the week, every button pressed.
    #[test]
    fn play_is_the_same_with_the_plans_looked_at() {
        let Some((g, art, _)) = game() else { return };
        let play = |look: bool| {
            crt::with_main(|r| *r = CrtRng::default());
            let mut s = Session::new_game(&g, "Scene2.dat").unwrap();
            let mut ui = test_ui(&g, &art, &s, 1);
            ui.debug_info = true;
            let mut f = Frame::new(800, 600);
            let mut out = Vec::new();
            for week in 0..2 {
                s.hit_the_streets();
                for part in 0..3 {
                    if look {
                        let before = (save(&s), s.world.crt, crt::with_main(|r| *r), overlays::filter(), overlays::mode(), overlays::lieut());
                        let presses = if (week, part) == (0, 1) { look_round(&mut s, &mut ui, &art, &mut f) } else {
                            for _ in 0..=rivals(&s.world).len() {
                                ask(&mut s, &mut ui, Ask::Step(1));
                                render(&mut f, &art, &s, &mut ui, &[]);
                            }
                            1
                        };
                        assert!(presses > 0 && ui.rival.is_none());
                        let after = (save(&s), s.world.crt, crt::with_main(|r| *r), overlays::filter(), overlays::mode(), overlays::lieut());
                        assert!(before == after, "week {week} part {part}: looking changed the game");
                    }
                    for _ in 0..700 {
                        s.tick();
                    }
                    out.push((save(&s), s.world.crt, crt::with_main(|r| *r)));
                }
                s.end_week();
                s.close_week_box();
            }
            out
        };
        let (a, b) = (play(false), play(true));
        for (k, (a, b)) in a.iter().zip(&b).enumerate() {
            assert!(a == b, "checkpoint {k} differs");
        }
        assert_eq!(a.len(), 6);
    }

    /// Whatever the view did to the shared generator and the maps' settings is undone, and the organiser's ways out
    /// (the streets, quitting, picking on the map) lead nowhere.
    #[test]
    fn going_back_restores_what_the_game_shares_with_the_view() {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        (ui.debug_info, ui.headless) = (true, true);
        s.hit_the_streets();
        crt::with_main(|r| *r = CrtRng { holdrand: 77 });
        overlays::set_filter(2);
        overlays::set_mode(1);
        overlays::set_lieutenant(3);
        let state = |s: &Session| (save(s), s.world.crt, crt::with_main(|r| *r), overlays::filter(), overlays::mode(), overlays::lieut());
        let before = state(&s);
        ask(&mut s, &mut ui, Ask::Step(1));
        use crate::organiser::Click;
        for c in [Click::HitTheStreets, Click::Quit, Click::FrontEnd(1), Click::PickTarget(""), Click::Autosave] {
            crate::org_result(&mut s, &mut ui, c);
            assert!(ui.rival.is_some() && ui.organiser.is_some() && ui.picking.is_none() && s.game_over.is_none());
        }
        crt::with_main(|r| *r = CrtRng { holdrand: 5 });
        overlays::set_filter(4);
        overlays::set_mode(0);
        overlays::set_lieutenant(6);
        s.world.crt = CrtRng { holdrand: 9 };
        ask(&mut s, &mut ui, Ask::Back);
        assert!(state(&s) == before);
    }

    /// The buttons that would change something do nothing: the copy itself is as it was after every button was pressed.
    /// (One test for each rival, so that they run side by side.)
    #[test]
    fn the_view_changes_nothing_even_on_its_copy_first_rival() {
        changes_nothing(0);
    }

    #[test]
    fn the_view_changes_nothing_even_on_its_copy_second_rival() {
        changes_nothing(1);
    }

    #[test]
    fn the_view_changes_nothing_even_on_its_copy_third_rival() {
        changes_nothing(2);
    }

    fn changes_nothing(rival: usize) {
        let Some((g, art, mut s)) = game() else { return };
        let mut ui = test_ui(&g, &art, &s, 1);
        ui.debug_info = true;
        let mut f = Frame::new(800, 600);
        s.hit_the_streets();
        let raw = s.raw.clone();
        let gang = rivals(&s.world)[rival];
        ask(&mut s, &mut ui, Ask::Gang(gang));
        s.raw = raw.clone();
        let before = save(&s);
        toggle(&mut s, &mut ui, &art, &mut f, true);
        assert!(press(&mut ui, 200, 200) && ui.rival_ask.is_none());
        toggle(&mut s, &mut ui, &art, &mut f, false);
        assert!(save(&s) == before);
        for page in 0..8u32 {
            ui.organiser.as_mut().unwrap().hot_key(&mut s, 0x70 + page, false, false);
            render(&mut f, &art, &s, &mut ui, &[]);
            for (x, y) in ui.organiser.as_ref().unwrap().button_centres().into_iter().filter(|&(_, y)| y < 576) {
                render(&mut f, &art, &s, &mut ui, &[]);
                click(&mut s, &mut ui, &art, &[], x, y);
                release(&mut s, &mut ui, &art, x, y);
                crate::org_settle(&mut s, &mut ui);
                ui.help = false;
                ui.help_win = None;
                assert!(still_looking(&ui), "gang {gang} page {page}: the press at {x},{y}");
            }
            assert!(save(&s) == before, "gang {gang} page {page}: a press changed something");
            // and drags from every button to two others: people, weapons, cars and map rectangles
            render(&mut f, &art, &s, &mut ui, &[]);
            let at: Vec<(i32, i32)> = ui.organiser.as_ref().unwrap().button_centres().into_iter().filter(|&(_, y)| y < 576).collect();
            for (i, &a) in at.iter().enumerate() {
                for b in [at[(i + 1) % at.len()], at[(i * 7 + 3) % at.len()]] {
                    render(&mut f, &art, &s, &mut ui, &[]);
                    click(&mut s, &mut ui, &art, &[], a.0, a.1);
                    for k in 1..=2 {
                        ui.organiser.as_mut().unwrap().held(a.0 + (b.0 - a.0) * k / 2, a.1 + (b.1 - a.1) * k / 2);
                        render(&mut f, &art, &s, &mut ui, &[]);
                    }
                    release(&mut s, &mut ui, &art, b.0, b.1);
                    crate::org_settle(&mut s, &mut ui);
                    ui.help = false;
                    ui.help_win = None;
                }
            }
            assert!(still_looking(&ui) && save(&s) == before, "gang {gang} page {page}: a drag changed something");
        }
    }
}
