// SPDX-License-Identifier: GPL-3.0-or-later
//! The in-game feedback key of test builds: **Ctrl+F1** (docs/dev/feedback-key.md).
//!
//! Only active when the environment variable `OPENGOC_FEEDBACK_DIR` names an inbox folder. Without it the key does
//! nothing, and nothing else in the program changes: the variable is read once, no feedback code runs per frame.
//!
//! The key works on every screen that has a window loop (the front-end menu, and the game: organiser, street, rooftop,
//! plan, popups). It
//! 1. takes the frame exactly as displayed (the last drawn frame, with the pointer),
//! 2. opens a small modal text box over a dimmed copy of it. The box has its own little event loop, so the game does
//!    not advance meanwhile: no tick, no organiser frame, no random number is drawn,
//! 3. on Enter / OK writes `<inbox>\<YYYY-MM-DD_HH-MM-SS>\` with `screenshot.png`, `note.txt`, `context.json` and, when a
//!    game is loaded, `game.sav`, then shows "Feedback saved" for a moment and returns to the game.
//!
//! `game.sav` is the save of a **copy** of the world and tick state ([`crate::save_out::file_bytes_copy`]), written only
//! into the report folder (a folder inside the install is refused), so the live game is not touched at all.

use crate::gfx::{Art, Frame};
use platform::sharptext::{Map, Overlay};
use platform::window::Event;
use std::path::{Path, PathBuf};

/// The environment variable that switches the feedback key on; its value is the inbox folder.
pub const ENV_DIR: &str = "OPENGOC_FEEDBACK_DIR";

/// The longest note the box takes, in characters.
const MAX_NOTE: usize = 4000;

/// The inbox folder when the feedback key is on, read once.
pub fn inbox() -> Option<&'static Path> {
    static INBOX: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    INBOX.get_or_init(|| inbox_of(std::env::var_os(ENV_DIR))).as_deref()
}

fn inbox_of(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.to_string_lossy().trim().is_empty()).map(PathBuf::from)
}

pub fn is_chord(key: u32) -> bool {
    key & 0xFFFF == 0x70 && key & platform::KEY_CTRL != 0
}

/// Ctrl+F1 (a key event as the window reports it: the virtual-key code in the low 16 bits, modifiers above), not an
/// auto-repeat. F1 alone stays the help key.
pub fn is_hotkey(key: u32) -> bool {
    is_chord(key) && key & platform::KEY_REPEAT == 0
}

// ---------------------------------------------------------------------------------------------------------------
// The report folder
// ---------------------------------------------------------------------------------------------------------------

/// `YYYY-MM-DD_HH-MM-SS` from the local time.
pub fn stamp((y, mo, d, h, mi, s): (u32, u32, u32, u32, u32, u32)) -> String {
    format!("{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}")
}

/// `p` with symlinks and `..` resolved, also when its last folders do not exist yet (the nearest existing folder is
/// resolved and the rest appended).
fn resolved(p: &Path) -> Option<PathBuf> {
    let abs = std::path::absolute(p).ok()?;
    let mut rest = Vec::new();
    let mut at = abs.as_path();
    loop {
        if let Ok(c) = at.canonicalize() {
            return Some(rest.iter().rev().fold(c, |acc, part| acc.join(part)));
        }
        rest.push(at.file_name()?.to_os_string());
        at = at.parent()?;
    }
}

/// What a report holds.
pub struct Report<'a> {
    /// `screenshot.png`.
    pub png: &'a [u8],
    /// `note.txt` (UTF-8).
    pub note: &'a str,
    /// `context.json`.
    pub context: &'a str,
    /// `game.sav`, when a game is loaded.
    pub save: Option<&'a [u8]>,
}

/// Writes one report into a new folder `<inbox>/<stamp>` (`<stamp>-2`, `-3` ... when that name is taken, as two reports
/// can fall in one second) and returns it. The folder must not lie inside `install` (the game's own folder: its
/// `Saved Games` and everything else there stay as they are).
pub fn write_report(inbox: &Path, stamp: &str, r: &Report, install: Option<&Path>) -> Result<PathBuf, String> {
    // the check comes first: nothing is created inside the install, not even the inbox folder
    if let Some(root) = install {
        let a = resolved(inbox).ok_or("Cannot verify the feedback folder")?;
        let b = resolved(root).ok_or("Cannot verify the install folder")?;
        if a.starts_with(&b) {
            return Err(format!("{}: the feedback folder must not be inside the game install", inbox.display()));
        }
    }
    std::fs::create_dir_all(inbox).map_err(|e| format!("{}: {e}", inbox.display()))?;
    let mut dir = inbox.join(stamp);
    let mut n = 1;
    loop {
        match std::fs::create_dir(&dir) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => {
                n += 1;
                dir = inbox.join(format!("{stamp}-{n}"));
            }
            Err(e) => return Err(format!("{}: {e}", dir.display())),
        }
    }
    let put = |name: &str, bytes: &[u8]| {
        use std::io::Write;
        std::fs::File::create_new(dir.join(name))
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|e| format!("{}: {e}", dir.join(name).display()))
    };
    put("screenshot.png", r.png)?;
    put("note.txt", r.note.as_bytes())?;
    put("context.json", r.context.as_bytes())?;
    if let Some(save) = r.save {
        put("game.sav", save)?;
    }
    Ok(dir)
}

// ---------------------------------------------------------------------------------------------------------------
// context.json
// ---------------------------------------------------------------------------------------------------------------

use serde_json::json;

/// The running game's numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameInfo {
    /// The week shown to the player.
    pub week: u32,
    /// Game time into the week, in game-clock units (the clock's `time - week_start`).
    pub tick_in_week: u32,
    /// The clock's absolute game time and speed (1..10).
    pub game_time: u32,
    pub speed: u8,
    /// The front end's pause (P) was on when the key was pressed.
    pub paused: bool,
    /// The player's gang slot (game `+0x505`) and how many gangs the game has.
    pub player_gang: usize,
    pub gangs: usize,
    /// The file name the game was loaded from.
    pub source: String,
}

/// What `context.json` says about the moment of the report.
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    /// The build id (`GX_BUILD_ID` at build time: the commit of a test build) and the crate version.
    pub build: String,
    pub version: String,
    /// The report's folder stamp.
    pub taken: String,
    /// `menu`, `organiser`, `street`, `rooftop` or `plan`.
    pub screen: String,
    /// The organiser's page, or the menu's page.
    pub page: Option<String>,
    pub organiser_bank: Option<u16>,
    /// Every open popup, box or window, by name.
    pub popups: Vec<String>,
    /// The pointer in frame pixels.
    pub mouse: Option<(i32, i32)>,
    pub resolution: (i32, i32),
    /// The hi-res view's UI scale (1 when off; fractional with GU32's Auto, e.g. 1.406).
    pub ui_scale: f64,
    pub game: Option<GameInfo>,
    /// `original` (no pack), `mixed`, `packonly` or `independent`, and the pack folder.
    pub asset_mode: String,
    pub asset_pack: Option<String>,
    /// `all fixes`, `original behaviour` or `custom`, how many fix switches are on, and which of the known ones are off.
    pub fix_mode: String,
    pub fixes_on: usize,
    pub fixes_off: Vec<String>,
    /// `game.sav` is written, or why it is not.
    pub save: String,
}

impl Context {
    fn to_json(&self) -> String {
        let game = self.game.as_ref().map(|g| json!({
            "week": g.week, "tick_in_week": g.tick_in_week, "game_time": g.game_time,
            "speed": g.speed, "paused": g.paused, "player_gang": g.player_gang,
            "gangs": g.gangs, "loaded_from": g.source,
        }));
        let value = json!({
            "build": self.build, "version": self.version, "taken": self.taken,
            "screen": self.screen, "page": self.page, "organiser_bank": self.organiser_bank, "popups": self.popups,
            "mouse": self.mouse.map(|(x,y)| json!({"x": x, "y": y})),
            "resolution": {"width": self.resolution.0, "height": self.resolution.1, "ui_scale": self.ui_scale},
            "game": game,
            "assets": {"mode": self.asset_mode, "pack": self.asset_pack},
            "fixes": {"mode": self.fix_mode, "on": self.fixes_on, "off": self.fixes_off},
            "save": self.save,
        });
        format!("{value:#}\n")
    }
}

/// The asset mode and pack folder from `OPENGOC_ASSET_PACK` / `OPENGOC_ASSET_MODE` (main.rs `asset_source`).
pub fn asset_mode(pack: Option<&str>, mode: Option<&str>) -> (String, Option<String>) {
    let Some(pack) = pack.filter(|p| !p.is_empty()) else { return ("original".into(), None) };
    let mode = match mode.map(str::to_ascii_lowercase).as_deref() {
        Some("packonly") => "packonly",
        Some("independent") => "independent",
        _ => "mixed",
    };
    (mode.into(), Some(pack.to_string()))
}

/// The fix switches of a run: (mode, how many are on, which known switches are off).
pub fn fix_summary(on: &[&str]) -> (String, usize, Vec<String>) {
    let off: Vec<String> = crate::fixes::SWITCHES.iter().filter(|id| !on.contains(id)).map(|s| s.to_string()).collect();
    let known = on.iter().filter(|id| crate::fixes::SWITCHES.contains(id)).count();
    // GL9 stays on under original behaviour (the witness bar is a Game Rules choice, not a fix)
    let bug_fixes = on.iter().filter(|&&id| crate::fixes::SWITCHES.contains(&id) && id != crate::fixes::GL9).count();
    let mode = if bug_fixes == 0 { "original behaviour" } else if off.is_empty() { "all fixes" } else { "custom" };
    (mode.into(), known, off)
}

/// The parts of a [`Context`] that do not depend on the screen.
fn base_context(taken: &str, resolution: (i32, i32), screen: &str) -> Context {
    let (asset_mode, asset_pack) = asset_mode(std::env::var("OPENGOC_ASSET_PACK").ok().as_deref(), std::env::var("OPENGOC_ASSET_MODE").ok().as_deref());
    let global = crate::fixes::for_feedback();
    let ids: Vec<&str> = global.ids().collect();
    let (fix_mode, fixes_on, fixes_off) = fix_summary(&ids);
    Context {
        build: option_env!("FEEDBACK_COMMIT").unwrap_or(crate::BUILD_ID).to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        taken: taken.to_string(),
        screen: screen.to_string(),
        page: None,
        organiser_bank: None,
        popups: Vec::new(),
        mouse: None,
        resolution,
        ui_scale: (crate::uiscale::runtime().factor() * 1000.0).round() / 1000.0,
        game: None,
        asset_mode,
        asset_pack,
        fix_mode,
        fixes_on,
        fixes_off,
        save: "no game loaded".into(),
    }
}

/// The context of a report taken on the front-end menu (no game).
pub(crate) fn menu_context(taken: &str, page: &str, resolution: (i32, i32), mouse: (i32, i32)) -> Context {
    Context { page: Some(page.to_string()), mouse: Some(mouse), ..base_context(taken, resolution, "menu") }
}

/// The context of a report taken in a game: the screen, the open windows and the numbers.
pub(crate) fn game_context(taken: &str, s: &crate::session::Session, ui: &crate::Ui, resolution: (i32, i32), mouse: (i32, i32)) -> Context {
    let (screen, page) = if ui.organiser.is_some() {
        ("organiser", ui.organiser.as_ref().map(|o| format!("{:?}", o.page)))
    } else if ui.picking.is_some() {
        ("organiser", Some("target pick on the map".to_string()))
    } else if ui.in_street {
        ("street", None)
    } else if ui.roof.is_some() {
        ("rooftop", None)
    } else {
        ("plan", None)
    };
    let mut popups: Vec<String> = Vec::new();
    let mut add = |on: bool, name: &str| {
        if on {
            popups.push(name.to_string());
        }
    };
    add(ui.quit.is_some(), "quit box");
    add(ui.merger.is_some(), "gang merger offer");
    add(s.week_box.is_some(), "week-end box");
    add(ui.week_proc.is_some(), "week processing box");
    add(ui.picking.is_some(), "target pick");
    add(ui.help, "help mode");
    add(ui.help_win.is_some(), "help window");
    add(ui.log.win.is_some(), "message log");
    add(ui.legend.is_some(), "map legend");
    add(ui.lt_list.is_some(), "lieutenant list");
    add(ui.tagged.is_some(), "tagged characters window");
    add(ui.plan_pick.is_some(), "plan pick mode");
    if let Some(o) = &ui.organiser {
        popups.extend(o.box_texts().iter().map(|t| format!("organiser box: {}", t.chars().take(60).collect::<String>())));
    }
    if !ui.persons.list.is_empty() {
        popups.push(format!("person popups: {}", ui.persons.list.len()));
    }
    if !ui.buildings.is_empty() {
        popups.push(format!("building windows: {}", ui.buildings.len()));
    }
    let clock = s.tick.clock;
    let game = GameInfo {
        week: s.shown_week(),
        tick_in_week: clock.time.wrapping_sub(clock.week_start),
        game_time: clock.time,
        speed: clock.speed,
        paused: ui.paused,
        player_gang: s.player(),
        gangs: s.world.gangs.len(),
        source: s.source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
    };
    Context {
        page,
        organiser_bank: ui.organiser.as_ref().map(|_| if crate::org_art::small() { 640 } else { 800 }),
        popups,
        mouse: Some(mouse),
        game: Some(game),
        save: "game.sav".into(),
        ..base_context(taken, resolution, screen)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The text box
// ---------------------------------------------------------------------------------------------------------------

/// The box's size in its own pixels, before the integer scale.
const BOX_W: i32 = 440;
const BOX_H: i32 = 250;
const AREA: (i32, i32, i32, i32) = (12, 34, BOX_W - 24, 146);
const BTN_W: i32 = 84;
const BTN_H: i32 = 26;
const OK_RECT: (i32, i32, i32, i32) = (BOX_W - 12 - 2 * BTN_W - 8, BOX_H - 12 - BTN_H, BTN_W, BTN_H);
const CANCEL_RECT: (i32, i32, i32, i32) = (BOX_W - 12 - BTN_W, BOX_H - 12 - BTN_H, BTN_W, BTN_H);

const C_PANEL: u32 = 0x24303C;
const C_EDGE: u32 = 0xC8D4E0;
const C_AREA: u32 = 0x0E141A;
const C_AREA_EDGE: u32 = 0x6C7C8C;
const C_BTN: u32 = 0x3A4C5E;
const C_TEXT: u32 = 0xF4F4F4;
const C_HINT: u32 = 0xA8B8C8;
const C_TITLE: u32 = 0xFFE080;

/// What a key or click did to the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Open,
    Send,
    Cancel,
}

/// The text box: the typed note and what it answers to. Plain: text is added at the end, Backspace removes the last
/// character, Shift+Enter (or Ctrl+Enter) starts a new line, Enter or the OK button sends, Esc or Cancel cancels.
#[derive(Clone, Debug, Default)]
pub struct FeedbackBox {
    pub text: String,
    /// A game is running and is paused behind the box (the title says so).
    pub game_running: bool,
}

impl FeedbackBox {
    pub fn new(game_running: bool) -> FeedbackBox {
        FeedbackBox { text: String::new(), game_running }
    }

    /// A key-down (virtual-key code and modifiers, as [`is_hotkey`]).
    pub fn key(&mut self, key: u32) -> Step {
        match key & 0xFFFF {
            0x1B => Step::Cancel,
            0x0D if key & (platform::KEY_SHIFT | platform::KEY_CTRL) != 0 => {
                self.push('\n');
                Step::Open
            }
            0x0D => Step::Send,
            0x08 => {
                self.text.pop();
                Step::Open
            }
            _ => Step::Open,
        }
    }

    /// A typed character (`WM_CHAR`; control characters are the keys' own business).
    pub fn ch(&mut self, c: u32) {
        if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
            self.push(c);
        }
    }

    fn push(&mut self, c: char) {
        if self.text.chars().count() < MAX_NOTE {
            self.text.push(c);
        }
    }

    /// A left press at a point in the box's own pixels.
    pub fn click(&self, x: i32, y: i32) -> Step {
        let inside = |(rx, ry, rw, rh): (i32, i32, i32, i32)| (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y);
        if inside(OK_RECT) {
            Step::Send
        } else if inside(CANCEL_RECT) {
            Step::Cancel
        } else {
            Step::Open
        }
    }

    /// The box drawn in its own pixels ([`BOX_W`] x [`BOX_H`]); `ms` makes the caret blink; `scale`: how large it will
    /// be in the frame ([`layout`]).
    pub fn draw(&self, art: &Art, ms: u64, scale: i32) -> Frame {
        let mut f = Frame::new(BOX_W, BOX_H);
        f.start_text(f64::from(scale));
        with_plain_text(art, || {
            f.fill(0, 0, BOX_W, BOX_H, C_PANEL);
            f.rect(0, 0, BOX_W, BOX_H, C_EDGE);
            f.rect(1, 1, BOX_W - 2, BOX_H - 2, C_AREA_EDGE);
            ink(art, C_TITLE);
            f.text(art, 12, 11, "Feedback: describe the problem");
            if self.game_running {
                ink(art, C_HINT);
                let t = "Play suspended";
                f.text(art, BOX_W - 12 - Frame::text_width(art, t), 11, t);
            }
            let (ax, ay, aw, ah) = AREA;
            f.fill(ax, ay, aw, ah, C_AREA);
            f.rect(ax, ay, aw, ah, C_AREA_EDGE);
            // the text, wrapped; the newest lines stay in view
            let lh = line_height(art);
            let lines = wrap_with(&self.text, aw - 12, &|s| Frame::text_width(art, s));
            let rows = ((ah - 8) / lh).max(1) as usize;
            let first = lines.len().saturating_sub(rows);
            ink(art, C_TEXT);
            let mut end = (ax + 6, ay + 5);
            for (i, line) in lines[first..].iter().enumerate() {
                let y = ay + 5 + i as i32 * lh;
                let x = f.text(art, ax + 6, y, line);
                end = (x, y);
            }
            if ms / 500 % 2 == 0 {
                f.fill(end.0 + 1, end.1, 2, lh - 3, C_TEXT);
            }
            ink(art, C_HINT);
            f.text(art, 12, AREA.1 + AREA.3 + 6, "Enter sends   Shift+Enter new line   Esc cancels");
            button(&mut f, art, OK_RECT, "OK");
            button(&mut f, art, CANCEL_RECT, "Cancel");
        });
        f
    }
}

/// The notice after the report: `Feedback saved` and the folder's name (or why it failed).
pub fn draw_notice(art: &Art, title: &str, detail: &str, scale: i32) -> Frame {
    let (w, h) = (BOX_W, 84);
    let mut f = Frame::new(w, h);
    f.start_text(f64::from(scale));
    with_plain_text(art, || {
        f.fill(0, 0, w, h, C_PANEL);
        f.rect(0, 0, w, h, C_EDGE);
        f.rect(1, 1, w - 2, h - 2, C_AREA_EDGE);
        ink(art, C_TITLE);
        f.text(art, (w - Frame::text_width(art, title)) / 2, 18, title);
        ink(art, C_HINT);
        let lines = wrap_with(detail, w - 24, &|s| Frame::text_width(art, s));
        for (i, l) in lines.iter().take(2).enumerate() {
            f.text(art, (w - Frame::text_width(art, l)) / 2, 44 + i as i32 * line_height(art), l);
        }
    });
    f
}

fn ink(art: &Art, c: u32) {
    art.ink.set(Some(c));
}

/// `draw` with the plain window font and no inherited ink, the state of the art restored after.
fn with_plain_text(art: &Art, draw: impl FnOnce()) {
    let saved = (art.use_compact_font.get(), art.use_org_font.get(), art.ink.get());
    art.use_compact_font.set(false);
    art.use_org_font.set(false);
    draw();
    art.use_compact_font.set(saved.0);
    art.use_org_font.set(saved.1);
    art.ink.set(saved.2);
}

fn line_height(art: &Art) -> i32 {
    let tallest = art.glyphs().iter().map(|g| i32::from(g.y) + i32::from(g.h)).max().unwrap_or(10);
    tallest.clamp(8, 24) + 3
}

fn button(f: &mut Frame, art: &Art, (x, y, w, h): (i32, i32, i32, i32), label: &str) {
    f.fill(x, y, w, h, C_BTN);
    f.rect(x, y, w, h, C_EDGE);
    ink(art, C_TEXT);
    f.text(art, x + (w - Frame::text_width(art, label)) / 2, y + (h - line_height(art)) / 2 + 2, label);
}

/// `text` broken into lines no wider than `max_w` (`width` measures a string): at spaces where it can, inside a word
/// that is wider than a line, and at each newline. Always at least one (possibly empty) line.
pub fn wrap_with(text: &str, max_w: i32, width: &dyn Fn(&str) -> i32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            let both = format!("{line}{word}");
            if width(both.trim_end()) <= max_w {
                line = both;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            for ch in word.chars() {
                let t = format!("{line}{ch}");
                if width(t.trim_end()) > max_w && !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                line.push(ch);
            }
        }
        out.push(line);
    }
    out
}

/// Where the box lies in a frame of `w` x `h`: the integer scale (the box is drawn at 1x for 800 x 600 and grows with
/// the frame) and its top-left.
fn layout(w: i32, h: i32, bw: i32, bh: i32) -> (i32, i32, i32) {
    let k = (w / 800).min(h / 600).clamp(1, 4);
    (k, (w - bw * k) / 2, (h - bh * k) / 2)
}

/// A dimmed copy of the shot with the panel `f` in the middle at the integer scale of [`layout`].
fn compose(shot: &[u32], w: i32, h: i32, f: &Frame) -> Vec<u32> {
    let mut px: Vec<u32> = shot.iter().map(|p| (p >> 1) & 0x7F7F7F).collect();
    let (k, ox, oy) = layout(w, h, f.w, f.h);
    for y in 0..f.h * k {
        let dy = oy + y;
        if !(0..h).contains(&dy) {
            continue;
        }
        for x in 0..f.w * k {
            let dx = ox + x;
            if (0..w).contains(&dx) {
                px[(dy * w + dx) as usize] = f.px[((y / k) * f.w + x / k) as usize];
            }
        }
    }
    px
}

/// The sharp text of [`compose`]'s picture: the shot's, dimmed as its pixels and hidden under the panel, then the
/// panel's own.
fn compose_text(shot: Option<&Overlay>, w: i32, h: i32, f: &Frame) -> Option<Overlay> {
    f.sharp.as_ref()?;
    let (k, ox, oy) = layout(w, h, f.w, f.h);
    let mut text = shot.cloned().unwrap_or_default();
    text.recolour(|c| (c >> 1) & 0x7F7F7F);
    text.hide((ox, oy, f.w * k, f.h * k));
    if let Some(l) = &f.sharp {
        text.push(l.overlay_through(Map::whole(k, (ox, oy))));
    }
    Some(text)
}

/// The box's frame, for a headless look at it (the play-script step writes it next to the report).
pub fn preview(art: &Art, shot: &Frame, b: &FeedbackBox) -> Vec<u32> {
    let (w, h) = (shot.w, shot.h);
    let f = b.draw(art, 0, layout(w, h, BOX_W, BOX_H).0);
    let mut px = compose(&shot.px, w, h, &f);
    if let Some(t) = compose_text(shot.text_overlay().as_ref(), w, h, &f) {
        t.paint(&mut px, w, h, (0, 0, w, h));
    }
    px
}

/// What a text box run ended with.
pub enum Outcome {
    Cancelled,
    Send(String),
    /// The window was closed meanwhile.
    Closed,
}

/// The modal box: draws over a dimmed copy of `shot` and reads the window's events until Enter / OK (`Send`), Esc /
/// Cancel, or the window closing. Nothing else runs meanwhile. `system_cursor` is whether the window shows the
/// Windows arrow outside the box (the game hides it and draws its own pointer, which the box would not move).
fn run_box(win: &platform::win32::Window, art: &Art, frame: &Frame, game_running: bool, mut pending: Vec<Event>) -> Outcome {
    let (shot, w, h) = (&frame.px, frame.w, frame.h);
    let shot_text = frame.text_overlay();
    let scale = layout(w, h, BOX_W, BOX_H).0;
    let mut b = FeedbackBox::new(game_running);
    win.set_system_cursor(true);
    let started = std::time::Instant::now();
    let mut mouse_down = false;
    let out = 'run: loop {
        // Text typed in the same event batch as Ctrl+F1 belongs in this box too.
        for e in std::mem::take(&mut pending).into_iter().chain(win.poll_events(false)) {
            let step = match e {
                Event::Key(k) => b.key(k),
                Event::Char(c) => {
                    b.ch(c);
                    Step::Open
                }
                Event::Click(x, y, false) => {
                    mouse_down = true;
                    let (fx, fy) = win.to_frame(x, y);
                    let (k, ox, oy) = layout(w, h, BOX_W, BOX_H);
                    b.click((fx - ox).div_euclid(k), (fy - oy).div_euclid(k))
                }
                Event::Release(..) => {
                    mouse_down = false;
                    Step::Open
                }
                Event::Closed => break 'run Outcome::Closed,
                _ => Step::Open,
            };
            match step {
                Step::Send => break 'run Outcome::Send(std::mem::take(&mut b.text)),
                Step::Cancel => break 'run Outcome::Cancelled,
                Step::Open => {}
            }
        }
        if !win.is_open() {
            break Outcome::Closed;
        }
        let f = b.draw(art, started.elapsed().as_millis() as u64, scale);
        let px = compose(shot, w, h, &f);
        win.present_text(&px, w as u32, h as u32, compose_text(shot_text.as_ref(), w, h, &f));
        platform::win32::sleep_ms(15);
    };
    win.set_system_cursor(!game_running);
    // The rest of the press that ended the box (its release, the Enter key's character) must not reach the game or
    // menu underneath: read and drop events for a short while, and until the mouse button is up.
    if !matches!(out, Outcome::Closed) {
        let (t0, mut up_at) = (std::time::Instant::now(), None);
        while win.is_open() && t0.elapsed() < std::time::Duration::from_millis(1500) {
            for e in win.poll_events(false) {
                match e {
                    Event::Release(..) => mouse_down = false,
                    Event::Mouse(_, _, held) if held & 1 == 0 => mouse_down = false,
                    _ => {}
                }
            }
            if !mouse_down {
                let up = *up_at.get_or_insert_with(std::time::Instant::now);
                if up.elapsed() >= std::time::Duration::from_millis(80) {
                    break;
                }
            } else {
                up_at = None;
            }
            platform::win32::sleep_ms(10);
        }
    }
    out
}

/// The "Feedback saved" notice for about a second and a half (the window's input is read and dropped meanwhile).
fn show_notice(win: &platform::win32::Window, art: &Art, shot: &Frame, title: &str, detail: &str, ms: u64) {
    let (w, h) = (shot.w, shot.h);
    let f = draw_notice(art, title, detail, layout(w, h, BOX_W, 84).0);
    let px = compose(&shot.px, w, h, &f);
    let text = compose_text(shot.text_overlay().as_ref(), w, h, &f);
    let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while win.is_open() && std::time::Instant::now() < until {
        let _ = win.poll_events(false);
        win.present_text(&px, w as u32, h as u32, text.clone());
        platform::win32::sleep_ms(15);
    }
}

pub(crate) enum Screen<'a> {
    Game(&'a crate::session::Session, &'a crate::Ui),
    Menu(&'a str),
}

impl Screen<'_> {
    // Both the real hotkey and scripted checks use this read-only path.
    fn report(&self, g: &formats::GameDir, inbox: &Path, frame: &Frame, mouse: (i32, i32), note: &str, screenshot: Option<Vec<u8>>) -> Result<PathBuf, String> {
        let size = (frame.w, frame.h);
        let taken = stamp(platform::win32::local_time());
        let (ctx, save) = match self {
            Self::Game(s, ui) => (game_context(&taken, s, ui, size, mouse), Some(crate::save_out::file_bytes_copy(s)?)),
            Self::Menu(page) => (menu_context(&taken, page, size, mouse), None),
        };
        let png = screenshot.unwrap_or_else(|| platform::png::encode(&frame.picture(), frame.w as usize, frame.h as usize));
        let context = ctx.to_json();
        let report = Report { png: &png, note, context: &context, save: save.as_deref() };
        write_report(inbox, &taken, &report, Some(g.root()))
    }

    /// The live frame stays borrowed and unchanged until the modal loop returns.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prompt(
        self, win: &platform::win32::Window, art: &Art, g: &formats::GameDir, inbox: &Path,
        frame: &Frame, mouse: (i32, i32), pending: Vec<Event>,
    ) {
        let screenshot = win.screenshot_png();
        let Outcome::Send(note) = run_box(win, art, frame, matches!(self, Self::Game(..)), pending) else { return };
        let (title, detail) = match self.report(g, inbox, frame, mouse, &note, screenshot) {
            Ok(dir) => ("Feedback saved", dir.file_name().unwrap_or_default().to_string_lossy().into_owned()),
            Err(e) => ("Feedback NOT saved", e),
        };
        show_notice(win, art, frame, title, &detail, 1500);
    }
}

/// The box with `typed` in it over a dimmed `frame`, as a PNG (the play-script step `feedbackbox`: a look at the box
/// without a window).
pub(crate) fn box_png(art: &Art, frame: &Frame, game_running: bool, typed: &str) -> Vec<u8> {
    let b = typed_box(game_running, typed);
    let px = preview(art, frame, &b);
    platform::png::encode(&px, frame.w as usize, frame.h as usize)
}

/// A box with `typed` run through its own key handling (`\n` in a script's text is a new line).
fn typed_box(game_running: bool, typed: &str) -> FeedbackBox {
    let mut b = FeedbackBox::new(game_running);
    for c in typed.replace("\\n", "\n").chars() {
        if c == '\n' {
            b.key(0x0D | platform::KEY_SHIFT);
        } else {
            b.ch(c as u32);
        }
    }
    b
}

/// A scripted report (the play-script step `feedback`, `--feedback-note`): the same files from a given frame and note,
/// without a window. The note goes through the box's own key handling first, so the headless path follows the same
/// text rules. Returns the report's folder.
#[allow(clippy::too_many_arguments)]
pub(crate) fn headless(
    g: &formats::GameDir,
    inbox: &Path,
    game: Option<(&crate::session::Session, &crate::Ui)>,
    frame: &Frame,
    mouse: (i32, i32),
    menu_page: &str,
    typed: &str,
) -> Result<PathBuf, String> {
    let b = typed_box(game.is_some(), typed);
    let screen = match game {
        Some((s, ui)) => Screen::Game(s, ui),
        None => Screen::Menu(menu_page),
    };
    screen.report(g, inbox, frame, mouse, &b.text, None)
}

#[cfg(test)]
#[path = "feedback_tests.rs"]
mod tests;
