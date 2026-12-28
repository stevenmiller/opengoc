// SPDX-License-Identifier: GPL-3.0-or-later
//! `--drive FILE [--drive-out DIR]`: a test aid that plays a script of presses and keys on the real game window, as
//! window events (the same path as the player's mouse and keyboard), so that two game processes can be walked
//! through a multiplayer game on one PC (tools/mp_windows.py). Off unless `--drive` is given.
//!
//! One step per line; `#` starts a comment. A step that waits gives up after `--drive-timeout` seconds (default
//! 300): the window's picture goes to `stuck.png`, a `STUCK` line to the log and the program ends with exit code 3.
//!
//! | Step | Does |
//! |------|------|
//! | `menu TEXT` | waits for an available menu button whose label or action name contains TEXT, then presses it |
//! | `menutext TEXT` | waits until the menu page's text contains TEXT |
//! | `sharecode` / `typecode` | exchange the loopback host's LAN code through the private walk directory |
//! | `type TEXT` / `key VK` | characters / a key (hex `0x0D` or decimal) |
//! | `press NAME` / `presslast NAME` | waits for the organiser's first button whose name contains NAME (the last one whose name ends with NAME: a box's button), then presses it |
//! | `pressif NAME` | presses that button if it is there now, else goes on |
//! | `page NAME` | waits for the organiser's tab of page NAME (`lieutenants`, `accountant`, `lawyer`, `gangs`, `news`, `graphs`, `maps`, `options`), then presses it |
//! | `phase NAME` | waits for the shared game's phase (`planning`, `running`, `results`) |
//! | `week N` | waits until the shared game has finished N weeks |
//! | `ok` | waits for the week-end box and presses its OK |
//! | `wait MS` | waits MS milliseconds |
//! | `shot NAME` | the window's last frame to `DIR/NAME.png` |
//! | `log` | the shared game's state to the log: weeks, phase, organiser commands, tick windows and a hash of the game |
//! | `quit` | ends the program (exit code 0) |
//!
//! The log (`DIR/drive.log`) also gets every step as it finishes and every new multiplayer status line.
use crate::gfx::{Art, Frame};
use crate::mainmenu::Menu;
use crate::multiplayer::Phase;
use crate::session::Session;
use crate::Ui;
use platform::win32::{Event, Window};
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Script {
    steps: Vec<(usize, String)>,
    at: usize,
    /// When the current step started waiting.
    since: Instant,
    timeout: Duration,
    out: PathBuf,
    /// A press waits for its release in the next frame (client point).
    release: Option<(i32, i32)>,
    /// `wait MS`: until when.
    until: Option<Instant>,
    status: Option<String>,
    started: Instant,
}

thread_local! {
    static SCRIPT: RefCell<Option<Script>> = const { RefCell::new(None) };
}

/// Reads `--drive FILE` (and `--drive-out DIR`, `--drive-timeout S`); nothing without `--drive`.
pub fn init(args: &[String]) -> Result<(), String> {
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1));
    let Some(file) = arg("--drive") else { return Ok(()) };
    let text = std::fs::read_to_string(file).map_err(|e| format!("--drive {file}: {e}"))?;
    let steps = text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.split('#').next().unwrap_or("").trim().to_string()))
        .filter(|(_, l)| !l.is_empty())
        .collect();
    let out = arg("--drive-out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&out).map_err(|e| format!("--drive-out: {e}"))?;
    let timeout = Duration::from_secs(arg("--drive-timeout").and_then(|v| v.parse().ok()).unwrap_or(300));
    let now = Instant::now();
    SCRIPT.with(|s| *s.borrow_mut() = Some(Script { steps, at: 0, since: now, timeout, out, release: None, until: None, status: None, started: now }));
    Ok(())
}

impl Script {
    fn log(&self, line: &str) {
        let t = self.started.elapsed().as_secs_f64();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.out.join("drive.log")) {
            let _ = writeln!(f, "{t:8.2} {line}");
        }
    }

    fn shot(&self, name: &str, f: &Frame) {
        let path = self.out.join(format!("{name}.png"));
        if let Err(e) = std::fs::write(&path, crate::snapshot_png(&[], f, None)) {
            self.log(&format!("shot {name}: {e}"));
        }
    }

    fn step(&self) -> Option<(usize, &str, &str)> {
        let (n, l) = self.steps.get(self.at)?;
        let (verb, rest) = l.split_once(' ').unwrap_or((l.as_str(), ""));
        Some((*n, verb, rest.trim()))
    }

    fn done(&mut self) {
        if let Some((n, verb, rest)) = self.step() {
            self.log(&format!("ok   line {n}: {verb} {rest}"));
        }
        self.at += 1;
        self.since = Instant::now();
        self.until = None;
    }

    /// A step still waiting past the timeout: the picture, the log line, the exit.
    fn check_stuck(&self, f: &Frame, state: &str) {
        if self.since.elapsed() < self.timeout {
            return;
        }
        let (n, verb, rest) = self.step().unwrap_or((0, "", ""));
        self.shot("stuck", f);
        self.log(&format!("STUCK line {n}: {verb} {rest} ({state})"));
        std::process::exit(3);
    }

    /// A left press at frame point `p`: the press now, the release in the next frame.
    fn press(&mut self, win: &Window, p: (i32, i32)) {
        let (x, y) = win.frame_to_client(p.0, p.1);
        win.inject([Event::Move(x, y), Event::Mouse(x, y, 1), Event::Click(x, y, false)]);
        self.release = Some((x, y));
    }

    /// The shared steps (`wait`, `shot`, `type`, `key`, `quit`): true when the step was one of them.
    fn common(&mut self, win: &Window, f: &Frame) -> bool {
        let Some((_, verb, rest)) = self.step() else { return false };
        let rest = rest.to_string();
        match verb {
            "wait" => {
                let until = *self.until.get_or_insert_with(|| Instant::now() + Duration::from_millis(rest.parse().unwrap_or(0)));
                if Instant::now() >= until {
                    self.done();
                }
            }
            "shot" => {
                self.shot(&rest, f);
                self.done();
            }
            "type" => {
                win.inject(rest.chars().map(|c| Event::Char(c as u32)));
                self.done();
            }
            "key" => {
                let k = rest.strip_prefix("0x").map_or_else(|| rest.parse().ok(), |h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
                win.inject([Event::Key(k)]);
                self.done();
            }
            "quit" => {
                self.done();
                self.log("quit");
                std::process::exit(0);
            }
            _ => return false,
        }
        true
    }

    /// The release of last frame's press, first.
    fn released(&mut self, win: &Window) -> bool {
        match self.release.take() {
            Some((x, y)) => {
                win.inject([Event::Mouse(x, y, 0), Event::Release(x, y, false)]);
                true
            }
            None => false,
        }
    }
}

/// The two-window walk uses sibling host/client folders. Do not overwrite the
/// user's clipboard or put the single-use code in a script, command line or log.
fn waiting_code(text: &str) -> Option<&str> {
    if !text.contains("Hosting at 127.0.0.1:") {
        return None;
    }
    let code = text.split_once("Join code: ")?.1.split_whitespace().next()?;
    (code.len() == 19 && crate::multiplayer::secure::ticket(code).is_ok()).then_some(code)
}

/// One menu frame of the script (before the menu reads its events).
pub fn menu(win: &Window, m: &Menu, f: &Frame) {
    SCRIPT.with(|cell| {
        let mut b = cell.borrow_mut();
        let Some(sc) = b.as_mut() else { return };
        if sc.released(win) || sc.common(win, f) {
            return;
        }
        let Some((_, verb, rest)) = sc.step() else { return };
        let rest = rest.to_string();
        let (text, buttons) = m.drive_view();
        match verb {
            "menu" => {
                if let Some(&(_, _, p)) = buttons.iter().find(|(name, on, _)| *on && name.contains(&rest)) {
                    sc.press(win, p);
                    sc.done();
                }
            }
            "menutext" if text.contains(&rest) => sc.done(),
            "sharecode" => {
                if let Some(code) = waiting_code(&text) {
                    if std::fs::File::create_new(sc.out.join("join-code.tmp"))
                        .and_then(|mut f| f.write_all(code.as_bytes())).is_ok()
                    {
                        sc.done();
                    }
                }
            }
            "typecode" => {
                use std::io::Read;
                let mut bytes = [0; 19];
                let path = sc.out.with_file_name("host").join("join-code.tmp");
                if std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut bytes)).is_ok() {
                    if let Ok(code) = std::str::from_utf8(&bytes) {
                        if crate::multiplayer::secure::ticket(code).is_ok() {
                            win.inject(code.chars().map(|c| Event::Char(c as u32)));
                            sc.done();
                        }
                    }
                }
            }
            _ => {}
        }
        let state = if text.contains("Join code:") || text.contains("ogoc1:") { "multiplayer invitation page" } else { &text };
        sc.check_stuck(f, &format!("menu page {:?}: {state}", m.page));
    });
}

/// A 64-bit FNV-1a hash (the drive log's short form of the shared game's state).
fn fnv(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The shared game's state for the log: weeks, phase, organiser commands, tick windows, the hash of every section
/// after the schedule (the ready marks, which each side reads at a slightly different moment) and of all of them.
fn state() -> String {
    crate::multiplayer::game::with(|n| {
        n.driver().map(|d| {
            let dg = d.digest();
            let rest = fnv(dg.iter().skip(1).flat_map(|s| s.iter().copied()));
            let all = fnv(dg.iter().flat_map(|s| s.iter().copied()));
            format!("weeks {} phase {:?} commands {} windows {} game {rest:016x} all {all:016x}", d.weeks, d.phase, d.prefix(), d.played.len())
        })
    })
    .flatten()
    .unwrap_or_else(|| "no shared game".into())
}

fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::Opening => "opening",
        Phase::Planning => "planning",
        Phase::Sealed => "sealed",
        Phase::Running => "running",
        Phase::End => "end",
        Phase::Results => "results",
        Phase::Over => "over",
    }
}

/// One game-window frame of the script (before the window reads its events).
pub fn game(win: &Window, s: &Session, ui: &Ui, art: &Art, f: &Frame) {
    SCRIPT.with(|cell| {
        let mut b = cell.borrow_mut();
        let Some(sc) = b.as_mut() else { return };
        let status = crate::multiplayer::window::status();
        if status != sc.status {
            if let Some(t) = &status {
                sc.log(&format!("status: {t}"));
            }
            sc.status = status;
        }
        if sc.released(win) || sc.common(win, f) {
            return;
        }
        let Some((_, verb, rest)) = sc.step() else { return };
        let rest = rest.to_string();
        let shared = crate::multiplayer::game::with(|n| n.driver().map(|d| (d.weeks, d.phase))).flatten();
        let buttons = ui.organiser.as_ref().map(|o| o.button_list()).unwrap_or_default();
        let centre = |b: &String| b.split(' ').next().and_then(crate::pair).map(crate::uiscale::to_physical);
        match verb {
            "press" | "pressif" => match buttons.iter().find(|b| b.contains(&rest)).and_then(centre) {
                Some(p) => {
                    sc.press(win, p);
                    sc.done();
                }
                None if verb == "pressif" => sc.done(),
                None => {}
            },
            "presslast" => {
                if let Some(p) = buttons.iter().filter(|b| b.ends_with(&rest)).last().and_then(centre) {
                    sc.press(win, p);
                    sc.done();
                }
            }
            "page" => {
                let tab = crate::organiser::NAV.iter().position(|t| t.is_some_and(|page| format!("{page:?}").eq_ignore_ascii_case(&rest)));
                if let Some(p) = tab.and_then(|i| {
                    let name = format!(" Nav({i})");
                    buttons.iter().find(|b| b.ends_with(&name)).and_then(centre)
                }) {
                    sc.press(win, p);
                    sc.done();
                }
            }
            "phase" if shared.is_some_and(|(_, p)| phase_name(p) == rest) => sc.done(),
            "week" if shared.is_some_and(|(w, _)| w >= rest.parse().unwrap_or(u32::MAX)) => sc.done(),
            "ok" => {
                if let Some(m) = crate::week_box(art, s, ui.week_at, ui.clock.screen) {
                    // the box with its frame (msgbox.rs: the client plus the window's edges)
                    let (x, y, w, h) = (m.x, m.y, m.w + 32, m.h + 48);
                    let hit = (y..y + h).step_by(2).flat_map(|py| (x..x + w).step_by(2).map(move |px| (px, py))).find(|&(px, py)| m.hit(art, px, py).is_some());
                    if let Some(p) = hit {
                        sc.press(win, crate::uiscale::to_physical(p));
                        sc.done();
                    }
                }
            }
            "log" => {
                sc.log(&format!("state {}", state()));
                sc.done();
            }
            _ => {}
        }
        // A digest walks the entire game. Take it only for an explicit log or a timeout, not every frame.
        if sc.since.elapsed() >= sc.timeout {
            let st = format!("{} | organiser {} | week box {} | buttons {}", state(), ui.organiser.is_some(), s.week_box.is_some(), buttons.len());
            sc.check_stuck(f, &st);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_keeps_its_steps_and_line_numbers_without_comments() {
        let dir = std::env::temp_dir().join(format!("drive-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.txt");
        std::fs::write(&file, "# a walk\nmenu Multiplayer\n\n  wait 500   # half a second\npress , 0)\n").unwrap();
        let args: Vec<String> = ["game", "--drive", &file.to_string_lossy(), "--drive-out", &dir.join("out").to_string_lossy(), "--drive-timeout", "7"].iter().map(|s| s.to_string()).collect();
        init(&args).unwrap();
        SCRIPT.with(|s| {
            let s = s.borrow();
            let sc = s.as_ref().unwrap();
            assert_eq!(sc.steps, vec![(2, "menu Multiplayer".to_string()), (4, "wait 500".to_string()), (5, "press , 0)".to_string())]);
            assert_eq!(sc.timeout, Duration::from_secs(7));
            assert_eq!(sc.step(), Some((2, "menu", "Multiplayer")));
        });
        assert!(dir.join("out").is_dir());
        SCRIPT.with(|s| *s.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn walk_only_shares_a_valid_loopback_code() {
        use crate::multiplayer::secure::{HostKey, Invites, INVITE_LIFE};
        let key = HostKey::new().unwrap();
        let code = Invites::new(1).issue(&key, 1, INVITE_LIFE).unwrap().code();
        let page = format!("Hosting at 127.0.0.1:38421 | Join code: {code}   (works once)");
        assert_eq!(waiting_code(&page), Some(code.as_str()));
        assert!(waiting_code(&page.replace("127.0.0.1", "192.0.2.1")).is_none());
        assert!(waiting_code("Join code: _").is_none());
    }

    #[test]
    fn no_drive_option_no_script() {
        init(&["game".to_string(), "--windowed".to_string()]).unwrap();
        SCRIPT.with(|s| assert!(s.borrow().is_none()));
        assert!(init(&["game".into(), "--drive".into(), "no such file.txt".into()]).is_err());
    }

    #[test]
    fn the_state_hash_is_fnv1a() {
        // the published FNV-1a 64 test values
        assert_eq!(fnv(std::iter::empty()), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(b"a".iter().copied()), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(phase_name(Phase::Results), "results");
    }
}
