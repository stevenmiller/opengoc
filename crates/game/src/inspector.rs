// SPDX-License-Identifier: GPL-3.0-or-later
//! F12 in single-player debug games. The modal loop takes immutable game and UI references.
//! Run it outside the main CRT region so a trial week can use its own copy of both generators.
use crate::{crt, gfx::{Art, Frame}, rival_view, Session, Ui};
use platform::window::{Event, Window};
use std::time::{Duration, Instant};

mod history;
mod records;
#[cfg(test)]
mod tests;

pub(crate) use history::History;

pub(crate) fn available(s: &Session, ui: &Ui) -> bool {
    ui.debug_info && !s.world.shared && !ui.book.is_open() && !ui.left_held && ui.week_proc.is_none()
        && ui.quit.is_none() && ui.merger.is_none() && ui.leave.is_none()
        && ui.picking.is_none() && s.game_over.is_none() && s.proc_step.is_none()
        && !ui.organiser.as_ref().is_some_and(|o| o.busy() || o.box_open() || o.edit_focus())
}

fn summary(s: &Session, cash: i32) -> Vec<String> {
    let w = &s.world;
    let me = s.player();
    let mut lines = vec![
        format!("+Trial complete    /    Week {}    /    Nothing applied", w.week()),
        format!("Cash    ${cash} to ${}    ({:+})", s.cash(), i64::from(s.cash()) - i64::from(cash)),
        format!("Deaths and departures    {}", crate::organiser::reports::deaths(w, me as u8).len()),
    ];
    if let Some(over) = s.game_over {
        lines.push(format!("Game ended    /    Ending code {}", over.code));
    }
    for (g, gang) in w.gangs.iter().enumerate() {
        let who = records::name(w, gang.boss);
        let blocks = sim::plans::gcount(sim::week::territory_grid(sim::week::gang_data(w, g)));
        let status = if sim::week::gang_alive(w, g) { format!("{blocks} blocks") } else { "Eliminated".into() };
        lines.push(format!("{who}    /    {status}"));
    }
    lines.extend(records::orders(w, false));
    lines
}

fn trial(s: &Session, mut progress: impl FnMut(u32) -> bool) -> Option<Vec<String>> {
    if s.world.shared || !s.processing_due || s.week_box.is_some() || s.game_over.is_some() || crt::in_main() {
        return None;
    }
    let mut copy = s.clone();
    copy.clock = None;
    copy.opts.clock = None;
    let main = crt::main_of(&s.world);
    let result = crate::hof::without_recording(|| {
        if !copy.hit_the_streets() { return None; }
        // A frozen clock or the original rollover bug must never trap the inspector.
        for tick in 0..=copy.tick.clock.week_length / 30 + 2 {
            if tick % 128 == 0 && !progress(tick) { return None; }
            if copy.tick() { return Some(summary(&copy, s.cash())); }
            copy.world.sound_events.clear();
            copy.world.speech_events.clear();
        }
        Some(vec!["Week did not finish. The trial was stopped.".into()])
    });
    crt::set_main(main);
    result
}

const PAPER: u32 = 0xF6EACD;
const INK: u32 = 0x203E3A;
const BAR: u32 = 0x214741;
const TABS: [&str; 4] = ["1   Order results", "2   Law cases", "3   Try this week", "4   Watch last week"];

struct Screen {
    tab: usize,
    page: usize,
    wheel_delta: i32,
    gang: usize,
    member: usize,
    tick: u32,
    playing: bool,
    lines: Vec<String>,
}

impl Screen {
    fn open(s: &Session, tab: usize) -> Self {
        let lines = match tab {
            0 => records::orders(&s.world, !s.processing_due),
            1 => records::law(&s.world),
            2 if s.processing_due && s.week_box.is_none() => vec![
                "+Try the orders you have confirmed".into(),
                "Enter runs one week on a copy. Esc cancels the trial.".into(),
                "Your orders stay editable. No scores or saves are written.".into(),
                "The trial assumes no further input or changes of speed.".into(),
                "Different actions, timing or camera movement can change real play.".into(),
            ],
            2 => vec!["Open the organiser before the week starts to try your orders.".into()],
            _ => vec!["Finish a week with rival crews in this debug session to watch it here.".into()],
        };
        Self { tab, page: 0, wheel_delta: 0, gang: 0, member: 0, tick: 0, playing: false, lines }
    }

    // The modal observer owns these keys. Replay keeps its seek and single-tick controls.
    fn page_input(&mut self, event: &Event, extended: bool) -> bool {
        if self.tab == 3 { return false; }
        let steps = match *event {
            Event::Wheel(_, _, delta) if extended => {
                self.wheel_delta = self.wheel_delta.saturating_add(delta);
                let turns = self.wheel_delta / 120;
                self.wheel_delta %= 120;
                -turns
            }
            Event::Key(k) if k & platform::KEY_REPEAT == 0 => match k & 0xffff {
                0x21 => -1,
                0x22 => 1,
                0x25 | 0x26 | 0x57 if extended => -1,
                0x27 | 0x28 | 0x53 if extended => 1,
                _ => return false,
            },
            _ => return false,
        };
        self.page = self.page.saturating_add_signed(steps as isize);
        true
    }

    fn playback_key(&mut self, k: u32) {
        match k {
            0x09 => { self.gang += 1; self.member = 0; }
            0x4D => self.member += 1,
            0x20 => self.playing = !self.playing,
            0x24 => self.tick = 0,
            0x25 => self.tick = self.tick.saturating_sub(100),
            0x27 => self.tick = self.tick.saturating_add(100),
            0x26 => { self.playing = false; self.tick = self.tick.saturating_add(1); }
            0x28 => { self.playing = false; self.tick = self.tick.saturating_sub(1); }
            _ => {}
        }
    }

    fn draw(&mut self, f: &mut Frame, art: &Art, history: &History) {
        let (w, h) = (f.w, f.h);
        f.fill(0, 0, w, h, PAPER);
        f.fill(0, 0, w, 37, BAR);
        let old = art.ink.get();
        for (i, tab) in TABS.iter().enumerate() {
            let x = i as i32 * w / 4;
            if i == self.tab { f.fill(x + 3, 4, w / 4 - 6, 30, crate::PANEL); }
            art.ink.set(Some(if i == self.tab { INK } else { PAPER }));
            f.text(art, x + (w / 4 - Frame::text_width(art, tab)) / 2, 12, tab);
        }
        art.ink.set(Some(INK));
        let footer = if let Some(r) = history.last.as_ref().filter(|r| self.tab == 3 && r.available()) {
            self.tick = self.tick.min(r.len());
            r.draw(f, art, self.gang, self.member, self.tick);
            let action = if self.playing { "pause" } else { "play" };
            format!("Space {action}    Tab gang    M member    Left/Right seek    Up/Down tick    Home reset    Esc")
        } else {
            let rows = ((h - 112) / 19).max(1) as usize;
            let mut wrapped = Vec::new();
            for line in &self.lines {
                let text = line.strip_prefix('+').unwrap_or(line);
                for part in crate::gfx::flow_lines(art, text, w - 46) {
                    wrapped.push((line.starts_with('+'), part));
                }
            }
            let pages = wrapped.len().div_ceil(rows).max(1);
            self.page = self.page.min(pages - 1);
            let hint = match self.tab {
                0 => "Recorded reports and any orders still in progress",
                1 => "Active investigations and court cases",
                2 => "Trial only    /    No live orders changed",
                _ => "Recorded movements on the opening map",
            };
            f.text(art, 17, 49, hint);
            f.text(art, w - 132, 49, &format!("Page {} of {pages}", self.page + 1));
            for (i, (title, text)) in wrapped.iter().skip(self.page * rows).take(rows).enumerate() {
                let y = 72 + i as i32 * 19;
                if *title || i % 2 == 1 {
                    f.fill(10, y, w - 20, 19, if *title { crate::PANEL } else { 0xECE0BE });
                }
                f.text(art, 18, y + 3, text);
            }
            if crate::fixes::global().has("GU52") {
                "1-4 view    Pages with wheel, arrows, W/S or PgUp/PgDn    Esc back".into()
            } else {
                "1-4 choose view     PgUp / PgDn turn pages     Esc back to game".into()
            }
        };
        f.fill(0, h - 33, w, 33, BAR);
        art.ink.set(Some(PAPER));
        f.text(art, 16, h - 23, &footer);
        art.ink.set(old);
    }
}

pub(crate) fn prompt(win: &Window, art: &Art, s: &Session, ui: &Ui, size: (i32, i32), pending: Vec<Event>) {
    let s = rival_view::live(s, ui);
    let mut screen = Screen::open(s, 0);
    let mut f = Frame::new(size.0, size.1);
    let mut pending = pending;
    let mut last = Instant::now();
    win.set_view(None);
    'view: while win.is_open() {
        for e in std::mem::take(&mut pending).into_iter().chain(win.poll_events(false)) {
            if screen.page_input(&e, crate::fixes::global().has("GU52")) { continue; }
            let k = match e {
                Event::Closed => break 'view,
                Event::Key(k) if k & platform::KEY_REPEAT == 0 => k & 0xffff,
                _ => continue,
            };
            match k {
                0x1B | 0x7B => break 'view,
                0x31..=0x34 => screen = Screen::open(s, (k - 0x31) as usize),

                0x0D if screen.tab == 2 && s.processing_due && s.week_box.is_none() => {
                    let outcome = trial(s, |n| {
                        screen.lines = vec![format!("+Trying your orders    /    {n} ticks    /    Esc to cancel")];
                        screen.draw(&mut f, art, &ui.history);
                        win.present_text(&f.px, size.0 as u32, size.1 as u32, None);
                        win.is_open() && !win.poll_events(false).iter().any(|e| matches!(e, Event::Key(k) if k & 0xffff == 0x1B))
                    });
                    screen.page = 0;
                    screen.lines = outcome.unwrap_or_else(|| vec!["Trial cancelled. Enter to try again.".into()]);
                }
                _ if screen.tab == 3 => screen.playback_key(k),
                _ => {}
            }
        }
        if screen.playing && last.elapsed() >= Duration::from_millis(30) {
            screen.tick += 10;
            if ui.history.last.as_ref().is_none_or(|r| screen.tick >= r.len()) { screen.playing = false; }
            last = Instant::now();
        }
        screen.draw(&mut f, art, &ui.history);
        win.present_text(&f.px, size.0 as u32, size.1 as u32, None);
        platform::win32::sleep_ms(15);
    }
}

/// Headless pictures exercise the same pages and simulation as F12.
pub(crate) fn picture(s: &Session, art: &Art, size: (i32, i32), which: &str) -> Result<Frame, String> {
    let mut history = History::default();
    let mut f = Frame::new(size.0, size.1);
    let mut screen = match which {
        "orders" => Screen::open(s, 0),
        "law" => Screen::open(s, 1),
        "trial" => {
            let mut page = Screen::open(s, 2);
            page.lines = trial(s, |_| true).ok_or("Trial requires a planning session")?;
            page
        }
        "replay" => {
            let mut copy = s.clone();
            copy.clock = None;
            copy.opts.clock = None;
            let main = crt::main_of(&s.world);
            crate::hof::without_recording(|| {
                copy.hit_the_streets();
                history.before_tick(&copy);
                for _ in 0..=copy.tick.clock.week_length / 30 + 2 {
                    let ended = copy.tick();
                    history.after_tick(&copy, ended);
                    if ended { break; }
                }
            });
            crt::set_main(main);
            let mut page = Screen::open(s, 3);
            page.tick = history.last.as_ref().ok_or("No completed week")?.len() / 2;
            page
        }
        _ => return Err("Expected --inspect orders|law|trial|replay".into()),
    };
    screen.draw(&mut f, art, &history);
    Ok(f)
}
